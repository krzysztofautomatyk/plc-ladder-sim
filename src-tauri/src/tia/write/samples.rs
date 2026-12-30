//! Patterns from the other blocks of the CPU. Only TIA Portal knows which version of an
//! instruction fits a CPU, and a block that already has one tells it.

use super::*;

#[derive(Debug, Default)]
pub struct Samples {
    /// Boxes by their name.
    pub(super) boxes: HashMap<String, Node>,
    /// Instructions in SCL by their name, one for each type that they are made for.
    scl: HashMap<String, Vec<Node>>,
    /// Data types of the system with their versions.
    pub(super) versions: HashMap<String, String>,
}

/// The types that TIA Portal has chosen for an instruction, `Int` for a `LIMIT` of Int.
fn types(sample: &Node) -> Vec<&str> {
    let all = sample.all("TemplateValue");
    all.filter(|t| t.attr("Type") == Some("Type"))
        .map(|t| t.text.trim())
        .collect()
}

impl Samples {
    /// Of the files of a CPU. One that cannot be read is passed over: it is only a source.
    pub fn of<'f>(files: impl Iterator<Item = &'f str>) -> Self {
        let mut out = Self::default();
        for root in files.filter_map(|f| xml::parse(f).ok()) {
            out.learn(&root, false);
        }
        out
    }

    fn learn(&mut self, node: &Node, scl: bool) {
        let scl = scl || node.name == "StructuredText";
        let name = node.attr("Name").unwrap_or_default();
        match node.name.as_str() {
            "Part" => {
                let known = self.boxes.entry(name.into());
                known.or_insert_with(|| node.clone());
            }
            "Instruction" if scl => {
                let known = self.scl.entry(name.to_lowercase()).or_default();
                if !known.iter().any(|k| types(k) == types(node)) {
                    known.push(node.clone());
                }
            }
            "Member" => {
                let kind = node.attr("Datatype").unwrap_or_default();
                if let Some(version) = node.attr("Version") {
                    let known = self.versions.entry(kind.into());
                    known.or_insert_with(|| version.into());
                }
            }
            _ => {}
        }
        node.children.iter().for_each(|c| self.learn(c, scl));
    }

    /// An instruction for operands of these types. With another type TIA Portal would convert
    /// them without a word, so such a pattern does not fit.
    pub(super) fn instruction(&self, name: &str, operands: &[String]) -> Option<&Node> {
        let fits = |kind: &str| {
            let same = |o: &String| o.eq_ignore_ascii_case(kind);
            !operands.is_empty() && operands.iter().all(same)
        };
        let known = self.scl.get(&name.to_lowercase())?;
        known.iter().find(|n| types(n).into_iter().all(fits))
    }
}
