//! What an operator may change: the simulation, never the program of the ladder editor, a
//! real PLC or TIA Portal. It is the only file of the server that writes to the simulator.
//! Every change has an entry of its own in the audit trail, with the client that made it.

use super::config::Principal;
use super::contract::clean_text;
use super::desk::{problem, s7_state, short, told, MANY_BLOCKS};
use super::project::{to_word, Workshop};
use super::service::TagServer;
use super::tools::{
    ForceArgs, LadControlArgs, LadMove, Move, PlantArgs, PlantMove, S7ControlArgs, SaveSceneArgs,
    StartArgs, WriteArgs, MAX_LINES, MAX_NAME, MAX_STEPS, MAX_WRITE,
};
use crate::plc::compiler::{Address, MemArea};
use crate::plc::memory::{MemoryError, PlcMemory, PlcRunState};
use crate::s7::plant::{Plan, Plant};
use crate::s7::sim::{Action, State};
use crate::s7::trial::text_of;
use crate::s7::{scene, signals};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

type Told<T> = Result<T, String>;

fn pairs(values: &BTreeMap<String, Value>) -> Told<Vec<(String, String)>> {
    if values.is_empty() || values.len() > MAX_WRITE {
        return Err(format!("BAD_VALUES: give 1 to {MAX_WRITE} values"));
    }
    let one = |(name, value): (&String, &Value)| {
        let text = text_of(value).ok_or_else(|| format!("S7_BAD_VALUE: {name}"))?;
        Ok((name.clone(), text))
    };
    values.iter().map(one).collect()
}

fn listed(all: &[(String, String)]) -> String {
    let one = |(name, value): &(String, String)| format!("{name} := {value}");
    all.iter().map(one).collect::<Vec<_>>().join(", ")
}

fn put(memory: &PlcMemory, a: &Address, value: u16) -> Result<(), MemoryError> {
    let on = value != 0;
    match a.area {
        MemArea::Coil => memory.set_coil(a.index, on),
        MemArea::Discrete => memory.set_discrete(a.index, on),
        MemArea::MemoryBit => memory.set_memory_bit(a.index, on),
        MemArea::Holding => memory.set_holding(a.index, value),
        MemArea::InputReg => memory.set_input_reg(a.index, value),
        MemArea::MemoryWord => memory.set_memory_word(a.index, value),
        // `places` lets no constant through.
        MemArea::Constant => Ok(()),
    }
}

impl TagServer {
    fn record(&self, who: &Principal, action: &str, detail: &str) {
        self.log.changed(who, action, &clean_text(detail, 1_000));
    }

    fn s7_answer(&self, result: Told<()>) -> Value {
        json!({"error": result.err().map(|e| told(&e)), "status": s7_state(&self.workshop)})
    }

    fn written(&self, result: Told<Vec<(String, String)>>) -> Value {
        let (error, names) = match result {
            Ok(all) => (None, all.into_iter().map(|(n, _)| n).collect::<Vec<_>>()),
            Err(e) => (Some(told(&e)), vec![]),
        };
        let read = self.workshop.s7.read(&names).unwrap_or_default();
        let written = names.iter().zip(read).filter_map(|(name, r)| {
            Some(json!({"name": clean_text(name, MAX_NAME), "value": short(&r?.value)}))
        });
        json!({"error": error, "status": s7_state(&self.workshop),
            "written": written.collect::<Vec<_>>()})
    }

    pub(super) fn s7_control(&self, who: &Principal, args: &S7ControlArgs) -> Value {
        self.s7_answer(self.control(who, args))
    }

    fn control(&self, who: &Principal, args: &S7ControlArgs) -> Told<()> {
        let (shop, s7) = (&self.workshop, &self.workshop.s7);
        let scans = args.scans.unwrap_or(1);
        if !(1..=MAX_STEPS).contains(&scans) {
            return Err(format!("BAD_VALUES: scans must be 1 to {MAX_STEPS}"));
        }
        if args.action == Move::Load {
            let (id, mirror) = shop.open_project()?;
            let cpu = Workshop::cpu_of(&mirror, args.cpu.as_deref())?;
            let status = s7.load(&mirror, &id, cpu)?;
            self.record(
                who,
                "S7_LOAD",
                &format!("cpu={} blocks={}", status.cpu, status.blocks),
            );
            if status.blocks > MANY_BLOCKS {
                s7.settings(20, 1.0)?;
            }
            if let Some(plan) = shop.saved_plan()? {
                s7.plant(Some(plan))?;
            }
        }
        if args.cycle_ms.is_some() || args.speed.is_some() {
            let now = s7.status();
            if now.state == State::Empty {
                return Err("S7_NOT_LOADED: no program is loaded".into());
            }
            let cycle = args.cycle_ms.unwrap_or(now.cycle_ms);
            let set = s7.settings(cycle, args.speed.unwrap_or(now.speed))?;
            let detail = format!("cycle_ms={} speed={}", set.cycle_ms, set.speed);
            self.record(who, "S7_SETTINGS", &detail);
        }
        let action = match args.action {
            Move::Load | Move::Settings => return Ok(()),
            Move::Run => Action::Run,
            Move::Pause => Action::Pause,
            Move::Stop => Action::Stop,
            Move::Step => Action::Step,
            Move::Cold => Action::Cold,
            Move::Warm => Action::Warm,
            Move::Save => Action::Save,
            Move::Restore => Action::Restore,
        };
        let times = if action == Action::Step { scans } else { 1 };
        let mut result = s7.control(action);
        for _ in 1..times {
            if result.is_err() {
                break;
            }
            result = s7.control(action);
        }
        result?;
        let detail = match action {
            Action::Step => format!("Step scans={scans}"),
            other => format!("{other:?}"),
        };
        self.record(who, "S7_CONTROL", &detail);
        Ok(())
    }

    pub(super) fn s7_write(&self, who: &Principal, args: &WriteArgs) -> Value {
        let work = || {
            let all = pairs(&args.values)?;
            self.workshop.s7.write_all(&all)?;
            self.record(who, "S7_WRITE", &listed(&all));
            Ok(all)
        };
        self.written(work())
    }

    pub(super) fn s7_force(&self, who: &Principal, args: &ForceArgs) -> Value {
        let s7 = &self.workshop.s7;
        let work = || {
            if args.release_all {
                s7.release_all()?;
                self.record(who, "S7_FORCE", "all released");
            }
            let gone: Vec<&String> = args
                .values
                .iter()
                .filter(|(_, v)| v.is_null())
                .map(|(n, _)| n)
                .collect();
            let mut held = args.values.clone();
            held.retain(|_, v| !v.is_null());
            let held = match held.is_empty() {
                true if args.release_all || !gone.is_empty() => vec![],
                _ => pairs(&held)?,
            };
            // Checked before the first one takes hold.
            s7.check_all(&held)?;
            for name in gone {
                s7.force(name, None)?;
                self.record(who, "S7_FORCE", &format!("{name} released"));
            }
            for (name, value) in &held {
                s7.force(name, Some(value))?;
                self.record(who, "S7_FORCE", &format!("{name} := {value}"));
            }
            Ok(held)
        };
        self.written(work())
    }

    pub(super) fn s7_starts(&self, who: &Principal, args: &StartArgs) -> Value {
        let (shop, s7) = (&self.workshop, &self.workshop.s7);
        let work = || -> Told<Value> {
            let all = pairs(&args.values)?;
            let (old, mirror) = shop.open_project()?;
            let cpu = Workshop::cpu_of(&mirror, args.cpu.as_deref())?;
            let done = shop.tia.set_starts(cpu, &all);
            let (id, changed) = done.map_err(|e| format!("{}: {}", e.code, e.message))?;
            let one = |c: &crate::tia::starts::Changed| {
                format!("{}: {} -> {}", c.name, c.before, c.after)
            };
            let detail = changed.iter().map(one).collect::<Vec<_>>().join(", ");
            self.record(who, "S7_START_VALUES", &detail);
            // Another program that is loaded is left alone.
            let status = s7.status();
            let mut lost = Vec::new();
            let restarted = status.state != State::Empty && status.mirror == old;
            if restarted {
                let (_, mirror) = shop.open_project()?;
                let loaded = Workshop::cpu_of(&mirror, Some(&status.cpu))?;
                lost = s7.reload(&mirror, &id, loaded)?.1;
                self.record(who, "S7_LOAD", &format!("cpu={} start values", status.cpu));
            }
            Ok(json!({
                "error": null,
                "changed": changed.iter().map(|c| json!({
                    "name": clean_text(&c.name, MAX_NAME), "before": short(&c.before),
                    "after": short(&c.after),
                })).collect::<Vec<_>>(),
                "restarted": restarted,
                "lostForces": lost.iter().map(|n| clean_text(n, MAX_NAME)).collect::<Vec<_>>(),
            }))
        };
        work().unwrap_or_else(
            |e| json!({"error": told(&e), "changed": [], "restarted": false, "lostForces": []}),
        )
    }

    pub(super) fn s7_plant(&self, who: &Principal, args: &PlantArgs) -> Value {
        let s7 = &self.workshop.s7;
        let work = || -> Told<()> {
            let (plan, ..) = s7.machines().ok_or("S7_NO_PLACE: there is no plant")?;
            let same = |name: &str, wanted: &str| name.eq_ignore_ascii_case(wanted.trim());
            let detail = match args.action {
                PlantMove::Launch => {
                    s7.launch()?;
                    "start".to_string()
                }
                PlantMove::Trip | PlantMove::Untrip => {
                    let drive = plan.drives.iter().position(|d| same(&d.name, &args.name));
                    let on = args.action == PlantMove::Trip;
                    s7.trip(drive.ok_or("S7_NO_PLACE: there is no such drive")?, on)?;
                    format!("{} fault={on}", args.name)
                }
                PlantMove::Move => {
                    let carrier = plan.carriers.iter().position(|c| same(&c.name, &args.name));
                    let track = plan.tracks.iter().position(|t| same(&t.name, &args.track));
                    let carrier = carrier.ok_or("S7_NO_PLACE: there is no such carrier")?;
                    let track = track.ok_or("S7_NO_PLACE: there is no such track")?;
                    s7.carry(carrier, track, args.at)?;
                    format!("{} -> {} at {}", args.name, args.track, args.at)
                }
            };
            self.record(who, "S7_PLANT", &detail);
            Ok(())
        };
        self.s7_answer(work())
    }

    /// Changes the machines around the CPU and the drawing. The simulation has the new
    /// machines at once; the window takes both up and saves them with the project.
    pub(super) fn s7_save_scene(&self, who: &Principal, args: &SaveSceneArgs) -> Value {
        let shop = &self.workshop;
        let work = || -> Told<Value> {
            let (id, mirror) = shop.open_project()?;
            let cpu = Workshop::cpu_of(&mirror, args.cpu.as_deref())?;
            let old = shop.tia.scene().ok_or("NO_PROJECT: no project is open")?;
            let revision = old.texts.revision();
            if revision != args.base {
                return Err(format!("SCENE_CHANGED: the revision is {revision} now"));
            }
            let all = signals::inventory(&mirror, cpu);
            let mut changes = args.changes.clone();
            signals::fill(&all, &old.texts.values()?.1, &mut changes)?;
            let (mut new, ..) = scene::patch(&old.texts, &args.settings, &changes)?;
            if args.map {
                new.hmi = signals::map(&mirror, &all, &new)?.hmi;
            }
            let new = scene::of_client(&old.texts, new)?;
            // As it is saved: sets of the client are proposals there.
            let (machines, drawn) = new.values()?;
            let plan =
                Plan::deserialize(&machines).map_err(|e| format!("BAD_SCENE: plant: {e}"))?;
            let hmi = scene::Hmi::read(&drawn).map_err(|e| format!("BAD_SCENE: hmi: {e}"))?;
            let there = signals::placed(&drawn);
            let left = all.iter().filter(|s| !s.spare && !there.contains(&s.name));
            let left = left.count();
            let (program, loaded) = shop.program_of(&id, &mirror, cpu)?;
            let mut problems = Plant::new(plan.clone(), &program).problems;
            problems.extend(scene::check(&hmi, &plan, &program));
            let to = new.revision();
            if !args.check_only && to != revision {
                let machines = new.plant != old.texts.plant;
                shop.tia.offer_scene(&args.base, new, &who.id)?;
                if machines && loaded {
                    shop.s7.plant(Some(plan))?;
                }
                let count: usize = changes.iter().map(|c| c.put.len()).sum();
                let gone: usize = changes.iter().map(|c| c.remove.len()).sum();
                let detail = format!("{revision} -> {to} put={count} removed={gone}");
                self.record(who, "S7_SCENE_SAVE", &detail);
            }
            let lines = problems.iter().take(MAX_LINES).map(problem);
            Ok(json!({
                "error": null, "saved": !args.check_only,
                "revision": if args.check_only { revision } else { to },
                "problemsTotal": problems.len(),
                "problems": lines.collect::<Vec<_>>(),
                "signalsWithoutPlace": left,
            }))
        };
        work().unwrap_or_else(|e| {
            let now = shop.tia.scene().map(|s| s.texts.revision());
            json!({"error": told(&e), "saved": false, "revision": now.unwrap_or_default(),
                "problemsTotal": 0, "problems": [], "signalsWithoutPlace": 0})
        })
    }

    // -- the ladder PLC --------------------------------------------------------------

    pub(super) fn lad_control(&self, who: &Principal, args: &LadControlArgs) -> Value {
        let (shop, memory) = (&self.workshop, &self.memory);
        let work = || -> Told<()> {
            if let Some(ms) = args.cycle_ms {
                if !(5..=100).contains(&ms) {
                    return Err("BAD_VALUES: cycleMs must be 5 to 100".into());
                }
                memory.set_cycle_ms(ms);
                self.record(who, "SET_CYCLE_MS", &memory.cycle_ms().to_string());
            }
            match args.action {
                LadMove::Settings => {}
                LadMove::Run => {
                    let desk = shop.desk.get().ok_or("INTERNAL: there is no window")?;
                    if !shop.has_program() {
                        return Err("NO_PROGRAM: no program is loaded in the ladder PLC".into());
                    }
                    (desk.start)()?;
                    self.record(
                        who,
                        "START_SIMULATION",
                        &format!("cycle_ms={}", memory.cycle_ms()),
                    );
                }
                LadMove::Stop => {
                    shop.stop_ladder();
                    let detail = format!("scan_count={}", memory.scan_count());
                    self.record(who, "STOP_SIMULATION", &detail);
                }
                LadMove::Reset => {
                    if shop.ladder_runs() || memory.run_state() == PlcRunState::Run {
                        return Err("RUNNING: stop the simulation before a reset".into());
                    }
                    memory.reset_process_image();
                    self.show();
                    self.record(who, "RESET_MEMORY", "process image cleared");
                }
            }
            Ok(())
        };
        let error = work().err().map(|e| told(&e));
        json!({"error": error, "state": memory.run_state(), "cycleMs": memory.cycle_ms()})
    }

    /// The places and words of a request, all of them right or none.
    fn words(&self, values: &BTreeMap<String, Value>) -> Told<Vec<(String, Address, u16)>> {
        if values.len() > MAX_WRITE {
            return Err(format!("BAD_VALUES: at most {MAX_WRITE} values"));
        }
        let places = self.workshop.places(values.keys())?;
        let one = |(name, a): (String, Address)| {
            let value = values.get(&name).unwrap_or(&Value::Null);
            let word = to_word(a.area, value).map_err(|e| format!("BAD_VALUES: {name}: {e}"))?;
            Ok((name, a, word))
        };
        places.into_iter().map(one).collect()
    }

    /// Without a running scan nobody else tells the window that values have changed.
    fn show(&self) {
        if let Some(desk) = self.workshop.desk.get() {
            (desk.show)();
        }
    }

    fn lad_answer(&self, result: Told<Vec<(String, Address)>>) -> Value {
        self.show();
        let (error, places) = match result {
            Ok(places) => (None, places),
            Err(e) => (Some(told(&e)), vec![]),
        };
        json!({"error": error, "values": self.workshop.lad_values(&self.memory, &places)})
    }

    pub(super) fn lad_write(&self, who: &Principal, args: &WriteArgs) -> Value {
        let work = || {
            let all = self.words(&args.values)?;
            if all.is_empty() {
                return Err("BAD_VALUES: give at least one value".into());
            }
            for (name, a, word) in &all {
                put(&self.memory, a, *word).map_err(|e| format!("BAD_VALUES: {name}: {e}"))?;
            }
            let one = |(name, _, word): &(String, Address, u16)| format!("{name}={word}");
            let detail = all.iter().map(one).collect::<Vec<_>>().join(", ");
            self.record(who, "WRITE_VALUES", &detail);
            Ok(all.into_iter().map(|(n, a, _)| (n, a)).collect())
        };
        self.lad_answer(work())
    }

    pub(super) fn lad_force(&self, who: &Principal, args: &ForceArgs) -> Value {
        let work = || {
            let mut held = args.values.clone();
            held.retain(|_, v| !v.is_null());
            let held = self.words(&held)?;
            let gone = args.values.iter().filter(|(_, v)| v.is_null());
            let gone = self.workshop.places(gone.map(|(n, _)| n))?;
            if held.is_empty() && gone.is_empty() && !args.release_all {
                return Err("BAD_VALUES: give values or releaseAll".into());
            }
            if args.release_all {
                let removed = self.memory.release_all_forces();
                self.record(who, "RELEASE_ALL_FORCES", &format!("removed={removed}"));
            }
            for (name, a) in &gone {
                if self.memory.release_force(a.area, a.index, None) {
                    self.record(who, "RELEASE_FORCE", name);
                }
            }
            for (name, a, word) in &held {
                let set = self.memory.set_force(a.area, a.index, None, *word);
                set.map_err(|e| format!("BAD_VALUES: {name}: {e}"))?;
                self.record(who, "SET_FORCE", &format!("{name}={word}"));
            }
            let held = held.into_iter().map(|(n, a, _)| (n, a));
            Ok(gone.into_iter().chain(held).collect())
        };
        self.lad_answer(work())
    }
}
