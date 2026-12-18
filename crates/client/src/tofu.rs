//! `rustls` Trust-On-First-Use (TOFU) TLS certificate fingerprint verifier for `mcsl-client`.

use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, Error as RustlsError, SignatureScheme};
use sha2::{Digest, Sha256};
use tokio_tungstenite::Connector;
use uuid::Uuid;

use crate::registry::{NodeRegistry, TofuDecision};

/// Compute the canonical `sha256:<lowercase-hex>` fingerprint of a DER-encoded X.509 certificate.
pub fn fingerprint_sha256_der(cert_der: &[u8]) -> String {
    let digest = Sha256::digest(cert_der);
    format!("sha256:{}", hex::encode(digest))
}

/// Custom `rustls` verifier pinning each upstream daemon's leaf certificate via [`NodeRegistry`].
#[derive(Debug)]
pub struct TofuServerCertVerifier {
    registry: Arc<NodeRegistry>,
    daemon_id: Uuid,
    provider: Arc<CryptoProvider>,
}

impl TofuServerCertVerifier {
    #[allow(deprecated)]
    pub fn new(registry: Arc<NodeRegistry>, daemon_id: Uuid) -> Self {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        Self {
            registry,
            daemon_id,
            provider,
        }
    }
}

impl ServerCertVerifier for TofuServerCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, RustlsError> {
        let fp = fingerprint_sha256_der(end_entity.as_ref());
        match self.registry.verify_or_pin_tofu(self.daemon_id, &fp) {
            TofuDecision::TrustedNew | TofuDecision::Matched => Ok(ServerCertVerified::assertion()),
            TofuDecision::Mismatch { expected, actual } => Err(RustlsError::General(format!(
                "TOFU certificate fingerprint mismatch for daemon {}: expected {expected}, got {actual}",
                self.daemon_id
            ))),
            TofuDecision::NodeNotFound => Err(RustlsError::General(format!(
                "daemon {} not registered in NodeRegistry",
                self.daemon_id
            ))),
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// Build a `tokio-tungstenite` [`Connector::Rustls`] enforcing TOFU pinning for `daemon_id`.
#[allow(deprecated)]
pub fn build_tofu_connector(registry: Arc<NodeRegistry>, daemon_id: Uuid) -> Connector {
    let verifier = Arc::new(TofuServerCertVerifier::new(registry, daemon_id));
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("default TLS protocol versions")
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    Connector::Rustls(Arc::new(config))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::DaemonNode;

    #[test]
    fn tofu_verifier_pins_first_cert_and_rejects_mismatch() {
        let registry = Arc::new(NodeRegistry::new());
        let daemon_id = Uuid::new_v4();
        registry.upsert(DaemonNode::new(
            daemon_id,
            "tls-node",
            "wss://127.0.0.1:11452/api/v2",
        ));

        let verifier = TofuServerCertVerifier::new(Arc::clone(&registry), daemon_id);
        let cert_a = CertificateDer::from(b"fake-cert-der-bytes-a".to_vec());
        let cert_b = CertificateDer::from(b"fake-cert-der-bytes-b".to_vec());
        let server_name = ServerName::try_from("localhost").unwrap();
        let now = UnixTime::now();

        // First contact pins cert_a.
        assert!(
            verifier
                .verify_server_cert(&cert_a, &[], &server_name, &[], now)
                .is_ok()
        );
        // Same cert continues to pass.
        assert!(
            verifier
                .verify_server_cert(&cert_a, &[], &server_name, &[], now)
                .is_ok()
        );
        // Different cert is rejected with mismatch error.
        let err = verifier
            .verify_server_cert(&cert_b, &[], &server_name, &[], now)
            .unwrap_err();
        assert!(
            err.to_string()
                .contains("TOFU certificate fingerprint mismatch")
        );
    }
}
