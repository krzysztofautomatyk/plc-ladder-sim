//! Characters of a network to its words.

use super::*;

// ---------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Token {
    Word(String),
    /// A number, with `ms` or `s` already counted in: its unit is milliseconds
    /// when the flag is set.
    Number(u32, bool),
    /// A number with a sign or a decimal point, or a long one: for typed boxes.
    Decimal(String),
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

pub(super) fn tokens(text: &str) -> Parsed<Vec<(usize, Token)>> {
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
            ('-', digit) if digit.is_ascii_digit() => {
                let digits: String = chars.iter().skip(i + 1).take_while(in_number).collect();
                let length = digits.chars().count() + 1;
                (decimal(&format!("-{digits}"), column)?, length)
            }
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
                    match duration(&word) {
                        Some(token) => token,
                        None => decimal(&word, column)?,
                    }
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

fn in_number(c: &&char) -> bool {
    c.is_ascii_digit() || **c == '.'
}

fn decimal(text: &str, column: usize) -> Parsed<Token> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let good = digits.chars().all(|c| in_number(&&c)) && text.parse::<f64>().is_ok();
    match good && !digits.ends_with('.') {
        true => Ok(Token::Decimal(text.to_string())),
        false => Err(NotationError {
            column,
            message: format!("`{text}` is not a number; write 500, 500ms or 2s"),
        }),
    }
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
