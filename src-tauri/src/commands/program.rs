//! Loading, checking, importing and exporting the program.

use super::*;
use crate::plc::exercise::{self, Step, Verdict};

#[derive(Debug, Serialize)]
pub struct ProgramInfo {
    pub name: String,
    pub version: String,
    pub hash: String,
    pub instruction_count: usize,
}

/// The running program stays, and the audit trail says why.
fn refused(state: &AppState, e: &crate::plc::engine::Refused) -> CommandResult<ProgramInfo> {
    let hash = state.memory.program_hash();
    state
        .audit
        .record("operator", "UPDATE_PROGRAM_FAILED", e.to_string(), hash);
    CommandResult::coded(e)
}

/// Compile and load ladder program JSON into the engine. In RUN the program is tried first.
#[tauri::command(async)]
pub fn update_program(
    state: State<'_, AppState>,
    program: LadderProgram,
) -> CommandResult<ProgramInfo> {
    waiting(|| match compile(program) {
        Ok(compiled) => {
            let info = ProgramInfo {
                name: compiled.name.clone(),
                version: compiled.version.clone(),
                hash: compiled.hash.clone(),
                instruction_count: compiled.instructions.len(),
            };
            if let Err(e) = state.engine.exchange_program(compiled) {
                return refused(&state, &e);
            }
            state.audit.record(
                "operator",
                "UPDATE_PROGRAM",
                format!(
                    "name={} version={} hash={} instr={}",
                    info.name, info.version, info.hash, info.instruction_count
                ),
                &info.hash,
            );
            info!(hash = %info.hash, "program updated");
            CommandResult::ok(info)
        }
        Err(e) => {
            state.audit.record(
                "operator",
                "UPDATE_PROGRAM_FAILED",
                e.to_string(),
                state.memory.program_hash(),
            );
            CommandResult::coded(&e)
        }
    })
}

/// Whether the program compiles, without loading it. Changes nothing, so there is
/// no audit entry.
#[tauri::command(async)]
pub fn check_program(program: LadderProgram) -> CommandResult<()> {
    waiting(|| match compile(program) {
        Ok(_) => CommandResult::ok(()),
        Err(e) => CommandResult::coded(&e),
    })
}

/// How a program does in an exercise. It runs on a copy, so nothing here changes.
#[tauri::command(async)]
pub fn grade_exercise(program: LadderProgram, steps: Vec<Step>) -> CommandResult<Verdict> {
    waiting(|| {
        let compiled = match compile(program) {
            Ok(compiled) => compiled,
            Err(e) => return CommandResult::coded(&e),
        };
        answer(exercise::grade(compiled, &steps))
    })
}

/// Load built-in demo program.
#[tauri::command(async)]
pub fn load_demo_program(state: State<'_, AppState>) -> CommandResult<ProgramInfo> {
    waiting(|| {
        let program = demo_program();
        update_program(state, program)
    })
}

/// Export program as JSON string.
#[tauri::command(async)]
pub fn export_program_json(state: State<'_, AppState>) -> CommandResult<String> {
    waiting(|| match state.engine.program_snapshot() {
        Some(p) => match serde_json::to_string_pretty(&p.source) {
            Ok(s) => {
                state.audit.record(
                    "operator",
                    "EXPORT_JSON",
                    format!("bytes={}", s.len()),
                    p.hash,
                );
                CommandResult::ok(s)
            }
            Err(e) => CommandResult::err(e.to_string()),
        },
        None => CommandResult::err("no program loaded"),
    })
}

/// Import program from JSON string.
#[tauri::command(async)]
pub fn import_program_json(state: State<'_, AppState>, json: String) -> CommandResult<ProgramInfo> {
    waiting(|| match serde_json::from_str::<LadderProgram>(&json) {
        Ok(program) => update_program(state, program),
        Err(e) => CommandResult::err(format!("invalid JSON: {e}")),
    })
}

/// Export compiled bytecode as base64.
#[tauri::command(async)]
pub fn export_program_bytecode(state: State<'_, AppState>) -> CommandResult<String> {
    waiting(|| {
        match state.engine.program_snapshot() {
            Some(p) => match export_bytecode(&p) {
                Ok(bytes) => {
                    // Hex-encode the compiled bytecode. Integrity is anchored
                    // by the program's SHA-256 hash carried inside the package.
                    let hex = hex::encode(&bytes);
                    state.audit.record(
                        "operator",
                        "EXPORT_BYTECODE",
                        format!("len={}", bytes.len()),
                        p.hash,
                    );
                    CommandResult::ok(hex)
                }
                Err(e) => CommandResult::err(e.to_string()),
            },
            None => CommandResult::err("no program loaded"),
        }
    })
}

/// Import bytecode from hex string.
#[tauri::command(async)]
pub fn import_program_bytecode(
    state: State<'_, AppState>,
    hex_data: String,
) -> CommandResult<ProgramInfo> {
    waiting(|| {
        match hex::decode(hex_data.trim()) {
            Ok(bytes) => match import_bytecode(&bytes) {
                Ok(compiled) => {
                    if !is_intact(&compiled) {
                        return CommandResult::err(
                            "the file is damaged: its content does not match its SHA-256",
                        );
                    }
                    let promised = compiled.hash.clone();
                    // Compiled again from the source: only this runs. The hash differs when another
                    // version of the application made the file, and the audit trail says so.
                    match compile(compiled.source) {
                        Ok(c) => {
                            let info = ProgramInfo {
                                name: c.name.clone(),
                                version: c.version.clone(),
                                hash: c.hash.clone(),
                                instruction_count: c.instructions.len(),
                            };
                            if let Err(e) = state.engine.exchange_program(c) {
                                return refused(&state, &e);
                            }
                            state.audit.record(
                                "operator",
                                "IMPORT_BYTECODE",
                                if info.hash == promised {
                                    format!("hash={}", info.hash)
                                } else {
                                    format!("hash={} hash_in_file={promised}", info.hash)
                                },
                                &info.hash,
                            );
                            CommandResult::ok(info)
                        }
                        Err(e) => CommandResult::coded(&e),
                    }
                }
                Err(e) => CommandResult::err(e.to_string()),
            },
            Err(e) => CommandResult::err(format!("hex decode: {e}")),
        }
    })
}

/// Return currently loaded compiled program (source AST for editor).
#[tauri::command(async)]
pub fn get_program(state: State<'_, AppState>) -> CommandResult<Option<LadderProgram>> {
    waiting(|| CommandResult::ok(state.engine.program_snapshot().map(|p| p.source)))
}
