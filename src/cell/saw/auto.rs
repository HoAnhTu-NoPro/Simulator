//! The built-in program. `codesys/FB_Saw` has the same steps.
//!
//! The front of the pipe is known from the measuring wheel, and the length eye
//! corrects it shortly before every cut. The carriage starts so that the blade is
//! exactly one length behind the front when both have the same speed. How late the
//! commands act is measured by a short trial run and by every cut after it.

use super::*;

/// Fast motion of the blade in air.
const BLADE_VEL: f64 = 600.0;
const BLADE_ACC: f64 = 6000.0;
/// Lowest point of the blade.
const CUT_TO: f64 = 190.0;
/// The blade waits this far above the pipe.
const NEAR: f64 = 8.0;
const EYE_VEL: f64 = 500.0;
const EYE_ACC: f64 = 2500.0;
/// Waits inside a cut besides the motion of the blade.
const CUT_WAITS: f64 = 0.6;
/// Way of the trial run.
const TRIAL: f64 = 20.0;
/// Weight of a pulse for the position, while the speed changes and later, and for
/// the speed of the pipe.
const FIRST_GAIN: f64 = 0.6;
const POS_GAIN: f64 = 0.15;
const VEL_GAIN: f64 = 0.012;
/// Longest wait, besides the time that the carriage needs for its stroke.
const TIMEOUT: f64 = 8.0;
/// A change of a sensor is seen half a cycle late on average, and the positions of
/// the axes are one cycle newer than the sensors.
const AGE: f64 = 1.5;

const SAW: usize = 0;
const BLADE: usize = 1;
const EYE: usize = 2;

#[derive(Clone, Default)]
pub struct Auto {
    core: Core,
    goal: [f64; 3],
    vel: [f64; 3],
    acc: [f64; 3],
    /// Stop was pressed; the cut that has begun is finished first.
    stopping: bool,
    /// Work out the plan again before the next step.
    replan: bool,

    // The plan, from the settings.
    line_vel: f64,
    line_acc: f64,
    length: f64,
    dia: f64,
    /// The blade touches the pipe here.
    contact: f64,
    feed: f64,
    /// How long the carriage runs along with the pipe.
    sync_t: f64,
    eye_x: f64,
    /// Up to here the front may be when the machine stops without a cut.
    stop_at: f64,

    // The pipe.
    primed: bool,
    pulse: bool,
    /// Way of the pipe as estimated, and at the last pulse.
    wheel: f64,
    edge: f64,
    idle: f64,
    pipe_vel: f64,
    line_t: f64,
    /// The front of the pipe is at `ahead + wheel`.
    ahead: f64,
    sure: bool,
    /// Way per pulse, found by comparing the wheel with the length eye: added to
    /// `PULSE`. Only good when the line has not stopped since the last cut.
    pitch: f64,
    tuned: bool,
    whole: bool,
    cut_x: f64,

    // The carriage.
    line: bool,
    clamp: bool,
    step: u16,
    t: f64,
    last_x: f64,
    saw_vel: f64,
    /// Delay of the commands: measured, and learnt from the cuts.
    known: bool,
    delay: f64,
    learnt: f64,
    in_time: bool,
    run_acc: f64,
    end: f64,
    cut: f64,
    through: bool,
    checked: bool,
    last_cut: f64,

    eye_step: u16,
    eye_set: f64,

    out_step: u16,
    out_t: f64,
    seen_t: f64,
    run_t: f64,
    is_good: bool,
    tilt_good: bool,
    tilt_scrap: bool,
    on_table: u16,
    /// Pieces that have reached the eye before the tilting table, up to the end.
    entered: u16,
    at_entry: bool,
    bad_row: u16,

    bundle_step: u16,
    bundle_t: f64,
    is_full: bool,
    in_bundle: u16,

    good: u16,
    scrap: u16,
    bundles: u16,
}

impl Program for Auto {
    fn step(&mut self, dt: f64, inp: Bits, axes: [Axis; 3], r: &[f64]) -> (Bits, Option<[Goal; 3]>) {
        // ---- buttons ----
        let mut buttons = inp;
        if inp.get(STOP) && self.core.running && self.must_finish() {
            self.stopping = true;
            buttons.set(STOP, false);
        } else if inp.get(START) {
            self.stopping = false;
        }
        let b = self.core.begin(buttons, &axes);
        if b.fresh {
            *self = Auto { core: self.core.clone(), good: self.good, scrap: self.scrap, bundles: self.bundles, ..Auto::default() };
        }
        if b.started {
            // Always from the beginning: blade up, clamps open, carriage back.
            if self.step == 60 && axes[BLADE].pos >= THROUGH {
                self.through = true; // it ran on a little after the stop
            }
            self.eye_set = 0.0;
            self.whole = false;
            self.stopping = false;
            self.replan = true;
            self.line = false;
            self.step = 0;
            self.t = 0.0;
            self.eye_step = 0;
            self.out_t = 0.0;
            self.run_t = 0.0;
            self.bad_row = 0;
            self.bundle_t = 0.0;
            for i in 0..3 {
                self.goal[i] = axes[i].pos;
            }
            self.vel = [r[set::ReturnVel], BLADE_VEL, EYE_VEL];
            self.acc = [r[set::ReturnAcc], BLADE_ACC, EYE_ACC];
        }

        self.measure(dt, inp, &axes, r);
        if self.core.running && self.replan {
            self.replan = false;
            self.plan(r);
        }
        if self.core.running {
            self.saw_station(dt, inp, &axes, r);
        }
        if self.core.running {
            self.eye_station(dt, inp, &axes);
        }
        if self.core.running {
            self.out_station(dt, inp, r);
            self.bundle_station(dt, inp, r);
        }
        if self.core.running && self.stopping && !self.must_finish() {
            self.core.running = false;
            self.stopping = false;
        }
        if !self.core.running && self.step == 50 {
            self.clamp = false; // too late to grip a pipe that slows down
        }

        // ---- outputs ----
        // The valves keep their state when the program stops, so that nothing falls.
        let run = self.core.running;
        let mut out = Bits::default();
        let mut put = |o: Out, v: bool| out.set(o as u8, v);
        put(Out::LineRun, run && self.line);
        put(Out::ClampClose, self.clamp);
        put(Out::SawMotor, run);
        put(Out::Rollers, run && self.rollers(inp));
        put(Out::TiltGood, self.tilt_good);
        put(Out::TiltScrap, self.tilt_scrap);
        put(Out::BundleOut, run && self.bundle_step == 10);
        (out, run.then(|| std::array::from_fn(|i| Goal { pos: self.goal[i], vel: self.vel[i], acc: self.acc[i] })))
    }

    fn report(&self) -> Vec<u16> {
        let last = (self.last_cut * 10.0).clamp(0.0, 65535.0).round() as u16;
        let delay = ((self.delay + self.learnt) * 1000.0).clamp(0.0, 1000.0).round() as u16;
        vec![self.core.running as u16, self.core.error, self.step, self.eye_step, self.out_step, self.bundle_step, self.good, self.scrap, self.in_bundle, self.bundles, last, delay]
    }
}

impl Auto {
    fn front(&self) -> f64 {
        self.ahead + self.wheel
    }

    /// A cut is on its way, or so near that the pipe could not stop before it.
    fn must_finish(&self) -> bool {
        self.step >= 40 && self.step <= 90 || self.step == 30 && self.front() > self.stop_at
    }

    /// Follows the pipe with the pulses of the wheel; also while the machine stands.
    fn measure(&mut self, dt: f64, inp: Bits, axes: &[Axis; 3], r: &[f64]) {
        let on = |i: In| inp.input(i);
        if dt > 0.0 {
            self.saw_vel += 0.3 * ((axes[SAW].pos - self.last_x) / dt - self.saw_vel);
        }
        self.last_x = axes[SAW].pos;

        // The line starts and stops with the common acceleration.
        if self.core.running && self.line {
            let more = (r[set::LineVel] - self.line_vel).clamp(-LINE_DRIFT * dt, LINE_DRIFT * dt);
            self.line_vel += more;
            self.line_t += dt;
            if self.line_t <= self.line_vel / r[set::SyncAcc] {
                self.pipe_vel += r[set::SyncAcc] * dt;
            } else {
                self.pipe_vel += more;
            }
        } else {
            self.line_vel = r[set::LineVel];
            self.line_t = 0.0;
            self.pipe_vel = (self.pipe_vel - r[set::SyncAcc] * dt).max(0.0);
        }
        self.wheel += self.pipe_vel * dt;
        self.idle += dt;
        if !self.primed {
            self.primed = true;
            self.pulse = on(In::WheelPulse);
        }
        if on(In::WheelPulse) != self.pulse {
            self.pulse = on(In::WheelPulse);
            self.edge += PULSE + self.pitch;
            let miss = self.edge + AGE * self.pipe_vel * dt - self.wheel;
            self.wheel += if self.line_t < self.line_vel / r[set::SyncAcc] + 0.3 { FIRST_GAIN } else { POS_GAIN } * miss;
            self.pipe_vel = (self.pipe_vel + VEL_GAIN * miss / self.idle.max(0.001)).clamp(0.0, 1000.0);
            self.idle = 0.0;
        } else {
            self.wheel = self.wheel.min(self.edge + PULSE + self.pitch + self.pipe_vel * dt);
        }
        if !on(In::PipeAtSaw) {
            self.ahead = SAW_EYE - self.wheel;
            self.sure = true;
        }
    }

    /// Checks whether the saw can keep up, and works out where the eye stands.
    fn plan(&mut self, r: &[f64]) {
        if self.step < 30 {
            self.dia = r[set::PipeDia]; // the same pipe until the next start
        }
        self.line_acc = r[set::SyncAcc];
        self.length = r[set::Length] + r[set::Trim];
        self.feed = r[set::CutFeed];
        self.contact = BLADE_GAP - self.dia;
        let way = CUT_TO - self.contact + NEAR;
        self.sync_t = CUT_WAITS + way / self.feed + self.feed / BLADE_ACC + way / BLADE_VEL + BLADE_VEL / BLADE_ACC;
        let ramp = self.line_vel * self.line_vel / (2.0 * self.line_acc);
        self.eye_x = 0.975 * self.length - 1.4 * ramp - 0.15 * self.line_vel - 10.0;
        self.stop_at = self.length - 3.3 * ramp - 0.7 * self.line_vel;
        // With room for a line that is 10 % too fast.
        let fast = 1.1 * self.line_vel;
        let need = 2.2 * fast * fast / (2.0 * self.line_acc) + fast * self.sync_t;
        let back = need / r[set::ReturnVel] + r[set::ReturnVel] / r[set::ReturnAcc];
        let period = self.length / fast;
        if need > STROKE - 10.0 {
            self.core.stop_with(10);
        } else if self.eye_x < need + NOSE + 20.0 {
            self.core.stop_with(11);
        } else if 2.0 * fast / self.line_acc + self.sync_t + back + 0.4 > period {
            self.core.stop_with(12);
        } else if r[set::TableVel] < 1.25 * fast || (TILT[1] - TILT_EYE) / r[set::TableVel] + 0.7 > period {
            self.core.stop_with(13);
        }
        // The carriage is in its waiting place, so the eye may move.
        if self.step >= 20 && (self.eye_x - self.eye_set).abs() > 0.5 {
            self.eye_set = self.eye_x;
            self.goal[EYE] = (self.eye_set - EYE_ZERO).clamp(0.0, 1000.0);
            self.eye_step = 0;
        }
    }

    // ---- saw ----

    fn saw_to(&mut self, step: u16) {
        self.step = step;
        self.t = 0.0;
    }

    fn blade_to(&mut self, pos: f64, vel: f64) {
        self.goal[BLADE] = pos;
        self.vel[BLADE] = vel;
    }

    fn return_to(&mut self, pos: f64, r: &[f64]) {
        self.goal[SAW] = pos;
        self.vel[SAW] = r[set::ReturnVel];
        self.acc[SAW] = r[set::ReturnAcc];
    }

    fn saw_station(&mut self, dt: f64, inp: Bits, axes: &[Axis; 3], r: &[f64]) {
        let on = |i: In| inp.input(i);
        self.t += dt;
        let there = |s: &Auto, i: usize| s.core.arrived(axes, i, s.goal[i]);
        if !on(In::SawMotorOk) {
            self.core.stop_with(43);
        } else if self.step >= 30 && self.line_t > self.line_vel / self.line_acc + 1.0 {
            if self.idle > 0.3 + 3.0 * PULSE / self.line_vel {
                self.sure = false; // the pipe ran on without being measured
                self.core.stop_with(33);
            } else if (self.pipe_vel - self.line_vel).abs() > 0.15 * self.line_vel {
                self.core.stop_with(32);
            }
        }
        if self.step >= 50 && self.step <= 80 && axes[SAW].pos > self.end - 1.15 * self.pipe_vel * self.pipe_vel / (2.0 * self.run_acc) - 0.08 * self.pipe_vel {
            self.core.stop_with(21);
        }
        match self.step {
            0 => {
                self.blade_to(0.0, BLADE_VEL);
                if there(self, BLADE) {
                    if !on(In::BladeWhole) {
                        self.core.stop_with(40);
                    } else {
                        self.clamp = false;
                        if on(In::ClampOpen) {
                            if self.through {
                                self.cut_done(r);
                                self.whole = false;
                            }
                            self.return_to(0.0, r);
                            self.saw_to(10);
                        } else if self.t > 3.0 {
                            self.core.stop_with(25);
                        }
                    }
                }
            }
            10 => {
                if there(self, SAW) {
                    if self.known {
                        self.saw_to(20);
                    } else {
                        self.goal[SAW] = TRIAL;
                        self.saw_to(11);
                    }
                }
            }
            11 => {
                if there(self, SAW) {
                    self.goal[SAW] = 0.0;
                    self.delay = 0.0;
                    self.saw_to(12);
                }
            }
            12 => {
                if !self.known {
                    if axes[SAW].moving {
                        self.known = true;
                    } else {
                        self.delay = (self.delay + dt).min(0.1);
                    }
                } else if there(self, SAW) {
                    self.saw_to(20);
                }
            }
            20 => {
                self.replan = true;
                self.blade_to(self.contact - NEAR, BLADE_VEL);
                if !on(In::PipeLeft) {
                    self.core.stop_with(34);
                } else if self.front() > TILT[0] - 100.0 {
                    self.core.stop_with(35);
                } else if on(In::SawAtSpeed) && there(self, BLADE) && there(self, EYE) && self.eye_set == self.eye_x {
                    self.line = true;
                    self.saw_to(30);
                } else if self.t > 5.0 && !on(In::SawAtSpeed) {
                    self.core.stop_with(41);
                }
            }
            30 => {
                self.t = 0.0;
                let v = self.pipe_vel;
                let ramp = v * v / (2.0 * self.line_acc);
                let late = if r[set::DelayComp] > 0.5 { self.delay + self.learnt } else { 0.0 };
                // How far the pipe still runs until the carriage has to start.
                let rest = self.length - (self.front() + v * late + ramp - axes[SAW].pos);
                if !on(In::SawAtSpeed) {
                    self.core.stop_with(41);
                } else if !on(In::PipeLeft) {
                    self.core.stop_with(34);
                } else if self.line_t > self.line_vel / self.line_acc + 0.25 && rest <= v * dt {
                    if self.eye_step != 30 {
                        if self.eye_step == 20 || rest < -100.0 {
                            self.core.stop_with(30);
                        } else if self.eye_step == 10 {
                            self.core.stop_with(31);
                        }
                    } else if self.on_table >= 3 {
                        self.core.stop_with(52);
                    } else if there(self, BLADE) && on(In::ClampOpen) {
                        // The rest is less than one cycle; a softer start makes up for it.
                        let start = (ramp + rest).max(0.9 * ramp).max(0.01);
                        self.run_acc = v * v / (2.0 * start);
                        self.end = (axes[SAW].pos + 2.0 * start + v * self.sync_t).min(STROKE);
                        self.goal[SAW] = self.end;
                        self.vel[SAW] = v;
                        self.acc[SAW] = self.run_acc;
                        self.in_time = rest > -0.1 * ramp;
                        self.through = false;
                        self.saw_to(40);
                    } else if rest < -100.0 {
                        self.core.stop_with(23);
                    }
                }
            }
            40 => {
                let ready = self.delay + self.pipe_vel / self.run_acc + 0.03;
                if self.t >= ready {
                    if (self.saw_vel - self.pipe_vel).abs() < (0.04 * self.pipe_vel).max(8.0) {
                        self.clamp = true;
                        self.saw_to(50);
                    } else if self.t > ready + 0.25 {
                        self.core.stop_with(20);
                    }
                }
            }
            50 => {
                if on(In::ClampClosed) {
                    self.cut = self.front() - axes[SAW].pos;
                    self.blade_to(CUT_TO, self.feed);
                    self.saw_to(60);
                } else if self.t > 0.4 {
                    self.core.stop_with(24);
                }
            }
            60 => {
                if axes[BLADE].pos >= THROUGH {
                    self.through = true;
                }
                if there(self, BLADE) {
                    self.blade_to(0.0, BLADE_VEL);
                    self.saw_to(70);
                } else if !on(In::SawAtSpeed) {
                    self.core.stop_with(42);
                }
            }
            70 => {
                if axes[BLADE].pos < self.contact - 3.0 {
                    self.clamp = false;
                    self.saw_to(80);
                }
            }
            80 => {
                if on(In::ClampOpen) {
                    self.checked = false;
                    self.saw_to(90);
                } else if self.t > 0.4 {
                    self.core.stop_with(25);
                }
            }
            90 => {
                if !self.checked && there(self, BLADE) {
                    if on(In::BladeWhole) {
                        self.checked = true;
                        self.cut_done(r);
                        self.blade_to(self.contact - NEAR, BLADE_VEL);
                    } else {
                        self.through = false;
                        self.core.stop_with(40);
                    }
                }
                if self.checked && there(self, SAW) {
                    self.return_to(0.0, r);
                    self.saw_to(100);
                }
            }
            _ => {
                if there(self, SAW) {
                    self.replan = true;
                    self.saw_to(30);
                }
            }
        }
        if self.t > TIMEOUT + self.sync_t + STROKE / r[set::ReturnVel] + r[set::ReturnVel] / r[set::ReturnAcc] {
            self.core.stop_with(22);
        }
    }

    /// The pipe is in two: the piece rolls away, and the front is at the blade.
    fn cut_done(&mut self, r: &[f64]) {
        self.through = false;
        self.last_cut = self.cut;
        self.ahead -= self.cut + KERF;
        self.cut_x = self.front();
        self.whole = true;
        self.eye_step = 10;
        self.on_table += 1;
        if self.in_time && r[set::DelayComp] > 0.5 {
            self.learnt = (self.learnt + 0.2 * (self.cut - self.length) / self.pipe_vel.max(50.0)).clamp(-0.03, 0.03);
        }
        self.in_time = false;
    }

    // ---- length eye ----

    fn eye_station(&mut self, dt: f64, inp: Bits, axes: &[Axis; 3]) {
        let seen = inp.input(In::LengthEye);
        // The wheel may be wrong by this much.
        let window = if self.tuned { 10.0 + 0.005 * self.length } else { 15.0 + 0.03 * self.length };
        match self.eye_step {
            0 => {
                if self.step >= 20 && self.eye_set == self.eye_x && self.core.arrived(axes, EYE, self.goal[EYE]) {
                    // A front that is past the eye already is known from the wheel only.
                    self.eye_step = if self.sure && (self.front() > self.eye_x || seen && self.front() > self.eye_x - window) { 30 } else { 10 };
                }
            }
            10 => {
                // The piece before has to leave the eye.
                if !seen {
                    self.eye_step = 20;
                } else if !self.sure {
                    // A pipe of unknown length lies there: cut it as soon as possible.
                    self.ahead = self.length.max(self.front()) - self.wheel;
                    self.sure = true;
                    self.eye_step = 30;
                } else if self.front() > self.eye_x - window {
                    self.core.stop_with(31);
                }
            }
            20 => {
                if seen {
                    if self.sure && self.front() < self.eye_x - window {
                        self.core.stop_with(31);
                    } else {
                        let miss = self.eye_x + AGE * self.pipe_vel * dt - self.front();
                        let mut weight = 1.0;
                        if self.whole {
                            let share = miss / (self.eye_x - self.cut_x).max(100.0);
                            if !self.tuned {
                                self.pitch = (0.8 * PULSE * share).clamp(-0.4, 0.4);
                                self.tuned = true;
                            } else if miss.abs() < 3.0 {
                                self.pitch = (self.pitch + 0.3 * PULSE * share).clamp(-0.4, 0.4);
                                weight = 0.5; // the wheel is as good as the eye now
                            }
                        }
                        self.ahead += weight * miss;
                        self.sure = true;
                        self.eye_step = 30;
                    }
                }
            }
            _ => {}
        }
    }

    // ---- outfeed ----

    /// The next piece waits before the tilting table until the last one is off.
    fn rollers(&self, inp: Bits) -> bool {
        !(inp.input(In::TiltEntry) && (inp.input(In::PieceAtEnd) || self.entered >= 2 || self.out_step >= 20))
    }

    fn out_to(&mut self, step: u16) {
        self.out_step = step;
        self.out_t = 0.0;
    }

    fn out_station(&mut self, dt: f64, inp: Bits, r: &[f64]) {
        let on = |i: In| inp.input(i);
        self.out_t += dt;
        if on(In::TiltEntry) && !self.at_entry {
            self.entered += 1;
        }
        self.at_entry = on(In::TiltEntry);
        match self.out_step {
            0 => {
                self.out_t = 0.0;
                if on(In::PieceAtEnd) {
                    self.seen_t += dt;
                    self.run_t = 0.0;
                } else {
                    self.seen_t = 0.0;
                    if self.on_table > 0 {
                        self.run_t += dt;
                    }
                }
                if self.seen_t >= 0.3 {
                    self.seen_t = 0.0;
                    self.is_good = on(In::LengthOk);
                    self.out_to(10);
                } else if self.run_t > (TILT[1] - self.length) / r[set::TableVel] + 1.5 {
                    self.core.stop_with(50);
                }
            }
            10 => {
                let room = !self.is_good || self.bundle_step == 0 && self.in_bundle as f64 + 0.5 < r[set::BundleSize];
                // The next piece may wait before the table; the rollers stand then.
                if room && (!on(In::TiltEntry) || self.out_t >= 0.5) && on(In::TiltHome) && self.front() < TILT[0] - 50.0 {
                    self.tilt_good = self.is_good;
                    self.tilt_scrap = !self.is_good;
                    self.out_to(20);
                }
            }
            20 => {
                if !on(In::TiltDown) || on(In::PieceAtEnd) {
                    self.seen_t = 0.0;
                } else {
                    self.seen_t += dt;
                }
                if self.seen_t >= 0.15 {
                    self.seen_t = 0.0;
                    self.tilt_good = false;
                    self.tilt_scrap = false;
                    if self.is_good {
                        self.good = self.good.wrapping_add(1);
                        self.in_bundle += 1;
                        self.bad_row = 0;
                    } else {
                        self.scrap = self.scrap.wrapping_add(1);
                        self.bad_row += 1;
                    }
                    self.on_table = self.on_table.saturating_sub(1);
                    self.entered = self.entered.saturating_sub(1);
                    self.out_to(30);
                }
            }
            _ => {
                if on(In::TiltHome) {
                    self.out_to(0);
                    if self.bad_row >= 3 {
                        self.core.stop_with(53);
                    }
                }
            }
        }
        if self.out_t > TIMEOUT {
            self.core.stop_with(51);
        }
    }

    // ---- bundle ----

    fn bundle_station(&mut self, dt: f64, inp: Bits, r: &[f64]) {
        let empty = inp.input(In::BinEmpty);
        self.bundle_t += dt;
        match self.bundle_step {
            0 => {
                let full = self.in_bundle as f64 + 0.5 >= r[set::BundleSize];
                // Pieces that nobody has counted go out first.
                if !full && (self.in_bundle > 0 || empty) {
                    self.bundle_t = 0.0;
                } else if self.bundle_t >= 0.8 && self.out_step != 20 {
                    self.is_full = full;
                    self.bundle_step = 10;
                    self.bundle_t = 0.0;
                }
            }
            _ => {
                if empty {
                    if self.is_full {
                        self.bundles = self.bundles.wrapping_add(1);
                    }
                    self.in_bundle = 0;
                    self.bundle_step = 0;
                    self.bundle_t = 0.0;
                } else if self.bundle_t > TIMEOUT {
                    self.core.stop_with(60);
                }
            }
        }
    }
}
