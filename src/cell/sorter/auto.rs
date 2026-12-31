//! The built-in program. `codesys/FB_Sorter` has the same steps.
//!
//! It keeps a list of the parcels on the main belt, moves them on with the pulses
//! of the belt, and compares the list with every photo eye. It goes on doing so
//! while the machine stops, as the belt still runs on a little.

use super::*;

// ---- lengths along the belt in mm, from the eye of the scanner ----

/// The eyes before the three beds, and the one at the end.
pub const EYE: [f64; 4] = [1950.0, 3350.0, 4750.0, 6250.0];
pub const BED: [f64; 3] = [2300.0, 3700.0, 5100.0];
pub const BED_LEN: f64 = 650.0;
/// Belt travel between two edges of the encoder, and how fast the belt starts.
pub const PULSE: f64 = 50.0;
pub const RAMP: f64 = 6000.0;
/// A parcel may be this far from where it is expected at an eye.
const WINDOW: f64 = 120.0;
/// Longest parcel.
const LONG: f64 = 600.0;
/// The scanner must have answered when a parcel is here.
const READ_BY: f64 = 800.0;
/// Belt travel within which a released parcel reaches the scanner, and a steered
/// one the eye of its chute.
const TO_SCAN: f64 = 1800.0;
const TO_CHUTE: f64 = 1800.0;
/// The parcel that waits at the metering belt needs this travel to get going.
const START_UP: f64 = 120.0;
/// A parcel of another length than the one that was scanned is another one.
const OTHER: f64 = 75.0;
/// Room in a chute above the eye that tells that it is full.
const ROOM: f64 = 1000.0;

// ---- times in s ----

/// Covered this long, the eye of a chute means a parcel that stands there.
const FULL_ON: f64 = 0.8;
const FULL_OFF: f64 = 0.5;
/// Longer than this no parcel needs to slide past the first eye.
const STAND: f64 = 1.5;
/// A parcel in a chute stands or has passed by then.
const SETTLED: f64 = 3.0;
/// From the command until the wheels turn, with some reserve.
const REACT: f64 = 0.1;
const STEER_TIMEOUT: f64 = 5.0;
const END_TIMEOUT: f64 = 30.0;

/// Wheels this close to their angle in degrees are steered.
const STEERED: f64 = 1.5;
const MAX: usize = 24;

/// A parcel on the main belt; the list begins with the one farthest ahead.
#[derive(Clone, Copy, Default)]
struct Parcel {
    /// How far its front has come, and its length.
    pos: f64,
    len: f64,
    /// Chute 1 to 6, or 0 for the end of the line.
    dest: u16,
    /// The eye and the bed that it reaches next, from 0.
    eye: usize,
    bed: usize,
    /// Number of an eye that did not see it, or 0.
    missed: usize,
    read: bool,
    /// It goes to the end of the line whatever its label says.
    reject: bool,
    /// Its chute is reserved.
    go: bool,
    /// It is under an eye, which measures its length.
    open: bool,
    gone: bool,
}

/// A parcel between a bed and the lower part of a chute.
#[derive(Clone, Copy, Default)]
struct Sent {
    chute: usize,
    len: f64,
    /// 0: on its way, 1: at the first eye, 2: past it.
    step: u16,
    /// Belt travel in step 0, time in step 2.
    t: f64,
    wrong: bool,
    gone: bool,
}

#[derive(Clone, Default)]
pub struct Auto {
    core: Core,
    fault: u16,
    /// The wheels have been steered since the start.
    ready: bool,
    main: bool,
    /// Sensors of the last cycle.
    pulse: bool,
    done: bool,
    unread_old: bool,
    scan: bool,
    eyes: [bool; 4],
    arrive: [bool; 7],
    low: [bool; 7],

    n: usize,
    list: [Parcel; MAX],
    sent_n: usize,
    sent: [Sent; MAX],

    /// 1 left, -1 right, 0 straight on.
    dir: [i16; 3],
    /// Belt travel until a steered parcel is off the bed.
    leave: [f64; 3],
    /// The bed runs on alone to get rid of its parcel while the belt waits.
    alone: [bool; 3],
    bed_step: [u16; 3],
    /// Travel since an eye is covered.
    cover: [f64; 4],
    scan_cover: f64,
    /// The same, but not from before the last start; and how much is too much.
    jam: [f64; 4],
    jam_max: [f64; 4],
    scan_jam: f64,
    /// Travel since the last parcel left the scanner and the metering belt.
    scan_gap: f64,
    meter_gap: f64,

    step: u16,
    hold: bool,
    released: u16,
    release_d: f64,
    silent: u16,
    end_missed: u16,
    /// Speed that the belt must have now, what it has run at that speed since the
    /// last pulse, and how much of that is counted already.
    speed: f64,
    since: f64,
    counted: f64,
    pulse_t: f64,
    wait_t: f64,
    end_t: f64,
    full: [bool; 7],
    full_t: [f64; 7],
    clear_t: [f64; 7],
    /// Parcels that came since the eye for "full" has last seen one.
    blind: [u16; 7],
    /// How long a parcel has been at the first eye of a chute.
    stand_t: [f64; 6],

    sorted: u16,
    missorted: u16,
    unread: u16,
    refused: u16,
    lost: u16,
    unknown: u16,
}

impl Program for Auto {
    fn step(&mut self, dt: f64, inp: Bits, axes: [Axis; 3], r: &[f64]) -> (Bits, Option<[Goal; 3]>) {
        let on = |i: In| inp.input(i);
        let b = self.core.begin(inp, &axes);
        if b.fresh {
            *self = Auto {
                core: self.core.clone(),
                sorted: self.sorted,
                missorted: self.missorted,
                unread: self.unread,
                refused: self.refused,
                lost: self.lost,
                unknown: self.unknown,
                ..Auto::default()
            };
        }
        if b.started {
            self.ready = false;
            self.silent = 0;
            self.end_missed = 0;
            self.pulse_t = 0.0;
            self.wait_t = 0.0;
            self.end_t = 0.0;
            self.release_d = 0.0;
            self.scan_jam = 0.0;
            self.jam = [0.0; 4];
            self.blind = [0; 7];
        }
        self.fault = 0;

        // ---- what the settings ask for ----
        let vel = r[set::BeltVel];
        // Travel until a steered parcel is off the wheels, besides its length.
        let leave = 500.0 + 0.26 * vel;
        // The wheels turn from one side to the other between two parcels.
        let turn = 2.0 * r[set::Angle] / r[set::SteerVel] + r[set::SteerVel] / r[set::SteerAcc] + REACT;
        let need = leave.max(BED_LEN + 40.0) + vel * turn;
        if r[set::Gap] < need {
            self.fail(10);
        }

        // ---- the belt has moved ----
        let to = if self.main { vel } else { 0.0 };
        self.speed = if self.speed < to { (self.speed + RAMP * dt).min(to) } else { (self.speed - RAMP * dt).max(to) };
        self.since += self.speed * dt;
        let edge = on(In::Pulse) != self.pulse;
        self.pulse = on(In::Pulse);
        let way = if edge {
            // When the network was late, two or four pulses more may have gone by.
            let pulses = if self.since < 2.0 * PULSE { 1.0 } else if self.since < 4.0 * PULSE { 3.0 } else { 5.0 };
            let rest = pulses * PULSE - self.counted;
            self.since = 0.0;
            self.counted = 0.0;
            rest
        } else {
            // Between two pulses the speed tells how far it is.
            let part = self.since.min(PULSE) - self.counted;
            self.counted += part;
            part
        };
        if edge || !self.main {
            self.pulse_t = 0.0;
        } else {
            self.pulse_t += dt;
            if self.pulse_t > 0.15 + 3.0 * PULSE / vel {
                // Nobody knows now where the parcels are.
                for i in 0..self.n {
                    self.reject(i);
                }
                self.fail(11);
            }
        }
        for p in &mut self.list[..self.n] {
            p.pos += way;
        }
        for k in 0..3 {
            let gone = if self.alone[k] && self.core.running { vel * dt } else { way };
            self.leave[k] = (self.leave[k] - gone).max(0.0);
        }
        self.scan_gap = (self.scan_gap + way).min(1e5);
        self.meter_gap = (self.meter_gap + way).min(1e5);
        if self.released > 0 {
            self.release_d += way;
        }

        self.scanner(on(In::EyeScan), way, need);
        self.address(inp);
        for k in 0..4 {
            self.eye(k, on([In::EyeBed1, In::EyeBed2, In::EyeBed3, In::EyeEnd][k]), way);
        }
        self.chutes(dt, inp, way, vel);

        // ---- the beds ----
        self.hold = false;
        for k in 0..3 {
            self.bed(k, axes[k].pos, r, vel, leave);
        }
        self.tidy();

        // ---- main belt and infeed ----
        let steered = |k: usize| (axes[k].pos - self.dir[k] as f64 * r[set::Angle]).abs() <= STEERED;
        if self.core.running && !self.ready {
            self.hold = true;
            if steered(0) && steered(1) && steered(2) {
                self.ready = true;
            }
        }
        if !self.hold || !self.core.running || self.alone.contains(&true) {
            self.wait_t = 0.0;
        } else {
            self.wait_t += dt;
            if self.wait_t > STEER_TIMEOUT {
                let late = if !steered(0) { 51 } else if !steered(1) { 52 } else { 53 };
                self.fail(late);
            }
        }
        if self.full[6] && self.core.running {
            self.hold = true;
            self.wait_t = 0.0;
            self.end_t += dt;
            if self.end_t > END_TIMEOUT {
                self.fail(64);
            }
        } else {
            self.end_t = 0.0;
        }
        self.infeed(on(In::EyeMeter), r);
        if self.core.running && self.fault != 0 {
            self.core.stop_with(self.fault);
        }

        // ---- outputs ----
        let run = self.core.running && !self.hold;
        self.main = run;
        let mut out = Bits::default();
        let feed = run && self.step != 10;
        out.set(Out::FeedBelt as u8, feed);
        out.set(Out::MeterBelt as u8, feed);
        out.set(Out::MainBelt as u8, run);
        for (o, alone) in [Out::Wheels1, Out::Wheels2, Out::Wheels3].into_iter().zip(self.alone) {
            out.set(o as u8, run || self.core.running && alone);
        }
        out.set(Out::Scan as u8, self.scan || self.list[..self.n].iter().any(|p| !p.read));
        for k in 0..7 {
            out.set(Out::LampLeft1 as u8 + k, self.full[k as usize]);
        }
        let goal = |k: usize| Goal { pos: self.dir[k] as f64 * r[set::Angle], vel: r[set::SteerVel], acc: r[set::SteerAcc] };
        (out, self.core.running.then(|| [goal(0), goal(1), goal(2)]))
    }

    fn report(&self) -> Vec<u16> {
        let infeed = if self.core.running && self.hold { 30 } else { self.step };
        let [a, b, c] = self.bed_step;
        vec![self.core.running as u16, self.core.error, infeed, a, b, c, self.sorted, self.missorted, self.unread, self.refused, self.lost, self.unknown]
    }
}

impl Auto {
    /// The first fault of a cycle stops the machine at the end of it.
    fn fail(&mut self, error: u16) {
        if self.fault == 0 {
            self.fault = error;
        }
    }

    /// Parcel `i` must go on to the end of the line, though it has an address.
    fn reject(&mut self, i: usize) {
        if !self.list[i].reject && self.list[i].dest > 0 {
            self.refused = self.refused.wrapping_add(1);
        }
        self.list[i].reject = true;
    }

    /// Room for one more parcel before the list entry `at`.
    fn insert(&mut self, at: usize, p: Parcel) {
        if self.n >= MAX {
            self.fail(12);
            return;
        }
        let mut i = self.n;
        while i > at {
            self.list[i] = self.list[i - 1];
            i -= 1;
        }
        self.list[at] = p;
        self.n += 1;
    }

    fn send(&mut self, s: Sent) {
        if self.sent_n >= MAX {
            self.fail(12);
            return;
        }
        self.sent[self.sent_n] = s;
        self.sent_n += 1;
    }

    /// Takes out what is gone; the order stays.
    fn tidy(&mut self) {
        let mut k = 0;
        for i in 0..self.n {
            if !self.list[i].gone {
                self.list[k] = self.list[i];
                k += 1;
            }
        }
        self.n = k;
        let mut k = 0;
        for i in 0..self.sent_n {
            if !self.sent[i].gone {
                self.sent[k] = self.sent[i];
                k += 1;
            }
        }
        self.sent_n = k;
    }

    // ---- scanner ----

    /// Its eye puts every parcel on the list, and measures gap and length.
    fn scanner(&mut self, seen: bool, way: f64, need: f64) {
        if seen && !self.scan {
            if self.released == 0 {
                self.fail(21);
            } else {
                self.released -= 1;
                self.release_d = 0.0;
            }
            // Too close for the wheels to turn in between: both go to the end.
            let near = self.n > 0 && self.scan_gap < need - 30.0;
            if near {
                self.reject(self.n - 1);
            }
            self.insert(self.n, Parcel { reject: near, ..Parcel::default() });
            self.scan_cover = 0.0;
            self.scan_jam = 0.0;
        }
        if seen {
            self.scan_cover += way;
            self.scan_jam += way;
            if self.scan_jam > LONG + 150.0 {
                self.fail(23);
            }
        }
        if !seen && self.scan {
            if self.n > 0 {
                self.list[self.n - 1].len = (self.scan_cover + 15.0).min(LONG);
            }
            self.scan_gap = 0.0;
        }
        self.scan = seen;
    }

    /// An answer of the scanner belongs to the first parcel that waits for one.
    fn address(&mut self, inp: Bits) {
        let on = |i: In| inp.input(i);
        let good = on(In::ReadDone) && !self.done;
        let bad = on(In::NoRead) && !self.unread_old;
        self.done = on(In::ReadDone);
        self.unread_old = on(In::NoRead);
        let code = on(In::Address1) as u16 + 2 * on(In::Address2) as u16 + 4 * on(In::Address4) as u16;
        let mut answer = good || bad;
        for i in 0..self.n {
            if self.list[i].read {
                continue;
            }
            if answer {
                answer = false;
                self.list[i].read = true;
                self.silent = 0;
                if good && code >= 1 && code <= 6 {
                    self.list[i].dest = code;
                    if self.list[i].reject {
                        self.refused = self.refused.wrapping_add(1);
                    }
                } else {
                    self.unread = self.unread.wrapping_add(1);
                }
            } else if self.list[i].pos > READ_BY {
                self.list[i].read = true;
                self.unread = self.unread.wrapping_add(1);
                self.silent += 1;
                if self.silent >= 3 {
                    self.fail(24);
                }
            }
        }
    }

    // ---- eyes on the line ----

    /// Eye `k` before a bed or at the end: is the parcel there that must be there?
    fn eye(&mut self, k: usize, seen: bool, way: f64) {
        if seen && !self.eyes[k] {
            self.cover[k] = 0.0;
            self.jam[k] = 0.0;
            self.jam_max[k] = LONG + 150.0;
            let mut found = false;
            let mut at = self.n;
            for i in 0..self.n {
                let p = self.list[i];
                if at == self.n && p.pos < EYE[k] {
                    at = i;
                }
                if !found && !p.gone && p.eye == k && (p.pos - EYE[k]).abs() <= WINDOW {
                    found = true;
                    self.jam_max[k] = p.len + 150.0;
                    if p.missed > 0 {
                        // It is there, so the eye that missed it is dead.
                        self.fail(30 + p.missed as u16);
                        if p.dest > 0 {
                            self.refused = self.refused.wrapping_add(1);
                        }
                    }
                    self.list[i].missed = 0;
                    self.list[i].pos = EYE[k];
                    self.list[i].eye = k + 1;
                    self.list[i].open = true;
                    if k == 3 {
                        self.list[i].gone = true;
                        self.end_missed = 0;
                    }
                }
            }
            if !found {
                self.unknown = self.unknown.wrapping_add(1);
                if k < 3 {
                    self.insert(at, Parcel { pos: EYE[k], len: LONG, eye: k + 1, bed: k, read: true, reject: true, open: true, ..Parcel::default() });
                }
            }
        }
        if seen {
            self.cover[k] += way;
            self.jam[k] += way;
            if self.jam[k] > self.jam_max[k] {
                self.fail(41 + k as u16);
            }
        }
        for i in 0..self.n {
            let p = self.list[i];
            if !seen && self.eyes[k] && p.open && p.eye == k + 1 {
                self.list[i].open = false;
                if p.len == 0.0 || (self.cover[k] - p.len).abs() > OTHER {
                    self.list[i].len = (self.cover[k] + 15.0).min(LONG);
                    self.reject(i);
                }
            }
            if !p.gone && p.eye == k && p.pos > EYE[k] + WINDOW {
                // Taken off, or the eye is dead: the next eyes will tell.
                self.list[i].reject = true;
                self.list[i].eye = k + 1;
                if k < 3 {
                    self.list[i].missed = k + 1;
                } else {
                    self.list[i].gone = true;
                    self.lost = self.lost.wrapping_add(1);
                    if p.missed == 0 {
                        self.end_missed += 1;
                        if self.end_missed >= 3 {
                            self.fail(34);
                        }
                    }
                }
            }
        }
        self.eyes[k] = seen;
    }

    // ---- chutes ----

    fn chutes(&mut self, dt: f64, inp: Bits, way: f64, vel: f64) {
        for c in 0..7 {
            let low = inp.get(In::FullLeft1 as u8 + c as u8);
            if low {
                self.full_t[c] += dt;
                self.clear_t[c] = 0.0;
                if self.full_t[c] > FULL_ON {
                    self.full[c] = true;
                }
            } else {
                self.full_t[c] = 0.0;
                self.clear_t[c] += dt;
                if self.clear_t[c] > FULL_OFF {
                    self.full[c] = false;
                }
            }
            let seen = inp.get(if c < 6 { In::InLeft1 as u8 + c as u8 } else { In::EyeEnd as u8 });
            let (come, passed) = (seen && !self.arrive[c], !seen && self.arrive[c]);
            self.arrive[c] = seen;
            // Every parcel slides past the eye for "full", unless that is dead.
            if low {
                self.blind[c] = 0;
            } else if come {
                self.blind[c] += 1;
                if self.blind[c] >= 3 {
                    self.fail(71 + c as u16 / 2);
                }
            }
            if c < 6 {
                let below = !low && self.low[c];
                if !seen {
                    self.stand_t[c] = 0.0;
                } else if self.main {
                    self.stand_t[c] += dt;
                    // Full up to the mouth, but the eye for that sees nothing.
                    if self.stand_t[c] > STAND + LONG / vel && !low {
                        self.fail(71 + c as u16 / 2);
                    }
                }
                let (mut found, mut first) = (false, false);
                for i in 0..self.sent_n {
                    let s = self.sent[i];
                    if s.chute != c || s.gone {
                        continue;
                    }
                    if come && !found && s.step == 0 {
                        found = true;
                        self.sent[i].step = 1;
                        if s.wrong {
                            self.missorted = self.missorted.wrapping_add(1);
                        } else {
                            self.sorted = self.sorted.wrapping_add(1);
                        }
                    } else if passed && s.step == 1 {
                        self.sent[i].step = 2;
                        self.sent[i].t = 0.0;
                    } else if below && !first && s.step == 2 {
                        first = true;
                        self.sent[i].gone = true;
                    } else if s.step == 0 {
                        self.sent[i].t += way;
                        if self.sent[i].t > TO_CHUTE {
                            self.sent[i].gone = true;
                            self.lost = self.lost.wrapping_add(1);
                            self.fail(61 + c as u16 / 2);
                        }
                    } else if s.step == 2 {
                        self.sent[i].t += dt;
                        if self.sent[i].t > SETTLED {
                            self.sent[i].gone = true;
                        }
                    }
                }
                if come && !found {
                    // Nobody sent it there.
                    self.missorted = self.missorted.wrapping_add(1);
                    self.send(Sent { chute: c, len: LONG, step: 1, ..Sent::default() });
                }
            }
            self.low[c] = low;
        }
    }

    // ---- beds ----

    /// Steers bed `k` for the next parcel as soon as the last one has left it.
    fn bed(&mut self, k: usize, angle: f64, r: &[f64], vel: f64, leave: f64) {
        let mut busy = self.leave[k] > 0.0;
        let mut next = self.n;
        for i in 0..self.n {
            let p = self.list[i];
            if p.gone {
                continue;
            }
            if p.bed == k && p.pos >= BED[k] {
                // It is on the wheels and goes where they point.
                self.list[i].bed = k + 1;
                if self.dir[k] == 0 {
                    busy = true;
                    if p.go {
                        // The one before it was too near to turn the wheels.
                        self.list[i].go = false;
                        self.reject(i);
                    }
                } else {
                    let c = 2 * k + (self.dir[k] < 0) as usize;
                    self.list[i].gone = true;
                    self.leave[k] = p.len + leave;
                    busy = true;
                    if p.missed > 0 {
                        self.lost = self.lost.wrapping_add(1);
                    } else {
                        self.send(Sent { chute: c, len: p.len, wrong: p.reject || p.dest != c as u16 + 1, ..Sent::default() });
                    }
                }
            } else if p.bed == k + 1 && p.pos - p.len < BED[k] + BED_LEN + 40.0 {
                busy = true;
            } else if p.bed == k && next == self.n {
                next = i;
            }
        }

        let mut want = 0;
        if next < self.n {
            let p = self.list[next];
            let d = p.dest as usize;
            if p.read && !p.reject && d >= 2 * k + 1 && d <= 2 * k + 2 {
                let c = d - 1;
                let mut used = p.len + 40.0;
                for s in &self.sent[..self.sent_n] {
                    if s.chute == c && !s.gone {
                        used += s.len + 40.0;
                    }
                }
                if p.go || !self.full[c] && used <= ROOM {
                    want = if d == 2 * k + 1 { 1 } else { -1 };
                    // Once its eye has seen it, the wheels stay with it.
                    self.list[next].go = p.eye == k + 1;
                } else if p.eye == k + 1 {
                    self.reject(next);
                }
            }
        }
        self.alone[k] = false;
        if !busy {
            self.dir[k] = want;
        } else if self.leave[k] > 0.0 && next < self.n && want != self.dir[k] && BED[k] - self.list[next].pos < vel * vel / (2.0 * RAMP) + vel * REACT / 2.0 {
            // The next one is too near: the belt waits until the bed is free.
            self.hold = true;
            self.alone[k] = true;
        }
        let off = (angle - self.dir[k] as f64 * r[set::Angle]).abs();
        if !busy && next < self.n && off > STEERED {
            // The belt waits when the wheels would come too late.
            let t = off / r[set::SteerVel] + r[set::SteerVel] / r[set::SteerAcc] + REACT / 2.0;
            if BED[k] - self.list[next].pos < vel * t {
                self.hold = true;
            }
        }
        self.bed_step[k] = match self.dir[k] {
            _ if !busy && off > STEERED => 10,
            0 => 40 * busy as u16,
            1 => 20 + 30 * busy as u16,
            _ => 30 + 30 * busy as u16,
        };
    }

    // ---- infeed ----

    /// The metering belt lets the next parcel go when the last one is far enough.
    fn infeed(&mut self, seen: bool, r: &[f64]) {
        if self.released > 0 && self.release_d > TO_SCAN {
            self.fail(if self.step == 20 { 20 } else { 22 });
            self.released = 0;
        }
        if self.step == 20 && !seen {
            self.meter_gap = 0.0;
            self.step = 0;
        }
        if self.core.running && !self.hold && self.step < 20 {
            if seen && self.meter_gap + START_UP >= r[set::Gap] {
                self.step = 20;
                self.released += 1;
                self.release_d = 0.0;
            } else if seen {
                self.step = 10;
            } else {
                self.step = 0;
            }
        }
    }
}
