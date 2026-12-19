//! Real host system monitoring powered by `sysinfo` with bounded ring-buffer history.

use std::collections::VecDeque;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sysinfo::{Disks, System};

pub const DEFAULT_MONITOR_HISTORY_CAPACITY: usize = 120;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemSnapshot {
    pub timestamp: i64,
    pub uptime_ms: i64,
    pub os: String,
    pub arch: String,
    pub cpu_usage_pct: f32,
    pub memory_used_bytes: u64,
    pub memory_total_bytes: u64,
    pub disk_used_bytes: u64,
    pub disk_total_bytes: u64,
    pub process_count: usize,
    pub instance_count: usize,
}

struct MonitorInner {
    system: System,
    disks: Disks,
    history: VecDeque<SystemSnapshot>,
    capacity: usize,
}

/// Thread-safe system telemetry collector retaining recent historical samples.
pub struct SystemMonitor {
    inner: Mutex<MonitorInner>,
}

impl Default for SystemMonitor {
    fn default() -> Self {
        Self::new(DEFAULT_MONITOR_HISTORY_CAPACITY)
    }
}

impl SystemMonitor {
    pub fn new(capacity: usize) -> Self {
        let mut system = System::new_all();
        system.refresh_all();
        let disks = Disks::new_with_refreshed_list();
        Self {
            inner: Mutex::new(MonitorInner {
                system,
                disks,
                history: VecDeque::new(),
                capacity: capacity.max(1),
            }),
        }
    }

    /// Collect a fresh real host snapshot and append it to the bounded history buffer.
    pub fn sample(&self, timestamp: i64, uptime_ms: i64, instance_count: usize) -> SystemSnapshot {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        guard.system.refresh_cpu_usage();
        guard.system.refresh_memory();
        guard.disks.refresh(true);

        let cpu_usage_pct = guard.system.global_cpu_usage();
        let memory_used_bytes = guard.system.used_memory();
        let memory_total_bytes = guard.system.total_memory();
        let (disk_total_bytes, disk_available_bytes) =
            guard.disks.list().iter().fold((0u64, 0u64), |acc, d| {
                (
                    acc.0.saturating_add(d.total_space()),
                    acc.1.saturating_add(d.available_space()),
                )
            });
        let disk_used_bytes = disk_total_bytes.saturating_sub(disk_available_bytes);
        let process_count = guard.system.processes().len();

        let snap = SystemSnapshot {
            timestamp,
            uptime_ms,
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            cpu_usage_pct,
            memory_used_bytes,
            memory_total_bytes,
            disk_used_bytes,
            disk_total_bytes,
            process_count,
            instance_count,
        };

        if guard.history.len() == guard.capacity {
            guard.history.pop_front();
        }
        guard.history.push_back(snap.clone());
        snap
    }

    /// Query up to `limit` most recent historical samples (optionally since `since_ms`).
    pub fn query(&self, since_ms: Option<i64>, limit: usize) -> Vec<SystemSnapshot> {
        let guard = self.inner.lock().expect("mutex poisoned");
        let cap = limit.max(1);
        let mut out: Vec<_> = guard
            .history
            .iter()
            .filter(|s| since_ms.is_none_or(|t| s.timestamp >= t))
            .cloned()
            .collect();
        if out.len() > cap {
            out = out.split_off(out.len() - cap);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_real_memory_and_bounded_history() {
        let monitor = SystemMonitor::new(2);
        let s1 = monitor.sample(1_000, 100, 1);
        assert!(s1.memory_total_bytes > 0);
        let _s2 = monitor.sample(2_000, 1_100, 2);
        let _s3 = monitor.sample(3_000, 2_100, 3);
        let hist = monitor.query(None, 10);
        assert_eq!(hist.len(), 2);
        assert_eq!(hist[0].timestamp, 2_000);
        assert_eq!(hist[1].timestamp, 3_000);
    }
}
