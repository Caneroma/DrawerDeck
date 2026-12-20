#!/usr/bin/env python3
"""Generate web/public/js/core/proto-schema.js from protocol/deck/v1/deck.proto.

The browser client has no build step, so the schema the schema-driven codec needs is
written out as a plain ES module. Only the subset of proto3 that deck.proto uses is
supported (messages, nested messages, enums, oneofs, optional, repeated, scalars, bytes,
message and enum fields). Maps and groups are rejected so a new construct fails loudly.

Usage:
  python3 scripts/gen-web-proto.py           write the generated module
  python3 scripts/gen-web-proto.py --check   exit 1 when the committed module is stale
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROTO = ROOT / "protocol" / "deck" / "v1" / "deck.proto"
OUT = ROOT / "web" / "public" / "js" / "core" / "proto-schema.js"

SCALARS = {
    "double": ("fixed64", True),
    "float": ("fixed32", True),
    "int32": ("varint", True),
    "int64": ("varint", True),
    "uint32": ("varint", True),
    "uint64": ("varint", True),
    "sint32": ("varint", True),
    "sint64": ("varint", True),
    "bool": ("varint", True),
    "fixed32": ("fixed32", True),
    "fixed64": ("fixed64", True),
    "sfixed32": ("fixed32", True),
    "sfixed64": ("fixed64", True),
    "string": ("bytes", False),
    "bytes": ("bytes", False),
}

TOKEN_RE = re.compile(
    r"\s+"
    r"|//[^\n]*"
    r"|/\*.*?\*/"
    r'|"(?:[^"\\]|\\.)*"'
    r"|[A-Za-z_][A-Za-z0-9_.]*"
    r"|-?\d+"
    r"|[{}()\[\];=<>,]",
    re.S,
)


def tokenize(text):
    tokens = []
    pos = 0
    while pos < len(text):
        match = TOKEN_RE.match(text, pos)
        if not match:
            raise SystemExit(f"deck.proto: unexpected character at offset {pos}: {text[pos]!r}")
        token = match.group(0)
        pos = match.end()
        if token.isspace() or token.startswith("//") or token.startswith("/*"):
            continue
        tokens.append(token)
    return tokens


class Parser:
    def __init__(self, tokens):
        self.tokens = tokens
        self.pos = 0
        self.package = ""
        self.messages = {}  # qualified name -> {"fields": [...], "oneofs": {...}}
        self.enums = {}  # qualified name -> [(name, number)]

    def peek(self):
        return self.tokens[self.pos] if self.pos < len(self.tokens) else None

    def next(self):
        token = self.peek()
        if token is None:
            raise SystemExit("deck.proto: unexpected end of file")
        self.pos += 1
        return token

    def expect(self, expected):
        token = self.next()
        if token != expected:
            raise SystemExit(f"deck.proto: expected {expected!r}, found {token!r}")
        return token

    def skip_statement(self):
        while self.next() != ";":
            pass

    def parse(self):
        while self.peek() is not None:
            token = self.peek()
            if token == "syntax" or token == "option" or token == "import":
                self.skip_statement()
            elif token == "package":
                self.next()
                self.package = self.next()
                self.expect(";")
            elif token == "message":
                self.parse_message("")
            elif token == "enum":
                self.parse_enum("")
            else:
                raise SystemExit(f"deck.proto: unexpected top-level token {token!r}")
        return self

    def parse_message(self, scope):
        self.expect("message")
        name = self.next()
        qualified = f"{scope}.{name}" if scope else name
        self.expect("{")
        self.messages[qualified] = {"fields": [], "oneofs": {}}
        while self.peek() != "}":
            token = self.peek()
            if token == "message":
                self.parse_message(qualified)
            elif token == "enum":
                self.parse_enum(qualified)
            elif token == "oneof":
                self.parse_oneof(qualified)
            elif token in ("reserved", "option"):
                self.skip_statement()
            else:
                self.messages[qualified]["fields"].append(self.parse_field(None))
        self.expect("}")

    def parse_oneof(self, qualified):
        self.expect("oneof")
        oneof_name = self.next()
        self.expect("{")
        members = self.messages[qualified]["oneofs"].setdefault(oneof_name, [])
        while self.peek() != "}":
            if self.peek() == "option":
                self.skip_statement()
                continue
            field = self.parse_field(oneof_name)
            members.append(field["name"])
            self.messages[qualified]["fields"].append(field)
        self.expect("}")

    def parse_field(self, oneof):
        label = None
        if self.peek() in ("repeated", "optional"):
            label = self.next()
        type_name = self.next()
        if type_name == "map":
            raise SystemExit("deck.proto: map fields are not supported by the web codec")
        if type_name == "group":
            raise SystemExit("deck.proto: groups are not supported by the web codec")
        name = self.next()
        self.expect("=")
        number = int(self.next())
        if self.peek() == "[":
            while self.next() != "]":
                pass
        self.expect(";")
        return {
            "name": name,
            "number": number,
            "type": type_name,
            "repeated": label == "repeated",
            "optional": label == "optional",
            "oneof": oneof,
        }

    def parse_enum(self, scope):
        self.expect("enum")
        name = self.next()
        qualified = f"{scope}.{name}" if scope else name
        self.expect("{")
        values = []
        while self.peek() != "}":
            if self.peek() in ("option", "reserved"):
                self.skip_statement()
                continue
            value_name = self.next()
            self.expect("=")
            value_number = int(self.next())
            if self.peek() == "[":
                while self.next() != "]":
                    pass
            self.expect(";")
            values.append((value_name, value_number))
        self.expect("}")
        self.enums[qualified] = values


def resolve(parser, scope, type_name):
    """Resolve a type name the way protoc does: innermost scope first."""
    if type_name.startswith(".") or type_name.startswith(parser.package + "."):
        type_name = type_name.split(parser.package + ".", 1)[-1]
    parts = scope.split(".") if scope else []
    for depth in range(len(parts), -1, -1):
        candidate = ".".join(parts[:depth] + [type_name]) if depth else type_name
        if candidate in parser.messages:
            return "message", candidate
        if candidate in parser.enums:
            return "enum", candidate
    if type_name in SCALARS:
        return "scalar", type_name
    raise SystemExit(f"deck.proto: unknown type {type_name!r} in {scope or 'top level'}")


def camel(snake):
    head, *rest = snake.split("_")
    return head + "".join(part[:1].upper() + part[1:] for part in rest)


def js_string(value):
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


def render(parser):
    lines = []
    lines.append("// Generated by scripts/gen-web-proto.py from protocol/deck/v1/deck.proto.")
    lines.append("// Do not edit by hand: run `python3 scripts/gen-web-proto.py` after changing the proto.")
    lines.append("")
    lines.append("export const SCHEMA = {")
    lines.append(f"  package: {js_string(parser.package)},")
    lines.append("  enums: {")
    for enum_name, values in parser.enums.items():
        lines.append(f"    {js_string(enum_name)}: [")
        for value_name, number in values:
            lines.append(f"      [{js_string(value_name)}, {number}],")
        lines.append("    ],")
    lines.append("  },")
    lines.append("  messages: {")
    for message_name, message in parser.messages.items():
        lines.append(f"    {js_string(message_name)}: {{")
        lines.append("      fields: [")
        for field in sorted(message["fields"], key=lambda f: f["number"]):
            lines.append("        " + render_field(parser, message_name, field) + ",")
        lines.append("      ],")
        oneofs = ", ".join(
            f"{js_string(name)}: [{', '.join(js_string(camel(m)) for m in members)}]"
            for name, members in message["oneofs"].items()
        )
        lines.append(f"      oneofs: {{{oneofs}}},")
        lines.append("    },")
    lines.append("  },")
    lines.append("};")
    lines.append("")
    return "\n".join(lines)


def render_field(parser, scope, field):
    kind, resolved = resolve(parser, scope, field["type"])
    if kind == "scalar":
        wire, packable = SCALARS[resolved]
        wire_number = {"varint": 0, "fixed64": 1, "bytes": 2, "fixed32": 5}[wire]
        packed = field["repeated"] and packable
        type_part = f'kind: "scalar", type: {js_string(resolved)}'
    else:
        wire_number = 0 if kind == "enum" else 2
        packed = field["repeated"] and kind == "enum"
        type_part = f'kind: {js_string(kind)}, type: {js_string(resolved)}'
    return (
        "{ "
        f'name: {js_string(camel(field["name"]))}, protoName: {js_string(field["name"])}, '
        f'number: {field["number"]}, {type_part}, wire: {wire_number}, '
        f'repeated: {"true" if field["repeated"] else "false"}, '
        f'packed: {"true" if packed else "false"}, '
        f'optional: {"true" if field["optional"] else "false"}, '
        f'oneof: {js_string(field["oneof"]) if field["oneof"] else "null"} '
        "}"
    )


def main(argv):
    check = "--check" in argv
    parser = Parser(tokenize(PROTO.read_text(encoding="utf-8"))).parse()
    if not parser.messages:
        raise SystemExit("deck.proto: no messages found")
    text = render(parser)
    if check:
        current = OUT.read_text(encoding="utf-8") if OUT.exists() else ""
        if current != text:
            print(f"{OUT} is stale; run python3 scripts/gen-web-proto.py", file=sys.stderr)
            return 1
        return 0
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(text, encoding="utf-8")
    print(f"wrote {OUT.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
