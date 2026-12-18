//! JSON-RPC 2.0 envelope types, error model, and `mcsl.file.upload.ack` notification.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use serde_json::{Map, Value};
use uuid::Uuid;

/// Required JSON-RPC protocol version string.
pub const JSONRPC_VERSION: &str = "2.0";

/// Standard JSON-RPC 2.0 error codes.
pub mod error_code {
    pub const PARSE_ERROR: i32 = -32700;
    pub const INVALID_REQUEST: i32 = -32600;
    pub const METHOD_NOT_FOUND: i32 = -32601;
    pub const INVALID_PARAMS: i32 = -32602;
    pub const INTERNAL_ERROR: i32 = -32603;

    // Implementation-defined server error range (-32001 ..= -32099)
    pub const PERMISSION_DENIED: i32 = -32001;
    pub const NOT_FOUND: i32 = -32002;
    pub const CONFLICT: i32 = -32003;
    pub const STORAGE_ERROR: i32 = -32004;
    pub const TRANSPORT_ERROR: i32 = -32005;
    pub const RATE_LIMITED: i32 = -32006;
}

/// Stable application-level `daemon_error_code` identifiers.
pub mod daemon_error_code {
    pub const RPC_METHOD_NOT_FOUND: &str = "RPC_METHOD_NOT_FOUND";
    pub const PERMISSION_DENIED: &str = "PERMISSION_DENIED";
    pub const RESOURCE_NOT_FOUND: &str = "RESOURCE_NOT_FOUND";
    pub const VERSION_CONFLICT: &str = "VERSION_CONFLICT";
    pub const INVALID_STATE: &str = "INVALID_STATE";
    pub const CONSOLE_NOT_ATTACHABLE: &str = "CONSOLE_NOT_ATTACHABLE";
    pub const PATH_OUT_OF_BOUNDARY: &str = "PATH_OUT_OF_BOUNDARY";
    pub const SESSION_NOT_FOUND: &str = "SESSION_NOT_FOUND";
    pub const SESSION_EXPIRED: &str = "SESSION_EXPIRED";
    pub const PLAN_EXPIRED: &str = "PLAN_EXPIRED";
    pub const PLAN_HASH_MISMATCH: &str = "PLAN_HASH_MISMATCH";
    pub const IDEMPOTENCY_CONFLICT: &str = "IDEMPOTENCY_CONFLICT";
    pub const RATE_LIMITED: &str = "RATE_LIMITED";
    pub const STORAGE_IO_ERROR: &str = "STORAGE_IO_ERROR";
    pub const TRANSPORT_FRAME_INVALID: &str = "TRANSPORT_FRAME_INVALID";
    pub const INTERNAL_ERROR: &str = "INTERNAL_ERROR";
}

/// JSON-RPC 2.0 request/response identifier.
///
/// Per MFP v2 Appendix A.6, `id` must be either a string or a signed 64-bit integer.
/// `null`, floating-point numbers, booleans, arrays, and objects are rejected.
#[derive(Debug, Clone, PartialEq, Eq, Hash, JsonSchema)]
#[serde(untagged)]
pub enum RequestId {
    String(String),
    Integer(i64),
}

impl Serialize for RequestId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::String(s) => serializer.serialize_str(s),
            Self::Integer(n) => serializer.serialize_i64(*n),
        }
    }
}

impl<'de> Deserialize<'de> for RequestId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        match value {
            Value::String(s) => Ok(Self::String(s)),
            Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    Ok(Self::Integer(i))
                } else {
                    Err(de::Error::custom(
                        "JSON-RPC id number must be a signed 64-bit integer",
                    ))
                }
            }
            _ => Err(de::Error::custom(
                "JSON-RPC id must be a string or signed 64-bit integer",
            )),
        }
    }
}

/// Default `"2.0"` helper for serde.
fn default_jsonrpc() -> String {
    JSONRPC_VERSION.to_owned()
}

/// Incoming JSON-RPC 2.0 request envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RpcRequest {
    pub jsonrpc: String,
    pub id: RequestId,
    pub method: String,
    #[serde(default)]
    pub params: Map<String, Value>,
}

impl RpcRequest {
    /// Construct a new MFP v2 JSON-RPC 2.0 request.
    pub fn new(id: RequestId, method: impl Into<String>, params: Map<String, Value>) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_owned(),
            id,
            method: method.into(),
            params,
        }
    }

    /// Validate that `jsonrpc == "2.0"` and `method` is non-empty.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.jsonrpc != JSONRPC_VERSION {
            return Err("jsonrpc must be \"2.0\"");
        }
        if self.method.trim().is_empty() {
            return Err("method must not be empty");
        }
        Ok(())
    }
}

/// Successful JSON-RPC 2.0 response envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RpcSuccess<T = Value> {
    #[serde(default = "default_jsonrpc")]
    pub jsonrpc: String,
    pub id: RequestId,
    pub result: T,
}

impl<T> RpcSuccess<T> {
    pub fn new(id: RequestId, result: T) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_owned(),
            id,
            result,
        }
    }
}

/// Error classification returned in `error.data.daemon_error_kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DaemonErrorKind {
    Validation,
    NotFound,
    Conflict,
    Permission,
    Storage,
    Transport,
    Internal,
}

/// Plugin/execution origin metadata attached to [`JsonRpcErrorData`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OriginMeta {
    pub id: String,
    pub version: String,
}

/// Structured error payload stored in `error.data`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct JsonRpcErrorData {
    pub daemon_error_kind: DaemonErrorKind,
    pub correlation_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub daemon_error_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin_plugin: Option<OriginMeta>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub execution_owner: Option<OriginMeta>,
}

impl JsonRpcErrorData {
    pub fn new(kind: DaemonErrorKind, correlation_id: impl Into<String>) -> Self {
        Self {
            daemon_error_kind: kind,
            correlation_id: correlation_id.into(),
            daemon_error_code: None,
            details: None,
            origin_plugin: None,
            execution_owner: None,
        }
    }

    pub fn with_code(mut self, code: impl Into<String>) -> Self {
        self.daemon_error_code = Some(code.into());
        self
    }

    pub fn with_details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }
}

/// JSON-RPC 2.0 error object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RpcErrorObject {
    pub code: i32,
    pub message: String,
    pub data: JsonRpcErrorData,
}

impl RpcErrorObject {
    pub fn new(code: i32, message: impl Into<String>, data: JsonRpcErrorData) -> Self {
        Self {
            code,
            message: message.into(),
            data,
        }
    }
}

/// Failed JSON-RPC 2.0 response envelope.
///
/// `id` is `Option<RequestId>` solely so parse errors (`-32700`) can serialize `"id": null`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RpcErrorResponse {
    #[serde(default = "default_jsonrpc")]
    pub jsonrpc: String,
    pub id: Option<RequestId>,
    pub error: RpcErrorObject,
}

impl RpcErrorResponse {
    pub fn new(id: Option<RequestId>, error: RpcErrorObject) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_owned(),
            id,
            error,
        }
    }
}

/// Status of a connection-scoped `mcsl.file.upload.ack` control notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UploadAckStatus {
    Accepted,
    Rejected,
}

/// Parameters for the connection-owned `mcsl.file.upload.ack` notification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FileUploadAckParams {
    pub session_id: Uuid,
    pub offset: i64,
    pub length: u32,
    pub status: UploadAckStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcErrorObject>,
}

/// Full JSON-RPC notification envelope for `mcsl.file.upload.ack`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FileUploadAckNotification {
    #[serde(default = "default_jsonrpc")]
    pub jsonrpc: String,
    pub method: String,
    pub params: FileUploadAckParams,
}

impl FileUploadAckNotification {
    pub const METHOD: &'static str = "mcsl.file.upload.ack";

    pub fn accepted(session_id: Uuid, offset: i64, length: u32) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_owned(),
            method: Self::METHOD.to_owned(),
            params: FileUploadAckParams {
                session_id,
                offset,
                length,
                status: UploadAckStatus::Accepted,
                error: None,
            },
        }
    }

    pub fn rejected(session_id: Uuid, offset: i64, length: u32, error: RpcErrorObject) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_owned(),
            method: Self::METHOD.to_owned(),
            params: FileUploadAckParams {
                session_id,
                offset,
                length,
                status: UploadAckStatus::Rejected,
                error: Some(error),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn request_id_accepts_string_and_i64_only() {
        let s: RequestId = serde_json::from_str("\"req-1\"").unwrap();
        assert_eq!(s, RequestId::String("req-1".into()));

        let i: RequestId = serde_json::from_str("42").unwrap();
        assert_eq!(i, RequestId::Integer(42));

        assert!(serde_json::from_str::<RequestId>("null").is_err());
        assert!(serde_json::from_str::<RequestId>("1.5").is_err());
        assert!(serde_json::from_str::<RequestId>("true").is_err());
    }

    #[test]
    fn error_response_matches_spec_shape() {
        let resp = RpcErrorResponse::new(
            Some(RequestId::String("request-1".into())),
            RpcErrorObject::new(
                error_code::METHOD_NOT_FOUND,
                "Method not found",
                JsonRpcErrorData::new(DaemonErrorKind::NotFound, "corr-1")
                    .with_code(daemon_error_code::RPC_METHOD_NOT_FOUND),
            ),
        );
        let value = serde_json::to_value(&resp).unwrap();
        assert_eq!(value["jsonrpc"], "2.0");
        assert_eq!(value["id"], "request-1");
        assert_eq!(value["error"]["code"], -32601);
        assert_eq!(value["error"]["data"]["daemon_error_kind"], "not_found");
        assert_eq!(
            value["error"]["data"]["daemon_error_code"],
            "RPC_METHOD_NOT_FOUND"
        );
        assert!(value["error"]["data"].get("details").is_none());
    }

    #[test]
    fn upload_ack_omits_error_when_accepted() {
        let ack = FileUploadAckNotification::accepted(Uuid::nil(), 0, 1024);
        let value = serde_json::to_value(&ack).unwrap();
        assert_eq!(value["method"], "mcsl.file.upload.ack");
        assert_eq!(value["params"]["status"], "accepted");
        assert!(value["params"].get("error").is_none());

        let parsed: FileUploadAckNotification = serde_json::from_value(json!({
            "jsonrpc": "2.0",
            "method": "mcsl.file.upload.ack",
            "params": {
                "session_id": "00112233-4455-6677-8899-aabbccddeeff",
                "offset": 1024,
                "length": 512,
                "status": "rejected",
                "error": {
                    "code": -32005,
                    "message": "offset mismatch",
                    "data": {
                        "daemon_error_kind": "transport",
                        "correlation_id": "corr-2",
                        "daemon_error_code": "TRANSPORT_FRAME_INVALID"
                    }
                }
            }
        }))
        .unwrap();
        assert_eq!(parsed.params.status, UploadAckStatus::Rejected);
        assert!(parsed.params.error.is_some());
    }
}
