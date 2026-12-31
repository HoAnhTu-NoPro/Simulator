//! The built-in program. `codesys/FB_Storage` has the same steps.
//!
//! It holds the map of the warehouse itself. The sensors on the carriage check the
//! map at every bin. When both disagree, the bin eyes are tested first at two places
//! that are known, and only then the map is put right.

use super::*;

pub const ERR_POSITION: u16 = 10;
pub const ERR_STROKE: u16 = 12;
pub const ERR_NOT_CENTRED: u16 = 20;
pub const ERR_CENTRED_STUCK: u16 = 21;
pub const ERR_NOT_AT_BIN: u16 = 22;
pub const ERR_NO_TOTE: u16 = 23;
pub const ERR_TOTE_STUCK: u16 = 24;
pub const ERR_TOTE_LOST: u16 = 25;
pub const ERR_SLIPPED: u16 = 26;
pub const ERR_EYE_BLIND: u16 = 27;
pub const ERR_EYE_STUCK: u16 = 28;
pub const ERR_INFEED: u16 = 30;
pub const ERR_PICKUP_STUCK: u16 = 31;
pub const ERR_FULL: u16 = 40;
pub const ERR_OUTFEED: u16 = 41;
pub const ERR_DROP_BLIND: u16 = 42;

/// Longest time that an axis may stand beside its goal, and for a sensor to answer.
const TIMEOUT: f64 = 5.0;
const SENSE_TIME: f64 = 1.0;
/// The crane stands this long before it believes the eyes.
const LOOK_TIME: f64 = 0.08;
/// A tote runs on against its stop after the eye has seen it.
const SETTLE_TIME: f64 = 0.15;
/// Longest ways of a tote on the conveyors, and longest wait for someone to take it.
const INFEED_TIME: f64 = 8.0;
const OUTFEED_TIME: f64 = 6.0;
const FULL_TIME: f64 = 60.0;
/// The last belt runs on for a tote that is still on its way.
const EXIT_TIME: f64 = 10.0;

/// The fork goes in this far below a tote, and lifts it this far above the shelf.
const UNDER: f64 = 25.0;
const LIFT: f64 = 30.0;

/// Ends of the strokes of X and Z, and the place of the eye test: there are plates at
/// the lower height and nothing at the upper one.
const X_ENDS: [f64; 2] = [-450.0, 4750.0];
const Z_ENDS: [f64; 2] = [0.0, 2200.0];
const TEST_X: f64 = PLATE;
const TEST_Z: [f64; 2] = [0.0, 150.0];

/// Kind of a tote that the program knows nothing about. It goes out first.
const UNKNOWN: u16 = 4;

const JOB_NONE: u16 = 0;
const JOB_STORE: u16 = 1;
const JOB_FETCH: u16 = 2;
const JOB_BOTH: u16 = 3;
const JOB_RETURN: u16 = 4;
const JOB_CHECK: u16 = 5;

/// Where the crane goes at the end of a cycle.
#[derive(Clone, Copy, PartialEq)]
enum Aim {
    Stay,
    /// Below the tote at the source.
    Source,
    /// Above the shelf at the destination, or below the tote that was put there.
    Above,
    Below,
}

#[derive(Clone)]
pub struct Auto {
    core: Core,
    goal: [f64; 3],
    step: u16,
    t: f64,
    job: u16,
    /// Kind of the tote in every bin or 0, and its number in the order of arrival.
    map: [u16; BINS],
    born: [u32; BINS],
    /// Totes of each kind on the map.
    count: [u16; 5],
    next: u32,
    /// Bins from 1 on; 0 is the infeed as a source and the outfeed as a destination.
    from: usize,
    to: usize,
    /// Kind and number of the tote on the fork.
    cargo: u16,
    number: u32,
    /// Measures of the place where the crane goes, fixed when it leaves for it.
    base: f64,
    reach: f64,
    /// The eyes have been tested since the map was in doubt; where to go on after it.
    tested: bool,
    back: u16,
    /// The last trip stored a tote, so the next one may fetch one.
    stored_last: bool,

    in_step: u16,
    in_t: f64,
    in_seen: f64,
    in_kind: u16,
    /// The tote on its way to the crane has left the first belt.
    left: bool,

    out_step: u16,
    out_t: f64,
    exit_t: f64,
    passed: bool,
    /// The crane is setting a tote down there.
    placing: bool,

    stored: u16,
    fetched: u16,
    doubles: u16,
    returned: u16,
    mismatches: u16,
}

impl Default for Auto {
    fn default() -> Auto {
        Auto {
            core: Core::default(),
            goal: [0.0; 3],
            step: 0,
            t: 0.0,
            job: 0,
            map: [0; BINS],
            born: [0; BINS],
            count: [0; 5],
            next: 1,
            from: 0,
            to: 0,
            cargo: 0,
            number: 0,
            base: 0.0,
            reach: 0.0,
            tested: false,
            back: 0,
            stored_last: false,
            in_step: 0,
            in_t: 0.0,
            in_seen: 0.0,
            in_kind: 0,
            left: false,
            out_step: 0,
            out_t: 0.0,
            exit_t: 0.0,
            passed: false,
            placing: false,
            stored: 0,
            fetched: 0,
            doubles: 0,
            returned: 0,
            mismatches: 0,
        }
    }
}

fn add(n: &mut u16) {
    *n = n.wrapping_add(1);
}

impl Program for Auto {
    fn step(&mut self, dt: f64, inp: Bits, axes: [Axis; 3], r: &[f64]) -> (Bits, Option<[Goal; 3]>) {
        let on = |i: In| inp.input(i);
        let b = self.core.begin(inp, &axes);
        if b.fresh {
            *self = Auto {
                core: self.core.clone(),
                stored: self.stored,
                fetched: self.fetched,
                doubles: self.doubles,
                returned: self.returned,
                mismatches: self.mismatches,
                ..Auto::default()
            };
        }
        if b.first {
            self.goal = axes.map(|a| a.pos);
            self.step = 5;
        }
        if b.started {
            self.t = 0.0;
            self.in_t = 0.0;
            self.out_t = 0.0;
            self.exit_t = 0.0;
        }
        if self.core.running && !fits(r) {
            self.core.stop_with(ERR_STROKE);
        } else if b.started {
            self.approach(r);
        }
        if self.core.running {
            self.t = if axes.iter().any(|a| a.moving) { 0.0 } else { self.t + dt };
            self.watch(inp);
        }
        if self.core.running {
            if self.step != 5 {
                self.infeed(dt, inp);
                self.outfeed(dt, inp);
            }
            self.crane(inp, &axes, r);
        }

        let run = self.core.running;
        // No tote may run against a fork that was left out before the first start.
        let belts = run && self.step != 5;
        let mut out = Bits::default();
        out.set(Out::FeedBelt as u8, belts && (!on(In::FeedReady) || self.in_step == 10 && !self.left));
        out.set(Out::PickBelt as u8, belts && self.in_step <= 10);
        out.set(Out::DropBelt as u8, belts && self.out_step == 10);
        out.set(Out::ExitBelt as u8, belts && (self.out_step == 10 || !on(In::AtExit) && self.exit_t < EXIT_TIME));
        out.set(Out::Beacon as u8, run && self.step != 0);
        let goal = |i: usize, vel: usize, acc: usize| Goal { pos: self.goal[i], vel: r[vel], acc: r[acc] };
        (out, run.then(|| [goal(X, set::XVel, set::XAcc), goal(Z, set::ZVel, set::ZAcc), goal(FORK, set::ForkVel, set::ForkAcc)]))
    }

    fn report(&self) -> Vec<u16> {
        let stock = self.stock();
        let c = &self.core;
        vec![c.running as u16, c.error, self.step, self.job, self.in_step, self.out_step, self.stored, self.fetched, stock, self.doubles, self.returned, self.mismatches]
    }
}

/// All bins, the conveyors and the way between them lie within the strokes.
fn fits(r: &[f64]) -> bool {
    r[set::FirstX] + PITCHES_X * r[set::PitchX] <= X_ENDS[1]
        && r[set::FirstZ] - UNDER >= Z_ENDS[0]
        && r[set::StationZ] - UNDER >= Z_ENDS[0]
        && r[set::FirstZ] + PITCHES_Z * r[set::PitchZ] + LIFT <= Z_ENDS[1]
}
const PITCHES_X: f64 = COLUMNS as f64 - 1.0;
const PITCHES_Z: f64 = LEVELS as f64 - 1.0;

impl Auto {
    fn stock(&self) -> u16 {
        self.count.iter().sum()
    }

    fn go(&mut self, step: u16) {
        self.step = step;
        self.t = 0.0;
    }

    /// Before the fork is out, a start goes to the place again, as someone may have
    /// taught it anew.
    fn approach(&mut self, r: &[f64]) {
        let (step, aim) = match self.step {
            10 | 20 => (10, Aim::Source),
            60 | 70 => (60, Aim::Above),
            105 | 110 => (105, Aim::Below),
            _ => return,
        };
        self.go(step);
        self.leave_for(aim, r);
    }

    /// While the crane travels, the fork is in, nothing sticks out, and the tote is
    /// still there.
    fn watch(&mut self, inp: Bits) {
        let on = |i: In| inp.input(i);
        if matches!(self.step, 0 | 10 | 60 | 105 | 200 | 210) {
            if !on(In::ForkCentred) {
                self.core.stop_with(ERR_NOT_CENTRED);
            } else if !on(In::CarriageClear) {
                self.core.stop_with(ERR_SLIPPED);
            } else if self.cargo != 0 && !on(In::ToteOnFork) {
                self.core.stop_with(ERR_TOTE_LOST);
            } else if self.cargo == 0 && on(In::ToteOnFork) {
                self.core.stop_with(ERR_TOTE_STUCK);
            }
        }
    }

    // ---- conveyors ----

    fn infeed(&mut self, dt: f64, inp: Bits) {
        let on = |i: In| inp.input(i);
        self.in_t += dt;
        self.in_seen = if on(In::AtPickup) { self.in_seen + dt } else { 0.0 };
        match self.in_step {
            0 | 10 => {
                if self.in_seen >= SETTLE_TIME {
                    self.in_kind = on(In::CodeA) as u16 + 2 * on(In::CodeB) as u16;
                    self.in_step = 20;
                } else if self.in_step == 0 {
                    self.in_t = 0.0;
                    if on(In::FeedReady) {
                        self.left = false;
                        self.in_step = 10;
                    }
                } else {
                    if !on(In::FeedReady) {
                        self.left = true;
                    }
                    if self.in_t > INFEED_TIME {
                        self.core.stop_with(ERR_INFEED);
                    }
                }
            }
            20 => {
                if !on(In::AtPickup) {
                    self.in_step = 0; // someone took it
                }
            }
            _ => {} // the crane is there and ends this step
        }
    }

    fn outfeed(&mut self, dt: f64, inp: Bits) {
        let on = |i: In| inp.input(i);
        self.out_t += dt;
        self.exit_t = if on(In::AtExit) || self.out_step == 10 { 0.0 } else { self.exit_t + dt };
        match self.out_step {
            0 => {
                self.out_t = 0.0;
                // Behind the drop place something may be left from before the start.
                if (on(In::AtDrop) || on(In::OutPassed)) && !self.placing {
                    self.passed = false;
                    self.out_step = 10;
                }
            }
            10 => {
                if on(In::OutPassed) {
                    self.passed = true;
                }
                if self.passed && !on(In::AtDrop) && !on(In::OutPassed) {
                    self.out_step = 0;
                } else if self.out_t > OUTFEED_TIME {
                    if self.passed && !on(In::AtDrop) {
                        self.out_step = 20;
                        self.out_t = 0.0;
                    } else {
                        self.core.stop_with(ERR_OUTFEED);
                    }
                }
            }
            _ => {
                if !on(In::OutPassed) {
                    self.out_step = 0;
                } else if self.out_t > FULL_TIME {
                    self.core.stop_with(ERR_FULL);
                }
            }
        }
    }

    // ---- crane ----

    fn crane(&mut self, inp: Bits, axes: &[Axis; 3], r: &[f64]) {
        let on = |i: In| inp.input(i);
        let there = |i: usize| self.core.arrived(axes, i, self.goal[i]);
        let (fork, high) = (there(FORK), there(Z));
        let at = there(X) && high;
        let late = self.t > SENSE_TIME;
        let looked = at && self.t >= LOOK_TIME;
        let mut aim = Aim::Stay;
        let mut search = false;
        // A sensor that does not answer in time.
        let mut wrong = 0;
        // What the eye sees in the bin where the crane works.
        let eye = if self.reach > 0.0 { on(In::BinFar) } else { on(In::BinNear) };
        match self.step {
            0 => {
                self.tested = false;
                let fetch = if self.out_step != 20 { self.oldest(r) } else { 0 };
                let ready = self.in_step == 20 && if self.in_kind == 0 { self.out_step != 20 } else { (self.stock() as usize) < BINS };
                self.from = 0;
                self.job = JOB_NONE;
                if ready && !(self.stored_last && fetch > 0) {
                    self.job = if self.in_kind == 0 { JOB_RETURN } else { JOB_STORE };
                    self.go(10);
                } else if fetch > 0 {
                    self.from = fetch;
                    self.job = if self.stored_last { JOB_BOTH } else { JOB_FETCH };
                    self.go(10);
                }
                // Without work it waits at the infeed.
                aim = Aim::Source;
            }
            5 => {
                self.goal[FORK] = 0.0;
                if fork {
                    if !on(In::ForkCentred) {
                        wrong = ERR_NOT_CENTRED;
                    } else if !on(In::CarriageClear) {
                        wrong = ERR_SLIPPED;
                    } else if on(In::ToteOnFork) {
                        // Nobody knows where it is from: out with it.
                        self.cargo = UNKNOWN;
                        self.number = 0;
                        self.to = 0;
                        self.job = JOB_RETURN;
                        aim = Aim::Above;
                        self.go(60);
                    } else {
                        self.go(0);
                    }
                }
            }
            10 => {
                if looked {
                    self.step = 20;
                }
            }
            20 => {
                if !on(In::AtColumn) || !on(In::LevelLow) {
                    wrong = ERR_NOT_AT_BIN;
                } else if self.from == 0 {
                    if self.in_step == 20 {
                        self.in_step = 30;
                        self.goal[FORK] = self.reach;
                        self.go(30);
                    } else {
                        self.go(0);
                    }
                } else if eye {
                    self.tested = false;
                    self.goal[FORK] = self.reach;
                    self.go(30);
                } else if !self.tested {
                    self.test(10);
                } else {
                    self.forget(self.from);
                    self.stored_last = false;
                    self.go(0);
                }
            }
            30 => {
                if fork {
                    if on(In::ForkCentred) {
                        wrong = ERR_CENTRED_STUCK;
                    } else {
                        self.goal[Z] = self.base + LIFT;
                        self.go(40);
                    }
                }
            }
            40 => {
                if high {
                    if !on(In::LevelHigh) {
                        wrong = ERR_NOT_AT_BIN;
                    } else if on(In::ToteOnFork) {
                        self.goal[FORK] = 0.0;
                        self.go(50);
                    } else if late {
                        // The next start sets down what may be there and tries again.
                        self.goal[Z] = self.base - UNDER;
                        self.step = 45;
                        self.core.stop_with(ERR_NO_TOTE);
                    }
                }
            }
            45 => {
                if high {
                    if on(In::ToteOnFork) {
                        wrong = ERR_TOTE_STUCK;
                    } else {
                        self.goal[FORK] = 0.0;
                        self.go(47);
                    }
                }
            }
            47 => {
                if fork {
                    if !on(In::ForkCentred) {
                        wrong = ERR_NOT_CENTRED;
                    } else {
                        if self.from == 0 {
                            self.in_step = 0;
                        }
                        self.go(0);
                    }
                }
            }
            50 => {
                if fork {
                    if !on(In::ForkCentred) {
                        wrong = ERR_NOT_CENTRED;
                    } else if !on(In::CarriageClear) {
                        wrong = ERR_SLIPPED;
                    } else if !on(In::ToteOnFork) {
                        wrong = ERR_TOTE_LOST;
                    } else if self.from == 0 && on(In::AtPickup) {
                        wrong = ERR_PICKUP_STUCK;
                    } else {
                        self.to = 0;
                        self.stored_last = false;
                        if self.from > 0 {
                            let k = self.from - 1;
                            self.cargo = self.map[k];
                            self.number = self.born[k];
                            self.take_off(k);
                            if self.job == JOB_BOTH {
                                add(&mut self.doubles);
                            }
                        } else {
                            self.in_step = 0;
                            self.number = 0;
                            self.cargo = UNKNOWN;
                            if self.in_kind != 0 {
                                self.cargo = self.in_kind;
                                self.number = self.next;
                                self.next = self.next.wrapping_add(1);
                                search = true;
                            }
                        }
                        aim = Aim::Above;
                        self.go(60);
                    }
                }
            }
            60 => {
                if looked {
                    self.step = 70;
                }
            }
            70 => {
                if !on(In::AtColumn) || !on(In::LevelHigh) {
                    wrong = ERR_NOT_AT_BIN;
                } else if self.to == 0 {
                    // The outfeed watches how long this takes.
                    if self.out_step == 0 && !on(In::AtDrop) && !on(In::OutPassed) {
                        self.placing = true;
                        self.goal[FORK] = self.reach;
                        self.go(80);
                    }
                } else if !eye {
                    self.tested = false;
                    self.goal[FORK] = self.reach;
                    self.go(80);
                } else if !self.tested {
                    self.test(60);
                } else {
                    // Someone put a tote there. The eyes are good for the next bin too.
                    self.map[self.to - 1] = UNKNOWN;
                    self.born[self.to - 1] = 0;
                    self.count[UNKNOWN as usize] += 1;
                    add(&mut self.mismatches);
                    search = true;
                    aim = Aim::Above;
                    self.go(60);
                }
            }
            80 => {
                if fork {
                    if on(In::ForkCentred) {
                        wrong = ERR_CENTRED_STUCK;
                    } else {
                        self.goal[Z] = self.base - UNDER;
                        self.go(90);
                    }
                }
            }
            90 => {
                if high {
                    if !on(In::LevelLow) {
                        wrong = ERR_NOT_AT_BIN;
                    } else if on(In::ToteOnFork) {
                        wrong = ERR_TOTE_STUCK;
                    } else {
                        if self.to > 0 {
                            self.map[self.to - 1] = self.cargo;
                            self.born[self.to - 1] = self.number;
                            self.count[self.cargo as usize] += 1;
                            add(&mut self.stored);
                        } else if self.cargo == UNKNOWN {
                            add(&mut self.returned);
                        } else {
                            add(&mut self.fetched);
                        }
                        self.cargo = 0;
                        self.goal[FORK] = 0.0;
                        self.go(100);
                    }
                }
            }
            100 => {
                if fork {
                    if !on(In::ForkCentred) {
                        wrong = ERR_NOT_CENTRED;
                    } else if !on(In::CarriageClear) {
                        wrong = ERR_SLIPPED;
                    } else if self.to > 0 {
                        self.go(110);
                    } else if !on(In::AtDrop) {
                        wrong = ERR_DROP_BLIND;
                    } else {
                        self.placing = false;
                        self.go(0);
                    }
                }
            }
            105 => {
                if looked {
                    self.step = 110;
                }
            }
            110 => {
                if self.t >= LOOK_TIME {
                    if eye {
                        self.stored_last = true;
                        self.go(0);
                    } else if !self.tested {
                        self.test(105);
                    } else {
                        self.forget(self.to);
                        self.go(0);
                    }
                }
            }
            200 => {
                if looked {
                    if on(In::BinFar) && on(In::BinNear) {
                        self.goal[Z] = TEST_Z[1];
                        self.go(210);
                    } else {
                        wrong = ERR_EYE_BLIND;
                    }
                }
            }
            _ => {
                if looked {
                    if on(In::BinFar) || on(In::BinNear) {
                        wrong = ERR_EYE_STUCK;
                    } else {
                        self.tested = true;
                        self.job = if self.back == 10 { JOB_FETCH } else { JOB_STORE };
                        aim = match self.back {
                            10 => Aim::Source,
                            60 => Aim::Above,
                            _ => Aim::Below,
                        };
                        let back = self.back;
                        self.go(back);
                    }
                }
            }
        }
        if wrong != 0 && late {
            self.core.stop_with(wrong);
        }
        if self.t > TIMEOUT && !(at && fork) {
            self.core.stop_with(ERR_POSITION);
        }
        if search {
            self.to = self.nearest(r);
            if self.to == 0 {
                self.job = JOB_RETURN;
            }
        }
        if aim != Aim::Stay {
            self.leave_for(aim, r);
        }
    }

    /// The eyes disagree with the map: are they in order?
    fn test(&mut self, back: u16) {
        self.back = back;
        self.job = JOB_CHECK;
        self.goal[X] = TEST_X;
        self.goal[Z] = TEST_Z[0];
        self.go(200);
    }

    /// The tote that should be in the bin is not there.
    fn forget(&mut self, bin: usize) {
        self.take_off(bin - 1);
        add(&mut self.mismatches);
    }

    fn take_off(&mut self, k: usize) {
        self.count[self.map[k] as usize] -= 1;
        self.map[k] = 0;
    }

    /// Bin with the tote that has to go out next, or 0: one that nobody knows, or the
    /// oldest of a kind of which there is more than enough. If the warehouse is full,
    /// the oldest of all.
    fn oldest(&self, r: &[f64]) -> usize {
        let over = |k: usize| self.count[k] as f64 > r[set::TargetA + k - 1];
        let wanted = [self.stock() as usize >= BINS, over(1), over(2), over(3), self.count[4] > 0];
        if !wanted.contains(&true) {
            return 0;
        }
        let mut best = 0;
        for k in 0..BINS {
            if self.map[k] != 0 && (wanted[0] || wanted[self.map[k] as usize]) && (best == 0 || self.born[k] < self.born[best - 1]) {
                best = k + 1;
            }
        }
        best
    }

    /// Free bin with the shortest way from the infeed, or 0. X and Z run at the same
    /// time, so the slower one counts; the other one decides between equal ones.
    fn nearest(&self, r: &[f64]) -> usize {
        let (mut best, mut least) = (0, 0.0);
        for k in 0..BINS {
            if self.map[k] == 0 {
                let (_, column, level) = place(k);
                let x = column as f64 * r[set::PitchX] / r[set::XVel];
                let z = (r[set::FirstZ] + level as f64 * r[set::PitchZ] - r[set::StationZ]).abs() / r[set::ZVel];
                let way = x.max(z) + 0.1 * x.min(z);
                if best == 0 || way < least {
                    (best, least) = (k + 1, way);
                }
            }
        }
        best
    }

    /// Sends the crane to a bin or a conveyor. The measures stay the same until it
    /// leaves again, whatever happens to the settings.
    fn leave_for(&mut self, aim: Aim, r: &[f64]) {
        let bin = if aim == Aim::Source { self.from } else { self.to };
        // The infeed is before the first column, the outfeed before the second.
        let (mut side, mut column, mut z) = (-1.0, (aim != Aim::Source) as usize, r[set::StationZ]);
        if bin > 0 {
            let level;
            (side, column, level) = place(bin - 1);
            z = r[set::FirstZ] + level as f64 * r[set::PitchZ];
        }
        self.base = z;
        self.reach = side * r[set::Reach];
        let x = r[set::FirstX] + column as f64 * r[set::PitchX];
        let z = if aim == Aim::Above { z + LIFT } else { z - UNDER };
        if x != self.goal[X] || z != self.goal[Z] {
            (self.goal[X], self.goal[Z]) = (x, z);
            self.t = 0.0;
        }
    }
}
