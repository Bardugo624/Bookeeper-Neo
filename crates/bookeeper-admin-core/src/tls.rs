//! What a server's certificate says, read with a handshake that accepts anything.

use crate::error::{AdminError, ErrorCode};
use crate::model::CertInfo;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::WebPkiServerVerifier;
use rustls::crypto::{ring, CryptoProvider};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

fn unreachable(detail: impl std::fmt::Display) -> AdminError {
    AdminError::new(ErrorCode::ApiUnreachable, Some(detail.to_string()))
}

/// Accepts every certificate and keeps the chain it was shown.
#[derive(Debug)]
struct Keeper {
    provider: Arc<CryptoProvider>,
    chain: Mutex<Vec<CertificateDer<'static>>>,
}

impl ServerCertVerifier for Keeper {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let mut chain = self.chain.lock().unwrap_or_else(|p| p.into_inner());
        chain.clear();
        chain.push(end_entity.clone().into_owned());
        chain.extend(intermediates.iter().map(|c| c.clone().into_owned()));
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

fn iso(ts: i64) -> Result<String, AdminError> {
    OffsetDateTime::from_unix_timestamp(ts)
        .map_err(unreachable)?
        .format(&Rfc3339)
        .map_err(unreachable)
}

/// Whether the system-independent web roots (`webpki-roots`) trust this chain for `name`.
fn webpki_valid(
    provider: &Arc<CryptoProvider>,
    chain: &[CertificateDer<'static>],
    name: &ServerName<'static>,
) -> bool {
    let roots = RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let Ok(verifier) =
        WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider.clone()).build()
    else {
        return false;
    };
    let Some((leaf, rest)) = chain.split_first() else {
        return false;
    };
    verifier
        .verify_server_cert(leaf, rest, name, &[], UnixTime::now())
        .is_ok()
}

async fn handshake(host: &str, port: u16) -> Result<CertInfo, AdminError> {
    let provider = Arc::new(ring::default_provider());
    let keeper = Arc::new(Keeper {
        provider: provider.clone(),
        chain: Mutex::new(Vec::new()),
    });
    let config = ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(unreachable)?
        .dangerous()
        .with_custom_certificate_verifier(keeper.clone())
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_string()).map_err(unreachable)?;
    let tcp = TcpStream::connect((host, port))
        .await
        .map_err(unreachable)?;
    let _tls = TlsConnector::from(Arc::new(config))
        .connect(name.clone(), tcp)
        .await
        .map_err(unreachable)?;

    let chain = keeper
        .chain
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone();
    let leaf = chain.first().ok_or_else(|| unreachable("no certificate"))?;
    let (_, cert) = x509_parser::parse_x509_certificate(leaf.as_ref()).map_err(unreachable)?;
    let issuer = cert
        .issuer()
        .iter_common_name()
        .next()
        .and_then(|cn| cn.as_str().ok())
        .map(str::to_string)
        .unwrap_or_else(|| cert.issuer().to_string());
    Ok(CertInfo {
        not_after: iso(cert.validity().not_after.timestamp())?,
        issuer,
        sha256: hex::encode(Sha256::digest(leaf.as_ref())),
        webpki_valid: webpki_valid(&provider, &chain, &name),
    })
}

/// Connects to `host:port`, reads the certificate and checks it against the web roots.
pub async fn probe(host: &str, port: u16, timeout: Duration) -> Result<CertInfo, AdminError> {
    tokio::time::timeout(timeout, handshake(host, port))
        .await
        .map_err(|_| unreachable(format!("{host}:{port}: timeout")))?
}
