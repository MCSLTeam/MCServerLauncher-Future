//! Cross-platform asynchronous process supervision, bounded log ring buffer,
//! and connection-scoped console session manager for `mcsl-daemon`.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use mcsl_core::domain::ObservedProcessState;
use mcsl_protocol::event::{EventKind, WireField};
use serde_json::json;
use uuid::Uuid;

use crate::events::EventHub;

/// Maximum number of log lines retained per managed instance.
pub const MAX_LOG_LINES_PER_INSTANCE: usize = 1000;

/// Snapshot of a managed instance's observed process state and capabilities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSnapshot {
    pub instance_id: Uuid,
    pub pid: Option<u32>,
    pub observed_state: ObservedProcessState,
    pub console_attachable: bool,
    pub log_only_after_restart: bool,
    pub exit_code: Option<i32>,
}

/// Active interactive console session bound to a WebSocket connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleSession {
    pub session_id: Uuid,
    pub instance_id: Uuid,
    pub cols: u16,
    pub rows: u16,
}

struct ManagedProcess {
    pid: Option<u32>,
    observed_state: ObservedProcessState,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    logs: Arc<Mutex<VecDeque<String>>>,
    exit_code: Option<i32>,
}

impl ManagedProcess {
    fn snapshot(&self, instance_id: Uuid) -> ProcessSnapshot {
        ProcessSnapshot {
            instance_id,
            pid: self.pid,
            observed_state: self.observed_state,
            console_attachable: self.observed_state.is_console_attachable(),
            log_only_after_restart: self.observed_state.is_log_only_after_restart(),
            exit_code: self.exit_code,
        }
    }
}

/// Errors produced by [`ProcessManager`] operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessError {
    AlreadyRunning,
    NotRunning,
    ConsoleNotAttachable,
    SessionNotFound,
    SpawnFailed(String),
    Io(String),
}

/// Manages supervised child processes, log streaming, and console sessions.
pub struct ProcessManager {
    processes: Mutex<HashMap<Uuid, ManagedProcess>>,
    sessions: Mutex<HashMap<Uuid, ConsoleSession>>,
    events: Arc<EventHub>,
}

impl ProcessManager {
    pub fn new(events: Arc<EventHub>) -> Self {
        Self {
            processes: Mutex::new(HashMap::new()),
            sessions: Mutex::new(HashMap::new()),
            events,
        }
    }

    /// Register a surviving child process discovered after a daemon restart in `OrphanedLogOnly` mode.
    pub fn register_orphaned_log_only(
        &self,
        instance_id: Uuid,
        pid: u32,
        initial_logs: Vec<String>,
    ) {
        let logs = Arc::new(Mutex::new(VecDeque::from(initial_logs)));
        self.processes.lock().expect("mutex poisoned").insert(
            instance_id,
            ManagedProcess {
                pid: Some(pid),
                observed_state: ObservedProcessState::OrphanedLogOnly,
                child: None,
                stdin: None,
                logs,
                exit_code: None,
            },
        );
    }

    /// Spawn a child process with piped stdin/stdout/stderr and attach a log reader thread.
    pub fn start(
        &self,
        instance_id: Uuid,
        program: &str,
        args: &[String],
        cwd: Option<&str>,
        now_ms_fn: fn() -> i64,
    ) -> Result<ProcessSnapshot, ProcessError> {
        let mut guard = self.processes.lock().expect("mutex poisoned");
        if let Some(existing) = guard.get(&instance_id)
            && matches!(
                existing.observed_state,
                ObservedProcessState::Starting
                    | ObservedProcessState::Running
                    | ObservedProcessState::OrphanedLogOnly
            )
        {
            return Err(ProcessError::AlreadyRunning);
        }

        let mut cmd = Command::new(program);
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }

        let mut child = cmd
            .spawn()
            .map_err(|err| ProcessError::SpawnFailed(err.to_string()))?;
        let pid = child.id();
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let logs = Arc::new(Mutex::new(VecDeque::new()));

        if let Some(out) = stdout {
            let logs_clone = Arc::clone(&logs);
            let events_clone = Arc::clone(&self.events);
            thread::spawn(move || {
                let reader = BufReader::new(out);
                for line in reader.lines().map_while(Result::ok) {
                    push_log(&logs_clone, &line);
                    events_clone.publish(
                        EventKind::InstanceLog,
                        now_ms_fn(),
                        WireField::Present(json!({ "instance_id": instance_id })),
                        WireField::Present(json!({ "log": line })),
                    );
                }
            });
        }

        if let Some(err_stream) = stderr {
            let logs_clone = Arc::clone(&logs);
            let events_clone = Arc::clone(&self.events);
            thread::spawn(move || {
                let reader = BufReader::new(err_stream);
                for line in reader.lines().map_while(Result::ok) {
                    push_log(&logs_clone, &line);
                    events_clone.publish(
                        EventKind::InstanceLog,
                        now_ms_fn(),
                        WireField::Present(json!({ "instance_id": instance_id })),
                        WireField::Present(json!({ "log": line })),
                    );
                }
            });
        }

        let proc_entry = ManagedProcess {
            pid: Some(pid),
            observed_state: ObservedProcessState::Running,
            child: Some(child),
            stdin,
            logs,
            exit_code: None,
        };
        let snap = proc_entry.snapshot(instance_id);
        guard.insert(instance_id, proc_entry);
        Ok(snap)
    }

    /// Poll exit status and return the latest [`ProcessSnapshot`].
    pub fn status(&self, instance_id: Uuid) -> ProcessSnapshot {
        let mut guard = self.processes.lock().expect("mutex poisoned");
        let Some(entry) = guard.get_mut(&instance_id) else {
            return ProcessSnapshot {
                instance_id,
                pid: None,
                observed_state: ObservedProcessState::Stopped,
                console_attachable: false,
                log_only_after_restart: false,
                exit_code: None,
            };
        };

        if let Some(child) = entry.child.as_mut()
            && let Ok(Some(exit)) = child.try_wait()
        {
            entry.exit_code = exit.code();
            entry.observed_state = if exit.success() {
                ObservedProcessState::Stopped
            } else {
                ObservedProcessState::Crashed
            };
            entry.stdin = None;
            entry.child = None;
            entry.pid = None;
        }
        entry.snapshot(instance_id)
    }

    /// Force-terminate a managed process (equivalent to `halt`).
    pub fn halt(&self, instance_id: Uuid) -> Result<ProcessSnapshot, ProcessError> {
        let mut guard = self.processes.lock().expect("mutex poisoned");
        let Some(entry) = guard.get_mut(&instance_id) else {
            return Err(ProcessError::NotRunning);
        };
        if let Some(mut child) = entry.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        entry.stdin = None;
        entry.pid = None;
        entry.observed_state = ObservedProcessState::Stopped;
        let snap = entry.snapshot(instance_id);
        drop(guard);

        self.sessions
            .lock()
            .expect("mutex poisoned")
            .retain(|_, s| s.instance_id != instance_id);
        Ok(snap)
    }

    /// Gracefully stop a process (writes `stop\n` if attachable, then terminates if needed).
    pub fn stop(&self, instance_id: Uuid) -> Result<ProcessSnapshot, ProcessError> {
        let _ = self.send_command(instance_id, "stop");
        self.halt(instance_id)
    }

    /// Send a command line to the process stdin; rejects `OrphanedLogOnly` with `ConsoleNotAttachable`.
    pub fn send_command(&self, instance_id: Uuid, command: &str) -> Result<(), ProcessError> {
        let mut guard = self.processes.lock().expect("mutex poisoned");
        let Some(entry) = guard.get_mut(&instance_id) else {
            return Err(ProcessError::NotRunning);
        };
        if entry.observed_state.is_log_only_after_restart() {
            return Err(ProcessError::ConsoleNotAttachable);
        }
        let Some(stdin) = entry.stdin.as_mut() else {
            return Err(ProcessError::ConsoleNotAttachable);
        };
        writeln!(stdin, "{command}").map_err(|e| ProcessError::Io(e.to_string()))?;
        stdin.flush().map_err(|e| ProcessError::Io(e.to_string()))?;
        Ok(())
    }

    /// Read buffered log lines for an instance (up to `limit` trailing lines).
    pub fn get_logs(&self, instance_id: Uuid, limit: usize) -> Vec<String> {
        let guard = self.processes.lock().expect("mutex poisoned");
        let Some(entry) = guard.get(&instance_id) else {
            return Vec::new();
        };
        let logs = entry.logs.lock().expect("mutex poisoned");
        let len = logs.len();
        let skip = len.saturating_sub(limit.max(1));
        logs.iter().skip(skip).cloned().collect()
    }

    /// Open a connection-scoped console session; rejects `OrphanedLogOnly` with `ConsoleNotAttachable`.
    pub fn open_console(
        &self,
        instance_id: Uuid,
        cols: u16,
        rows: u16,
    ) -> Result<ConsoleSession, ProcessError> {
        let snap = self.status(instance_id);
        if snap.log_only_after_restart || !snap.console_attachable {
            return Err(ProcessError::ConsoleNotAttachable);
        }
        let session = ConsoleSession {
            session_id: Uuid::new_v4(),
            instance_id,
            cols: cols.max(1),
            rows: rows.max(1),
        };
        self.sessions
            .lock()
            .expect("mutex poisoned")
            .insert(session.session_id, session.clone());
        Ok(session)
    }

    /// Resize an active console session.
    pub fn resize_console(
        &self,
        session_id: Uuid,
        cols: u16,
        rows: u16,
    ) -> Result<ConsoleSession, ProcessError> {
        let mut guard = self.sessions.lock().expect("mutex poisoned");
        let session = guard
            .get_mut(&session_id)
            .ok_or(ProcessError::SessionNotFound)?;
        session.cols = cols.max(1);
        session.rows = rows.max(1);
        Ok(session.clone())
    }

    /// Close an active console session.
    pub fn close_console(&self, session_id: Uuid) -> bool {
        self.sessions
            .lock()
            .expect("mutex poisoned")
            .remove(&session_id)
            .is_some()
    }
}

fn push_log(buf: &Arc<Mutex<VecDeque<String>>>, line: &str) {
    let mut guard = buf.lock().expect("mutex poisoned");
    if guard.len() == MAX_LOG_LINES_PER_INSTANCE {
        guard.pop_front();
    }
    guard.push_back(line.to_owned());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn fake_now() -> i64 {
        1_700_000_000_000
    }

    #[test]
    fn orphaned_log_only_blocks_console_open_and_command_send() {
        let events = Arc::new(EventHub::default());
        let mgr = ProcessManager::new(events);
        let id = Uuid::new_v4();
        mgr.register_orphaned_log_only(id, 4242, vec!["boot complete".into()]);

        let snap = mgr.status(id);
        assert_eq!(snap.observed_state, ObservedProcessState::OrphanedLogOnly);
        assert!(!snap.console_attachable);
        assert!(snap.log_only_after_restart);
        assert_eq!(mgr.get_logs(id, 10), vec!["boot complete"]);
        assert_eq!(
            mgr.open_console(id, 80, 24),
            Err(ProcessError::ConsoleNotAttachable)
        );
        assert_eq!(
            mgr.send_command(id, "say hi"),
            Err(ProcessError::ConsoleNotAttachable)
        );
    }

    #[cfg(unix)]
    #[test]
    fn spawns_streams_logs_resizes_and_halts_process() {
        let events = Arc::new(EventHub::default());
        let mgr = ProcessManager::new(events);
        let id = Uuid::new_v4();
        let snap = mgr
            .start(id, "cat", &[], None, fake_now)
            .expect("spawn cat");
        assert!(snap.console_attachable);

        let session = mgr.open_console(id, 80, 24).unwrap();
        let resized = mgr.resize_console(session.session_id, 120, 40).unwrap();
        assert_eq!((resized.cols, resized.rows), (120, 40));

        mgr.send_command(id, "hello-pty").unwrap();
        thread::sleep(Duration::from_millis(80));
        let logs = mgr.get_logs(id, 10);
        assert!(logs.iter().any(|l| l == "hello-pty"), "logs were: {logs:?}");

        assert!(mgr.close_console(session.session_id));
        let halted = mgr.halt(id).unwrap();
        assert_eq!(halted.observed_state, ObservedProcessState::Stopped);
    }
}
