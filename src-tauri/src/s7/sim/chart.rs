//! Curves of the watched variables. The scans fill them, so a pulse of a single scan is seen
//! too; the window only fetches what is ready a few times a second.

use super::*;

/// Simulated time of one point.
const STEP_MS: i64 = 250;
/// A minute.
const POINTS: usize = 240;
/// More variables than that have no curve.
pub(super) const MAX_CURVES: usize = 200;

/// Lowest, highest and last value within one step.
pub type Point = (f64, f64, f64);

pub(super) struct Curve {
    pub(super) name: String,
    at: Ptr,
    elem: super::super::types::Elem,
    step: i64,
    points: VecDeque<Point>,
}

impl Curve {
    fn add(&mut self, now: i64, value: f64) {
        let step = now / STEP_MS;
        match self.points.back_mut().filter(|_| step == self.step) {
            Some((low, high, last)) => {
                *low = low.min(value);
                *high = high.max(value);
                *last = value;
            }
            None => {
                // A value holds until the next one, also over steps without a scan.
                let gap = (step - self.step - 1).clamp(0, POINTS as i64);
                if let Some((_, _, last)) = self.points.back().copied() {
                    self.points.extend((0..gap).map(|_| (last, last, last)));
                }
                self.points.push_back((value, value, value));
                let over = self.points.len().saturating_sub(POINTS);
                self.points.drain(..over);
            }
        }
        self.step = step;
    }
}

impl Machine {
    pub(super) fn draw(&mut self) {
        let cpu = &self.cpu;
        for curve in &mut self.curves {
            let value = match cpu.read(curve.at, curve.elem) {
                Some(V::B(b)) => f64::from(u8::from(b)),
                Some(V::I(i)) => i as f64,
                Some(V::F(f)) if f.is_finite() => f,
                _ => continue,
            };
            curve.add(cpu.now, value);
        }
    }

    /// The curves begin anew: the time has jumped.
    pub(super) fn clear_curves(&mut self) {
        self.curves.iter_mut().for_each(|c| c.points.clear());
        self.break_recording();
    }

    /// Another program has the variables at other places. The time goes on, so the curves stay.
    pub(super) fn move_curves(&mut self) {
        self.move_recording();
        let program = Arc::clone(&self.cpu.program);
        self.curves.retain_mut(|c| {
            let Some(at) = find::locate(&program, &c.name) else {
                return false;
            };
            c.at = at;
            matches!(program.types.info(at.ty).ty, Ty::El(e) if e == c.elem)
        });
    }
}

impl Simulator {
    /// The curves of these variables, and only of these from now on. None has no number.
    pub fn curves(&self, names: &[String]) -> Result<Vec<Option<Vec<Point>>>, String> {
        self.with(|m| {
            let mut old = std::mem::take(&mut m.curves);
            for name in names {
                if m.curves.len() >= MAX_CURVES || m.curves.iter().any(|c| c.name == *name) {
                    continue;
                }
                if let Some(i) = old.iter().position(|c| c.name == *name) {
                    m.curves.push(old.swap_remove(i));
                    continue;
                }
                let Some(at) = m.place(name) else { continue };
                let Ty::El(elem) = m.cpu.program.types.info(at.ty).ty else {
                    continue;
                };
                m.curves.push(Curve {
                    name: name.clone(),
                    at,
                    elem,
                    step: 0,
                    points: VecDeque::new(),
                });
            }
            let of = |name: &String| {
                let found = m.curves.iter().find(|c| c.name == *name)?;
                Some(found.points.iter().copied().collect())
            };
            Ok(names.iter().map(of).collect())
        })
    }
}
