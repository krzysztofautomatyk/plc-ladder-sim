//! Characters to words.

use super::*;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Tok {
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

pub(super) fn tokens(text: &str) -> Result<Vec<(Tok, At)>, String> {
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
