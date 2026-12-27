//! Signed outgoing webhooks and their persistent delivery log.
//!
//! Only an explicit `flowlist workspace ...` command creates the log file, so
//! ordinary personal libraries never gain webhook state.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use flowlist_core::ids::ProjectId;
use flowlist_core::time::now;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::workspace_config::{WebhookEvent, WorkspaceConfig, random_hex, write_private_json};

const MAX_ATTEMPTS: u32 = 6;
const RECORD_LIMIT: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryStatus {
    Pending,
    Delivered,
    Failed,
}

impl DeliveryStatus {
    pub fn slug(self) -> &'static str {
        match self {
            DeliveryStatus::Pending => "pending",
            DeliveryStatus::Delivered => "delivered",
            DeliveryStatus::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Delivery {
    pub id: String,
    pub event: WebhookEvent,
    pub endpoint_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub attempts: u32,
    #[serde(default = "default_max_attempts")]
    pub max_attempts: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_attempt_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivered_at: Option<DateTime<Utc>>,
    pub status: DeliveryStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_status: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<Value>,
}

fn default_max_attempts() -> u32 {
    MAX_ATTEMPTS
}

impl Delivery {
    /// Operator-facing shape: omit the full payload.
    pub fn public_value(&self) -> Value {
        json!({
            "id": self.id,
            "event": self.event,
            "endpoint_id": self.endpoint_id,
            "project_id": self.project_id,
            "url": self.url,
            "created_at": self.created_at.to_rfc3339(),
            "attempts": self.attempts,
            "max_attempts": self.max_attempts,
            "next_attempt_at": self.next_attempt_at.map(|at| at.to_rfc3339()),
            "delivered_at": self.delivered_at.map(|at| at.to_rfc3339()),
            "status": self.status,
            "last_status": self.last_status,
            "last_error": self.last_error,
        })
    }
}

struct Inner {
    path: PathBuf,
    records: Mutex<Vec<Delivery>>,
    stop: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct Queue {
    inner: Arc<Inner>,
}

impl Queue {
    pub fn open(path: PathBuf, stop: Arc<AtomicBool>) -> Result<Self> {
        let records = load_records(&path)?;
        Ok(Self {
            inner: Arc::new(Inner {
                path,
                records: Mutex::new(records),
                stop,
            }),
        })
    }

    pub fn emit(
        &self,
        config: &WorkspaceConfig,
        event: WebhookEvent,
        project_id: Option<&ProjectId>,
        data: Value,
    ) -> Result<usize> {
        let targets: Vec<(String, String, String)> = config
            .webhooks
            .iter()
            .filter(|endpoint| {
                endpoint.active
                    && endpoint.events.contains(&event)
                    && (event == WebhookEvent::WebhookPing
                        || endpoint.projects.is_empty()
                        || project_id.is_some_and(|id| endpoint.projects.contains(id)))
            })
            .map(|endpoint| {
                (
                    endpoint.id.clone(),
                    endpoint.url.clone(),
                    endpoint.secret.clone(),
                )
            })
            .collect();
        if targets.is_empty() {
            return Ok(0);
        }
        let created_at = now();
        let mut queued = Vec::with_capacity(targets.len());
        {
            let mut records = self.lock();
            for (endpoint_id, url, secret) in &targets {
                let id = format!("dlv_{}", random_hex(10));
                let envelope = json!({
                    "id": id,
                    "event": event,
                    "created_at": created_at.to_rfc3339(),
                    "workspace": {
                        "id": config.id,
                        "name": config.name,
                    },
                    "data": data,
                });
                let delivery = Delivery {
                    id: id.clone(),
                    event,
                    endpoint_id: endpoint_id.clone(),
                    project_id: project_id.cloned(),
                    url: Some(url.clone()),
                    created_at,
                    attempts: 0,
                    max_attempts: MAX_ATTEMPTS,
                    next_attempt_at: Some(created_at),
                    delivered_at: None,
                    status: DeliveryStatus::Pending,
                    last_status: None,
                    last_error: None,
                    payload: Some(envelope),
                };
                records.push(delivery);
                queued.push((id, secret.clone()));
            }
            prune(&mut records);
            self.persist_locked(&records)?;
        }
        let count = queued.len();
        for (id, secret) in queued {
            spawn_worker(self.inner.clone(), id, secret);
        }
        Ok(count)
    }

    /// Resume pending deliveries after a server restart using the current
    /// endpoint secrets. Endpoints removed from config fail their deliveries.
    pub fn resume_pending(&self, config: &WorkspaceConfig) {
        let mut to_spawn = Vec::new();
        let mut changed = false;
        {
            let mut records = self.lock();
            for record in records.iter_mut() {
                if record.status != DeliveryStatus::Pending {
                    continue;
                }
                if record.payload.is_none() {
                    record.status = DeliveryStatus::Failed;
                    record.last_error = Some("delivery payload is unavailable".to_string());
                    record.next_attempt_at = None;
                    changed = true;
                    continue;
                }
                let Some(endpoint) = config
                    .webhooks
                    .iter()
                    .find(|endpoint| endpoint.id == record.endpoint_id && endpoint.active)
                else {
                    record.status = DeliveryStatus::Failed;
                    record.last_error = Some("webhook endpoint is no longer active".to_string());
                    record.next_attempt_at = None;
                    changed = true;
                    continue;
                };
                if record.url.as_deref() != Some(endpoint.url.as_str()) {
                    record.url = Some(endpoint.url.clone());
                    changed = true;
                }
                to_spawn.push((record.id.clone(), endpoint.secret.clone()));
            }
            if changed {
                let _ = self.persist_locked(&records);
            }
        }
        for (id, secret) in to_spawn {
            spawn_worker(self.inner.clone(), id, secret);
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Delivery>> {
        self.inner
            .records
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn persist_locked(&self, records: &[Delivery]) -> Result<()> {
        write_private_json(&self.inner.path, &records)
    }
}

pub fn load_records(path: &Path) -> Result<Vec<Delivery>> {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let records: Vec<Delivery> = serde_json::from_str(&text)
                .with_context(|| format!("parsing workspace delivery log {}", path.display()))?;
            Ok(records)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => {
            Err(error).with_context(|| format!("reading workspace delivery log {}", path.display()))
        }
    }
}

pub fn read_deliveries(path: &Path) -> Result<Vec<Delivery>> {
    load_records(path)
}

fn prune(records: &mut Vec<Delivery>) {
    while records.len() > RECORD_LIMIT {
        let Some(index) = records
            .iter()
            .position(|record| record.status != DeliveryStatus::Pending)
        else {
            break;
        };
        records.remove(index);
    }
}

fn spawn_worker(inner: Arc<Inner>, delivery_id: String, secret: String) {
    let _ = thread::Builder::new()
        .name("flowlist-webhook".to_string())
        .spawn(move || work(inner, delivery_id, secret));
}

fn work(inner: Arc<Inner>, id: String, secret: String) {
    loop {
        if inner.stop.load(Ordering::Relaxed) {
            return;
        }
        let record = {
            let records = inner
                .records
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            records.iter().find(|record| record.id == id).cloned()
        };
        let Some(record) = record else {
            return;
        };
        if record.status != DeliveryStatus::Pending {
            return;
        }
        if let Some(next) = record.next_attempt_at {
            let wait = next.signed_duration_since(now());
            if wait > chrono::Duration::zero() {
                let millis = wait.num_milliseconds().clamp(1, 100) as u64;
                thread::sleep(Duration::from_millis(millis));
                continue;
            }
        }
        let Some(payload) = record.payload.clone() else {
            finish_failed(
                &inner,
                &id,
                "delivery payload is unavailable".to_string(),
                None,
            );
            return;
        };
        let url = record.url.clone().unwrap_or_default();
        let body = match serde_json::to_vec(&payload) {
            Ok(body) => body,
            Err(error) => {
                finish_failed(&inner, &id, error.to_string(), None);
                return;
            }
        };
        let attempt = record.attempts + 1;
        let signature = sign_payload(&secret, &body);
        let outcome = post_delivery(&url, &record, &body, &signature, attempt);
        let terminal = update_after_attempt(&inner, &id, outcome);
        if terminal {
            return;
        }
    }
}

enum AttemptOutcome {
    Delivered(u16),
    Retryable(Option<u16>, String),
    Fatal(Option<u16>, String),
}

fn post_delivery(
    url: &str,
    record: &Delivery,
    body: &[u8],
    signature: &str,
    attempt: u32,
) -> AttemptOutcome {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(10))
        .build();
    let response = agent
        .post(url)
        .set("Content-Type", "application/json")
        .set(
            "User-Agent",
            concat!("Flowlist-Workspace/", env!("CARGO_PKG_VERSION")),
        )
        .set("X-Flowlist-Event", record.event.slug())
        .set("X-Flowlist-Delivery", &record.id)
        .set("X-Flowlist-Attempt", &attempt.to_string())
        .set("X-Flowlist-Signature", signature)
        .send_bytes(body);
    match response {
        Ok(response) => {
            let status = response.status();
            let _ = response.into_string();
            if (200..300).contains(&status) {
                AttemptOutcome::Delivered(status)
            } else if status == 429 || status >= 500 {
                AttemptOutcome::Retryable(Some(status), format!("HTTP {status}"))
            } else {
                AttemptOutcome::Fatal(Some(status), format!("HTTP {status}"))
            }
        }
        Err(ureq::Error::Status(status, response)) => {
            let _ = response.into_string();
            if status == 429 || status >= 500 {
                AttemptOutcome::Retryable(Some(status), format!("HTTP {status}"))
            } else {
                AttemptOutcome::Fatal(Some(status), format!("HTTP {status}"))
            }
        }
        Err(ureq::Error::Transport(error)) => {
            AttemptOutcome::Retryable(None, format!("transport error: {error}"))
        }
    }
}

fn update_after_attempt(inner: &Arc<Inner>, id: &str, outcome: AttemptOutcome) -> bool {
    let mut records = inner
        .records
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(record) = records.iter_mut().find(|record| record.id == id) else {
        return true;
    };
    record.attempts = record.attempts.saturating_add(1);
    record.next_attempt_at = None;
    let terminal = match outcome {
        AttemptOutcome::Delivered(status) => {
            record.status = DeliveryStatus::Delivered;
            record.delivered_at = Some(now());
            record.last_status = Some(status);
            record.last_error = None;
            true
        }
        AttemptOutcome::Fatal(status, error) => {
            record.status = DeliveryStatus::Failed;
            record.last_status = status;
            record.last_error = Some(error);
            true
        }
        AttemptOutcome::Retryable(status, error) => {
            record.last_status = status;
            record.last_error = Some(error);
            if record.attempts >= record.max_attempts {
                record.status = DeliveryStatus::Failed;
                true
            } else {
                record.status = DeliveryStatus::Pending;
                let delay = backoff(record.attempts);
                record.next_attempt_at = Some(now() + delay);
                false
            }
        }
    };
    let _ = write_private_json(&inner.path, &*records);
    terminal
}

fn finish_failed(inner: &Arc<Inner>, id: &str, error: String, status: Option<u16>) {
    let mut records = inner
        .records
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(record) = records.iter_mut().find(|record| record.id == id) {
        record.status = DeliveryStatus::Failed;
        record.next_attempt_at = None;
        record.last_status = status;
        record.last_error = Some(error);
        let _ = write_private_json(&inner.path, &*records);
    }
}

fn backoff(attempts: u32) -> chrono::Duration {
    let exponent = attempts.saturating_sub(1).min(6);
    let seconds = (1u64 << exponent).min(60);
    chrono::Duration::seconds(seconds as i64)
}

pub(crate) fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut key_block = [0u8; BLOCK];
    if key.len() > BLOCK {
        let digest = Sha256::digest(key);
        key_block[..32].copy_from_slice(&digest);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut inner_pad = [0x36u8; BLOCK];
    let mut outer_pad = [0x5cu8; BLOCK];
    for index in 0..BLOCK {
        inner_pad[index] ^= key_block[index];
        outer_pad[index] ^= key_block[index];
    }
    let mut inner = Sha256::new();
    inner.update(inner_pad);
    inner.update(message);
    let inner_hash = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(outer_pad);
    outer.update(inner_hash);
    let digest = outer.finalize();
    let mut result = [0u8; 32];
    result.copy_from_slice(&digest);
    result
}

pub fn sign_payload(secret: &str, body: &[u8]) -> String {
    let digest = hmac_sha256(secret.as_bytes(), body);
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("sha256={hex}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_matches_rfc_4231_vector() {
        let key = [0x0bu8; 20];
        let digest = hmac_sha256(&key, b"Hi There");
        let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(
            hex,
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn delivery_log_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deliveries.json");
        let stop = Arc::new(AtomicBool::new(false));
        let queue = Queue::open(path.clone(), stop.clone()).unwrap();
        let mut config = WorkspaceConfig::new("Accounts").unwrap();
        config
            .add_webhook(
                "http://127.0.0.1:1/unreachable",
                Some("secret".into()),
                [WebhookEvent::TaskCreated].into_iter().collect(),
                Default::default(),
            )
            .unwrap();
        // Stub the endpoint by direct record check rather than waiting on a port.
        let count = queue
            .emit(
                &config,
                WebhookEvent::TaskCreated,
                None,
                json!({"hello": true}),
            )
            .unwrap();
        assert_eq!(count, 1);
        let records = read_deliveries(&path).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].event, WebhookEvent::TaskCreated);
        assert_eq!(records[0].payload.as_ref().unwrap()["data"]["hello"], true);
        stop.store(true, Ordering::Relaxed);
    }
}
