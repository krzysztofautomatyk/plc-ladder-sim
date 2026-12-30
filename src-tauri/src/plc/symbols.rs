//! =============================================================================
//! PLC Symbol / Tag table (TIA Portal style PLC tags).
//! Defines named bits and registers for ladder addressing and Modbus export.
//! =============================================================================

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use super::compiler::MemArea;

/// Longest list of tags in an audit detail; the rest is only counted.
const LISTED_TAGS: usize = 10;

/// Longest tag name in an audit detail, in characters.
const NAME_CHARS: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataType {
    Bool,
    Word,
    Int,
    /// Two registers, the upper word in the first one.
    DInt,
    UInt,
    /// Two registers, as `DInt`.
    Real,
}

impl DataType {
    pub fn is_double(self) -> bool {
        matches!(self, Self::DInt | Self::Real)
    }
}

/// What a project for Siemens says of a tag or a member of a data block besides its
/// type. The simulator keeps it for TIA Portal and does not act on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SiemensTag {
    /// Keeps its value over a loss of power.
    pub retain: bool,
    /// Accessible, writable and visible for HMI, OPC UA and the web API.
    pub accessible: bool,
    pub writable: bool,
    pub visible: bool,
    pub setpoint: bool,
    /// Tag table; empty for the default one.
    pub table: String,
}

impl Default for SiemensTag {
    fn default() -> Self {
        Self {
            retain: false,
            accessible: true,
            writable: true,
            visible: true,
            setpoint: false,
            table: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlcSymbol {
    pub id: String,
    /// Tag name e.g. "Start_PB", "Motor_Run"
    pub name: String,
    pub area: MemArea,
    pub index: u16,
    pub data_type: DataType,
    #[serde(default)]
    pub comment: String,
    /// Absolute address display e.g. I0 / Q0 / R10 / M5 (UI helper)
    #[serde(default)]
    pub address_display: String,
    /// Left out in a project for the PLC Sim, and where all is as usual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub siemens: Option<SiemensTag>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolTableSnapshot {
    pub symbols: Vec<PlcSymbol>,
}

pub struct SymbolTable {
    symbols: RwLock<Vec<PlcSymbol>>,
}

impl SymbolTable {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            symbols: RwLock::new(default_symbols()),
        })
    }

    pub fn list(&self) -> Vec<PlcSymbol> {
        self.symbols.read().clone()
    }

    /// Looks at the table without copying it.
    pub fn inspect<T>(&self, look: impl FnOnce(&[PlcSymbol]) -> T) -> T {
        look(&self.symbols.read())
    }

    /// Puts in a whole table and gives back the one it replaced, under one
    /// lock, so that two saves at once cannot describe the same change.
    pub fn replace(&self, symbols: Vec<PlcSymbol>) -> Vec<PlcSymbol> {
        std::mem::replace(&mut *self.symbols.write(), symbols)
    }

    pub fn upsert(&self, symbol: PlcSymbol) {
        let mut list = self.symbols.write();
        match list
            .iter_mut()
            .find(|s| s.id == symbol.id || s.name == symbol.name)
        {
            Some(old) => *old = symbol,
            None => list.push(symbol),
        }
    }

    /// Removes the tags with this id and gives them back; none for an id that
    /// is not in the table.
    pub fn remove(&self, id: &str) -> Vec<PlcSymbol> {
        let mut list = self.symbols.write();
        let (removed, kept) = std::mem::take(&mut *list)
            .into_iter()
            .partition(|s| s.id == id);
        *list = kept;
        removed
    }

    pub fn snapshot(&self) -> SymbolTableSnapshot {
        SymbolTableSnapshot {
            symbols: self.list(),
        }
    }
}

/// Absolute address as text, for example `Q0` or `MR12`.
pub fn address_text(area: MemArea, index: u16) -> String {
    let prefix = match area {
        MemArea::Discrete => "I",
        MemArea::Coil => "Q",
        MemArea::Holding => "R",
        MemArea::InputReg => "IW",
        MemArea::MemoryBit => "M",
        MemArea::MemoryWord => "MR",
        MemArea::Constant => "",
    };
    format!("{prefix}{index}")
}

/// A tag in an audit detail: its name, a space and its address. The address is
/// last because a name may hold spaces.
pub fn describe_tag(tag: &PlcSymbol) -> String {
    let mut chars = tag.name.chars();
    let mut name: String = chars.by_ref().take(NAME_CHARS).collect();
    if chars.next().is_some() {
        name.push_str("...");
    }
    format!("{name} {}", address_text(tag.area, tag.index))
}

/// The first `LISTED_TAGS` items and then how many were left out.
fn limited_list<T>(items: &[T], text: impl Fn(&T) -> String) -> String {
    let mut parts: Vec<String> = items.iter().take(LISTED_TAGS).map(text).collect();
    let left_out = items.len().saturating_sub(LISTED_TAGS);
    if left_out > 0 {
        parts.push(format!("+{left_out} more"));
    }
    parts.join(", ")
}

/// Several tags in an audit detail.
pub fn describe_tags(tags: &[PlcSymbol]) -> String {
    limited_list(tags, describe_tag)
}

/// What a save of the whole table changes. Tags are paired by `id`, so that a
/// rename is one change; an `id` that repeats is paired in order.
/// `address_display` is not compared: it follows from the area and the number.
pub fn describe_changes(old: &[PlcSymbol], new: &[PlcSymbol]) -> String {
    let mut waiting: HashMap<&str, VecDeque<&PlcSymbol>> = HashMap::new();
    for tag in old {
        waiting.entry(&tag.id).or_default().push_back(tag);
    }
    let mut paired: HashMap<&str, usize> = HashMap::new();
    let mut added = Vec::new();
    let mut changed = Vec::new();
    for tag in new {
        let Some(before) = waiting
            .get_mut(tag.id.as_str())
            .and_then(VecDeque::pop_front)
        else {
            added.push(tag);
            continue;
        };
        let count = paired.entry(&tag.id).or_default();
        *count = count.saturating_add(1);
        let moved = before.name != tag.name || before.area != tag.area || before.index != tag.index;
        if moved || before.data_type != tag.data_type || before.comment != tag.comment {
            changed.push((before, tag, moved));
        }
    }
    // Pairs were taken from the front of each `id`, so the first ones of the
    // old table are those that stayed.
    let mut removed = Vec::new();
    for tag in old {
        match paired.get_mut(tag.id.as_str()) {
            Some(left) if *left > 0 => *left -= 1,
            _ => removed.push(tag),
        }
    }

    let count = new.len();
    if added.is_empty() && removed.is_empty() && changed.is_empty() {
        return format!("count={count} no changes");
    }
    let section = |label: &str, total: usize, list: String| {
        if total == 0 {
            format!("{label}=0")
        } else {
            format!("{label}={total} [{list}]")
        }
    };
    let added = section(
        "added",
        added.len(),
        limited_list(&added, |tag| describe_tag(tag)),
    );
    let removed = section(
        "removed",
        removed.len(),
        limited_list(&removed, |tag| describe_tag(tag)),
    );
    let changed = section(
        "changed",
        changed.len(),
        limited_list(&changed, |(before, after, moved)| {
            if *moved {
                format!("{} -> {}", describe_tag(before), describe_tag(after))
            } else {
                describe_tag(after)
            }
        }),
    );
    format!("count={count} {added} {removed} {changed}")
}

fn default_symbols() -> Vec<PlcSymbol> {
    vec![
        sym(
            "s_i0",
            "Start_PB",
            MemArea::Discrete,
            0,
            DataType::Bool,
            "Start pushbutton",
        ),
        sym(
            "s_i1",
            "Stop_PB",
            MemArea::Discrete,
            1,
            DataType::Bool,
            "Stop pushbutton (NC logic)",
        ),
        sym(
            "s_i2",
            "Count_Pulse",
            MemArea::Discrete,
            2,
            DataType::Bool,
            "Counter pulse",
        ),
        sym(
            "s_i3",
            "Count_Reset",
            MemArea::Discrete,
            3,
            DataType::Bool,
            "Counter reset",
        ),
        sym(
            "s_q0",
            "Motor_Run",
            MemArea::Coil,
            0,
            DataType::Bool,
            "Motor run output",
        ),
        sym(
            "s_q1",
            "Delay_Done",
            MemArea::Coil,
            1,
            DataType::Bool,
            "TON done",
        ),
        sym(
            "s_q2",
            "Count_Done",
            MemArea::Coil,
            2,
            DataType::Bool,
            "CTU done",
        ),
        sym(
            "s_q3",
            "Cmp_Ok",
            MemArea::Coil,
            3,
            DataType::Bool,
            "Compare result",
        ),
        sym(
            "s_r2048",
            "Timer_ET",
            MemArea::Holding,
            2048, // TIMER_HR_BASE + T0*2
            DataType::Word,
            "Timer T0 elapsed (ms) — engine bank R2048+",
        ),
        sym(
            "s_r40",
            "Setpoint",
            MemArea::Holding,
            40,
            DataType::Word,
            "Compare A",
        ),
        sym(
            "s_r41",
            "Actual",
            MemArea::Holding,
            41,
            DataType::Word,
            "Compare B",
        ),
        sym(
            "s_r42",
            "Result",
            MemArea::Holding,
            42,
            DataType::Word,
            "MOVE destination",
        ),
    ]
}

fn sym(
    id: &str,
    name: &str,
    area: MemArea,
    index: u16,
    data_type: DataType,
    comment: &str,
) -> PlcSymbol {
    PlcSymbol {
        id: id.into(),
        name: name.into(),
        area,
        index,
        data_type,
        comment: comment.into(),
        address_display: address_text(area, index),
        siemens: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_populated() {
        let t = SymbolTable::new();
        assert!(!t.list().is_empty());
        assert_eq!(t.snapshot().symbols.len(), t.list().len());
    }

    #[test]
    fn upsert_updates_in_place_by_id_then_by_name() {
        let t = SymbolTable::new();
        t.replace(vec![]);
        assert!(t.list().is_empty());

        let s = sym("s1", "Motor", MemArea::Coil, 0, DataType::Bool, "");
        t.upsert(s.clone());
        assert_eq!(t.list().len(), 1);

        // Same id → replace in place.
        let mut renamed = s.clone();
        renamed.name = "Motor_Run".into();
        t.upsert(renamed);
        assert_eq!(t.list().len(), 1);
        assert_eq!(t.list()[0].name, "Motor_Run");

        // Different id but matching name → still replaces (name is unique key too).
        let by_name = sym("s2", "Motor_Run", MemArea::Coil, 7, DataType::Bool, "");
        t.upsert(by_name);
        assert_eq!(t.list().len(), 1);
        assert_eq!(t.list()[0].index, 7);
    }

    #[test]
    fn remove_gives_back_what_it_deleted() {
        let t = SymbolTable::new();
        t.replace(vec![
            tag("s1", "Tag", MemArea::Holding, 3),
            tag("s2", "Other", MemArea::Coil, 1),
        ]);
        let names = |tags: Vec<PlcSymbol>| tags.into_iter().map(|t| t.name).collect::<Vec<_>>();

        assert_eq!(names(t.remove("s1")), ["Tag"]);
        assert_eq!(names(t.list()), ["Other"]);
        assert!(t.remove("missing").is_empty());
        assert_eq!(names(t.list()), ["Other"]);
    }

    fn tag(id: &str, name: &str, area: MemArea, index: u16) -> PlcSymbol {
        sym(id, name, area, index, DataType::Bool, "")
    }

    /// `count` tags `T0`, `T1`, ... on the inputs with the same numbers.
    fn numbered(count: u16) -> Vec<PlcSymbol> {
        (0..count)
            .map(|i| tag(&format!("t{i}"), &format!("T{i}"), MemArea::Discrete, i))
            .collect()
    }

    #[test]
    fn save_without_changes_says_so() {
        let old = default_symbols();
        let mut reordered = old.clone();
        reordered.reverse();
        // Derived from the area and the number, so not a change of the tag.
        let mut redisplayed = old.clone();
        for tag in &mut redisplayed {
            tag.address_display = "?".into();
        }

        for (label, new) in [
            ("the same table", old.clone()),
            ("another order", reordered),
            ("another address_display", redisplayed),
        ] {
            assert_eq!(
                describe_changes(&old, &new),
                "count=12 no changes",
                "{label}"
            );
        }
    }

    #[test]
    fn added_removed_and_changed_tags_are_listed() {
        let mut added = default_symbols();
        added.push(tag("n1", "New_Tag", MemArea::Discrete, 0));
        assert_eq!(
            describe_changes(&default_symbols(), &added),
            "count=13 added=1 [New_Tag I0] removed=0 changed=0"
        );

        let motor = tag("m", "Motor_Run", MemArea::Coil, 0);
        let edited = |change: &dyn Fn(&mut PlcSymbol)| {
            let mut after = motor.clone();
            change(&mut after);
            describe_changes(std::slice::from_ref(&motor), &[after])
        };
        let changed = |list: &str| format!("count=1 added=0 removed=0 changed=1 [{list}]");
        assert_eq!(
            edited(&|t| t.name = "Pump".into()),
            changed("Motor_Run Q0 -> Pump Q0")
        );
        assert_eq!(
            edited(&|t| t.index = 7),
            changed("Motor_Run Q0 -> Motor_Run Q7")
        );
        assert_eq!(
            edited(&|t| t.area = MemArea::MemoryBit),
            changed("Motor_Run Q0 -> Motor_Run M0")
        );
        assert_eq!(
            edited(&|t| t.data_type = DataType::Word),
            changed("Motor_Run Q0")
        );
        assert_eq!(
            edited(&|t| t.comment = "pump".into()),
            changed("Motor_Run Q0")
        );

        // Added in the order of the new table, removed in that of the old one.
        let old = [
            tag("a", "First", MemArea::Holding, 1),
            motor.clone(),
            tag("b", "Second", MemArea::InputReg, 2),
        ];
        let new = [
            tag("y", "Why", MemArea::MemoryWord, 3),
            motor,
            tag("x", "Ex", MemArea::MemoryBit, 4),
        ];
        assert_eq!(
            describe_changes(&old, &new),
            "count=3 added=2 [Why MR3, Ex M4] removed=2 [First R1, Second IW2] changed=0"
        );
    }

    #[test]
    fn long_lists_are_cut_with_the_number_left_out() {
        let ten = "T0 I0, T1 I1, T2 I2, T3 I3, T4 I4, T5 I5, T6 I6, T7 I7, T8 I8, T9 I9";

        assert_eq!(
            describe_changes(&[], &numbered(41)),
            format!("count=41 added=41 [{ten}, +31 more] removed=0 changed=0")
        );
        assert_eq!(
            describe_changes(&[], &numbered(10)),
            format!("count=10 added=10 [{ten}] removed=0 changed=0")
        );
        assert_eq!(
            describe_changes(&numbered(12), &[]),
            format!("count=0 added=0 removed=12 [{ten}, +2 more] changed=0")
        );
        let mut commented = numbered(11);
        for tag in &mut commented {
            tag.comment = "new".into();
        }
        assert_eq!(
            describe_changes(&numbered(11), &commented),
            format!("count=11 added=0 removed=0 changed=11 [{ten}, +1 more]")
        );
    }

    #[test]
    fn repeated_ids_are_paired_in_order() {
        let twice = [
            tag("dup", "A", MemArea::Coil, 0),
            tag("dup", "B", MemArea::Coil, 1),
        ];

        assert_eq!(describe_changes(&twice, &twice), "count=2 no changes");
        assert_eq!(
            describe_changes(&twice, &twice[..1]),
            "count=1 added=0 removed=1 [B Q1] changed=0"
        );
        assert_eq!(
            describe_changes(&twice[..1], &twice),
            "count=2 added=1 [B Q1] removed=0 changed=0"
        );
    }

    #[test]
    fn long_names_are_cut_by_characters() {
        // Two bytes each, so that a cut by bytes would show.
        let longer = tag("l", &"ż".repeat(41), MemArea::Coil, 0);
        let longest_kept = tag("k", &"ż".repeat(40), MemArea::Coil, 0);

        assert_eq!(describe_tag(&longer), format!("{}... Q0", "ż".repeat(40)));
        assert_eq!(
            describe_tag(&longest_kept),
            format!("{} Q0", "ż".repeat(40))
        );
    }
}
