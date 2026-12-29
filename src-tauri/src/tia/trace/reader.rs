//! Reading networks of LAD and FBD.

use super::*;

impl Reader<'_, '_> {
    pub(super) fn full(&self, operand: &str) -> String {
        self.tracer.full(self.item, self.bound, operand)
    }

    pub(super) fn part(&self, id: u32) -> Option<&Part> {
        self.graph.parts.iter().find(|p| p.id == id)
    }

    pub(super) fn turned(part: &Part, pin: &str, ex: Ex) -> Ex {
        match part.negated.iter().any(|n| same(n, pin)) {
            true => ex.not(),
            false => ex,
        }
    }

    fn read(&self, part: &Part, pin: &str) -> Option<String> {
        let found = part.reads.iter().find(|(name, _)| same(name, pin));
        found.map(|(_, text)| self.full(text))
    }

    pub(super) fn input(&self, part: &Part, pin: &str) -> Option<Ex> {
        let wires = self.graph.wires.iter();
        let feeds: Vec<Ex> = wires
            .filter(|w| w.2 == part.id && same(&w.3, pin))
            .map(|(from, out, ..)| match (from, self.part(*from)) {
                (0, _) => Ex::one("TRUE"),
                (_, Some(from)) => self.output(from, out),
                _ => Ex::one("?"),
            })
            .collect();
        let ex = match feeds.is_empty() {
            true => Ex::one(self.read(part, pin)?),
            false => Ex::join(feeds, Bond::Or),
        };
        Some(Self::turned(part, pin, ex))
    }

    pub(super) fn flow(&self, part: &Part) -> Ex {
        let pre = self.input(part, "pre").or_else(|| self.input(part, "in"));
        pre.unwrap_or_else(|| Ex::one("TRUE"))
    }

    pub(super) fn output(&self, part: &Part, pin: &str) -> Ex {
        self.boxes.set(self.boxes.get() + 1);
        if self.boxes.get() > MAX_BOXES {
            return Ex::one("?");
        }
        let kind = part.name.to_lowercase();
        let relation = match kind.as_str() {
            "eq" => "=",
            "ne" => "<>",
            "gt" => ">",
            "ge" => ">=",
            "lt" => "<",
            "le" => "<=",
            _ => "",
        };
        let operand = || self.input(part, "operand").unwrap_or_else(|| Ex::one("?"));
        let ex = match kind.as_str() {
            _ if !part.call.is_empty() => self.of_box(part, pin),
            "contact" => Ex::join(vec![self.flow(part), operand()], Bond::And),
            "not" => self.flow(part).not(),
            "a" | "o" | "x" => {
                let count = part.card.unwrap_or(2).clamp(1, 1000);
                let all = (1..=count).filter_map(|i| self.input(part, &format!("in{i}")));
                let bond = match kind.as_str() {
                    "a" => Bond::And,
                    "o" => Bond::Or,
                    _ => Bond::Xor,
                };
                Ex::join(all.collect(), bond)
            }
            "pbox" | "nbox" => {
                self.edge.set(true);
                let ex = self.flow(part);
                if kind == "nbox" {
                    ex.not()
                } else {
                    ex
                }
            }
            "pcontact" | "ncontact" => {
                self.edge.set(true);
                let of = operand();
                let of = if kind == "ncontact" { of.not() } else { of };
                Ex::join(vec![self.flow(part), of], Bond::And)
            }
            "sr" | "rs" => operand(),
            k if k.ends_with("coil") => self.flow(part),
            _ if !relation.is_empty() => {
                let side = |pin| self.input(part, pin).unwrap_or_else(|| Ex::one("?")).text;
                let text = format!("({} {relation} {})", side("in1"), side("in2"));
                Ex::join(vec![self.flow(part), Ex::one(text)], Bond::And)
            }
            _ => self.of_box(part, pin),
        };
        Self::turned(part, pin, ex)
    }

    /// What a box gives has a name when the box has an instance.
    fn of_box(&self, part: &Part, pin: &str) -> Ex {
        match part.instance.is_empty() {
            true => Ex::one("?"),
            false => Ex::one(format!("{}.{pin}", self.full(&part.instance))),
        }
    }

    pub(super) fn inputs(&self, part: &Part) -> Vec<String> {
        let wired = self.graph.wires.iter().filter(|w| w.2 == part.id);
        let pins: Vec<&String> = wired.map(|w| &w.3).chain(part.reads.keys()).collect();
        let mut out = Vec::new();
        for pin in pins {
            for name in self
                .input(part, pin)
                .iter()
                .flat_map(|e| variables(&e.text))
            {
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out.truncate(MAX_NEEDS);
        out
    }
}
