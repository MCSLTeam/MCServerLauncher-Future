//! Chunked file upload session coordinator enforcing sequential offsets,
//! `max_chunk_size`, atomic commit on close, and `mcsl.file.upload.ack` notifications.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use mcsl_protocol::frame::DEFAULT_MAX_CHUNK_SIZE;
use mcsl_protocol::rpc::{
    DaemonErrorKind, FileUploadAckNotification, JsonRpcErrorData, RpcErrorObject,
    daemon_error_code, error_code,
};
use uuid::Uuid;

struct UploadSession {
    target_path: PathBuf,
    staging_path: PathBuf,
    expected_offset: i64,
    max_chunk_size: usize,
    file: File,
}

/// Manages active chunked upload sessions for `mcsl-daemon`.
pub struct FileSessionManager {
    sessions: Mutex<HashMap<Uuid, UploadSession>>,
}

impl Default for FileSessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl FileSessionManager {
    pub fn new() -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
        }
    }

    /// Open a new staged upload session targeting `target_path`.
    pub fn open_upload(
        &self,
        target_path: PathBuf,
        max_chunk_size: Option<usize>,
    ) -> std::io::Result<(Uuid, usize)> {
        let session_id = Uuid::new_v4();
        let max_chunk = max_chunk_size
            .unwrap_or(DEFAULT_MAX_CHUNK_SIZE)
            .clamp(1, DEFAULT_MAX_CHUNK_SIZE);

        if let Some(parent) = target_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let staging_path = target_path.with_extension(format!("mcsl-upload-{session_id}.part"));
        let file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&staging_path)?;

        let mut guard = self.sessions.lock().expect("mutex poisoned");
        guard.insert(
            session_id,
            UploadSession {
                target_path,
                staging_path,
                expected_offset: 0,
                max_chunk_size: max_chunk,
                file,
            },
        );
        Ok((session_id, max_chunk))
    }

    /// Append a validated `UploadChunk` payload and return the corresponding `mcsl.file.upload.ack`.
    pub fn write_chunk(
        &self,
        session_id: Uuid,
        offset: i64,
        payload: &[u8],
    ) -> FileUploadAckNotification {
        let length = payload.len() as u32;
        let mut guard = self.sessions.lock().expect("mutex poisoned");
        let Some(session) = guard.get_mut(&session_id) else {
            return rejected_ack(
                session_id,
                offset,
                length,
                error_code::NOT_FOUND,
                "upload session not found",
                DaemonErrorKind::NotFound,
                daemon_error_code::SESSION_NOT_FOUND,
            );
        };

        if payload.len() > session.max_chunk_size {
            return rejected_ack(
                session_id,
                offset,
                length,
                error_code::TRANSPORT_ERROR,
                "chunk exceeds session max_chunk_size",
                DaemonErrorKind::Transport,
                daemon_error_code::TRANSPORT_FRAME_INVALID,
            );
        }

        if offset != session.expected_offset {
            return rejected_ack(
                session_id,
                offset,
                length,
                error_code::CONFLICT,
                format!(
                    "expected chunk offset {}, got {offset}",
                    session.expected_offset
                ),
                DaemonErrorKind::Transport,
                daemon_error_code::TRANSPORT_FRAME_INVALID,
            );
        }

        if let Err(err) = session.file.write_all(payload) {
            return rejected_ack(
                session_id,
                offset,
                length,
                error_code::STORAGE_ERROR,
                format!("failed to stage chunk: {err}"),
                DaemonErrorKind::Storage,
                daemon_error_code::STORAGE_IO_ERROR,
            );
        }

        session.expected_offset += payload.len() as i64;
        FileUploadAckNotification::accepted(session_id, offset, length)
    }

    /// Atomically commit a staged upload session to its final target path.
    pub fn close_upload(&self, session_id: Uuid) -> Result<i64, &'static str> {
        let mut guard = self.sessions.lock().expect("mutex poisoned");
        let session = guard
            .remove(&session_id)
            .ok_or("upload session not found")?;
        session
            .file
            .sync_all()
            .map_err(|_| "failed to flush staged upload")?;
        let total = session.expected_offset;
        drop(session.file);
        fs::rename(&session.staging_path, &session.target_path)
            .map_err(|_| "failed to commit staged upload")?;
        Ok(total)
    }

    /// Cancel an active upload session and remove its staged temp file.
    pub fn cancel_upload(&self, session_id: Uuid) -> bool {
        let mut guard = self.sessions.lock().expect("mutex poisoned");
        let Some(session) = guard.remove(&session_id) else {
            return false;
        };
        drop(session.file);
        let _ = fs::remove_file(&session.staging_path);
        true
    }
}

fn rejected_ack(
    session_id: Uuid,
    offset: i64,
    length: u32,
    code: i32,
    message: impl Into<String>,
    kind: DaemonErrorKind,
    app_code: impl Into<String>,
) -> FileUploadAckNotification {
    FileUploadAckNotification::rejected(
        session_id,
        offset,
        length,
        RpcErrorObject::new(
            code,
            message,
            JsonRpcErrorData::new(kind, Uuid::new_v4().to_string()).with_code(app_code),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcsl_protocol::rpc::UploadAckStatus;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_target(label: &str) -> (PathBuf, PathBuf) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("mcsl_upload_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("world.zip");
        (dir, target)
    }

    #[test]
    fn stages_validates_offset_and_commits_atomically() {
        let (dir, target) = temp_target("commit");
        let mgr = FileSessionManager::new();
        let (sid, max_chunk) = mgr.open_upload(target.clone(), Some(1024)).unwrap();
        assert_eq!(max_chunk, 1024);

        let ack1 = mgr.write_chunk(sid, 0, b"hello ");
        assert_eq!(ack1.params.status, UploadAckStatus::Accepted);

        let bad_offset = mgr.write_chunk(sid, 99, b"bad");
        assert_eq!(bad_offset.params.status, UploadAckStatus::Rejected);

        let ack2 = mgr.write_chunk(sid, 6, b"world");
        assert_eq!(ack2.params.status, UploadAckStatus::Accepted);

        let total = mgr.close_upload(sid).unwrap();
        assert_eq!(total, 11);
        assert_eq!(fs::read(&target).unwrap(), b"hello world");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancel_removes_staged_file() {
        let (dir, target) = temp_target("cancel");
        let mgr = FileSessionManager::new();
        let (sid, _) = mgr.open_upload(target.clone(), None).unwrap();
        let _ = mgr.write_chunk(sid, 0, b"partial");
        assert!(mgr.cancel_upload(sid));
        assert!(!target.exists());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&dir);
    }
}
