//! The operator panel of the palletizer, and the machine behind it. The sensors
//! and valves are on the remote modules. Without a PLC the built-in program or the panel runs it.

use super::*;
use crate::device::{Buttons, Device, common_objects, set_entries};
use crate::drive::{Drive, Power};
use crate::od::*;
use crate::sii;

const CYCLE: f64 = 0.004;

/// Who sets the outputs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Plc,
    /// The built-in program.
    Auto,
    /// The switches of the window.
    Manual,
}

pub struct Station {
    od: Od,
    t: f64,
    buttons: Buttons,
    pub machine: Machine,
    pub auto: Auto,
    /// Settings of the window, copied in once per picture.
    pub recipe: Recipe,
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

impl Station {
    pub fn new(recipe: Recipe) -> Station {
        let mut s = Station {
            od: common_objects(&sii::PALLET, 0),
            t: 0.0,
            buttons: Buttons::default(),
            machine: Machine::new(),
            auto: Auto::new(),
            recipe: Recipe::default(),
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
            self.auto = Auto::new();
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
    pub fn switch(&mut self, o: Out, on: bool) {
        if self.source() == Source::Manual {
            self.out.set(o as u8, on);
        }
    }

    /// Presses Start, Stop or Reset for a moment.
    pub fn click(&mut self, i: In) {
        if matches!(i, In::Start | In::Stop | In::Reset) {
            self.buttons.click(i as u8, self.t);
        }
    }

    /// Sensors and buttons as the program sees them.
    pub fn inputs(&self) -> Bits {
        let mut b = self.machine.inputs();
        for i in [In::Start, In::Stop, In::Reset] {
            b.set(i as u8, self.buttons.get(i as u8, self.t));
        }
        b
    }

    /// Steps and counters of the program that runs the machine.
    pub fn status(&self) -> Status {
        if self.source() != Source::Plc {
            return self.auto.status;
        }
        let v = |sub: u8| self.od.val(0x2011, sub) as u16;
        Status {
            running: v(1) != 0,
            error: v(2),
            step: [v(3), v(4), v(5), v(6)],
            bags: v(7),
            rows: v(8),
            layers: v(9),
            pallets: v(10),
        }
    }

    pub fn set_recipe(&mut self, r: &Recipe) {
        self.recipe = r.clone();
        set_entries(
            &mut self.od,
            &[r.layers as f64, r.bag_height, r.turn_vel, r.turn_acc, r.push_vel, r.push_acc, r.hoist_vel, r.hoist_acc],
        );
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
                    for o in [Out::LampGreen, Out::LampRed] {
                        self.out.set(o as u8, self.od.val(0x2010, o as u8) != 0);
                    }
                }
                Source::Auto => self.run_auto(&mut drives),
                Source::Manual => {}
            }
            let mut axes = [0.0; 3];
            for (a, d) in axes.iter_mut().zip(&drives) {
                *a = d.pos - d.offset;
            }
            self.machine.step(CYCLE, self.out, axes, &self.recipe);
            self.unseen |= !self.plc && !self.machine.inputs().input(In::MachineOk);
        }
    }

    fn run_auto(&mut self, drives: &mut [&mut Drive]) {
        // Taking the drives over is enough of a power switch for the built-in program.
        for d in drives.iter_mut() {
            if !d.is_manual() {
                d.set_manual(true);
            }
            if self.inputs().input(In::Reset) && d.power == Power::Fault {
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
        let (out, goals) = self.auto.step(CYCLE, inputs, axes, &self.recipe);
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
        for e in sii::PALLET_RX {
            self.od.set(e.key(), 0);
        }
        self.out = Bits::default();
        self.goals = [None; 3];
        self.auto = Auto::new();
    }
}

impl Device for Station {
    fn kind(&self) -> &'static sii::Kind {
        &sii::PALLET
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
            self.machine.tell_emptied();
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

    /// The cable breaks before the panel, the machine crashes and is emptied, and
    /// the PLC, whose program still has its old counts, comes back.
    #[test]
    fn a_plc_learns_that_the_machine_was_emptied_behind_its_back() {
        for emptied in [true, false] {
            let mut s = Station::new(Recipe::default());
            let mut t = 0.0;
            let mut run = |s: &mut Station| {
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
