// Wire-level primitives for the protobuf codec: the byte writer and reader, the scalar and enum
// encodings, and the defaults. proto.js walks messages with these. Nothing here knows the schema
// except enum tables.

import { SCHEMA } from "./proto-schema.js";

export class ProtoError extends Error {
  constructor(message) {
    super(message);
    this.name = "ProtoError";
  }
}

const SAFE = BigInt(Number.MAX_SAFE_INTEGER);
const utf8Decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });
const utf8Encoder = new TextEncoder();

export const enumIndex = new Map();
for (const [name, values] of Object.entries(SCHEMA.enums)) {
  const byName = new Map(values);
  const byNumber = new Map(values.map(([valueName, number]) => [number, valueName]));
  const zero = values.find(([, number]) => number === 0);
  enumIndex.set(name, { byName, byNumber, zeroName: zero ? zero[0] : null });
}


export function lookupEnum(typeName) {
  const info = enumIndex.get(typeName);
  if (!info) throw new ProtoError(`Unknown enum type ${typeName}`);
  return info;
}


export function toNumberIfSafe(value) {
  return value <= SAFE && value >= -SAFE ? Number(value) : value;
}


// ---- Writer ----

export class Writer {
  constructor() {
    this.buf = new Uint8Array(64);
    this.length = 0;
  }

  reserve(extra) {
    const needed = this.length + extra;
    if (needed <= this.buf.length) return;
    let size = this.buf.length * 2;
    while (size < needed) size *= 2;
    const next = new Uint8Array(size);
    next.set(this.buf.subarray(0, this.length));
    this.buf = next;
  }

  byte(value) {
    this.reserve(1);
    this.buf[this.length++] = value;
  }

  bytes(source) {
    this.reserve(source.length);
    this.buf.set(source, this.length);
    this.length += source.length;
  }

  // Unsigned 64-bit varint; `value` is a BigInt in [0, 2^64).
  varint(value) {
    let rest = value;
    while (rest >= 0x80n) {
      this.byte(Number(rest & 0x7fn) | 0x80);
      rest >>= 7n;
    }
    this.byte(Number(rest));
  }

  fixed(size, write) {
    this.reserve(size);
    const view = new DataView(this.buf.buffer, this.buf.byteOffset + this.length, size);
    write(view);
    this.length += size;
  }

  delimited(source) {
    this.varint(BigInt(source.length));
    this.bytes(source);
  }

  finish() {
    return this.buf.slice(0, this.length);
  }
}

// ---- Reader ----

export class Reader {
  constructor(buf, start = 0, end = buf.length) {
    this.buf = buf;
    this.pos = start;
    this.end = end;
  }

  get done() {
    return this.pos >= this.end;
  }

  need(count) {
    if (this.end - this.pos < count) throw new ProtoError("Truncated message");
  }

  varint() {
    let result = 0n;
    let shift = 0n;
    for (let i = 0; i < 10; i += 1) {
      this.need(1);
      const byte = this.buf[this.pos++];
      result |= BigInt(byte & 0x7f) << shift;
      if ((byte & 0x80) === 0) return result & 0xffffffffffffffffn;
      shift += 7n;
    }
    throw new ProtoError("Varint is too long");
  }

  view(size) {
    this.need(size);
    const view = new DataView(this.buf.buffer, this.buf.byteOffset + this.pos, size);
    this.pos += size;
    return view;
  }

  bytes(size) {
    this.need(size);
    const out = this.buf.slice(this.pos, this.pos + size);
    this.pos += size;
    return out;
  }

  delimited() {
    const size = Number(this.varint());
    if (size > this.end - this.pos) throw new ProtoError("Truncated message");
    const sub = new Reader(this.buf, this.pos, this.pos + size);
    this.pos += size;
    return sub;
  }

  skip(wire) {
    if (wire === 0) {
      this.varint();
    } else if (wire === 1) {
      this.view(8);
    } else if (wire === 2) {
      this.delimited();
    } else if (wire === 5) {
      this.view(4);
    } else {
      throw new ProtoError(`Unsupported wire type ${wire}`);
    }
  }
}

// ---- Scalars ----

export const WIRE = {
  double: 1,
  float: 5,
  int32: 0,
  int64: 0,
  uint32: 0,
  uint64: 0,
  sint32: 0,
  sint64: 0,
  bool: 0,
  fixed32: 5,
  fixed64: 1,
  sfixed32: 5,
  sfixed64: 1,
  string: 2,
  bytes: 2,
};

export function wireOf(field) {
  return field.kind === "enum" ? 0 : field.kind === "message" ? 2 : WIRE[field.type];
}

// Repeated numeric, bool and enum fields are packed in proto3.
export function isPackable(field) {
  return field.repeated && field.kind !== "message" && (field.kind === "enum" || WIRE[field.type] !== 2);
}

function asNumber(value, type) {
  if (typeof value !== "number") throw new ProtoError(`${type} expects a number`);
  return value;
}

function asInteger(value, type, min, max) {
  const number = asNumber(value, type);
  if (!Number.isInteger(number) || number < min || number > max) {
    throw new ProtoError(`${type} value ${value} is out of range`);
  }
  return number;
}

// Two's complement of a 64-bit integer as an unsigned BigInt.
export function asUint64(value, type) {
  let big;
  if (typeof value === "bigint") big = value;
  else if (typeof value === "number" && Number.isInteger(value)) big = BigInt(value);
  else throw new ProtoError(`${type} expects an integer`);
  if (big >= 2n ** 64n || big < -(2n ** 63n)) throw new ProtoError(`${type} value is out of range`);
  return BigInt.asUintN(64, big);
}

function unsignedRange(value, type, bits) {
  let big;
  if (typeof value === "bigint") big = value;
  else if (typeof value === "number" && Number.isInteger(value)) big = BigInt(value);
  else throw new ProtoError(`${type} expects an integer`);
  if (big < 0n || big >= 1n << BigInt(bits)) throw new ProtoError(`${type} value is out of range`);
  return big;
}

function zigzag32(value) {
  const n = asInteger(value, "sint32", -(2 ** 31), 2 ** 31 - 1);
  return BigInt(((n << 1) ^ (n >> 31)) >>> 0);
}

function zigzag64(value) {
  const big = BigInt.asIntN(64, asUint64(value, "sint64"));
  return BigInt.asUintN(64, (big << 1n) ^ (big >> 63n));
}

export function writeScalar(writer, type, value) {
  switch (type) {
    case "double":
      return writer.fixed(8, (view) => view.setFloat64(0, asNumber(value, type), true));
    case "float":
      return writer.fixed(4, (view) => view.setFloat32(0, asNumber(value, type), true));
    case "int32":
      return writer.varint(asUint64(asInteger(value, type, -(2 ** 31), 2 ** 31 - 1), type));
    case "int64":
      return writer.varint(asUint64(value, type));
    case "uint32":
      return writer.varint(unsignedRange(value, type, 32));
    case "uint64":
      return writer.varint(unsignedRange(value, type, 64));
    case "sint32":
      return writer.varint(zigzag32(value));
    case "sint64":
      return writer.varint(zigzag64(value));
    case "bool":
      if (typeof value !== "boolean") throw new ProtoError("bool expects true or false");
      return writer.byte(value ? 1 : 0);
    case "fixed32":
      return writer.fixed(4, (view) => view.setUint32(0, asInteger(value, type, 0, 2 ** 32 - 1), true));
    case "sfixed32":
      return writer.fixed(4, (view) =>
        view.setInt32(0, asInteger(value, type, -(2 ** 31), 2 ** 31 - 1), true),
      );
    case "fixed64":
      return writer.fixed(8, (view) => view.setBigUint64(0, unsignedRange(value, type, 64), true));
    case "sfixed64":
      return writer.fixed(8, (view) => view.setBigUint64(0, asUint64(value, type), true));
    case "string":
      if (typeof value !== "string") throw new ProtoError("string expects text");
      return writer.delimited(utf8Encoder.encode(value));
    case "bytes":
      if (value instanceof ArrayBuffer) return writer.delimited(new Uint8Array(value));
      if (value instanceof Uint8Array) return writer.delimited(value);
      throw new ProtoError("bytes expects a Uint8Array");
    default:
      throw new ProtoError(`Unknown scalar type ${type}`);
  }
}

export function enumNumber(value, typeName) {
  const info = lookupEnum(typeName);
  if (typeof value === "number") return value;
  if (typeof value === "string" && info.byName.has(value)) return info.byName.get(value);
  throw new ProtoError(`Unknown ${typeName} value ${value}`);
}

export function readScalar(reader, type) {
  switch (type) {
    case "double":
      return reader.view(8).getFloat64(0, true);
    case "float":
      return reader.view(4).getFloat32(0, true);
    case "int32":
      return Number(BigInt.asIntN(32, reader.varint()));
    case "int64":
      return toNumberIfSafe(BigInt.asIntN(64, reader.varint()));
    case "uint32":
      return Number(BigInt.asUintN(32, reader.varint()));
    case "uint64":
      return toNumberIfSafe(reader.varint());
    case "sint32": {
      const z = Number(BigInt.asUintN(32, reader.varint()));
      return (z >>> 1) ^ -(z & 1);
    }
    case "sint64": {
      const z = reader.varint();
      return toNumberIfSafe(BigInt.asIntN(64, (z >> 1n) ^ -(z & 1n)));
    }
    case "bool":
      return reader.varint() !== 0n;
    case "fixed32":
      return reader.view(4).getUint32(0, true);
    case "sfixed32":
      return reader.view(4).getInt32(0, true);
    case "fixed64":
      return toNumberIfSafe(reader.view(8).getBigUint64(0, true));
    case "sfixed64":
      return toNumberIfSafe(reader.view(8).getBigInt64(0, true));
    case "string": {
      const sub = reader.delimited();
      try {
        return utf8Decoder.decode(sub.buf.subarray(sub.pos, sub.end));
      } catch {
        throw new ProtoError("String is not valid UTF-8");
      }
    }
    case "bytes": {
      const sub = reader.delimited();
      return sub.buf.slice(sub.pos, sub.end);
    }
    default:
      throw new ProtoError(`Unknown scalar type ${type}`);
  }
}

export function readEnum(reader, typeName) {
  const info = lookupEnum(typeName);
  const number = Number(BigInt.asIntN(32, reader.varint()));
  return info.byNumber.get(number) ?? number;
}

export function defaultValue(field) {
  if (field.kind === "enum") return lookupEnum(field.type).zeroName ?? 0;
  switch (field.type) {
    case "bool":
      return false;
    case "string":
      return "";
    case "bytes":
      return new Uint8Array(0);
    default:
      return 0;
  }
}

export function isPlainDefault(field, value) {
  if (field.kind === "enum") {
    return enumNumber(value, field.type) === 0;
  }
  if (field.type === "bool") return value === false;
  if (field.type === "string") return value === "";
  if (field.type === "bytes") return value.byteLength === 0 || value.length === 0;
  return Number(value) === 0;
}
