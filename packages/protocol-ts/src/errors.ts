/** Standard JSON-RPC 2.0 and MFP v2 server error codes. */
export const RpcErrorCode = {
  ParseError: -32700,
  InvalidRequest: -32600,
  MethodNotFound: -32601,
  InvalidParams: -32602,
  InternalError: -32603,
  PermissionDenied: -32001,
  NotFound: -32002,
  Conflict: -32003,
  StorageError: -32004,
  TransportError: -32005,
  RateLimited: -32006,
} as const;

export type RpcErrorCode = (typeof RpcErrorCode)[keyof typeof RpcErrorCode];

/** Stable application-level `daemon_error_code` constants. */
export const DaemonErrorCode = {
  RpcMethodNotFound: "RPC_METHOD_NOT_FOUND",
  PermissionDenied: "PERMISSION_DENIED",
  ResourceNotFound: "RESOURCE_NOT_FOUND",
  VersionConflict: "VERSION_CONFLICT",
  InvalidState: "INVALID_STATE",
  ConsoleNotAttachable: "CONSOLE_NOT_ATTACHABLE",
  PathOutOfBoundary: "PATH_OUT_OF_BOUNDARY",
  SessionNotFound: "SESSION_NOT_FOUND",
  SessionExpired: "SESSION_EXPIRED",
  PlanExpired: "PLAN_EXPIRED",
  PlanHashMismatch: "PLAN_HASH_MISMATCH",
  IdempotencyConflict: "IDEMPOTENCY_CONFLICT",
  RateLimited: "RATE_LIMITED",
  StorageIoError: "STORAGE_IO_ERROR",
  TransportFrameInvalid: "TRANSPORT_FRAME_INVALID",
  InternalError: "INTERNAL_ERROR",
} as const;

export type DaemonErrorCode = (typeof DaemonErrorCode)[keyof typeof DaemonErrorCode];
