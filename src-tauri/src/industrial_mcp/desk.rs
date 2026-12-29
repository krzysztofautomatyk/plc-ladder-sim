//! Reading for an engineer: the imported project of Siemens, the simulated CPU, and what
//! else goes on in the application. A test runs on a copy.

mod cpu;

use super::call_log::CallLog;
use super::contract::clean_text;
use super::project::{Workshop, MAX_TEXT};
use super::tools::{
    Begin, FindArgs, ItemArgs, ListArgs, NamesArgs, SceneArgs, ScenePart, StateArgs, TestArgs,
    What, MAX_HITS, MAX_LINES, MAX_NAME, MAX_PAGE, MAX_READ, MAX_VALUE, PAGE_CHARS,
};
use crate::plc::compiler::Address;
use crate::plc::memory::PlcMemory;
use crate::plc::modbus::ModbusController;
use crate::plc::symbols::address_text;
use crate::s7::exec::Event;
use crate::s7::ir::Program;
use crate::s7::plant::{Fault, Plan, Problem};
use crate::s7::sim::State;
use crate::s7::trial::{self, From};
use crate::s7::{scene, signals};
use crate::tia::mirror::{in_language, Item, Mirror};
use crate::tia::{document, find, readable, refs};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;

/// Starts the ladder PLC. Only the application can: the scan tells its window what it does.
type Start = Box<dyn Fn() -> Result<(), String> + Send + Sync>;

/// What a tool needs of the application besides the workshop.
pub struct Desk {
    pub modbus: Arc<ModbusController>,
    pub start: Start,
    /// Tells the window that values have changed; without a running scan nobody else does.
    pub show: Box<dyn Fn() + Send + Sync>,
}

/// An error of the user's project or of a name, told to the client.
type Told<T> = Result<T, String>;

/// Blocks from which a cycle of 10 ms is too short for a true clock.
pub const MANY_BLOCKS: usize = 150;

const NO_PROJECT: &str = "NO_PROJECT: no imported TIA Portal project is open in the window";

/// Like `clean_text`, for a text of several lines.
fn lines(text: &str) -> String {
    let clean = |line: &str| {
        line.chars()
            .map(|c| {
                if c == '\t' {
                    "    ".into()
                } else {
                    c.to_string()
                }
            })
            .collect::<String>()
    };
    let all: Vec<String> = text
        .lines()
        .map(|l| clean_text(&clean(l), usize::MAX))
        .collect();
    all.join("\n")
}

pub fn told(e: &str) -> String {
    clean_text(e, MAX_NAME + 200)
}

pub fn short(text: &str) -> String {
    clean_text(text, MAX_VALUE)
}

/// The user's folder says who they are, which is nobody's business.
fn without_home(text: &str) -> String {
    let homes = ["HOME", "USERPROFILE"].map(|k| std::env::var(k).unwrap_or_default());
    let mut text = text.to_string();
    for home in homes.iter().filter(|h| h.chars().count() > 3) {
        text = text.split(home.as_str()).collect::<Vec<_>>().join("~");
    }
    short(&text)
}

pub fn s7_state(shop: &Workshop) -> Value {
    let s = shop.s7.status();
    let open = shop.tia.current();
    json!({
        "state": s.state, "cpu": clean_text(&s.cpu, 200),
        "openProject": s.state != State::Empty && open.as_deref() == Some(s.mirror.as_str()),
        "scans": s.scans, "nowMs": s.now_ms, "clock": s.clock, "cycleMs": s.cycle_ms,
        "speed": s.speed, "forces": s.forces.len(), "savedState": s.saved,
    })
}

/// One line of what is wrong with a scene.
pub fn problem(p: &Problem) -> String {
    let why = match p.kind {
        Fault::Missing => "there is no",
        Fault::Value => "does not fit:",
        Fault::Driven => "the plant writes this variable in every scan, the entry has no effect",
        Fault::Twice => "is there twice:",
        Fault::Word => "unknown word:",
    };
    short(&format!("{}: {why} {}", p.place, p.text))
}

fn events<'a>(all: impl Iterator<Item = &'a Event>) -> Vec<Value> {
    let one = |e: &Event| {
        json!({
            "kind": clean_text(&e.kind, 32), "text": short(&e.text), "block": clean_text(&e.block, 200),
            "network": e.network, "line": e.line, "atMs": e.at_ms, "stoppedCpu": e.stopped,
            "times": e.times,
        })
    };
    all.take(MAX_LINES).map(one).collect()
}
impl Workshop {
    /// The import that the window has open.
    pub(super) fn open_project(&self) -> Told<(String, Arc<Mirror>)> {
        let id = self.tia.current().ok_or(NO_PROJECT)?;
        let found = self.tia.mirrored(&id);
        let mirror = found.map_err(|e| format!("{}: {}", e.code, e.message))?;
        Ok((id, mirror))
    }

    /// The plan of the machines that is saved with the project.
    pub(super) fn saved_plan(&self) -> Told<Option<Plan>> {
        let text = self.tia.scene().map(|s| s.texts.plant.clone());
        let Some(text) = text.filter(|t| !t.is_empty()) else {
            return Ok(None);
        };
        // Without its machines a test would tell something else than the user sees.
        let plan = serde_json::from_str(&text);
        plan.map(Some).map_err(|e| format!("BAD_SCENE: plant: {e}"))
    }

    pub fn list_items(&self, args: &ListArgs) -> Value {
        let failed = |e: &str| {
            json!({"error": told(e), "project": "", "cpus": [], "panels": [], "parts": [], "total": 0,
                "items": [], "nextOffset": null})
        };
        let (_, mirror) = match self.open_project() {
            Ok(open) => open,
            Err(e) => return failed(&e),
        };
        let words = args.query.clone().unwrap_or_default().to_lowercase();
        let of_cpu = mirror
            .cpus
            .iter()
            .flat_map(|c| c.items.iter().map(move |i| (&c.name, i)));
        let of_panel = mirror
            .panels
            .iter()
            .flat_map(|p| p.items.iter().map(move |i| (&p.name, i)));
        let fits = |i: &Item| {
            args.kind.as_ref().is_none_or(|k| i.kind == *k)
                && (i.name.to_lowercase().contains(&words)
                    || i.group.to_lowercase().contains(&words))
        };
        let all: Vec<_> = of_cpu.chain(of_panel).filter(|(_, i)| fits(i)).collect();
        let limit = args.limit.unwrap_or(MAX_PAGE).clamp(1, MAX_PAGE);
        let one = |(of, i): &(&String, &Item)| {
            json!({
                "id": i.id, "kind": clean_text(&i.kind, 32), "name": clean_text(&i.name, 200),
                "label": clean_text(&readable::heading(i), 300), "group": clean_text(&i.group, 400),
                "of": clean_text(of, 200), "changedHere": i.edited, "protected": i.protected,
                "hasCode": i.body.is_some(),
            })
        };
        let items: Vec<Value> = all.iter().skip(args.offset).take(limit).map(one).collect();
        let next = args.offset.saturating_add(items.len());
        let mut parts = vec!["hardware".to_string(), "messages".to_string()];
        parts.extend(mirror.tables.iter().map(|t| clean_text(&t.key, 64)));
        json!({
            "error": null,
            "project": clean_text(&mirror.name, 200),
            "cpus": mirror.cpus.iter().map(|c| json!({
                "name": clean_text(&c.name, 200), "type": clean_text(&c.r#type, 200),
            })).collect::<Vec<_>>(),
            "panels": mirror.panels.iter().map(|p| clean_text(&p.name, 200)).collect::<Vec<_>>(),
            "parts": parts,
            "total": all.len(),
            "items": items,
            "nextOffset": (next < all.len()).then_some(next),
        })
    }

    fn text_of(&self, args: &ItemArgs) -> Told<(String, String)> {
        let (_, mirror) = self.open_project()?;
        if let Some(part) = &args.part {
            let text = match part.as_str() {
                "hardware" => {
                    let mut text = String::new();
                    for device in mirror.devices.as_array().into_iter().flatten() {
                        document::hardware(&mut text, device, 0);
                    }
                    text
                }
                "messages" => {
                    let one = |c: &crate::tia::mirror::MirrorCpu| {
                        let text = serde_json::to_string_pretty(&c.messages).unwrap_or_default();
                        format!("{}\n{text}\n", c.name)
                    };
                    mirror.cpus.iter().map(one).collect()
                }
                key => {
                    let table = mirror.tables.iter().find(|t| t.key == key);
                    let table = table.ok_or("NO_PART: s7_list_items gives the parts")?;
                    let rows = [&table.head].into_iter().chain(&table.rows);
                    let rows: Vec<String> = rows.map(|r| r.join(" | ")).collect();
                    rows.join("\n")
                }
            };
            return Ok((clean_text(part, 64), text));
        }
        let item = match (args.id, &args.name) {
            (Some(id), _) => mirror.item(id),
            (None, Some(name)) => {
                let bare = name.trim().trim_matches('"');
                mirror.items().find(|i| i.name.eq_ignore_ascii_case(bare))
            }
            _ => return Err("NO_BLOCK: give id, name or part".into()),
        };
        let item = item.ok_or("NO_BLOCK: there is no such item")?;
        let language = mirror.languages.first().cloned().unwrap_or_default();
        Ok((
            clean_text(&readable::heading(item), 500),
            readable::item(item, &language),
        ))
    }

    pub fn read_item(&self, args: &ItemArgs) -> Value {
        match self.text_of(args) {
            Ok((title, text)) => {
                let text = lines(&text);
                let total = text.chars().count();
                let page: String = text.chars().skip(args.offset).take(PAGE_CHARS).collect();
                let next = args.offset.saturating_add(PAGE_CHARS);
                json!({"error": null, "title": title, "text": page, "total": total,
                    "nextOffset": (next < total).then_some(next)})
            }
            Err(e) => json!({"error": told(&e), "title": "", "text": "", "total": 0,
                "nextOffset": null}),
        }
    }

    fn hits(&self, args: &FindArgs) -> Told<Vec<Value>> {
        let (_, mirror) = self.open_project()?;
        let labels: HashMap<usize, String> = mirror
            .items()
            .map(|i| (i.id, clean_text(&readable::heading(i), 300)))
            .collect();
        let language = mirror.languages.first().cloned().unwrap_or_default();
        let hit = |kind: &str, id: usize, network: usize, text: &str, more: &str| {
            json!({
                "kind": kind, "id": id, "item": labels.get(&id).cloned().unwrap_or_default(),
                "network": network, "text": short(text), "more": short(more),
            })
        };
        let of = |h: &find::Hit| hit(h.kind, h.item, h.network, &h.text, &h.more);
        let query = args.query.trim();
        if query.is_empty() && args.what != What::Problems {
            return Err("NO_QUERY: say what to look for".into());
        }
        Ok(match args.what {
            What::Text => find::search(&mirror, query, &language)
                .iter()
                .map(of)
                .collect(),
            What::Uses => {
                let uses = refs::uses(&mirror, query, None);
                let own = uses
                    .iter()
                    .map(|u| hit("use", u.item, u.network, u.access, &u.at));
                let mut out: Vec<Value> = own.collect();
                out.extend(find::on_panels(&mirror, query).iter().map(of));
                out.extend(find::references(&mirror, query).iter().map(of));
                out
            }
            What::Calls => {
                let bare = query.trim_matches('"');
                let named = |i: &&Item| i.kind == "block" && i.name.eq_ignore_ascii_case(bare);
                let id = mirror.items().find(named).map(|i| i.id);
                let id = id.ok_or("NO_BLOCK: there is no such block")?;
                let calls = refs::calls(&mirror);
                let by = calls.iter().filter(|c| c.to == id);
                let to = calls.iter().filter(|c| c.from == id);
                by.map(|c| hit("called_by", c.from, c.network, "", &c.instance))
                    .chain(to.map(|c| hit("calls", c.to, c.network, "", &c.instance)))
                    .collect()
            }
            What::Problems => find::problems(&mirror)
                .iter()
                .flat_map(|p| {
                    let more = in_language(&p.more, &language).to_string();
                    let all: Vec<Value> = match p.places.is_empty() {
                        true => vec![hit(p.kind, 0, 0, &p.text, &more)],
                        false => {
                            let one =
                                |q: &find::Place| hit(p.kind, q.item, q.network, &p.text, &more);
                            p.places.iter().map(one).collect()
                        }
                    };
                    all
                })
                .collect(),
        })
    }

    pub fn find(&self, args: &FindArgs) -> Value {
        match self.hits(args) {
            Ok(hits) => {
                let total = hits.len();
                let first: Vec<Value> = hits.into_iter().take(MAX_HITS).collect();
                json!({"error": null, "total": total, "hits": first})
            }
            Err(e) => json!({"error": told(&e), "total": 0, "hits": []}),
        }
    }

    /// Values of the ladder PLC with the names that the client has given.
    pub(super) fn lad_values(
        &self,
        memory: &PlcMemory,
        places: &[(String, Address)],
    ) -> Vec<Value> {
        let forces = memory.forces();
        let forced = |a: &Address| {
            forces
                .iter()
                .any(|f| (f.area, f.index) == (a.area, a.index))
        };
        let one = |(name, a): &(String, Address)| {
            json!({
                "name": clean_text(name, MAX_NAME), "address": address_text(a.area, a.index),
                "value": super::project::read(memory, a), "forced": forced(a),
            })
        };
        places.iter().map(one).collect()
    }

    pub fn app_state(&self, memory: &PlcMemory, log: &CallLog, args: &StateArgs) -> Value {
        let (places, error) = match self.places(args.names.iter().take(MAX_READ)) {
            Ok(places) => (places, None),
            Err(e) => (vec![], Some(told(&e))),
        };
        let modbus = self.desk.get().map(|d| {
            let s = d.modbus.status();
            json!({"running": s.running, "port": s.port, "writesAllowed": s.write_enabled,
                "lastError": without_home(&s.last_error)})
        });
        let entries = log.audit().entries();
        let audit: Vec<Value> = entries
            .iter()
            .rev()
            .take(MAX_LINES)
            .map(|e| {
                json!({"at": e.timestamp.to_rfc3339(), "actor": clean_text(&e.actor, 64),
                    "action": clean_text(&e.action, 64), "detail": without_home(&e.detail)})
            })
            .collect();
        let lines = crate::logbuf::snapshot(MAX_LINES, "warn");
        let forces = memory.forces();
        let program = self.program_name();
        json!({
            "error": error,
            "ladder": {
                "state": memory.run_state(),
                "program": clean_text(&program, MAX_TEXT),
                "cycleMs": memory.cycle_ms(), "scans": memory.scan_count(),
                "lastScanUs": memory.last_scan_us(), "faultCode": memory.fault_code(),
                "forces": forces.iter().take(MAX_READ).map(|f| {
                    let address = address_text(f.area, f.index);
                    let address = f.bit.map_or(address.clone(), |b| format!("{address}.{b}"));
                    json!({"address": address, "value": f.value})
                }).collect::<Vec<_>>(),
            },
            "values": self.lad_values(memory, &places),
            "modbus": modbus,
            "s7": s7_state(self),
            "audit": audit,
            "log": lines.iter().map(|l| json!({
                "at": l.ts, "level": l.level, "message": without_home(&l.message),
            })).collect::<Vec<_>>(),
        })
    }
}
