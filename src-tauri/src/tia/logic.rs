//! Everything in a block that runs: its networks, and the operations, transitions, conditions and actions of a GRAPH
//! sequence. Whoever asks what the program uses has to look at all of it.

use super::mirror::{Body, Graph};

pub struct Logic<'a> {
    /// Counted from 1, as TIA Portal shows it; 0 in a sequence.
    pub network: usize,
    /// The step or transition of a sequence, for example `T3 Ready`; empty for a network.
    pub place: String,
    pub graph: Option<&'a Graph>,
    pub text: Option<&'a str>,
    /// Statements instead of a structured text.
    pub stl: bool,
    /// The text is what a step sets while it is active.
    pub action: bool,
}

pub fn logic(body: &Body) -> Vec<Logic<'_>> {
    let mut out: Vec<Logic> = Vec::new();
    for (n, net) in body.networks.iter().enumerate() {
        out.push(Logic {
            network: n + 1,
            place: String::new(),
            graph: net.graph.as_ref(),
            text: net.text.as_deref(),
            stl: net.language.ends_with("STL"),
            action: false,
        });
    }
    let Some(sequence) = &body.sequence else {
        return out;
    };
    let of = |place: String, graph, text, action| Logic {
        network: 0,
        place,
        graph,
        text,
        stl: false,
        action,
    };
    for net in sequence.before.iter().chain(&sequence.after) {
        out.push(of(
            "GRAPH".into(),
            net.graph.as_ref(),
            net.text.as_deref(),
            false,
        ));
    }
    let named = |letter: char, number: u32, name: &str| {
        format!("{letter}{number} {name}").trim().to_string()
    };
    for step in &sequence.steps {
        let place = named('S', step.number, &step.name);
        for (_, graph) in &step.conditions {
            out.push(of(place.clone(), Some(graph), None, false));
        }
        for (qualifier, text) in &step.actions {
            // Without a qualifier it is a comment or not finished yet.
            if !qualifier.is_empty() {
                out.push(of(place.clone(), None, Some(text), true));
            }
        }
    }
    for transition in &sequence.transitions {
        let place = named('T', transition.number, &transition.name);
        out.push(of(place, transition.graph.as_ref(), None, false));
    }
    out
}

/// What follows a name and still belongs to the operand: `.Member`, `."My member"` and `[#i]`.
fn after_path(mut rest: &str) -> &str {
    loop {
        let next = if let Some(member) = rest.strip_prefix('.') {
            match member.strip_prefix('"') {
                Some(quoted) => quoted.find('"').and_then(|end| quoted.get(end + 1..)),
                None => {
                    let end = member.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '%'));
                    member.get(end.unwrap_or(member.len())..)
                }
            }
        } else if let Some(index) = rest.strip_prefix('[') {
            index.find(']').and_then(|end| index.get(end + 1..))
        } else {
            None
        };
        match next {
            Some(next) if next.len() < rest.len() => rest = next,
            _ => return rest,
        }
    }
}

/// Whether the text before stands within the brackets of a call or a function.
fn within_call(before: &str) -> bool {
    let mut depth = 0i32;
    let statement = before.rsplit(';').next().unwrap_or_default();
    for c in statement.chars() {
        depth += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
    }
    depth > 0
}

/// What a text does with an operand: `R`, `W` or `RW`. It is empty when only the called block knows, and `None` when
/// the operand is not there.
pub fn access_in(logic: &Logic, wanted: &str) -> Option<&'static str> {
    let text = logic.text?;
    let (mut found, mut reads, mut writes) = (false, false, false);
    let code: Vec<&str> = text
        .lines()
        .map(|l| l.split("//").next().unwrap_or_default())
        .collect();
    let code = code.join("\n");
    for (at, _) in code.match_indices(wanted) {
        let rest = code.get(at + wanted.len()..).unwrap_or_default();
        let before = code.get(..at).unwrap_or_default();
        let name = |c: char| c.is_alphanumeric() || c == '_';
        if rest.starts_with(name) || before.ends_with(|c: char| name(c) || c == '.') {
            continue;
        }
        found = true;
        let behind = after_path(rest).trim_start();
        let ahead = before.trim_end();
        if logic.stl {
            let line = before.rsplit('\n').next().unwrap_or_default();
            // A label stands in front of the statement.
            let mut words = line.split_whitespace().filter(|w| !w.ends_with(':'));
            match words.next_back() {
                Some("=" | "S" | "R" | "T") => writes = true,
                Some(":=" | "=>" | "CALL") | None => {}
                Some(_) => reads = true,
            }
        } else if behind.starts_with(":=") || ahead.ends_with("=>") {
            writes = true;
        } else if ["+=", "-=", "*=", "/="]
            .iter()
            .any(|op| behind.starts_with(op))
        {
            (reads, writes) = (true, true);
        } else if logic.action && !code.contains(":=") {
            writes = true;
        } else if ahead.ends_with(":=") && within_call(ahead) {
            // An input reads it and an in-out changes it: the text does not say which one it is.
        } else {
            reads = true;
        }
    }
    found.then_some(match (reads, writes) {
        (true, true) => "RW",
        (true, false) => "R",
        (false, true) => "W",
        (false, false) => "",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn access(text: &str, wanted: &str, stl: bool, action: bool) -> Option<&'static str> {
        let logic = Logic {
            network: 1,
            place: String::new(),
            graph: None,
            text: Some(text),
            stl,
            action,
        };
        access_in(&logic, wanted)
    }

    #[test]
    fn a_text_tells_reading_from_writing() {
        let scl = |text, wanted| access(text, wanted, false, false);
        assert_eq!(scl("#a := #b + 1;", "#a"), Some("W"));
        assert_eq!(scl("#a := #b + 1;", "#b"), Some("R"));
        assert_eq!(scl("#a := #a + 1;", "#a"), Some("RW"));
        assert_eq!(scl("#n += 1;", "#n"), Some("RW"));
        assert_eq!(scl("\"DB\".x[#i].y := 1;", "\"DB\".x"), Some("W"));
        assert_eq!(scl("\"DB\".x[#i].y := 1;", "#i"), Some("R"));
        assert_eq!(scl("\"F\"(In := #a, Out => #b);", "#a"), Some(""));
        assert_eq!(scl("\"F\"(In := #a, Out => #b);", "#b"), Some("W"));
        assert_eq!(scl("IF #ab THEN // #a := 1", "#a"), None);
        assert_eq!(scl("#c := ABS(#a);", "#a"), Some("R"));
    }

    #[test]
    fn statements_and_actions_have_words_of_their_own() {
        let stl = |text, wanted| access(text, wanted, true, false);
        let text = "M1: A \"Start\"\n = \"Motor\"\n L 5\n T \"Speed\"\n CALL \"F\"\n  In := \"X\"";
        assert_eq!(stl(text, "\"Start\""), Some("R"));
        assert_eq!(stl(text, "\"Motor\""), Some("W"));
        assert_eq!(stl(text, "\"Speed\""), Some("W"));
        assert_eq!(stl(text, "\"X\""), Some(""));
        assert_eq!(access("\"Motor\"", "\"Motor\"", false, true), Some("W"));
        assert_eq!(access("\"n\" := \"m\"", "\"m\"", false, true), Some("R"));
    }
}
