//! The built-in program. `codesys/FB_Wrapper` has the same steps.
//!
//! Three stations: the infeed gets a pallet ready, the table wraps it, and the
//! outfeed takes it to the forklift. It knows nothing but its sensors: the height of
//! the load comes from the press, and the eye on the carriage must agree with it.

use super::*;

/// Longest wait for rollers, cylinders and axes that stand still.
const TIMEOUT: f64 = 10.0;
const SETTLE: f64 = 0.4;
/// Longest wait for a pallet to stand well on the table once it was seen.
const SEAT: f64 = 1.5;
/// Longest wait for a cylinder or the hot wire.
const ACT: f64 = 5.0;
/// The last home position; the first is 0.
const FAR: f64 = 55.0 * 360.0;
/// Speeds of the table on its way home: without a load, and with one that nothing holds.
const HOME_VEL: f64 = 60.0;
const HOME_SLOW: f64 = 15.0;
const HOME_ACC: f64 = 60.0;
const CARRIAGE_ACC: f64 = 1000.0;
/// The switch of the plate closes after this way, and the plate goes on by this much.
const TOUCH: f64 = 5.0;
const SQUEEZE: f64 = 10.0;
/// The plate goes at most this much deeper than where the load must be.
const SPARE: f64 = 30.0;
/// Press and top eye may differ by this much.
const TOP_ERROR: f64 = 40.0;
/// The clamp lets go of the film after so many turns.
const HELD: f64 = 1.25;
/// Turns until the clamp must have opened.
const HELD_MAX: f64 = 2.5;
/// Turns above the plan, for ramps and for a new start.
const RESERVE: f64 = 5.0;
/// This many bad pallets one after the other stop the machine.
const BAD_ROW: u16 = 3;
const CARRIAGE_END: f64 = 1800.0;

#[derive(Clone, Default)]
pub struct Auto {
    core: Core,
    goal: [f64; 3],
    vel: [f64; 3],
    acc: [f64; 3],
    /// Valves; they keep their state when the program stops.
    clamp_open: bool,
    cutter: bool,
    wiper: bool,

    feed: u16,
    feed_t: f64,

    step: u16,
    t: f64,
    /// How long the carriage has stood in a step that moves it.
    idle_t: f64,
    /// 1 or -1: the way that the table turns for this pallet.
    way: f64,
    /// Angles where this pallet, this step and this motion of the table began.
    first: f64,
    begin: f64,
    ramp: f64,
    height: f64,
    foot: f64,
    top: f64,
    /// Where the carriage waits until the table has its speed.
    rest: f64,
    /// The eye has found the top, the table has its last goal, the pallet reached the outfeed.
    found: bool,
    last: bool,
    left: bool,
    /// Where to go on after the film was threaded again.
    next: u16,
    again: f64,

    out: u16,
    out_t: f64,
    row: u16,

    good: u16,
    bad: u16,
    breaks: u16,
    turns: u16,
}

impl Program for Auto {
    fn step(&mut self, dt: f64, inp: Bits, axes: [Axis; 3], r: &[f64]) -> (Bits, Option<[Goal; 3]>) {
        let on = |i: In| inp.input(i);
        let b = self.core.begin(inp, &axes);
        if b.fresh {
            *self = Auto { core: self.core.clone(), good: self.good, bad: self.bad, breaks: self.breaks, ..Auto::default() };
        }
        if !inp.get(MACHINE_OK) {
            // The clamp keeps the film that somebody threads after a crash.
            (self.clamp_open, self.cutter, self.wiper) = (false, false, false);
        }
        if b.first {
            self.goal = axes.map(|a| a.pos);
            self.vel = [HOME_SLOW, r[set::CarriageVel], r[set::PressVel]];
            self.acc = [HOME_ACC, CARRIAGE_ACC, r[set::PressAcc]];
        }
        let speed = r[set::Rpm] * 6.0;
        let ramp = speed * speed / (2.0 * r[set::TableAcc]);
        if b.started {
            (self.feed_t, self.t, self.idle_t, self.out_t) = (0.0, 0.0, 0.0, 0.0);
            self.ramp = axes[TABLE].pos;
            self.rest = axes[CARRIAGE].pos;
            match self.step {
                // The clamp gets its time to open once more.
                50 if (axes[TABLE].pos - self.begin) * self.way > HELD * 360.0 => self.begin = axes[TABLE].pos - self.way * HELD * 360.0,
                // The table may still run out.
                55 => self.goal[TABLE] = (axes[TABLE].pos + if axes[TABLE].moving { self.way * ramp } else { 0.0 }).clamp(0.0, FAR),
                // A pallet that stopped on its way: where is it now? It cannot fill
                // both gaps, so then the eyes are dead and nothing changes.
                20 | 22 => {
                    if on(In::GapInFree) && !on(In::GapOutFree) {
                        self.step = 150;
                    } else if on(In::GapOutFree) && !on(In::GapInFree) && on(In::PalletWait) {
                        self.step = 20;
                        self.feed = 30;
                    }
                }
                160 => {
                    if on(In::GapOutFree) && !on(In::PalletOn) {
                        if on(In::GapInFree) {
                            self.step = 10;
                        } else {
                            self.step = 20;
                            self.feed = 30;
                        }
                    } else {
                        self.out = 10;
                    }
                }
                _ => {}
            }
        }

        // The first error of this cycle.
        let mut fail = 0;
        if self.core.running {
            self.infeed(dt, inp, &mut fail);
            self.wrap(dt, inp, &axes, r, speed, ramp, &mut fail);
            self.outfeed(dt, inp, &mut fail);
            if fail != 0 {
                self.core.stop_with(fail);
            }
        }

        // ---- outputs ----
        let run = self.core.running;
        let home = on(In::TableHome);
        let wraps = self.step == 2 || (50..=100).contains(&self.step);
        let mut out = Bits::default();
        out.set(Out::InfeedRun as u8, run && (self.feed == 0 && !on(In::PalletWait) || self.feed == 30));
        out.set(Out::TableRun as u8, run && home && (self.step == 20 || self.step == 160));
        out.set(Out::OutfeedRun as u8, run && self.out == 10);
        out.set(Out::ClampOpen as u8, self.clamp_open);
        out.set(Out::WireHeat as u8, run && self.step == 120);
        out.set(Out::Cutter as u8, self.cutter);
        out.set(Out::Wiper as u8, self.wiper);
        // The film has to follow until the table stands, also after a stop.
        out.set(Out::FilmFeed as u8, wraps && (run || axes[TABLE].moving));
        let goal = |i: usize| Goal { pos: self.goal[i], vel: self.vel[i], acc: self.acc[i] };
        (out, run.then(|| [goal(TABLE), goal(CARRIAGE), goal(PRESS)]))
    }

    fn report(&self) -> Vec<u16> {
        let h = self.height.round() as u16;
        vec![self.core.running as u16, self.core.error, self.feed, self.step, self.out, self.good, self.bad, self.breaks, self.turns, h]
    }
}

fn first(fail: &mut u16, error: u16) {
    if *fail == 0 {
        *fail = error;
    }
}

impl Auto {
    /// Brings the next pallet to the end of the infeed and looks at its load.
    fn infeed(&mut self, dt: f64, inp: Bits, fail: &mut u16) {
        let on = |i: In| inp.input(i);
        self.feed_t += dt;
        match self.feed {
            0 => {
                if on(In::PalletWait) {
                    self.feed = 10;
                    self.feed_t = 0.0;
                } else if !on(In::GapInFree) && self.step >= 10 && self.step != 20 {
                    first(fail, 13);
                }
            }
            10 => {
                if self.feed_t >= SETTLE {
                    if on(In::TooHigh) {
                        first(fail, 11);
                    } else if on(In::Shifted) {
                        first(fail, 12);
                    } else {
                        self.feed = 20;
                    }
                }
            }
            20 => {
                if !on(In::PalletWait) {
                    self.feed = 0;
                }
            }
            _ => {
                // The rollers of the table pull it on.
                if !on(In::PalletWait) {
                    self.feed = 0;
                }
            }
        }
    }

    fn to(&mut self, step: u16) {
        self.step = step;
        self.t = 0.0;
        self.idle_t = 0.0;
    }

    /// The station of the table.
    #[allow(clippy::too_many_arguments)]
    fn wrap(&mut self, dt: f64, inp: Bits, axes: &[Axis; 3], r: &[f64], speed: f64, ramp: f64, fail: &mut u16) {
        let on = |i: In| inp.input(i);
        let pos = axes.map(|a| a.pos);
        self.t += dt;
        if axes.iter().any(|a| a.moving) {
            self.t = 0.0;
        }
        let pitch = FILM * (1.0 - r[set::Overlap] / 100.0);
        let climb = pitch * r[set::Rpm] / 60.0;

        // ---- the film while it is being wound ----
        if (50..=100).contains(&self.step) {
            self.vel[TABLE] = speed;
            self.acc[TABLE] = r[set::TableAcc];
            self.turns = ((pos[TABLE] - self.first).abs() / 360.0).round() as u16;
            let eye = pos[CARRIAGE] + EYE_UP;
            if on(In::LoadTop) && eye > self.height + TOP_ERROR || !on(In::LoadTop) && eye < self.height - TOP_ERROR {
                first(fail, 44);
            }
            if !on(In::FilmOk) {
                let clamped = self.step == 50 || self.step < 60 && self.next == 50;
                first(fail, if on(In::FilmLow) { 42 } else if clamped { 41 } else { 40 });
                if self.step != 55 {
                    // Go on a little before the place where it broke.
                    if clamped {
                        self.clamp_open = false;
                    } else {
                        self.breaks = self.breaks.wrapping_add(1);
                    }
                    if self.step != 56 {
                        self.next = self.step;
                        self.again = match self.step {
                            70 => (pos[CARRIAGE] - pitch).max(self.foot),
                            80 => self.top,
                            90 => (pos[CARRIAGE] + pitch).min(self.top),
                            _ => self.foot,
                        };
                    }
                    self.goal[CARRIAGE] = self.again;
                    self.to(55);
                }
            } else if self.step != 55 && !self.last && self.core.arrived(axes, TABLE, if self.way > 0.0 { FAR } else { 0.0 }) {
                first(fail, 43);
            }
        }
        // Turns since this step began, and whether the table has its speed since the
        // last start.
        let turned = (pos[TABLE] - self.begin) * self.way / 360.0;
        let steady = (pos[TABLE] - self.ramp) * self.way >= ramp;
        let there = [0, 1, 2].map(|i| self.core.arrived(axes, i, self.goal[i]));
        let mut limit = 45;

        if *fail == 0 {
            match self.step {
                // ---- to the start ----
                0 => {
                    (self.clamp_open, self.cutter, self.wiper) = (false, false, false);
                    limit = 52;
                    if !(on(In::GapInFree) && on(In::GapOutFree) || on(In::TableHome)) {
                        first(fail, 21);
                    } else if on(In::CutHome) && on(In::WipeHome) {
                        self.goal[TABLE] = ((pos[TABLE] / 360.0).round() * 360.0).clamp(0.0, FAR);
                        self.vel[TABLE] = if on(In::PalletOn) { HOME_SLOW } else { HOME_VEL };
                        self.acc[TABLE] = HOME_ACC;
                        self.to(2);
                    }
                }
                2 => {
                    limit = 23;
                    if there[TABLE] {
                        self.goal[PRESS] = 0.0;
                        self.vel[PRESS] = r[set::PressVel];
                        self.acc[PRESS] = r[set::PressAcc];
                        self.goal[CARRIAGE] = r[set::Foot];
                        self.vel[CARRIAGE] = r[set::CarriageVel];
                        self.acc[CARRIAGE] = CARRIAGE_ACC;
                        self.to(4);
                    }
                }
                4 => {
                    limit = 23;
                    if there[PRESS] && there[CARRIAGE] {
                        // A pallet may be here from before.
                        if !on(In::GapOutFree) && !on(In::GapInFree) {
                            first(fail, 21);
                        } else if !on(In::GapOutFree) {
                            self.to(150);
                        } else if !on(In::GapInFree) {
                            self.feed = 30;
                            self.to(20);
                        } else if on(In::PalletOn) {
                            self.to(22);
                        } else {
                            self.to(10);
                        }
                    }
                }

                // ---- get a pallet ----
                10 => {
                    limit = 21;
                    if !on(In::FilmOk) {
                        first(fail, 41);
                    } else if on(In::FilmLow) {
                        first(fail, 42);
                    } else if !on(In::TableHome) {
                        first(fail, 22);
                    } else if !on(In::PalletOn) && on(In::GapOutFree) {
                        self.t = 0.0;
                        if self.feed == 20 && on(In::ClampShut) {
                            self.feed = 30;
                            self.to(20);
                        }
                    }
                }
                20 => {
                    limit = 20;
                    if !on(In::TableHome) {
                        first(fail, 22);
                    } else if on(In::PalletOn) {
                        self.to(22);
                    } else if !on(In::GapOutFree) {
                        first(fail, 21); // it ran past the eye
                    }
                }
                22 => {
                    if self.t >= SETTLE && on(In::PalletOn) && on(In::GapInFree) && on(In::GapOutFree) {
                        self.goal[PRESS] = SPEC.axes[PRESS].stroke;
                        self.vel[PRESS] = r[set::PressVel];
                        self.acc[PRESS] = r[set::PressAcc];
                        self.to(30);
                    } else if self.t > SEAT {
                        first(fail, 21);
                    }
                }

                // ---- the press finds the load ----
                30 => {
                    limit = 30;
                    if on(In::PressNear) {
                        self.goal[PRESS] = (pos[PRESS] + NEAR + SPARE).min(SPEC.axes[PRESS].stroke);
                        self.vel[PRESS] = r[set::PressSlow];
                        self.to(32);
                    } else if on(In::PressOn) {
                        first(fail, 31);
                    } else if there[PRESS] {
                        first(fail, 30);
                    }
                }
                32 => {
                    limit = 30;
                    if on(In::PressOn) {
                        self.height = PRESS_TOP - pos[PRESS] + TOUCH;
                        self.goal[PRESS] = pos[PRESS] + SQUEEZE;
                        self.to(34);
                    } else if there[PRESS] {
                        first(fail, 30);
                    }
                }
                34 => {
                    limit = 30;
                    if there[PRESS] && on(In::PressOn) {
                        self.to(40);
                    }
                }

                // ---- plan ----
                40 => {
                    limit = 23;
                    self.foot = r[set::Foot];
                    self.goal[CARRIAGE] = self.foot;
                    self.vel[CARRIAGE] = r[set::CarriageVel];
                    if there[CARRIAGE] {
                        // To the side with more room, so that the table never runs out.
                        self.way = if pos[TABLE] < FAR / 2.0 { 1.0 } else { -1.0 };
                        let room = if self.way > 0.0 { FAR - pos[TABLE] } else { pos[TABLE] };
                        let rise = (self.height - FILM + r[set::Over] - self.foot).max(0.0);
                        let turns = r[set::FootWraps] + r[set::TopWraps] + 2.0 * rise / pitch + ramp / 180.0 + RESERVE;
                        if !on(In::FilmOk) {
                            first(fail, 41);
                        } else if turns * 360.0 > room {
                            first(fail, 43);
                        } else if !on(In::ClampShut) {
                            first(fail, 50);
                        } else {
                            (self.found, self.last) = (false, false);
                            self.goal[TABLE] = if self.way > 0.0 { FAR } else { 0.0 };
                            self.vel[TABLE] = speed;
                            self.acc[TABLE] = r[set::TableAcc];
                            (self.first, self.begin, self.ramp) = (pos[TABLE], pos[TABLE], pos[TABLE]);
                            self.to(50);
                        }
                    }
                }

                // ---- wrap ----
                50 => {
                    self.clamp_open = turned >= HELD;
                    if turned >= HELD && on(In::ClampOpened) {
                        self.to(60);
                    } else if turned > HELD_MAX {
                        first(fail, 50);
                    }
                }
                55 => {
                    limit = 23;
                    self.goal[CARRIAGE] = self.again;
                    self.vel[CARRIAGE] = r[set::CarriageVel];
                    self.last = false;
                    if there[TABLE] && there[CARRIAGE] {
                        self.goal[TABLE] = if self.way > 0.0 { FAR } else { 0.0 };
                        (self.begin, self.ramp) = (pos[TABLE], pos[TABLE]);
                        self.to(56);
                    }
                }
                56 => {
                    if turned >= 1.0 {
                        self.begin = pos[TABLE];
                        self.rest = pos[CARRIAGE];
                        self.to(self.next);
                    }
                }
                60 => {
                    if turned >= r[set::FootWraps] && steady {
                        self.top = (self.height - FILM + r[set::Over]).clamp(self.foot, CARRIAGE_END);
                        self.rest = pos[CARRIAGE];
                        self.to(70);
                    }
                }
                70 => {
                    self.vel[CARRIAGE] = climb;
                    if !self.found && !on(In::LoadTop) {
                        self.found = true;
                        self.top = (pos[CARRIAGE] + EYE_UP - FILM + r[set::Over]).clamp(self.foot, CARRIAGE_END);
                    }
                    // Until the eye has seen the top, the carriage may go a little higher.
                    let to = if self.found { self.top } else { (self.top + 2.0 * TOP_ERROR).min(CARRIAGE_END) };
                    self.goal[CARRIAGE] = if steady { to } else { self.rest };
                    self.idle_t = if steady && !axes[CARRIAGE].moving { self.idle_t + dt } else { 0.0 };
                    if steady && self.found && self.core.arrived(axes, CARRIAGE, self.top) {
                        self.begin = pos[TABLE];
                        self.to(80);
                    }
                }
                80 => {
                    if turned >= r[set::TopWraps] {
                        self.rest = pos[CARRIAGE];
                        self.to(90);
                    }
                }
                90 => {
                    self.vel[CARRIAGE] = climb;
                    self.goal[CARRIAGE] = if steady { self.foot } else { self.rest };
                    self.idle_t = if steady && !axes[CARRIAGE].moving { self.idle_t + dt } else { 0.0 };
                    if steady && self.core.arrived(axes, CARRIAGE, self.foot) {
                        self.begin = pos[TABLE];
                        self.to(100);
                    }
                }
                100 => {
                    if !self.last {
                        if turned >= 1.0 {
                            // The next home position that the table can still stop at.
                            let stop = pos[TABLE] + self.way * (ramp + speed * 0.1);
                            self.goal[TABLE] = ((stop / 360.0 + 0.5 * self.way).round() * 360.0).clamp(0.0, FAR);
                            self.last = true;
                        }
                    } else if there[TABLE] {
                        if on(In::TableHome) {
                            self.to(110);
                        } else {
                            first(fail, 22);
                        }
                    }
                }

                // ---- clamp, cut, wipe ----
                110 => {
                    limit = 50;
                    self.clamp_open = false;
                    if on(In::ClampShut) && self.t >= SETTLE {
                        self.to(120);
                    }
                }
                120 => {
                    limit = if self.cutter { 52 } else { 51 };
                    if on(In::WireHot) && !self.cutter {
                        self.cutter = true;
                        self.t = 0.0;
                    }
                    if on(In::WireHot) && on(In::CutOut) && self.t >= SETTLE {
                        self.cutter = false;
                        self.wiper = true;
                        self.to(130);
                    }
                }
                130 => {
                    limit = 52;
                    if on(In::WipeOut) && self.t >= SETTLE {
                        self.wiper = false;
                        self.to(135);
                    }
                }
                135 => {
                    limit = 52;
                    if on(In::CutHome) && on(In::WipeHome) {
                        self.goal[PRESS] = 0.0;
                        self.vel[PRESS] = r[set::PressVel];
                        self.acc[PRESS] = r[set::PressAcc];
                        self.to(140);
                    }
                }
                140 => {
                    limit = 23;
                    if there[PRESS] {
                        self.to(150);
                    }
                }

                // ---- out ----
                150 => {
                    self.t = 0.0;
                    if !on(In::TableHome) {
                        first(fail, 22);
                    } else if self.out == 0 && on(In::OutFree) {
                        self.out = 10;
                        self.out_t = 0.0;
                        self.left = false;
                        self.to(160);
                    }
                }
                _ => {
                    limit = 60;
                    if !on(In::GapOutFree) {
                        self.left = true;
                    }
                    if !on(In::TableHome) {
                        first(fail, 22);
                    } else if self.left && on(In::GapOutFree) && !on(In::PalletOn) {
                        self.to(10);
                    }
                }
            }
        }
        let wait = if (110..140).contains(&self.step) || self.step == 0 { ACT } else { TIMEOUT };
        if self.t > wait || self.idle_t > TIMEOUT {
            first(fail, limit);
        }
    }

    /// Takes a pallet over from the table; the camera checks it, a forklift fetches it.
    fn outfeed(&mut self, dt: f64, inp: Bits, fail: &mut u16) {
        let on = |i: In| inp.input(i);
        self.out_t += dt;
        match self.out {
            0 => {}
            10 => {
                if self.step != 160 && !on(In::OutFree) && on(In::GapOutFree) {
                    self.out = 20;
                    self.out_t = 0.0;
                } else if self.out_t > TIMEOUT {
                    first(fail, 60);
                }
            }
            20 => {
                if self.out_t >= SETTLE {
                    if on(In::WrapOk) {
                        self.good = self.good.wrapping_add(1);
                        self.row = 0;
                    } else {
                        self.bad = self.bad.wrapping_add(1);
                        self.row += 1;
                    }
                    if self.row >= BAD_ROW {
                        self.row = 0;
                        first(fail, 61);
                    }
                    self.out = 30;
                    self.out_t = 0.0;
                }
            }
            _ => {
                if !on(In::OutFree) {
                    self.out_t = 0.0;
                } else if self.out_t >= SETTLE {
                    self.out = 0;
                }
            }
        }
    }
}
