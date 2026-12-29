//! Reading SCL and STL as text.

use super::*;

/// What of `path` is behind `whole`: `Some("")` if they are the same.
pub(super) fn behind<'p>(path: &'p str, whole: &str) -> Option<&'p str> {
    let head = path.get(..whole.len())?;
    let rest = path.get(whole.len()..)?;
    (!whole.is_empty()
        && head.to_lowercase() == whole.to_lowercase()
        && (rest.is_empty() || rest.starts_with(['.', '['])))
    .then_some(rest)
}

/// The first name of a path behind its `#`, without quotes, and what follows it.
pub(super) fn first_name(path: &str) -> Option<(&str, &str)> {
    let path = path.strip_prefix(['#', '.']).unwrap_or(path);
    if let Some(quoted) = path.strip_prefix('"') {
        let end = quoted.find('"')?;
        return Some((quoted.get(..end)?, quoted.get(end + 1..)?));
    }
    let end = path.find(['.', '[']).unwrap_or(path.len());
    Some((path.get(..end)?, path.get(end..)?)).filter(|(name, _)| !name.is_empty())
}

/// All variables in an expression, without the blocks that it calls.
pub(super) fn variables(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(['"', '#', '\'']) {
        let from = rest.get(at..).unwrap_or_default();
        let before = rest.get(..at).unwrap_or_default();
        // `T#5s` and `16#FF` are values.
        let literal = from.starts_with('#') && before.ends_with(|c: char| c.is_alphanumeric());
        if from.starts_with('\'') || literal {
            let skip = from.get(1..).unwrap_or_default();
            let end = match literal {
                true => skip
                    .find(|c: char| !c.is_alphanumeric() && c != '_')
                    .unwrap_or(skip.len()),
                false => skip.find('\'').map_or(skip.len(), |e| e + 1),
            };
            rest = skip.get(end..).unwrap_or_default();
            continue;
        }
        let end = end_of(from);
        let name = from.get(..end).unwrap_or_default();
        rest = from.get(end.max(1)..).unwrap_or_default();
        let known = out.iter().any(|o| o == name);
        if name.len() > 1 && !known && !rest.trim_start().starts_with('(') {
            out.push(name.to_string());
        }
    }
    out
}

/// Where a variable ends that a text begins with.
pub(super) fn end_of(text: &str) -> usize {
    let (mut quoted, mut depth) = (false, 0usize);
    for (at, c) in text.char_indices() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '#' if at == 0 || depth > 0 => {}
            '[' => depth += 1,
            ']' if depth > 0 => depth -= 1,
            _ if depth > 0 => {}
            '.' => {
                // A range or the end of a sentence is no member.
                let next = text.get(at + 1..).and_then(|r| r.chars().next());
                if !next.is_some_and(|n| n.is_alphanumeric() || n == '_' || n == '"' || n == '%') {
                    return at;
                }
            }
            c if c.is_alphanumeric() || c == '_' || c == '%' => {}
            _ => return at,
        }
    }
    text.len()
}

pub(super) fn cut(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").chars().take(MAX_TEXT).collect()
}

/// Blanks where a text has comments, so that every place stays where it is.
pub(super) fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut block, mut line) = (false, false);
    let mut quote = None;
    let mut all = text.chars().peekable();
    while let Some(c) = all.next() {
        let next = all.peek().copied();
        if c == '\n' {
            line = false;
            quote = None;
            out.push(c);
            continue;
        }
        if block || line {
            if block && c == '*' && next == Some(')') {
                all.next();
                block = false;
                out.push_str("  ");
            } else {
                out.extend(std::iter::repeat_n(' ', c.len_utf8()));
            }
            continue;
        }
        match (quote, c, next) {
            (Some(q), ..) => {
                if c == q {
                    quote = None;
                }
                out.push(c);
            }
            (None, '"' | '\'', _) => {
                quote = Some(c);
                out.push(c);
            }
            (None, '/', Some('/')) => {
                line = true;
                out.push(' ');
            }
            (None, '(', Some('*')) => {
                all.next();
                block = true;
                out.push_str("  ");
            }
            _ => out.push(c),
        }
    }
    out
}

/// Every place where a text names exactly this variable.
pub(super) fn places(text: &str, name: &str) -> Vec<usize> {
    let (low, wanted) = (text.to_ascii_lowercase(), name.to_ascii_lowercase());
    let found = low.match_indices(&wanted).map(|(at, _)| at);
    found
        .filter(|at| {
            let before = low.get(..*at).unwrap_or_default();
            let after = low.get(at + wanted.len()..).unwrap_or_default();
            !before.ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '#'))
                && !after.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '['))
        })
        .collect()
}

/// An expression up to where it ends: at one of these outside of all brackets.
pub(super) fn until<'t>(text: &'t str, ends: &[char]) -> &'t str {
    let (mut depth, mut quoted) = (0usize, false);
    for (at, c) in text.char_indices() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            c if depth == 0 && ends.contains(&c) => return text.get(..at).unwrap_or_default(),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    text
}

pub(super) fn logic(kind: &str) -> bool {
    matches!(
        kind,
        "a" | "o"
            | "x"
            | "not"
            | "contact"
            | "pbox"
            | "nbox"
            | "pcontact"
            | "ncontact"
            | "eq"
            | "ne"
            | "gt"
            | "ge"
            | "lt"
            | "le"
            | "sr"
            | "rs"
    )
}
