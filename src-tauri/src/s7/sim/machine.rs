//! The CPU and the plant of one simulation.

use super::*;

impl Machine {
    pub(super) fn new(cpu: Cpu, mirror: String) -> Self {
        Self {
            cpu,
            mirror,
            state: State::Stop,
            speed: 1.0,
            saved: None,
            plant: None,
            times: VecDeque::new(),
            longest: 0,
            pace: (Instant::now(), 0, 0.0),
            places: HashMap::new(),
            conditions: HashMap::new(),
            before: None,
            curves: Vec::new(),
            recorder: None,
        }
    }

    /// The CPU begins anew, and the machines stand where the plan puts them.
    pub(super) fn fresh(&mut self, warm: bool) {
        self.before = None;
        self.clear_curves();
        self.cpu.fresh(warm);
        if let Some(old) = self.plant.take() {
            let mut plant = Plant::new(Plan::clone(&old.plan), &self.cpu.program);
            plant.begin(&mut self.cpu);
            self.plant = Some(plant);
        }
    }

    pub(super) fn scan(&mut self) -> bool {
        let begin = Instant::now();
        let goes = self.cpu.scan();
        if let Some(plant) = self.plant.as_mut().filter(|_| goes) {
            plant.step(&mut self.cpu);
        }
        if goes {
            self.draw();
            if let Some(recorder) = &mut self.recorder {
                recorder.take(&self.cpu);
            }
        }
        let us = begin.elapsed().as_micros() as u64;
        self.longest = self.longest.max(us);
        self.times.push_back(us);
        if self.times.len() > 50 {
            self.times.pop_front();
        }
        let spent = self.pace.0.elapsed().as_secs_f64();
        if spent > 1.0 {
            let done = (self.cpu.now - self.pace.1).max(0) as f64 / 1000.0;
            self.pace = (Instant::now(), self.cpu.now, done / spent);
        }
        if !goes {
            self.state = State::Fault;
        }
        goes
    }

    pub(super) fn place(&mut self, name: &str) -> Option<Ptr> {
        if let Some(known) = self.places.get(name) {
            return *known;
        }
        if self.places.len() > 20_000 {
            self.places.clear();
        }
        let found = find::locate(&self.cpu.program, name);
        self.places.insert(name.into(), found);
        found
    }

    pub(super) fn check_all(&mut self, values: &[(String, String)]) -> Result<(), String> {
        for (name, text) in values {
            let at = self
                .place(name)
                .ok_or_else(|| format!("S7_NO_VARIABLE: {name}"))?;
            if !find::takes(&self.cpu.program, at, text) {
                return Err(format!("S7_BAD_VALUE: {name} := {text}"));
            }
        }
        Ok(())
    }

    /// A set is for a CPU that works, or that somebody has paused.
    pub(super) fn runs(&self) -> Result<(), String> {
        match self.state {
            State::Run | State::Pause => Ok(()),
            _ => Err("S7_NOT_RUNNING: the CPU does not run".into()),
        }
    }

    pub(super) fn held(&self, at: Ptr) -> bool {
        self.cpu.forces.values().any(|f| f.at == at)
    }

    pub(super) fn kept(&self, at: Ptr) -> Option<Kept> {
        match self.cpu.program.types.info(at.ty).ty {
            Ty::El(elem) => Some(Kept::Plain(elem, self.cpu.read(at, elem)?)),
            _ => find::read(&self.cpu, at).map(Kept::Text),
        }
    }

    pub(super) fn status(&self) -> Status {
        let average = self.times.iter().sum::<u64>() / (self.times.len() as u64).max(1);
        let local = value::moment(self.cpu.time() + self.cpu.zone);
        let elem = |f: &Force| value::show(&f.value, Some(f.elem));
        Status {
            state: self.state,
            mirror: self.mirror.clone(),
            cpu: self.cpu.program.cpu.clone(),
            scans: self.cpu.scans,
            now_ms: self.cpu.now,
            clock: local.strftime("%Y-%m-%d %H:%M:%S").to_string(),
            cycle_ms: self.cpu.cycle,
            speed: self.speed,
            pace: if self.state == State::Run {
                self.pace.2
            } else {
                0.0
            },
            scan_us: average,
            scan_us_max: self.longest,
            events: self.cpu.events.iter().rev().cloned().collect(),
            forces: self
                .cpu
                .forces
                .iter()
                .map(|(k, f)| (k.clone(), elem(f)))
                .collect(),
            saved: self.saved.is_some(),
            notes: self.cpu.program.notes.len(),
            blocks: self.cpu.program.codes.iter().filter(|c| !c.empty).count(),
            set: self.before.as_ref().map(|b| b.set.clone()),
            written: self
                .before
                .as_ref()
                .map(|b| b.written.clone())
                .unwrap_or_default(),
        }
    }
}
