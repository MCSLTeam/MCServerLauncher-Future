//! MFP v2 wire protocol types, 32-byte binary frame layout, and OpenRPC discovery.

pub mod catalog;
pub mod event;
pub mod frame;
pub mod rpc;

/// Protocol version identifier for MFP v2.
pub const PROTOCOL_VERSION: &str = "2.0.0";

#[cfg(test)]
mod tests {
    use super::PROTOCOL_VERSION;

    #[test]
    fn protocol_version_is_v2() {
        assert_eq!(PROTOCOL_VERSION, "2.0.0");
    }
}
