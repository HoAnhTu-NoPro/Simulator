use super::machine::Saw;
use super::rig::Rig;
use super::*;
use crate::drive::{ERR_USER, Power};

const GOOD: usize = 0;
const SCRAP: usize = 1;
const IN_BUNDLE: usize = 2;
const BUNDLES: usize = 3;
const DELAY: usize = 5;

/// Short pieces, two in a bundle.
const QUICK: &[(&str, f64)] = &[("fLength", 900.0), ("fBundleSize", 2.0), ("fCutFeed", 180.0), ("fTableVel", 1200.0)];

fn saw(g: &Rig) -> Saw {
    // SAFETY: `SPEC.machine` makes nothing but a `Saw`.
    unsafe { (*(&raw const *g.s.machine.machine).cast::<Saw>()).clone() }
}

fn count(g: &Rig, k: usize) -> u16 {
    g.status().counters[k]
}

fn step(g: &Rig) -> u16 {
    g.status().steps[0]
}

/// The machine goes on by itself: two more good pieces, and nothing got lost.
#[track_caller]
fn goes_on(g: &mut Rig) {
    let n = count(g, GOOD);
    g.until(60.0, |g| count(g, GOOD) >= n + 2);
}

#[track_caller]
fn resume(g: &mut Rig) {
    g.press(RESET);
    g.press(START);
    goes_on(g);
}

/// Runs until the program stops with an error.
#[track_caller]
fn wait_error(g: &mut Rig, limit: f64) -> u16 {
    let end = g.t + limit;
    while g.status().error == 0 {
        g.run(0.004);
        assert!(g.t < end, "no error, {}", g.where_it_is());
    }
    // The line and the carriage run out together.
    g.run(1.0);
    g.status().error
}

/// Lengths of the pieces that were cut within `seconds`.
fn lengths(values: &[(&str, f64)], lag: usize, fault: u32, seconds: f64) -> Vec<f64> {
    let mut g = Rig::late(&SPEC, values, lag);
    *g.faults() = fault;
    g.start();
    g.until(seconds + 1.0, |g| g.t > seconds);
    saw(&g).lengths
}

fn worst(list: &[f64], want: f64) -> f64 {
    list.iter().map(|l| (l - want).abs()).fold(0.0, f64::max)
}

#[test]
fn two_bundles_and_every_piece_is_counted() {
    let mut g = Rig::new(&SPEC);
    g.start();
    g.until(90.0, |g| count(g, BUNDLES) == 2);
    println!("two bundles after {:.1} s", g.t);
    assert!(g.t < 75.0);
    let (m, s) = (saw(&g), g.status());
    assert_eq!((s.counters[GOOD], s.counters[SCRAP]), (14, 0));
    assert_eq!(m.made, 14);
    assert!(m.scrap.is_empty());
    // Cut, but not in the bundle yet.
    assert_eq!(m.lengths.len(), 14 + m.pieces.len() + m.rolling.len());
}

/// The length is as good as the moment of the start and the speed of the saw.
#[test]
fn the_length_hangs_on_the_synchronous_start() {
    for lag in [0, 3, 6] {
        let l = lengths(&[], lag, 0, 160.0);
        println!("{lag} cycles late: {} pieces, off by {:.2} mm", l.len(), worst(&l, 1000.0));
        assert!(l.len() >= 37 && worst(&l, 1000.0) < 1.7, "{l:.2?}");
    }
    // Without the compensation every piece is too long by the way of the pipe in that time.
    let l = lengths(&[("fDelayComp", 0.0), ("fTolerance", 20.0)], 6, 0, 40.0);
    println!("without compensation: {l:.1?}");
    assert!(l.iter().all(|l| (1004.0..1009.0).contains(l)), "{l:.2?}");
    // With the usual tolerance the machine stops after three bad pieces.
    let mut g = Rig::late(&SPEC, &[("fDelayComp", 0.0)], 6);
    g.start();
    assert_eq!(wait_error(&mut g, 60.0), 53);
    assert_eq!((count(&g, GOOD), count(&g, SCRAP), saw(&g).scrap.len()), (0, 3, 3));
    let l = lengths(&[("fTrim", -7.5), ("fTolerance", 20.0)], 6, 0, 30.0);
    assert!(l.iter().all(|l| (l - 992.5).abs() < 1.5), "{l:.2?}");
}

#[test]
fn late_commands_as_with_a_real_plc() {
    let mut g = Rig::late(&SPEC, QUICK, 6);
    g.start();
    g.until(90.0, |g| count(g, BUNDLES) == 6);
    assert_eq!(count(&g, SCRAP), 0);
    assert!((22..=26).contains(&count(&g, DELAY)), "{}", count(&g, DELAY));
}

#[test]
fn the_line_may_run_fast_and_unevenly() {
    for lag in [0, 6] {
        let l = lengths(&[("fTolerance", 5.0)], lag, 1, 80.0);
        println!("fast line, {lag} cycles late: off by {:.2} mm", worst(&l, 1000.0));
        assert!(worst(&l, 1000.0) < 3.5, "{l:.2?}");
    }
}

#[test]
fn other_recipes() {
    let list: &[(&[(&str, f64)], f64)] = &[
        (&[("fLineVel", 50.0), ("fLength", 400.0)], 400.0),
        (&[("fLineVel", 50.0), ("fLength", 1300.0), ("fCutFeed", 10.0)], 1300.0),
        (&[("fLineVel", 400.0), ("fLength", 1300.0), ("fCutFeed", 200.0), ("fTableVel", 1200.0), ("fSyncAcc", 3000.0), ("fReturnVel", 1800.0), ("fReturnAcc", 7000.0)], 1300.0),
        (&[("fPipeDia", 90.0), ("fCutFeed", 200.0), ("fBundleSize", 1.0), ("fReturnVel", 1500.0)], 1000.0),
        (&[("fPipeDia", 30.0), ("fSyncAcc", 3000.0), ("fReturnAcc", 7000.0)], 1000.0),
        (&[("fSyncAcc", 300.0), ("fLineVel", 120.0)], 1000.0),
        (&[("fSpeedWave", 2.0), ("fWheelError", 2.0), ("fTolerance", 5.0)], 1000.0),
        (&[("fSpeedWave", 2.0), ("fWheelError", -2.0), ("fTolerance", 5.0)], 1000.0),
    ];
    for (r, want) in list {
        for lag in [0, 6] {
            let l = lengths(r, lag, 0, 60.0 + 3000.0 / r[0].1.max(50.0));
            let off = worst(&l, *want);
            println!("{r:?}, late {lag}: {} pieces, off by {off:.2} mm", l.len());
            // A bad line costs accuracy, whatever the program does.
            assert!(l.len() >= 3 && off < if r[0].0 == "fSpeedWave" { 5.0 } else { 2.0 }, "{r:?} {l:.2?}");
        }
    }
}

#[test]
fn what_cannot_work_is_refused_before_the_start() {
    for (r, error) in [
        (&[("fLineVel", 400.0), ("fLength", 1300.0), ("fCutFeed", 60.0)][..], 10),
        (&[("fLineVel", 400.0)], 11),
        (&[("fLength", 500.0)], 11),
        (&[("fReturnVel", 150.0)], 12),
        (&[("fTableVel", 300.0)], 13),
        (&[("fTableVel", 600.0), ("fLength", 900.0)], 13),
    ] {
        let mut g = Rig::with(&SPEC, r);
        g.start();
        g.run(1.0);
        assert_eq!((g.status().error, g.crash()), (error, None), "{r:?}");
        let m = saw(&g);
        assert_eq!((m.axes, m.line_vel), ([0.0; 3], 0.0));
        // With good values it starts after a reset.
        for e in SPEC.entries {
            g.set(e.var, e.default);
        }
        resume(&mut g);
    }
}

/// Every corner of the settings either runs or ends with an error, never with a crash.
#[test]
fn corners_of_the_recipe() {
    let mut ran = 0;
    for n in 0..48u32 {
        let mut x = n.wrapping_mul(0x9E37_79B9) | 1;
        let r: Vec<_> = SPEC
            .entries
            .iter()
            .map(|e| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                let low = e.var == "fLineVel" && n % 3 > 0;
                (e.var, [e.range.0, e.default, if low { e.default } else { e.range.1 }][(x >> 8) as usize % 3])
            })
            .collect();
        let mut g = Rig::late(&SPEC, &r, n as usize % 7);
        g.start();
        g.run(1.0);
        if g.status().error >= 10 && g.status().error < 20 {
            continue;
        }
        ran += 1;
        g.run(40.0);
        assert_eq!(g.crash(), None, "{n} {r:?}, {}, {} {:.1?}", g.where_it_is(), g.t, saw(&g).lengths);
        assert!([0, 42, 53].contains(&g.status().error), "{r:?}, {}", g.where_it_is());
    }
    println!("{ran} corners ran");
    assert!(ran >= 8);
}

/// Settings that change while it runs.
#[test]
fn new_settings_while_it_runs() {
    let mut g = Rig::new(&SPEC);
    g.start();
    g.until(60.0, |g| count(g, GOOD) == 1);
    for (name, v) in [("fLength", 1200.0), ("fLineVel", 270.0), ("fPipeDia", 40.0), ("fCutFeed", 150.0), ("fSyncAcc", 1500.0), ("fLength", 1050.0), ("fLineVel", 200.0), ("fBundleSize", 1.0)] {
        for k in 0..5 {
            g.run(0.7 + 0.13 * k as f64);
            g.set(name, if k % 2 == 0 { v } else { SPEC.entries.iter().find(|e| e.var == name).unwrap().default });
        }
        goes_on(&mut g);
    }
    assert!(count(&g, SCRAP) <= 12, "{}", g.where_it_is());
    // The new diameter holds from the next start on.
    assert_eq!(saw(&g).dia, 60.0);
    g.press(STOP);
    g.run(6.0);
    g.press(START);
    goes_on(&mut g);
    assert_eq!(saw(&g).dia, 40.0);
}

/// Stop finishes a cut that has begun, so the material is not wasted.
#[test]
fn stop_and_start_at_any_moment() {
    for lag in [0, 6] {
        let mut g = Rig::late(&SPEC, QUICK, lag);
        g.start();
        g.until(60.0, |g| count(g, GOOD) == 1);
        for n in 0..45 {
            g.run(3.3 + n as f64 * 0.0817);
            g.press(STOP);
            let from = g.t;
            g.until(4.5, |g| !g.status().running);
            assert!(g.t - from < 4.2);
            g.run(0.6);
            assert!(g.d.iter().all(|d| d.vel.abs() < 0.01), "{n}: {}", g.where_it_is());
            assert_eq!(saw(&g).line_vel, 0.0);
            g.sound();
            g.press(START);
        }
        goes_on(&mut g);
        assert_eq!(count(&g, SCRAP), 0, "late {lag}");
        let m = saw(&g);
        assert!(worst(&m.lengths, 900.0) < 2.0, "{:.1?}", m.lengths);
    }
    // Start takes a Stop back that still waits for the cut.
    let mut g = Rig::with(&SPEC, QUICK);
    g.start();
    g.until(60.0, |g| step(g) == 60);
    g.press(STOP);
    assert!(g.status().running);
    g.press(START);
    goes_on(&mut g);
}

/// The line and the carriage stop together, so neither the blade nor the pipe is hurt.
#[test]
fn emergency_stop_at_any_moment() {
    for lag in [0, 6] {
        let mut g = Rig::late(&SPEC, QUICK, lag);
        g.start();
        g.until(60.0, |g| count(g, GOOD) == 1);
        let mut steps = std::collections::BTreeSet::new();
        for n in 0..60 {
            let scrap = count(&g, SCRAP);
            g.run(2.0 + n as f64 * 0.0571);
            steps.insert(step(&g));
            g.s.machine.estop = true;
            g.run(1.0);
            assert_eq!((g.status().error, g.crash()), (ERR_ESTOP, None), "{n}: {}", g.where_it_is());
            g.s.machine.estop = false;
            g.press(START);
            assert!(!g.status().running, "an error needs a reset first");
            resume(&mut g);
            // A cut that was broken off makes one piece too long, or a short rest.
            assert!(count(&g, SCRAP) <= scrap + 2, "{n}: {}", g.where_it_is());
        }
        for s in [30, 40, 50, 60, 70, 80, 90, 100] {
            assert!(steps.contains(&s), "no emergency stop in step {s}");
        }
        let m = saw(&g);
        let binned = m.lengths.iter().filter(|l| (*l - 900.0).abs() <= 2.0).count();
        assert_eq!(count(&g, GOOD) as usize + m.pieces.iter().chain(m.rolling.iter().map(|r| &r.1)).filter(|p| p.ok).count() - m.rolling.iter().filter(|r| r.2).count(), binned);
    }
}

#[test]
fn a_sick_blade_stops_the_machine() {
    // Worn: the motor cannot hold its speed at this feed, but at a lower one.
    let mut g = Rig::new(&SPEC);
    *g.faults() = 1 << 1;
    g.start();
    assert_eq!((wait_error(&mut g, 60.0), step(&g), g.crash()), (42, 60, None));
    g.set("fCutFeed", 60.0);
    g.set("fLineVel", 150.0);
    resume(&mut g);
    // Broken, found in the waiting place before the next cut, or after it.
    for at in [30, 60] {
        let mut g = Rig::new(&SPEC);
        g.start();
        g.until(60.0, |g| step(g) == at && count(g, GOOD) == 1);
        *g.faults() = 1 << 2;
        assert_eq!((wait_error(&mut g, 60.0), step(&g), g.crash()), (40, 90, None));
        g.press(RESET);
        g.press(START);
        g.run(2.0);
        assert_eq!(g.status().error, 40, "still broken");
        *g.faults() = 0;
        resume(&mut g);
    }
    // The motor trips while it waits and while it cuts.
    for at in [30, 40, 60] {
        let mut g = Rig::late(&SPEC, &[], 6);
        g.start();
        g.until(60.0, |g| step(g) == at);
        g.run(0.1);
        *g.faults() = 1 << 7;
        assert_eq!((wait_error(&mut g, 10.0), g.crash()), (43, None));
        *g.faults() = 0;
        resume(&mut g);
    }
}

#[test]
fn a_stuck_clamp_is_noticed_in_time() {
    let mut g = Rig::late(&SPEC, &[], 6);
    g.start();
    *g.faults() = 1 << 3;
    assert_eq!((wait_error(&mut g, 60.0), step(&g), g.crash()), (24, 50, None));
    *g.faults() = 0;
    resume(&mut g);
    // It lets go in the middle of a cut: the blade is lost.
    g.until(60.0, |g| step(g) == 60);
    g.run(0.3);
    *g.faults() = 1 << 3;
    g.run(0.5);
    assert!(g.crash().is_some_and(|c| c.contains("ống xô gãy lưỡi")), "{:?}", g.crash());
    assert_eq!(g.status().error, ERR_CRASH);
    *g.faults() = 0;
    g.recover();
    goes_on(&mut g);
}

/// Neither a blind nor a dirty eye makes wrong pieces.
#[test]
fn the_length_eye_is_not_believed_blindly() {
    for lag in [0, 6] {
        let mut g = Rig::late(&SPEC, &[], lag);
        *g.faults() = 1 << 4;
        g.start();
        assert_eq!((wait_error(&mut g, 60.0), g.crash()), (30, None));
        assert!(saw(&g).lengths.is_empty());
        *g.faults() = 0;
        resume(&mut g);
        assert_eq!(count(&g, SCRAP), 1); // the one that got too long meanwhile
        // Dirt at any time.
        for wait in [0.3, 1.1, 1.9, 2.7, 3.5] {
            g.run(wait);
            *g.faults() = 1 << 5;
            assert_eq!((wait_error(&mut g, 20.0), g.crash()), (31, None));
            *g.faults() = 0;
            resume(&mut g);
        }
        // Dirt in the last moment before the pipe comes looks like the pipe; that
        // costs one piece, which the gauge finds.
        println!("{:.1?}", saw(&g).lengths);
        assert!(count(&g, SCRAP) <= 6, "{}", g.where_it_is());
        // Dirt from the beginning.
        let mut g = Rig::late(&SPEC, &[], lag);
        *g.faults() = 1 << 5;
        g.start();
        assert_eq!(wait_error(&mut g, 20.0), 31);
        *g.faults() = 0;
        resume(&mut g);
    }
}

#[test]
fn the_line_is_watched() {
    // The end of the pipe: a cut that has begun is finished.
    for wait in [0.0, 0.9, 1.7, 2.5, 3.3] {
        let mut g = Rig::late(&SPEC, &[], 6);
        g.start();
        g.until(60.0, |g| count(g, GOOD) == 1);
        g.run(wait);
        *g.faults() = 1 << 6;
        let n = saw(&g).lengths.len();
        assert_eq!((wait_error(&mut g, 10.0), g.crash()), (34, None));
        assert!(saw(&g).lengths.len() <= n + 1);
        g.press(RESET);
        g.press(START);
        g.run(4.0);
        assert_eq!(g.status().error, 34, "still no pipe");
        *g.faults() = 0;
        resume(&mut g);
    }
    // No pulses while it waits and while it cuts.
    for at in [30, 60, 100] {
        let mut g = Rig::new(&SPEC);
        g.start();
        g.until(60.0, |g| step(g) == at && count(g, GOOD) == 1);
        *g.faults() = 1 << 8;
        assert_eq!((wait_error(&mut g, 5.0), g.crash()), (33, None));
        *g.faults() = 0;
        resume(&mut g);
    }
    // The wheel is worn out so far that the speed looks wrong.
    let mut g = Rig::new(&SPEC);
    g.start();
    g.run(4.0);
    let k = SPEC.entries.iter().position(|e| e.var == "fWheelError").unwrap();
    g.s.recipe[k] = 30.0;
    assert_eq!((wait_error(&mut g, 20.0), g.crash()), (32, None));
}

#[test]
fn the_outfeed_is_watched() {
    let mut g = Rig::late(&SPEC, &[], 6);
    g.start();
    *g.faults() = 1 << 9;
    assert_eq!((wait_error(&mut g, 60.0), g.crash()), (50, None));
    *g.faults() = 0;
    resume(&mut g);
    assert!(count(&g, SCRAP) <= 1);
}

#[test]
fn a_drive_fault_stops_everything() {
    for axis in 0..3 {
        for at in [30, 100] {
            let mut g = Rig::with(&SPEC, QUICK);
            g.start();
            g.until(60.0, |g| step(g) == at && count(g, GOOD) == 1);
            g.run(0.1);
            g.d[axis].set_fault(ERR_USER);
            g.run(1.0);
            assert_eq!((g.status().error, g.d[axis].power, g.crash()), (ERR_AXIS, Power::Fault, None));
            g.press(RESET);
            g.run(0.5);
            g.press(START);
            goes_on(&mut g);
        }
    }
    // In the middle of a cut the carriage stops dead, but the pipe does not.
    let mut g = Rig::new(&SPEC);
    g.start();
    g.until(60.0, |g| step(g) == 60);
    g.run(0.3);
    g.d[0].set_fault(ERR_USER);
    g.run(1.0);
    assert!(g.crash().is_some_and(|c| c.contains("lệch tốc độ")), "{:?}", g.crash());
    g.press(RESET);
    g.recover();
    goes_on(&mut g);
}

/// Someone else has cut and left things in the machine.
#[test]
fn a_new_program_finds_a_machine_in_use() {
    for at in [20, 30, 90, 100] {
        let mut g = Rig::with(&SPEC, QUICK);
        g.start();
        g.until(60.0, |g| count(g, GOOD) == 3);
        g.press(STOP);
        g.run(5.0);
        g.press(START);
        g.until(60.0, |g| step(g) == at);
        g.run(0.1);
        g.s.machine.estop = true;
        g.run(2.0);
        g.s.machine.estop = false;
        g.s.set_auto(false);
        g.s.set_auto(true);
        g.run(0.5);
        g.press(RESET);
        g.press(START);
        goes_on(&mut g);
        assert!(count(&g, SCRAP) <= 2, "{}", g.where_it_is());
    }
}

/// Emptied without a crash, while it runs and while it stands.
#[test]
fn emptying_a_sound_machine_is_noticed() {
    for wait in [0.4, 1.3, 2.2, 3.1] {
        let mut g = Rig::with(&SPEC, QUICK);
        g.start();
        g.until(60.0, |g| count(g, GOOD) == 1);
        g.run(wait);
        g.s.machine.clear();
        g.run(0.5);
        assert_eq!((g.status().error, g.crash()), (ERR_CRASH, None));
        resume(&mut g);
        assert_eq!((count(&g, GOOD), count(&g, IN_BUNDLE) <= 2, count(&g, SCRAP)), (3, true, 0), "{:.1?}", saw(&g).lengths);
    }
}

// ---- the mechanics alone ----

struct Bench {
    m: Saw,
    r: Vec<f64>,
    out: Bits,
    axes: [f64; 3],
}

impl Bench {
    fn new(on: &[Out]) -> Bench {
        let mut b = Bench { m: Saw::new(), r: SPEC.entries.iter().map(|e| e.default).collect(), out: Bits::default(), axes: [0.0, 0.0, 1000.0] };
        on.iter().for_each(|o| b.out.set(*o as u8, true));
        b
    }
    fn set(&mut self, o: Out, on: bool) -> &mut Bench {
        self.out.set(o as u8, on);
        self
    }
    /// Moves on with these speeds of the axes; the saw can follow the line exactly.
    fn run(&mut self, seconds: f64, follow: bool, blade: f64) -> &mut Bench {
        for _ in 0..(seconds / 0.004) as usize {
            if self.m.crash().is_none() {
                self.axes[0] += if follow { self.m.line_vel * 0.004 } else { 0.0 };
                self.axes[1] += blade * 0.004;
                self.m.step(0.004, self.out, self.axes, &self.r);
            }
        }
        self
    }
    #[track_caller]
    fn crashed(&self, part: &str) {
        assert!(self.m.crash().is_some_and(|c| c.contains(part)), "{part}: {:?}", self.m.crash());
    }
    /// The line runs, the saw follows it with a turning blade and closed clamps.
    fn clamped(on: &[Out]) -> Bench {
        let mut b = Bench::new(&[Out::LineRun, Out::SawMotor, Out::Rollers]);
        on.iter().for_each(|o| b.out.set(*o as u8, true));
        b.run(4.0, false, 0.0).run(0.1, true, 0.0).set(Out::ClampClose, true).run(0.2, true, 0.0);
        assert!(b.m.crash().is_none() && b.m.sensors().input(In::ClampClosed));
        b
    }
}

#[test]
fn each_mistake_breaks_something() {
    let mut b = Bench::new(&[Out::LineRun]);
    b.run(4.0, false, 0.0).set(Out::ClampClose, true).run(0.5, false, 0.0).crashed("chưa chạy cùng tốc độ");
    Bench::clamped(&[]).run(0.5, false, 0.0).crashed("bị kéo cong");
    Bench::clamped(&[]).run(1.1, true, 120.0).run(0.5, false, 0.0).crashed("lệch tốc độ với ống khi lưỡi");
    Bench::clamped(&[]).run(1.07, true, 180.0).set(Out::ClampClose, false).run(0.3, true, 0.0).crashed("Kẹp mở khi lưỡi");
    Bench::clamped(&[]).run(1.0, true, 500.0).crashed("ăn quá nhanh");
    Bench::clamped(&[]).run(2.0, true, 180.0).crashed("quá sâu");
    let mut b = Bench::clamped(&[]);
    b.set(Out::SawMotor, false).run(2.0, true, 0.0).run(1.0, true, 150.0).crashed("chưa đủ nhanh");
    let mut b = Bench::clamped(&[]);
    b.set(Out::ClampClose, false).run(0.2, true, 0.0).run(1.0, true, 180.0).crashed("chưa giữ ống");
    // The end of the stroke: the carriage stands still, the pipe goes on.
    let mut b = Bench::clamped(&[]);
    while b.axes[0] < STROKE - 2.0 {
        b.run(0.004, true, 0.0);
    }
    b.run(0.2, false, 0.0).crashed("hết hành trình");
    // Nobody cuts.
    Bench::new(&[Out::LineRun]).run(30.0, false, 0.0).crashed("không được cắt");
    // The table rises under the pipe.
    Bench::new(&[Out::LineRun]).run(12.0, false, 0.0).set(Out::TiltGood, true).run(0.5, false, 0.0).crashed("nâng trúng ống");
    let mut b = Bench::new(&[]);
    b.axes = [500.0, 0.0, 200.0];
    b.run(0.1, false, 0.0).crashed("đâm vào mắt đo");

    // Pieces on the outfeed.
    let piece = |tail| machine::Piece { tail, len: 1000.0, vel: 0.0, ok: true };
    let mut b = Bench::new(&[Out::Rollers]);
    b.m.pieces.push(piece(700.0));
    b.run(0.9, false, 0.0).set(Out::TiltScrap, true).run(0.5, false, 0.0).crashed("đâm vào máng lật");
    let mut b = Bench::new(&[Out::LineRun]);
    b.m.pieces.push(piece(TILT[1] - 1000.0));
    b.run(20.0, false, 0.0).crashed("dồn vào chặn");
    let mut b = Bench::new(&[Out::TiltGood, Out::BundleOut]);
    b.m.bin.push(piece(0.0));
    b.m.pieces.push(piece(TILT[1] - 1000.0));
    b.run(1.5, false, 0.0).crashed("bó đang đi ra");
    let mut b = Bench::new(&[]);
    for _ in 0..50 {
        b.m.pieces.push(piece(TILT[1] - 1000.0));
        b.set(Out::TiltGood, true).run(0.6, false, 0.0).set(Out::TiltGood, false).run(0.6, false, 0.0);
    }
    b.crashed("đầy tràn");
}

/// Any outputs, positions and settings: no panic, and clearing always mends it.
#[test]
fn random_outputs_do_not_panic() {
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut any = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for round in 0..60 {
        let mut m = Saw::new();
        let r: Vec<f64> = SPEC.entries.iter().map(|e| e.range.0 + (e.range.1 - e.range.0) * (any() % 1001) as f64 / 1000.0).collect();
        let (mut out, mut goal, mut axes) = (Bits::default(), [0.0; 3], [0.0; 3]);
        for k in 0..6000 {
            if any() % 40 == 0 {
                out = Bits(any() as u32);
            }
            if any() % 100 == 0 {
                *m.faults() = if any() % 2 == 0 { 0 } else { any() as u32 & 0x3FF };
                goal = [any() % 1000, any() % 230, any() % 1000].map(|v| v as f64);
            }
            for i in 0..3 {
                axes[i] += (goal[i] - axes[i]).clamp(-4.0, 4.0);
            }
            let wild = round % 10 == 9 && any() % 500 == 0;
            m.step(if wild { f64::NAN } else { 0.004 }, out, if wild { [f64::NAN, f64::INFINITY, -1e300] } else { axes }, &r);
            m.sensors();
            if m.crash().is_some() && k % 200 == 0 {
                m.clear();
                assert!(m.crash().is_none());
            }
        }
    }
}
