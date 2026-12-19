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
import { MfpClient, type MfpGapDetectedEvent } from "./client.ts";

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

class FakeWebSocket extends EventTarget {
  static instances: FakeWebSocket[] = [];
  static OPEN = 1;
  static CLOSED = 3;
  readyState = 0;
  binaryType = "arraybuffer";
  sent: string[] = [];
  private onSend?: (ws: FakeWebSocket, raw: string) => void;

  constructor(_url: string, onSend?: (ws: FakeWebSocket, raw: string) => void) {
    super();
    this.onSend = onSend;
    FakeWebSocket.instances.push(this);
    queueMicrotask(() => {
      this.readyState = FakeWebSocket.OPEN;
      this.dispatchEvent(new Event("open"));
    });
  }

  send(data: string | Uint8Array): void {
    if (typeof data === "string") {
      this.sent.push(data);
      this.onSend?.(this, data);
    }
  }

  close(): void {
    if (this.readyState === FakeWebSocket.CLOSED) return;
    this.readyState = FakeWebSocket.CLOSED;
    this.dispatchEvent(new Event("close"));
  }

  emitMessage(payload: unknown): void {
    this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify(payload) }));
  }
}

test("MfpClient auto-reconnects, resubscribes, replays missed events, and notifies on gap_detected", async () => {
  FakeWebSocket.instances = [];
  const states: string[] = [];
  const received: string[] = [];
  const gaps: MfpGapDetectedEvent[] = [];
  let replayCallCount = 0;

  class RoutedFakeWs extends FakeWebSocket {
    constructor(url: string) {
      super(url, (ws, raw) => {
        const req = JSON.parse(raw) as { id: string; method: string; params: Record<string, unknown> };
        if (req.method === "mcsl.event.subscribe") {
          queueMicrotask(() =>
            ws.emitMessage({ jsonrpc: "2.0", id: req.id, result: { event: req.params.event, subscribed: true } }),
          );
          return;
        }
        if (req.method === "mcsl.event.replay") {
          replayCallCount += 1;
          if (replayCallCount === 1) {
            queueMicrotask(() =>
              ws.emitMessage({
                jsonrpc: "2.0",
                id: req.id,
                result: {
                  gap_detected: false,
                  events: [
                    {
                      jsonrpc: "2.0",
                      method: "mcsl.event.instance.catalog.changed",
                      params: { sequence: 5, payload: { op: "upsert" } },
                    },
                  ],
                },
              }),
            );
          } else {
            queueMicrotask(() =>
              ws.emitMessage({
                jsonrpc: "2.0",
                id: req.id,
                result: { gap_detected: true, latest_sequence: 42, events: [] },
              }),
            );
          }
        }
      });
    }
  }

  const client = new MfpClient({
    url: "ws://example.invalid/api/v2",
    WebSocketImpl: RoutedFakeWs as unknown as typeof WebSocket,
    autoReconnect: true,
    initialReconnectDelayMs: 10,
    maxReconnectDelayMs: 40,
    onStateChange: (s) => states.push(s),
    onGapDetected: (g) => gaps.push(g),
  });

  client.onEvent((ev) => {
    const seq = (ev.params as { sequence?: number }).sequence;
    received.push(`${ev.method}:${seq}`);
  });

  await client.connect();
  await client.subscribe("mcsl.event.instance.catalog.changed");
  FakeWebSocket.instances[0].emitMessage({
    jsonrpc: "2.0",
    method: "mcsl.event.instance.catalog.changed",
    params: { sequence: 2 },
  });
  assert.equal(client.getLastSequence("mcsl.event.instance.catalog.changed"), 2);

  // First unexpected drop triggers reconnect -> resubscribe -> replay (no gap)
  FakeWebSocket.instances[0].close();
  await new Promise((r) => setTimeout(r, 80));
  assert.equal(FakeWebSocket.instances.length, 2);
  assert.equal(client.getLastSequence("mcsl.event.instance.catalog.changed"), 5);
  assert.deepEqual(received, [
    "mcsl.event.instance.catalog.changed:2",
    "mcsl.event.instance.catalog.changed:5",
  ]);
  assert.equal(gaps.length, 0);

  // Second unexpected drop triggers replay with gap_detected: true
  FakeWebSocket.instances[1].close();
  await new Promise((r) => setTimeout(r, 80));
  assert.equal(FakeWebSocket.instances.length, 3);
  assert.equal(gaps.length, 1);
  assert.equal(gaps[0].event, "mcsl.event.instance.catalog.changed");
  assert.equal(gaps[0].afterSequence, 5);
  assert.equal(client.getLastSequence("mcsl.event.instance.catalog.changed"), 42);

  client.close();
  assert.ok(states.includes("reconnecting"));
  assert.equal(client.connectionState, "closed");
});
