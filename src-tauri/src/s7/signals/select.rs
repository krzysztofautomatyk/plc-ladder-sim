//! Signals that a page shows.

use super::*;

/// Which signals somebody asks for. All that is given has to fit.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Filter {
    /// Words in the name, comment or address.
    pub query: String,
    pub device: String,
    pub unit: String,
    /// `any`, `config`, `name` or `none`.
    pub safety: String,
    pub shape: String,
    /// Only what is on no screen yet.
    pub unplaced: bool,
    pub spare: bool,
}

pub fn select<'a>(
    all: &'a [Signal],
    filter: &Filter,
    placed: &HashSet<String>,
) -> Result<Vec<&'a Signal>, String> {
    let known = |given: &str, of: &[&str]| given.is_empty() || of.contains(&given);
    if !known(&filter.safety, &["any", "config", "name", "none"])
        || !known(&filter.shape, &["input", "output", "value", "net"])
    {
        return Err(
            "BAD_VALUES: safety is any, config, name or none; shape is input, output, value or net"
                .into(),
        );
    }
    let query = filter.query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let same = |a: &str, b: &str| b.trim().is_empty() || a.eq_ignore_ascii_case(b.trim());
    let fits = |s: &&Signal| {
        let text = format!("{} {} {} {}", s.name, s.second, s.comment, s.address).to_lowercase();
        words.iter().all(|w| text.contains(w))
            && same(&s.device, &filter.device)
            && same(&s.unit, &filter.unit)
            && (filter.shape.is_empty() || filter.shape == s.shape)
            && match filter.safety.as_str() {
                "" => true,
                "any" => !s.safety.is_empty(),
                "none" => s.safety.is_empty(),
                own => own == s.safety,
            }
            && (filter.spare || !s.spare)
            && !(filter.unplaced && placed.contains(&s.name))
    };
    Ok(all.iter().filter(fits).collect())
}

/// An entry of a group on the drawing.
pub fn mark(s: &Signal) -> Value {
    match s.second.is_empty() {
        true => json!({"to": s.name}),
        false => json!({"to": s.name, "second": s.second}),
    }
}

/// Signals for a client, one line for each and without what is empty.
pub fn told(all: &[Signal], some: &[&Signal], placed: &HashSet<String>) -> String {
    let there = |s: &&Signal| placed.contains(&s.name);
    let head = json!({
        "fitting": some.len(), "inProject": all.len(), "onDrawing": all.iter().filter(there).count(),
    });
    let line = |s: &&Signal| {
        let mut v = json!(s);
        if let Some(of) = v.as_object_mut() {
            of.retain(|_, v| v != "" && v != false);
            if there(s) {
                of.insert("onDrawing".into(), json!(true));
            }
        }
        v.to_string()
    };
    let lines = std::iter::once(head.to_string()).chain(some.iter().map(line));
    lines.collect::<Vec<_>>().join("\n")
}

/// The names that are on a screen of a drawing.
pub fn placed(hmi: &Value) -> HashSet<String> {
    list(hmi, "screens")
        .flat_map(|s| list(s, "items"))
        .flat_map(marked)
        .map(str::to_string)
        .collect()
}

pub(super) fn marked(item: &Value) -> impl Iterator<Item = &str> {
    list(item, "signals").filter_map(|m| m.get("to")?.as_str())
}
