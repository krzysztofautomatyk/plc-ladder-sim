//! Makes a program that can run out of an imported project.

mod address;
mod data;

pub use address::*;

use super::ir::*;
use super::lower::Low;
use super::types::{self, Elem, Names, Section, Ty, TyId, Types};
use super::value::{self, V};
use crate::tia::mirror::{Body, Graph, Item, Member, Mirror, MirrorCpu};
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone)]
pub enum Tag {
    Var {
        ty: TyId,
        area: u32,
        bit: u32,
    },
    /// A constant of the project and its literal.
    Const(String),
    Timer(u32),
    Counter(u32),
}

/// What the project declares, by names in small letters.
pub struct Project<'a> {
    pub items: HashMap<String, &'a Item>,
    pub constants: HashMap<String, String>,
}

impl Names for Project<'_> {
    fn named(&self, name: &str) -> Option<&Item> {
        self.items.get(name).copied()
    }

    fn number(&self, name: &str, own: &[Member]) -> Option<i64> {
        let mine = own.iter().find(|m| m.name.eq_ignore_ascii_case(name));
        let text = match mine {
            Some(m) => &m.start,
            None => self.constants.get(&name.to_lowercase())?,
        };
        Some(value::literal(text)?.0.int())
    }
}

/// All graphs of a block, also those of a sequence.
fn graphs(body: &Body) -> impl Iterator<Item = &Graph> {
    let nets = body.networks.iter();
    let own = nets.filter_map(|n| n.graph.as_ref());
    own.chain(body.sequence.iter().flat_map(|s| {
        let around = s.before.iter().chain(&s.after);
        let steps = s
            .steps
            .iter()
            .flat_map(|s| s.conditions.iter().map(|c| &c.1));
        let ways = s.transitions.iter().filter_map(|t| t.graph.as_ref());
        around
            .filter_map(|n| n.graph.as_ref())
            .chain(steps)
            .chain(ways)
    }))
}

fn unquoted(text: &str) -> Option<String> {
    let inner = text.strip_prefix('"')?.strip_suffix('"')?;
    (!inner.contains('"')).then(|| inner.to_lowercase())
}

pub struct Builder<'a> {
    pub project: Project<'a>,
    pub program: Program,
    templates: HashMap<TyId, Vec<u8>>,
    pub notes: BTreeSet<Note>,
    /// Blocks with standard access hand their outputs over by reference.
    pub standard: Vec<bool>,
    devices: &'a serde_json::Value,
    /// Members of data blocks without contents, as the program names them.
    met: HashMap<String, BTreeSet<String>>,
}
impl<'a> Builder<'a> {
    pub fn note(&mut self, kind: &str, text: impl Into<String>, item: usize, network: u32) {
        // A thousand unknown names say no more than some hundreds.
        if self.notes.len() < 2000 {
            self.notes.insert(Note {
                kind: kind.into(),
                text: text.into(),
                item,
                network,
            });
        }
    }

    /// The number of a module that a constant of the hardware names, such as
    /// `Station~Head~Free_telegram`. TIA Portal gives out numbers of its own; here they
    /// only have to lead to the addresses.
    pub fn module(&mut self, name: &str) -> Option<i64> {
        if let Some(i) = self.program.modules.iter().position(|m| m.name == name) {
            return Some(FIRST_MODULE + i as i64);
        }
        let module = module(self.devices, name)?;
        self.program.modules.push(module);
        Some(FIRST_MODULE + self.program.modules.len() as i64 - 1)
    }

    pub fn parse(&mut self, text: &str, own: &[Member]) -> TyId {
        self.program.types.parse(text, own, &self.project)
    }

    pub fn named(&mut self, name: &str) -> TyId {
        self.program.types.named(name, &self.project)
    }

    // -----------------------------------------------------------------------
    // Start values
    // -----------------------------------------------------------------------

    /// The bytes of a variable that nobody has written yet.
    pub fn template(&mut self, ty: TyId) -> Vec<u8> {
        if let Some(known) = self.templates.get(&ty) {
            return known.clone();
        }
        let info = self.program.types.info(ty).clone();
        let mut out = vec![0; (info.bits as usize).div_ceil(8)];
        match &info.ty {
            Ty::Text { max, wide } => {
                value::store_text(&mut out, 0, *max, *wide, "");
            }
            Ty::Array { dims, of, stride } if !dims.is_empty() && *stride >= 8 => {
                let one = self.template(*of);
                if one.iter().any(|b| *b != 0) {
                    for cell in out.chunks_mut((*stride / 8) as usize) {
                        let n = cell.len().min(one.len());
                        if let (Some(to), Some(from)) = (cell.get_mut(..n), one.get(..n)) {
                            to.copy_from_slice(from);
                        }
                    }
                }
            }
            Ty::Struct(s) => {
                for f in &s.fields {
                    let pointer = f.section == Section::InOut
                        && !matches!(self.program.types.info(f.ty).ty, Ty::El(_));
                    if pointer {
                        continue;
                    }
                    let one = self.template(f.ty);
                    if one.iter().any(|b| *b != 0) {
                        paste(&mut out, f.off, &one);
                    }
                    self.start(&mut out, f.off, f.ty, &f.start, &f.elements, &f.inner);
                }
            }
            _ => {}
        }
        self.templates.insert(ty, out.clone());
        out
    }

    /// Writes the start values of one member.
    fn start(
        &mut self,
        bytes: &mut [u8],
        bit: u32,
        ty: TyId,
        start: &str,
        elements: &[(String, String)],
        inner: &[Member],
    ) {
        if !start.is_empty() {
            self.literal(bytes, bit, ty, start);
        }
        for (path, text) in elements {
            // `1`, `0,2` or `3.Member`
            let (index, rest) = path.split_once('.').unwrap_or((path, ""));
            let found = self.cell(ty, index).and_then(|(off, of)| match rest {
                "" => Some((off, of)),
                rest => self.inside(of, rest).map(|(more, ty)| (off + more, ty)),
            });
            if let Some((off, of)) = found {
                self.literal(bytes, bit + off, of, text);
            }
        }
        if !inner.is_empty() {
            self.starts(bytes, bit, ty, inner);
        }
    }

    fn starts(&mut self, bytes: &mut [u8], bit: u32, ty: TyId, members: &[Member]) {
        for m in members {
            let field = self
                .program
                .types
                .structure(ty)
                .and_then(|s| s.field(&m.name))
                .cloned();
            if let Some(f) = field {
                self.start(bytes, bit + f.off, f.ty, &m.start, &m.elements, &m.members);
            }
        }
    }

    fn cell(&self, ty: TyId, index: &str) -> Option<(u32, TyId)> {
        let Ty::Array { dims, of, stride } = &self.program.types.info(ty).ty else {
            return None;
        };
        let mut at = 0i64;
        let mut given = index.split(',');
        for (low, high) in dims {
            let n: i64 = given.next()?.trim().parse().ok()?;
            if n < *low || n > *high {
                return None;
            }
            at = at * (high - low + 1) + n - low;
        }
        Some((u32::try_from(at).ok()?.checked_mul(*stride)?, *of))
    }

    fn inside(&self, ty: TyId, path: &str) -> Option<(u32, TyId)> {
        let mut at = (0, ty);
        for name in path.split('.') {
            let f = self
                .program
                .types
                .structure(at.1)?
                .field(name.trim_matches('"'))?;
            at = (at.0 + f.off, f.ty);
        }
        Some(at)
    }

    fn literal(&mut self, bytes: &mut [u8], bit: u32, ty: TyId, text: &str) {
        let known = self
            .project
            .constants
            .get(&text.trim_matches(['"', '#']).to_lowercase());
        let text = known.cloned().unwrap_or_else(|| text.to_string());
        let Some((v, kind)) = value::literal(&text) else {
            return;
        };
        match &self.program.types.info(ty).ty {
            Ty::El(e) => {
                let v = match (v, e) {
                    (V::I(i), Elem::Real | Elem::LReal) if kind == value::Kind::Int => {
                        V::F(i as f64)
                    }
                    (V::S(s), Elem::Char | Elem::WChar) => {
                        V::I(s.chars().next().map_or(0, |c| c as i64))
                    }
                    (v, _) => v,
                };
                value::store(bytes, bit, *e, &v);
            }
            Ty::Text { max, wide } => {
                value::store_text(bytes, bit, *max, *wide, &v.text());
            }
            _ => {}
        }
    }
}

/// The time of a cyclic interrupt that nobody has told: the preset one of an S7-1500.
const PERIOD: i64 = 100;

fn module(devices: &serde_json::Value, name: &str) -> Option<Module> {
    fn walk<'v>(v: &'v serde_json::Value, out: &mut Vec<&'v serde_json::Value>) {
        out.push(v);
        let inner = v.get("items").and_then(|i| i.as_array());
        inner.into_iter().flatten().for_each(|v| walk(v, out));
    }
    let text = |v: &serde_json::Value| {
        v.get("name")
            .and_then(|n| n.as_str())
            .unwrap_or("")
            .to_string()
    };
    let parts: Vec<&str> = name.split('~').collect();
    let (first, last) = (parts.first()?, parts.last()?);
    if parts.len() < 2 {
        return None;
    }
    let mut own = Vec::new();
    for device in devices.as_array()? {
        let mut all = Vec::new();
        walk(device, &mut all);
        if all.iter().any(|v| text(v).eq_ignore_ascii_case(first)) {
            own.extend(all);
        }
    }
    /// Direction, first byte and bytes.
    type Range = (bool, u32, u32);
    let ranges = |v: &serde_json::Value| -> Vec<Range> {
        let all = v.get("addresses").and_then(|a| a.as_array());
        let one = |a: &serde_json::Value| {
            let input = match a.get("io")?.as_str()? {
                "Input" => true,
                "Output" => false,
                _ => return None,
            };
            let start = u32::try_from(a.get("start")?.as_i64()?).ok()?;
            Some((
                input,
                start,
                u32::try_from(a.get("bits")?.as_i64()?).ok()?.div_ceil(8),
            ))
        };
        all.into_iter().flatten().filter_map(one).collect()
    };
    let named = own
        .iter()
        .find(|v| text(v).eq_ignore_ascii_case(last) && !ranges(v).is_empty());
    // `JX180_IQ4900` tells where it begins.
    let digits: String = last
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect();
    let start: Option<u32> = digits.chars().rev().collect::<String>().parse().ok();
    let at = own
        .iter()
        .find(|v| start.is_some_and(|s| ranges(v).iter().any(|r| r.1 == s)));
    let any = own.iter().find(|v| !ranges(v).is_empty());
    let mut found = ranges(named.or(at).or(any)?);
    if named.is_none() && at.is_none() && found.len() > 2 {
        // A drive has two telegrams at one place: that for safety is the shorter one.
        let safe = last.to_lowercase().contains("safe");
        let sizes = found.iter().map(|r| r.2);
        let size = if safe { sizes.min() } else { sizes.max() }?;
        found.retain(|r| r.2 == size);
    }
    let pick = |input: bool| {
        found
            .iter()
            .find(|r| r.0 == input)
            .map_or((0, 0), |r| (r.1, r.2))
    };
    Some(Module {
        name: name.into(),
        inputs: pick(true),
        outputs: pick(false),
    })
}

/// Parameters of the CPU by their names in TIA Portal.
fn parameters(mirror: &Mirror, cpu: &str) -> HashMap<String, String> {
    fn look(v: &serde_json::Value, name: &str, out: &mut HashMap<String, String>) {
        let params = v.get("params").and_then(|p| p.as_object());
        let own = params.filter(|p| {
            p.contains_key("CycleMaximumCycleTime") || p.contains_key("ClockMemoryByte")
        });
        if let Some(params) = own {
            let mine = v.get("name").and_then(|n| n.as_str()) == Some(name);
            if mine || out.is_empty() {
                out.extend(
                    params
                        .iter()
                        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))),
                );
            }
        }
        let all = v
            .as_array()
            .or_else(|| v.get("items").and_then(|i| i.as_array()));
        all.into_iter().flatten().for_each(|v| look(v, name, out));
    }
    let mut out = HashMap::new();
    look(&mirror.devices, cpu, &mut out);
    out
}

pub fn build(mirror: &Mirror, cpu: &MirrorCpu) -> Program {
    build_after(mirror, cpu, vec![])
}

/// The same for a program that takes the place of another one. The modules keep the numbers
/// that they had there, because these can stand in the variables.
pub fn build_after(mirror: &Mirror, cpu: &MirrorCpu, modules: Vec<Module>) -> Program {
    let mut project = Project {
        items: HashMap::new(),
        constants: HashMap::new(),
    };
    for item in &cpu.items {
        let key = item.name.to_lowercase();
        if item.kind == "type" || item.class == "FB" && item.body.is_some() {
            project.items.insert(key, item);
        }
        for t in item
            .body
            .iter()
            .flat_map(|b| &b.tags)
            .filter(|t| t.constant)
        {
            project
                .constants
                .insert(t.name.to_lowercase(), t.address.clone());
        }
    }
    let settings = parameters(mirror, &cpu.name);
    let number = |key: &str| settings.get(key).and_then(|v| v.parse::<i64>().ok());
    let byte = |key: &str| {
        let on = settings
            .get(key)
            .is_some_and(|v| v.eq_ignore_ascii_case("true"));
        number(&format!("{key}Address"))
            .filter(|_| on)
            .and_then(|n| u32::try_from(n).ok())
    };
    let mut types = Types::new();
    types.prepare();
    let program = Program {
        cpu: cpu.name.clone(),
        types,
        codes: vec![],
        blocks: vec![],
        db_names: HashMap::new(),
        db_numbers: HashMap::new(),
        code_names: HashMap::new(),
        tags: HashMap::new(),
        startup: vec![],
        main: vec![],
        cyclic: vec![],
        modules,
        error_ob: None,
        time_ob: None,
        small: cpu.order.replace(' ', "").starts_with("6ES721"),
        clock_byte: byte("ClockMemoryByte"),
        system_byte: byte("SystemMemoryByte"),
        notes: vec![],
    };
    let mut b = Builder {
        project,
        program,
        templates: HashMap::new(),
        notes: BTreeSet::new(),
        standard: vec![],
        devices: &mirror.devices,
        met: HashMap::new(),
    };

    // Instances of instructions stand in data blocks that TIA Portal keeps to itself.
    let empty: Vec<&Item> = cpu
        .items
        .iter()
        .filter(|i| i.class.ends_with("DB") && i.body.is_none())
        .collect();
    let hidden: BTreeSet<String> = empty.iter().map(|i| i.name.to_lowercase()).collect();
    let mut kinds: HashMap<String, String> = HashMap::new();
    for body in cpu.items.iter().filter_map(|i| i.body.as_ref()) {
        for part in graphs(body).flat_map(|g| &g.parts) {
            if let Some(name) = unquoted(&part.instance).filter(|n| hidden.contains(n)) {
                let kind = part.choices.iter().find(|(k, _)| k.ends_with("_type"));
                let kind = kind.map_or("", |(_, v)| v.as_str());
                let ty = match part.call.is_empty() {
                    true => types::instance_type(&part.name, kind),
                    false => part.name.clone(),
                };
                kinds.insert(name, ty);
            }
            let operands = part.reads.values().chain(part.writes.values().flatten());
            for text in operands {
                b.meet(text, &hidden);
            }
        }
        for text in body.networks.iter().filter_map(|n| n.text.as_ref()) {
            for (at, _) in text.match_indices('"') {
                b.meet(text.get(at..).unwrap_or_default(), &hidden);
            }
        }
    }

    b.tags(cpu);
    for item in cpu.items.iter().filter(|i| i.class.ends_with("DB")) {
        b.data(item, &kinds);
    }
    let codes: Vec<&Item> = cpu
        .items
        .iter()
        .filter(|i| i.kind == "block" && ["OB", "FB", "FC"].contains(&i.class.as_str()))
        .collect();
    for item in &codes {
        b.declare(item);
    }
    for (index, item) in codes.iter().enumerate() {
        match &item.body {
            Some(body) => Low::new(&mut b, index, item, body).block(body),
            None => b.note("code", &item.name, item.id, 0),
        }
    }
    b.restore(mirror);
    let slim: Vec<(Vec<S>, u32)> = b
        .program
        .codes
        .iter()
        .map(|c| super::lean::body(c, &b.program.types))
        .collect();
    for (code, (_, frame)) in b.program.codes.iter_mut().zip(&slim) {
        code.frame = *frame;
        code.texts = code.kinds.iter().any(Option::is_none);
    }
    let mem = super::exec::memory(&b.program);
    let fast: Vec<_> = slim
        .iter()
        .map(|(body, frame)| super::fast::make(&b.program, &mem, body, *frame))
        .collect();
    for (code, fast) in b.program.codes.iter_mut().zip(fast) {
        code.fast = fast;
    }

    let mut order: Vec<(u32, u32, String)> = Vec::new();
    for (index, item) in codes.iter().enumerate().filter(|(_, i)| i.class == "OB") {
        let facts = item.body.as_ref().map(|b| &b.facts);
        let kind = facts
            .and_then(|f| f.get("SecondaryType"))
            .cloned()
            .unwrap_or_default();
        // The one around the safety program is not handed out, but runs in a cycle.
        let safe = item.body.is_none() && item.name.to_uppercase().starts_with("FOB");
        let kind = if safe { "CyclicInterrupt".into() } else { kind };
        order.push((item.number, index as u32, kind));
    }
    order.sort();
    for (number, code, kind) in order {
        match (kind.as_str(), number) {
            ("Startup", _) | ("", 100) => b.program.startup.push(code),
            ("ProgramCycle", _) | ("", 1) => b.program.main.push(code),
            ("CyclicInterrupt", _) | ("", 30..=38) => {
                let body = codes.get(code as usize).and_then(|i| i.body.as_ref());
                let time = |key: &str| body.and_then(|b| b.facts.get(key)?.parse::<i64>().ok());
                let offset = time("PhaseOffset").or_else(|| time("PhaseShift"));
                b.program.cyclic.push(Cyclic {
                    code,
                    period_ms: time("CyclicTime").map_or(PERIOD, |us| (us / 1000).max(1)),
                    offset_ms: offset.map_or(0, |us| (us / 1000).max(0)),
                });
            }
            ("ProgrammingError", _) => b.program.error_ob = Some(code),
            (_, 80) => b.program.time_ob = Some(code),
            (event, number) => {
                let block = codes.get(code as usize).map_or(0, |i| i.id);
                let event = if event.is_empty() { "?" } else { event };
                b.note("event", format!("OB{number} ({event})"), block, 0);
            }
        }
    }
    for name in std::mem::take(&mut b.program.types.unknown) {
        b.note("type", name, 0, 0);
    }
    b.program.notes = b.notes.into_iter().collect();
    b.program
}
impl Builder<'_> {
    /// Keeps `"block".member` of an operand if nobody knows the block.
    fn meet(&mut self, text: &str, hidden: &BTreeSet<String>) {
        let mut parts = text.splitn(3, '"');
        let (Some(""), Some(block), Some(rest)) = (parts.next(), parts.next(), parts.next()) else {
            return;
        };
        let key = block.to_lowercase();
        let Some(rest) = rest.strip_prefix('.').filter(|_| hidden.contains(&key)) else {
            return;
        };
        let member = match rest.strip_prefix('"') {
            Some(rest) => rest.split('"').next().unwrap_or_default(),
            None => {
                let end = rest.find(|c: char| !c.is_alphanumeric() && c != '_');
                rest.get(..end.unwrap_or(rest.len())).unwrap_or_default()
            }
        };
        if !member.is_empty() {
            self.met.entry(key).or_default().insert(member.into());
        }
    }
}
