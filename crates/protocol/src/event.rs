//! Typed MFP v2 event notification envelopes, all 8 built-in event names, and replay contracts.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::rpc::JSONRPC_VERSION;

/// Canonical method names of all 8 subscribable MFP v2 events.
pub mod event_name {
    pub const INSTANCE_CATALOG_CHANGED: &str = "mcsl.event.instance.catalog.changed";
    pub const DAEMON_REPORT: &str = "mcsl.event.daemon.report";
    pub const INSTANCE_LOG: &str = "mcsl.event.instance.log";
    pub const NOTIFICATION: &str = "mcsl.event.notification";
    pub const RUNTIME_CHANGED: &str = "mcsl.event.runtime.changed";
    pub const OPERATION_CHANGED: &str = "mcsl.event.operation.changed";
    pub const LOCK_CHANGED: &str = "mcsl.event.lock.changed";
    pub const SCHEDULE_TRIGGERED: &str = "mcsl.event.schedule.triggered";

    /// All 8 built-in subscribable event names in specification order.
    pub const ALL: [&str; 8] = [
        INSTANCE_CATALOG_CHANGED,
        DAEMON_REPORT,
        INSTANCE_LOG,
        NOTIFICATION,
        RUNTIME_CHANGED,
        OPERATION_CHANGED,
        LOCK_CHANGED,
        SCHEDULE_TRIGGERED,
    ];
}

/// Enumerated form of the 8 built-in MFP v2 subscribable events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub enum EventKind {
    #[serde(rename = "mcsl.event.instance.catalog.changed")]
    InstanceCatalogChanged,
    #[serde(rename = "mcsl.event.daemon.report")]
    DaemonReport,
    #[serde(rename = "mcsl.event.instance.log")]
    InstanceLog,
    #[serde(rename = "mcsl.event.notification")]
    Notification,
    #[serde(rename = "mcsl.event.runtime.changed")]
    RuntimeChanged,
    #[serde(rename = "mcsl.event.operation.changed")]
    OperationChanged,
    #[serde(rename = "mcsl.event.lock.changed")]
    LockChanged,
    #[serde(rename = "mcsl.event.schedule.triggered")]
    ScheduleTriggered,
}

impl EventKind {
    /// Return the canonical JSON-RPC method string for this event.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InstanceCatalogChanged => event_name::INSTANCE_CATALOG_CHANGED,
            Self::DaemonReport => event_name::DAEMON_REPORT,
            Self::InstanceLog => event_name::INSTANCE_LOG,
            Self::Notification => event_name::NOTIFICATION,
            Self::RuntimeChanged => event_name::RUNTIME_CHANGED,
            Self::OperationChanged => event_name::OPERATION_CHANGED,
            Self::LockChanged => event_name::LOCK_CHANGED,
            Self::ScheduleTriggered => event_name::SCHEDULE_TRIGGERED,
        }
    }

    /// Look up an [`EventKind`] by its wire method string.
    pub fn from_method(method: &str) -> Option<Self> {
        match method {
            event_name::INSTANCE_CATALOG_CHANGED => Some(Self::InstanceCatalogChanged),
            event_name::DAEMON_REPORT => Some(Self::DaemonReport),
            event_name::INSTANCE_LOG => Some(Self::InstanceLog),
            event_name::NOTIFICATION => Some(Self::Notification),
            event_name::RUNTIME_CHANGED => Some(Self::RuntimeChanged),
            event_name::OPERATION_CHANGED => Some(Self::OperationChanged),
            event_name::LOCK_CHANGED => Some(Self::LockChanged),
            event_name::SCHEDULE_TRIGGERED => Some(Self::ScheduleTriggered),
            _ => None,
        }
    }
}

/// Three-state wire representation distinguishing `missing`, `null`, and `present` values.
///
/// Per MFP v2 Appendix A.4, `meta` and `data` treat `missing`, `null`, and `object`
/// as three distinct wire states that must not be collapsed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum WireField<T> {
    #[default]
    Missing,
    Null,
    Present(T),
}

impl<T> WireField<T> {
    pub const fn missing() -> Self {
        Self::Missing
    }

    pub const fn is_missing(&self) -> bool {
        matches!(self, Self::Missing)
    }

    pub const fn as_option(&self) -> Option<&T> {
        match self {
            Self::Present(value) => Some(value),
            Self::Missing | Self::Null => None,
        }
    }
}

impl<T: Serialize> Serialize for WireField<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Missing | Self::Null => serializer.serialize_none(),
            Self::Present(value) => value.serialize(serializer),
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for WireField<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Option::<T>::deserialize(deserializer)? {
            Some(value) => Ok(Self::Present(value)),
            None => Ok(Self::Null),
        }
    }
}

/// Parameters carried inside an MFP v2 event notification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventParams<D = Value, M = Value> {
    pub sequence: i64,
    pub timestamp: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(
        default = "WireField::missing",
        skip_serializing_if = "WireField::is_missing"
    )]
    pub meta: WireField<M>,
    #[serde(
        default = "WireField::missing",
        skip_serializing_if = "WireField::is_missing"
    )]
    pub data: WireField<D>,
}

/// Full JSON-RPC 2.0 notification envelope for a typed MFP v2 event (no `id`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventNotification<D = Value, M = Value> {
    pub jsonrpc: String,
    pub method: String,
    pub params: EventParams<D, M>,
}

impl<D, M> EventNotification<D, M> {
    pub fn new(
        kind: EventKind,
        sequence: i64,
        timestamp: i64,
        cursor: Option<String>,
        meta: WireField<M>,
        data: WireField<D>,
    ) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_owned(),
            method: kind.as_str().to_owned(),
            params: EventParams {
                sequence,
                timestamp,
                cursor,
                meta,
                data,
            },
        }
    }
}

/// Request payload for `mcsl.event.replay`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EventReplayRequest {
    pub event: EventKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_cursor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_sequence: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// Response payload for `mcsl.event.replay`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventReplayResponse {
    pub events: Vec<EventNotification<Value, Value>>,
    pub gap_detected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest_cursor: Option<String>,
    pub latest_sequence: i64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn has_exactly_eight_builtin_events() {
        assert_eq!(event_name::ALL.len(), 8);
        for name in event_name::ALL {
            let kind = EventKind::from_method(name).expect("known event");
            assert_eq!(kind.as_str(), name);
        }
        assert!(EventKind::from_method("mcsl.file.upload.ack").is_none());
    }

    #[test]
    fn distinguishes_missing_null_and_object_meta() {
        let missing: EventNotification = serde_json::from_value(json!({
            "jsonrpc": "2.0",
            "method": "mcsl.event.daemon.report",
            "params": {
                "sequence": 1,
                "timestamp": 1717171717000i64,
                "data": { "start_timestamp": 1717171710000i64 }
            }
        }))
        .unwrap();
        assert_eq!(missing.params.meta, WireField::Missing);
        assert!(
            serde_json::to_value(&missing).unwrap()["params"]
                .get("meta")
                .is_none()
        );

        let null_meta: EventNotification = serde_json::from_value(json!({
            "jsonrpc": "2.0",
            "method": "mcsl.event.daemon.report",
            "params": {
                "sequence": 2,
                "timestamp": 1717171717000i64,
                "meta": null,
                "data": {}
            }
        }))
        .unwrap();
        assert_eq!(null_meta.params.meta, WireField::Null);
        assert!(serde_json::to_value(&null_meta).unwrap()["params"]["meta"].is_null());

        let obj_meta: EventNotification = serde_json::from_value(json!({
            "jsonrpc": "2.0",
            "method": "mcsl.event.instance.log",
            "params": {
                "sequence": 42,
                "timestamp": 1717171717000i64,
                "cursor": "abc",
                "meta": { "instance_id": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa" },
                "data": { "log": "Done" }
            }
        }))
        .unwrap();
        assert!(matches!(obj_meta.params.meta, WireField::Present(_)));
    }
}
