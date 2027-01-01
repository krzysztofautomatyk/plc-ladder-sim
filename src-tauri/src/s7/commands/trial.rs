//! Tests of the user: steps that a CPU of its own goes through, in virtual time.

use super::*;
use crate::s7::trial::{self, From, Outcome, Step};
use std::sync::Arc;

/// A big program gets a longer cycle, as the window gives it.
const MANY_BLOCKS: usize = 150;

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trial {
    /// For the audit trail.
    name: String,
    /// Goes on from the state of the simulated CPU instead of the start values.
    #[serde(default)]
    present: bool,
    steps: Vec<Step>,
    #[serde(default)]
    watch: Vec<String>,
}

/// Runs a test on a copy; the CPU of the window is not touched.
#[tauri::command]
pub async fn s7_trial<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    cpu: usize,
    plan: Option<Plan>,
    trial: Trial,
) -> CommandResult<Outcome> {
    let handle = app.clone();
    let name: String = trial.name.chars().take(100).collect();
    let task = tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let from = if trial.present {
            From::Present(Box::new(state.s7.twin()?))
        } else {
            let mirror = state
                .tia
                .mirrored(&id)
                .map_err(|e| format!("{}: {}", e.code, e.message))?;
            let source = mirror
                .cpus
                .get(cpu)
                .ok_or("S7_NO_CPU: the import has no such CPU")?;
            let program = crate::s7::build::build(&mirror, source);
            let blocks = program.codes.iter().filter(|c| !c.empty).count();
            let cycle = if blocks > MANY_BLOCKS { 20 } else { 10 };
            From::Start(Arc::new(program), plan.map(Box::new), cycle)
        };
        trial::run(from, trial.steps, trial.watch)
    });
    let result = match task.await {
        Ok(result) => answer(result),
        Err(e) => CommandResult::err(format!("INTERNAL: {e}")),
    };
    let told = match (&result.data, &result.error) {
        (Some(out), _) => format!("name={name} passed={}", out.passed),
        (_, error) => format!("name={name} error={}", error.clone().unwrap_or_default()),
    };
    record(&handle.state::<AppState>(), "S7_TEST", &told);
    result
}
