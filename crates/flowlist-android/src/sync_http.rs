//! Minimal HTTPS sync client for the Android local core bridge. Uses the
//! shared `SyncTransport` trait and store backend, with a CA certificate PEM
//! (or file path) and optional SHA-256 fingerprint pin.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use flowlist_core::error::Error as CoreError;
use flowlist_core::ids::ReplicaId;
use flowlist_core::sync::{
    SYNC_SCHEMA_VERSION, StoredSyncOp, SyncOp, SyncPushOutcome, SyncStore, SyncStoreCompactOutcome,
    SyncStoreMeta, SyncStoreStatus, SyncTransport,
};

const TIMEOUT: Duration = Duration::from_secs(30);

pub struct HttpSyncClient {
    base_url: String,
    token: String,
    agent: ureq::Agent,
}

fn io_error(message: String) -> CoreError {
    CoreError::Io(std::io::Error::other(message))
}

fn load_certs(source: &str) -> Result<Vec<rustls::pki_types::CertificateDer<'static>>, String> {
    let source = source.trim();
    if source.is_empty() {
        return Err("a CA certificate PEM or path is required for HTTPS sync".to_string());
    }
    let certs = if source.contains("BEGIN CERTIFICATE") {
        let mut reader = source.as_bytes();
        rustls_pemfile::certs(&mut reader)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("invalid CA certificate PEM: {error}"))?
    } else {
        let path = Path::new(source);
        let file =
            File::open(path).map_err(|error| format!("opening {}: {error}", path.display()))?;
        let mut reader = BufReader::new(file);
        rustls_pemfile::certs(&mut reader)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("parsing {}: {error}", path.display()))?
    };
    if certs.is_empty() {
        return Err("no CA certificate found".to_string());
    }
    Ok(certs)
}

fn fingerprint(certs: &[rustls::pki_types::CertificateDer<'static>]) -> String {
    let first = certs[0].as_ref();
    let digest = Sha256::digest(first);
    digest
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

fn normalise_fingerprint(value: &str) -> String {
    let hex: String = value
        .chars()
        .filter(|ch| ch.is_ascii_hexdigit())
        .map(|ch| ch.to_ascii_uppercase())
        .collect();
    let mut out = String::with_capacity(hex.len() + hex.len() / 2);
    for (index, ch) in hex.chars().enumerate() {
        if index > 0 && index % 2 == 0 {
            out.push(':');
        }
        out.push(ch);
    }
    out
}

fn client_config(
    certs: Vec<rustls::pki_types::CertificateDer<'static>>,
) -> Result<rustls::ClientConfig, String> {
    let mut roots = rustls::RootCertStore::empty();
    for cert in certs {
        roots
            .add(cert)
            .map_err(|error| format!("invalid CA certificate: {error}"))?;
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Ok(rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|error| format!("configuring TLS versions: {error}"))?
        .with_root_certificates(roots)
        .with_no_client_auth())
}

impl HttpSyncClient {
    pub fn new(
        url: &str,
        token: Option<&str>,
        ca_cert: Option<&str>,
        expected_fingerprint: Option<&str>,
    ) -> Result<Self, String> {
        let base_url = url.trim().trim_end_matches('/').to_string();
        if !base_url.starts_with("https://") {
            return Err("sync server URL must start with https://".to_string());
        }
        let token = token
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .ok_or_else(|| "an HTTPS sync server needs a bearer token".to_string())?;
        let ca_cert = ca_cert.unwrap_or("");
        let certs = load_certs(ca_cert)?;
        if let Some(expected) = expected_fingerprint.filter(|value| !value.trim().is_empty()) {
            let actual = normalise_fingerprint(&fingerprint(&certs));
            let expected = normalise_fingerprint(expected);
            if expected.is_empty() || expected != actual {
                return Err(format!(
                    "CA certificate fingerprint mismatch: expected {}, got {actual}",
                    expected
                ));
            }
        }
        let config = client_config(certs)?;
        let agent = ureq::AgentBuilder::new()
            .timeout(TIMEOUT)
            .timeout_connect(Duration::from_secs(10))
            .tls_config(Arc::new(config))
            .build();
        Ok(Self {
            base_url,
            token,
            agent,
        })
    }

    fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, CoreError> {
        let url = format!("{}{}", self.base_url, path);
        let response = self
            .agent
            .get(&url)
            .set("Authorization", &format!("Bearer {}", self.token))
            .timeout(TIMEOUT)
            .call();
        let body = match response {
            Ok(response) => response
                .into_string()
                .map_err(|error| io_error(format!("reading sync server response: {error}")))?,
            Err(ureq::Error::Status(code, response)) => {
                let body = response.into_string().unwrap_or_default();
                return Err(CoreError::invalid(format!(
                    "sync server returned HTTP {code}: {}",
                    body.trim()
                )));
            }
            Err(ureq::Error::Transport(error)) => {
                return Err(io_error(format!(
                    "could not reach sync server at {url}: {error}"
                )));
            }
        };
        serde_json::from_str(&body).map_err(CoreError::from)
    }

    fn post_json<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        payload: &B,
    ) -> Result<T, CoreError> {
        let url = format!("{}{}", self.base_url, path);
        let body = serde_json::to_string(payload).map_err(CoreError::from)?;
        let response = self
            .agent
            .post(&url)
            .set("Authorization", &format!("Bearer {}", self.token))
            .set("Content-Type", "application/json")
            .timeout(TIMEOUT)
            .send_string(&body);
        let body = match response {
            Ok(response) => response
                .into_string()
                .map_err(|error| io_error(format!("reading sync server response: {error}")))?,
            Err(ureq::Error::Status(code, response)) => {
                let body = response.into_string().unwrap_or_default();
                return Err(CoreError::invalid(format!(
                    "sync server returned HTTP {code}: {}",
                    body.trim()
                )));
            }
            Err(ureq::Error::Transport(error)) => {
                return Err(io_error(format!(
                    "could not reach sync server at {url}: {error}"
                )));
            }
        };
        serde_json::from_str(&body).map_err(CoreError::from)
    }
}

#[derive(Serialize)]
struct PushBody<'a> {
    ops: &'a [SyncOp],
}

#[derive(Deserialize)]
struct OpsPage {
    #[serde(default)]
    ops: Vec<StoredSyncOp>,
}

impl SyncTransport for HttpSyncClient {
    fn meta(&self) -> Result<SyncStoreMeta, CoreError> {
        let status: SyncStoreStatus = self.status()?;
        Ok(SyncStoreMeta {
            schema_version: SYNC_SCHEMA_VERSION,
            store_id: status.store_id,
            replicas: status.replicas,
        })
    }

    fn push(&self, ops: &[SyncOp]) -> Result<SyncPushOutcome, CoreError> {
        self.post_json("/api/v1/sync/push", &PushBody { ops })
    }

    fn ops_after(&self, after: u64) -> Result<Vec<StoredSyncOp>, CoreError> {
        let page: OpsPage = self.get_json(&format!("/api/v1/sync/ops?after={after}"))?;
        Ok(page.ops)
    }

    fn status(&self) -> Result<SyncStoreStatus, CoreError> {
        self.get_json("/api/v1/sync/status")
    }

    fn ack(&self, replica: &ReplicaId, cursor: u64) -> Result<(), CoreError> {
        #[derive(Serialize)]
        struct Body<'a> {
            replica: &'a ReplicaId,
            cursor: u64,
        }
        let _: serde_json::Value = self.post_json("/api/v1/sync/ack", &Body { replica, cursor })?;
        Ok(())
    }

    fn compact_store(&self, snapshot: SyncOp) -> Result<SyncStoreCompactOutcome, CoreError> {
        #[derive(Serialize)]
        struct Body {
            snapshot: SyncOp,
        }
        self.post_json("/api/v1/sync/compact", &Body { snapshot })
    }
}

pub fn backend_for_target(
    target: &str,
    token: &str,
    ca_cert: &str,
    fingerprint: &str,
) -> Result<Box<dyn SyncTransport>, String> {
    let target = target.trim();
    if target.is_empty() {
        return Err("enter a sync store folder or https:// URL".to_string());
    }
    if target.starts_with("http://") {
        return Err("sync server URL must start with https://".to_string());
    }
    if target.starts_with("https://") {
        let token = (!token.trim().is_empty()).then_some(token.trim());
        let ca = (!ca_cert.trim().is_empty()).then_some(ca_cert.trim());
        let fp = (!fingerprint.trim().is_empty()).then_some(fingerprint.trim());
        let client = HttpSyncClient::new(target, token, ca, fp)?;
        Ok(Box::new(client))
    } else {
        let store = SyncStore::open(target).map_err(|error| error.to_string())?;
        Ok(Box::new(store))
    }
}
