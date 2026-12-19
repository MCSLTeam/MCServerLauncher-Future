//! Bounded event hub supporting `Subscribe-Buffer + Snapshot + Cursor` replay semantics.

use std::collections::VecDeque;
use std::sync::Mutex;

use mcsl_protocol::event::{EventKind, EventNotification, EventReplayResponse, WireField};
use serde_json::Value;
use tokio::sync::broadcast;

/// Default maximum number of recent events retained for `mcsl.event.replay`.
pub const DEFAULT_EVENT_BUFFER_CAPACITY: usize = 1024;

struct EventHubInner {
    capacity: usize,
    next_sequence: i64,
    buffer: VecDeque<EventNotification<Value, Value>>,
}

/// Thread-safe bounded ring buffer + live broadcast hub for MFP v2 events.
pub struct EventHub {
    inner: Mutex<EventHubInner>,
    tx: broadcast::Sender<EventNotification<Value, Value>>,
}

impl Default for EventHub {
    fn default() -> Self {
        Self::new(DEFAULT_EVENT_BUFFER_CAPACITY)
    }
}

impl EventHub {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        let (tx, _rx) = broadcast::channel(cap);
        Self {
            inner: Mutex::new(EventHubInner {
                capacity: cap,
                next_sequence: 1,
                buffer: VecDeque::new(),
            }),
            tx,
        }
    }

    /// Subscribe to live events published after this call.
    pub fn subscribe(&self) -> broadcast::Receiver<EventNotification<Value, Value>> {
        self.tx.subscribe()
    }

    /// Publish an event, assigning the next monotonic `sequence` and cursor.
    pub fn publish(
        &self,
        kind: EventKind,
        timestamp_ms: i64,
        meta: WireField<Value>,
        data: WireField<Value>,
    ) -> EventNotification<Value, Value> {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let seq = guard.next_sequence;
        guard.next_sequence += 1;
        let cursor = format!("seq:{seq}");
        let notification =
            EventNotification::new(kind, seq, timestamp_ms, Some(cursor), meta, data);
        if guard.buffer.len() == guard.capacity {
            guard.buffer.pop_front();
        }
        guard.buffer.push_back(notification.clone());
        drop(guard);
        let _ = self.tx.send(notification.clone());
        notification
    }

    /// Replay events strictly after `after_sequence` (optionally filtered by `kind`).
    ///
    /// Sets `gap_detected: true` if `after_sequence` is older than the earliest retained event
    /// so clients know to fall back to a full snapshot resync.
    pub fn replay(
        &self,
        kind: Option<EventKind>,
        after_sequence: i64,
        limit: usize,
    ) -> EventReplayResponse {
        let guard = self.inner.lock().expect("mutex poisoned");
        let latest_sequence = guard.next_sequence - 1;
        let latest_cursor = (latest_sequence > 0).then(|| format!("seq:{latest_sequence}"));

        let earliest_sequence = guard.buffer.front().map(|e| e.params.sequence).unwrap_or(0);
        let gap_detected = !guard.buffer.is_empty()
            && after_sequence > 0
            && after_sequence + 1 < earliest_sequence;

        let cap = limit.max(1);
        let events: Vec<_> = guard
            .buffer
            .iter()
            .filter(|ev| ev.params.sequence > after_sequence)
            .filter(|ev| match kind {
                Some(k) => ev.method == k.as_str(),
                None => true,
            })
            .take(cap)
            .cloned()
            .collect();

        EventReplayResponse {
            events,
            gap_detected,
            latest_cursor,
            latest_sequence,
        }
    }
}

/// Parse an opaque `seq:<n>` cursor emitted by [`EventHub::publish`].
pub fn parse_cursor(cursor: &str) -> Option<i64> {
    cursor.strip_prefix("seq:")?.parse::<i64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn replays_after_cursor_and_detects_eviction_gap() {
        let hub = EventHub::new(3);
        for i in 1..=5 {
            hub.publish(
                EventKind::InstanceLog,
                1_000 + i,
                WireField::Present(
                    json!({ "instance_id": "00000000-0000-0000-0000-000000000001" }),
                ),
                WireField::Present(json!({ "log": format!("line {i}") })),
            );
        }

        // Buffer holds sequences [3, 4, 5]. Asking after 3 returns [4, 5] with no gap.
        let ok = hub.replay(Some(EventKind::InstanceLog), 3, 10);
        assert!(!ok.gap_detected);
        assert_eq!(ok.events.len(), 2);
        assert_eq!(ok.events[0].params.sequence, 4);
        assert_eq!(ok.latest_sequence, 5);
        assert_eq!(parse_cursor(ok.latest_cursor.as_deref().unwrap()), Some(5));

        // Asking after 1 hits evicted sequence 2 -> gap_detected = true.
        let gap = hub.replay(Some(EventKind::InstanceLog), 1, 10);
        assert!(gap.gap_detected);
    }
}
