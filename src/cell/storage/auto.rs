//! The built-in program. `codesys/FB_Storage` has the same steps.

use super::*;

const TIMEOUT: f64 = 10.0;

#[derive(Clone, Default)]
pub struct Auto {
    core: Core,
    goal: f64,
    step: u16,
    t: f64,
    belt: bool,
    pushed: u16,
    waits: u16,
}

impl Program for Auto {
    fn step(&mut self, dt: f64, inp: Bits, axes: [Axis; 3], r: &[f64]) -> (Bits, Option<[Goal; 3]>) {
        let on = |i: In| inp.input(i);
        let b = self.core.begin(inp, &axes);
        if b.fresh {
            *self = Auto { core: self.core.clone(), pushed: self.pushed, waits: self.waits, ..Auto::default() };
        }
        if b.first {
            self.goal = axes[0].pos;
        }
        if b.started {
            self.t = 0.0;
        }
        if self.core.running {
            self.t += dt;
            match self.step {
                0 => {
                    self.goal = 0.0;
                    self.belt = self.core.arrived(&axes, 0, self.goal);
                    self.t = 0.0;
                    if self.belt && on(In::BoxAtStop) {
                        self.belt = false;
                        self.goal = r[set::PushTo];
                        self.step = 10;
                    }
                }
                10 => {
                    if self.core.arrived(&axes, 0, self.goal) && on(In::BoxOff) {
                        self.pushed += 1;
                        self.goal = 0.0;
                        self.step = 20;
                        self.t = 0.0;
                    }
                }
                _ => {
                    if self.core.arrived(&axes, 0, self.goal) {
                        self.waits += 1;
                        self.step = 0;
                    }
                }
            }
            if self.t > TIMEOUT {
                self.core.stop_with(10);
            }
        }
        let mut out = Bits::default();
        out.set(Out::Belt as u8, self.core.running && self.belt);
        let goal = |pos| Goal { pos, vel: r[set::PushVel], acc: r[set::PushAcc] };
        (out, self.core.running.then(|| [goal(self.goal), goal(0.0), goal(0.0)]))
    }

    fn report(&self) -> Vec<u16> {
        vec![self.core.running as u16, self.core.error, self.step, self.belt as u16, self.pushed, self.waits]
    }
}
