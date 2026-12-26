//! HTTPS sync transport: a small authenticated HTTPS wrapper around the
//! file-backed sync store plus a ureq/rustls client implementing
//! `SyncTransport`.
//!
//! Local-first servers generate a private CA + leaf certificate on first run
//! under `<store>/tls/`; clients validate it with `--ca-cert <ca.pem>`.
//! Public deployments can pass `--cert` / `--key` and rely on normal CA roots.

use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use anyhow::{Context, Result as AnyResult, anyhow, bail};
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    KeyUsagePurpose,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use flowlist_core::error::Error as CoreError;
use flowlist_core::ids::ReplicaId;
use flowlist_core::sync::{
    StoredSyncOp, SyncOp, SyncPushOutcome, SyncStore, SyncStoreCompactOutcome, SyncStoreMeta,
    SyncStoreStatus, SyncTransport,
};

const MAX_BODY: usize = 64 * 1024 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(30);

// ---------------------------------------------------------------------------
// TLS material

fn load_certs(path: &Path) -> AnyResult<Vec<rustls::pki_types::CertificateDer<'static>>> {
    let file = File::open(path).with_context(|| format!("reading {}", path.display()))?;
    let mut reader = BufReader::new(file);
    let certs = rustls_pemfile::certs(&mut reader)
        .collect::<std::result::Result<Vec<_>, _>>()
        .with_context(|| format!("parsing certificates in {}", path.display()))?;
    if certs.is_empty() {
        bail!("{} contains no PEM certificates", path.display());
    }
    Ok(certs)
}

fn load_private_key(path: &Path) -> AnyResult<rustls::pki_types::PrivateKeyDer<'static>> {
    let file = File::open(path).with_context(|| format!("reading {}", path.display()))?;
    let mut reader = BufReader::new(file);
    rustls_pemfile::private_key(&mut reader)
        .with_context(|| format!("parsing private key in {}", path.display()))?
        .ok_or_else(|| anyhow!("{} contains no PEM private key", path.display()))
}

fn fingerprint(path: &Path) -> AnyResult<String> {
    let certs = load_certs(path)?;
    let first = certs.first().ok_or_else(|| anyhow!("no certificate"))?;
    let digest = Sha256::digest(first.as_ref());
    Ok(digest
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(":"))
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

fn write_private(path: &Path, contents: &str) -> AnyResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, contents)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn server_alt_names(extra: &[String]) -> Vec<String> {
    let mut names = vec![
        "localhost".to_string(),
        "127.0.0.1".to_string(),
        "::1".to_string(),
    ];
    if let Ok(host) = std::env::var("HOSTNAME")
        && !host.trim().is_empty()
    {
        names.push(host.trim().to_string());
    }
    for address in crate::serve::addresses() {
        if !names.contains(&address) {
            names.push(address);
        }
    }
    for host in extra {
        let host = host.trim();
        if !host.is_empty() && !names.iter().any(|existing| existing == host) {
            names.push(host.to_string());
        }
    }
    names
}

fn ensure_auto_tls(store: &Path, hostnames: &[String]) -> AnyResult<(PathBuf, PathBuf, PathBuf)> {
    let dir = store.join("tls");
    let ca_path = dir.join("ca.pem");
    let cert_path = dir.join("server.pem");
    let key_path = dir.join("server-key.pem");
    if ca_path.exists() && cert_path.exists() && key_path.exists() {
        return Ok((ca_path, cert_path, key_path));
    }
    std::fs::create_dir_all(&dir)?;
    let mut ca_params = CertificateParams::new(Vec::new())?;
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca_params
        .distinguished_name
        .push(DnType::CommonName, "Flowlist Sync CA");
    ca_params.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
    ];
    let ca_key = KeyPair::generate()?;
    let ca_cert = ca_params.self_signed(&ca_key)?;
    let issuer = Issuer::new(ca_params, ca_key);

    let mut leaf_params = CertificateParams::new(server_alt_names(hostnames))?;
    leaf_params
        .distinguished_name
        .push(DnType::CommonName, "Flowlist Sync Server");
    leaf_params.use_authority_key_identifier_extension = true;
    leaf_params.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyEncipherment,
    ];
    leaf_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let leaf_key = KeyPair::generate()?;
    let leaf_cert = leaf_params.signed_by(&leaf_key, &issuer)?;
    write_private(&ca_path, &ca_cert.pem())?;
    write_private(&cert_path, &leaf_cert.pem())?;
    write_private(&key_path, &leaf_key.serialize_pem())?;
    Ok((ca_path, cert_path, key_path))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeviceToken {
    pub id: String,
    pub name: String,
    pub token: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct TokensFile {
    #[serde(default = "schema_version")]
    schema_version: u32,
    #[serde(default)]
    tokens: Vec<DeviceToken>,
}

fn schema_version() -> u32 {
    flowlist_core::sync::SYNC_SCHEMA_VERSION
}

fn token_path(store: &Path) -> PathBuf {
    store.join("http-token")
}

fn tokens_path(store: &Path) -> PathBuf {
    store.join("http-tokens.json")
}

fn new_token() -> String {
    format!("{}{}", ReplicaId::new().as_str(), ReplicaId::new().as_str())
}

fn write_tokens(store: &Path, file: &TokensFile) -> AnyResult<()> {
    write_private(&tokens_path(store), &serde_json::to_string_pretty(file)?)?;
    if let Some(first) = file.tokens.first() {
        write_private(&token_path(store), &first.token)?;
    } else {
        let _ = std::fs::remove_file(token_path(store));
    }
    Ok(())
}

fn load_tokens(store: &Path) -> AnyResult<TokensFile> {
    let path = tokens_path(store);
    let mut file: TokensFile = if path.exists() {
        let bytes = std::fs::read(&path)?;
        serde_json::from_slice(&bytes).with_context(|| format!("parsing {}", path.display()))?
    } else {
        TokensFile::default()
    };
    file.schema_version = schema_version();
    Ok(file)
}

fn ensure_tokens(store: &Path) -> AnyResult<TokensFile> {
    let mut file = load_tokens(store)?;
    if file.tokens.is_empty() {
        let legacy = std::fs::read_to_string(token_path(store))
            .ok()
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty());
        let token = legacy.unwrap_or_else(new_token);
        file.tokens.push(DeviceToken {
            id: ReplicaId::new().to_string(),
            name: "Default".to_string(),
            token,
            created_at: chrono::Utc::now().to_rfc3339(),
        });
    }
    write_tokens(store, &file)?;
    Ok(file)
}

fn primary_token(store: &Path) -> AnyResult<String> {
    let file = ensure_tokens(store)?;
    file.tokens
        .first()
        .map(|entry| entry.token.clone())
        .ok_or_else(|| anyhow!("sync store has no bearer tokens"))
}

/// Replace the primary token; additional device tokens are kept.
pub fn rotate_token(store: &Path) -> AnyResult<String> {
    std::fs::create_dir_all(store)?;
    let mut file = ensure_tokens(store)?;
    let token = new_token();
    if let Some(first) = file.tokens.first_mut() {
        first.token = token.clone();
        first.created_at = chrono::Utc::now().to_rfc3339();
    } else {
        file.tokens.push(DeviceToken {
            id: ReplicaId::new().to_string(),
            name: "Default".to_string(),
            token: token.clone(),
            created_at: chrono::Utc::now().to_rfc3339(),
        });
    }
    write_tokens(store, &file)?;
    Ok(token)
}

/// Add a named bearer token without disturbing existing devices.
pub fn add_token(store: &Path, name: &str) -> AnyResult<DeviceToken> {
    std::fs::create_dir_all(store)?;
    let name = name.trim();
    if name.is_empty() {
        bail!("token name cannot be empty");
    }
    let mut file = ensure_tokens(store)?;
    if file
        .tokens
        .iter()
        .any(|entry| entry.name.eq_ignore_ascii_case(name))
    {
        bail!("a sync token named “{name}” already exists");
    }
    let entry = DeviceToken {
        id: ReplicaId::new().to_string(),
        name: name.to_string(),
        token: new_token(),
        created_at: chrono::Utc::now().to_rfc3339(),
    };
    file.tokens.push(entry.clone());
    write_tokens(store, &file)?;
    Ok(entry)
}

pub fn list_tokens(store: &Path) -> AnyResult<Vec<DeviceToken>> {
    std::fs::create_dir_all(store)?;
    Ok(ensure_tokens(store)?.tokens)
}

/// Revoke a token by id, prefix or name. Returns the removed entry.
pub fn revoke_token(store: &Path, spec: &str) -> AnyResult<DeviceToken> {
    let spec = spec.trim();
    if spec.is_empty() {
        bail!("name a token id or name to revoke");
    }
    let mut file = ensure_tokens(store)?;
    let index = file
        .tokens
        .iter()
        .position(|entry| entry.id == spec || entry.id.starts_with(spec))
        .or_else(|| {
            file.tokens
                .iter()
                .position(|entry| entry.name.eq_ignore_ascii_case(spec))
        })
        .ok_or_else(|| anyhow!("sync token not found: {spec}"))?;
    let removed = file.tokens.remove(index);
    write_tokens(store, &file)?;
    Ok(removed)
}

/// Remove auto-generated TLS material so the next `sync serve` creates a
/// fresh certificate covering the current addresses and any new hostnames.
pub fn rotate_cert(store: &Path) -> AnyResult<bool> {
    let dir = store.join("tls");
    let mut removed = false;
    for name in ["ca.pem", "server.pem", "server-key.pem"] {
        let path = dir.join(name);
        if path.exists() {
            std::fs::remove_file(&path)?;
            removed = true;
        }
    }
    Ok(removed)
}

fn server_config(cert_path: &Path, key_path: &Path) -> AnyResult<Arc<rustls::ServerConfig>> {
    let certs = load_certs(cert_path)?;
    let key = load_private_key(key_path)?;
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .context("configuring TLS protocol versions")?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .context("configuring TLS certificate and key")?;
    Ok(Arc::new(config))
}

fn client_config(ca_cert: &Path) -> AnyResult<rustls::ClientConfig> {
    let mut roots = rustls::RootCertStore::empty();
    for cert in load_certs(ca_cert)? {
        roots
            .add(cert)
            .map_err(|error| anyhow!("invalid CA certificate {}: {error}", ca_cert.display()))?;
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Ok(rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .context("configuring TLS protocol versions")?
        .with_root_certificates(roots)
        .with_no_client_auth())
}

// ---------------------------------------------------------------------------
// Client

pub struct HttpSyncClient {
    base_url: String,
    token: String,
    agent: ureq::Agent,
}

impl HttpSyncClient {
    #[cfg(test)]
    pub fn new(url: &str, token: Option<&str>, ca_cert: Option<&Path>) -> AnyResult<Self> {
        Self::with_fingerprint(url, token, ca_cert, None)
    }

    pub fn with_fingerprint(
        url: &str,
        token: Option<&str>,
        ca_cert: Option<&Path>,
        expected_fingerprint: Option<&str>,
    ) -> AnyResult<Self> {
        let base_url = url.trim().trim_end_matches('/').to_string();
        if !base_url.starts_with("https://") {
            bail!("sync server URL must start with https://");
        }
        if let Some(expected) = expected_fingerprint {
            let Some(ca_cert) = ca_cert else {
                bail!("--fingerprint requires --ca-cert so the certificate chain can be verified");
            };
            let expected = normalise_fingerprint(expected);
            let actual = normalise_fingerprint(&fingerprint(ca_cert)?);
            if expected.is_empty() || expected != actual {
                bail!(
                    "CA certificate fingerprint mismatch: expected {}, got {}",
                    expected_fingerprint.unwrap_or("").trim(),
                    actual
                );
            }
        }
        let token = token
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .or_else(|| {
                std::env::var("FLOWLIST_SYNC_TOKEN")
                    .ok()
                    .map(|value| value.trim().to_string())
                    .filter(|value| !value.is_empty())
            })
            .ok_or_else(|| anyhow!("an HTTPS sync server needs --token or FLOWLIST_SYNC_TOKEN"))?;
        let mut builder = ureq::AgentBuilder::new()
            .timeout(IO_TIMEOUT)
            .timeout_connect(Duration::from_secs(10));
        if let Some(path) = ca_cert {
            builder = builder.tls_config(Arc::new(client_config(path)?));
        }
        let agent = builder.build();
        Ok(Self {
            base_url,
            token,
            agent,
        })
    }

    fn io_error(message: String) -> CoreError {
        CoreError::Io(std::io::Error::other(message))
    }

    fn get_json<T: DeserializeOwned>(&self, path: &str) -> flowlist_core::Result<T> {
        let url = format!("{}{}", self.base_url, path);
        let response = self
            .agent
            .get(&url)
            .set("Authorization", &format!("Bearer {}", self.token))
            .timeout(IO_TIMEOUT)
            .call();
        let body = match response {
            Ok(response) => response.into_string().map_err(|error| {
                Self::io_error(format!("reading sync server response: {error}"))
            })?,
            Err(ureq::Error::Status(code, response)) => {
                let body = response.into_string().unwrap_or_default();
                return Err(CoreError::invalid(format!(
                    "sync server returned HTTP {code}: {}",
                    body.trim()
                )));
            }
            Err(ureq::Error::Transport(error)) => {
                return Err(Self::io_error(format!(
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
    ) -> flowlist_core::Result<T> {
        let url = format!("{}{}", self.base_url, path);
        let body = serde_json::to_string(payload).map_err(CoreError::from)?;
        let response = self
            .agent
            .post(&url)
            .set("Authorization", &format!("Bearer {}", self.token))
            .set("Content-Type", "application/json")
            .timeout(IO_TIMEOUT)
            .send_string(&body);
        let body = match response {
            Ok(response) => response.into_string().map_err(|error| {
                Self::io_error(format!("reading sync server response: {error}"))
            })?,
            Err(ureq::Error::Status(code, response)) => {
                let body = response.into_string().unwrap_or_default();
                return Err(CoreError::invalid(format!(
                    "sync server returned HTTP {code}: {}",
                    body.trim()
                )));
            }
            Err(ureq::Error::Transport(error)) => {
                return Err(Self::io_error(format!(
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
    fn meta(&self) -> flowlist_core::Result<SyncStoreMeta> {
        let status: SyncStoreStatus = self.status()?;
        Ok(SyncStoreMeta {
            schema_version: flowlist_core::sync::SYNC_SCHEMA_VERSION,
            store_id: status.store_id,
            replicas: status.replicas,
        })
    }

    fn push(&self, ops: &[SyncOp]) -> flowlist_core::Result<SyncPushOutcome> {
        self.post_json("/api/v1/sync/push", &PushBody { ops })
    }

    fn ops_after(&self, after: u64) -> flowlist_core::Result<Vec<StoredSyncOp>> {
        let page: OpsPage = self.get_json(&format!("/api/v1/sync/ops?after={after}"))?;
        Ok(page.ops)
    }

    fn status(&self) -> flowlist_core::Result<SyncStoreStatus> {
        self.get_json("/api/v1/sync/status")
    }

    fn ack(&self, replica: &ReplicaId, cursor: u64) -> flowlist_core::Result<()> {
        #[derive(Serialize)]
        struct Body<'a> {
            replica: &'a ReplicaId,
            cursor: u64,
        }
        let _: serde_json::Value = self.post_json("/api/v1/sync/ack", &Body { replica, cursor })?;
        Ok(())
    }

    fn compact_store(&self, snapshot: SyncOp) -> flowlist_core::Result<SyncStoreCompactOutcome> {
        #[derive(Serialize)]
        struct Body {
            snapshot: SyncOp,
        }
        self.post_json("/api/v1/sync/compact", &Body { snapshot })
    }
}

/// Build a sync backend from a GUI/CLI target string: an `https://` URL or a
/// filesystem store directory. Plain `http://` is rejected.
pub fn backend_for_target(
    target: &str,
    token: &str,
    ca_cert: &str,
    fingerprint_value: Option<&str>,
) -> AnyResult<Box<dyn SyncTransport>> {
    let target = target.trim();
    if target.is_empty() {
        bail!("enter a sync store directory or https:// URL");
    }
    if target.starts_with("http://") {
        bail!("sync server URL must start with https://");
    }
    if target.starts_with("https://") {
        let token = (!token.trim().is_empty()).then_some(token.trim());
        let ca_cert = (!ca_cert.trim().is_empty()).then(|| Path::new(ca_cert.trim()));
        let client = HttpSyncClient::with_fingerprint(target, token, ca_cert, fingerprint_value)?;
        Ok(Box::new(client))
    } else {
        let store = SyncStore::open(target)?;
        Ok(Box::new(store))
    }
}

// ---------------------------------------------------------------------------
// Server

struct ServerOptions {
    store: PathBuf,
}

pub struct SyncServer {
    addr: SocketAddr,
    store: PathBuf,
    ca_cert: PathBuf,
    fingerprint: String,
    token: String,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl SyncServer {
    pub fn url(&self) -> String {
        let host = match self.addr.ip() {
            std::net::IpAddr::V4(ip) if ip.is_unspecified() => "127.0.0.1".to_string(),
            std::net::IpAddr::V6(ip) if ip.is_unspecified() => "[::1]".to_string(),
            std::net::IpAddr::V6(ip) => format!("[{ip}]"),
            ip => ip.to_string(),
        };
        format!("https://{host}:{}", self.addr.port())
    }

    pub fn store(&self) -> &Path {
        &self.store
    }

    pub fn ca_cert(&self) -> &Path {
        &self.ca_cert
    }

    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn wait(&self) {
        while !self.stop.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(200));
        }
    }
}

impl Drop for SyncServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub fn start_server(
    store_dir: &Path,
    bind: &str,
    port: u16,
    cert: Option<&Path>,
    key: Option<&Path>,
    hostnames: &[String],
) -> AnyResult<SyncServer> {
    std::fs::create_dir_all(store_dir)?;
    let _store = SyncStore::open(store_dir)?;
    let (ca_path, cert_path, key_path) = match (cert, key) {
        (Some(cert), Some(key)) => (cert.to_path_buf(), cert.to_path_buf(), key.to_path_buf()),
        (None, None) => ensure_auto_tls(store_dir, hostnames)?,
        _ => bail!("--cert and --key must be provided together"),
    };
    let fingerprint = fingerprint(&ca_path)?;
    let token = primary_token(store_dir)?;
    let tls_config = server_config(&cert_path, &key_path)?;

    let listener =
        TcpListener::bind((bind, port)).with_context(|| format!("binding {bind}:{port}"))?;
    listener.set_nonblocking(true)?;
    let addr = listener.local_addr()?;
    let options = Arc::new(ServerOptions {
        store: store_dir.to_path_buf(),
    });
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = stop.clone();
    let thread = thread::Builder::new()
        .name("flowlist-sync-https".to_string())
        .spawn(move || accept_loop(listener, tls_config, options, thread_stop))
        .context("starting HTTPS sync server thread")?;
    Ok(SyncServer {
        addr,
        store: store_dir.to_path_buf(),
        ca_cert: ca_path,
        fingerprint,
        token,
        stop,
        thread: Some(thread),
    })
}

fn accept_loop(
    listener: TcpListener,
    tls: Arc<rustls::ServerConfig>,
    options: Arc<ServerOptions>,
    stop: Arc<AtomicBool>,
) {
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _peer)) => {
                let _ = stream.set_nonblocking(false);
                let tls = tls.clone();
                let options = options.clone();
                thread::spawn(move || {
                    let connection = rustls::ServerConnection::new(tls);
                    match connection {
                        Ok(connection) => {
                            let mut stream = rustls::StreamOwned::new(connection, stream);
                            let result = handle_connection(&mut stream, &options);
                            stream.conn.send_close_notify();
                            let _ = stream.flush();
                            if let Err(error) = result {
                                eprintln!("https sync connection error: {error:#}");
                            }
                        }
                        Err(_) => {}
                    }
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(_) => thread::sleep(Duration::from_millis(250)),
        }
    }
}

struct Request {
    method: String,
    path: String,
    authorization: Option<String>,
    body: Vec<u8>,
}

fn find_header_end(bytes: &[u8]) -> Option<usize> {
    bytes.windows(4).position(|window| window == b"\r\n\r\n")
}

fn read_request(
    stream: &mut rustls::StreamOwned<rustls::ServerConnection, TcpStream>,
) -> AnyResult<Option<Request>> {
    let _ = stream.sock.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.sock.set_write_timeout(Some(IO_TIMEOUT));
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 8192];
    let header_end;
    loop {
        if let Some(position) = find_header_end(&bytes) {
            header_end = position + 4;
            break;
        }
        if bytes.len() > 128 * 1024 {
            bail!("request headers too large");
        }
        let read = stream.read(&mut buffer)?;
        if read == 0 {
            if bytes.is_empty() {
                return Ok(None);
            }
            bail!("incomplete HTTP request");
        }
        bytes.extend_from_slice(&buffer[..read]);
    }
    let header_text = String::from_utf8_lossy(&bytes[..header_end]);
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let path = parts.next().unwrap_or_default().to_string();
    let mut content_length = 0usize;
    let mut authorization = None;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().unwrap_or(0);
            } else if name.eq_ignore_ascii_case("authorization") {
                authorization = Some(value.trim().to_string());
            }
        }
    }
    if content_length > MAX_BODY {
        bail!("request body too large");
    }
    let mut body = bytes[header_end..].to_vec();
    if body.len() > content_length {
        body.truncate(content_length);
    }
    while body.len() < content_length {
        let read = stream.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&buffer[..read]);
        if body.len() > MAX_BODY {
            bail!("request body too large");
        }
    }
    Ok(Some(Request {
        method,
        path,
        authorization,
        body,
    }))
}

fn write_response<T: Serialize>(
    stream: &mut rustls::StreamOwned<rustls::ServerConnection, TcpStream>,
    status: u16,
    reason: &str,
    value: &T,
) -> AnyResult<()> {
    let body = serde_json::to_vec(value)?;
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(&body)?;
    stream.flush()?;
    Ok(())
}

fn constant_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

fn authorized(request: &Request, tokens: &TokensFile) -> bool {
    let Some(header) = request.authorization.as_deref() else {
        return false;
    };
    tokens.tokens.iter().any(|entry| {
        let expected = format!("Bearer {}", entry.token);
        constant_eq(header.as_bytes(), expected.as_bytes())
    })
}

#[derive(Deserialize)]
struct PushRequest {
    #[serde(default)]
    ops: Vec<SyncOp>,
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    error: &'a str,
}

#[derive(Deserialize)]
struct AckRequest {
    replica: ReplicaId,
    cursor: u64,
}

#[derive(Deserialize)]
struct CompactRequest {
    snapshot: SyncOp,
}

fn handle_connection(
    stream: &mut rustls::StreamOwned<rustls::ServerConnection, TcpStream>,
    options: &ServerOptions,
) -> AnyResult<()> {
    let Some(request) = read_request(stream)? else {
        return Ok(());
    };
    if request.method == "OPTIONS" {
        write!(
            stream,
            "HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n"
        )?;
        stream.flush()?;
        return Ok(());
    }
    let tokens = load_tokens(&options.store)?;
    if !authorized(&request, &tokens) {
        return write_response(
            stream,
            401,
            "Unauthorized",
            &ErrorBody {
                error: "missing or invalid bearer token",
            },
        );
    }
    let (path, query) = match request.path.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (request.path.as_str(), None),
    };
    let after = query
        .and_then(|query| {
            query.split('&').find_map(|part| {
                part.strip_prefix("after=")
                    .and_then(|value| value.parse::<u64>().ok())
            })
        })
        .unwrap_or(0);
    let store = SyncStore::open(&options.store)?;
    match (request.method.as_str(), path) {
        ("GET", "/api/v1/sync/status") => {
            let status = store.status()?;
            write_response(stream, 200, "OK", &status)
        }
        ("GET", "/api/v1/sync/ops") => {
            let ops = store.ops_after(after)?;
            let status = store.status()?;
            write_response(
                stream,
                200,
                "OK",
                &serde_json::json!({
                    "store_id": status.store_id,
                    "latest_order": status.latest_order,
                    "ops": ops,
                }),
            )
        }
        ("POST", "/api/v1/sync/push") => {
            let body: PushRequest = match serde_json::from_slice(&request.body) {
                Ok(body) => body,
                Err(error) => {
                    return write_response(
                        stream,
                        400,
                        "Bad Request",
                        &ErrorBody {
                            error: &format!("invalid JSON: {error}"),
                        },
                    );
                }
            };
            let outcome = store.push(&body.ops)?;
            write_response(stream, 200, "OK", &outcome)
        }
        ("POST", "/api/v1/sync/ack") => {
            let body: AckRequest = match serde_json::from_slice(&request.body) {
                Ok(body) => body,
                Err(error) => {
                    return write_response(
                        stream,
                        400,
                        "Bad Request",
                        &ErrorBody {
                            error: &format!("invalid JSON: {error}"),
                        },
                    );
                }
            };
            store.ack(&body.replica, body.cursor)?;
            write_response(stream, 200, "OK", &serde_json::json!({"ok": true}))
        }
        ("POST", "/api/v1/sync/compact") => {
            let body: CompactRequest = match serde_json::from_slice(&request.body) {
                Ok(body) => body,
                Err(error) => {
                    return write_response(
                        stream,
                        400,
                        "Bad Request",
                        &ErrorBody {
                            error: &format!("invalid JSON: {error}"),
                        },
                    );
                }
            };
            let outcome = store.compact_with_snapshot(body.snapshot)?;
            write_response(stream, 200, "OK", &outcome)
        }
        _ => write_response(
            stream,
            404,
            "Not Found",
            &ErrorBody {
                error: "unknown sync endpoint",
            },
        ),
    }
}

pub fn run_server(
    store: &Path,
    bind: &str,
    port: u16,
    cert: Option<&Path>,
    key: Option<&Path>,
    hostnames: &[String],
    options: &ServerOptionsPublic,
) -> AnyResult<()> {
    let server = start_server(store, bind, port, cert, key, hostnames)?;
    if !options.quiet {
        println!("Flowlist HTTPS sync server listening on {}", server.url());
        println!("Store: {}", server.store().display());
        println!("CA certificate: {}", server.ca_cert().display());
        println!("CA SHA-256: {}", server.fingerprint());
        println!("Bearer token (primary): {}", server.token());
        println!(
            "Manage device tokens with `flowlist sync token list|add|revoke --store {}`.",
            store.display()
        );
    }
    server.wait();
    Ok(())
}

/// Small option bag so the CLI can keep serve output quiet with `-q`.
pub struct ServerOptionsPublic {
    pub quiet: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use flowlist_core::command::{Command, NewTask};
    use flowlist_core::paths::DataPaths;
    use flowlist_core::store::Store;
    use flowlist_core::sync::SyncTransport;
    use std::time::Instant;

    fn add_task(store: &mut Store, title: &str) -> String {
        let id = store
            .execute(Command::CreateTask(NewTask::new(title)))
            .unwrap()
            .created[0]
            .clone();
        store.db().resolve_task(&id).unwrap().to_string()
    }

    fn wait_for_server(server: &SyncServer, client: &HttpSyncClient) {
        let start = Instant::now();
        let mut last_error = None;
        loop {
            match client.status() {
                Ok(_) => return,
                Err(error) => last_error = Some(error.to_string()),
            }
            if start.elapsed() > Duration::from_secs(5) {
                panic!("HTTPS sync server did not become reachable: {last_error:?}");
            }
            thread::sleep(Duration::from_millis(50));
            let _ = server;
        }
    }

    #[test]
    fn https_sync_server_round_trips_and_requires_https_token_and_ca() {
        let dir = tempfile::tempdir().unwrap();
        let store_dir = dir.path().join("store");
        let server = start_server(&store_dir, "127.0.0.1", 0, None, None, &[]).unwrap();
        let url = server.url();
        let client =
            HttpSyncClient::new(&url, Some(server.token()), Some(server.ca_cert())).unwrap();
        wait_for_server(&server, &client);

        let status = client.status().unwrap();
        assert_eq!(status.ops, 0);
        assert_eq!(status.latest_order, 0);

        assert!(HttpSyncClient::new("http://127.0.0.1:1", Some("x"), None).is_err());
        let bad_token =
            HttpSyncClient::new(&url, Some("wrong-token"), Some(server.ca_cert())).unwrap();
        assert!(bad_token.status().is_err());
        assert!(HttpSyncClient::new(&url, None, Some(server.ca_cert())).is_err());
        let pinned = HttpSyncClient::with_fingerprint(
            &url,
            Some(server.token()),
            Some(server.ca_cert()),
            Some(server.fingerprint()),
        )
        .unwrap();
        assert!(pinned.status().is_ok());
        assert!(
            HttpSyncClient::with_fingerprint(
                &url,
                Some(server.token()),
                Some(server.ca_cert()),
                Some("00:11"),
            )
            .is_err()
        );
        assert!(
            HttpSyncClient::with_fingerprint(
                &url,
                Some(server.token()),
                None,
                Some(server.fingerprint()),
            )
            .is_err()
        );

        let paths_a = DataPaths::new(dir.path().join("a"));
        let paths_b = DataPaths::new(dir.path().join("b"));
        let mut a = Store::open(paths_a).unwrap();
        let task_a = add_task(&mut a, "HTTPS task A");
        a.sync_init().unwrap();
        let push = a.sync_push_backend(&client).unwrap();
        assert_eq!(push.accepted, 1);

        let mut b = Store::open(paths_b).unwrap();
        b.sync_init().unwrap();
        let pull = b.sync_pull_backend(&client).unwrap();
        assert_eq!(pull.applied, 1);
        assert!(pull.conflicts.is_empty(), "{:?}", pull.conflicts);
        assert!(
            b.db()
                .tasks
                .contains_key(&flowlist_core::ids::TaskId::from(task_a.as_str()))
        );

        let task_b = add_task(&mut b, "HTTPS task B");
        b.sync_push_backend(&client).unwrap();
        let pull = a.sync_pull_backend(&client).unwrap();
        assert_eq!(pull.applied, 1);
        assert!(pull.conflicts.is_empty(), "{:?}", pull.conflicts);
        assert!(
            a.db()
                .tasks
                .contains_key(&flowlist_core::ids::TaskId::from(task_b.as_str()))
        );
        assert_eq!(client.status().unwrap().latest_order, 2);

        let status = a.sync_status(None).unwrap();
        assert!(status.enabled);
        assert_eq!(status.pushed.len(), 1);

        // Rotating the token takes effect immediately; the old token stops
        // working for a running server.
        let old_token = server.token().to_string();
        let new_token = rotate_token(&store_dir).unwrap();
        assert_ne!(old_token, new_token);
        let fresh = HttpSyncClient::new(&url, Some(&new_token), Some(server.ca_cert())).unwrap();
        assert!(fresh.status().is_ok());
        assert!(client.status().is_err());
        let renewed = HttpSyncClient::new(&url, Some(&new_token), Some(server.ca_cert())).unwrap();
        assert!(renewed.status().is_ok());

        let phone = add_token(&store_dir, "Phone").unwrap();
        let phone_client =
            HttpSyncClient::new(&url, Some(&phone.token), Some(server.ca_cert())).unwrap();
        assert!(phone_client.status().is_ok());
        assert_eq!(list_tokens(&store_dir).unwrap().len(), 2);
        revoke_token(&store_dir, "Phone").unwrap();
        assert!(phone_client.status().is_err());
        let renewed = HttpSyncClient::new(&url, Some(&new_token), Some(server.ca_cert())).unwrap();
        assert!(renewed.status().is_ok());
        assert!(rotate_cert(&store_dir).unwrap());
        assert!(!rotate_cert(&store_dir).unwrap());
    }
}
