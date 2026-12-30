//! Tables of tags and checks of names and addresses.

use super::operands::double_type;
use super::*;

impl Exporter<'_> {
    /// The PLC tags: those of the user, and one for each address without a tag.
    pub(super) fn tag_list(&mut self) -> Vec<TagOut> {
        self.at = "tags".into();
        let mut list = Vec::new();
        for tag in &self.project.tags {
            if tag.area == MemArea::Holding
                || tag.name.contains('.')
                || tag.area == MemArea::Constant
            {
                continue;
            }
            let more = tag.siemens.clone().unwrap_or_default();
            list.push(TagOut {
                name: tag.name.clone(),
                r#type: type_name(tag.data_type),
                address: {
                    let a = Address {
                        area: tag.area,
                        index: tag.index,
                        bit: None,
                        high: None,
                    };
                    match tag.data_type.is_double() {
                        true => format_double(&a),
                        false => format_siemens(&a),
                    }
                },
                comment: tag.comment.clone(),
                accessible: more.accessible,
                writable: more.writable,
                visible: more.visible,
                table: more.table,
            });
        }
        for &(area, index) in self.used.keys() {
            if area == MemArea::Holding || self.tags.contains_key(&(area, index)) {
                continue;
            }
            let a = Address {
                area,
                index,
                bit: None,
                high: None,
            };
            list.push(TagOut {
                name: automatic_name(&a),
                r#type: type_name(self.data_type(&a)),
                address: format_siemens(&a),
                comment: String::new(),
                accessible: true,
                writable: true,
                visible: true,
                table: String::new(),
            });
        }
        for (&(area, index), data_type) in &self.doubles {
            if area == MemArea::Holding || self.tags.contains_key(&(area, index)) {
                continue;
            }
            let a = Address {
                area,
                index,
                bit: None,
                high: None,
            };
            list.push(TagOut {
                name: automatic_double(&a),
                r#type: double_type(*data_type),
                address: format_double(&a),
                comment: String::new(),
                accessible: true,
                writable: true,
                visible: true,
                table: String::new(),
            });
        }
        list
    }

    // -- checks of the whole -------------------------------------------------

    pub(super) fn check_names(&mut self, blocks: &[Block], tags: &[TagOut]) {
        self.at = "names".into();
        let mut seen = BTreeSet::new();
        let names = blocks
            .iter()
            .map(|b| &b.name)
            .chain(tags.iter().map(|t| &t.name));
        let names: Vec<String> = names.cloned().collect();
        for name in names {
            // TIA Portal does not tell capital letters from small ones.
            if !seen.insert(name.to_lowercase()) {
                self.error(format!(
                    "the name {name} is used twice; TIA Portal needs different ones"
                ));
            }
            if name.trim().is_empty() || name.contains('"') || name.chars().count() > 125 {
                self.error(format!("TIA Portal does not take the name `{name}`"));
            }
        }
    }

    /// Bits and words are apart here, but share their bytes in a PLC of Siemens.
    pub(super) fn check_overlaps(&mut self) {
        self.at = "memory".into();
        let used: Vec<Key> = self.used.keys().copied().collect();
        for &(area, index) in &used {
            let in_block = self
                .tags
                .get(&(area, index))
                .is_some_and(|t| t.name.contains('.'));
            if !is_bit(area) || in_block {
                continue;
            }
            let bit = Address {
                area,
                index,
                bit: None,
                high: None,
            };
            let text = format_siemens(&bit);
            let word = index / 16;
            let word = match area {
                MemArea::Discrete => (MemArea::InputReg, word),
                MemArea::Coil => (MemArea::MemoryWord, crate::plc::siemens::QW_BASE + word),
                _ => (MemArea::MemoryWord, word),
            };
            let upper = word.1.checked_sub(1).map(|i| (word.0, i));
            let double = [Some(word), upper]
                .into_iter()
                .flatten()
                .find(|k| self.doubles.contains_key(k));
            if let Some((area, index)) = double {
                let a = Address {
                    area,
                    index,
                    bit: None,
                    high: None,
                };
                self.warn(format!(
                    "{text} is a part of {}: in the PLC writing one changes the other, but not in \
                     the simulator",
                    format_double(&a)
                ));
            }
            if used.contains(&word) {
                let word = Address {
                    area: word.0,
                    index: word.1,
                    bit: None,
                    high: None,
                };
                self.warn(format!(
                    "{text} is a part of {}: in the PLC writing one changes the other, but not in \
                     the simulator",
                    format_siemens(&word)
                ));
            }
        }
    }
}
