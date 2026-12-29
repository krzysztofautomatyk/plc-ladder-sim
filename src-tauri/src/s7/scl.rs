//! Reads SCL. The operands of LAD, FBD and STL go through the same parser, because TIA
//! Portal writes them alike.

pub type At = (u32, u32);

#[derive(Debug, Clone, PartialEq)]
pub enum Root {
    /// `#name`
    Local(String),
    /// `"name"`
    Global(String),
    /// `%MW20`, `%DB5.DBX0.1`
    Absolute(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Seg {
    Field(String),
    Index(Vec<Ex>),
    /// `.%X4`: letter and number.
    Slice(char, u32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub root: Root,
    pub segs: Vec<Seg>,
    pub at: At,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    And,
    Or,
    Xor,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Arg {
    pub name: Option<String>,
    /// `=>`
    pub out: bool,
    pub ex: Ex,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Callee {
    /// An instruction such as `SHL`.
    Name(String),
    /// A block in quotes, or an instance. The last segment can be an instruction.
    Path(Path),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ex {
    Lit(String),
    Var(Path),
    Not(Box<Ex>),
    Neg(Box<Ex>),
    Bin(Op, Box<Ex>, Box<Ex>),
    Call(Box<Callee>, Vec<Arg>, At),
}

/// From and to of the values of one case.
pub type Ranges = Vec<(Ex, Ex)>;

#[derive(Debug, Clone, PartialEq)]
pub enum St {
    Assign(Vec<Path>, Ex, At),
    /// `ENO := ...`
    Eno(Ex),
    Call(Ex, At),
    If(Vec<(Ex, Vec<St>)>, Vec<St>, At),
    Case(Ex, Vec<(Ranges, Vec<St>)>, Vec<St>, At),
    For(Path, Ex, Ex, Option<Ex>, Vec<St>, At),
    While(Ex, Vec<St>, At),
    Repeat(Vec<St>, Ex, At),
    Label(String),
    Goto(String),
    Exit,
    Continue,
    Return,
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Local(String),
    Quoted(String),
    Absolute(String),
    Slice(char, u32),
    Word(String),
    Lit(String),
    Sym(&'static str),
    End,
}

const SYMBOLS: [&str; 30] = [
    ":=", "=>", "<=", ">=", "<>", "**", "..", "+=", "-=", "*=", "/=", "?=", "+", "-", "*", "/",
    "=", "<", ">", "(", ")", "[", "]", ",", ";", ":", ".", "&", "|", "^",
];

/// Constants with a type in front whose values have these characters too.
fn is_date(prefix: &str) -> bool {
    matches!(
        prefix.to_ascii_lowercase().as_str(),
        "d" | "date"
            | "dt"
            | "date_and_time"
            | "ldt"
            | "dtl"
            | "tod"
            | "ltod"
            | "time_of_day"
            | "ltime_of_day"
    )
}

fn tokens(text: &str) -> Result<Vec<(Tok, At)>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<(Tok, At)> = Vec::new();
    let (mut i, mut line, mut begin) = (0usize, 1u32, 0usize);
    let at = |i: usize| chars.get(i).copied().unwrap_or('\0');
    let word = |c: char| c.is_alphanumeric() || c == '_';
    while i < chars.len() {
        let c = at(i);
        let here = (line, (i - begin) as u32);
        if c == '\n' {
            line += 1;
            i += 1;
            begin = i;
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '/' && at(i + 1) == '/' {
            while i < chars.len() && at(i) != '\n' {
                i += 1;
            }
            continue;
        }
        if (c == '(' || c == '/') && at(i + 1) == '*' {
            let end = if c == '(' { ')' } else { '/' };
            i += 2;
            while i < chars.len() && !(at(i) == '*' && at(i + 1) == end) {
                if at(i) == '\n' {
                    line += 1;
                    begin = i + 1;
                }
                i += 1;
            }
            i += 2;
            continue;
        }
        let quoted = |from: usize| -> Option<(String, usize)> {
            let end = (from..chars.len()).find(|n| at(*n) == '"')?;
            Some((chars.get(from..end)?.iter().collect(), end + 1))
        };
        let string = |from: usize| -> Option<(String, usize)> {
            let mut n = from + 1;
            while n < chars.len() && at(n) != '\'' {
                n += if at(n) == '$' { 2 } else { 1 };
            }
            Some((chars.get(from..=n)?.iter().collect(), n + 1))
        };
        let run = |from: usize, ok: &dyn Fn(char) -> bool| -> (String, usize) {
            let mut n = from;
            while n < chars.len() && ok(at(n)) {
                n += 1;
            }
            (chars.get(from..n).unwrap_or_default().iter().collect(), n)
        };
        let open = || format!("line {}: the text has no end", here.0);
        let after_dot = matches!(out.last(), Some((Tok::Sym("."), _)));
        let (tok, next) = match c {
            '#' if at(i + 1) == '"' => {
                let (name, next) = quoted(i + 2).ok_or_else(open)?;
                (Tok::Local(name), next)
            }
            '#' => {
                let (name, next) = run(i + 1, &word);
                (Tok::Local(name), next)
            }
            '"' => {
                let (name, mut next) = quoted(i + 1).ok_or_else(open)?;
                // `"Tag":P` reaches past the process image, which is the same here.
                if at(next) == ':' && at(next + 1) == 'P' && !word(at(next + 2)) {
                    next += 2;
                }
                (Tok::Quoted(name), next)
            }
            '\'' => {
                let (text, next) = string(i).ok_or_else(open)?;
                (Tok::Lit(text), next)
            }
            '%' if after_dot => {
                let (text, next) = run(i + 1, &word);
                // `#db.%DBX0.1` goes through the number of a data block.
                if text.to_ascii_uppercase().starts_with("DB") {
                    let bit = at(next) == '.' && at(next + 1).is_ascii_digit();
                    let (bit, next) = if bit {
                        run(next + 1, &word)
                    } else {
                        ("0".into(), next)
                    };
                    out.push((Tok::Word(format!("%{text}.{bit}")), here));
                    i = next;
                    continue;
                }
                let mut letters = text.chars();
                let kind = letters.next().unwrap_or(' ').to_ascii_uppercase();
                let n = letters.as_str().parse();
                (
                    Tok::Slice(kind, n.map_err(|_| format!("line {line}: %{text}"))?),
                    next,
                )
            }
            '%' => {
                let (mut text, mut next) = run(i + 1, &word);
                while at(next) == '.' && word(at(next + 1)) {
                    let (more, end) = run(next + 1, &word);
                    text.push('.');
                    text.push_str(&more);
                    next = end;
                }
                if at(next) == ':' && at(next + 1) == 'P' {
                    next += 2;
                }
                (Tok::Absolute(text), next)
            }
            c if word(c) => {
                let (mut text, mut next) = run(i, &word);
                let number = c.is_ascii_digit();
                if at(next) == '#' {
                    let date = is_date(&text);
                    text.push('#');
                    next += 1;
                    if at(next) == '\'' {
                        let (tail, end) = string(next).ok_or_else(open)?;
                        text.push_str(&tail);
                        next = end;
                    } else {
                        if "+-".contains(at(next)) {
                            text.push(at(next));
                            next += 1;
                        }
                        let (tail, mut end) =
                            run(next, &|c| word(c) || c == '#' || date && "-:".contains(c));
                        text.push_str(&tail);
                        while at(end) == '.' && at(end + 1).is_ascii_digit() {
                            let (tail, stop) = run(end + 1, &word);
                            text.push('.');
                            text.push_str(&tail);
                            end = stop;
                            if at(end) == '-' && text.to_ascii_lowercase().ends_with('e') {
                                let (tail, stop) = run(end + 1, &word);
                                text.push('-');
                                text.push_str(&tail);
                                end = stop;
                            }
                        }
                        next = end;
                    }
                    (Tok::Lit(text), next)
                } else if number {
                    if at(next) == '.' && at(next + 1).is_ascii_digit() {
                        let (tail, end) = run(next + 1, &word);
                        text.push('.');
                        text.push_str(&tail);
                        next = end;
                    }
                    let power = text.ends_with(['e', 'E']);
                    if power && "+-".contains(at(next)) && at(next + 1).is_ascii_digit() {
                        let (tail, end) = run(next + 1, &word);
                        text.push(at(next));
                        text.push_str(&tail);
                        next = end;
                    }
                    (Tok::Lit(text), next)
                } else {
                    (Tok::Word(text), next)
                }
            }
            _ => {
                let rest: String = chars
                    .get(i..(i + 2).min(chars.len()))
                    .unwrap_or_default()
                    .iter()
                    .collect();
                let sym = SYMBOLS.iter().find(|s| rest.starts_with(**s));
                let sym = sym.ok_or_else(|| format!("line {line}: unexpected {c}"))?;
                (Tok::Sym(sym), i + sym.len())
            }
        };
        out.push((tok, here));
        i = next.max(i + 1);
    }
    Ok(out)
}

pub struct Parser {
    toks: Vec<(Tok, At)>,
    pos: usize,
    depth: u32,
}

type Res<T> = Result<T, String>;

impl Parser {
    pub fn new(text: &str) -> Res<Self> {
        Ok(Self {
            toks: tokens(text)?,
            pos: 0,
            depth: 0,
        })
    }

    fn peek(&self) -> &Tok {
        self.toks.get(self.pos).map_or(&Tok::End, |t| &t.0)
    }

    fn ahead(&self, n: usize) -> &Tok {
        self.toks.get(self.pos + n).map_or(&Tok::End, |t| &t.0)
    }

    fn at(&self) -> At {
        let t = self.toks.get(self.pos).or(self.toks.last());
        t.map_or((1, 0), |t| t.1)
    }

    fn next(&mut self) -> Tok {
        let tok = self.peek().clone();
        self.pos += 1;
        tok
    }

    fn sym(&mut self, sym: &str) -> bool {
        let found = matches!(self.peek(), Tok::Sym(s) if *s == sym);
        self.pos += usize::from(found);
        found
    }

    fn is_word(&self, word: &str) -> bool {
        matches!(self.peek(), Tok::Word(w) if w.eq_ignore_ascii_case(word))
    }

    fn word(&mut self, word: &str) -> bool {
        let found = self.is_word(word);
        self.pos += usize::from(found);
        found
    }

    fn wrong<T>(&self, wanted: &str) -> Res<T> {
        Err(format!(
            "line {}: expected {wanted}, found {:?}",
            self.at().0,
            self.peek()
        ))
    }

    fn need(&mut self, sym: &str) -> Res<()> {
        if self.sym(sym) {
            return Ok(());
        }
        self.wrong(sym)
    }

    fn need_word(&mut self, word: &str) -> Res<()> {
        if self.word(word) {
            return Ok(());
        }
        self.wrong(word)
    }

    /// One operand or literal, and nothing behind it.
    pub fn operand(text: &str) -> Res<Ex> {
        let mut p = Self::new(text)?;
        let ex = p.expression()?;
        match p.peek() {
            Tok::End => Ok(ex),
            _ => p.wrong("the end"),
        }
    }

    pub fn program(text: &str) -> Res<Vec<St>> {
        let mut p = Self::new(text)?;
        let out = p.block(&[])?;
        match p.peek() {
            Tok::End => Ok(out),
            _ => p.wrong("a statement"),
        }
    }

    /// Statements up to one of the words, which stays unread.
    fn block(&mut self, ends: &[&str]) -> Res<Vec<St>> {
        self.depth += 1;
        if self.depth > 100 {
            return Err("nested too deep".into());
        }
        let mut out = Vec::new();
        loop {
            while self.sym(";") {}
            if matches!(self.peek(), Tok::End) || ends.iter().any(|e| self.is_word(e)) {
                break;
            }
            // The next case begins with its value and not with a statement.
            if ends.contains(&"END_CASE") && self.label_of_case() {
                break;
            }
            self.statement(&mut out)?;
        }
        self.depth -= 1;
        Ok(out)
    }

    fn label_of_case(&self) -> bool {
        let mut n = 0;
        loop {
            match self.ahead(n) {
                Tok::Lit(_) | Tok::Local(_) | Tok::Quoted(_) | Tok::Sym("-" | "," | ".." | ".") => {
                }
                Tok::Sym(":") => return n > 0,
                _ => return false,
            }
            n += 1;
        }
    }

    fn statement(&mut self, out: &mut Vec<St>) -> Res<()> {
        let at = self.at();
        if let Tok::Word(word) = self.peek().clone() {
            match word.to_ascii_uppercase().as_str() {
                "REGION" => {
                    // Its name goes to the end of the line.
                    while self.at().0 == at.0 && !matches!(self.peek(), Tok::End) {
                        self.pos += 1;
                    }
                    out.extend(self.block(&["END_REGION"])?);
                    self.need_word("END_REGION")?;
                    self.sym(";");
                    return Ok(());
                }
                "IF" => {
                    let mut ways = Vec::new();
                    self.pos += 1;
                    loop {
                        let when = self.expression()?;
                        self.need_word("THEN")?;
                        ways.push((when, self.block(&["ELSIF", "ELSE", "END_IF"])?));
                        if !self.word("ELSIF") {
                            break;
                        }
                    }
                    let or = if self.word("ELSE") {
                        self.block(&["END_IF"])?
                    } else {
                        vec![]
                    };
                    self.need_word("END_IF")?;
                    out.push(St::If(ways, or, at));
                }
                "CASE" => {
                    self.pos += 1;
                    let of = self.expression()?;
                    self.need_word("OF")?;
                    let mut ways = Vec::new();
                    let mut or = vec![];
                    loop {
                        while self.sym(";") {}
                        if self.word("END_CASE") {
                            break;
                        }
                        if self.word("ELSE") {
                            self.sym(":");
                            or = self.block(&["END_CASE"])?;
                            self.need_word("END_CASE")?;
                            break;
                        }
                        let mut values = Vec::new();
                        loop {
                            let low = self.expression()?;
                            let high = if self.sym("..") {
                                self.expression()?
                            } else {
                                low.clone()
                            };
                            values.push((low, high));
                            if !self.sym(",") {
                                break;
                            }
                        }
                        self.need(":")?;
                        ways.push((values, self.block(&["ELSE", "END_CASE"])?));
                    }
                    out.push(St::Case(of, ways, or, at));
                }
                "FOR" => {
                    self.pos += 1;
                    let var = self.path()?;
                    self.need(":=")?;
                    let from = self.expression()?;
                    self.need_word("TO")?;
                    let to = self.expression()?;
                    let by = if self.word("BY") {
                        Some(self.expression()?)
                    } else {
                        None
                    };
                    self.need_word("DO")?;
                    let body = self.block(&["END_FOR"])?;
                    self.need_word("END_FOR")?;
                    out.push(St::For(var, from, to, by, body, at));
                }
                "WHILE" => {
                    self.pos += 1;
                    let when = self.expression()?;
                    self.need_word("DO")?;
                    let body = self.block(&["END_WHILE"])?;
                    self.need_word("END_WHILE")?;
                    out.push(St::While(when, body, at));
                }
                "REPEAT" => {
                    self.pos += 1;
                    let body = self.block(&["UNTIL"])?;
                    self.need_word("UNTIL")?;
                    let until = self.expression()?;
                    self.need_word("END_REPEAT")?;
                    out.push(St::Repeat(body, until, at));
                }
                "GOTO" => {
                    self.pos += 1;
                    let Tok::Word(to) = self.next() else {
                        return self.wrong("a label");
                    };
                    out.push(St::Goto(to));
                }
                "EXIT" => {
                    self.pos += 1;
                    out.push(St::Exit);
                }
                "CONTINUE" => {
                    self.pos += 1;
                    out.push(St::Continue);
                }
                "RETURN" => {
                    self.pos += 1;
                    out.push(St::Return);
                }
                "ENO" => {
                    self.pos += 1;
                    self.need(":=")?;
                    let value = self.expression()?;
                    out.push(St::Eno(value));
                }
                _ if matches!(self.ahead(1), Tok::Sym(":")) => {
                    self.pos += 2;
                    out.push(St::Label(word));
                    return Ok(());
                }
                _ => {
                    let call = self.primary()?;
                    out.push(St::Call(call, at));
                }
            }
            return self.end();
        }
        let path = self.path()?;
        if self.sym("(") {
            let args = self.arguments()?;
            out.push(St::Call(
                Ex::Call(Box::new(Callee::Path(path)), args, at),
                at,
            ));
            return self.end();
        }
        for (sym, op) in [
            ("+=", Op::Add),
            ("-=", Op::Sub),
            ("*=", Op::Mul),
            ("/=", Op::Div),
        ] {
            if self.sym(sym) {
                let value = self.expression()?;
                let sum = Ex::Bin(op, Box::new(Ex::Var(path.clone())), Box::new(value));
                out.push(St::Assign(vec![path], sum, at));
                return self.end();
            }
        }
        let mut targets = vec![path];
        self.need(":=")?;
        // `#a := #b := 0`
        loop {
            let back = self.pos;
            if !matches!(
                self.peek(),
                Tok::Local(_) | Tok::Quoted(_) | Tok::Absolute(_)
            ) {
                break;
            }
            match self.path() {
                Ok(path) if self.sym(":=") => targets.push(path),
                _ => {
                    self.pos = back;
                    break;
                }
            }
        }
        let value = self.expression()?;
        out.push(St::Assign(targets, value, at));
        self.end()
    }

    fn end(&mut self) -> Res<()> {
        // The last statement of a block may stand without one.
        let closes = matches!(self.peek(), Tok::End)
            || matches!(self.peek(), Tok::Word(w) if w.to_ascii_uppercase().starts_with("END_"));
        match self.sym(";") || closes {
            true => Ok(()),
            false => self.wrong(";"),
        }
    }

    pub fn path(&mut self) -> Res<Path> {
        let at = self.at();
        let root = match self.next() {
            Tok::Local(name) => Root::Local(name),
            Tok::Quoted(name) => Root::Global(name),
            Tok::Absolute(text) => Root::Absolute(text),
            _ => {
                self.pos -= 1;
                return self.wrong("a variable");
            }
        };
        let mut segs = Vec::new();
        loop {
            if self.sym("[") {
                let mut index = vec![self.expression()?];
                while self.sym(",") {
                    index.push(self.expression()?);
                }
                self.need("]")?;
                segs.push(Seg::Index(index));
            } else if self.sym(".") {
                segs.push(match self.next() {
                    Tok::Slice(kind, n) => Seg::Slice(kind, n),
                    Tok::Word(name) | Tok::Quoted(name) => Seg::Field(name),
                    // `DTL` has no such member, but a structure can: `.1st`.
                    Tok::Lit(name) => Seg::Field(name),
                    _ => return self.wrong("a member"),
                });
            } else {
                return Ok(Path { root, segs, at });
            }
        }
    }

    fn arguments(&mut self) -> Res<Vec<Arg>> {
        let mut out = Vec::new();
        while !self.sym(")") {
            let name = match (self.peek().clone(), self.ahead(1)) {
                (Tok::Word(name) | Tok::Quoted(name), Tok::Sym(":=" | "=>")) => Some(name),
                _ => None,
            };
            let mut arrow = false;
            if name.is_some() {
                self.pos += 1;
                arrow = self.sym("=>") || !self.sym(":=");
            }
            // An output that nobody takes: `ET => ,`
            if name.is_some() && matches!(self.peek(), Tok::Sym("," | ")")) {
                self.sym(",");
                continue;
            }
            let ex = self.expression()?;
            out.push(Arg {
                name,
                out: arrow,
                ex,
            });
            if !self.sym(",") {
                self.need(")")?;
                break;
            }
        }
        Ok(out)
    }

    pub fn expression(&mut self) -> Res<Ex> {
        self.depth += 1;
        if self.depth > 200 {
            return Err("nested too deep".into());
        }
        let out = self.binary(0);
        self.depth -= 1;
        out
    }

    fn operator(&self) -> Option<(Op, u8)> {
        Some(match self.peek() {
            Tok::Word(w) => match w.to_ascii_uppercase().as_str() {
                "OR" => (Op::Or, 1),
                "XOR" => (Op::Xor, 2),
                "AND" => (Op::And, 3),
                "DIV" => (Op::Div, 7),
                "MOD" => (Op::Mod, 7),
                _ => return None,
            },
            Tok::Sym(s) => match *s {
                "&" => (Op::And, 3),
                "=" => (Op::Eq, 4),
                "<>" => (Op::Ne, 4),
                "<" => (Op::Lt, 5),
                "<=" => (Op::Le, 5),
                ">" => (Op::Gt, 5),
                ">=" => (Op::Ge, 5),
                "+" => (Op::Add, 6),
                "-" => (Op::Sub, 6),
                "*" => (Op::Mul, 7),
                "/" => (Op::Div, 7),
                "**" => (Op::Pow, 9),
                _ => return None,
            },
            _ => return None,
        })
    }

    fn binary(&mut self, least: u8) -> Res<Ex> {
        let mut left = self.unary()?;
        while let Some((op, rank)) = self.operator().filter(|(_, rank)| *rank > least) {
            self.pos += 1;
            let right = self.binary(rank)?;
            left = Ex::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn unary(&mut self) -> Res<Ex> {
        self.depth += 1;
        if self.depth > 200 {
            return Err("nested too deep".into());
        }
        let out = self.signed();
        self.depth -= 1;
        out
    }

    fn signed(&mut self) -> Res<Ex> {
        if self.word("NOT") {
            // Binds closer than every operator.
            return Ok(Ex::Not(Box::new(self.unary()?)));
        }
        if self.sym("+") {
            return self.unary();
        }
        if self.sym("-") {
            if let Tok::Lit(text) = self.peek().clone() {
                if text.starts_with(|c: char| c.is_ascii_digit()) && !text.contains('#') {
                    self.pos += 1;
                    return Ok(Ex::Lit(format!("-{text}")));
                }
            }
            let inner = self.unary()?;
            return Ok(Ex::Neg(Box::new(inner)));
        }
        self.primary()
    }

    fn primary(&mut self) -> Res<Ex> {
        let at = self.at();
        if self.sym("(") {
            let inner = self.expression()?;
            self.need(")")?;
            return Ok(inner);
        }
        match self.peek().clone() {
            Tok::Lit(text) => {
                self.pos += 1;
                Ok(Ex::Lit(text))
            }
            Tok::Word(word) => {
                self.pos += 1;
                if self.sym("(") {
                    let args = self.arguments()?;
                    return Ok(Ex::Call(Box::new(Callee::Name(word)), args, at));
                }
                match word.to_ascii_lowercase().as_str() {
                    "true" | "false" => Ok(Ex::Lit(word)),
                    _ => Ok(Ex::Call(Box::new(Callee::Name(word)), vec![], at)),
                }
            }
            Tok::Local(_) | Tok::Quoted(_) | Tok::Absolute(_) => {
                let path = self.path()?;
                if self.sym("(") {
                    let args = self.arguments()?;
                    return Ok(Ex::Call(Box::new(Callee::Path(path)), args, at));
                }
                Ok(Ex::Var(path))
            }
            _ => self.wrong("a value"),
        }
    }
}
