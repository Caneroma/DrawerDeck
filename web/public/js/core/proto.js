// Schema-driven protobuf codec for deck.proto (proto3), used by the browser client.
//
// Values in JavaScript:
// - Field names are camelCase (`hostName`). Enums are strings (`'SCOPE_USAGE_READ'`); a number
//   that is not a known value decodes as that number, and encoding accepts either form.
// - A oneof is exposed as the active member's key: `{ serverHello: {...} }`. Encoding throws
//   when more than one member of the same oneof is set.
// - 64-bit integers decode to a Number when the value is at most 2^53 - 1 in magnitude and to a
//   BigInt otherwise. Encoding accepts either. Other integers and floats are Numbers.
// - Decoding fills the proto3 defaults for plain singular scalars (0, '', false, empty bytes, the
//   zero enum name) and empty arrays for repeated fields. Message, `optional` and oneof fields
//   are absent until set.
// - Encoding follows prost: plain singular scalars equal to their default are omitted, `optional`
//   and message fields are written whenever they are present, repeated scalars are packed.
//   Fields are written in field-number order, so encodings match the Rust side byte for byte.
// - Unknown fields are skipped on decode. Unknown keys on encode throw, so a typo is caught.
import { SCHEMA } from "./proto-schema.js";
import {
  asUint64,
  defaultValue,
  enumNumber,
  isPackable,
  isPlainDefault,
  lookupEnum,
  ProtoError,
  readEnum,
  readScalar,
  Reader,
  wireOf,
  WIRE,
  Writer,
  writeScalar,
} from "./proto-wire.js";

export { ProtoError };

const messageIndex = new Map();
for (const [name, message] of Object.entries(SCHEMA.messages)) {
  const byNumber = new Map(message.fields.map((field) => [field.number, field]));
  const byName = new Map(message.fields.map((field) => [field.name, field]));
  messageIndex.set(name, { fields: message.fields, oneofs: message.oneofs, byNumber, byName });
}

function lookupMessage(typeName) {
  const short = typeName.startsWith(`${SCHEMA.package}.`)
    ? typeName.slice(SCHEMA.package.length + 1)
    : typeName;
  const message = messageIndex.get(short);
  if (!message) throw new ProtoError(`Unknown message type ${typeName}`);
  return message;
}

export function hasMessage(typeName) {
  const short = typeName.startsWith(`${SCHEMA.package}.`)
    ? typeName.slice(SCHEMA.package.length + 1)
    : typeName;
  return messageIndex.has(short);
}




// ---- Encode ----

function encodeValue(writer, field, value) {
  if (field.kind === "message") {
    writer.delimited(encodeMessage(field.type, value));
  } else if (field.kind === "enum") {
    writer.varint(asUint64(enumNumber(value, field.type), field.type));
  } else {
    writeScalar(writer, field.type, value);
  }
}

function encodeField(writer, field, value) {
  const wire = wireOf(field);
  if (field.repeated) {
    if (!Array.isArray(value)) throw new ProtoError(`${field.name} expects a list`);
    if (value.length === 0) return;
    if (isPackable(field)) {
      const packed = new Writer();
      for (const item of value) encodeValue(packed, field, item);
      writer.varint(BigInt((field.number << 3) | 2));
      writer.delimited(packed.finish());
      return;
    }
    for (const item of value) {
      writer.varint(BigInt((field.number << 3) | wire));
      encodeValue(writer, field, item);
    }
    return;
  }
  writer.varint(BigInt((field.number << 3) | wire));
  encodeValue(writer, field, value);
}

function encodeMessageInto(writer, typeName, obj) {
  const message = lookupMessage(typeName);
  if (obj === null || typeof obj !== "object" || Array.isArray(obj)) {
    throw new ProtoError(`${typeName} expects an object`);
  }
  for (const key of Object.keys(obj)) {
    if (!message.byName.has(key)) throw new ProtoError(`Unknown field ${key} on ${typeName}`);
  }
  for (const [oneofName, members] of Object.entries(message.oneofs)) {
    const set = members.filter((member) => obj[member] !== undefined && obj[member] !== null);
    if (set.length > 1) {
      throw new ProtoError(`Only one of ${set.join(", ")} may be set in ${oneofName}`);
    }
  }
  for (const field of message.fields) {
    const value = obj[field.name];
    if (value === undefined || value === null) continue;
    if (field.repeated) {
      encodeField(writer, field, value);
      continue;
    }
    const presenceField = field.kind === "message" || field.optional || field.oneof !== null;
    if (!presenceField && isPlainDefault(field, value)) continue;
    encodeField(writer, field, value);
  }
}

function encodeMessage(typeName, obj) {
  const writer = new Writer();
  encodeMessageInto(writer, typeName, obj);
  return writer.finish();
}

// ---- Decode ----

function decodeInto(typeName, reader) {
  const message = lookupMessage(typeName);
  const out = {};
  for (const field of message.fields) {
    if (field.repeated) out[field.name] = [];
    else if (field.kind !== "message" && !field.optional && field.oneof === null) {
      out[field.name] = defaultValue(field);
    }
  }
  while (!reader.done) {
    const tag = reader.varint();
    const number = Number(tag >> 3n);
    const wire = Number(tag & 7n);
    const field = message.byNumber.get(number);
    if (!field) {
      reader.skip(wire);
      continue;
    }
    if (wire === 2 && isPackable(field)) {
      const sub = reader.delimited();
      while (!sub.done) out[field.name].push(readOne(sub, field));
      continue;
    }
    if (wire !== wireOf(field)) throw new ProtoError(`Wrong wire type for ${field.name}`);
    const value = readOne(reader, field);
    if (field.repeated) out[field.name].push(value);
    else {
      if (field.oneof !== null) {
        for (const member of message.oneofs[field.oneof]) {
          if (member !== field.name) delete out[member];
        }
      }
      out[field.name] = value;
    }
  }
  return out;
}

function readOne(reader, field) {
  if (field.kind === "message") return decodeInto(field.type, reader.delimited());
  if (field.kind === "enum") return readEnum(reader, field.type);
  return readScalar(reader, field.type);
}

// ---- Public API ----

/** Encodes `obj` as the message `typeName` (short name such as `Envelope`). */
export function encode(typeName, obj) {
  return encodeMessage(typeName, obj);
}

/** Decodes `bytes` (Uint8Array or ArrayBuffer) as the message `typeName`. Throws ProtoError. */
export function decode(typeName, bytes) {
  const buf = bytes instanceof ArrayBuffer ? new Uint8Array(bytes) : bytes;
  if (!(buf instanceof Uint8Array)) throw new ProtoError("decode expects bytes");
  return decodeInto(typeName, new Reader(buf));
}
