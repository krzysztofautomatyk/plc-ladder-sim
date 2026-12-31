//! A frequency converter as the program sees it: control word and setpoint in, status word
//! and actual values out, with the states of PROFIdrive and a ramp in between.
//!
//! After the list manual of the G120D (Siemens, entry 109817921, 02/2023: words p. 636-644,
//! sequence control diagram 2610 p. 680, ramp p. 179-189, standstill p. 204) and the manual
//! of the integrated safety functions (entry 109757227, 04/2018: telegram 30 p. 51-57).

use super::exec::Cpu;
use super::ir::{Program, INPUTS, OUTPUTS};
use super::plant::When;
use super::types::Elem;
use super::value::{Ptr, V};
use serde::{Deserialize, Serialize};

/// The words of a telegram and the parameters that count.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Plan {
    pub name: String,
    /// First byte of its telegram in the inputs and in the outputs.
    pub input: u32,
    pub output: u32,
    /// Words of the telegram, counted from 0.
    pub control_word: u32,
    pub setpoint_word: u32,
    /// What the words to the program carry: `status`, `speed`, `current`, `torque`,
    /// `power`, `fault`, `alarm` or nothing.
    pub actuals: Vec<String>,
    /// Revolutions per minute that 16#4000 stands for (p2000), the highest and lowest speed
    /// (p1082, p1080).
    pub reference: f64,
    pub highest: f64,
    pub lowest: f64,
    /// Seconds from standstill to the highest speed and back (p1120, p1121), and for a quick
    /// stop (p1135).
    pub up: f64,
    pub down: f64,
    pub quick: f64,
    /// Way of what it moves for one revolution of the motor, in metres.
    pub metres_per_turn: f64,
    /// Fulfilled while the drive may turn: safe torque off is not selected, switches are on.
    pub released: String,
    /// Fulfilled while it has power.
    pub power: String,
    /// PROFIsafe telegram 30, where the drive has one.
    pub safety: Option<Safety>,
}

/// First bytes of the safety telegram.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Safety {
    pub input: u32,
    pub output: u32,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            name: String::new(),
            input: 0,
            output: 0,
            control_word: 0,
            setpoint_word: 1,
            actuals: vec!["status".into(), "speed".into()],
            reference: 1500.0,
            highest: 1500.0,
            lowest: 0.0,
            up: 10.0,
            down: 10.0,
            quick: 0.0,
            metres_per_turn: 0.01,
            released: "TRUE".into(),
            power: "TRUE".into(),
            safety: None,
        }
    }
}

/// The states of PROFIdrive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// S1: ON has to go away once before the drive starts.
    Inhibited,
    /// S2
    ReadyToSwitchOn,
    /// S3
    SwitchedOn,
    /// S4
    Running,
    /// S5: it brakes, along the ramp or quickly.
    Stopping,
    Fault,
    /// Without power there is nobody to answer.
    Dead,
}

/// What the window shows of a drive.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Motion {
    pub state: State,
    pub speed: f64,
    pub setpoint: f64,
    /// Metres per second.
    pub metres: f64,
    pub control: u16,
    pub status: u16,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Actual {
    None,
    Status,
    Speed,
    Current,
    Torque,
    Power,
    Fault,
    Alarm,
}

#[derive(Clone)]
pub struct Drive {
    input: u32,
    output: u32,
    control_word: u32,
    setpoint_word: u32,
    actuals: Vec<Actual>,
    reference: f64,
    limits: (f64, f64),
    /// Revolutions per minute and second.
    slopes: (f64, f64, f64),
    turn: f64,
    released: When,
    power: When,
    safety: Option<Safety>,
    state: State,
    quick: bool,
    speed: f64,
    setpoint: f64,
    control: u16,
    status: u16,
    tripped: bool,
    /// Whole way so far, and metres per second.
    pub way: f64,
    pub metres: f64,
}

const FAULT: i64 = 7900;
/// Below this speed a motor stands still (p1226).
const STILL: f64 = 20.0;

impl Drive {
    pub fn new(plan: &Plan, prog: &Program) -> Result<Self, String> {
        let slope = |time: f64| {
            if time > 0.0 {
                plan.highest / time
            } else {
                f64::INFINITY
            }
        };
        if !(plan.highest > 0.0 && plan.reference > 0.0) {
            return Err("p1082, p2000".into());
        }
        let words = plan.actuals.len() as u32;
        let last = plan.control_word.max(plan.setpoint_word);
        if plan.input + words * 2 > 32768 || plan.output + last * 2 + 2 > 32768 {
            return Err(format!("%IB{} %QB{}", plan.input, plan.output));
        }
        let actuals = plan.actuals.iter().map(|a| {
            Ok(match a.as_str() {
                "" => Actual::None,
                "status" => Actual::Status,
                "speed" => Actual::Speed,
                "current" => Actual::Current,
                "torque" => Actual::Torque,
                "power" => Actual::Power,
                "fault" => Actual::Fault,
                "alarm" => Actual::Alarm,
                other => return Err(other.to_string()),
            })
        });
        Ok(Self {
            input: plan.input,
            output: plan.output,
            control_word: plan.control_word,
            setpoint_word: plan.setpoint_word,
            actuals: actuals.collect::<Result<_, String>>()?,
            reference: plan.reference,
            limits: (plan.lowest.max(0.0), plan.highest),
            slopes: (slope(plan.up), slope(plan.down), slope(plan.quick)),
            turn: plan.metres_per_turn,
            released: When::read(prog, &plan.released)?,
            power: When::read(prog, &plan.power)?,
            safety: plan.safety.filter(|s| s.input < 32768 && s.output < 32768),
            state: State::Inhibited,
            quick: false,
            speed: 0.0,
            setpoint: 0.0,
            control: 0,
            status: 0,
            tripped: false,
            way: 0.0,
            metres: 0.0,
        })
    }

    /// Stands and turns as another one did.
    pub fn go_on(&mut self, from: &Self) {
        self.state = from.state;
        self.quick = from.quick;
        self.speed = from.speed;
        self.setpoint = from.setpoint;
        self.control = from.control;
        self.status = from.status;
        self.tripped = from.tripped;
        self.way = from.way;
        self.metres = from.metres;
    }

    /// A fault from outside, for example to see what the program does about it.
    pub fn trip(&mut self, on: bool) {
        self.tripped = on;
        if on && self.state != State::Dead {
            self.state = State::Fault;
        }
    }

    pub fn motion(&self) -> Motion {
        Motion {
            state: self.state,
            speed: self.speed,
            setpoint: self.setpoint,
            metres: self.metres,
            control: self.control,
            status: self.status,
        }
    }

    pub fn step(&mut self, cpu: &mut Cpu, seconds: f64) {
        let place = |area, byte: u32, word: u32| Ptr {
            area,
            bit: (byte + word * 2) * 8,
            ty: 0,
        };
        let word = |cpu: &Cpu, n| {
            let v = cpu.read(place(OUTPUTS, self.output, n), Elem::Word);
            v.map_or(0, |v| v.int()) as u16
        };
        if !self.power.holds(cpu) {
            (self.state, self.status, self.speed, self.metres) = (State::Dead, 0, 0.0, 0.0);
            (self.setpoint, self.control) = (0.0, 0);
            for n in 0..self.actuals.len() as u32 {
                cpu.write(place(INPUTS, self.input, n), Elem::Word, &V::I(0));
            }
            return;
        }
        let new = word(cpu, self.control_word);
        let before = self.control;
        // Without control by the PLC the converter keeps what it was told last.
        if new >> 10 & 1 == 1 {
            self.control = new;
            let raw = word(cpu, self.setpoint_word) as i16;
            self.setpoint = f64::from(raw) / 16384.0 * self.reference;
        }
        let bit = |n: u16| self.control >> n & 1 == 1;
        let (on, coast, quick, enable) = (bit(0), !bit(1), !bit(2), bit(3));
        let ack = bit(7) && before >> 7 & 1 == 0;
        // A zero selects the function: outputs that are passivated switch the torque off.
        let sto = self.safety.is_some_and(|s| {
            let at = Ptr {
                area: OUTPUTS,
                bit: s.output * 8,
                ty: 0,
            };
            !cpu.read(at, Elem::Bool).is_some_and(|v| v.bool())
        });
        if let Some(s) = self.safety {
            let at = Ptr {
                area: INPUTS,
                bit: s.input * 8,
                ty: 0,
            };
            cpu.write(at, Elem::Bool, &V::B(sto));
        }
        let free = self.released.holds(cpu) && !sto;
        if self.state == State::Dead {
            self.state = State::Inhibited;
        }
        let still = self.speed.abs() < STILL;
        self.state = match self.state {
            State::Fault if ack && !self.tripped => State::Inhibited,
            State::Fault => State::Fault,
            _ if self.tripped => State::Fault,
            _ if coast || !free => State::Inhibited,
            State::Inhibited if !on && !quick => State::ReadyToSwitchOn,
            State::Inhibited => State::Inhibited,
            State::ReadyToSwitchOn if quick => State::Inhibited,
            State::ReadyToSwitchOn if on => State::SwitchedOn,
            State::SwitchedOn if quick => State::Inhibited,
            State::SwitchedOn if !on => State::ReadyToSwitchOn,
            State::SwitchedOn if enable => State::Running,
            State::Running if quick => {
                self.quick = true;
                State::Stopping
            }
            State::Running if !on => {
                self.quick = false;
                State::Stopping
            }
            State::Running if !enable => State::SwitchedOn,
            // Also ON again waits until the drive has stopped.
            State::Stopping if still || !enable => {
                if self.quick || quick {
                    State::Inhibited
                } else {
                    State::ReadyToSwitchOn
                }
            }
            State::Stopping => {
                self.quick |= quick;
                State::Stopping
            }
            other => other,
        };
        let (low, high) = self.limits;
        let wanted = match self.state {
            State::Running if bit(4) && bit(6) => {
                let turned = if bit(11) {
                    -self.setpoint
                } else {
                    self.setpoint
                };
                let size = turned.abs().min(high);
                if size < low {
                    low.copysign(turned)
                } else {
                    size.copysign(turned)
                }
            }
            _ => 0.0,
        };
        let frozen = self.state == State::Running && !bit(5);
        let (up, down, stop) = self.slopes;
        if !matches!(self.state, State::Running | State::Stopping) {
            // It runs out without torque: friction of a loaded chain stops it soon.
            self.speed -= self.speed.signum() * (high * seconds).min(self.speed.abs());
        } else if !frozen {
            let grows = wanted.abs() > self.speed.abs() && wanted * self.speed >= 0.0;
            let slope = match (grows, self.state == State::Stopping && self.quick) {
                (_, true) => stop,
                (true, _) => up,
                _ => down,
            };
            let step = slope * seconds;
            let rest = wanted - self.speed;
            self.speed = if rest.abs() <= step {
                wanted
            } else {
                self.speed + step.copysign(rest)
            };
        }
        self.metres = self.speed / 60.0 * self.turn;
        self.way += self.metres * seconds;

        let near = (self.speed - wanted).abs() <= high * 0.02;
        let running = self.state == State::Running || self.state == State::Stopping;
        let flags = [
            matches!(self.state, State::ReadyToSwitchOn | State::SwitchedOn) || running,
            self.state == State::SwitchedOn || running,
            self.state == State::Running,
            self.state == State::Fault,
            !coast,
            !quick,
            self.state == State::Inhibited || self.state == State::Fault,
            false,
            near,
            true,
            self.speed.abs() >= self.setpoint.abs().min(high) - high * 0.005 && running,
            true,
            running,
            true,
            self.speed >= 0.0,
            true,
        ];
        self.status = flags
            .iter()
            .enumerate()
            .fold(0, |all, (i, on)| all | u16::from(*on) << i);
        let share = |x: f64| (x * 16384.0).clamp(-32768.0, 32767.0).round() as i64;
        let load = if running {
            0.35 + 0.15 * (self.speed.abs() / high)
        } else {
            0.0
        };
        for (n, kind) in self.actuals.iter().enumerate() {
            let v = match kind {
                Actual::None => continue,
                Actual::Status => i64::from(self.status),
                Actual::Speed => share(self.speed / self.reference),
                Actual::Current | Actual::Torque => share(load),
                Actual::Power => share(load * self.speed.abs() / high),
                Actual::Fault if self.state == State::Fault => FAULT,
                Actual::Fault | Actual::Alarm => 0,
            };
            cpu.write(place(INPUTS, self.input, n as u32), Elem::Word, &V::I(v));
        }
    }
}
