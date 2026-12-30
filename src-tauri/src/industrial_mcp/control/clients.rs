//! Port and clients of the server.

use super::*;

impl McpController {
    pub fn set_port(&self, port: u16) -> Result<McpStatus, String> {
        crate::policy::allow(|p| p.mcp)?;
        if port == 0 {
            return Err("port must be 1 to 65535".into());
        }
        self.change(|raw| {
            raw.port = port;
            Ok(())
        })?;
        self.record("operator", "MCP_SET_PORT", port.to_string());
        self.apply()
    }

    /// Makes a client with a new random token, valid for `days`.
    pub fn add_client(
        &self,
        id: String,
        role: Role,
        tags: Vec<String>,
        days: i64,
    ) -> Result<McpNewClient, String> {
        crate::policy::allow(|p| p.mcp && (p.mcp_operator || role != Role::Operator))?;
        if !(1..=MAX_VALID_DAYS).contains(&days) {
            return Err(format!("validity must be 1 to {MAX_VALID_DAYS} days"));
        }
        if role == Role::Viewer && tags.is_empty() {
            return Err("choose at least one tag".into());
        }
        // Two random UUIDs: 244 bits from the generator of the system.
        let token = format!(
            "plc_{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let expires_at_utc = Stamp::now()
            .after_days(days)
            .ok_or("the validity is too long")?;
        let scope = match tags.iter().any(|t| t == "*")
            || matches!(role, Role::Engineer | Role::Operator)
        {
            true => "all".to_string(),
            false => tags.len().to_string(),
        };
        let detail = format!(
            "id={id} role={role:?} tags={scope} expires={}",
            expires_at_utc.utc("%Y-%m-%d")
        );
        self.change(|raw| {
            raw.principals.push(RawPrincipal {
                id,
                role,
                token_sha256: hex::encode(Sha256::digest(token.as_bytes())),
                tags,
                expires_at_utc,
            });
            Ok(())
        })?;
        self.record("operator", "MCP_ADD_CLIENT", detail);
        let status = self.apply()?;
        Ok(McpNewClient { token, status })
    }

    /// Takes the access away at once, also from open connections. No policy stops that.
    pub fn remove_client(&self, id: &str) -> Result<McpStatus, String> {
        self.change(|raw| {
            let before = raw.principals.len();
            raw.principals.retain(|p| p.id != id);
            if raw.principals.len() == before {
                return Err("there is no such client".into());
            }
            Ok(())
        })?;
        self.record("operator", "MCP_REMOVE_CLIENT", format!("id={id}"));
        self.apply()
    }

    /// Changes the configuration if the result is valid and can be saved.
    fn change(
        &self,
        edit: impl FnOnce(&mut RawConfig) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut inner = self.inner.lock();
        if inner.read_only {
            return Err(
                "the configuration comes from PLC_INDUSTRIAL_MCP_CONFIG; edit that file".into(),
            );
        }
        if let Some(reason) = &inner.broken {
            return Err(reason.clone());
        }
        let mut raw = inner.raw.clone();
        edit(&mut raw)?;
        if !raw.principals.is_empty() {
            Config::from_raw(&raw).map_err(|e| e.to_string())?;
        }
        let file = inner
            .file
            .as_ref()
            .ok_or("there is no data folder to save to")?;
        save(file, &raw).map_err(|e| format!("cannot save {}: {e}", file.display()))?;
        inner.raw = raw;
        Ok(())
    }

    /// A running server starts again with the changed configuration, which also
    /// ends the connections of the clients. With no client left it stays off.
    fn apply(&self) -> Result<McpStatus, String> {
        let mut inner = self.inner.lock();
        if Self::halt(&mut inner) {
            if inner.raw.principals.is_empty() {
                self.record("operator", "MCP_STOP", "no clients left");
            } else if let Err(reason) = self.launch(&mut inner) {
                self.record("operator", "MCP_START_FAILED", reason);
            }
        }
        Ok(self.status_of(&inner))
    }
}
