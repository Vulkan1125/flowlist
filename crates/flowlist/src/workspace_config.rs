//! Persistent configuration for an opt-in Flowlist Workspace server.
//!
//! The file lives beside a dedicated workspace library (`workspace.json`) and
//! is only created by explicit `flowlist workspace ...` commands. Ordinary
//! personal libraries never read or write it.

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use flowlist_core::ids::ProjectId;
use flowlist_core::model::Actor;
use flowlist_core::time::now;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub const CONFIG_SCHEMA_VERSION: u32 = 1;

/// Capabilities granted to a Workspace service token.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TokenScope {
    TasksRead,
    TasksCreate,
    TasksUpdate,
    CommentsCreate,
    WebhooksManage,
}

impl TokenScope {
    pub const ALL: [TokenScope; 5] = [
        TokenScope::TasksRead,
        TokenScope::TasksCreate,
        TokenScope::TasksUpdate,
        TokenScope::CommentsCreate,
        TokenScope::WebhooksManage,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            TokenScope::TasksRead => "tasks.read",
            TokenScope::TasksCreate => "tasks.create",
            TokenScope::TasksUpdate => "tasks.update",
            TokenScope::CommentsCreate => "comments.create",
            TokenScope::WebhooksManage => "webhooks.manage",
        }
    }
}

impl fmt::Display for TokenScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.slug())
    }
}

impl FromStr for TokenScope {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "tasks.read" | "tasks:read" => Ok(TokenScope::TasksRead),
            "tasks.create" | "tasks:create" => Ok(TokenScope::TasksCreate),
            "tasks.update" | "tasks:update" => Ok(TokenScope::TasksUpdate),
            "comments.create" | "comments:create" => Ok(TokenScope::CommentsCreate),
            "webhooks.manage" | "webhooks:manage" => Ok(TokenScope::WebhooksManage),
            other => bail!(
                "unknown token scope “{other}” (expected tasks.read, tasks.create, tasks.update, comments.create or webhooks.manage)"
            ),
        }
    }
}

impl Serialize for TokenScope {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(self.slug())
    }
}

impl<'de> Deserialize<'de> for TokenScope {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        value.parse().map_err(serde::de::Error::custom)
    }
}

/// Events delivered to outgoing webhooks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WebhookEvent {
    TaskCreated,
    TaskUpdated,
    TaskCompleted,
    TaskReassigned,
    TaskClaimed,
    CommentCreated,
    WebhookPing,
}

impl WebhookEvent {
    pub const ALL: [WebhookEvent; 7] = [
        WebhookEvent::TaskCreated,
        WebhookEvent::TaskUpdated,
        WebhookEvent::TaskCompleted,
        WebhookEvent::TaskReassigned,
        WebhookEvent::TaskClaimed,
        WebhookEvent::CommentCreated,
        WebhookEvent::WebhookPing,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            WebhookEvent::TaskCreated => "task.created",
            WebhookEvent::TaskUpdated => "task.updated",
            WebhookEvent::TaskCompleted => "task.completed",
            WebhookEvent::TaskReassigned => "task.reassigned",
            WebhookEvent::TaskClaimed => "task.claimed",
            WebhookEvent::CommentCreated => "comment.created",
            WebhookEvent::WebhookPing => "webhook.ping",
        }
    }
}

impl fmt::Display for WebhookEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.slug())
    }
}

impl FromStr for WebhookEvent {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "task.created" => Ok(WebhookEvent::TaskCreated),
            "task.updated" => Ok(WebhookEvent::TaskUpdated),
            "task.completed" => Ok(WebhookEvent::TaskCompleted),
            "task.reassigned" => Ok(WebhookEvent::TaskReassigned),
            "task.claimed" => Ok(WebhookEvent::TaskClaimed),
            "comment.created" => Ok(WebhookEvent::CommentCreated),
            "webhook.ping" => Ok(WebhookEvent::WebhookPing),
            other => bail!(
                "unknown webhook event “{other}” (expected task.created, task.updated, task.completed, task.reassigned, task.claimed, comment.created or webhook.ping)"
            ),
        }
    }
}

impl Serialize for WebhookEvent {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(self.slug())
    }
}

impl<'de> Deserialize<'de> for WebhookEvent {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        value.parse().map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberRole {
    Owner,
    Admin,
    Member,
}

impl MemberRole {
    pub fn slug(self) -> &'static str {
        match self {
            MemberRole::Owner => "owner",
            MemberRole::Admin => "admin",
            MemberRole::Member => "member",
        }
    }
}

impl fmt::Display for MemberRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.slug())
    }
}

impl FromStr for MemberRole {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "owner" => Ok(MemberRole::Owner),
            "admin" => Ok(MemberRole::Admin),
            "member" => Ok(MemberRole::Member),
            other => bail!("unknown member role “{other}” (expected owner, admin or member)"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberStatus {
    Active,
    Invited,
    Removed,
}

impl MemberStatus {
    pub fn slug(self) -> &'static str {
        match self {
            MemberStatus::Active => "active",
            MemberStatus::Invited => "invited",
            MemberStatus::Removed => "removed",
        }
    }
}

impl fmt::Display for MemberStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.slug())
    }
}

impl FromStr for MemberStatus {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "active" => Ok(MemberStatus::Active),
            "invited" => Ok(MemberStatus::Invited),
            "removed" => Ok(MemberStatus::Removed),
            other => bail!("unknown member status “{other}” (expected active, invited or removed)"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorkspaceMember {
    pub actor: Actor,
    pub role: MemberRole,
    pub status: MemberStatus,
    pub added_at: DateTime<Utc>,
}

impl WorkspaceMember {
    pub fn public_value(&self) -> Value {
        json!({
            "actor": self.actor,
            "role": self.role,
            "status": self.status,
            "added_at": self.added_at.to_rfc3339(),
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ServiceToken {
    pub id: String,
    pub name: String,
    /// Non-secret display hint (prefix and last four characters).
    pub token_hint: String,
    /// SHA-256 hex of the full bearer token. The token itself is never stored.
    pub token_hash: String,
    #[serde(default)]
    pub scopes: BTreeSet<TokenScope>,
    #[serde(default)]
    pub projects: BTreeSet<ProjectId>,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_at: Option<DateTime<Utc>>,
}

impl ServiceToken {
    pub fn is_active(&self) -> bool {
        self.revoked_at.is_none()
    }

    pub fn public_value(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "hint": self.token_hint,
            "scopes": self.scopes,
            "projects": self.projects,
            "created_at": self.created_at.to_rfc3339(),
            "revoked_at": self.revoked_at.map(|at| at.to_rfc3339()),
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WebhookEndpoint {
    pub id: String,
    pub url: String,
    /// Shared HMAC-SHA256 signing secret. Kept in the private workspace config
    /// so the server can sign every delivery; output redacts it.
    pub secret: String,
    #[serde(default)]
    pub events: BTreeSet<WebhookEvent>,
    /// Empty means every shared project in this workspace.
    #[serde(default)]
    pub projects: BTreeSet<ProjectId>,
    #[serde(default = "default_true")]
    pub active: bool,
    pub created_at: DateTime<Utc>,
}

impl WebhookEndpoint {
    pub fn public_value(&self) -> Value {
        json!({
            "id": self.id,
            "url": self.url,
            "events": self.events,
            "projects": self.projects,
            "active": self.active,
            "created_at": self.created_at.to_rfc3339(),
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorkspaceConfig {
    #[serde(default = "default_schema")]
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub members: Vec<WorkspaceMember>,
    #[serde(default)]
    pub tokens: Vec<ServiceToken>,
    #[serde(default)]
    pub webhooks: Vec<WebhookEndpoint>,
    /// Shared HMAC key for verifying signed identity handoff tokens. Created
    /// with the workspace config and kept private like webhook secrets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handoff_secret: Option<String>,
    /// This device's local actor for "Assigned to me" and actor-attributed
    /// edits. Optional; ordinary personal libraries never have a config.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_actor: Option<Actor>,
    /// Expiry of a linked local actor when it came from a signed handoff
    /// token. Manual `workspace me` selections have no expiry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_link_expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

fn default_schema() -> u32 {
    CONFIG_SCHEMA_VERSION
}

fn default_true() -> bool {
    true
}

impl WorkspaceConfig {
    pub fn new(name: impl Into<String>) -> Result<Self> {
        let name = name.into().trim().to_string();
        if name.is_empty() {
            bail!("workspace name cannot be empty");
        }
        let at = now();
        Ok(Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            id: format!("ws_{}", random_hex(8)),
            name,
            members: Vec::new(),
            tokens: Vec::new(),
            webhooks: Vec::new(),
            handoff_secret: Some(format!("flwhsec_{}", random_hex(32))),
            local_actor: None,
            local_link_expires_at: None,
            created_at: at,
            updated_at: at,
        })
    }

    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading workspace config {}", path.display()))?;
        let config: Self = serde_json::from_str(&text)
            .with_context(|| format!("parsing workspace config {}", path.display()))?;
        config.validate()?;
        Ok(config)
    }

    pub fn load_if_exists(path: &Path) -> Result<Option<Self>> {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let config: Self = serde_json::from_str(&text)
                    .with_context(|| format!("parsing workspace config {}", path.display()))?;
                config.validate()?;
                Ok(Some(config))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => {
                Err(error).with_context(|| format!("reading workspace config {}", path.display()))
            }
        }
    }

    pub fn validate(&self) -> Result<()> {
        if self.schema_version > CONFIG_SCHEMA_VERSION {
            bail!(
                "workspace config schema {} is newer than this Flowlist build supports ({CONFIG_SCHEMA_VERSION})",
                self.schema_version
            );
        }
        if self.id.trim().is_empty() {
            bail!("workspace id cannot be empty");
        }
        if self.name.trim().is_empty() {
            bail!("workspace name cannot be empty");
        }
        let mut members = BTreeSet::new();
        for member in &self.members {
            member
                .actor
                .validate()
                .context("validating workspace member actor")?;
            let key = (member.actor.provider.clone(), member.actor.id.clone());
            if !members.insert(key) {
                bail!(
                    "duplicate workspace member {} ({})",
                    member.actor.id,
                    member.actor.provider
                );
            }
        }
        if let Some(secret) = &self.handoff_secret
            && secret.trim().is_empty()
        {
            bail!("workspace handoff secret cannot be empty");
        }
        if let Some(actor) = &self.local_actor {
            actor
                .validate()
                .context("validating local workspace actor")?;
        }
        let mut token_ids = BTreeSet::new();
        for token in &self.tokens {
            if token.id.trim().is_empty() || token.name.trim().is_empty() {
                bail!("workspace token id and name cannot be empty");
            }
            if !token_ids.insert(token.id.as_str()) {
                bail!("duplicate workspace token id {}", token.id);
            }
            if token.token_hash.len() != 64
                || !token.token_hash.chars().all(|c| c.is_ascii_hexdigit())
            {
                bail!("workspace token {} has an invalid token hash", token.id);
            }
            if token.scopes.is_empty() {
                bail!("workspace token {} has no scopes", token.id);
            }
            if token.projects.is_empty() {
                bail!("workspace token {} has no project allowlist", token.id);
            }
        }
        let mut webhook_ids = BTreeSet::new();
        for webhook in &self.webhooks {
            if webhook.id.trim().is_empty() {
                bail!("webhook id cannot be empty");
            }
            if !webhook_ids.insert(webhook.id.as_str()) {
                bail!("duplicate webhook id {}", webhook.id);
            }
            validate_webhook_url(&webhook.url)?;
            if webhook.secret.trim().is_empty() {
                bail!("webhook {} has an empty secret", webhook.id);
            }
            if webhook.events.is_empty() {
                bail!("webhook {} has no subscribed events", webhook.id);
            }
        }
        Ok(())
    }

    pub fn save(&mut self, path: &Path) -> Result<()> {
        self.schema_version = CONFIG_SCHEMA_VERSION;
        self.updated_at = now();
        self.validate()?;
        write_private_json(path, self)
    }

    pub fn active_member(&self, actor: &Actor) -> Option<&WorkspaceMember> {
        self.members
            .iter()
            .find(|member| member.status == MemberStatus::Active && member.actor.same_actor(actor))
    }

    /// The configured local actor, resolved to the current active member entry
    /// so a renamed member keeps its latest display name. A linked actor stops
    /// resolving once its signed handoff expires.
    pub fn me(&self) -> Option<&Actor> {
        if self
            .local_link_expires_at
            .is_some_and(|expires| expires <= now())
        {
            return None;
        }
        let actor = self.local_actor.as_ref()?;
        self.active_member(actor).map(|member| &member.actor)
    }

    /// Select the local actor manually (no expiry). It must be an active
    /// workspace member so a removed member cannot keep acting locally.
    pub fn set_me(&mut self, actor: &Actor) -> Result<()> {
        let Some(member) = self.active_member(actor) else {
            bail!(
                "actor {} ({}) is not an active workspace member; add them first",
                actor.id,
                actor.provider
            );
        };
        self.local_actor = Some(member.actor.clone());
        self.local_link_expires_at = None;
        Ok(())
    }

    /// Install an active member as the local actor until a signed handoff
    /// expires. The caller has already verified the handoff signature.
    pub fn set_linked_me(&mut self, actor: &Actor, expires_at: DateTime<Utc>) -> Result<()> {
        if expires_at <= now() {
            bail!("handoff token has expired");
        }
        let Some(member) = self.active_member(actor) else {
            bail!(
                "actor {} ({}) is not an active workspace member",
                actor.id,
                actor.provider
            );
        };
        self.local_actor = Some(member.actor.clone());
        self.local_link_expires_at = Some(expires_at);
        Ok(())
    }

    pub fn clear_me(&mut self) {
        self.local_actor = None;
        self.local_link_expires_at = None;
    }

    pub fn linked_until(&self) -> Option<DateTime<Utc>> {
        let expires = self.local_link_expires_at?;
        (expires > now()).then_some(expires)
    }

    pub fn handoff_secret(&self) -> Option<&str> {
        self.handoff_secret
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
    }

    pub fn rotate_handoff_secret(&mut self) -> String {
        let secret = format!("flwhsec_{}", random_hex(32));
        self.handoff_secret = Some(secret.clone());
        secret
    }

    /// Resolve an actor spec such as `42`, `provider:42`, or a unique member id
    /// from the active member list, filling in the member's display name.
    pub fn resolve_actor(
        &self,
        spec: &str,
        provider: Option<&str>,
        name: Option<&str>,
    ) -> Result<Actor> {
        let spec = spec.trim();
        if spec.is_empty() {
            bail!("actor id cannot be empty");
        }
        let explicit_provider = provider.map(str::trim).filter(|value| !value.is_empty());
        let has_colon = spec.contains(':');
        let mut actor = parse_actor_spec(spec, explicit_provider, name)?;
        if let Some(member) = self.active_member(&actor) {
            return Ok(member.actor.clone());
        }
        if explicit_provider.is_none() && !has_colon {
            let matches: Vec<&WorkspaceMember> = self
                .members
                .iter()
                .filter(|member| member.status == MemberStatus::Active && member.actor.id == spec)
                .collect();
            if matches.len() == 1 {
                return Ok(matches[0].actor.clone());
            }
        }
        actor.name = actor.name.trim().to_string();
        Ok(actor)
    }

    /// Projects explicitly shared with Workspace integrations (the union of
    /// active token allow-lists and any webhook project filters).
    pub fn shared_projects(&self) -> BTreeSet<ProjectId> {
        let mut projects = BTreeSet::new();
        for token in self.tokens.iter().filter(|token| token.is_active()) {
            projects.extend(token.projects.iter().cloned());
        }
        for webhook in self.webhooks.iter().filter(|webhook| webhook.active) {
            projects.extend(webhook.projects.iter().cloned());
        }
        projects
    }

    pub fn add_member(&mut self, actor: Actor, role: MemberRole) -> Result<&WorkspaceMember> {
        actor.validate()?;
        let at = now();
        if let Some(index) = self
            .members
            .iter()
            .position(|member| member.actor.same_actor(&actor))
        {
            let member = &mut self.members[index];
            member.actor = actor;
            member.role = role;
            member.status = MemberStatus::Active;
            if member.added_at > at {
                member.added_at = at;
            }
            return Ok(&self.members[index]);
        }
        self.members.push(WorkspaceMember {
            actor,
            role,
            status: MemberStatus::Active,
            added_at: at,
        });
        Ok(self.members.last().expect("member was inserted"))
    }

    pub fn remove_member(&mut self, provider: &str, id: &str) -> Result<WorkspaceMember> {
        let Some(member) = self
            .members
            .iter_mut()
            .find(|member| member.actor.provider == provider && member.actor.id == id)
        else {
            bail!("workspace member {id} ({provider}) was not found");
        };
        member.status = MemberStatus::Removed;
        Ok(member.clone())
    }

    pub fn resolve_member_spec(&self, spec: &str, provider: Option<&str>) -> Result<String> {
        let provider = provider.unwrap_or("external");
        if self
            .members
            .iter()
            .any(|member| member.actor.provider == provider && member.actor.id == spec)
        {
            return Ok(spec.to_string());
        }
        let matches: Vec<&str> = self
            .members
            .iter()
            .filter(|member| member.actor.provider == provider)
            .map(|member| member.actor.id.as_str())
            .filter(|id| id.starts_with(spec) || id.ends_with(spec))
            .collect();
        match matches.as_slice() {
            [] => bail!("workspace member {spec} ({provider}) was not found"),
            [only] => Ok((*only).to_string()),
            _ => bail!("workspace member “{spec}” is ambiguous"),
        }
    }

    pub fn add_token(
        &mut self,
        name: &str,
        scopes: BTreeSet<TokenScope>,
        projects: BTreeSet<ProjectId>,
    ) -> Result<(ServiceToken, String)> {
        let name = name.trim();
        if name.is_empty() {
            bail!("token name cannot be empty");
        }
        if scopes.is_empty() {
            bail!("at least one token scope is required");
        }
        if projects.is_empty() {
            bail!("at least one project allowlist entry is required");
        }
        let raw = format!("flws_{}", random_hex(32));
        let hash = hash_token(&raw);
        let hint = token_hint(&raw);
        let token = ServiceToken {
            id: format!("tok_{}", random_hex(8)),
            name: name.to_string(),
            token_hint: hint,
            token_hash: hash,
            scopes,
            projects,
            created_at: now(),
            revoked_at: None,
        };
        self.tokens.push(token.clone());
        Ok((token, raw))
    }

    pub fn token_by_raw(&self, raw: &str) -> Option<&ServiceToken> {
        let hash = hash_token(raw);
        self.tokens.iter().find(|token| {
            token.is_active() && constant_time_eq(token.token_hash.as_bytes(), hash.as_bytes())
        })
    }

    pub fn resolve_token_spec(&self, spec: &str) -> Result<&ServiceToken> {
        let spec = spec.trim();
        if let Some(token) = self.tokens.iter().find(|token| token.id == spec) {
            return Ok(token);
        }
        let matches: Vec<&ServiceToken> = self
            .tokens
            .iter()
            .filter(|token| token.id.starts_with(spec) || token.id.ends_with(spec))
            .collect();
        match matches.as_slice() {
            [] => bail!("workspace token {spec} was not found"),
            [only] => Ok(*only),
            _ => bail!("workspace token “{spec}” is ambiguous"),
        }
    }

    pub fn revoke_token(&mut self, spec: &str) -> Result<ServiceToken> {
        let id = self.resolve_token_spec(spec)?.id.clone();
        let Some(token) = self.tokens.iter_mut().find(|token| token.id == id) else {
            unreachable!("resolved token id exists");
        };
        if token.revoked_at.is_none() {
            token.revoked_at = Some(now());
        }
        Ok(token.clone())
    }

    pub fn add_webhook(
        &mut self,
        url: &str,
        secret: Option<String>,
        events: BTreeSet<WebhookEvent>,
        projects: BTreeSet<ProjectId>,
    ) -> Result<(WebhookEndpoint, String)> {
        let url = url.trim();
        validate_webhook_url(url)?;
        let events = if events.is_empty() {
            WebhookEvent::ALL.into_iter().collect()
        } else {
            events
        };
        let secret = secret
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| format!("whsec_{}", random_hex(32)));
        let endpoint = WebhookEndpoint {
            id: format!("whk_{}", random_hex(8)),
            url: url.to_string(),
            secret: secret.clone(),
            events,
            projects,
            active: true,
            created_at: now(),
        };
        self.webhooks.push(endpoint.clone());
        Ok((endpoint, secret))
    }

    pub fn resolve_webhook_spec(&self, spec: &str) -> Result<&WebhookEndpoint> {
        let spec = spec.trim();
        if let Some(endpoint) = self.webhooks.iter().find(|endpoint| endpoint.id == spec) {
            return Ok(endpoint);
        }
        let matches: Vec<&WebhookEndpoint> = self
            .webhooks
            .iter()
            .filter(|endpoint| endpoint.id.starts_with(spec) || endpoint.id.ends_with(spec))
            .collect();
        match matches.as_slice() {
            [] => bail!("workspace webhook {spec} was not found"),
            [only] => Ok(*only),
            _ => bail!("workspace webhook “{spec}” is ambiguous"),
        }
    }

    pub fn remove_webhook(&mut self, spec: &str) -> Result<WebhookEndpoint> {
        let id = self.resolve_webhook_spec(spec)?.id.clone();
        let index = self
            .webhooks
            .iter()
            .position(|endpoint| endpoint.id == id)
            .expect("resolved webhook exists");
        Ok(self.webhooks.remove(index))
    }

    pub fn public_value(&self) -> Value {
        json!({
            "schema_version": self.schema_version,
            "id": self.id,
            "name": self.name,
            "members": self.members.iter().map(WorkspaceMember::public_value).collect::<Vec<_>>(),
            "tokens": self.tokens.iter().map(ServiceToken::public_value).collect::<Vec<_>>(),
            "webhooks": self.webhooks.iter().map(WebhookEndpoint::public_value).collect::<Vec<_>>(),
            "me": self.me(),
            "linked_until": self.linked_until().map(|at| at.to_rfc3339()),
            "has_handoff_key": self.handoff_secret().is_some(),
            "created_at": self.created_at.to_rfc3339(),
            "updated_at": self.updated_at.to_rfc3339(),
        })
    }
}

pub const DEFAULT_ACTOR_PROVIDER: &str = "external";

/// Parse an actor reference (`42` or `provider:42`) into an Actor.
pub fn parse_actor_spec(spec: &str, provider: Option<&str>, name: Option<&str>) -> Result<Actor> {
    let spec = spec.trim();
    if spec.is_empty() {
        bail!("actor id cannot be empty");
    }
    let explicit_provider = provider.map(str::trim).filter(|value| !value.is_empty());
    let (parsed_provider, id) = if explicit_provider.is_none()
        && let Some((left, right)) = spec.split_once(':')
        && !left.trim().is_empty()
        && !right.trim().is_empty()
    {
        (left.trim().to_string(), right.trim().to_string())
    } else {
        (
            explicit_provider
                .unwrap_or(DEFAULT_ACTOR_PROVIDER)
                .to_string(),
            spec.to_string(),
        )
    };
    let actor = Actor::new(parsed_provider, id, name.unwrap_or(""));
    actor.validate()?;
    Ok(actor)
}

pub fn validate_webhook_url(url: &str) -> Result<()> {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .ok_or_else(|| anyhow::anyhow!("webhook URL must start with http:// or https://"))?;
    let host = rest.split('/').next().unwrap_or("");
    if host.trim().is_empty() {
        bail!("webhook URL needs a host");
    }
    Ok(())
}

pub fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn token_hint(token: &str) -> String {
    let prefix: String = token.chars().take(9).collect();
    let suffix: String = token
        .chars()
        .rev()
        .take(4)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    format!("{prefix}…{suffix}")
}

pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (left, right) in left.iter().zip(right) {
        difference |= left ^ right;
    }
    difference == 0
}

pub fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    getrandom::fill(&mut buffer).expect("the operating system random source");
    buffer.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn write_private_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = unique_temp_path(path);
    let text = format!("{}\n", serde_json::to_string_pretty(value)?);
    std::fs::write(&temp, text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&temp, path).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

fn unique_temp_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "workspace".to_string());
    path.with_file_name(format!(
        ".{name}.tmp-{}-{}",
        std::process::id(),
        &random_hex(3)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trips_and_hashes_tokens() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("workspace.json");
        let mut config = WorkspaceConfig::new("Accounts").unwrap();
        config
            .add_member(Actor::new("acme", "42", "Reviewer"), MemberRole::Admin)
            .unwrap();
        let project = ProjectId::from("01PROJECT");
        let (token, raw) = config
            .add_token(
                "Directory Hub",
                TokenScope::ALL.into_iter().collect(),
                [project.clone()].into_iter().collect(),
            )
            .unwrap();
        assert!(raw.starts_with("flws_"));
        assert!(!path.exists());
        config.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains(&raw), "raw token must not be stored");
        assert!(text.contains(&token.token_hash));
        let loaded = WorkspaceConfig::load(&path).unwrap();
        assert_eq!(
            loaded.token_by_raw(&raw).map(|token| &token.id),
            Some(&token.id)
        );
        assert!(loaded.token_by_raw("wrong").is_none());
        assert!(
            loaded
                .active_member(&Actor::new("acme", "42", "Renamed"))
                .is_some()
        );
        let mut loaded = loaded;
        loaded.revoke_token(&token.id).unwrap();
        assert!(loaded.token_by_raw(&raw).is_none());
    }

    #[test]
    fn local_actor_me_resolves_members_and_shared_projects() {
        let mut config = WorkspaceConfig::new("Team").unwrap();
        let member = Actor::new("acme", "42", "Reviewer");
        config
            .add_member(member.clone(), MemberRole::Admin)
            .unwrap();
        let resolved = config.resolve_actor("42", None, None).unwrap();
        assert_eq!(resolved, member);
        config.set_me(&resolved).unwrap();
        assert_eq!(config.me(), Some(&member));
        assert_eq!(config.resolve_actor("acme:42", None, None).unwrap(), member);
        let project = ProjectId::from("01PROJECT");
        config
            .add_token(
                "Client",
                [TokenScope::TasksRead].into_iter().collect(),
                [project.clone()].into_iter().collect(),
            )
            .unwrap();
        assert!(config.shared_projects().contains(&project));
        config.remove_member("acme", "42").unwrap();
        assert!(config.me().is_none());
        assert!(config.set_me(&member).is_err());
    }

    #[test]
    fn webhook_config_validates_and_redacts_secret() {
        let mut config = WorkspaceConfig::new("Accounts").unwrap();
        let (endpoint, secret) = config
            .add_webhook(
                "https://example.test/hook",
                None,
                [WebhookEvent::TaskCreated].into_iter().collect(),
                BTreeSet::new(),
            )
            .unwrap();
        assert!(secret.starts_with("whsec_"));
        let public = endpoint.public_value();
        assert!(public.get("secret").is_none());
        assert!(
            config
                .add_webhook("ftp://nope", None, BTreeSet::new(), BTreeSet::new())
                .is_err()
        );
    }
}
