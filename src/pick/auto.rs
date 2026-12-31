//! The built-in program that runs the machine without a PLC. The CODESYS sample
//! has the same steps.
//!
//! Written so that it translates line by line: step numbers, timers in seconds,
//! and no knowledge of the machine beyond its sensors.

use super::*;

/// Longest wait for a cylinder, for an axis that stands still, or for a tray to pass.
const TIMEOUT: f64 = 10.0;
/// Longest wait for the vacuum switch.
const VACUUM_TIMEOUT: f64 = 2.0;
/// A standing axis this close to its goal has arrived.
const IN_POSITION: f64 = 0.5;
const STILL_CYCLES: u32 = 3;
/// A part or tray runs on against its stop after the eye has seen it.
const SETTLE_TIME: f64 = 0.15;
/// The part hangs on for a moment when the vacuum is gone.
const RELEASE_TIME: f64 = 0.1;

#[derive(Clone, Default)]
pub struct Auto {
    pub status: Status,
    running: bool,
    error: u16,
    /// Started since the last fresh cycle, and: the machine was emptied, so the
    /// next Reset has to begin a fresh cycle.
    begun: bool,
    restart: bool,
    /// Cycles for which each axis has stood still.
    still: [u32; 3],
    goal: [f64; 3],
    /// Valves; they keep their state when the program stops.
    vacuum: bool,
    stopper: bool,
    clamp: bool,

    head_step: u16,
    head_t: f64,
    /// How long the eye has seen a part at the pick point.
    part_t: f64,
    /// The part on the cup is bad.
    bad: bool,

    tray_step: u16,
    tray_t: f64,
    seen_t: f64,
    /// The place for the tray was empty since the last one, so the next is a new one.
    fresh: bool,
    /// The tray that leaves has been filled here, and it has reached the eye.
    filled: bool,
    leaving: bool,
    /// Cells and columns of the current tray, and how many cells are full. New
    /// settings hold from the next tray on.
    cells: u32,
    columns: u32,
    placed: u32,

    good: u32,
    rejected: u32,
    trays: u32,
}

impl Auto {
    pub fn new() -> Auto {
        Auto::default()
    }

    /// One cycle of `dt` seconds. Returns the outputs and where the axes should go;
    /// `None` leaves an axis where it is and stops it.
    pub fn step(&mut self, dt: f64, inp: Bits, axes: [Axis; 3], recipe: &Recipe) -> (Bits, [Option<Goal>; 3]) {
        let on = |i: In| inp.input(i);

        for i in 0..3 {
            self.still[i] = if axes[i].moving { 0 } else { (self.still[i] + 1).min(STILL_CYCLES) };
        }

        // ---- errors and buttons ----
        if on(In::Reset) && on(In::EstopOk) && on(In::MachineOk) {
            self.error = 0;
            if self.restart {
                *self = Auto { still: self.still, good: self.good, rejected: self.rejected, trays: self.trays, ..Auto::new() };
            }
        }
        if !on(In::MachineOk) {
            self.error = ERR_CRASH;
            self.restart = self.begun;
        } else if self.error == ERR_CRASH && !self.begun {
            self.error = 0; // nothing was started, so nothing has to be reset
        }
        if !on(In::EstopOk) && self.error == 0 {
            self.error = ERR_ESTOP;
        }
        if on(In::Stop) || self.error != 0 {
            self.running = false;
        } else if on(In::Start) && !self.running {
            self.running = true;
            if !self.begun {
                self.begun = true;
                self.goal = [axes[X].pos, axes[Y].pos, axes[Z].pos];
            }
            self.head_t = 0.0;
            self.tray_t = 0.0;
        }
        if self.running && !(axes[X].ready && axes[Y].ready && axes[Z].ready) {
            self.stop_with(ERR_AXIS);
        }

        if self.running {
            self.head_station(dt, inp, axes, recipe);
            self.tray_station(dt, inp, recipe);
        }

        // ---- outputs ----
        let run = self.running;
        // The next part must not run under the cup while it is down.
        let down = self.head_step >= 30 && self.head_step <= 50;
        let mut out = Bits::default();
        out.set(Out::InfeedBelt as u8, run && !down && self.part_t < SETTLE_TIME);
        out.set(Out::Vacuum as u8, self.vacuum);
        out.set(Out::TrayBelt as u8, run && (self.tray_step == 0 || self.tray_step == 40));
        out.set(Out::StopperDown as u8, self.stopper);
        out.set(Out::ClampClose as u8, self.clamp);
        out.set(Out::LampGreen as u8, run);
        out.set(Out::LampRed as u8, self.error != 0);

        let mut goals = [None; 3];
        if run {
            goals[X] = Some(Goal { pos: self.goal[X], vel: recipe.xy_vel, acc: recipe.xy_acc });
            goals[Y] = Some(Goal { pos: self.goal[Y], vel: recipe.xy_vel, acc: recipe.xy_acc });
            goals[Z] = Some(Goal { pos: self.goal[Z], vel: recipe.z_vel, acc: recipe.z_acc });
        }

        self.status = Status {
            running: self.running,
            error: self.error,
            step: [self.head_step, self.tray_step],
            placed: self.placed as u16,
            good: self.good as u16,
            rejected: self.rejected as u16,
            trays: self.trays as u16,
        };
        (out, goals)
    }

    // ---- head ----

    fn head_station(&mut self, dt: f64, inp: Bits, axes: [Axis; 3], recipe: &Recipe) {
        let on = |i: In| inp.input(i);
        self.head_t += dt;
        if axes[X].moving || axes[Y].moving || axes[Z].moving {
            self.head_t = 0.0;
        }
        if on(In::PartAtPick) {
            self.part_t += dt;
        } else {
            self.part_t = 0.0;
        }
        let there = self.arrived(axes, X) && self.arrived(axes, Y) && self.arrived(axes, Z);
        match self.head_step {
            0 => {
                self.goal[Z] = recipe.safe_z;
                if self.arrived(axes, Z) {
                    self.goal[X] = recipe.pick[0];
                    self.goal[Y] = recipe.pick[1];
                    self.head_to(10);
                }
            }
            10 => {
                if there {
                    self.head_to(20);
                }
            }
            20 => {
                self.head_t = 0.0;
                if self.part_t >= SETTLE_TIME {
                    self.bad = on(In::PartBad);
                    self.goal[Z] = recipe.pick[2];
                    self.head_to(30);
                }
            }
            30 => {
                if there {
                    self.vacuum = true;
                    self.head_to(40);
                }
            }
            40 => {
                if on(In::VacuumOk) && self.head_t >= recipe.vacuum_time {
                    self.goal[Z] = recipe.safe_z;
                    self.head_to(50);
                } else if self.head_t > recipe.vacuum_time + VACUUM_TIMEOUT {
                    self.stop_with(ERR_VACUUM);
                }
            }
            50 => {
                if there {
                    if self.bad {
                        self.goal[X] = recipe.reject[0];
                        self.goal[Y] = recipe.reject[1];
                        self.head_to(110);
                    } else {
                        let [x, y] = recipe.cell(self.next_cell(), self.columns);
                        self.goal[X] = x;
                        self.goal[Y] = y;
                        self.head_to(60);
                    }
                }
            }
            60 => {
                if there {
                    self.head_to(70);
                }
            }
            70 => {
                self.head_t = 0.0;
                if self.tray_step == 20 && self.placed < self.cells {
                    // The settings may have changed since the head left for the cell.
                    let [x, y] = recipe.cell(self.placed, self.columns);
                    self.goal[X] = x;
                    self.goal[Y] = y;
                    if self.arrived(axes, X) && self.arrived(axes, Y) {
                        self.goal[Z] = recipe.place[2];
                        self.head_to(80);
                    }
                }
            }
            80 => {
                if there {
                    self.vacuum = false;
                    self.head_to(90);
                }
            }
            90 => {
                if !on(In::VacuumOk) && self.head_t >= RELEASE_TIME {
                    self.goal[Z] = recipe.safe_z;
                    self.head_to(100);
                }
            }
            100 => {
                if there {
                    self.placed += 1;
                    self.good += 1;
                    self.goal[X] = recipe.pick[0];
                    self.goal[Y] = recipe.pick[1];
                    self.head_to(10);
                }
            }
            110 => {
                if there {
                    self.vacuum = false;
                    self.head_to(120);
                }
            }
            _ => {
                if !on(In::VacuumOk) && self.head_t >= RELEASE_TIME {
                    self.rejected += 1;
                    self.goal[X] = recipe.pick[0];
                    self.goal[Y] = recipe.pick[1];
                    self.head_to(10);
                }
            }
        }
        if self.head_t > TIMEOUT {
            self.stop_with(ERR_HEAD);
        }
    }

    fn head_to(&mut self, step: u16) {
        self.head_step = step;
        self.head_t = 0.0;
    }

    /// Where the part on the cup goes; the first cell when the tray is full.
    fn next_cell(&self) -> u32 {
        if self.tray_step == 20 && self.placed < self.cells { self.placed } else { 0 }
    }

    // ---- trays ----

    fn tray_station(&mut self, dt: f64, inp: Bits, recipe: &Recipe) {
        let on = |i: In| inp.input(i);
        self.tray_t += dt;
        match self.tray_step {
            0 => {
                self.tray_t = 0.0;
                if !on(In::TrayAtPlace) {
                    self.fresh = true;
                    self.seen_t = 0.0;
                } else if !self.fresh {
                    // Left there by someone else: out with it.
                    self.filled = false;
                    self.tray_to(30);
                } else {
                    self.seen_t += dt;
                    if self.seen_t >= SETTLE_TIME {
                        self.clamp = true;
                        self.tray_to(10);
                    }
                }
            }
            10 => {
                if on(In::ClampClosed) {
                    self.columns = recipe.columns;
                    self.cells = recipe.columns * recipe.rows;
                    self.placed = 0;
                    self.tray_to(20);
                }
            }
            20 => {
                self.tray_t = 0.0;
                if self.placed >= self.cells {
                    self.filled = true;
                    self.tray_to(30);
                }
            }
            30 => {
                self.clamp = false;
                self.stopper = true;
                if on(In::ClampOpen) && on(In::StopperDown) {
                    self.leaving = false;
                    self.tray_to(40);
                }
            }
            40 => {
                if on(In::TrayOut) {
                    self.leaving = true;
                } else if self.leaving {
                    self.stopper = false;
                    self.tray_to(50);
                }
            }
            _ => {
                if on(In::StopperUp) {
                    if self.filled {
                        self.trays += 1;
                    }
                    self.placed = 0;
                    self.fresh = false;
                    self.tray_to(0);
                }
            }
        }
        if self.tray_t > TIMEOUT {
            self.stop_with(ERR_TRAY);
        }
    }

    fn tray_to(&mut self, step: u16) {
        self.tray_step = step;
        self.tray_t = 0.0;
    }

    // ---- helpers ----

    fn stop_with(&mut self, error: u16) {
        self.running = false;
        if self.error == 0 {
            self.error = error;
        }
    }

    /// The axis stands at its goal.
    fn arrived(&self, axes: [Axis; 3], i: usize) -> bool {
        self.still[i] >= STILL_CYCLES && (axes[i].pos - self.goal[i]).abs() < IN_POSITION
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::drive::{Drive, ERR_USER, Power};
    use crate::station::Station;

    /// The machine with its built-in program and the simulated drives.
    struct Rig {
        s: Station<Machine>,
        d: Vec<Drive>,
        t: f64,
    }

    impl Rig {
        fn new(r: Recipe) -> Rig {
            let d = Config::default().pick.axes.iter().map(Drive::new).collect();
            Rig { s: Station::new(Machine::new(), r), d, t: 0.0 }
        }
        fn started(r: Recipe) -> Rig {
            let mut g = Rig::new(r);
            g.run(0.1);
            g.press(In::Start);
            g
        }
        fn run(&mut self, seconds: f64) {
            let end = self.t + seconds;
            while self.t < end {
                self.t += 0.004;
                self.s.run(self.d.iter_mut().collect(), self.t);
            }
        }
        fn press(&mut self, b: In) {
            self.s.click(b);
            self.run(0.25);
        }
        fn sound(&self) {
            assert_eq!((self.s.machine.crash, self.s.status().error), (None, 0), "at {:.2} s, {:?}, axes {:?}", self.t, self.s.status(), self.s.machine.axes);
        }
        fn until(&mut self, limit: f64, done: impl Fn(&Rig) -> bool) {
            let end = self.t + limit;
            while !done(self) {
                self.run(0.004);
                self.sound();
                assert!(self.t < end, "stuck in {:?}", self.s.status());
            }
        }
        fn step(&self) -> u16 {
            self.s.status().step[0]
        }
        fn trays(&self) -> u16 {
            self.s.status().trays
        }
        /// Clears the machine and runs one whole tray from the beginning.
        fn recover(&mut self) {
            self.s.machine.clear();
            self.run(0.1);
            self.press(In::Reset);
            self.press(In::Start);
            let n = self.trays();
            self.until(200.0, |g| g.trays() > n);
        }
    }

    fn quick() -> Recipe {
        Recipe { columns: 2, rows: 1, part_interval: 0.3, belt_vel: 600.0, xy_vel: 1500.0, xy_acc: 15000.0, z_vel: 1000.0, z_acc: 15000.0, vacuum_time: 0.0, ..Recipe::default() }
    }

    /// The trays that left hold a part in the middle of every cell, and only good ones.
    fn full_run(r: Recipe, trays: u16) -> Vec<f64> {
        let mut g = Rig::started(r.clone());
        let mut times = Vec::new();
        for n in 1..=trays {
            g.until(900.0, |g| g.trays() == n);
            times.push(g.t);
            let t = &g.s.machine.trays[0];
            assert_eq!(t.parts.len() as u32, r.columns * r.rows);
            for (i, p) in t.parts.iter().enumerate() {
                let want = [t.x - 165.0 + PITCH * (i as u32 % r.columns) as f64, TRAY_Y + PITCH * (1.0 - (i as u32 / r.columns) as f64)];
                assert!((p.at[0] - want[0]).abs() < 1.0 && (p.at[1] - want[1]).abs() < 1.0, "cell {i}: {p:?}, not {want:?}");
                assert!(!p.bad && p.at[2] == BELT_Z + TRAY_FLOOR);
            }
        }
        let (s, m) = (g.s.status(), &g.s.machine);
        assert_eq!((s.good as u32, s.rejected as u32), (m.placed, m.binned));
        times
    }

    #[test]
    fn two_trays_with_the_default_recipe() {
        let t = full_run(Recipe::default(), 2);
        println!("trays done after {t:.1?} s");
        assert!(t[1] - t[0] < 60.0);
    }

    #[test]
    fn other_recipes() {
        full_run(quick(), 3);
        full_run(Recipe { bad_rate: 60.0, columns: 3, rows: 2, ..quick() }, 1);
        full_run(Recipe { columns: 1, rows: 1, belt_vel: 50.0, xy_vel: 30.0, xy_acc: 50.0, z_vel: 20.0, z_acc: 50.0, safe_z: 200.0, bad_rate: 0.0, ..Recipe::default() }, 1);
        full_run(Recipe { safe_z: 0.0, part_interval: 5.0, ..quick() }, 1);
        full_run(Recipe { xy_acc: 50.0, ..quick() }, 1);
    }

    #[test]
    fn only_bad_parts_reach_the_bin() {
        let mut g = Rig::started(Recipe { bad_rate: 100.0, ..quick() });
        g.until(60.0, |g| g.s.status().rejected == 5);
        assert_eq!((g.s.status().good, g.s.machine.binned), (0, 5));
    }

    #[test]
    fn stop_and_start_at_any_moment() {
        // Every 0.11 s of the cycle of one tray.
        for n in 1..90 {
            let mut g = Rig::started(quick());
            g.run(n as f64 * 0.11);
            g.press(In::Stop);
            g.run(0.5);
            assert!(!g.s.status().running && g.d.iter().all(|d| d.vel.abs() < 0.01));
            g.press(In::Start);
            let now = g.trays();
            g.until(60.0, |g| g.trays() > now);
        }
    }

    #[test]
    fn emergency_stop_holds_the_part_and_the_machine_goes_on() {
        for step in [10, 30, 40, 50, 60, 80, 90, 100] {
            let mut g = Rig::started(quick());
            g.until(60.0, |g| g.step() == step && g.t > 6.0);
            g.run(0.02);
            let held = g.s.machine.held.is_some();
            g.s.machine.faults.estop = true;
            g.run(2.0);
            assert_eq!((g.s.status().error, g.s.machine.crash), (ERR_ESTOP, None), "step {step}");
            assert!(step == 90 || g.s.machine.held.is_some() == held, "step {step}");
            g.s.machine.faults.estop = false;
            g.press(In::Start);
            assert!(!g.s.status().running, "an error needs a reset first");
            g.press(In::Reset);
            g.press(In::Start);
            let now = g.trays();
            g.until(60.0, |g| g.trays() > now);
        }
    }

    #[test]
    fn a_leak_stops_the_head_or_drops_the_part() {
        let mut g = Rig::started(quick());
        g.s.machine.faults.leak = true;
        g.run(15.0);
        assert_eq!((g.s.status().error, g.step(), g.s.machine.crash), (ERR_VACUUM, 40, None));
        g.s.machine.faults.leak = false;
        g.press(In::Reset);
        g.press(In::Start);
        g.until(60.0, |g| g.trays() == 1);
        g.until(60.0, |g| g.step() == 60);
        g.s.machine.faults.leak = true;
        g.run(0.3);
        assert_eq!((g.s.machine.crash, g.s.status().error), (Some(Crash::PartDropped), ERR_CRASH));
        assert!(g.s.machine.dropped.is_some());
        g.s.machine.faults.leak = false;
        g.recover();
    }

    #[test]
    fn other_faults_stop_the_machine_and_it_recovers() {
        // No air while the clamp moves.
        let mut g = Rig::started(quick());
        g.until(60.0, |g| g.s.status().step[1] == 10);
        g.s.machine.faults.no_air = true;
        g.run(15.0);
        assert_ne!(g.s.status().error, 0);
        g.s.machine.faults.no_air = false;
        if g.s.machine.crash.is_some() {
            g.recover();
        } else {
            g.press(In::Reset);
            g.press(In::Start);
            g.until(60.0, |g| g.trays() == 1);
        }
        // Without parts or trays the machine waits, and with a blind eye as well.
        for set in [(|f| f.no_parts = true) as fn(&mut Faults), |f| f.no_trays = true, |f| f.eye_dead = true] {
            let mut g = Rig::started(quick());
            set(&mut g.s.machine.faults);
            g.run(40.0);
            g.sound();
            g.s.machine.faults = Faults::default();
            let now = g.trays();
            g.until(60.0, |g| g.trays() > now);
        }
        let mut g = Rig::started(quick());
        g.until(60.0, |g| g.step() == 60);
        g.d[Y].set_fault(ERR_USER);
        g.run(0.5);
        assert_eq!((g.s.status().error, g.d[Y].power), (ERR_AXIS, Power::Fault));
        g.press(In::Reset);
        g.run(0.5);
        g.press(In::Start);
        g.until(60.0, |g| g.trays() == 1);
    }

    /// Wrongly taught points break something, as on a real machine.
    #[test]
    fn wrong_points_crash() {
        let d = Recipe::default;
        for (r, want) in [
            (Recipe { pick: [250.0, 150.0, 330.0], ..quick() }, Crash::HeadHits),
            (Recipe { place: [85.0, 690.0, 310.0], ..quick() }, Crash::HeadHits),
            (Recipe { place: [85.0, 690.0, 250.0], ..quick() }, Crash::PartDropped),
            (Recipe { place: [100.0, 690.0, 290.0], ..quick() }, Crash::PartMisplaced),
            (Recipe { pitch: [120.0, 110.0], ..quick() }, Crash::PartMisplaced),
            (Recipe { reject: [400.0, 445.0], bad_rate: 100.0, ..quick() }, Crash::PartDropped),
        ] {
            let mut g = Rig::started(r.clone());
            g.run(40.0);
            assert_eq!(g.s.machine.crash, Some(want), "{r:?}");
            g.s.set_recipe(&Recipe { columns: 2, rows: 1, ..d() });
            g.recover();
        }
        // Beside the part there is nothing to grip.
        let mut g = Rig::started(Recipe { pick: [250.0, 190.0, 300.0], ..quick() });
        g.run(20.0);
        assert_eq!((g.s.status().error, g.s.machine.crash), (ERR_VACUUM, None));
    }

    /// Someone filled a part of the tray by hand; the program sends it away first.
    #[test]
    fn a_tray_that_was_there_before_is_not_filled() {
        let mut g = Rig::new(quick());
        g.run(0.1);
        g.s.machine.trays.push(Tray { id: 99, x: 0.0, parts: vec![Part { id: 98, at: [-165.0, TRAY_Y + PITCH, BELT_Z + TRAY_FLOOR], bad: false }] });
        g.press(In::Start);
        g.until(60.0, |g| g.trays() == 1);
        assert_eq!((g.s.status().good, g.s.machine.placed), (2, 2));
    }

    /// Emptied while it stood still, or while it ran: the program has to start anew.
    #[test]
    fn emptying_a_sound_machine_is_noticed() {
        let mut g = Rig::started(quick());
        g.until(60.0, |g| g.s.status().placed == 1);
        g.s.machine.clear();
        g.run(0.3);
        assert_eq!((g.s.status().error, g.s.machine.crash), (ERR_CRASH, None));
        g.press(In::Reset);
        g.press(In::Start);
        g.until(60.0, |g| g.trays() == 1);
    }

    #[test]
    fn the_limits_of_the_recipe() {
        assert_eq!(Recipe::default().check(), Ok(()));
        assert!(Recipe { columns: 5, ..quick() }.check().is_err());
        assert!(Recipe { safe_z: f64::NAN, ..quick() }.check().is_err());
        let r = Recipe { place: [600.0, 1000.0, 290.0], ..Recipe::default() };
        assert_eq!(r.cell(11, 4), [600.0, 1000.0]);
    }
}
