//! The built-in program: filling, pump, capping and check run side by side.
//! `codesys/FB_Filler` has the same steps, line by line.
//!
//! It knows nothing of the machine beyond its sensors and the sizes below.

use super::*;

const PUMP: usize = 0;
const NOZZLE: usize = 1;
const HEAD: usize = 2;

/// Longest wait for a cylinder, a valve, a bottle on its way, or an axis that stands.
const TIMEOUT: f64 = 10.0;
/// A belt has surely stopped after this time, and the clamp has opened.
const BELT_STOP: f64 = 0.35;
/// Longest time to tighten a cap.
const TIGHTEN_TIME: f64 = 2.0;
/// The scale has settled after this time.
const WEIGH_TIME: f64 = 0.4;
/// Bottles stand in a full queue for this long while one is missing.
const QUEUE_TIME: f64 = 4.0;
/// No cap has come to the mouth of the chute for this long.
const CAP_LACK: f64 = 5.0;
const LOOSE_IN_A_ROW: u16 = 3;
const WRONG_IN_A_ROW: u16 = 5;

/// ml per mm of the pistons, and per mm of level in a bottle.
const PISTON: f64 = 2.8274;
const BODY: f64 = 4.0715;
/// The nozzles are this far above the belt at position 0, and the pad of the head.
const TIP: f64 = 290.0;
const PAD: f64 = 330.0;
/// Bottom of a bottle, and top of its cap above the mouth.
const FLOOR: f64 = 3.0;
const CAP: f64 = 3.0;
/// Above the mouth while bottles move: nozzles and head.
const NOZZLE_FREE: f64 = 30.0;
const HEAD_FREE: f64 = 50.0;
/// The shoulder begins this far below the mouth, and holds this much in ml.
const SHOULDER: f64 = 60.0;
const SHOULDER_ML: f64 = 50.0;
/// The head may let go of the bottle after this way.
const RISEN: f64 = 25.0;

#[derive(Clone, Default)]
pub struct Auto {
    core: Core,
    goal: [f64; 3],
    /// Height of the bottles that are in the machine.
    height: f64,
    /// Valves; they keep their state when the program stops.
    gate_in: bool,
    gate_out: bool,
    suction: bool,
    outlet: bool,
    cap_in: bool,
    cap_out: bool,
    clamp: bool,
    check_out: bool,
    pusher: bool,
    tank: bool,

    fill_step: u16,
    fill_t: f64,
    /// How long four bottles have stood there, or none.
    seen_t: f64,
    gone_t: f64,
    /// How long the belt has run with a body and no neck at the infeed.
    lying_t: f64,
    queue_t: f64,
    /// How long there has been room for four behind the filler.
    room_t: f64,
    /// The four bottles got their whole portion, or at least something.
    whole: bool,
    poured: bool,
    clogged: bool,
    /// Way of the nozzles for one of the pump.
    ratio: f64,

    pump_step: u16,
    pump_t: f64,

    cap_step: u16,
    cap_t: f64,
    cap_seen_t: f64,
    lack_t: f64,
    tight: bool,
    loose: u16,

    check_step: u16,
    check_t: f64,
    /// A bottle is between the head and the end of the check.
    way: bool,
    way_t: f64,
    bad_weight: bool,
    bad_cap: bool,
    wrong: u16,

    filled: u16,
    capped: u16,
    good: u16,
    by_weight: u16,
    by_cap: u16,
}

impl Program for Auto {
    fn step(&mut self, dt: f64, inp: Bits, axes: [Axis; 3], r: &[f64]) -> (Bits, Option<[Goal; 3]>) {
        let b = self.core.begin(inp, &axes);
        if b.fresh {
            *self = Auto { core: self.core.clone(), filled: self.filled, capped: self.capped, good: self.good, by_weight: self.by_weight, by_cap: self.by_cap, ..Auto::default() };
        }
        if b.first {
            self.goal = axes.map(|a| a.pos);
            self.height = r[set::BottleH];
        }
        if b.started {
            (self.fill_t, self.gone_t, self.lying_t, self.queue_t) = (0.0, 0.0, 0.0, 0.0);
            (self.pump_t, self.cap_t, self.lack_t) = (0.0, 0.0, 0.0);
            (self.check_t, self.way_t) = (0.0, 0.0);
            if self.pump_step == 0 {
                // The valves come first; until then the pistons stand.
                self.goal[PUMP] = axes[PUMP].pos;
            }
            if self.fill_step == 60 {
                self.tie(&axes); // both have stopped somewhere on their way
            }
        }
        // Also while the belt runs down after a stop: the finger rests on the good bottle
        // that leaves and slips in behind it, or a second one would pass unseen.
        if self.check_step == 30 && !inp.input(In::CheckBottle) {
            self.check_out = false;
            self.good = self.good.wrapping_add(1);
            self.wrong = 0;
            self.check_to(40);
        }
        if self.core.running && (r[set::BottleH] - self.height).abs() > 0.01 {
            self.core.stop_with(18);
        }
        if self.core.running {
            let there = [0, 1, 2].map(|i| self.core.arrived(&axes, i, self.goal[i]));
            self.fill(dt, inp, &axes, there, r);
            self.pump(dt, inp, &axes, there, r);
            self.cap(dt, inp, &axes, there, r);
            self.check(dt, inp, r);
        }

        let run = self.core.running;
        let mut out = Bits::default();
        for (o, on) in [
            (Out::FillBelt, run && matches!(self.fill_step, 10 | 20 | 100 | 110)),
            (Out::GateIn, self.gate_in),
            (Out::GateOut, self.gate_out),
            (Out::Suction, self.suction),
            (Out::Outlet, self.outlet),
            (Out::TankFill, run && self.tank),
            (Out::LineBelt, run && self.line_runs()),
            (Out::CapIn, self.cap_in),
            (Out::CapOut, self.cap_out),
            (Out::Clamp, self.clamp),
            (Out::Spin, run && matches!(self.cap_step, 30 | 40)),
            (Out::CheckOut, self.check_out),
            (Out::Pusher, self.pusher),
        ] {
            out.set(o as u8, on);
        }
        let flow = if self.pump_step == 50 { r[set::FillFlow] } else { r[set::SuckFlow] };
        let pump = Goal { pos: self.goal[PUMP], vel: flow / PISTON, acc: r[set::PumpAcc] };
        let nozzle = if self.fill_step == 60 {
            Goal { pos: self.goal[NOZZLE], vel: pump.vel * self.ratio, acc: pump.acc * self.ratio }
        } else {
            Goal { pos: self.goal[NOZZLE], vel: r[set::NozzleVel], acc: r[set::NozzleAcc] }
        };
        let head = Goal { pos: self.goal[HEAD], vel: r[set::HeadVel], acc: r[set::HeadAcc] };
        (out, run.then_some([pump, nozzle, head]))
    }

    fn report(&self) -> Vec<u16> {
        let steps = [self.fill_step, self.pump_step, self.cap_step, self.check_step];
        let counts = [self.filled, self.capped, self.good, self.by_weight, self.by_cap];
        [self.core.running as u16, self.core.error].into_iter().chain(steps).chain(counts).collect()
    }
}

impl Auto {
    // ---- filling ----

    fn fill(&mut self, dt: f64, inp: Bits, axes: &[Axis; 3], there: [bool; 3], r: &[f64]) {
        let on = |i: In| inp.input(i);
        let necks = [In::Neck1, In::Neck2, In::Neck3, In::Neck4].map(on);
        let (all, none) = (necks.iter().all(|n| *n), !necks.iter().any(|n| *n));
        let high = (TIP - self.height - NOZZLE_FREE).max(0.0);
        self.fill_t += dt;
        if axes[PUMP].moving || axes[NOZZLE].moving {
            self.fill_t = 0.0;
        }
        if on(In::Queue) {
            self.room_t = 0.0;
        } else if self.line_runs() {
            self.room_t += dt;
        }
        match self.fill_step {
            0 => {
                self.goal[NOZZLE] = high;
                if there[NOZZLE] && (axes[NOZZLE].pos - high).abs() < 0.5 {
                    // Nobody knows what is in the bottles that stand there: out with them.
                    self.whole = false;
                    self.fill_to(90);
                }
            }
            10 => {
                self.fill_t = 0.0;
                self.gate_in = true;
                self.seen_t = if all { self.seen_t + dt } else { 0.0 };
                self.queue_t = if on(In::InNeck) && !all { self.queue_t + dt } else { 0.0 };
                if self.seen_t > 30.0 / r[set::BeltVel] + 0.05 {
                    self.gate_in = false;
                    self.fill_to(20);
                } else if self.queue_t > QUEUE_TIME {
                    self.core.stop_with(12);
                }
            }
            20 => {
                if on(In::GateInShut) {
                    self.fill_to(30);
                }
            }
            30 => {
                if self.fill_t > BELT_STOP {
                    if all {
                        self.poured = false;
                        self.goal[NOZZLE] = TIP - FLOOR - r[set::DipGap];
                        self.fill_to(40);
                    } else {
                        self.fill_to(10);
                    }
                }
            }
            40 => {
                if !all {
                    self.give_up();
                } else if there[NOZZLE] {
                    self.fill_to(50);
                }
            }
            50 => {
                if self.pump_step != 40 {
                    self.fill_t = 0.0; // the pump watches its own time
                }
                if !all {
                    self.give_up();
                } else if self.pump_step == 40 {
                    self.outlet = true;
                    if on(In::OutletOpen) {
                        // The nozzles rise as fast as the liquid.
                        self.goal[PUMP] = 0.0;
                        self.goal[NOZZLE] = (axes[NOZZLE].pos - axes[PUMP].pos * PISTON / BODY).max(high);
                        self.tie(axes);
                        (self.poured, self.whole) = (true, true);
                        self.pump_step = 50;
                        self.fill_to(60);
                    }
                }
            }
            60 => {
                if on(In::PressureHigh) {
                    self.clogged = true;
                }
                if !all {
                    self.give_up();
                } else if there[PUMP] && there[NOZZLE] {
                    self.outlet = false;
                    self.pump_to(60);
                    self.fill_to(70);
                }
            }
            70 => {
                if on(In::OutletShut) {
                    self.goal[NOZZLE] = high;
                    self.fill_to(80);
                }
            }
            80 => {
                if there[NOZZLE] {
                    self.fill_to(if self.poured { 90 } else { 10 });
                    if self.clogged {
                        self.clogged = false;
                        self.core.stop_with(14);
                    }
                }
            }
            90 => {
                self.fill_t = 0.0;
                self.gone_t = 0.0;
                if self.room_t > 400.0 / r[set::LineVel] {
                    self.gate_out = true;
                    self.fill_to(100);
                }
            }
            100 => {
                // All eyes also look between two necks for a moment, longest behind a
                // slow second belt.
                self.gone_t = if none && self.line_runs() { self.gone_t + dt } else { 0.0 };
                if self.gone_t > 90.0 / r[set::BeltVel].min(r[set::LineVel]) + 0.1 {
                    self.gate_out = false;
                    self.fill_to(110);
                }
            }
            _ => {
                if on(In::GateOutShut) {
                    if self.whole {
                        self.filled = self.filled.wrapping_add(4);
                    }
                    self.room_t = 0.0;
                    self.seen_t = 0.0;
                    self.fill_to(10);
                }
            }
        }
        // A body goes past the eye and no neck comes: the bottle lies.
        if !on(In::InLow) || on(In::InNeck) {
            self.lying_t = 0.0;
        } else if matches!(self.fill_step, 10 | 20 | 100 | 110) {
            self.lying_t += dt;
            if self.lying_t > 100.0 / r[set::BeltVel] + 0.25 {
                self.core.stop_with(11);
            }
        }
        if self.fill_t > TIMEOUT {
            self.core.stop_with(15);
        }
    }

    fn fill_to(&mut self, step: u16) {
        self.fill_step = step;
        self.fill_t = 0.0;
        self.seen_t = 0.0;
        self.queue_t = 0.0;
    }

    /// The pump and the nozzles arrive together from where they are.
    fn tie(&mut self, axes: &[Axis; 3]) {
        self.ratio = ((axes[NOZZLE].pos - self.goal[NOZZLE]) / axes[PUMP].pos.max(1.0)).clamp(0.05, 3.0);
    }

    /// A bottle is gone while the nozzles are down. The others go out as they are,
    /// and the rest in the pump goes back into the tank.
    fn give_up(&mut self) {
        self.outlet = false;
        self.whole = false;
        self.pump_to(0);
        self.fill_to(70);
        self.core.stop_with(13);
    }

    // ---- pump and tank ----

    fn pump(&mut self, dt: f64, inp: Bits, axes: &[Axis; 3], there: [bool; 3], r: &[f64]) {
        let on = |i: In| inp.input(i);
        self.pump_t += dt;
        if axes[PUMP].moving {
            self.pump_t = 0.0;
        }
        match self.pump_step {
            0 => {
                self.outlet = false;
                self.suction = true;
                if on(In::SuctionOpen) && on(In::OutletShut) {
                    self.goal[PUMP] = 0.0;
                    self.pump_to(5);
                }
            }
            5 => {
                if there[PUMP] && axes[PUMP].pos < 0.5 {
                    self.pump_to(10);
                }
            }
            10 => {
                self.suction = true;
                if r[set::Volume] > BODY * (self.height - SHOULDER - FLOOR) + SHOULDER_ML {
                    self.core.stop_with(10);
                } else if on(In::SuctionOpen) && on(In::OutletShut) && on(In::TankLow) {
                    self.goal[PUMP] = r[set::Volume] * r[set::Trim] / 100.0 / PISTON;
                    self.pump_to(20);
                }
            }
            20 => {
                if there[PUMP] {
                    self.suction = false;
                    self.pump_to(30);
                }
            }
            30 => {
                if on(In::SuctionShut) {
                    self.pump_to(40);
                }
            }
            60 => {
                if on(In::OutletShut) {
                    self.pump_to(10);
                }
            }
            // 40 and 50: the filling station goes on from here.
            _ => self.pump_t = 0.0,
        }
        if self.pump_t > TIMEOUT {
            self.core.stop_with(if self.pump_step == 10 && !on(In::TankLow) { 17 } else { 16 });
        }
        if on(In::TankHigh) {
            self.tank = false;
        } else if !on(In::TankLow) {
            self.tank = true;
        }
    }

    fn pump_to(&mut self, step: u16) {
        self.pump_step = step;
        self.pump_t = 0.0;
    }

    // ---- caps ----

    fn cap(&mut self, dt: f64, inp: Bits, axes: &[Axis; 3], there: [bool; 3], r: &[f64]) {
        let on = |i: In| inp.input(i);
        let low = PAD - self.height - CAP;
        self.cap_t += dt;
        if axes[HEAD].moving {
            self.cap_t = 0.0;
        }
        match self.cap_step {
            0 => {
                self.goal[HEAD] = low - HEAD_FREE;
                (self.clamp, self.cap_in, self.cap_out) = (false, false, false);
                if there[HEAD] && (axes[HEAD].pos - low + HEAD_FREE).abs() < 0.5 && self.cap_t > BELT_STOP && on(In::CapOutShut) {
                    self.cap_to(10);
                }
            }
            10 => {
                if !(self.cap_in && on(In::Queue)) {
                    self.cap_t = 0.0;
                }
                if on(In::CapBottle) {
                    if self.line_runs() {
                        self.cap_seen_t += dt;
                    }
                } else {
                    self.cap_seen_t = 0.0;
                    if on(In::CapReady) {
                        self.cap_in = true;
                    }
                }
                self.lack_t = if self.cap_in || on(In::CapReady) || on(In::CapBottle) { 0.0 } else { self.lack_t + dt };
                if self.cap_seen_t > 20.0 / r[set::LineVel] + 0.05 {
                    self.cap_in = false;
                    self.clamp = true;
                    self.cap_to(20);
                } else if self.lack_t > CAP_LACK {
                    self.core.stop_with(20);
                }
            }
            20 => {
                if on(In::CapInShut) && on(In::ClampShut) {
                    self.goal[HEAD] = low;
                    self.cap_to(30);
                }
            }
            30 => {
                if there[HEAD] {
                    self.cap_to(40);
                }
            }
            40 => {
                self.tight = on(In::TorqueOk);
                if self.tight || self.cap_t > TIGHTEN_TIME {
                    self.goal[HEAD] = low - HEAD_FREE;
                    self.cap_to(50);
                }
            }
            50 => {
                if axes[HEAD].pos < low - RISEN {
                    self.clamp = false;
                }
                if there[HEAD] {
                    self.cap_to(60);
                }
            }
            60 => {
                self.cap_t = 0.0;
                if self.check_step == 10 && !self.way {
                    self.way = true;
                    self.way_t = 0.0;
                    self.cap_out = true;
                    self.cap_to(70);
                }
            }
            70 => {
                if !on(In::CapBottle) {
                    self.cap_out = false;
                    self.cap_to(80);
                }
            }
            _ => {
                if on(In::CapOutShut) {
                    self.cap_to(10);
                    if self.tight {
                        self.capped = self.capped.wrapping_add(1);
                        self.loose = 0;
                    } else {
                        self.loose += 1;
                        if self.loose >= LOOSE_IN_A_ROW {
                            self.loose = 0;
                            self.core.stop_with(22);
                        }
                    }
                }
            }
        }
        if self.cap_t > TIMEOUT {
            self.core.stop_with(21);
        }
    }

    fn cap_to(&mut self, step: u16) {
        self.cap_step = step;
        self.cap_t = 0.0;
        self.cap_seen_t = 0.0;
        self.lack_t = 0.0;
    }

    // ---- check ----

    /// The second belt stands while the pusher is out.
    fn line_runs(&self) -> bool {
        !matches!(self.check_step, 0 | 45 | 50)
    }

    fn check(&mut self, dt: f64, inp: Bits, r: &[f64]) {
        let on = |i: In| inp.input(i);
        self.check_t += dt;
        match self.check_step {
            0 => {
                self.pusher = false;
                self.check_out = false;
                if on(In::PusherBack) {
                    self.way = false;
                    self.check_to(10);
                }
            }
            10 => {
                if on(In::CheckBottle) {
                    if self.check_t > 20.0 / r[set::LineVel] + 0.05 {
                        self.check_to(20);
                    }
                } else {
                    self.check_t = 0.0;
                    if self.way {
                        self.way_t += dt;
                        if self.way_t > TIMEOUT {
                            // Someone has to look for it; then the line goes on.
                            self.way = false;
                            self.core.stop_with(30);
                        }
                    }
                }
            }
            20 => {
                if self.check_t > WEIGH_TIME {
                    self.bad_weight = !on(In::WeightOk);
                    self.bad_cap = !on(In::CapOk);
                    if self.bad_weight || self.bad_cap {
                        self.check_to(45);
                    } else {
                        self.check_out = true;
                        self.check_to(30);
                    }
                }
            }
            // `step` ends it.
            30 => {}
            40 => {
                if self.check_t > 90.0 / r[set::LineVel] + 0.1 {
                    self.way = false;
                    self.check_to(10);
                }
            }
            45 => {
                // A bottle that waits behind must not run into the pusher.
                if self.check_t > BELT_STOP {
                    self.pusher = true;
                    self.check_to(50);
                }
            }
            _ => {
                if !on(In::CheckBottle) && on(In::PusherOut) {
                    self.check_to(0);
                    if self.bad_weight {
                        self.by_weight = self.by_weight.wrapping_add(1);
                        self.wrong += 1;
                        if self.wrong >= WRONG_IN_A_ROW {
                            self.wrong = 0;
                            self.core.stop_with(32);
                        }
                    } else {
                        self.by_cap = self.by_cap.wrapping_add(1);
                    }
                }
            }
        }
        if self.check_t > TIMEOUT {
            self.core.stop_with(31);
        }
    }

    fn check_to(&mut self, step: u16) {
        self.check_step = step;
        self.check_t = 0.0;
    }
}
