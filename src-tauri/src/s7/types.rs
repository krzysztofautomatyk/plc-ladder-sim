//! Data types of a Siemens CPU and where their members lie in memory.
//!
//! Everything has the layout of a block with standard access: bits are packed, words
//! begin at even addresses, and numbers are big-endian. So a copy of a structure is a
//! copy of bytes, and an absolute address such as `%DB5.DBW2` finds what it means.

mod elem;
mod system;

pub use elem::*;
pub use system::*;

use crate::tia::mirror::{Item, Member};
use std::collections::HashMap;

pub type TyId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Input,
    Output,
    InOut,
    Static,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub ty: TyId,
    /// Bits from the begin of the structure.
    pub off: u32,
    pub section: Section,
    pub start: String,
    /// Start values of elements of an array: `1`, `2,3` or `2.Member`.
    pub elements: Vec<(String, String)>,
    /// Start values that members of a structure have only here.
    pub inner: Vec<Member>,
}

#[derive(Debug, Clone, Default)]
pub struct Struct {
    pub fields: Vec<Field>,
    pub index: HashMap<String, usize>,
    /// The function block that this is an instance of, in small letters.
    pub fb: Option<String>,
    /// The instruction that this is an instance of, for example `TON`.
    pub system: Option<String>,
}
impl Struct {
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.get(*self.index.get(&name.to_lowercase())?)
    }
}

#[derive(Debug, Clone)]
pub enum Ty {
    El(Elem),
    /// Room for so many characters of one or, if wide, of two bytes.
    Text {
        max: u32,
        wide: bool,
    },
    Struct(Struct),
    /// No bounds are the ones of `Array[*]`, which come with the operand.
    Array {
        dims: Vec<(i64, i64)>,
        of: TyId,
        stride: u32,
    },
    /// `Variant`, `Any` and `Pointer`.
    Pointer,
    Timer,
    Counter,
    Void,
}

#[derive(Debug, Clone)]
pub struct Info {
    pub name: String,
    pub ty: Ty,
    pub bits: u32,
}

/// The source of names: what a project declares.
pub trait Names {
    /// A data type or function block by its name in small letters.
    fn named(&self, name: &str) -> Option<&Item>;
    /// The value of a constant of the project or, first, of the block.
    fn number(&self, name: &str, own: &[Member]) -> Option<i64>;
}

pub struct Types {
    pub list: Vec<Info>,
    by_name: HashMap<String, TyId>,
    /// Types that nobody knows, and where they were met.
    pub unknown: Vec<String>,
    /// Structures that are being built: one inside itself has no end.
    busy: Vec<String>,
}

static NONE: Info = Info {
    name: String::new(),
    ty: Ty::Void,
    bits: 0,
};

/// Puts members one behind the other.
struct Cursor {
    bits: u32,
}
impl Cursor {
    fn even(&mut self) {
        self.bits = self.bits.div_ceil(16) * 16;
    }

    fn put(&mut self, info: &Info) -> u32 {
        match info.bits {
            1 if matches!(info.ty, Ty::El(_)) => {}
            8 if matches!(info.ty, Ty::El(_)) => self.bits = self.bits.div_ceil(8) * 8,
            _ => self.even(),
        }
        let at = self.bits;
        self.bits = self.bits.saturating_add(info.bits);
        at
    }
}

fn unquoted(text: &str) -> &str {
    text.trim().trim_matches('"')
}
impl Types {
    pub fn new() -> Self {
        let mut out = Self {
            list: vec![NONE.clone()],
            by_name: HashMap::new(),
            unknown: Vec::new(),
            busy: Vec::new(),
        };
        out.by_name.insert("void".into(), 0);
        out
    }

    pub fn info(&self, id: TyId) -> &Info {
        self.list.get(id as usize).unwrap_or(&NONE)
    }

    pub fn structure(&self, id: TyId) -> Option<&Struct> {
        match &self.info(id).ty {
            Ty::Struct(s) => Some(s),
            _ => None,
        }
    }

    pub fn elem(&self, elem: Elem) -> TyId {
        let known = self.by_name.get(&elem.name().to_lowercase());
        known.copied().unwrap_or_default()
    }

    fn add(&mut self, name: &str, ty: Ty, bits: u32) -> TyId {
        let id = self.list.len() as TyId;
        self.list.push(Info {
            name: name.into(),
            ty,
            bits,
        });
        id
    }

    fn keep(&mut self, key: &str, name: &str, ty: Ty, bits: u32) -> TyId {
        let id = self.add(name, ty, bits);
        self.by_name.insert(key.into(), id);
        id
    }

    /// Elementary types first, so that [`Types::elem`] finds all of them.
    pub fn prepare(&mut self) {
        use Elem::*;
        for e in [
            Bool, Byte, Word, DWord, LWord, SInt, Int, DInt, LInt, USInt, UInt, UDInt, ULInt, Real,
            LReal, Char, WChar, Time, LTime, S5Time, Date, Tod, LTod, Dt, Ldt,
        ] {
            self.keep(&e.name().to_lowercase(), e.name(), Ty::El(e), e.bits());
        }
        for name in ["Variant", "Any", "Pointer", "Remote"] {
            self.keep(&name.to_lowercase(), name, Ty::Pointer, 80);
        }
        self.keep("timer", "Timer", Ty::Timer, 16);
        self.keep("counter", "Counter", Ty::Counter, 16);
    }

    /// The type that a declaration names. `own` are the constants of the block.
    pub fn parse(&mut self, text: &str, own: &[Member], names: &dyn Names) -> TyId {
        let text = text.trim();
        let key = text.to_lowercase();
        if let Some(id) = self.by_name.get(unquoted(&key)) {
            if !key.starts_with("array") {
                return *id;
            }
        }
        if key.starts_with("array") {
            return self.array(text, own, names);
        }
        if key.starts_with("string") || key.starts_with("wstring") {
            let wide = key.starts_with('w');
            let max = match key.split_once('[') {
                Some((_, n)) => self
                    .bound(n.trim_end_matches(']'), own, names)
                    .unwrap_or(254),
                None => 254,
            };
            let max = max.clamp(0, 16382) as u32;
            let bits = if wide {
                32 + max * 16
            } else {
                (16 + max * 8).div_ceil(16) * 16
            };
            return self.keep(&key, text, Ty::Text { max, wide }, bits);
        }
        if let Some(elem) = Elem::by_name(unquoted(&key)) {
            let id = self.elem(elem);
            self.by_name.insert(key, id);
            return id;
        }
        self.named(unquoted(text), names)
    }

    fn bound(&self, text: &str, own: &[Member], names: &dyn Names) -> Option<i64> {
        let text = text.trim();
        match text.parse() {
            Ok(n) => Some(n),
            Err(_) => names.number(unquoted(text.trim_start_matches('#')), own),
        }
    }

    fn array(&mut self, text: &str, own: &[Member], names: &dyn Names) -> TyId {
        let parts = text
            .split_once('[')
            .and_then(|(_, rest)| rest.split_once(']'));
        let Some((bounds, rest)) = parts else {
            self.unknown.push(text.into());
            return 0;
        };
        let rest = rest.trim();
        let of = rest.get(..2).filter(|o| o.eq_ignore_ascii_case("of"));
        let of = self.parse(of.and(rest.get(2..)).unwrap_or(rest), own, names);
        let mut dims = Vec::new();
        for bound in bounds.split(',').filter(|b| b.trim() != "*") {
            let ends = bound.split_once("..").and_then(|(low, high)| {
                Some((self.bound(low, own, names)?, self.bound(high, own, names)?))
            });
            let Some(ends) = ends.filter(|(low, high)| low <= high) else {
                self.unknown.push(text.into());
                return 0;
            };
            dims.push(ends);
        }
        let inner = self.info(of);
        let stride = match (&inner.ty, inner.bits) {
            (Ty::El(_), 1 | 8) => inner.bits,
            (_, bits) => bits.div_ceil(16) * 16,
        };
        let count = dims
            .iter()
            .try_fold(1u32, |all, (low, high)| {
                all.checked_mul(u32::try_from(high - low + 1).ok()?)
            })
            .and_then(|n| n.checked_mul(stride));
        // A data block has at most 16 MB.
        let Some(bits) = count.filter(|b| *b <= 128 << 20) else {
            self.unknown.push(text.into());
            return 0;
        };
        let bits = if dims.is_empty() {
            0
        } else {
            bits.div_ceil(16) * 16
        };
        self.add(text, Ty::Array { dims, of, stride }, bits)
    }

    pub fn named(&mut self, name: &str, names: &dyn Names) -> TyId {
        let key = name.to_lowercase();
        if let Some(id) = self.by_name.get(&key) {
            return *id;
        }
        if self.busy.contains(&key) || self.busy.len() > 64 {
            self.unknown.push(name.into());
            return 0;
        }
        let item = names.named(&key);
        if let Some(body) = item.and_then(|i| Some((i, i.body.as_ref()?))) {
            let (item, body) = body;
            let constants = body.sections.iter().find(|s| s.name == "Constant");
            let own: Vec<Member> = constants.map(|s| s.members.clone()).unwrap_or_default();
            let mut fields = Vec::new();
            for section in &body.sections {
                let kind = match section.name.as_str() {
                    "Input" => Section::Input,
                    "Output" => Section::Output,
                    "InOut" => Section::InOut,
                    "Static" | "None" | "Base" => Section::Static,
                    _ => continue,
                };
                fields.extend(section.members.iter().map(|m| (kind, m)));
            }
            self.busy.push(key.clone());
            let (mut s, bits) = self.structure_of(&fields, &own, names);
            self.busy.pop();
            if item.class == "FB" {
                s.fb = Some(key.clone());
            }
            return self.keep(&key, &item.name, Ty::Struct(s), bits);
        }
        if let Some(id) = self.system(&key, names) {
            return id;
        }
        self.unknown.push(name.into());
        self.keep(&key, name, Ty::Struct(Struct::default()), 0)
    }

    fn system(&mut self, key: &str, names: &dyn Names) -> Option<TyId> {
        let count;
        let known = SYSTEM
            .iter()
            .find(|(name, ..)| name.eq_ignore_ascii_case(key));
        let (name, instruction, members) = match known {
            Some((name, instruction, members)) => (*name, *instruction, *members),
            None => {
                // `CTU_INT`, `IEC_COUNTER`, `IEC_UDCOUNTER`
                let (kind, of) = match key.split_once('_')? {
                    ("ctu", of) => ("CTU", of),
                    ("ctd", of) => ("CTD", of),
                    ("ctud", of) => ("CTUD", of),
                    ("iec", "counter") => ("CTUD", "int"),
                    ("iec", "scounter") => ("CTUD", "sint"),
                    ("iec", "dcounter") => ("CTUD", "dint"),
                    ("iec", "ucounter") => ("CTUD", "uint"),
                    ("iec", "uscounter") => ("CTUD", "usint"),
                    ("iec", "udcounter") => ("CTUD", "udint"),
                    _ => return None,
                };
                Elem::by_name(of)?;
                count = format!("CU Bool,CD Bool,R Bool,LD Bool,QU Bool,QD Bool,Q Bool,_CU Bool,_CD Bool,PV {of},CV {of}");
                (key, kind, count.as_str())
            }
        };
        let members: Vec<Member> = members
            .split(',')
            .filter_map(|m| m.split_once(' '))
            .map(|(name, ty)| {
                let (ty, start) = ty.split_once('=').unwrap_or((ty, ""));
                Member {
                    name: name.into(),
                    r#type: ty.into(),
                    start: start.into(),
                    ..Member::default()
                }
            })
            .collect();
        let fields: Vec<(Section, &Member)> =
            members.iter().map(|m| (Section::Static, m)).collect();
        let (mut s, bits) = self.structure_of(&fields, &[], names);
        s.system = Some(instruction.to_string()).filter(|i| !i.is_empty());
        Some(self.keep(key, name, Ty::Struct(s), bits))
    }

    pub fn structure_of(
        &mut self,
        members: &[(Section, &Member)],
        own: &[Member],
        names: &dyn Names,
    ) -> (Struct, u32) {
        let mut out = Struct::default();
        let mut at = Cursor { bits: 0 };
        for (section, m) in members {
            let ty = self.member(m, own, names);
            // The operand of a structure in InOut stays where it is; the instance has
            // only a pointer to it.
            let off = match section {
                Section::InOut if !matches!(self.info(ty).ty, Ty::El(_)) => {
                    at.even();
                    let off = at.bits;
                    at.bits += 48;
                    off
                }
                _ => at.put(self.info(ty)),
            };
            out.index.insert(m.name.to_lowercase(), out.fields.len());
            out.fields.push(Field {
                name: m.name.clone(),
                ty,
                off,
                section: *section,
                start: m.start.clone(),
                elements: m.elements.clone(),
                inner: m.members.clone(),
            });
        }
        at.even();
        (out, at.bits)
    }

    /// The type of a member, whose own members can stand in it.
    fn member(&mut self, m: &Member, own: &[Member], names: &dyn Names) -> TyId {
        let kind = m.r#type.trim();
        let lower = kind.to_lowercase();
        let inline = |types: &mut Self| {
            let fields: Vec<(Section, &Member)> =
                m.members.iter().map(|m| (Section::Static, m)).collect();
            let (s, bits) = types.structure_of(&fields, own, names);
            types.add("Struct", Ty::Struct(s), bits)
        };
        if lower == "struct" {
            return inline(self);
        }
        if lower.starts_with("array") && lower.ends_with("of struct") {
            let of = inline(self);
            let head = kind.get(..kind.len() - "Struct".len()).unwrap_or_default();
            let key = format!("\u{1}{of}");
            self.by_name.insert(key.clone(), of);
            return self.array(&format!("{head}\"{key}\""), own, names);
        }
        // A type of the system that only TIA Portal knows is taken as it is written out.
        let bare = unquoted(kind);
        let known = self.by_name.contains_key(&bare.to_lowercase())
            || names.named(&bare.to_lowercase()).is_some()
            || SYSTEM.iter().any(|(n, ..)| n.eq_ignore_ascii_case(bare));
        if !known && !m.members.is_empty() {
            return inline(self);
        }
        self.parse(kind, own, names)
    }
}
