//! The program as the editor and the files have it.

use super::*;

/// Compare operators (power rail TRUE when relation holds).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CmpOp {
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
}

/// Single ladder element in the visual / AST representation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LadderElement {
    ContactNo {
        id: String,
        address: Address,
    },
    ContactNc {
        id: String,
        address: Address,
    },
    /// Rising edge (positive transition / P) — TRUE one scan on 0→1
    ContactRising {
        id: String,
        address: Address,
    },
    /// Falling edge (negative transition / N) — TRUE one scan on 1→0
    ContactFalling {
        id: String,
        address: Address,
    },
    Coil {
        id: String,
        address: Address,
    },
    CoilNegated {
        id: String,
        address: Address,
    },
    /// SET / latch — when power TRUE, bit stays 1 until RESET
    CoilSet {
        id: String,
        address: Address,
    },
    /// RESET / unlatch — when power TRUE, bit clears to 0
    CoilReset {
        id: String,
        address: Address,
    },
    Ton {
        id: String,
        preset_ms: u32,
        timer_index: u16,
        done_address: Option<Address>,
    },
    Tof {
        id: String,
        preset_ms: u32,
        timer_index: u16,
        done_address: Option<Address>,
    },
    /// Retentive on-delay: ET holds when IN false; reset clears
    Rto {
        id: String,
        preset_ms: u32,
        timer_index: u16,
        done_address: Option<Address>,
        reset_address: Option<Address>,
    },
    Ctu {
        id: String,
        preset: u16,
        counter_index: u16,
        done_address: Option<Address>,
        reset_address: Option<Address>,
    },
    /// Count-down: CV starts at preset, decrements on rising edge of CU
    Ctd {
        id: String,
        preset: u16,
        counter_index: u16,
        done_address: Option<Address>,
        /// Load / reset to preset
        load_address: Option<Address>,
    },
    Math {
        id: String,
        op: MathOp,
        a: Address,
        b: Address,
        dest: Address,
        /// Left out for the plain word, so that old files and their hashes stay.
        #[serde(default, skip_serializing_if = "NumType::is_word")]
        data_type: NumType,
    },
    /// dest := source (word move)
    Move {
        id: String,
        source: Address,
        dest: Address,
        #[serde(default, skip_serializing_if = "NumType::is_word")]
        data_type: NumType,
    },
    /// Compare a OP b → power rail AND
    Compare {
        id: String,
        op: CmpOp,
        a: Address,
        b: Address,
        #[serde(default, skip_serializing_if = "NumType::is_word")]
        data_type: NumType,
    },
    /// dest := source as a number of another type
    Convert {
        id: String,
        from: NumType,
        to: NumType,
        source: Address,
        dest: Address,
    },
    /// Pulse: a rising edge gives Q for the preset time, whatever IN does then
    Tp {
        id: String,
        preset_ms: u32,
        timer_index: u16,
        done_address: Option<Address>,
    },
    /// Count up with the power, down with `down_address`; Q is QU (CV >= PV)
    Ctud {
        id: String,
        preset: u16,
        counter_index: u16,
        #[serde(default)]
        down_address: Option<Address>,
        #[serde(default)]
        reset_address: Option<Address>,
        /// CV := PV
        #[serde(default)]
        load_address: Option<Address>,
        #[serde(default)]
        done_address: Option<Address>,
        /// QD: the count is 0
        #[serde(default)]
        zero_address: Option<Address>,
    },
    Wire {
        id: String,
    },
    /// P_TRIG and N_TRIG: the power goes on for one scan when the power before it changes
    Edge {
        id: String,
        op: EdgeOp,
    },
    /// SR and RS: the power is one input, `other_address` the other one, which wins
    Bistable {
        id: String,
        op: BistableOp,
        address: Address,
        other_address: Address,
    },
    /// Boxes with three inputs, and MUX with a fourth
    Function {
        id: String,
        op: FnOp,
        a: Address,
        b: Address,
        c: Address,
        /// ELSE of MUX
        #[serde(default, skip_serializing_if = "Option::is_none")]
        d: Option<Address>,
        dest: Address,
        #[serde(default, skip_serializing_if = "NumType::is_word")]
        data_type: NumType,
    },
    /// Parallel OR group placed inline within a rung's series (nestable).
    /// power = incoming AND (branch0 OR branch1 OR …).
    #[serde(rename = "parallel")]
    ParallelGroup {
        id: String,
        branches: Vec<Vec<LadderElement>>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MathOp {
    Add,
    Sub,
    Mul,
    Div,
    // Bytecode counts the variants: new ones only at the end.
    Mod,
    Min,
    Max,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Rol,
    Ror,
}

impl MathOp {
    pub const ALL: [(&'static str, MathOp); 14] = [
        ("ADD", Self::Add),
        ("SUB", Self::Sub),
        ("MUL", Self::Mul),
        ("DIV", Self::Div),
        ("MOD", Self::Mod),
        ("MIN", Self::Min),
        ("MAX", Self::Max),
        ("AND", Self::And),
        ("OR", Self::Or),
        ("XOR", Self::Xor),
        ("SHL", Self::Shl),
        ("SHR", Self::Shr),
        ("ROL", Self::Rol),
        ("ROR", Self::Ror),
    ];

    pub fn name(self) -> &'static str {
        let found = Self::ALL.iter().find(|(_, op)| *op == self);
        found.map_or("", |(name, _)| name)
    }

    /// Whether it needs whole numbers or patterns of bits.
    pub fn needs_whole(self) -> bool {
        !matches!(
            self,
            Self::Add | Self::Sub | Self::Mul | Self::Div | Self::Min | Self::Max
        )
    }

    pub fn divides(self) -> bool {
        matches!(self, Self::Div | Self::Mod)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeOp {
    /// 0 → 1
    P,
    /// 1 → 0
    N,
}

impl EdgeOp {
    pub fn name(self) -> &'static str {
        match self {
            Self::P => "P_TRIG",
            Self::N => "N_TRIG",
        }
    }

    pub fn passes(self, before: bool, now: bool) -> bool {
        before != now && now == (self == Self::P)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BistableOp {
    /// The power sets, the other input resets and wins.
    Sr,
    /// The power resets, the other input sets and wins.
    Rs,
}

impl BistableOp {
    pub fn name(self) -> &'static str {
        match self {
            Self::Sr => "SR",
            Self::Rs => "RS",
        }
    }

    /// What the bit becomes; `None` leaves it.
    pub fn next(self, power: bool, other: bool) -> Option<bool> {
        match (self, other, power) {
            (Self::Sr, true, _) | (Self::Rs, false, true) => Some(false),
            (Self::Rs, true, _) | (Self::Sr, false, true) => Some(true),
            (_, false, false) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FnOp {
    /// a = MN, b = IN, c = MX
    Limit,
    /// a = G, a bit; b = IN0, c = IN1
    Sel,
    /// a = K; b = IN0, c = IN1, d = ELSE
    Mux,
    /// a = MIN, b = VALUE, c = MAX; OUT is REAL
    NormX,
    /// a = MIN, b = VALUE as REAL, c = MAX
    ScaleX,
}

impl FnOp {
    pub const ALL: [(&'static str, FnOp); 5] = [
        ("LIMIT", Self::Limit),
        ("SEL", Self::Sel),
        ("MUX", Self::Mux),
        ("NORM_X", Self::NormX),
        ("SCALE_X", Self::ScaleX),
    ];

    pub fn name(self) -> &'static str {
        let found = Self::ALL.iter().find(|(_, op)| *op == self);
        found.map_or("", |(name, _)| name)
    }

    /// The types of a, b with c, and OUT in a box of `t`.
    pub fn types(self, t: NumType) -> [NumType; 4] {
        match self {
            Self::Limit | Self::Sel => [t, t, t, t],
            Self::Mux => [NumType::Int, t, t, t],
            Self::NormX => [t, t, t, NumType::Real],
            Self::ScaleX => [t, NumType::Real, t, t],
        }
    }
}

/// One rung: optional parallel OR network, then series elements (AND + coils).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rung {
    pub id: String,
    pub comment: String,
    /// Series chain after OR merge (or full rung when or_branches empty).
    pub elements: Vec<LadderElement>,
    /// Parallel OR contact networks evaluated before `elements`.
    /// power = OR(each branch series result); then AND with series elements.
    #[serde(default)]
    pub or_branches: Vec<Vec<LadderElement>>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

/// Full ladder program (JSON import/export format).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LadderProgram {
    pub name: String,
    pub version: String,
    pub description: String,
    pub rungs: Vec<Rung>,
    #[serde(default)]
    pub metadata: BTreeMap<String, String>,
}

impl Default for LadderProgram {
    fn default() -> Self {
        Self {
            name: "Untitled".into(),
            version: "1.0.0".into(),
            description: String::new(),
            rungs: Vec::new(),
            metadata: BTreeMap::new(),
        }
    }
}
