//! Cross-platform PTY process supervision powered by `portable-pty`,
//! bounded log ring buffer, and connection-scoped console session manager for `mcsl-daemon`.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::sync::{Arc, Mutex};
use std::thread;

use mcsl_core::domain::ObservedProcessState;
use mcsl_protocol::event::{EventKind, WireField};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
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
    child: Option<Box<dyn Child + Send + Sync>>,
    master: Option<Box<dyn MasterPty + Send>>,
    writer: Option<Box<dyn Write + Send>>,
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

/// Manages supervised child processes on real PTYs, log streaming, and console sessions.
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
                master: None,
                writer: None,
                logs,
                exit_code: None,
            },
        );
    }

    /// Spawn a child process inside a native PTY and attach a log reader thread publishing `mcsl.event.instance.log`.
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

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|err| ProcessError::SpawnFailed(err.to_string()))?;

        let mut cmd = CommandBuilder::new(program);
        for arg in args {
            cmd.arg(arg);
        }
        if let Some(dir) = cwd {
            cmd.cwd(dir);
        }

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|err| ProcessError::SpawnFailed(err.to_string()))?;
        drop(pair.slave);

        let pid = child.process_id();
        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|err| ProcessError::Io(err.to_string()))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|err| ProcessError::Io(err.to_string()))?;

        let logs = Arc::new(Mutex::new(VecDeque::new()));
        let logs_clone = Arc::clone(&logs);
        let events_clone = Arc::clone(&self.events);
        thread::spawn(move || {
            let buf = BufReader::new(reader);
            for raw in buf.lines().map_while(Result::ok) {
                let line = raw.trim_end_matches('\r').to_owned();
                push_log(&logs_clone, &line);
                events_clone.publish(
                    EventKind::InstanceLog,
                    now_ms_fn(),
                    WireField::Present(json!({ "instance_id": instance_id })),
                    WireField::Present(json!({ "log": line })),
                );
            }
        });

        let proc_entry = ManagedProcess {
            pid,
            observed_state: ObservedProcessState::Running,
            child: Some(child),
            master: Some(pair.master),
            writer: Some(writer),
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
            entry.exit_code = Some(exit.exit_code() as i32);
            entry.observed_state = if exit.success() {
                ObservedProcessState::Stopped
            } else {
                ObservedProcessState::Crashed
            };
            entry.writer = None;
            entry.master = None;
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
            if let Ok(exit) = child.wait() {
                entry.exit_code = Some(exit.exit_code() as i32);
            }
        }
        entry.writer = None;
        entry.master = None;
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

    /// Gracefully stop a process (writes `stop\n` if attachable, then terminates).
    pub fn stop(&self, instance_id: Uuid) -> Result<ProcessSnapshot, ProcessError> {
        let _ = self.send_command(instance_id, "stop");
        self.halt(instance_id)
    }

    /// Gracefully terminate all running supervised processes during daemon shutdown.
    pub fn shutdown_all(&self) {
        let ids: Vec<Uuid> = {
            let guard = self.processes.lock().expect("mutex poisoned");
            guard
                .iter()
                .filter(|(_, p)| p.child.is_some())
                .map(|(id, _)| *id)
                .collect()
        };
        for id in ids {
            let _ = self.stop(id);
        }
    }

    /// Send a command line to the process PTY; rejects `OrphanedLogOnly` with `ConsoleNotAttachable`.
    pub fn send_command(&self, instance_id: Uuid, command: &str) -> Result<(), ProcessError> {
        let mut guard = self.processes.lock().expect("mutex poisoned");
        let Some(entry) = guard.get_mut(&instance_id) else {
            return Err(ProcessError::NotRunning);
        };
        if entry.observed_state.is_log_only_after_restart() {
            return Err(ProcessError::ConsoleNotAttachable);
        }
        let Some(writer) = entry.writer.as_mut() else {
            return Err(ProcessError::ConsoleNotAttachable);
        };
        writeln!(writer, "{command}").map_err(|e| ProcessError::Io(e.to_string()))?;
        writer
            .flush()
            .map_err(|e| ProcessError::Io(e.to_string()))?;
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
        let cols = cols.max(1);
        let rows = rows.max(1);
        if let Some(entry) = self
            .processes
            .lock()
            .expect("mutex poisoned")
            .get(&instance_id)
            && let Some(master) = &entry.master
        {
            let _ = master.resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            });
        }
        let session = ConsoleSession {
            session_id: Uuid::new_v4(),
            instance_id,
            cols,
            rows,
        };
        self.sessions
            .lock()
            .expect("mutex poisoned")
            .insert(session.session_id, session.clone());
        Ok(session)
    }

    /// Resize an active console session and propagate the new size to the real PTY.
    pub fn resize_console(
        &self,
        session_id: Uuid,
        cols: u16,
        rows: u16,
    ) -> Result<ConsoleSession, ProcessError> {
        let cols = cols.max(1);
        let rows = rows.max(1);
        let instance_id = {
            let mut guard = self.sessions.lock().expect("mutex poisoned");
            let session = guard
                .get_mut(&session_id)
                .ok_or(ProcessError::SessionNotFound)?;
            session.cols = cols;
            session.rows = rows;
            session.instance_id
        };
        if let Some(entry) = self
            .processes
            .lock()
            .expect("mutex poisoned")
            .get(&instance_id)
            && let Some(master) = &entry.master
        {
            master
                .resize(PtySize {
                    rows,
                    cols,
                    pixel_width: 0,
                    pixel_height: 0,
                })
                .map_err(|e| ProcessError::Io(e.to_string()))?;
        }
        self.sessions
            .lock()
            .expect("mutex poisoned")
            .get(&session_id)
            .cloned()
            .ok_or(ProcessError::SessionNotFound)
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
        thread::sleep(Duration::from_millis(120));
        let logs = mgr.get_logs(id, 10);
        assert!(
            logs.iter().any(|l| l.contains("hello-pty")),
            "logs were: {logs:?}"
        );

        assert!(mgr.close_console(session.session_id));
        let halted = mgr.halt(id).unwrap();
        assert_eq!(halted.observed_state, ObservedProcessState::Stopped);
    }
}
