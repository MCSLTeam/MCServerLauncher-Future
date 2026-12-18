/** Fixed size of the MFP v2 binary frame header in bytes. */
export const BINARY_FRAME_HEADER_LEN = 32;

/** Current binary codec version. */
export const BINARY_FRAME_VERSION = 1;

/** Default maximum payload size per frame (1 MiB). */
export const DEFAULT_MAX_CHUNK_SIZE = 1_048_576;

export const BinaryFrameKind = {
  UploadChunk: 1,
  DownloadChunk: 2,
  ConsoleInput: 3,
  ConsoleOutput: 4,
} as const;

export type BinaryFrameKind = (typeof BinaryFrameKind)[keyof typeof BinaryFrameKind];

export type BinaryFrameReadErrorCode =
  | "FrameTooShort"
  | "UnsupportedVersion"
  | "UnknownKind"
  | "ReservedNotZero"
  | "EmptySessionId"
  | "NegativeOffset"
  | "PayloadLengthMismatch"
  | "PayloadTooLarge";

export class BinaryFrameReadError extends Error {
  readonly code: BinaryFrameReadErrorCode;

  constructor(code: BinaryFrameReadErrorCode, message: string) {
    super(message);
    this.name = "BinaryFrameReadError";
    this.code = code;
  }
}

export interface BinaryFrameHeader {
  version: number;
  kind: BinaryFrameKind;
  /** Standard UUID string (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`), encoded big-endian on wire. */
  sessionId: string;
  /** Non-negative byte offset (`Int64` LE on wire). */
  offset: bigint;
  payloadLength: number;
}

export interface DecodedBinaryFrame {
  header: BinaryFrameHeader;
  payload: Uint8Array;
}

const UUID_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

function uuidToBigEndianBytes(uuid: string): Uint8Array {
  if (!UUID_RE.test(uuid)) {
    throw new BinaryFrameReadError("EmptySessionId", `invalid UUID: ${uuid}`);
  }
  const hex = uuid.replace(/-/g, "");
  const out = new Uint8Array(16);
  let allZero = true;
  for (let i = 0; i < 16; i += 1) {
    const byte = Number.parseInt(hex.slice(i * 2, i * 2 + 2), 16);
    out[i] = byte;
    if (byte !== 0) allZero = false;
  }
  if (allZero) {
    throw new BinaryFrameReadError("EmptySessionId", "session_id must not be all zeros");
  }
  return out;
}

function bytesToUuid(bytes: Uint8Array): string {
  let allZero = true;
  let hex = "";
  for (let i = 0; i < 16; i += 1) {
    const b = bytes[i]!;
    if (b !== 0) allZero = false;
    hex += b.toString(16).padStart(2, "0");
  }
  if (allZero) {
    throw new BinaryFrameReadError("EmptySessionId", "session_id must not be all zeros");
  }
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20, 32)}`;
}

/** Encode an MFP v2 32-byte binary frame into a single `Uint8Array`. */
export function encodeBinaryFrame(
  kind: BinaryFrameKind,
  sessionId: string,
  offset: bigint,
  payload: Uint8Array,
  maxChunkSize = DEFAULT_MAX_CHUNK_SIZE,
): Uint8Array {
  if (offset < 0n) {
    throw new BinaryFrameReadError("NegativeOffset", `offset must be non-negative (got ${offset})`);
  }
  if (payload.byteLength > maxChunkSize) {
    throw new BinaryFrameReadError(
      "PayloadTooLarge",
      `payload length ${payload.byteLength} exceeds max_chunk_size ${maxChunkSize}`,
    );
  }
  const sessionBytes = uuidToBigEndianBytes(sessionId);
  const out = new Uint8Array(BINARY_FRAME_HEADER_LEN + payload.byteLength);
  const view = new DataView(out.buffer, out.byteOffset, out.byteLength);

  view.setUint8(0, BINARY_FRAME_VERSION);
  view.setUint8(1, kind);
  view.setUint8(2, 0);
  view.setUint8(3, 0);
  out.set(sessionBytes, 4);
  view.setBigInt64(20, offset, true);
  view.setUint32(28, payload.byteLength, true);
  out.set(payload, BINARY_FRAME_HEADER_LEN);
  return out;
}

/** Decode and strictly validate an MFP v2 32-byte binary frame. */
export function decodeBinaryFrame(
  bytes: Uint8Array,
  maxChunkSize = DEFAULT_MAX_CHUNK_SIZE,
): DecodedBinaryFrame {
  if (bytes.byteLength < BINARY_FRAME_HEADER_LEN) {
    throw new BinaryFrameReadError(
      "FrameTooShort",
      `binary frame is shorter than ${BINARY_FRAME_HEADER_LEN} bytes (got ${bytes.byteLength})`,
    );
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const version = view.getUint8(0);
  if (version !== BINARY_FRAME_VERSION) {
    throw new BinaryFrameReadError("UnsupportedVersion", `unsupported version: ${version}`);
  }
  const kindRaw = view.getUint8(1);
  if (kindRaw < 1 || kindRaw > 4) {
    throw new BinaryFrameReadError("UnknownKind", `unknown binary frame kind: ${kindRaw}`);
  }
  const r0 = view.getUint8(2);
  const r1 = view.getUint8(3);
  if (r0 !== 0 || r1 !== 0) {
    throw new BinaryFrameReadError(
      "ReservedNotZero",
      `reserved bytes must be zero (got [${r0}, ${r1}])`,
    );
  }
  const sessionId = bytesToUuid(bytes.subarray(4, 20));
  const offset = view.getBigInt64(20, true);
  if (offset < 0n) {
    throw new BinaryFrameReadError("NegativeOffset", `offset must be non-negative (got ${offset})`);
  }
  const payloadLength = view.getUint32(28, true);
  if (payloadLength > maxChunkSize) {
    throw new BinaryFrameReadError(
      "PayloadTooLarge",
      `payload length ${payloadLength} exceeds max_chunk_size ${maxChunkSize}`,
    );
  }
  const actualPayloadLen = bytes.byteLength - BINARY_FRAME_HEADER_LEN;
  if (actualPayloadLen !== payloadLength) {
    throw new BinaryFrameReadError(
      "PayloadLengthMismatch",
      `payload length mismatch: header declares ${payloadLength}, actual is ${actualPayloadLen}`,
    );
  }

  return {
    header: {
      version,
      kind: kindRaw as BinaryFrameKind,
      sessionId,
      offset,
      payloadLength,
    },
    payload: bytes.subarray(BINARY_FRAME_HEADER_LEN),
  };
}
