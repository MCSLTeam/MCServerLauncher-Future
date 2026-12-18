import assert from "node:assert/strict";
import test from "node:test";

import { BUILTIN_RPC_COUNT, BUILTIN_RPC_METHODS, isBuiltinRpcMethod } from "./catalog.ts";
import { DaemonErrorCode, RpcErrorCode } from "./errors.ts";
import {
  BINARY_FRAME_HEADER_LEN,
  BinaryFrameKind,
  BinaryFrameReadError,
  decodeBinaryFrame,
  encodeBinaryFrame,
} from "./frame.ts";
import { EVENT_NAMES } from "./rpc.ts";

test("catalog contains exactly 106 unique MFP v2 methods", () => {
  assert.equal(BUILTIN_RPC_METHODS.length, BUILTIN_RPC_COUNT);
  assert.equal(new Set(BUILTIN_RPC_METHODS).size, 106);
  assert.equal(isBuiltinRpcMethod("rpc.discover"), true);
  assert.equal(isBuiltinRpcMethod("mcsl.java.list"), false);
  assert.equal(isBuiltinRpcMethod("mcsl.extension.dispatch"), false);
});

test("events list contains exactly 8 built-in typed events", () => {
  assert.equal(EVENT_NAMES.length, 8);
  assert.equal(new Set(EVENT_NAMES).size, 8);
});

test("error code constants match MFP v2 spec", () => {
  assert.equal(RpcErrorCode.MethodNotFound, -32601);
  assert.equal(RpcErrorCode.PermissionDenied, -32001);
  assert.equal(DaemonErrorCode.ConsoleNotAttachable, "CONSOLE_NOT_ATTACHABLE");
  assert.equal(DaemonErrorCode.PathOutOfBoundary, "PATH_OUT_OF_BOUNDARY");
});

test("binary frame codec round-trips big-endian UUID and rejects invalid frames", () => {
  const sid = "00112233-4455-6677-8899-aabbccddeeff";
  const payload = new TextEncoder().encode("hello mfp v2");
  const encoded = encodeBinaryFrame(BinaryFrameKind.UploadChunk, sid, 4096n, payload);
  assert.equal(encoded.byteLength, BINARY_FRAME_HEADER_LEN + payload.byteLength);
  assert.equal(encoded[4], 0x00);
  assert.equal(encoded[5], 0x11);
  assert.equal(encoded[19], 0xff);

  const decoded = decodeBinaryFrame(encoded);
  assert.equal(decoded.header.version, 1);
  assert.equal(decoded.header.kind, BinaryFrameKind.UploadChunk);
  assert.equal(decoded.header.sessionId, sid);
  assert.equal(decoded.header.offset, 4096n);
  assert.equal(new TextDecoder().decode(decoded.payload), "hello mfp v2");

  assert.throws(
    () => decodeBinaryFrame(new Uint8Array(31)),
    (err: unknown) => err instanceof BinaryFrameReadError && err.code === "FrameTooShort",
  );
  assert.throws(
    () => encodeBinaryFrame(BinaryFrameKind.UploadChunk, "00000000-0000-0000-0000-000000000000", 0n, payload),
    (err: unknown) => err instanceof BinaryFrameReadError && err.code === "EmptySessionId",
  );
  assert.throws(
    () => encodeBinaryFrame(BinaryFrameKind.UploadChunk, sid, -1n, payload),
    (err: unknown) => err instanceof BinaryFrameReadError && err.code === "NegativeOffset",
  );
});
