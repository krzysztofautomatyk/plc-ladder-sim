//! Token and port from the environment.

use super::*;

pub(super) struct Config {
    pub(super) token: String,
    pub(super) port: u16,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum ConfigError {
    #[error("PLC_MCP_TOKEN must be at least {MIN_TOKEN_LEN} characters")]
    TokenTooShort,
    #[error("PLC_MCP_PORT must be a port number from 1 to 65535")]
    InvalidPort,
}

/// No token means the server is disabled.
pub(super) fn config_from(
    token: Option<&str>,
    port: Option<&str>,
) -> Result<Option<Config>, ConfigError> {
    let Some(token) = token else {
        return Ok(None);
    };
    if token.chars().count() < MIN_TOKEN_LEN {
        return Err(ConfigError::TokenTooShort);
    }
    let port = match port {
        None => DEFAULT_PORT,
        Some(text) => match text.parse::<u16>() {
            Ok(port) if port != 0 => port,
            _ => return Err(ConfigError::InvalidPort),
        },
    };
    Ok(Some(Config {
        token: token.to_string(),
        port,
    }))
}
