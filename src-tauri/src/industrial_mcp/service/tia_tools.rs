//! Tools for TIA Portal.

use super::*;
use crate::tia::bridge;
use crate::tia::model::Finding;
use once_cell::sync::Lazy;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::Semaphore;

/// How long a call waits for the one before it.
const TIA_TURN: Duration = Duration::from_secs(10);

/// How long a worker goes on after its client was told to try again.
const TIA_GRACE: Duration = Duration::from_secs(120);

/// Names in a project of TIA Portal are written by anybody, so they are cleaned like all text.
fn findings(all: &[Finding]) -> Vec<Value> {
    let one = |f: &Finding| {
        json!({
            "level": f.level, "at": contract::clean_text(&f.at, project::MAX_TEXT),
            "message": contract::clean_text(&f.message, 400),
        })
    };
    all.iter().map(one).collect()
}

impl TagServer {
    /// A look at TIA Portal, off the threads that answer requests. An error is a part
    /// of the answer: the client can tell the user what to do.
    pub(super) async fn tia<T: Send + 'static>(
        &self,
        work: impl FnOnce(&TiaService) -> Result<T, TiaError> + Send + 'static,
    ) -> Result<Result<T, String>, CallError> {
        const LATE: &str =
            "TIA Portal has not answered yet. If it shows a window Openness access, \
                            the user has to allow it; then try again";
        static TURN: Lazy<Arc<Semaphore>> = Lazy::new(|| Arc::new(Semaphore::new(1)));
        let turn = tokio::time::timeout(TIA_TURN, Arc::clone(&TURN).acquire_owned());
        let Ok(turn) = turn.await else {
            return Ok(Err(LATE.to_string()));
        };
        let turn = turn.map_err(|_| CallError::Internal)?;
        let tia = Arc::clone(&self.workshop.tia);
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let task = tokio::task::spawn_blocking(move || {
            // Given back when the worker has really ended, so that they do not pile up.
            let _turn = turn;
            bridge::stoppable(flag, || work(&tia))
        });
        // Before the server gives up, so that the client learns the reason.
        let Ok(result) = tokio::time::timeout(TIA_TIME, task).await else {
            // The question of TIA Portal belongs to the worker: the user gets time to answer it.
            tokio::spawn(async move {
                tokio::time::sleep(TIA_GRACE).await;
                stop.store(true, Ordering::SeqCst);
            });
            return Ok(Err(LATE.to_string()));
        };
        let result = result.map_err(|_| CallError::Internal)?;
        Ok(result.map_err(|e| contract::clean_text(&format!("{}: {}", e.code, e.message), 400)))
    }

    pub(super) async fn tia_status(
        &self,
        arguments: Option<JsonObject>,
    ) -> Result<Value, CallError> {
        let args: TiaStatusArgs = contract::parse(arguments)?;
        check_asset(&args.asset_id)?;
        let result = self
            .tia(move |tia| {
                let status = tia.status()?;
                let Some(process) = args.process_id else {
                    return Ok((status, Value::Null));
                };
                let sessions = status.get("sessions").and_then(Value::as_array);
                let version = sessions.into_iter().flatten().find_map(|s| {
                    let same = s.get("processId")?.as_u64()? == u64::from(process);
                    same.then(|| s.get("version")?.as_u64()).flatten()
                });
                let version = version
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or_else(|| TiaError::new("PROJECT_CLOSED", "it is not running"))?;
                let found = tia.inspect(process, version, &|_| {})?;
                Ok((status, found))
            })
            .await?;
        let (status, found, error) = match result {
            Ok((status, found)) => (status, found, None),
            Err(e) => (Value::Null, Value::Null, Some(e)),
        };
        let list = |value: &Value, key: &str, fields: &[(&str, &str)]| -> Vec<Value> {
            let all = value.get(key).and_then(Value::as_array);
            all.into_iter()
                .flatten()
                .map(|item| {
                    let pick = |&(to, from): &(&str, &str)| {
                        let value = item.get(from).cloned().unwrap_or(Value::Null);
                        (to.to_string(), value)
                    };
                    Value::Object(fields.iter().map(pick).collect())
                })
                .collect()
        };
        let versions: Vec<Value> = list(&status, "installed", &[("v", "version")])
            .iter()
            .filter_map(|i| i.get("v").cloned())
            .collect();
        let session = [
            ("processId", "processId"),
            ("version", "version"),
            ("project", "project"),
        ];
        // Only the name of the file: the folders and servers of the plant are no business of the
        // client.
        let mut sessions = list(&status, "sessions", &session);
        for project in sessions.iter_mut().filter_map(|s| s.get_mut("project")) {
            let name = project.as_str().map(|path| {
                let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
                contract::clean_text(name, project::MAX_TEXT)
            });
            *project = json!(name);
        }
        let cpu = [("name", "name"), ("type", "type"), ("online", "online")];
        let problem = status.pointer("/problem/message").and_then(Value::as_str);
        Ok(json!({
            "installedVersions": versions,
            "sessions": sessions,
            "cpus": list(&found, "cpus", &cpu),
            "error": error.or(problem.map(String::from)),
        }))
    }

    pub(super) async fn tia_preview(
        &self,
        arguments: Option<JsonObject>,
    ) -> Result<Value, CallError> {
        let args: TiaTargetArgs = contract::parse(arguments)?;
        check_asset(&args.asset_id)?;
        let result = self
            .tia(move |tia| {
                let project = tia.project().ok_or_else(|| {
                    let message = "the project in the window is not one for Siemens";
                    TiaError::new("NOT_SIEMENS", message)
                })?;
                tia.preview(&project, &args.target, &|_| {})
            })
            .await?;
        Ok(match result {
            Ok(p) => json!({
                "ready": p.ready, "steps": p.steps, "findings": findings(&p.findings), "error": null,
            }),
            Err(e) => json!({"ready": false, "steps": [], "findings": [], "error": e}),
        })
    }

    pub(super) async fn tia_read(&self, arguments: Option<JsonObject>) -> Result<Value, CallError> {
        let args: TiaTargetArgs = contract::parse(arguments)?;
        check_asset(&args.asset_id)?;
        let result = self
            .tia(move |tia| tia.pull(&args.target, false, &|_| {}))
            .await?;
        let found = match result {
            Ok(found) => found,
            Err(e) => {
                return Ok(json!({"blocks": [], "tags": [], "findings": [], "error": e}));
            }
        };
        let clean = |text: &str| contract::clean_text(text, project::MAX_TEXT);
        let blocks: Vec<Value> = found
            .project
            .programs
            .iter()
            .map(|unit| {
                let kind = if unit.kind == UnitKind::Main {
                    "OB"
                } else {
                    "FC"
                };
                json!({
                    "name": clean(&unit.name), "kind": kind,
                    "networks": crate::tia::service::networks(unit),
                })
            })
            .collect();
        let tags: Vec<Value> = found
            .project
            .tags
            .iter()
            .map(|t| {
                json!({
                    "name": clean(&t.name), "address": clean(&t.address_display),
                    "type": t.data_type,
                    "comment": clean(&t.comment),
                })
            })
            .collect();
        Ok(json!({
            "blocks": blocks, "tags": tags, "findings": findings(&found.findings.0), "error": null,
        }))
    }

    pub(super) fn tia_request(
        &self,
        principal: &Principal,
        arguments: Option<JsonObject>,
    ) -> Result<Value, CallError> {
        let args: TiaRequestArgs = contract::parse(arguments)?;
        check_asset(&args.asset_id)?;
        if args.title.trim().is_empty() || args.summary.trim().is_empty() {
            return Err(CallError::InvalidArgument(
                "the user needs a title and a summary",
            ));
        }
        let id = self.workshop.tia.ask(
            &principal.id,
            args.direction,
            args.target,
            contract::clean_text(&args.title, project::MAX_TITLE),
            contract::clean_text(&args.summary, project::MAX_SUMMARY),
        );
        Ok(json!({
            "transferId": id,
            "next": "Nothing is transferred yet. Ask the user to open the TIA Portal view of the app \
                     and to start or reject it; tia_get_transfer tells which.",
        }))
    }
}
