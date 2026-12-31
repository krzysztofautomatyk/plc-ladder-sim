//! Signing in and out: with a token, or through the page of GitHub where the user types a code.

use super::account;
use super::api::{Account, Holds, Repository, Waiting, CLIENT_ID};
use super::{Done, GitHub, Problem};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

/// GitHub answers a question about more repositories than this too slowly.
const MAX_ASKED: usize = 25;

#[derive(Debug, Clone, Serialize)]
pub struct Device {
    pub code: String,
    pub expires_in: u64,
}

pub(super) struct Asking {
    code: String,
    until: Instant,
    pause: Duration,
}

impl GitHub {
    /// Takes a token only after GitHub has said whose it is.
    pub async fn sign_in(&self, token: &str) -> Done<Account> {
        let token = account::checked(token)?;
        let who = self.api.account(&token).await.map_err(|e| match e {
            Problem::SignedOut => Problem::BadToken,
            other => other,
        })?;
        self.keys.keep(&token);
        account::remember(&self.folder, Some(&who))?;
        Ok(who)
    }

    pub fn sign_out(&self) -> Done<()> {
        self.stop_asking();
        account::remember(&self.folder, None)?;
        self.keys.forget()
    }

    pub async fn device(&self) -> Done<Device> {
        let client = CLIENT_ID.ok_or(Problem::NotFound)?;
        let code = self.api.device(client).await?;
        self.round.fetch_add(1, Ordering::SeqCst);
        *self.asking.lock() = Some(Asking {
            code: code.device_code,
            until: Instant::now() + Duration::from_secs(code.expires_in.min(3600)),
            pause: Duration::from_secs(code.interval.clamp(1, 60)),
        });
        Ok(Device {
            code: code.user_code,
            expires_in: code.expires_in,
        })
    }

    pub fn stop_asking(&self) {
        self.round.fetch_add(1, Ordering::SeqCst);
        *self.asking.lock() = None;
    }

    /// Waits until the user has typed the code on the page of GitHub.
    pub async fn device_done(&self) -> Done<Account> {
        let client = CLIENT_ID.ok_or(Problem::NotFound)?;
        let round = self.round.load(Ordering::SeqCst);
        let Asking {
            code,
            until,
            mut pause,
        } = self.asking.lock().take().ok_or(Problem::Expired)?;
        loop {
            tokio::time::sleep(pause).await;
            if self.round.load(Ordering::SeqCst) != round {
                return Err(Problem::Denied);
            }
            if Instant::now() > until {
                return Err(Problem::Expired);
            }
            match self.api.device_token(client, &code).await {
                Ok(Waiting::Token(token)) => return self.sign_in(&token).await,
                Ok(Waiting::Slower) => pause += Duration::from_secs(5),
                Ok(Waiting::Pending) | Err(Problem::Offline) => {}
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn repositories(&self) -> Done<Vec<Repository>> {
        self.api.repositories(&self.token().await?).await
    }

    pub async fn contents(&self, names: &[String]) -> Done<BTreeMap<String, Holds>> {
        for name in names {
            super::full_name(name)?;
        }
        if names.len() > MAX_ASKED {
            return Err(Problem::Limit);
        }
        self.api.contents(&self.token().await?, names).await
    }

    /// The keychain can ask the user, so it is not read on a thread of the window.
    pub(super) async fn token(&self) -> Done<Zeroizing<String>> {
        let keys = Arc::clone(&self.keys);
        let read = tokio::task::spawn_blocking(move || keys.token()).await;
        read.map_err(|e| Problem::Other(e.to_string()))?
    }
}
