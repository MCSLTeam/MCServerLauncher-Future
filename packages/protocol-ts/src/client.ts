import { decodeBinaryFrame, type DecodedBinaryFrame, encodeBinaryFrame, type BinaryFrameKind } from "./frame.ts";
import {
  JSONRPC_VERSION,
  type EventName,
  type EventNotification,
  type FileUploadAckNotification,
  type RpcErrorObject,
  type RpcRequest,
} from "./rpc.ts";

export class MfpRpcError extends Error {
  readonly error: RpcErrorObject;

  constructor(error: RpcErrorObject) {
    super(error.message);
    this.name = "MfpRpcError";
    this.error = error;
  }
}

export type MfpConnectionState = "idle" | "connecting" | "connected" | "reconnecting" | "closed";

export interface MfpGapDetectedEvent {
  event: EventName;
  afterSequence: number;
  replayResponse: unknown;
}

export interface MfpClientOptions {
  /** WebSocket URL, e.g. `ws://127.0.0.1:11451/proxy/<daemon_id>/api/v2?token=...` */
  url: string;
  /** Optional custom WebSocket constructor (defaults to global `WebSocket`). */
  WebSocketImpl?: typeof WebSocket;
  /** Maximum binary payload size (default 1 MiB). */
  maxChunkSize?: number;
  /** Automatically reconnect with exponential backoff after unexpected disconnects. */
  autoReconnect?: boolean;
  /** Base reconnect delay in milliseconds (default 500ms). */
  initialReconnectDelayMs?: number;
  /** Maximum reconnect delay cap in milliseconds (default 30_000ms). */
  maxReconnectDelayMs?: number;
  /** Optional hook notified when connection state changes. */
  onStateChange?: (state: MfpConnectionState) => void;
  /** Optional hook invoked when `mcsl.event.replay` reports `gap_detected: true`. */
  onGapDetected?: (info: MfpGapDetectedEvent) => void;
}

interface PendingRequest {
  resolve: (value: unknown) => void;
  reject: (reason: Error) => void;
}

export type EventListener = (event: EventNotification) => void;
export type UploadAckListener = (ack: FileUploadAckNotification) => void;
export type BinaryListener = (frame: DecodedBinaryFrame) => void;

interface ReplayResult {
  events?: EventNotification[];
  gap_detected?: boolean;
  latest_sequence?: number;
}

/**
 * Lightweight framework-agnostic MFP v2 WebSocket client.
 *
 * Uses string request IDs to avoid JavaScript `number` precision loss,
 * supports typed event subscriptions, `mcsl.file.upload.ack`, 32-byte binary frames,
 * exponential-backoff auto-reconnect, automatic resubscription, and replay gap detection.
 */
export class MfpClient {
  private ws: WebSocket | null = null;
  private nextId = 1;
  private readonly pending = new Map<string, PendingRequest>();
  private readonly eventListeners = new Set<EventListener>();
  private readonly uploadAckListeners = new Set<UploadAckListener>();
  private readonly binaryListeners = new Set<BinaryListener>();
  private readonly subscribedEvents = new Set<EventName>();
  private readonly lastSequenceByEvent = new Map<EventName, number>();
  private readonly options: MfpClientOptions;
  private state: MfpConnectionState = "idle";
  private manuallyClosed = false;
  private reconnectAttempts = 0;
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private hasConnectedOnce = false;

  constructor(options: MfpClientOptions) {
    this.options = options;
  }

  get connectionState(): MfpConnectionState {
    return this.state;
  }

  get isConnected(): boolean {
    return this.ws !== null && this.ws.readyState === WebSocket.OPEN;
  }

  getLastSequence(event: EventName): number {
    return this.lastSequenceByEvent.get(event) ?? 0;
  }

  private setState(next: MfpConnectionState): void {
    if (this.state === next) return;
    this.state = next;
    this.options.onStateChange?.(next);
  }

  private clearReconnectTimer(): void {
    if (this.reconnectTimer !== null) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
  }

  private scheduleReconnect(): void {
    if (!this.options.autoReconnect || this.manuallyClosed) return;
    this.clearReconnectTimer();
    const base = this.options.initialReconnectDelayMs ?? 500;
    const cap = this.options.maxReconnectDelayMs ?? 30_000;
    const delay = Math.min(cap, base * 2 ** this.reconnectAttempts);
    this.reconnectAttempts += 1;
    this.setState("reconnecting");
    this.reconnectTimer = setTimeout(() => {
      this.reconnectTimer = null;
      if (this.manuallyClosed) return;
      this.connect().catch(() => {
        this.scheduleReconnect();
      });
    }, delay);
  }

  async connect(): Promise<void> {
    if (this.ws && this.ws.readyState === WebSocket.OPEN) return;
    this.manuallyClosed = false;
    this.clearReconnectTimer();
    this.setState(this.hasConnectedOnce ? "reconnecting" : "connecting");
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
    ws.addEventListener("close", () => {
      if (this.ws === ws) {
        this.ws = null;
      }
      this.rejectAllPending(new Error("WebSocket closed"));
      if (this.manuallyClosed) {
        this.setState("closed");
      } else {
        this.scheduleReconnect();
      }
    });

    const isReconnect = this.hasConnectedOnce;
    this.hasConnectedOnce = true;
    this.reconnectAttempts = 0;
    this.ws = ws;
    this.setState("connected");

    if (isReconnect && this.subscribedEvents.size > 0) {
      await this.resubscribeAndReplay();
    }
  }

  private async resubscribeAndReplay(): Promise<void> {
    for (const event of this.subscribedEvents) {
      const afterSequence = this.lastSequenceByEvent.get(event) ?? 0;
      await this.request("mcsl.event.subscribe", { event });
      const replay = await this.request<ReplayResult>("mcsl.event.replay", {
        event,
        after_sequence: afterSequence,
      });
      if (replay?.gap_detected) {
        this.options.onGapDetected?.({
          event,
          afterSequence,
          replayResponse: replay,
        });
        if (typeof replay.latest_sequence === "number") {
          this.lastSequenceByEvent.set(event, replay.latest_sequence);
        }
        continue;
      }
      if (Array.isArray(replay?.events)) {
        for (const item of replay.events) {
          this.recordEventSequence(item);
          for (const listener of this.eventListeners) listener(item);
        }
      }
    }
  }

  private recordEventSequence(event: EventNotification): void {
    const seq = (event.params as { sequence?: unknown } | undefined)?.sequence;
    if (typeof seq === "number" && Number.isFinite(seq)) {
      const key = event.method as EventName;
      const prev = this.lastSequenceByEvent.get(key) ?? 0;
      if (seq > prev) {
        this.lastSequenceByEvent.set(key, seq);
      }
    }
  }

  close(): void {
    this.manuallyClosed = true;
    this.clearReconnectTimer();
    this.ws?.close();
    this.ws = null;
    this.setState("closed");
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
    this.subscribedEvents.add(event);
    return this.request("mcsl.event.subscribe", { event });
  }

  async unsubscribe(event: EventName): Promise<{ event: string; unsubscribed: boolean }> {
    this.subscribedEvents.delete(event);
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
      this.recordEventSequence(event);
      for (const listener of this.eventListeners) listener(event);
    }
  }

  private rejectAllPending(err: Error): void {
    for (const pending of this.pending.values()) pending.reject(err);
    this.pending.clear();
  }
}
