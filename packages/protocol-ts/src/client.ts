import { decodeBinaryFrame, type DecodedBinaryFrame, encodeBinaryFrame, type BinaryFrameKind } from "./frame.js";
import {
  JSONRPC_VERSION,
  type EventName,
  type EventNotification,
  type FileUploadAckNotification,
  type RpcErrorObject,
  type RpcRequest,
} from "./rpc.js";

export class MfpRpcError extends Error {
  readonly error: RpcErrorObject;

  constructor(error: RpcErrorObject) {
    super(error.message);
    this.name = "MfpRpcError";
    this.error = error;
  }
}

export interface MfpClientOptions {
  /** WebSocket URL, e.g. `ws://127.0.0.1:11451/proxy/<daemon_id>/api/v2?token=...` */
  url: string;
  /** Optional custom WebSocket constructor (defaults to global `WebSocket`). */
  WebSocketImpl?: typeof WebSocket;
  /** Maximum binary payload size (default 1 MiB). */
  maxChunkSize?: number;
}

interface PendingRequest {
  resolve: (value: unknown) => void;
  reject: (reason: Error) => void;
}

export type EventListener = (event: EventNotification) => void;
export type UploadAckListener = (ack: FileUploadAckNotification) => void;
export type BinaryListener = (frame: DecodedBinaryFrame) => void;

/**
 * Lightweight framework-agnostic MFP v2 WebSocket client.
 *
 * Uses string request IDs to avoid JavaScript `number` precision loss,
 * supports typed event subscriptions, `mcsl.file.upload.ack`, and 32-byte binary frames.
 */
export class MfpClient {
  private ws: WebSocket | null = null;
  private nextId = 1;
  private readonly pending = new Map<string, PendingRequest>();
  private readonly eventListeners = new Set<EventListener>();
  private readonly uploadAckListeners = new Set<UploadAckListener>();
  private readonly binaryListeners = new Set<BinaryListener>();
  private readonly options: MfpClientOptions;

  constructor(options: MfpClientOptions) {
    this.options = options;
  }

  async connect(): Promise<void> {
    if (this.ws && this.ws.readyState === WebSocket.OPEN) return;
    const WS = this.options.WebSocketImpl ?? globalThis.WebSocket;
    const ws = new WS(this.options.url);
    ws.binaryType = "arraybuffer";

    await new Promise<void>((resolve, reject) => {
      const onOpen = () => {
        ws.removeEventListener("error", onError);
        resolve();
      };
      const onError = () => {
        ws.removeEventListener("open", onOpen);
        reject(new Error(`failed to connect to ${this.options.url}`));
      };
      ws.addEventListener("open", onOpen, { once: true });
      ws.addEventListener("error", onError, { once: true });
    });

    ws.addEventListener("message", (ev) => this.handleMessage(ev.data));
    ws.addEventListener("close", () => this.rejectAllPending(new Error("WebSocket closed")));
    this.ws = ws;
  }

  close(): void {
    this.ws?.close();
    this.ws = null;
  }

  onEvent(listener: EventListener): () => void {
    this.eventListeners.add(listener);
    return () => this.eventListeners.delete(listener);
  }

  onUploadAck(listener: UploadAckListener): () => void {
    this.uploadAckListeners.add(listener);
    return () => this.uploadAckListeners.delete(listener);
  }

  onBinary(listener: BinaryListener): () => void {
    this.binaryListeners.add(listener);
    return () => this.binaryListeners.delete(listener);
  }

  sendBinaryFrame(kind: BinaryFrameKind, sessionId: string, offset: bigint, payload: Uint8Array): void {
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
      throw new Error("MfpClient is not connected");
    }
    const frame = encodeBinaryFrame(kind, sessionId, offset, payload, this.options.maxChunkSize);
    this.ws.send(frame);
  }

  async request<T = unknown, P extends Record<string, unknown> = Record<string, unknown>>(
    method: string,
    params: P = {} as P,
  ): Promise<T> {
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
      throw new Error("MfpClient is not connected");
    }
    const id = String(this.nextId++);
    const envelope: RpcRequest<P> = {
      jsonrpc: JSONRPC_VERSION,
      id,
      method,
      params,
    };

    const promise = new Promise<T>((resolve, reject) => {
      this.pending.set(id, {
        resolve: resolve as (v: unknown) => void,
        reject,
      });
    });
    this.ws.send(JSON.stringify(envelope));
    return promise;
  }

  async subscribe(event: EventName): Promise<{ event: string; subscribed: boolean }> {
    return this.request("mcsl.event.subscribe", { event });
  }

  async unsubscribe(event: EventName): Promise<{ event: string; unsubscribed: boolean }> {
    return this.request("mcsl.event.unsubscribe", { event });
  }

  private handleMessage(data: unknown): void {
    if (data instanceof ArrayBuffer) {
      const frame = decodeBinaryFrame(new Uint8Array(data), this.options.maxChunkSize);
      for (const listener of this.binaryListeners) listener(frame);
      return;
    }
    if (typeof data !== "string") return;

    const msg = JSON.parse(data) as Record<string, unknown>;
    if ("id" in msg && msg.id !== null && msg.id !== undefined) {
      const key = String(msg.id);
      const pending = this.pending.get(key);
      if (!pending) return;
      this.pending.delete(key);
      if ("error" in msg && msg.error) {
        pending.reject(new MfpRpcError(msg.error as RpcErrorObject));
      } else {
        pending.resolve(msg.result);
      }
      return;
    }

    if (msg.method === "mcsl.file.upload.ack") {
      const ack = msg as unknown as FileUploadAckNotification;
      for (const listener of this.uploadAckListeners) listener(ack);
      return;
    }

    if (typeof msg.method === "string") {
      const event = msg as unknown as EventNotification;
      for (const listener of this.eventListeners) listener(event);
    }
  }

  private rejectAllPending(err: Error): void {
    for (const pending of this.pending.values()) pending.reject(err);
    this.pending.clear();
  }
}
