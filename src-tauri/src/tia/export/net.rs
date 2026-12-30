//! One network as parts and wires.

use super::*;

/// Where the power of a network comes from, or an operand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Source {
    Rail,
    Pin(u32, &'static str),
    Operand(u32),
}

#[derive(Default)]
pub(super) struct Net {
    pub(super) last: u32,
    pub(super) accesses: String,
    parts: String,
    wires: Vec<(Source, Vec<String>)>,
    /// Outputs of timers and counters.
    pub(super) blocks: Vec<(u32, &'static str)>,
}
impl Net {
    pub(super) fn id(&mut self) -> u32 {
        // TIA Portal itself starts with 21.
        self.last = self.last.max(20) + 1;
        self.last
    }

    pub(super) fn part(&mut self, name: &str, attrs: &str, inner: &str) -> u32 {
        let id = self.id();
        self.parts.push_str(&match inner {
            "" => format!("<Part Name=\"{name}\" UId=\"{id}\"{attrs} />"),
            _ => format!("<Part Name=\"{name}\" UId=\"{id}\"{attrs}>{inner}</Part>"),
        });
        id
    }

    pub(super) fn connect(&mut self, source: &Source, id: u32, pin: &str) {
        self.sink(source, format!("<NameCon UId=\"{id}\" Name=\"{pin}\" />"));
    }

    fn sink(&mut self, source: &Source, sink: String) {
        // Power fans out from one wire, but every operand has a wire of its own.
        match self.wires.iter_mut().find(|(s, _)| s == source) {
            Some((_, sinks)) => sinks.push(sink),
            None => self.wires.push((source.clone(), vec![sink])),
        }
    }

    pub(super) fn output(&mut self, id: u32, pin: &'static str, access: u32) {
        self.sink(
            &Source::Pin(id, pin),
            format!("<IdentCon UId=\"{access}\" />"),
        );
    }

    /// TIA Portal wants to be told that an output of a block goes nowhere.
    pub(super) fn leave_open(&mut self, id: u32, pin: &'static str) {
        let end = self.id();
        self.sink(&Source::Pin(id, pin), format!("<OpenCon UId=\"{end}\" />"));
    }

    pub(super) fn write(mut self, version: u32) -> String {
        for (block, pin) in std::mem::take(&mut self.blocks) {
            let q = Source::Pin(block, pin);
            if !self.wires.iter().any(|(source, _)| *source == q) {
                self.leave_open(block, pin);
            }
        }
        let mut wires = String::new();
        for (source, sinks) in std::mem::take(&mut self.wires) {
            let source = match source {
                Source::Rail => "<Powerrail />".to_string(),
                Source::Pin(id, pin) => format!("<NameCon UId=\"{id}\" Name=\"{pin}\" />"),
                Source::Operand(id) => format!("<IdentCon UId=\"{id}\" />"),
            };
            let id = self.id();
            wires.push_str(&format!(
                "<Wire UId=\"{id}\">{source}{}</Wire>",
                sinks.concat()
            ));
        }
        let schema = if version >= 19 { 5 } else { 4 };
        format!(
            "<FlgNet xmlns=\"http://www.siemens.com/automation/Openness/SW/NetworkSource/FlgNet/v{schema}\">\
             <Parts>{}{}</Parts><Wires>{wires}</Wires></FlgNet>",
            self.accesses, self.parts
        )
    }
}

pub(super) fn text_items(id: &mut u32, composition: &str, culture: &str, text: &str) -> String {
    let (outer, inner) = (*id, *id + 1);
    *id += 2;
    format!(
        "<MultilingualText ID=\"{outer:X}\" CompositionName=\"{composition}\"><ObjectList>\
         <MultilingualTextItem ID=\"{inner:X}\" CompositionName=\"Items\"><AttributeList>\
         <Culture>{}</Culture><Text>{}</Text></AttributeList></MultilingualTextItem>\
         </ObjectList></MultilingualText>",
        escape(culture),
        escape(text)
    )
}

/// The first line of a comment is the title of the network, which TIA Portal limits.
pub(super) fn title_and_comment(text: &str) -> (String, String) {
    let (first, rest) = text.trim().split_once('\n').unwrap_or((text.trim(), ""));
    if first.chars().count() <= 128 {
        return (first.trim().to_string(), rest.trim().to_string());
    }
    (
        first.chars().take(125).collect::<String>() + "...",
        text.trim().to_string(),
    )
}
