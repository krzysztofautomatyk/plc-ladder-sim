//! Reading, writing and forcing values.

use super::*;

impl Simulator {
    pub fn read(&self, names: &[String]) -> Result<Vec<Option<Reading>>, String> {
        self.with(|m| {
            let read = |name: &String| {
                let at = m.place(name)?;
                Some(Reading {
                    value: find::read(&m.cpu, at)?,
                    r#type: m.cpu.program.types.info(at.ty).name.clone(),
                    forced: m.cpu.forces.contains_key(name),
                })
            };
            Ok(names.iter().map(read).collect())
        })
    }

    pub fn write(&self, name: &str, text: &str) -> Result<(), String> {
        self.with(|m| {
            let at = m
                .place(name)
                .ok_or_else(|| format!("S7_NO_VARIABLE: {name}"))?;
            match find::write(&mut m.cpu, at, text) {
                true => Ok(()),
                false => Err(format!("S7_BAD_VALUE: {text}")),
            }
        })
    }

    /// Says what is wrong with the first of these values that a variable cannot have.
    pub fn check_all(&self, values: &[(String, String)]) -> Result<(), String> {
        self.with(|m| m.check_all(values))
    }

    /// All between the same two scans, or none.
    pub fn write_all(&self, values: &[(String, String)]) -> Result<(), String> {
        self.with(|m| {
            m.check_all(values)?;
            for (name, text) in values {
                let at = m.place(name);
                if !at.is_some_and(|at| find::write(&mut m.cpu, at, text)) {
                    return Err(format!("S7_BAD_VALUE: {name} := {text}"));
                }
            }
            Ok(())
        })
    }

    /// Writes the values of a set between two scans, all of them or none, and remembers what
    /// was there. The set has to be the one that the user sees, and approved by them.
    pub fn apply_set(&self, set: &ValueSet) -> Result<Applied, String> {
        self.with(|m| {
            m.runs()?;
            let known = m.plant.as_ref().map(|p| &p.plan.sets);
            let known = known.and_then(|all| all.iter().find(|s| s.id == set.id));
            match known {
                None => return Err(format!("S7_NO_SET: {}", set.id)),
                Some(known) if known != set => return Err(format!("S7_SET_CHANGED: {}", set.id)),
                Some(known) if known.proposed => {
                    return Err(format!("S7_SET_PROPOSED: {}", set.id))
                }
                Some(_) => {}
            }
            let mut out = Applied::default();
            let mut places: Vec<Ptr> = Vec::new();
            for v in &set.values {
                let at = m.place(&v.to);
                let why = match at {
                    None => "missing",
                    Some(at) if !find::takes(&m.cpu.program, at, &v.value) => "value",
                    Some(at) if m.held(at) => "forced",
                    Some(at) if places.contains(&at) => "twice",
                    Some(at) => {
                        places.push(at);
                        continue;
                    }
                };
                let to = v.to.clone();
                out.refused.push(Refusal { to, why });
            }
            if !out.refused.is_empty() {
                return Ok(out);
            }
            let mut before = Vec::new();
            for (v, at) in set.values.iter().zip(&places) {
                let kept = m.kept(*at);
                let kept = kept.ok_or_else(|| format!("S7_NO_VARIABLE: {}", v.to))?;
                before.push((v.to.clone(), *at, kept));
            }
            for (v, at) in set.values.iter().zip(places) {
                let old = find::read(&m.cpu, at).unwrap_or_default();
                find::write(&mut m.cpu, at, &v.value);
                let new = find::read(&m.cpu, at).unwrap_or_default();
                out.values.push((v.to.clone(), old, new));
            }
            // A second click changes nothing and must not make the first one final.
            if m.before.is_none() || out.values.iter().any(|(_, old, new)| old != new) {
                m.before = Some(Before {
                    set: set.id.clone(),
                    written: set
                        .values
                        .iter()
                        .map(|v| (v.to.clone(), v.origin.clone()))
                        .collect(),
                    values: before,
                });
            }
            Ok(out)
        })
    }

    /// Writes back what stood in the variables before the last set. What the program has done
    /// with the values in the meantime stays.
    pub fn take_set_back(&self) -> Result<(String, Applied), String> {
        self.with(|m| {
            m.runs()?;
            let before = m.before.take().ok_or("S7_NO_SET: nothing to take back")?;
            let mut out = Applied::default();
            for (to, at, _) in &before.values {
                if m.held(*at) {
                    let to = to.clone();
                    out.refused.push(Refusal { to, why: "forced" });
                }
            }
            if !out.refused.is_empty() {
                let set = before.set.clone();
                m.before = Some(before);
                return Ok((set, out));
            }
            for (to, at, kept) in before.values {
                let old = find::read(&m.cpu, at).unwrap_or_default();
                match kept {
                    Kept::Plain(elem, v) => drop(m.cpu.write(at, elem, &v)),
                    Kept::Text(text) => drop(find::write(&mut m.cpu, at, &text)),
                }
                let new = find::read(&m.cpu, at).unwrap_or_default();
                out.values.push((to, old, new));
            }
            Ok((before.set, out))
        })
    }

    /// Holds a variable at a value, or lets it go.
    pub fn force(&self, name: &str, text: Option<&str>) -> Result<Status, String> {
        self.with(|m| {
            let Some(text) = text else {
                m.cpu.forces.remove(name);
                return Ok(m.status());
            };
            let at = m
                .place(name)
                .ok_or_else(|| format!("S7_NO_VARIABLE: {name}"))?;
            let Ty::El(elem) = m.cpu.program.types.info(at.ty).ty else {
                return Err(format!("S7_BAD_VALUE: {text}"));
            };
            let value = find::typed(text, elem).ok_or_else(|| format!("S7_BAD_VALUE: {text}"))?;
            m.cpu.write(at, elem, &value);
            m.cpu.forces.insert(name.into(), Force { at, elem, value });
            Ok(m.status())
        })
    }

    pub fn release_all(&self) -> Result<Status, String> {
        self.with(|m| {
            m.cpu.forces.clear();
            Ok(m.status())
        })
    }

    /// Where the values belong that [`Simulator::live`] gives.
    pub fn probes(&self, item: usize) -> Result<Vec<Probe>, String> {
        self.with(|m| {
            let code = m.cpu.program.codes.iter().find(|c| c.item == item);
            Ok(code
                .map(|c| c.probes.iter().map(|(_, p)| p.clone()).collect())
                .unwrap_or_default())
        })
    }

    /// Values of the block on the screen, for one of the ways in which it is called.
    pub fn live(&self, item: Option<usize>, way: usize) -> Result<Live, String> {
        self.with(|m| {
            let index =
                item.and_then(|item| m.cpu.program.codes.iter().position(|c| c.item == item));
            let Some(index) = index else {
                m.cpu.watch.code = None;
                m.cpu.watch.ways.clear();
                return Ok(Live::default());
            };
            if m.cpu.watch.code != Some(index as u32) {
                m.cpu.watch.code = Some(index as u32);
                m.cpu.watch.ways.clear();
                // While it stands still nothing would come.
                return Ok(Live::default());
            }
            let prog = Arc::clone(&m.cpu.program);
            let called = |w: &Way| called(&prog, w);
            let ways: Vec<Called> = m.cpu.watch.ways.keys().map(called).collect();
            let chosen = if way < ways.len() { way } else { 0 };
            let found = m.cpu.watch.ways.values().nth(chosen);
            let probes = prog
                .codes
                .get(index)
                .map(|c| c.probes.as_slice())
                .unwrap_or_default();
            // One that did not run lately has nothing to show.
            let fresh = found
                .filter(|seen| seen.scan + 2 + 1000 / m.cpu.cycle.max(1) as u64 * 5 >= m.cpu.scans);
            let values = probes
                .iter()
                .map(|(reg, p)| {
                    let seen = fresh?;
                    let v = match reg.checked_sub(crate::s7::ir::SHOWN) {
                        Some(n) => seen.shown.get(n as usize),
                        None => seen.regs.get(*reg as usize),
                    };
                    let v = v.filter(|v| **v != V::None)?;
                    Some(value::show(v, p.elem))
                })
                .collect();
            Ok(Live {
                ways,
                chosen,
                values,
            })
        })
    }
}
