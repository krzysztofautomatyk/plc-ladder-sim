//! Proposals and the decision of the user.

use super::*;

// ---------------------------------------------------------------------------
// Proposals
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalState {
    Pending,
    /// The window is loading it. A newer one does not take its place now.
    Applying,
    Applied,
    Rejected,
    /// The client has sent a newer one.
    Superseded,
}

#[derive(Debug, Clone, Serialize)]
pub struct Proposal {
    pub id: String,
    pub client: String,
    pub at: DateTime<Utc>,
    pub state: ProposalState,
    /// What the user wrote when deciding.
    pub note: String,
    pub title: String,
    pub summary: String,
    pub warnings: Vec<Finding>,
    pub program: Option<LadderProgram>,
    /// The networks as text, with the names of the tags.
    pub networks: Vec<String>,
    pub tags: Option<Vec<PlcSymbol>>,
    pub seeds: Vec<Seed>,
    pub map: Option<ModbusMapSnapshot>,
    /// Hash of the program that the PLC had at that time.
    pub base_hash: String,
}

/// The parts of the application that a client may look at, and its proposals.
/// They outlive the server, but not the application.
pub struct Workshop {
    pub(super) engine: Arc<PlcEngine>,
    pub(super) symbols: Arc<SymbolTable>,
    pub(super) map: Arc<ModbusMap>,
    allocation: Arc<MemoryConfigStore>,
    pub(super) memory: Arc<PlcMemory>,
    proposals: Mutex<Proposals>,
    /// One computation at a time, so that clients cannot take the processor.
    pub computing: tokio::sync::Semaphore,
    pub tia: Arc<TiaService>,
    /// The simulated CPU, the same one that the window shows.
    pub s7: Arc<Simulator>,
    /// Set once the window exists.
    pub desk: OnceLock<Desk>,
}
impl Workshop {
    pub fn new(
        engine: Arc<PlcEngine>,
        symbols: Arc<SymbolTable>,
        map: Arc<ModbusMap>,
        allocation: Arc<MemoryConfigStore>,
        memory: Arc<PlcMemory>,
    ) -> Arc<Self> {
        Arc::new(Self {
            engine,
            symbols,
            map,
            allocation,
            memory,
            proposals: Mutex::default(),
            computing: tokio::sync::Semaphore::new(1),
            tia: TiaService::new(),
            s7: Simulator::new(),
            desk: OnceLock::new(),
        })
    }

    /// The places in the ladder PLC that a client names, all of them or none.
    pub(crate) fn places<'a>(
        &self,
        names: impl Iterator<Item = &'a String>,
    ) -> Result<Vec<(String, Address)>, String> {
        let mut known = Checked::default();
        self.symbols.inspect(|table| {
            for tag in table {
                let address = Address {
                    area: tag.area,
                    index: tag.index,
                    bit: None,
                    high: None,
                };
                known.names.insert(tag.name.clone(), address);
            }
        });
        let config = self.allocation.get();
        let place = |name: &String| {
            let a = value_address(&known, name).map_err(|e| format!("BAD_VALUES: {e}"))?;
            if let Some(e) = range_error(&config, &a) {
                return Err(format!("BAD_VALUES: {e}"));
            }
            if a.area == MemArea::Constant {
                return Err(format!("BAD_VALUES: {name} is no place in the memory"));
            }
            Ok((name.clone(), a))
        };
        names.map(place).collect()
    }

    pub(crate) fn program_name(&self) -> String {
        self.engine
            .program_snapshot()
            .map(|p| p.name)
            .unwrap_or_default()
    }

    pub(crate) fn has_program(&self) -> bool {
        self.engine.program_snapshot().is_some()
    }

    pub(crate) fn ladder_runs(&self) -> bool {
        self.engine.is_running()
    }

    pub(crate) fn stop_ladder(&self) {
        self.engine.stop();
    }

    pub fn check(&self, spec: &ProjectSpec) -> Checked {
        let config = self.allocation.get();
        // A copy, so that a long check does not hold up the window.
        check(spec, &self.symbols.list(), &config)
    }

    /// The project in the PLC, in the form in which a client writes one.
    pub fn current(&self) -> Value {
        let tags = self.symbols.list();
        let program = self.engine.program_snapshot();
        // A project for Siemens is shown, and may be sent back, in that notation.
        let siemens = self.tia.is_siemens();
        let show = |a: &Address| siemens.then(|| format_siemens(a));
        let text = |area, index| {
            let a = Address {
                area,
                index,
                bit: None,
                high: None,
            };
            show(&a).unwrap_or_else(|| address_text(area, index))
        };
        let networks: Vec<Value> = program
            .iter()
            .flat_map(|p| &p.source.rungs)
            .map(|rung| {
                json!({
                    "comment": clean_text(&rung.comment, MAX_TEXT),
                    "logic": format_rung(rung, &show),
                    "enabled": rung.enabled,
                })
            })
            .collect();
        let tags: Vec<Value> = tags
            .iter()
            .map(|t| {
                json!({
                    "name": clean_text(&t.name, 80),
                    "address": text(t.area, t.index),
                    "type": t.data_type,
                    "comment": clean_text(&t.comment, MAX_TEXT),
                })
            })
            .collect();
        let map = self.map.snapshot();
        let entries: Vec<Value> = map
            .entries
            .iter()
            .filter(|e| e.enabled)
            .map(|e| {
                json!({
                    "plc": text(e.plc_area, e.plc_start),
                    "table": e.modbus_table,
                    "address": e.modbus_start,
                    "count": if e.mapping_type == MappingType::Direct { e.length } else { 1 },
                    "writable": !e.is_write_protected,
                    "comment": clean_text(&e.comment, MAX_TEXT),
                })
            })
            .collect();
        let config = self.allocation.get();
        json!({
            "controller": if siemens { "siemens" } else { "plc_sim" },
            "program": program.map(|p| json!({
                "name": clean_text(&p.name, 80),
                "description": clean_text(&p.source.description, MAX_SUMMARY),
                "networks": networks,
            })),
            "tags": tags,
            "modbusMap": {"entries": entries, "passUnmapped": map.identity_fallback},
            "allocated": {
                "I": config.inputs, "Q": config.outputs, "M": config.markers,
                "R": config.data16, "MR": config.internal16, "T": config.timers,
                "C": config.counters,
            },
            "runState": self.memory.run_state(),
        })
    }

    /// Keeps a checked project for the user. An older one of the same client that
    /// still waits is taken back, so that only the latest is offered.
    pub fn submit(&self, client: &str, title: &str, summary: &str, checked: Checked) -> String {
        let name = checked.name_of();
        let networks = checked
            .program
            .iter()
            .flat_map(|p| &p.rungs)
            .map(|rung| format_rung(rung, &name))
            .collect();
        let mut proposals = self.proposals.lock();
        proposals.count += 1;
        proposals.revision += 1;
        let id = format!("P{}", proposals.count);
        for old in proposals.list.iter_mut() {
            if old.client == client && old.state == ProposalState::Pending {
                old.state = ProposalState::Superseded;
                old.empty();
            }
        }
        proposals.list.push_front(Proposal {
            id: id.clone(),
            client: client.to_string(),
            at: Utc::now(),
            state: ProposalState::Pending,
            note: String::new(),
            title: clean_text(title, MAX_TITLE),
            summary: clean_lines(summary),
            warnings: first(&checked.warnings, MAX_WARNINGS),
            program: checked.program,
            networks,
            tags: checked.tags,
            seeds: checked.seeds,
            map: checked.map,
            base_hash: self.memory.program_hash(),
        });
        // For each client, so that nobody pushes out what another one has proposed.
        let mut kept = 0;
        proposals.list.retain(|p| {
            kept += usize::from(p.client == client);
            p.client != client || kept <= KEPT_PROPOSALS
        });
        id
    }

    pub fn proposals(&self) -> Vec<Proposal> {
        self.proposals.lock().list.iter().cloned().collect()
    }

    pub fn waiting(&self) -> usize {
        let proposals = self.proposals.lock();
        let waits = |p: &&Proposal| p.state == ProposalState::Pending;
        proposals.list.iter().filter(waits).count()
    }

    /// State and note of a proposal of this client.
    pub fn outcome(&self, client: &str, id: &str) -> Option<Value> {
        let proposals = self.proposals.lock();
        let found = proposals
            .list
            .iter()
            .find(|p| p.id == id && p.client == client)?;
        Some(json!({
            "proposalId": found.id, "title": found.title, "state": found.state, "note": found.note,
        }))
    }

    /// Counts up with every change, so that the window knows when to look again.
    pub fn revision(&self) -> u32 {
        self.proposals.lock().revision
    }

    /// A step of the window. Gives what the audit trail says about it, if it is a
    /// decision.
    pub fn decide(&self, id: &str, step: Decision, note: &str) -> Result<Option<String>, String> {
        let mut proposals = self.proposals.lock();
        let found = proposals.list.iter_mut().find(|p| p.id == id);
        let found = found.ok_or("there is no such proposal")?;
        use ProposalState::{Applied, Applying, Pending, Rejected};
        let next = match (found.state, step) {
            (Pending, Decision::Claim) => Applying,
            (Applying, Decision::Release) => Pending,
            (Applying, Decision::Applied) => Applied,
            (Pending, Decision::Reject) => Rejected,
            _ => return Err("this proposal no longer waits for a decision".into()),
        };
        found.state = next;
        let count = |n: Option<usize>| n.map_or("-".to_string(), |n| n.to_string());
        let decision = matches!(next, Applied | Rejected).then(|| {
            format!(
                "{} client={} networks={} tags={} modbus={}",
                found.id,
                found.client,
                count(found.program.as_ref().map(|p| p.rungs.len())),
                count(found.tags.as_ref().map(Vec::len)),
                count(found.map.as_ref().map(|m| m.entries.len())),
            )
        });
        if decision.is_some() {
            found.note = clean_text(note, 500);
            found.empty();
        }
        proposals.revision += 1;
        Ok(decision)
    }
}

/// What the window does with a proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    /// It starts to load it.
    Claim,
    /// Loading failed; the proposal waits again.
    Release,
    Applied,
    Reject,
}

#[derive(Default)]
struct Proposals {
    pub(super) count: u32,
    revision: u32,
    /// Newest first.
    list: VecDeque<Proposal>,
}
impl Proposal {
    /// Only the outcome of a decided proposal is of use.
    fn empty(&mut self) {
        self.program = None;
        self.tags = None;
        self.map = None;
        self.networks.clear();
        self.seeds.clear();
        self.warnings.clear();
        self.summary.clear();
    }
}

/// Like `clean_text`, but keeps the lines.
fn clean_lines(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|line| clean_text(line, MAX_SUMMARY))
        .collect();
    lines.join("\n").chars().take(MAX_SUMMARY).collect()
}
