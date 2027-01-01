//! Retained memory: a start without a user goes on with the setpoints, counters and levels that
//! the last run had, as a real controller does. Off unless `PLC_SIM_AUTOSTART_RETAIN` names a file.
//!
//! Which registers are kept says the project, in the entry `retain` of the metadata of its main
//! program: `{"layout": "…", "holding": [[first, count], …], "memory_word": […]}`. The layout is any
//! text that changes when a register gets another meaning. A file of another project or layout, or a
//! damaged one, is not used: the run then begins with the values of the project.

use crate::plc::compiler::MemArea;
use crate::plc::memory::{Block, PlcMemory, BLOCK_BANK, HOLDING_REGISTER_COUNT, MEMORY_WORD_COUNT};
use crate::storage;
use parking_lot::{Condvar, Mutex};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tracing::{info, warn};

const SAVE_EVERY: Duration = Duration::from_secs(10);
const SCHEMA: &str = "plc-ladder-sim-retained";

/// What is kept of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    project: String,
    layout: String,
    blocks: Vec<Block>,
}

#[derive(Deserialize)]
struct Wanted {
    layout: String,
    #[serde(default)]
    holding: Vec<(u16, u16)>,
    #[serde(default)]
    memory_word: Vec<(u16, u16)>,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    schema: String,
    project: String,
    layout: String,
    values: Vec<Vec<u16>>,
    /// SHA-256 of all the above.
    check: String,
}

impl Plan {
    /// `None`: the project keeps nothing.
    pub fn of(project: &str) -> Result<Option<Self>, String> {
        let project: serde_json::Value =
            serde_json::from_str(project).map_err(|e| e.to_string())?;
        let units = project.get("programs").and_then(|p| p.as_array());
        let main = units
            .into_iter()
            .flatten()
            .find(|unit| unit.get("kind").is_some_and(|kind| kind == "main"));
        let entry = main.and_then(|main| main.pointer("/program/metadata/retain"));
        let Some(entry) = entry.and_then(|entry| entry.as_str()) else {
            return Ok(None);
        };
        let wanted: Wanted = serde_json::from_str(entry).map_err(|e| format!("retain: {e}"))?;
        let of = |area, ranges: Vec<(u16, u16)>| ranges.into_iter().map(move |(a, n)| (area, a, n));
        let blocks: Vec<Block> = of(MemArea::Holding, wanted.holding)
            .chain(of(MemArea::MemoryWord, wanted.memory_word))
            .collect();
        for &(area, first, count) in &blocks {
            let end = usize::from(first) + usize::from(count);
            let fits = match area {
                // The registers of timers and counters belong to their blocks.
                MemArea::Holding => {
                    end <= usize::from(BLOCK_BANK.start)
                        || first >= BLOCK_BANK.end && end <= HOLDING_REGISTER_COUNT
                }
                _ => end <= MEMORY_WORD_COUNT,
            };
            if !fits {
                return Err(format!(
                    "retain: {count} registers from {first} cannot be kept"
                ));
            }
        }
        let name = project.get("id").and_then(|id| id.as_str());
        Ok(Some(Self {
            project: name.unwrap_or_default().into(),
            layout: wanted.layout,
            blocks,
        }))
    }

    fn check_sum(&self, values: &[Vec<u16>]) -> String {
        let text = serde_json::json!([SCHEMA, self.project, self.layout, values]).to_string();
        hex::encode(Sha256::digest(text))
    }

    /// The values of now with the number of the last scan.
    pub(crate) fn image(&self, memory: &PlcMemory) -> Result<(u64, String), String> {
        let (scan, values) = memory
            .read_blocks(&self.blocks)
            .map_err(|e| e.to_string())?;
        let saved = Saved {
            schema: SCHEMA.into(),
            project: self.project.clone(),
            layout: self.layout.clone(),
            check: self.check_sum(&values),
            values,
        };
        let text = serde_json::to_string(&saved).map_err(|e| e.to_string())?;
        Ok((scan, text))
    }

    fn values(&self, text: &str) -> Result<Vec<Vec<u16>>, String> {
        let saved: Saved = serde_json::from_str(text).map_err(|e| format!("damaged: {e}"))?;
        if saved.schema != SCHEMA {
            return Err("not a file of retained memory".into());
        }
        if (&saved.project, &saved.layout) != (&self.project, &self.layout) {
            return Err("it belongs to another project or another layout of the registers".into());
        }
        let sizes = saved.values.iter().map(Vec::len);
        let right = sizes.eq(self.blocks.iter().map(|&(_, _, n)| usize::from(n)));
        if !right || saved.check != self.check_sum(&saved.values) {
            return Err("damaged: the checksum does not match".into());
        }
        Ok(saved.values)
    }

    pub(crate) fn put(&self, text: &str, memory: &PlcMemory) -> Result<usize, String> {
        let values = self.values(text)?;
        memory
            .write_blocks(&self.blocks, &values)
            .map_err(|e| e.to_string())?;
        Ok(values.iter().map(Vec::len).sum())
    }

    /// From the file, else from the copy before it; the text says what happened.
    fn restore(&self, path: &Path, memory: &PlcMemory) -> Result<String, String> {
        let mut reasons = Vec::new();
        for path in [path.to_path_buf(), storage::backup_of(path)] {
            let result = match std::fs::metadata(&path) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err("no file".into()),
                _ => crate::files::read(&path).and_then(|text| self.put(&text, memory)),
            };
            match result {
                Ok(count) => return Ok(format!("{count} registers from {}", path.display())),
                Err(reason) => reasons.push(format!("{}: {reason}", path.display())),
            }
        }
        Err(reasons.join("; "))
    }
}

/// Saves while the program runs for which it was begun.
struct Keeper {
    plan: Plan,
    path: PathBuf,
    memory: Arc<PlcMemory>,
    /// Another program gives the registers another meaning.
    hash: String,
    /// The scan that was saved last. Without a scan since, as after a reset of the memory, the
    /// file is newer than the registers.
    saved: Mutex<u64>,
    failing: Mutex<Option<String>>,
    ended: (Mutex<bool>, Condvar),
}

impl Keeper {
    fn save(&self) {
        let result = self.try_save();
        let mut failing = self.failing.lock();
        let now = result.err();
        // Once, not every ten seconds.
        if *failing != now {
            match &now {
                Some(e) => warn!(target: "retain", reason = %e, "retained memory is not saved"),
                None => info!(target: "retain", "retained memory is saved again"),
            }
            *failing = now;
        }
    }

    fn try_save(&self) -> Result<(), String> {
        let mut saved = self.saved.lock();
        let (scan, text) = self.plan.image(&self.memory)?;
        // After the values: a new program is loaded before the memory changes for it.
        if self.memory.program_hash() != self.hash {
            return Err("another program is loaded".into());
        }
        if scan == 0 || scan == *saved {
            return Ok(());
        }
        storage::replace(&self.path, text.as_bytes(), true)?;
        *saved = scan;
        Ok(())
    }

    fn run(&self) {
        let (lock, changed) = &self.ended;
        let mut ended = lock.lock();
        while !*ended {
            if changed.wait_for(&mut ended, SAVE_EVERY).timed_out() {
                parking_lot::MutexGuard::unlocked(&mut ended, || self.save());
            }
        }
    }
}

/// The retained memory of this application; nothing until `begin`.
#[derive(Default)]
pub struct Retention(Mutex<Option<Arc<Keeper>>>);

impl Retention {
    /// Puts the values of the last run into the memory and keeps them from now on. The program is
    /// loaded and does not run yet. `Err` says why the run begins with the values of the project.
    pub fn begin(
        &self,
        project: &str,
        path: &Path,
        memory: &Arc<PlcMemory>,
    ) -> Result<String, String> {
        self.end(false);
        let plan = Plan::of(project)?.ok_or("the project does not say what to keep")?;
        let result = plan.restore(path, memory);
        let keeper = Arc::new(Keeper {
            plan,
            path: path.into(),
            memory: Arc::clone(memory),
            hash: memory.program_hash(),
            saved: Mutex::new(memory.scan_count()),
            failing: Mutex::new(None),
            ended: (Mutex::new(false), Condvar::new()),
        });
        let worker = Arc::clone(&keeper);
        std::thread::Builder::new()
            .name("plc-retain".into())
            .spawn(move || worker.run())
            .map_err(|e| e.to_string())?;
        *self.0.lock() = Some(keeper);
        match &result {
            Ok(what) => info!(target: "retain", %what, "retained memory restored"),
            Err(reason) => {
                warn!(target: "retain", %reason, "no retained memory, the values of the project are used");
            }
        }
        result
    }

    /// Stops the saving; with `save` after one last time. The second call does nothing.
    pub fn end(&self, save: bool) {
        let Some(keeper) = self.0.lock().take() else {
            return;
        };
        *keeper.ended.0.lock() = true;
        keeper.ended.1.notify_all();
        if save {
            keeper.save();
        }
    }
}

#[cfg(test)]
mod tests;
