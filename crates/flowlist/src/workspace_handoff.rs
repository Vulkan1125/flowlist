//! Lightweight signed identity handoff for Flowlist Workspace.
//!
//! An identity authority signs a short-lived JSON payload with the workspace's
//! shared handoff key. Flowlist verifies the HMAC, binds it to this workspace
//! and requires the actor to be an active member before selecting `me`.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Utc};
use flowlist_core::model::Actor;
use flowlist_core::time::now;
use serde::{Deserialize, Serialize};

use anyhow::{Context, Result, bail};

use crate::workspace_config::{WorkspaceConfig, constant_time_eq};
use crate::workspace_webhook::hmac_sha256;

pub const TOKEN_PREFIX: &str = "flwh_";
pub const MAX_TTL_MINUTES: i64 = 7 * 24 * 60;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoffClaims {
    pub workspace_id: String,
    pub provider: String,
    pub actor_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub actor_name: String,
    pub issued_at: i64,
    pub expires_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedHandoff {
    pub actor: Actor,
    pub expires_at: DateTime<Utc>,
    pub claims: HandoffClaims,
}

fn encode_claims(secret: &str, claims: &HandoffClaims) -> Result<String> {
    let payload = serde_json::to_vec(claims).context("serialising handoff claims")?;
    let encoded = URL_SAFE_NO_PAD.encode(payload);
    let signature = hmac_sha256(secret.as_bytes(), encoded.as_bytes());
    let signature: String = signature.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!("{TOKEN_PREFIX}{encoded}.{signature}"))
}

/// Issue a short-lived signed handoff token. Identity authorities sign with
/// the shared `handoff-secret` and the same payload/signature format.
pub fn issue_handoff_token(
    secret: &str,
    workspace_id: &str,
    actor: &Actor,
    ttl_minutes: i64,
) -> Result<String> {
    if secret.trim().is_empty() {
        bail!("handoff signing key cannot be empty");
    }
    if workspace_id.trim().is_empty() {
        bail!("workspace id cannot be empty");
    }
    actor.validate()?;
    if !(1..=MAX_TTL_MINUTES).contains(&ttl_minutes) {
        bail!("handoff token lifetime must be between 1 and {MAX_TTL_MINUTES} minutes");
    }
    let issued_at = now().timestamp();
    let expires_at = issued_at
        .checked_add(ttl_minutes * 60)
        .ok_or_else(|| anyhow::anyhow!("handoff expiry overflows"))?;
    let claims = HandoffClaims {
        workspace_id: workspace_id.to_string(),
        provider: actor.provider.clone(),
        actor_id: actor.id.clone(),
        actor_name: actor.name.clone(),
        issued_at,
        expires_at,
    };
    encode_claims(secret, &claims)
}

pub fn verify_handoff_token(config: &WorkspaceConfig, token: &str) -> Result<VerifiedHandoff> {
    let secret = config.handoff_secret().ok_or_else(|| {
        anyhow::anyhow!(
            "workspace has no handoff signing key; run `flowlist workspace handoff-key --rotate`"
        )
    })?;
    let token = token.trim();
    let rest = token
        .strip_prefix(TOKEN_PREFIX)
        .ok_or_else(|| anyhow::anyhow!("invalid handoff token format"))?;
    let (encoded, signature) = rest
        .rsplit_once('.')
        .ok_or_else(|| anyhow::anyhow!("invalid handoff token format"))?;
    if encoded.is_empty() || signature.is_empty() {
        bail!("invalid handoff token format");
    }
    let expected: String = hmac_sha256(secret.as_bytes(), encoded.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if !constant_time_eq(
        expected.as_bytes(),
        signature.to_ascii_lowercase().as_bytes(),
    ) {
        bail!("handoff token signature is invalid");
    }
    let payload = URL_SAFE_NO_PAD
        .decode(encoded)
        .context("handoff token payload is not valid base64url")?;
    let claims: HandoffClaims =
        serde_json::from_slice(&payload).context("handoff token payload is invalid JSON")?;
    if claims.workspace_id != config.id {
        bail!("handoff token belongs to a different workspace");
    }
    let current = now().timestamp();
    if claims.issued_at > current + 300 {
        bail!("handoff token was issued in the future");
    }
    if claims.expires_at <= current {
        bail!("handoff token has expired");
    }
    let expires_at = DateTime::<Utc>::from_timestamp(claims.expires_at, 0)
        .ok_or_else(|| anyhow::anyhow!("handoff token expiry is invalid"))?;
    let actor = Actor::new(
        claims.provider.clone(),
        claims.actor_id.clone(),
        claims.actor_name.clone(),
    );
    actor.validate()?;
    let member = config
        .active_member(&actor)
        .ok_or_else(|| {
            anyhow::anyhow!(
                "actor {} ({}) is not an active workspace member",
                actor.id,
                actor.provider
            )
        })?
        .clone();
    Ok(VerifiedHandoff {
        actor: member.actor,
        expires_at,
        claims,
    })
}

/// Verify a handoff token and install the member as this device's local actor
/// until the token expiry.
pub fn link_config(config: &mut WorkspaceConfig, token: &str) -> Result<VerifiedHandoff> {
    let verified = verify_handoff_token(config, token)?;
    config.set_linked_me(&verified.actor, verified.expires_at)?;
    Ok(verified)
}

pub fn link_url(token: &str) -> String {
    format!("flowlist://link?token={token}")
}

/// Extract a handoff token from `flowlist://link?token=...` or
/// `flowlist://link/<token>`.
pub fn token_from_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let rest = trimmed
        .strip_prefix("flowlist://link")
        .or_else(|| trimmed.strip_prefix("flowlist:///link"))?;
    if let Some(query) = rest.strip_prefix('?') {
        for pair in query.split('&') {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            if percent_decode(key) == "token" {
                let token = percent_decode(value);
                if !token.trim().is_empty() {
                    return Some(token.trim().to_string());
                }
            }
        }
        return None;
    }
    let token = rest.strip_prefix('/')?;
    let token = token.split(['?', '#']).next().unwrap_or("");
    let token = percent_decode(token);
    (!token.trim().is_empty()).then(|| token.trim().to_string())
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' if index + 2 < bytes.len() => {
                if let (Some(high), Some(low)) = (hex(bytes[index + 1]), hex(bytes[index + 2])) {
                    out.push(high * 16 + low);
                    index += 3;
                    continue;
                }
                out.push(b'%');
                index += 1;
            }
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_with_member() -> WorkspaceConfig {
        let mut config = WorkspaceConfig::new("Team").unwrap();
        config
            .add_member(
                Actor::new("acme", "42", "Reviewer"),
                crate::workspace_config::MemberRole::Admin,
            )
            .unwrap();
        config
    }

    #[test]
    fn signed_handoff_round_trips_and_rejects_tampering() {
        let config = config_with_member();
        let secret = config.handoff_secret().unwrap();
        let actor = Actor::new("acme", "42", "Reviewer");
        let token = issue_handoff_token(secret, &config.id, &actor, 5).unwrap();
        assert!(token.starts_with(TOKEN_PREFIX));
        let verified = verify_handoff_token(&config, &token).unwrap();
        assert_eq!(verified.actor, actor);
        assert!(verified.expires_at > now());

        let mut tampered = token.clone();
        let last = tampered.pop().unwrap();
        tampered.push(if last == 'a' { 'b' } else { 'a' });
        assert!(verify_handoff_token(&config, &tampered).is_err());
        assert!(verify_handoff_token(&config, "flwh_bad").is_err());
    }

    #[test]
    fn handoff_rejects_expired_wrong_workspace_and_removed_members() {
        let mut config = config_with_member();
        let secret = config.handoff_secret().unwrap().to_string();
        let actor = Actor::new("acme", "42", "Reviewer");
        let expired = HandoffClaims {
            workspace_id: config.id.clone(),
            provider: actor.provider.clone(),
            actor_id: actor.id.clone(),
            actor_name: actor.name.clone(),
            issued_at: now().timestamp() - 600,
            expires_at: now().timestamp() - 1,
        };
        let token = encode_claims(&secret, &expired).unwrap();
        assert!(verify_handoff_token(&config, &token).is_err());

        let wrong_workspace = issue_handoff_token(&secret, "ws_other", &actor, 5).unwrap();
        assert!(verify_handoff_token(&config, &wrong_workspace).is_err());

        let token = issue_handoff_token(&secret, &config.id, &actor, 5).unwrap();
        let mut linked = config.clone();
        let verified = link_config(&mut linked, &token).unwrap();
        assert_eq!(
            linked.me().map(|actor| actor.id.clone()),
            Some("42".to_string())
        );
        assert!(linked.linked_until().is_some());
        assert_eq!(verified.actor.id, "42");

        config.remove_member("acme", "42").unwrap();
        assert!(verify_handoff_token(&config, &token).is_err());
    }

    #[test]
    fn handoff_url_parser_extracts_tokens() {
        let config = config_with_member();
        let secret = config.handoff_secret().unwrap();
        let actor = Actor::new("acme", "42", "Reviewer");
        let token = issue_handoff_token(secret, &config.id, &actor, 5).unwrap();
        assert_eq!(token_from_url(&link_url(&token)), Some(token.clone()));
        assert_eq!(
            token_from_url(&format!("flowlist:///link/{token}")),
            Some(token)
        );
        assert_eq!(token_from_url("flowlist://link"), None);
        assert_eq!(token_from_url("flowlist://task/01ABC"), None);
    }
}
