//! The plant in motion.

use super::*;

impl Plant {
    /// What is there before the first scan: contacts that are closed, doors that are shut.
    pub fn begin(&mut self, cpu: &mut Cpu) {
        for (at, value) in &self.initial {
            find::write(cpu, *at, value);
        }
        // What stays by itself begins as it was told.
        for l in self
            .links
            .iter_mut()
            .filter(|l| l.start.is_some() && l.to.elem == Elem::Bool)
        {
            l.now = cpu.read(l.to.at, Elem::Bool).is_some_and(|v| v.bool());
        }
    }

    /// Presses the buttons that start the plant, one after the other.
    pub fn launch(&mut self, cpu: &Cpu) {
        self.started = Some(cpu.now);
        for p in &mut self.presses {
            p.stage = Stage::Waits;
        }
    }

    fn press(&mut self, cpu: &mut Cpu) {
        let Some(begin) = self.started else { return };
        let t = cpu.now - begin;
        for p in &mut self.presses {
            // For one scan at least, however long the scans are.
            p.stage = match p.stage {
                Stage::Waits if t >= p.at => {
                    p.to.bit(cpu, true);
                    Stage::Down
                }
                Stage::Down if t >= p.at + p.hold => {
                    p.to.bit(cpu, false);
                    Stage::Done
                }
                stage => stage,
            };
        }
        if self.presses.iter().all(|p| p.stage == Stage::Done) {
            self.started = None;
        }
    }

    /// Runs the plant for the time of one scan. It reads the outputs that the program has
    /// just written and leaves the inputs for the next scan.
    pub fn step(&mut self, cpu: &mut Cpu) {
        let ms = cpu.cycle.max(1);
        self.press(cpu);
        for l in &mut self.links {
            let (v, elem) = l.when.work(cpu);
            if l.to.elem != Elem::Bool {
                l.to.write(cpu, &v, elem);
                continue;
            }
            let mut wanted = v.bool();
            if let Some(start) = &l.start {
                wanted &= l.now || start.holds(cpu);
            }
            if let Some(rising) = l.edge {
                let came = wanted != l.was && wanted == rising;
                l.was = wanted;
                l.to.bit(cpu, came);
                continue;
            }
            if wanted == l.now {
                l.since = None;
            } else {
                let since = *l.since.get_or_insert(cpu.now);
                let delay = if wanted { l.delays.0 } else { l.delays.1 };
                if cpu.now - since >= delay {
                    l.now = wanted;
                    l.since = None;
                }
            }
            l.to.bit(cpu, l.now);
        }
        for d in &mut self.drives {
            d.step(cpu, ms as f64 / 1000.0);
        }
        for (to, drive, every) in &self.pulses {
            let way = self.drives.get(*drive).map_or(0.0, |d| d.way);
            to.bit(cpu, way.rem_euclid(*every) < every / 2.0);
        }
        self.carry(cpu, ms as f64 / 1000.0);
        for eye in &self.eyes {
            let there = self.loads.iter().enumerate().any(|(n, l)| {
                eye.looks.iter().any(|(track, from, until, kind)| {
                    l.track == *track && l.at >= *from && l.at <= *until && self.is(n, kind)
                })
            });
            eye.to.bit(cpu, there != eye.inverted);
        }
    }

    /// Whether a carrier is of this kind; without one all of them are.
    fn is(&self, carrier: usize, kind: &str) -> bool {
        kind.is_empty()
            || self
                .plan
                .carriers
                .get(self.loads.get(carrier).map_or(usize::MAX, |l| l.of))
                .is_some_and(|c| c.kind == kind)
    }

    fn carry(&mut self, cpu: &Cpu, seconds: f64) {
        let spacing = self.plan.spacing.max(0.0);
        // Those in front go first, so that a queue moves as one.
        let mut order: Vec<usize> = (0..self.loads.len()).collect();
        let at = |i: &usize| self.loads.get(*i).map_or(0.0, |l| l.at);
        order.sort_by(|a, b| at(b).total_cmp(&at(a)));
        for i in order {
            let Some(load) = self.loads.get(i).copied() else {
                continue;
            };
            let Some(way) = self.ways.get(load.track) else {
                continue;
            };
            let speed = way
                .drive
                .and_then(|d| self.drives.get(d))
                .map_or(way.speed, |d| d.metres.abs());
            // Which way a motor turns depends on how it is mounted; a chain has one direction.
            if speed <= 0.0 {
                continue;
            }
            let mut goal = load.at + speed * seconds;
            // A closed stop holds what stands in front of it, and not what has passed it.
            let held = way
                .stops
                .iter()
                .find(|(at, open, _)| *at >= load.at && *at < goal && !open.holds(cpu));
            if let Some((at, ..)) = held {
                goal = *at;
            }
            let ahead = self.ahead(i, load.track, load.at);
            if let Some(next) = ahead {
                goal = goal.min((next - spacing).max(load.at));
            }
            let mut new = Load { at: goal, ..load };
            // A closed stop at the very end holds it too.
            if goal >= way.length && held.is_none() {
                let exit = way
                    .exits
                    .iter()
                    .find(|(_, when, kind)| self.is(i, kind) && when.holds(cpu));
                // Without a way on it waits at the end.
                new.at = way.length;
                if let Some((to, ..)) = exit {
                    let first = self.ahead(i, *to, -1.0);
                    if first.is_none_or(|first| first >= spacing) {
                        new = Load {
                            track: *to,
                            at: goal - way.length,
                            ..load
                        };
                    }
                }
            }
            if let Some(l) = self.loads.get_mut(i) {
                *l = new;
            }
        }
    }

    /// The next carrier in front on the same track.
    fn ahead(&self, me: usize, track: usize, at: f64) -> Option<f64> {
        let others = self.loads.iter().enumerate();
        let front = others
            .filter(|(i, l)| *i != me && l.track == track && (l.at > at || l.at == at && *i > me));
        front.map(|(_, l)| l.at).min_by(f64::total_cmp)
    }

    pub fn picture(&self, cpu: &Cpu) -> Picture {
        let motion = |of: &Option<usize>| Some(self.drives.get((*of)?)?.motion());
        let mut carriers = vec![None; self.plan.carriers.len()];
        for l in &self.loads {
            if let Some(place) = carriers.get_mut(l.of) {
                *place = Some((l.track, l.at));
            }
        }
        let stops = self.plan.tracks.iter().zip(&self.ways).map(|(t, w)| {
            let open = |n| w.stops.iter().find(|s| s.2 == n);
            let open = |n| open(n).is_some_and(|s| s.1.holds(cpu));
            (0..t.stops.len()).map(open).collect()
        });
        Picture {
            drives: self.drive_of.iter().map(motion).collect(),
            carriers,
            stops: stops.collect(),
        }
    }

    /// Takes a carrier of the plan by hand to another place.
    pub fn put(&mut self, carrier: usize, track: usize, at: f64) -> bool {
        let known = self
            .ways
            .get(track)
            .is_some_and(|w| (0.0..=w.length).contains(&at));
        let load = self.loads.iter_mut().find(|l| l.of == carrier);
        match load.filter(|_| known) {
            Some(l) => {
                *l = Load { track, at, ..*l };
                true
            }
            None => false,
        }
    }

    pub fn trip(&mut self, drive: usize, on: bool) -> bool {
        let own = self.drive_of.get(drive).copied().flatten();
        match own.and_then(|n| self.drives.get_mut(n)) {
            Some(d) => {
                d.trip(on);
                true
            }
            None => false,
        }
    }
}
