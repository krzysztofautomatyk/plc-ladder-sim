//! Who may use the server and for what. The file is read once, at start, and a
//! file with any mistake in it starts nothing.

use chrono::{DateTime, Utc};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::sync::Arc;

pub const DEFAULT_PORT: u16 = 5031;
const MAX_CONFIG_BYTES: usize = 64 * 1024;
const MAX_PRINCIPALS: usize = 16;
const MAX_PRINCIPAL_ID: usize = 32;
/// A shorter token never passes, even if its digest is in the file.
const MIN_TOKEN_CHARS: usize = 32;
/// In `tags`: every tag of the table.
const ALL_TAGS: &str = "*";

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("cannot read the file: {0}")]
    Read(#[from] std::io::Error),
    #[error("the file is larger than {MAX_CONFIG_BYTES} bytes")]
    TooLarge,
    /// The position only: the message of the parser can quote the file.
    #[error("bad JSON or an unexpected field or value at line {line}, column {column}")]
    Json { line: usize, column: usize },
    #[error("port must not be 0")]
    Port,
    #[error("principals must hold 1 to {MAX_PRINCIPALS} entries")]
    PrincipalCount,
    #[error("principal {0}: id must be 1 to {MAX_PRINCIPAL_ID} of a-z, 0-9, '-' and '_'")]
    PrincipalId(usize),
    #[error("principal {0}: id or tokenSha256 repeats an earlier one")]
    Repeated(usize),
    #[error("principal {0}: tokenSha256 must be 64 hex digits")]
    Digest(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Every tool, within `tags`.
    Viewer,
    /// Only the state of the source.
    Health,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawConfig {
    #[serde(default = "default_port")]
    port: u16,
    principals: Vec<RawPrincipal>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawPrincipal {
    id: String,
    role: Role,
    token_sha256: String,
    #[serde(default)]
    tags: Vec<String>,
    expires_at_utc: DateTime<Utc>,
}

fn default_port() -> u16 {
    DEFAULT_PORT
}

#[derive(Debug)]
pub struct Principal {
    /// Position in the configuration; names the principal in counters.
    pub index: usize,
    pub id: String,
    pub role: Role,
    token_sha256: [u8; 32],
    tags: HashSet<String>,
    expires_at: DateTime<Utc>,
}

impl Principal {
    pub fn may_read(&self, tag_id: &str) -> bool {
        self.role == Role::Viewer && (self.tags.contains(ALL_TAGS) || self.tags.contains(tag_id))
    }
}

#[derive(Debug)]
pub struct Config {
    pub port: u16,
    pub principals: Vec<Arc<Principal>>,
    /// Start of the digest of the file, so that the audit trail says which
    /// policy was in force.
    pub revision: String,
}

/// Why a request has no principal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthError {
    /// No token, or one that belongs to nobody.
    Unknown,
    Expired,
}

impl Config {
    pub fn load(path: &std::path::Path) -> Result<Self, ConfigError> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(MAX_CONFIG_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        Self::parse(&bytes)
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, ConfigError> {
        if bytes.len() > MAX_CONFIG_BYTES {
            return Err(ConfigError::TooLarge);
        }
        // Editors on Windows like to add a byte order mark.
        let json = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        let raw: RawConfig = serde_json::from_slice(json).map_err(|e| ConfigError::Json {
            line: e.line(),
            column: e.column(),
        })?;
        if raw.port == 0 {
            return Err(ConfigError::Port);
        }
        if raw.principals.is_empty() || raw.principals.len() > MAX_PRINCIPALS {
            return Err(ConfigError::PrincipalCount);
        }
        let mut principals: Vec<Arc<Principal>> = Vec::new();
        for (index, entry) in raw.principals.into_iter().enumerate() {
            let allowed = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '-' | '_');
            if entry.id.is_empty()
                || entry.id.len() > MAX_PRINCIPAL_ID
                || !entry.id.chars().all(allowed)
            {
                return Err(ConfigError::PrincipalId(index));
            }
            let mut token_sha256 = [0u8; 32];
            hex::decode_to_slice(&entry.token_sha256, &mut token_sha256)
                .map_err(|_| ConfigError::Digest(index))?;
            if principals
                .iter()
                .any(|p| p.id == entry.id || p.token_sha256 == token_sha256)
            {
                return Err(ConfigError::Repeated(index));
            }
            principals.push(Arc::new(Principal {
                index,
                id: entry.id,
                role: entry.role,
                token_sha256,
                tags: entry.tags.into_iter().collect(),
                expires_at: entry.expires_at_utc,
            }));
        }
        let mut revision = hex::encode(Sha256::digest(bytes));
        revision.truncate(12);
        Ok(Self {
            port: raw.port,
            principals,
            revision,
        })
    }

    /// The principal of an `Authorization` header. Digests are compared, and all
    /// of them, so the time does not tell how close a guess was.
    pub fn authenticate(
        &self,
        authorization: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<Arc<Principal>, AuthError> {
        let token = authorization
            .and_then(|value| value.split_once(' '))
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
            .map(|(_, token)| token)
            .filter(|token| token.chars().count() >= MIN_TOKEN_CHARS)
            .ok_or(AuthError::Unknown)?;
        let digest = Sha256::digest(token.as_bytes());
        let mut found = None;
        for principal in &self.principals {
            let difference = principal
                .token_sha256
                .iter()
                .zip(digest.iter())
                .fold(0u8, |all, (a, b)| all | (a ^ b));
            if difference == 0 {
                found = Some(principal);
            }
        }
        let principal = found.ok_or(AuthError::Unknown)?;
        if now >= principal.expires_at {
            return Err(AuthError::Expired);
        }
        Ok(Arc::clone(principal))
    }
}
