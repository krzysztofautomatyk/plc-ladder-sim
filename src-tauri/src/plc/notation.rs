//! Ladder networks as text, for people and AI clients that write a program.
//!
//! `(Start | Q0) & !I1 & TON(T0, 2s) -> Q1, SET(M3)`
//!
//! `&` is a series, `(a | b)` a parallel group, `->` the right rail. `parse` gives
//! the elements of the editor and `format_rung` writes them back. A network that
//! the editor cannot draw, such as a group inside a group, is refused.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use super::compiler::{Address, CmpOp, LadderElement, MathOp, MemArea, Rung};
use super::memory::{COUNTER_HR_BASE, COUNTER_INSTANCE_COUNT, TIMER_HR_BASE, TIMER_INSTANCE_COUNT};
use super::siemens::parse_siemens;

/// Words that cannot name a tag.
const RESERVED: [&str; 18] = [
    "TRUE", "P", "N", "TON", "TOF", "RTO", "CTU", "CTD", "MOVE", "ADD", "SUB", "MUL", "DIV", "SET",
    "RESET", "AND", "OR", "NOT",
];

/// What is wrong with a network, and at which character (from 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotationError {
    pub column: usize,
    pub message: String,
}

type Parsed<T> = Result<T, NotationError>;

// ---------------------------------------------------------------------------
// Addresses
// ---------------------------------------------------------------------------

/// `I0`, `Q1`, `M2`, `R10`, `R1.5`, `MR3`, `IW4`, the done bits `T0` and `C1` and
/// the current values `TV0` and `CV1`.
///
/// With `%` it is the notation of Siemens, see `siemens`: `IW4` is input register 4,
/// but `%IW4` is the word at byte 4.
pub fn parse_address(text: &str) -> Option<Address> {
    match text.strip_prefix('%') {
        Some(bare) => parse_siemens(text).or_else(|| parse_own(bare)),
        // The names of the instance DBs are the same in both notations.
        None if text
            .get(..4)
            .is_some_and(|p| p.eq_ignore_ascii_case("IEC_")) =>
        {
            parse_siemens(text)
        }
        None => parse_own(text),
    }
}

fn parse_own(text: &str) -> Option<Address> {
    let digits = text.find(|c: char| c.is_ascii_digit())?;
    let (prefix, rest) = text.split_at(digits);
    let (index, bit) = match rest.split_once('.') {
        Some((index, bit)) => (index, Some(number(bit).filter(|b| *b <= 15)?)),
        None => (rest, None),
    };
    let index = u16::try_from(number(index)?).ok()?;
    let block = |base: u16, count: usize, done: u16| {
        let known = usize::from(index) < count && bit.is_none();
        known.then(|| Address::holding(base + 2 * index + done))
    };
    let area = match prefix.to_ascii_uppercase().as_str() {
        "I" => MemArea::Discrete,
        "Q" => MemArea::Coil,
        "M" => MemArea::MemoryBit,
        "R" => MemArea::Holding,
        "MR" => MemArea::MemoryWord,
        "IW" => MemArea::InputReg,
        "T" => return block(TIMER_HR_BASE, TIMER_INSTANCE_COUNT, 1),
        "TV" => return block(TIMER_HR_BASE, TIMER_INSTANCE_COUNT, 0),
        "C" => return block(COUNTER_HR_BASE, COUNTER_INSTANCE_COUNT, 1),
        "CV" => return block(COUNTER_HR_BASE, COUNTER_INSTANCE_COUNT, 0),
        _ => return None,
    };
    if bit.is_some() && is_bit_area(area) {
        return None;
    }
    Some(Address {
        area,
        index,
        bit: bit.and_then(|b| u8::try_from(b).ok()),
    })
}

/// Digits only: `parse` alone would take `+5`.
fn number(text: &str) -> Option<u32> {
    if text.is_empty() || text.len() > 10 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

pub fn is_bit_area(area: MemArea) -> bool {
    matches!(area, MemArea::Coil | MemArea::Discrete | MemArea::MemoryBit)
}

pub fn format_address(a: &Address) -> String {
    let prefix = match a.area {
        MemArea::Discrete => "I",
        MemArea::Coil => "Q",
        MemArea::MemoryBit => "M",
        MemArea::MemoryWord => "MR",
        MemArea::InputReg => "IW",
        MemArea::Constant => "",
        MemArea::Holding => {
            if a.bit.is_none() {
                for (base, count, value, done) in [
                    (TIMER_HR_BASE, TIMER_INSTANCE_COUNT, "TV", "T"),
                    (COUNTER_HR_BASE, COUNTER_INSTANCE_COUNT, "CV", "C"),
                ] {
                    if let Some(at) = a.index.checked_sub(base) {
                        if usize::from(at / 2) < count {
                            let name = if at % 2 == 0 { value } else { done };
                            return format!("{name}{}", at / 2);
                        }
                    }
                }
            }
            "R"
        }
    };
    match a.bit.filter(|_| !is_bit_area(a.area)) {
        Some(bit) => format!("{prefix}{}.{bit}", a.index),
        None => format!("{prefix}{}", a.index),
    }
}

/// Whether a tag can have this name: a word of the notation that is neither an
/// address nor one of its own words.
pub fn is_tag_name(name: &str) -> bool {
    // Latin letters with their accents only: a Cyrillic `M0` or an invisible letter
    // would look like something else to the person who reviews a program.
    let letter = |c: char| {
        c == '_'
            || c.is_ascii_alphabetic()
            || matches!(c, '\u{C0}'..='\u{17F}' if !matches!(c, '×' | '÷'))
    };
    let mut chars = name.chars();
    chars.next().is_some_and(letter)
        && chars.all(|c| letter(c) || c.is_ascii_digit())
        && parse_address(name).is_none()
        && !RESERVED.contains(&name.to_uppercase().as_str())
}

// ---------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Word(String),
    /// A number, with `ms` or `s` already counted in: its unit is milliseconds
    /// when the flag is set.
    Number(u32, bool),
    Compare(CmpOp),
    Open,
    Close,
    Comma,
    And,
    Or,
    Not,
    Assign,
    Arrow,
}

fn tokens(text: &str) -> Parsed<Vec<(usize, Token)>> {
    let chars: Vec<char> = text.chars().collect();
    let at = |i: usize| chars.get(i).copied().unwrap_or('\0');
    let mut found = Vec::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let column = i + 1;
        let (token, length) = match (c, at(i + 1)) {
            (c, _) if c.is_whitespace() => {
                i += 1;
                continue;
            }
            ('-', '>') => (Token::Arrow, 2),
            ('&', '&') => (Token::And, 2),
            ('&', _) => (Token::And, 1),
            ('|', '|') => (Token::Or, 2),
            ('|', _) => (Token::Or, 1),
            ('!', '=') => (Token::Compare(CmpOp::Ne), 2),
            ('!', _) => (Token::Not, 1),
            ('=', '=') => (Token::Compare(CmpOp::Eq), 2),
            ('=', _) => (Token::Assign, 1),
            ('>', '=') => (Token::Compare(CmpOp::Ge), 2),
            ('>', _) => (Token::Compare(CmpOp::Gt), 1),
            ('<', '=') => (Token::Compare(CmpOp::Le), 2),
            ('<', _) => (Token::Compare(CmpOp::Lt), 1),
            ('(', _) => (Token::Open, 1),
            (')', _) => (Token::Close, 1),
            (',', _) => (Token::Comma, 1),
            (c, _) if c.is_alphanumeric() || c == '_' || c == '%' => {
                let word: String = chars
                    .iter()
                    .skip(i)
                    .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '%'))
                    .collect();
                let length = word.chars().count();
                let token = if c.is_ascii_digit() {
                    duration(&word).ok_or_else(|| NotationError {
                        column,
                        message: format!("`{word}` is not a number; write 500, 500ms or 2s"),
                    })?
                } else {
                    Token::Word(word)
                };
                (token, length)
            }
            (c, _) => {
                return Err(NotationError {
                    column,
                    message: format!("unexpected character `{c}`"),
                })
            }
        };
        found.push((column, token));
        i += length;
    }
    Ok(found)
}

fn duration(word: &str) -> Option<Token> {
    if let Some(ms) = word.strip_suffix("ms") {
        return Some(Token::Number(number(ms)?, true));
    }
    let Some(seconds) = word.strip_suffix('s') else {
        return Some(Token::Number(number(word)?, false));
    };
    let (whole, part) = seconds.split_once('.').unwrap_or((seconds, "0"));
    if part.len() > 3 {
        return None;
    }
    let part = number(&format!("{part:0<3}"))?;
    let ms = number(whole)?.checked_mul(1000)?.checked_add(part)?;
    Some(Token::Number(ms, true))
}

struct Reader<'a> {
    tokens: Vec<(usize, Token)>,
    next: usize,
    end: usize,
    prefix: &'a str,
    ids: usize,
    resolve: &'a dyn Fn(&str) -> Option<Address>,
}

/// The network as the editor keeps it: a parallel group in the first place, and
/// the elements after it.
#[derive(Debug, Clone)]
pub struct Network {
    pub or_branches: Vec<Vec<LadderElement>>,
    pub elements: Vec<LadderElement>,
}

/// Reads one network. The ids of the elements start with `prefix`; `resolve`
/// turns the name of a tag into its address.
pub fn parse(
    text: &str,
    prefix: &str,
    resolve: &dyn Fn(&str) -> Option<Address>,
) -> Parsed<Network> {
    let mut reader = Reader {
        tokens: tokens(text)?,
        next: 0,
        end: text.chars().count() + 1,
        prefix,
        ids: 0,
        resolve,
    };
    reader.network()
}

impl Reader<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.next).map(|(_, token)| token)
    }

    fn column(&self) -> usize {
        self.tokens.get(self.next).map_or(self.end, |(at, _)| *at)
    }

    fn fail<T>(&self, message: impl Into<String>) -> Parsed<T> {
        Err(NotationError {
            column: self.column(),
            message: message.into(),
        })
    }

    fn take(&mut self, token: &Token) -> bool {
        let found = self.peek() == Some(token);
        if found {
            self.next += 1;
        }
        found
    }

    fn need(&mut self, token: &Token, text: &str) -> Parsed<()> {
        if self.take(token) {
            return Ok(());
        }
        self.fail(format!("expected `{text}`"))
    }

    fn id(&mut self) -> String {
        self.ids += 1;
        format!("{}_{}", self.prefix, self.ids)
    }

    fn network(&mut self) -> Parsed<Network> {
        let mut or_branches = Vec::new();
        let mut elements = Vec::new();
        let is_true = matches!(self.peek(), Some(Token::Word(w)) if w.eq_ignore_ascii_case("true"));
        if is_true {
            self.next += 1;
        } else if self.peek() != Some(&Token::Arrow) {
            elements = self.series(false)?;
            // The editor keeps a group in the first place apart from the others.
            if let Some(LadderElement::ParallelGroup { .. }) = elements.first() {
                if let LadderElement::ParallelGroup { branches, .. } = elements.remove(0) {
                    or_branches = branches;
                }
            }
        }
        if self.take(&Token::Arrow) {
            loop {
                let output = self.output()?;
                elements.push(output);
                if !self.take(&Token::Comma) {
                    break;
                }
            }
        } else if !elements
            .iter()
            .chain(or_branches.iter().flatten())
            .any(acts)
        {
            return self.fail("the network does nothing: add `-> Q0` or another output");
        }
        if self.next < self.tokens.len() {
            return self.fail("expected `&`, `->`, `,` or the end of the network");
        }
        Ok(Network {
            or_branches,
            elements,
        })
    }

    fn series(&mut self, in_group: bool) -> Parsed<Vec<LadderElement>> {
        let mut elements = vec![self.item(in_group)?];
        while self.take(&Token::And) {
            elements.push(self.item(in_group)?);
        }
        Ok(elements)
    }

    fn item(&mut self, in_group: bool) -> Parsed<LadderElement> {
        if self.peek() == Some(&Token::Open) {
            if in_group {
                return self.fail(
                    "a group inside a group cannot be drawn; put the inner one into a network \
                     of its own that sets a marker, for example `(I1 | I2) -> M10`",
                );
            }
            self.next += 1;
            let id = self.id();
            let mut branches = vec![self.series(true)?];
            while self.take(&Token::Or) {
                branches.push(self.series(true)?);
            }
            self.need(&Token::Close, ")")?;
            return Ok(LadderElement::ParallelGroup { id, branches });
        }
        if self.take(&Token::Not) {
            let address = self.address()?;
            return Ok(LadderElement::ContactNc {
                id: self.id(),
                address,
            });
        }
        if let Some(name) = self.function() {
            return self.block(&name);
        }
        let first = self.address()?;
        if let Some(Token::Compare(op)) = self.peek().cloned() {
            self.next += 1;
            let second = self.address()?;
            return Ok(LadderElement::Compare {
                id: self.id(),
                op,
                a: first,
                b: second,
            });
        }
        if self.peek() == Some(&Token::Or) && !in_group {
            return self.fail("put parallel branches in parentheses: `(a | b)`");
        }
        Ok(LadderElement::ContactNo {
            id: self.id(),
            address: first,
        })
    }

    /// The name of a call, `NAME(`, without taking it.
    fn function(&self) -> Option<String> {
        match (self.peek(), self.tokens.get(self.next + 1)) {
            (Some(Token::Word(name)), Some((_, Token::Open))) => Some(name.to_uppercase()),
            _ => None,
        }
    }

    fn output(&mut self) -> Parsed<LadderElement> {
        if self.take(&Token::Not) {
            let address = self.writable()?;
            return Ok(LadderElement::CoilNegated {
                id: self.id(),
                address,
            });
        }
        let Some(name) = self.function() else {
            let address = self.writable()?;
            return Ok(LadderElement::Coil {
                id: self.id(),
                address,
            });
        };
        if name != "SET" && name != "RESET" {
            if matches!(name.as_str(), "MOVE" | "ADD" | "SUB" | "MUL" | "DIV") {
                return self.block(&name);
            }
            return self.fail(format!(
                "`{name}` goes before `->`; after it stand coils, SET, RESET, MOVE and math"
            ));
        }
        self.next += 2;
        let address = self.writable()?;
        self.need(&Token::Close, ")")?;
        let id = self.id();
        Ok(match name.as_str() {
            "SET" => LadderElement::CoilSet { id, address },
            _ => LadderElement::CoilReset { id, address },
        })
    }

    fn block(&mut self, name: &str) -> Parsed<LadderElement> {
        if matches!(name, "SET" | "RESET") {
            return self.fail(format!("`{name}` is an output: write it after `->`"));
        }
        let known = matches!(
            name,
            "P" | "N"
                | "TON"
                | "TOF"
                | "RTO"
                | "CTU"
                | "CTD"
                | "MOVE"
                | "ADD"
                | "SUB"
                | "MUL"
                | "DIV"
        );
        if !known {
            return self.fail(format!("there is no block `{name}`"));
        }
        self.next += 2;
        let element = match name {
            "P" => LadderElement::ContactRising {
                address: self.address()?,
                id: self.id(),
            },
            "N" => LadderElement::ContactFalling {
                address: self.address()?,
                id: self.id(),
            },
            "MOVE" => {
                let source = self.address()?;
                self.need(&Token::Comma, ",")?;
                let dest = self.writable()?;
                LadderElement::Move {
                    id: self.id(),
                    source,
                    dest,
                }
            }
            "ADD" | "SUB" | "MUL" | "DIV" => {
                let a = self.address()?;
                self.need(&Token::Comma, ",")?;
                let b = self.address()?;
                self.need(&Token::Comma, ",")?;
                let dest = self.writable()?;
                let op = match name {
                    "ADD" => MathOp::Add,
                    "SUB" => MathOp::Sub,
                    "MUL" => MathOp::Mul,
                    _ => MathOp::Div,
                };
                LadderElement::Math {
                    id: self.id(),
                    op,
                    a,
                    b,
                    dest,
                }
            }
            _ => self.instance(name)?,
        };
        self.need(&Token::Close, ")")?;
        Ok(element)
    }

    /// A timer or a counter: number, preset and the named addresses.
    fn instance(&mut self, name: &str) -> Parsed<LadderElement> {
        let timer = matches!(name, "TON" | "TOF" | "RTO");
        let (letter, base) = match timer {
            true => ("T", TIMER_HR_BASE),
            false => ("C", COUNTER_HR_BASE),
        };
        let number = match self.peek() {
            Some(Token::Word(word)) => word
                .to_ascii_uppercase()
                .strip_prefix(letter)
                .filter(|rest| !rest.starts_with('V'))
                .and_then(|_| parse_address(word))
                .map(|a| (a.index - base) / 2),
            _ => None,
        };
        let Some(number) = number else {
            return self.fail(format!(
                "{name} starts with its number, {letter}0 to {letter}255"
            ));
        };
        self.next += 1;
        self.need(&Token::Comma, ",")?;
        let preset = match self.peek() {
            Some(&Token::Number(value, is_time)) if timer || !is_time => value,
            _ if timer => return self.fail("expected a time such as 500ms or 2s"),
            _ => return self.fail("expected a count such as 5"),
        };
        let too_large = !timer && preset > u32::from(u16::MAX);
        if preset == 0 || too_large {
            return self.fail("the preset must be at least 1, and a count at most 65535");
        }
        self.next += 1;
        let (mut done, mut second) = (None, None);
        // The name of the input that sets the block back.
        let input = match name {
            "RTO" | "CTU" => Some("reset"),
            "CTD" => Some("load"),
            _ => None,
        };
        while self.take(&Token::Comma) {
            let key = match self.peek() {
                Some(Token::Word(word)) => word.to_lowercase(),
                _ => String::new(),
            };
            let slot = match key.as_str() {
                "done" => &mut done,
                key if Some(key) == input => &mut second,
                _ => {
                    let names = input.map_or("done=".to_string(), |i| format!("{i}= or done="));
                    return self.fail(format!("{name} takes {names} here"));
                }
            };
            if slot.is_some() {
                return self.fail(format!("`{key}` is given twice"));
            }
            self.next += 1;
            self.need(&Token::Assign, "=")?;
            *slot = Some(match key.as_str() {
                "done" => self.writable()?,
                _ => self.address()?,
            });
        }
        if name == "CTD" && second.is_none() {
            return self.fail("CTD counts only after `load=` was on once; give it an address");
        }
        let id = self.id();
        let (done_address, index) = (done, number);
        Ok(match name {
            "TON" => LadderElement::Ton {
                id,
                preset_ms: preset,
                timer_index: index,
                done_address,
            },
            "TOF" => LadderElement::Tof {
                id,
                preset_ms: preset,
                timer_index: index,
                done_address,
            },
            "RTO" => LadderElement::Rto {
                id,
                preset_ms: preset,
                timer_index: index,
                done_address,
                reset_address: second,
            },
            "CTU" => LadderElement::Ctu {
                id,
                preset: preset as u16,
                counter_index: index,
                done_address,
                reset_address: second,
            },
            _ => LadderElement::Ctd {
                id,
                preset: preset as u16,
                counter_index: index,
                done_address,
                load_address: second,
            },
        })
    }

    fn address(&mut self) -> Parsed<Address> {
        let word = match self.peek() {
            Some(Token::Word(word)) => word.clone(),
            Some(&Token::Number(value, false)) => match u16::try_from(value) {
                Ok(index) => {
                    self.next += 1;
                    return Ok(Address {
                        area: MemArea::Constant,
                        index,
                        bit: None,
                    });
                }
                Err(_) => return self.fail("a constant is at most 65535"),
            },
            Some(Token::Number(..)) => {
                return self.fail("a time stands only in a timer; give the number of ms")
            }
            _ => return self.fail("expected an address such as I0 or the name of a tag"),
        };
        match parse_address(&word).or_else(|| (self.resolve)(&word)) {
            Some(address) => {
                self.next += 1;
                Ok(address)
            }
            None => self.fail(format!(
                "`{word}` is neither an address nor the name of a tag"
            )),
        }
    }

    /// An address that a program may write.
    fn writable(&mut self) -> Parsed<Address> {
        let start = self.next;
        let address = self.address()?;
        let name = format_address(&address);
        if address.area == MemArea::Constant {
            self.next = start;
            return self.fail(format!("nothing can be written to the constant {name}"));
        }
        if address.area == MemArea::InputReg || name.starts_with(['T', 'C']) {
            self.next = start;
            return self.fail(format!(
                "{name} belongs to the controller; write to R, MR, M or Q"
            ));
        }
        Ok(address)
    }
}

/// Elements that do something even without an output on the right rail.
fn acts(element: &LadderElement) -> bool {
    match element {
        LadderElement::ParallelGroup { branches, .. } => branches.iter().flatten().any(acts),
        LadderElement::ContactNo { .. }
        | LadderElement::ContactNc { .. }
        | LadderElement::ContactRising { .. }
        | LadderElement::ContactFalling { .. }
        | LadderElement::Compare { .. }
        | LadderElement::Wire { .. } => false,
        _ => true,
    }
}

// ---------------------------------------------------------------------------
// Writing
// ---------------------------------------------------------------------------

/// The network as text; `name` may put the name of a tag in place of an address.
pub fn format_rung(rung: &Rung, name: &dyn Fn(&Address) -> Option<String>) -> String {
    let show = |a: &Address| name(a).unwrap_or_else(|| format_address(a));
    let visible: Vec<&LadderElement> = rung
        .elements
        .iter()
        .filter(|e| !matches!(e, LadderElement::Wire { .. }))
        .collect();
    let outputs = visible.iter().rev().take_while(|e| is_output(e)).count();
    let (series, outputs) = visible.split_at(visible.len() - outputs);

    let mut left = Vec::new();
    if !rung.or_branches.is_empty() {
        left.push(group(&rung.or_branches, &show));
    }
    left.extend(series.iter().map(|e| element(e, &show)));
    let left = if left.is_empty() {
        "TRUE".to_string()
    } else {
        left.join(" & ")
    };
    if outputs.is_empty() {
        return left;
    }
    let outputs: Vec<String> = outputs
        .iter()
        .map(|e| match e {
            LadderElement::Coil { address, .. } => show(address),
            LadderElement::CoilNegated { address, .. } => format!("!{}", show(address)),
            other => element(other, &show),
        })
        .collect();
    format!("{left} -> {}", outputs.join(", "))
}

fn is_output(element: &LadderElement) -> bool {
    matches!(
        element,
        LadderElement::Coil { .. }
            | LadderElement::CoilNegated { .. }
            | LadderElement::CoilSet { .. }
            | LadderElement::CoilReset { .. }
            | LadderElement::Move { .. }
            | LadderElement::Math { .. }
    )
}

fn group(branches: &[Vec<LadderElement>], show: &dyn Fn(&Address) -> String) -> String {
    let branches: Vec<String> = branches
        .iter()
        .map(|branch| {
            let items: Vec<String> = branch
                .iter()
                .filter(|e| !matches!(e, LadderElement::Wire { .. }))
                .map(|e| element(e, show))
                .collect();
            items.join(" & ")
        })
        .collect();
    format!("({})", branches.join(" | "))
}

fn element(e: &LadderElement, show: &dyn Fn(&Address) -> String) -> String {
    use LadderElement as E;
    let block = |head: String, named: [(&str, &Option<Address>); 2]| {
        let named: String = named
            .iter()
            .filter_map(|(key, a)| a.as_ref().map(|a| format!(", {key}={}", show(a))))
            .collect();
        format!("{head}{named})")
    };
    match e {
        E::ContactNo { address, .. } => show(address),
        E::ContactNc { address, .. } => format!("!{}", show(address)),
        E::ContactRising { address, .. } => format!("P({})", show(address)),
        E::ContactFalling { address, .. } => format!("N({})", show(address)),
        // A coil before the end cannot be written in this notation; it is still
        // shown, so that nothing of a program is hidden.
        E::Coil { address, .. } => format!("OUT({})", show(address)),
        E::CoilNegated { address, .. } => format!("OUT(!{})", show(address)),
        E::CoilSet { address, .. } => format!("SET({})", show(address)),
        E::CoilReset { address, .. } => format!("RESET({})", show(address)),
        E::Ton {
            preset_ms,
            timer_index,
            done_address,
            ..
        } => block(
            format!("TON(T{timer_index}, {preset_ms}ms"),
            [("done", done_address), ("", &None)],
        ),
        E::Tof {
            preset_ms,
            timer_index,
            done_address,
            ..
        } => block(
            format!("TOF(T{timer_index}, {preset_ms}ms"),
            [("done", done_address), ("", &None)],
        ),
        E::Rto {
            preset_ms,
            timer_index,
            done_address,
            reset_address,
            ..
        } => block(
            format!("RTO(T{timer_index}, {preset_ms}ms"),
            [("reset", reset_address), ("done", done_address)],
        ),
        E::Ctu {
            preset,
            counter_index,
            done_address,
            reset_address,
            ..
        } => block(
            format!("CTU(C{counter_index}, {preset}"),
            [("reset", reset_address), ("done", done_address)],
        ),
        E::Ctd {
            preset,
            counter_index,
            done_address,
            load_address,
            ..
        } => block(
            format!("CTD(C{counter_index}, {preset}"),
            [("load", load_address), ("done", done_address)],
        ),
        E::Math { op, a, b, dest, .. } => {
            let name = match op {
                MathOp::Add => "ADD",
                MathOp::Sub => "SUB",
                MathOp::Mul => "MUL",
                MathOp::Div => "DIV",
            };
            format!("{name}({}, {}, {})", show(a), show(b), show(dest))
        }
        E::Move { source, dest, .. } => format!("MOVE({}, {})", show(source), show(dest)),
        E::Compare { op, a, b, .. } => {
            let op = match op {
                CmpOp::Eq => "==",
                CmpOp::Ne => "!=",
                CmpOp::Gt => ">",
                CmpOp::Ge => ">=",
                CmpOp::Lt => "<",
                CmpOp::Le => "<=",
            };
            format!("{} {op} {}", show(a), show(b))
        }
        E::Wire { .. } => String::new(),
        E::ParallelGroup { branches, .. } => group(branches, show),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::plc::compiler::{compile, demo_program, LadderProgram};

    fn rung(text: &str) -> Rung {
        let tag = |name: &str| (name == "Start").then(|| Address::discrete(7));
        let network = parse(text, "n1", &tag).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        Rung {
            id: "r".into(),
            comment: String::new(),
            elements: network.elements,
            or_branches: network.or_branches,
            enabled: true,
        }
    }

    fn error(text: &str) -> NotationError {
        parse(text, "n1", &|_| None).expect_err(text)
    }

    #[test]
    fn text_comes_back_as_it_was() {
        for text in [
            "(I0 | Q0) & !I1 -> Q0",
            "P(I2) & CTU(C0, 5, reset=I3, done=M9) -> Q2",
            "I0 & TON(T0, 2000ms) -> Q1, SET(M3), RESET(M4), !Q5",
            "R1 > R2 & (M1 | N(M2) & R5.3) -> MOVE(R1, R3), ADD(R3, R4, R5), Q0",
            "TRUE -> MUL(R1, R2, MR3)",
            "I0 & RTO(T3, 500ms, reset=I1)",
            "I0 & CTD(C1, 3, load=I1) -> Q0",
            "T0 & C1 & TV0 >= R1 & CV1 != IW2 -> M0",
            "I0 & TOF(T1, 1ms, done=R7.15) -> SUB(R1, R2, R3), DIV(R1, R2, R4)",
        ] {
            assert_eq!(format_rung(&rung(text), &|_| None), text);
        }
    }

    #[test]
    fn spelling_variants_mean_the_same() {
        for (text, plain) in [
            ("start_x&&i1->q0", "start_x"),
            ("I0 & TON(T0, 1.5s) -> Q0", "I0 & TON(T0, 1500ms) -> Q0"),
            ("i0&ton(t0,1500)->q0", "I0 & TON(T0, 1500ms) -> Q0"),
            ("Start & %I1 -> Q0", "I7 & I1 -> Q0"),
            ("-> Q0", "TRUE -> Q0"),
        ] {
            if plain != "start_x" {
                assert_eq!(format_rung(&rung(text), &|_| None), plain, "{text}");
            } else {
                assert!(error(text).message.contains("start_x"));
            }
        }
    }

    #[test]
    fn mistakes_are_named_with_their_place() {
        for (text, column, part) in [
            ("I0 & -> Q0", 6, "expected an address"),
            ("I0 | I1 -> Q0", 4, "in parentheses"),
            ("(I0 | (I1 | I2)) -> Q0", 7, "group inside a group"),
            ("(I0 | I1 -> Q0", 10, "expected `)`"),
            ("I0", 3, "does nothing"),
            ("I0 -> ", 7, "expected an address"),
            ("I0 -> Q0 Q1", 10, "end of the network"),
            ("R1 > 70000 -> Q0", 6, "at most 65535"),
            ("R1 > 5s -> Q0", 6, "number of ms"),
            ("I0 -> MOVE(R1, 5)", 16, "the constant 5"),
            ("I0 & SET(Q0) -> Q1", 6, "after `->`"),
            ("I0 -> TON(T0, 5s)", 7, "before `->`"),
            ("I0 & TON(C0, 5s) -> Q0", 10, "T0 to T255"),
            ("I0 & TON(TV0, 5s) -> Q0", 10, "T0 to T255"),
            ("I0 & TON(T0, 0) -> Q0", 14, "at least 1"),
            ("I0 & CTU(C0, 5s) -> Q0", 14, "a count"),
            ("I0 & CTU(C0, 70000) -> Q0", 14, "65535"),
            ("I0 & CTU(C0, 5, load=I1) -> Q0", 17, "reset= or done="),
            ("I0 & CTD(C0, 5) -> Q0", 15, "load="),
            ("I0 -> MOVE(R1, IW0)", 16, "belongs to the controller"),
            ("I0 -> T0", 7, "belongs to the controller"),
            ("I0 & FOO(I1) -> Q0", 6, "no block `FOO`"),
            ("Q0.3 -> Q1", 1, "neither"),
            ("R1.16 -> Q1", 1, "neither"),
            ("I0 # I1 -> Q0", 4, "unexpected character"),
            ("I0 & TON(T0, 1.2345s) -> Q0", 14, "not a number"),
            ("", 1, "expected an address"),
        ] {
            let e = error(text);
            assert!(e.message.contains(part), "{text}: {e:?}");
            assert_eq!(e.column, column, "{text}: {e:?}");
        }
    }

    #[test]
    fn addresses_go_both_ways() {
        for text in [
            "I0", "Q4095", "M2", "R10", "R1.5", "MR3", "MR3.0", "IW4", "T0", "T255", "TV7", "C1",
            "CV255",
        ] {
            assert_eq!(format_address(&parse_address(text).unwrap()), text);
        }
        for text in [
            "", "I", "X1", "I+1", "I0.1", "R1.", "T256", "T0.1", "R70000", "I0x", "1",
        ] {
            assert_eq!(parse_address(text), None, "{text}");
        }
    }

    #[test]
    fn names_of_tags() {
        for name in ["Start_PB", "_x", "Pompa_główna", "Q_out", "Reset_1"] {
            assert!(is_tag_name(name), "{name}");
        }
        for name in [
            "",
            "Q0",
            "r12",
            "1x",
            "a b",
            "a-b",
            "Set",
            "TON",
            "true",
            "T5",
            "\u{41C}0",
            "a\u{3164}",
        ] {
            assert!(!is_tag_name(name), "{name}");
        }
    }

    /// Everything that a program does, without the ids of its elements.
    fn behaviour(program: LadderProgram) -> String {
        let text = format!("{:?}", compile(program).unwrap().instructions);
        let mut plain = String::new();
        for (i, part) in text.split("_id: \"").enumerate() {
            plain.push_str(if i == 0 {
                part
            } else {
                part.split_once('"').unwrap().1
            });
        }
        plain
    }

    /// The programs that come with the app survive the way through text.
    #[test]
    fn whole_programs_come_back_with_the_same_behaviour() {
        let tank = include_str!("../../../programs/water_tank_dual_pump.json");
        let tank: LadderProgram = serde_json::from_str(tank).unwrap();
        for program in [demo_program(), tank] {
            let mut again = program.clone();
            for (i, rung) in again.rungs.iter_mut().enumerate() {
                let text = format_rung(rung, &|_| None);
                let network = parse(&text, &format!("n{i}"), &|_| None)
                    .unwrap_or_else(|e| panic!("{text}: {e:?}"));
                rung.or_branches = network.or_branches;
                rung.elements = network.elements;
            }
            assert_eq!(behaviour(again), behaviour(program));
        }
    }

    #[test]
    fn no_text_makes_it_panic() {
        let parts = [
            "I0", "&", "|", "(", ")", "->", "!", "TON", "T0", ",", "5", "2s", "=", "done", ">",
            "Q0", "%", "é",
        ];
        let mut state = 1u64;
        for _ in 0..20_000 {
            let mut text = String::new();
            for _ in 0..12 {
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                text.push_str(parts[(state >> 33) as usize % parts.len()]);
                if state >> 60 > 7 {
                    text.push(' ');
                }
            }
            let _ = parse(&text, "n", &|_| None);
        }
    }
}
