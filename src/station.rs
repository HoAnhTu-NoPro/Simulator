//! The operator panel of a machine with three servo axes, and the machine behind
//! it. The sensors and valves are on the remote modules. Without a PLC the
//! built-in program or the panel runs it.

use crate::device::{Buttons, Device, common_objects, set_entries};
use crate::drive::{Drive, Power};
use crate::od::*;
use crate::sii;

const CYCLE: f64 = 0.004;

/// An input or output of the PLC. The number is bit n-1 of `Bits`.
pub trait Signal: Copy {
    fn number(self) -> u8;
}

/// A set of signals.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Bits(pub u32);

impl Bits {
    pub fn get(self, n: u8) -> bool {
        self.0 >> (n - 1) & 1 != 0
    }
    pub fn set(&mut self, n: u8, on: bool) {
        let bit = 1 << (n - 1);
        self.0 = if on { self.0 | bit } else { self.0 & !bit };
    }
    pub fn input(self, i: impl Signal) -> bool {
        self.get(i.number())
    }
    pub fn output(self, o: impl Signal) -> bool {
        self.get(o.number())
    }
}

/// These inputs have the same numbers in every machine.
const START: u8 = 1;
const STOP: u8 = 2;
const RESET: u8 = 3;
/// FALSE after a crash, until the machine is cleared.
const MACHINE_OK: u8 = 5;

/// A remote I/O module beside the station that it serves. Channel n of the module
/// is entry n-1 of the lists.
pub struct Module<I: 'static, O: 'static> {
    /// Name of the slave in the sample project.
    pub name: &'static str,
    pub place: &'static str,
    pub inputs: &'static [I],
    pub outputs: &'static [O],
}

/// What the built-in program sees of a servo axis, in degrees or mm.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Axis {
    pub pos: f64,
    /// Powered and without a fault.
    pub ready: bool,
    pub moving: bool,
}

/// A position that the built-in program wants an axis to reach. It repeats the
/// same target while it waits; a changed target starts a new motion.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Goal {
    pub pos: f64,
    pub vel: f64,
    pub acc: f64,
}

/// A machine behind an operator panel, with its built-in program.
pub trait Plant: Sized {
    type Recipe: Clone;
    type Program;
    type Status;
    /// The panel. Its first output mapping holds the lamps and the reports.
    fn kind(&self) -> &'static sii::Kind;
    /// Numbers of the outputs that are on the panel itself.
    fn lamps(&self) -> [u8; 2];
    fn program(&self) -> Self::Program;
    /// Moves on by `dt` seconds.
    fn advance(&mut self, dt: f64, out: Bits, axes: [f64; 3], recipe: &Self::Recipe);
    /// Every sensor. The three buttons are left FALSE.
    fn sensors(&self) -> Bits;
    /// Reports the machine as emptied, for a program that did not see it happen.
    fn emptied(&mut self);
    /// What the PLC gets of the recipe, in the order of 0x2001.
    fn entries(&self, recipe: &Self::Recipe) -> Vec<f64>;
    /// One cycle of the built-in program: the outputs, and where the axes should go.
    fn cycle(p: &mut Self::Program, dt: f64, inp: Bits, axes: [Axis; 3], recipe: &Self::Recipe) -> (Bits, [Option<Goal>; 3]);
    fn status(&self, p: &Self::Program) -> Self::Status;
    /// The same out of the reports of the PLC, by their subindex in 0x2011.
    fn report(&self, v: &dyn Fn(u8) -> u16) -> Self::Status;
}

/// Who sets the outputs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Plc,
    /// The built-in program.
    Auto,
    /// The switches of the window.
    Manual,
}

pub struct Station<P: Plant> {
    od: Od,
    t: f64,
    buttons: Buttons,
    pub machine: P,
    pub auto: P::Program,
    /// Settings of the window, copied in once per picture.
    pub recipe: P::Recipe,
    /// The built-in program runs whenever no PLC does.
    auto_mode: bool,
    plc: bool,
    /// A PLC runs a drive or an I/O module, even if this panel is not in OP.
    held: bool,
    /// The machine crashed or was emptied while no PLC read this panel.
    unseen: bool,
    /// Outputs as they act on the machine.
    out: Bits,
    /// Outputs of the remote modules, copied in before each run.
    pub remote: Bits,
    /// Last target given to each axis by the built-in program.
    goals: [Option<Goal>; 3],
    done_to: f64,
}

impl<P: Plant> Station<P> {
    pub fn new(machine: P, recipe: P::Recipe) -> Station<P> {
        let mut s = Station {
            od: common_objects(machine.kind(), 0),
            t: 0.0,
            buttons: Buttons::default(),
            auto: machine.program(),
            machine,
            recipe: recipe.clone(),
            auto_mode: true,
            plc: false,
            held: false,
            unseen: false,
            out: Bits::default(),
            remote: Bits::default(),
            goals: [None; 3],
            done_to: 0.0,
        };
        s.set_recipe(&recipe);
        s
    }

    pub fn source(&self) -> Source {
        match (self.plc || self.held, self.auto_mode) {
            (true, _) => Source::Plc,
            (_, true) => Source::Auto,
            _ => Source::Manual,
        }
    }

    /// Chooses between the built-in program and the switches. Both start at rest.
    pub fn set_auto(&mut self, on: bool) {
        if on != self.auto_mode {
            self.auto_mode = on;
            self.auto = self.machine.program();
            if self.source() != Source::Plc {
                self.out = Bits::default();
            }
        }
    }

    /// Tells the station whether a PLC runs any slave of the machine. The slaves
    /// reach OP one after the other, and the built-in program must not take back the
    /// drives that are already there.
    pub fn hold(&mut self, held: bool) {
        if held != self.held {
            self.held = held;
            if !self.plc {
                self.forget_plc();
                self.auto_mode = false;
            }
        }
    }

    pub fn outputs(&self) -> Bits {
        self.out
    }

    /// Sets one output by hand; only without a PLC and with the program off.
    pub fn switch(&mut self, o: impl Signal, on: bool) {
        if self.source() == Source::Manual {
            self.out.set(o.number(), on);
        }
    }

    /// Presses Start, Stop or Reset for a moment.
    pub fn click(&mut self, i: impl Signal) {
        if matches!(i.number(), START | STOP | RESET) {
            self.buttons.click(i.number(), self.t);
        }
    }

    /// Sensors and buttons as the program sees them.
    pub fn inputs(&self) -> Bits {
        let mut b = self.machine.sensors();
        for i in [START, STOP, RESET] {
            b.set(i, self.buttons.get(i, self.t));
        }
        b
    }

    /// Steps and counters of the program that runs the machine.
    pub fn status(&self) -> P::Status {
        if self.source() != Source::Plc {
            return self.machine.status(&self.auto);
        }
        self.machine.report(&|sub| self.od.val(0x2011, sub) as u16)
    }

    pub fn set_recipe(&mut self, r: &P::Recipe) {
        self.recipe = r.clone();
        set_entries(&mut self.od, &self.machine.entries(r));
    }

    /// Runs the machine, and the program if there is no PLC, up to the time `t`.
    pub fn run(&mut self, mut drives: Vec<&mut Drive>, t: f64) {
        if self.done_to < t - 1.0 {
            self.done_to = t - CYCLE; // the host slept; do not replay the gap
        }
        while self.done_to + CYCLE <= t {
            self.done_to += CYCLE;
            self.t = self.done_to;
            for d in &mut drives {
                d.advance(self.done_to);
            }
            match self.source() {
                Source::Plc => {
                    self.out = self.remote;
                    for o in self.machine.lamps() {
                        self.out.set(o, self.od.val(0x2010, o) != 0);
                    }
                }
                Source::Auto => self.run_auto(&mut drives),
                Source::Manual => {}
            }
            let mut axes = [0.0; 3];
            for (a, d) in axes.iter_mut().zip(&drives) {
                *a = d.pos - d.offset;
            }
            self.machine.advance(CYCLE, self.out, axes, &self.recipe);
            self.unseen |= !self.plc && !self.machine.sensors().get(MACHINE_OK);
        }
    }

    fn run_auto(&mut self, drives: &mut [&mut Drive]) {
        // Taking the drives over is enough of a power switch for the built-in program.
        for d in drives.iter_mut() {
            if !d.is_manual() {
                d.set_manual(true);
            }
            if self.inputs().get(RESET) && d.power == Power::Fault {
                d.reset_fault();
            }
            if d.power == Power::Off {
                d.manual_power(true);
            }
        }
        let mut axes = [Axis::default(); 3];
        for (a, d) in axes.iter_mut().zip(drives.iter()) {
            *a = Axis { pos: d.pos - d.offset, ready: d.power == Power::Enabled, moving: d.vel.abs() > 0.5 };
        }
        let inputs = self.inputs();
        let (out, goals) = P::cycle(&mut self.auto, CYCLE, inputs, axes, &self.recipe);
        self.out = out;
        for (i, d) in drives.iter_mut().enumerate() {
            match goals[i] {
                None if self.goals[i].is_some() => d.manual_stop(),
                Some(g) if goals[i] != self.goals[i] && d.manual_move(g.pos, g.vel, g.acc).is_err() => {
                    self.goals[i] = None;
                    continue; // tried again in the next cycle
                }
                _ => {}
            }
            self.goals[i] = goals[i];
        }
    }

    fn forget_plc(&mut self) {
        self.buttons = Buttons::default();
        for e in self.machine.kind().rx.iter().flat_map(|p| p.3) {
            self.od.set(e.key(), 0);
        }
        self.out = Bits::default();
        self.goals = [None; 3];
        self.auto = self.machine.program();
    }
}

impl<P: Plant> Device for Station<P> {
    fn kind(&self) -> &'static sii::Kind {
        self.machine.kind()
    }
    fn od(&self) -> &Od {
        &self.od
    }
    fn od_mut(&mut self) -> &mut Od {
        &mut self.od
    }
    fn live(&self, k: u32) -> Option<i64> {
        (0x200001..=0x200005).contains(&k).then(|| self.inputs().get(k as u8) as i64)
    }
    fn advance(&mut self, t: f64) {
        self.t = self.t.max(t);
    }
    fn enter_op(&mut self) {
        self.forget_plc();
        self.plc = true;
        // The counts of a program that went on through a cable break are void now.
        if std::mem::take(&mut self.unseen) {
            self.machine.emptied();
        }
    }
    fn leave_op(&mut self) {
        self.forget_plc();
        self.plc = false;
        self.auto_mode = false; // the machine must not start by itself
    }
    fn comm_lost(&mut self) {
        self.leave_op();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pallet::{Crash, In, Machine, Recipe};

    /// The cable breaks before the panel, the machine crashes and is emptied, and
    /// the PLC, whose program still has its old counts, comes back.
    #[test]
    fn a_plc_learns_that_the_machine_was_emptied_behind_its_back() {
        for emptied in [true, false] {
            let mut s = Station::new(Machine::new(), Recipe::default());
            let mut t = 0.0;
            let mut run = |s: &mut Station<Machine>| {
                t += 0.2;
                s.run(vec![], t);
                s.machine.inputs().input(In::MachineOk)
            };
            s.enter_op();
            assert!(run(&mut s));
            s.comm_lost();
            if emptied {
                s.machine.crash = Some(Crash::StackHitsPlate);
                run(&mut s);
                s.machine.clear();
            }
            assert!(run(&mut s));
            s.enter_op();
            assert_eq!(s.inputs().input(In::MachineOk), !emptied);
            assert!(run(&mut s));
            s.comm_lost();
            s.enter_op();
            assert!(s.inputs().input(In::MachineOk), "told once only");
        }
    }
}
