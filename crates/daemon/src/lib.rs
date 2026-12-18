//! mcsl-daemon: single-node authoritative runtime hosting /api/v2,
//! multi-lane priority outbound scheduler, process verification, and plugin runtime.

pub mod auth;
pub mod dispatcher;
pub mod events;
pub mod file_session;
pub mod process;
pub mod scheduler;
pub mod server;
pub mod services;
pub mod workflows;

pub use mcsl_core::PROTOCOL_VERSION;
