//! mcsl-client: IAM/RBAC, node registry, transparent WebSocket relay
//! (/proxy/{daemon_id}/api/v2 with TOFU pinning), and embedded static WebUI hosting.

pub mod registry;
pub mod server;
pub mod tofu;

pub use mcsl_protocol::PROTOCOL_VERSION;
