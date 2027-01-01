//! Every device owns a self-signed certificate. Its fingerprint is the device id,
//! and both ends of a connection check it, so no outside authority is needed.
use anyhow::{anyhow, Result};
use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{ring, verify_tls12_signature, verify_tls13_signature, CryptoProvider},
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime},
    server::danger::{ClientCertVerified, ClientCertVerifier},
    ClientConfig, DigitallySignedStruct, DistinguishedName, Error, ServerConfig, SignatureScheme,
};
use sha2::{Digest, Sha256};
use std::{path::Path, sync::Arc};

pub struct Identity { pub cert: CertificateDer<'static>, key: Vec<u8>, pub id: String }

pub fn fingerprint(cert: &[u8]) -> String { hex::encode(&Sha256::digest(cert)[..20]) }

impl Identity {
    pub fn load_or_create(dir: &Path) -> Result<Identity> {
        let (cp, kp) = (dir.join("device.crt"), dir.join("device.key"));
        if let (Ok(c), Ok(k)) = (std::fs::read(&cp), std::fs::read(&kp)) {
            if !c.is_empty() && rcgen::KeyPair::try_from(k.as_slice()).is_ok() {
                return Ok(Identity { id: fingerprint(&c), cert: c.into(), key: k });
            }
        }
        let kpair = rcgen::KeyPair::generate()?;
        let mut p = rcgen::CertificateParams::new(vec!["filezy.local".to_string()])?;
        p.distinguished_name.push(rcgen::DnType::CommonName, "Filezy device");
        p.not_before = rcgen::date_time_ymd(2020, 1, 1);
        p.not_after = rcgen::date_time_ymd(2120, 1, 1);
        let cert = p.self_signed(&kpair)?;
        let (c, k) = (cert.der().to_vec(), kpair.serialize_der());
        std::fs::write(&kp, &k)?;
        #[cfg(unix)]
        { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&kp, std::fs::Permissions::from_mode(0o600)); }
        std::fs::write(&cp, &c)?;
        Ok(Identity { id: fingerprint(&c), cert: c.into(), key: k })
    }
    fn key(&self) -> PrivateKeyDer<'static> { PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key.clone())) }

    pub fn server(&self) -> Result<Arc<ServerConfig>> {
        let mut c = ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
            .with_safe_default_protocol_versions()?
            .with_client_cert_verifier(Arc::new(AnyClient(ring::default_provider())))
            .with_single_cert(vec![self.cert.clone()], self.key())?;
        c.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(Arc::new(c))
    }

    /// `expect` is the device id the other side must prove it owns.
    pub fn client(&self, expect: Option<String>, seen: Option<Arc<parking_lot::Mutex<String>>>) -> Result<ClientConfig> {
        let mut c = ClientConfig::builder_with_provider(Arc::new(ring::default_provider()))
            .with_safe_default_protocol_versions()?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Pinned { expect, seen, p: ring::default_provider() }))
            .with_client_auth_cert(vec![self.cert.clone()], self.key())
            .map_err(|e| anyhow!(e))?;
        c.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(c)
    }
}

#[derive(Debug)]
struct Pinned { expect: Option<String>, seen: Option<Arc<parking_lot::Mutex<String>>>, p: CryptoProvider }

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(&self, cert: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, Error> {
        let id = fingerprint(cert);
        if let Some(e) = &self.expect { if *e != id { return Err(Error::General("device identity changed".into())); } }
        if let Some(s) = &self.seen { *s.lock() = id; }
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(m, c, d, &self.p.signature_verification_algorithms)
    }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(m, c, d, &self.p.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { self.p.signature_verification_algorithms.supported_schemes() }
}

#[derive(Debug)]
struct AnyClient(CryptoProvider);

impl ClientCertVerifier for AnyClient {
    fn root_hint_subjects(&self) -> &[DistinguishedName] { &[] }
    fn verify_client_cert(&self, _: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: UnixTime) -> Result<ClientCertVerified, Error> {
        Ok(ClientCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(m, c, d, &self.0.signature_verification_algorithms)
    }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(m, c, d, &self.0.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { self.0.signature_verification_algorithms.supported_schemes() }
}
