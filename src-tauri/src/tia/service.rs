//! The steps of a transfer: look, preview, apply, read back. The window and MCP use
//! the same ones, but only the window can apply.

mod archive;
mod contents;
mod give_back;
mod inventory;
mod merge;
mod plan;
mod refresh;
mod requests;
mod scenes;
mod tool_files;
mod transfer;
mod types;

pub use archive::*;
pub(crate) use contents::pack_archive;
pub use give_back::GivenBack;
use inventory::*;
pub use plan::*;
pub use scenes::*;
use tool_files::*;
pub use types::*;

use super::bridge::{self, Installation, TiaError};
use super::export::{export, Block, BlockKind, Package, TagOut, Target};
use super::find::{self, Hit, Problem};
use super::import::{import, Imported, Tree};
use super::mirror::{self, Base, Changes, Draft, Item, Mirror, Table};
use super::model::{keys, Finding, Findings, Level, Project, Unit, UnitKind};
use super::panel;
use super::pictures::{self, Catalogue, Gsd, GsdFacts, Picture};
use super::refs;
use super::starts::Changed;
use super::sync::{self, Row, Side};
use crate::plc::compiler::{Address, LadderElement, Rung};
use crate::plc::notation::format_rung;
use crate::plc::siemens::format_siemens;
use crate::s7::scene::Texts;
use crate::stamp::Stamp;
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Whether the administrator lets this computer talk to TIA Portal.
pub fn allowed() -> Outcome<()> {
    crate::policy::allow(|p| p.tia).map_err(|e| TiaError::new("POLICY", e))
}

const KEPT_REQUESTS: usize = 20;

pub type Outcome<T> = Result<T, TiaError>;

#[derive(Default)]
pub struct TiaService {
    folder: RwLock<Option<PathBuf>>,
    /// The project in the window while it is one for Siemens.
    project: RwLock<Option<Project>>,
    requests: Mutex<Requests>,
    /// TIA Portal takes one change at a time.
    busy: Mutex<()>,
    /// File of the project that was made last.
    created: Mutex<Option<PathBuf>>,
    /// The folder of a reading that is under way.
    reading: Mutex<Option<PathBuf>>,
    /// The mirror that was opened last.
    mirror: Mutex<Option<(String, Arc<Mirror>)>>,
    /// Ids of the imports that edits have made in this session, the oldest first.
    drafts: Mutex<std::collections::VecDeque<String>>,
    /// Imports that a change has replaced, and which one it is now, until the window has
    /// it open.
    successor: Mutex<Option<Successor>>,
    /// Scenes that a client has saved, by project, until the window has taken them up.
    scenes: Mutex<BTreeMap<String, Waiting>>,
    /// Where the drawings of the devices are; read once, because it takes seconds.
    catalogue: Mutex<Option<Arc<Catalogue>>>,
}
impl TiaService {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// The folder for the worker, its files and the backups.
    pub fn open(&self, folder: PathBuf) {
        *self.folder.write() = Some(folder);
    }

    pub fn set_project(&self, project: Option<Project>) {
        *self.project.write() = project;
        self.settle();
        let open = self.opened();
        let mut next = self.successor.lock();
        // The window has taken it up, or it shows another project.
        if next
            .as_ref()
            .is_some_and(|s| !open.is_some_and(|id| s.from.contains(&id)))
        {
            *next = None;
        }
    }

    /// The import that the window has open, by the project that it has handed over.
    fn opened(&self) -> Option<String> {
        self.note("tia:mirror")
    }

    /// A line of the metadata of the main program.
    pub fn note(&self, key: &str) -> Option<String> {
        let project = self.project.read();
        let units = project.iter().flat_map(|p| &p.programs);
        let mut notes = units.filter_map(|u| u.program.metadata.get(key));
        notes.find(|text| !text.is_empty()).cloned()
    }

    pub fn successor(&self) -> Option<Successor> {
        self.successor.lock().clone()
    }

    fn newest(&self, id: &str) -> String {
        match self.successor.lock().as_ref() {
            Some(s) if s.from.iter().any(|f| f == id) => s.to.clone(),
            _ => id.to_string(),
        }
    }

    /// What a client has changed and the user has not decided about.
    pub fn offered_import(&self) -> Option<Successor> {
        self.successor().filter(|s| s.offered)
    }

    /// A change of the window would go on top of one of a client, and so take it up unseen.
    fn nothing_offered(&self, id: &str) -> Outcome<()> {
        let waits = self.offered_import();
        match waits.is_some_and(|s| s.from.iter().any(|f| f == id)) {
            true => {
                let message = "decide first about the change of the AI client";
                Err(TiaError::new("OFFER_WAITS", message))
            }
            false => Ok(()),
        }
    }

    /// The user does not want the import `to` of a client. The one in the window stays.
    pub fn decline_import(&self, to: &str) -> bool {
        // Not between the steps of a change.
        let _row = self.drafts.lock();
        let mut next = self.successor.lock();
        let known = next.as_ref().is_some_and(|s| s.offered && s.to == to);
        if known {
            *next = None;
        }
        known
    }

    /// The import that the window works with, with the changes that it has not seen yet.
    pub fn current(&self) -> Option<String> {
        self.opened().map(|id| self.newest(&id))
    }

    /// Changes start values of data blocks in the open import.
    pub fn set_starts(
        &self,
        cpu: usize,
        values: &[(String, String)],
    ) -> Outcome<(String, Vec<Changed>)> {
        let none = || TiaError::new("NO_MIRROR", "no imported project is open in the window");
        let id = self.current().ok_or_else(none)?;
        let mut done = Vec::new();
        let (kept, _) = self.changed(&id, true, |m| {
            done = super::starts::set(m, cpu, values)?;
            Ok(0)
        })?;
        Ok((kept.id, done))
    }

    pub fn is_siemens(&self) -> bool {
        self.project.read().is_some()
    }

    pub fn project(&self) -> Option<Project> {
        self.project.read().clone()
    }

    fn folder(&self, name: &str) -> Outcome<PathBuf> {
        let folder = self.folder.read().clone();
        let folder = folder.ok_or_else(|| TiaError::new("DISK", "there is no data folder"))?;
        let folder = folder.join(name);
        std::fs::create_dir_all(&folder).map_err(on_disk)?;
        Ok(folder)
    }

    fn installation(version: u32) -> Outcome<Installation> {
        let all = bridge::installations();
        all.into_iter()
            .find(|i| i.version == version)
            .ok_or_else(|| {
                let message = format!("TIA Portal V{version} with Openness is not installed");
                TiaError::new("BRIDGE_NOT_INSTALLED", message)
            })
    }

    fn call(&self, version: u32, request: Value, stage: &dyn Fn(&str)) -> Outcome<Value> {
        allowed()?;
        let folder = self.folder("tia-bridge")?;
        bridge::call(&Self::installation(version)?, &folder, &request, stage)
    }

    // -- looking -------------------------------------------------------------

    /// Installed versions and running portals. Asks TIA Portal for nothing.
    pub fn status(&self) -> Outcome<Value> {
        let mut installed = bridge::installations();
        let mut unusable = Vec::new();
        let mut sessions: Vec<Session> = Vec::new();
        let mut problem = None;
        for tia in &installed {
            let list = self.call(tia.version, json!({"command": "list"}), &|_| {});
            let list =
                list.and_then(|l| serde_json::from_value::<Vec<Session>>(l).map_err(strange));
            match list {
                Ok(list) => {
                    for mut session in list {
                        session.version = tia.version;
                        if !sessions.iter().any(|s| s.process_id == session.process_id) {
                            sessions.push(session);
                        }
                    }
                }
                // A TIA Portal without STEP 7 has no programs to transfer.
                Err(e) if e.code == "BRIDGE_BUILD_FAILED" => unusable.push((tia.version, e)),
                Err(e) => problem = problem.or(Some(e)),
            }
        }
        installed.retain(|i| !unusable.iter().any(|(version, _)| *version == i.version));
        if installed.is_empty() {
            problem = problem.or(unusable.pop().map(|(_, e)| e));
        }
        if installed.is_empty() && problem.is_none() {
            // A newer one is there: "not installed" would send the user looking for a mistake.
            problem = bridge::unknown_versions()
                .last()
                .map(|version| TiaError::new("VERSION_UNKNOWN", format!("TIA Portal V{version}")));
        }
        Ok(json!({"installed": installed, "sessions": sessions, "problem": problem}))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod mirror_tests;
