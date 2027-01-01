//! What the window asks for. An error starts with its code: `AUTH_DENIED: ...`.

mod mirror;
mod requests;
mod rights;
mod tools;
mod transfer;
mod window;

pub use mirror::*;
pub use requests::*;
pub use rights::*;
pub use tools::*;
pub use transfer::*;
pub use window::*;

use super::access::{self, Access, Leave};
use super::bridge::TiaError;
use super::document::{self, Document, Wanted};
use super::find::{Hit, Problem};
use super::mirror::{Draft, Item, Mirror, MirrorCpu, Table};
use super::model::{Finding, Project};
use super::pictures::{GsdFacts, Picture};
use super::refs::{Call, Use};
use super::service::{
    Archived, CpuRef, Differences, GivenBack, Interface, NewTiaProject, Origin, Preview, Request,
    Scope, TiaService, ToolsDone,
};
use super::sync::Side;
use crate::close_guard::CloseGuard;
use crate::commands::{waiting, AppState, CommandResult};
use crate::desktop;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

/// Tells the window what the worker is doing.
pub const STAGE_EVENT: &str = "tia://stage";

/// Runs a step off the threads of the window: TIA Portal can take minutes, or wait
/// for an answer of the user.
async fn run<R: Runtime, T: Serialize + Send + 'static>(
    app: AppHandle<R>,
    work: impl FnOnce(&TiaService, &dyn Fn(&str)) -> Result<T, TiaError> + Send + 'static,
) -> CommandResult<T> {
    let service = Arc::clone(&app.state::<AppState>().tia);
    let task = tauri::async_runtime::spawn_blocking(move || {
        work(&service, &|stage| {
            // A window that is gone needs no progress.
            let _ = app.emit(STAGE_EVENT, stage);
        })
    });
    match task.await {
        Ok(Ok(data)) => CommandResult::ok(data),
        Ok(Err(e)) => CommandResult::err(format!("{}: {}", e.code, e.message)),
        Err(e) => CommandResult::err(format!("INTERNAL: {e}")),
    }
}

fn record(state: &AppState, action: &str, detail: String) {
    let hash = state.memory.program_hash();
    state.audit.record("operator", action, detail, &hash);
}
