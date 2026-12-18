//! Core domain models (Instance, Process, Runtime, Operation, LeaseLock),
//! repository abstractions, and scoped file I/O.

pub mod domain;
pub mod persistence;
pub mod repository;
pub mod scoped_fs;
pub mod sql_store;

pub use mcsl_protocol::PROTOCOL_VERSION;
