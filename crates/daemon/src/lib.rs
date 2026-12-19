//! mcsl-daemon: single-node authoritative runtime hosting /api/v2,
//! multi-lane priority outbound scheduler, PTY process supervision, and plugin host.

pub mod auth;
pub mod cron;
pub mod dispatcher;
pub mod events;
pub mod file_session;
pub mod monitor;
pub mod plugin_host;
pub mod process;
pub mod scheduler;
pub mod server;
pub mod services;
pub mod workflows;

pub use mcsl_core::PROTOCOL_VERSION;
