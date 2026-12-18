export const JSONRPC_VERSION = "2.0" as const;

export type RequestId = string | number;

export interface RpcRequest<P extends Record<string, unknown> = Record<string, unknown>> {
  jsonrpc: typeof JSONRPC_VERSION;
  id: RequestId;
  method: string;
  params: P;
}

export interface RpcSuccess<T = unknown> {
  jsonrpc: typeof JSONRPC_VERSION;
  id: RequestId;
  result: T;
}

export type DaemonErrorKind =
  | "validation"
  | "not_found"
  | "conflict"
  | "permission"
  | "storage"
  | "transport"
  | "internal";

export interface OriginMeta {
  id: string;
  version: string;
}

export interface JsonRpcErrorData {
  daemon_error_kind: DaemonErrorKind;
  correlation_id: string;
  daemon_error_code?: string;
  details?: unknown;
  origin_plugin?: OriginMeta;
  execution_owner?: OriginMeta;
}

export interface RpcErrorObject {
  code: number;
  message: string;
  data: JsonRpcErrorData;
}

export interface RpcErrorResponse {
  jsonrpc: typeof JSONRPC_VERSION;
  id: RequestId | null;
  error: RpcErrorObject;
}

export const EVENT_NAMES = [
  "mcsl.event.instance.catalog.changed",
  "mcsl.event.daemon.report",
  "mcsl.event.instance.log",
  "mcsl.event.notification",
  "mcsl.event.runtime.changed",
  "mcsl.event.operation.changed",
  "mcsl.event.lock.changed",
  "mcsl.event.schedule.triggered",
] as const;

export type EventName = (typeof EVENT_NAMES)[number];

export interface EventNotification<D = unknown, M = unknown> {
  jsonrpc: typeof JSONRPC_VERSION;
  method: EventName;
  params: {
    sequence: number;
    timestamp: number;
    cursor?: string;
    meta?: M | null;
    data?: D | null;
  };
}

export interface FileUploadAckNotification {
  jsonrpc: typeof JSONRPC_VERSION;
  method: "mcsl.file.upload.ack";
  params: {
    session_id: string;
    offset: number;
    length: number;
    status: "accepted" | "rejected";
    error?: RpcErrorObject;
  };
}
