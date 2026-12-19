//! Minimal out-of-process plugin host manager honoring `mcsl-plugin-sdk` manifests.

use std::collections::HashMap;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use mcsl_plugin_sdk::PluginManifest;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct PluginStatus {
    pub id: String,
    pub name: String,
    pub version: String,
    pub running: bool,
    pub pid: Option<u32>,
    pub exit_code: Option<i32>,
}

struct HostedPlugin {
    manifest: PluginManifest,
    child: Option<Child>,
    last_exit_code: Option<i32>,
}

/// Manages lifecycle and health checks for out-of-process plugin executables.
#[derive(Default)]
pub struct PluginHost {
    plugins: Mutex<HashMap<String, HostedPlugin>>,
}

impl PluginHost {
    pub fn new() -> Self {
        Self::default()
    }

    /// Validate `manifest` and spawn `program` with `args` as an isolated child process.
    pub fn start_plugin(
        &self,
        manifest: PluginManifest,
        program: &str,
        args: &[String],
    ) -> Result<PluginStatus, String> {
        manifest.validate().map_err(|e| e.to_string())?;
        let id = manifest.id.clone();
        let child = Command::new(program)
            .args(args)
            .env("MCSL_PLUGIN_ID", &manifest.id)
            .env("MCSL_PROTOCOL_VERSION", &manifest.protocol_version)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to spawn plugin {id}: {e}"))?;
        let pid = child.id();
        let status = PluginStatus {
            id: id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            running: true,
            pid: Some(pid),
            exit_code: None,
        };
        let mut guard = self.plugins.lock().expect("mutex poisoned");
        if let Some(mut existing) = guard.remove(&id)
            && let Some(mut c) = existing.child.take()
        {
            let _ = c.kill();
            let _ = c.wait();
        }
        guard.insert(
            id,
            HostedPlugin {
                manifest,
                child: Some(child),
                last_exit_code: None,
            },
        );
        Ok(status)
    }

    /// Stop a running plugin child process cleanly.
    pub fn stop_plugin(&self, id: &str) -> Result<PluginStatus, String> {
        let mut guard = self.plugins.lock().expect("mutex poisoned");
        let entry = guard
            .get_mut(id)
            .ok_or_else(|| format!("plugin not found: {id}"))?;
        if let Some(mut c) = entry.child.take() {
            let _ = c.kill();
            entry.last_exit_code = c.wait().ok().and_then(|s| s.code());
        }
        Ok(PluginStatus {
            id: entry.manifest.id.clone(),
            name: entry.manifest.name.clone(),
            version: entry.manifest.version.clone(),
            running: false,
            pid: None,
            exit_code: entry.last_exit_code,
        })
    }

    /// Refresh health of all hosted plugins via non-blocking `try_wait`.
    pub fn list(&self) -> Vec<PluginStatus> {
        let mut guard = self.plugins.lock().expect("mutex poisoned");
        let mut out = Vec::with_capacity(guard.len());
        for entry in guard.values_mut() {
            let mut running = false;
            let mut pid = None;
            if let Some(child) = entry.child.as_mut() {
                match child.try_wait() {
                    Ok(None) => {
                        running = true;
                        pid = Some(child.id());
                    }
                    Ok(Some(st)) => {
                        entry.last_exit_code = st.code();
                        entry.child = None;
                    }
                    Err(_) => {
                        entry.child = None;
                    }
                }
            }
            out.push(PluginStatus {
                id: entry.manifest.id.clone(),
                name: entry.manifest.name.clone(),
                version: entry.manifest.version.clone(),
                running,
                pid,
                exit_code: entry.last_exit_code,
            });
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    /// Terminate all hosted plugin processes on daemon shutdown.
    pub fn shutdown_all(&self) {
        let mut guard = self.plugins.lock().expect("mutex poisoned");
        for entry in guard.values_mut() {
            if let Some(mut c) = entry.child.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawns_checks_health_and_stops_plugin_process() {
        let host = PluginHost::new();
        let manifest = PluginManifest {
            id: "mcsl.test-plugin".into(),
            name: "Test Plugin".into(),
            version: "0.1.0".into(),
            description: "smoke".into(),
            authors: vec![],
            protocol_version: mcsl_protocol::PROTOCOL_VERSION.into(),
            permissions: vec![],
            hooks: vec![],
            frontend_entry: None,
        };
        let status = host
            .start_plugin(manifest, "sleep", &["10".into()])
            .expect("spawn sleep");
        assert!(status.running);
        assert!(status.pid.is_some());

        let list = host.list();
        assert_eq!(list.len(), 1);
        assert!(list[0].running);

        let stopped = host.stop_plugin("mcsl.test-plugin").unwrap();
        assert!(!stopped.running);
    }
}
