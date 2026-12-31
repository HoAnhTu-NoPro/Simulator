use super::machine::*;
use super::rig::Rig;
use super::*;
use crate::drive::ERR_USER;

/// Short bottles, little water and high speeds, to see many cycles.
const QUICK: [(&str, f64); 12] = [
    ("fVolume", 120.0),
    ("fBottleH", 150.0),
    ("fFillFlow", 400.0),
    ("fSuckFlow", 600.0),
    ("fPumpAcc", 4000.0),
    ("fNozzleVel", 1000.0),
    ("fNozzleAcc", 9000.0),
    ("fHeadVel", 1000.0),
    ("fBeltVel", 400.0),
    ("fLineVel", 400.0),
    ("fEvery", 0.5),
    ("fBadCaps", 0.0),
];

const FILL: usize = 0;
const PUMP: usize = 1;
const CAP: usize = 2;
const CHECK: usize = 3;
const FILLED: usize = 0;
const CAPPED: usize = 1;
const GOOD: usize = 2;
const BY_WEIGHT: usize = 3;
const BY_CAP: usize = 4;

/// The mechanics themselves; the frame only knows the trait.
fn line(g: &Rig) -> &Line {
    assert_eq!(g.s.machine.spec.id, "filler");
    unsafe { &*(g.s.machine.machine.as_ref() as *const dyn Machine as *const Line) }
}
fn line_mut(g: &mut Rig) -> &mut Line {
    unsafe { &mut *(g.s.machine.machine.as_mut() as *mut dyn Machine as *mut Line) }
}
fn step(g: &Rig, station: usize) -> u16 {
    g.status().steps[station]
}
fn count(g: &Rig, k: usize) -> u16 {
    g.status().counters[k]
}

fn quick(more: &[(&'static str, f64)]) -> Vec<(&'static str, f64)> {
    QUICK.into_iter().filter(|q| more.iter().all(|m| m.0 != q.0)).chain(more.iter().copied()).collect()
}
fn started(values: &[(&str, f64)], lag: usize) -> Rig {
    let mut g = Rig::late(&SPEC, values, lag);
    g.start();
    g
}

/// What the program counted is what happened, and no bad bottle got through.
#[track_caller]
fn honest(g: &Rig) {
    let m = line(g);
    let on_the_way = m.bottles.iter().filter(|b| b.x > X_CHECK + 1.0).count() as u32;
    assert_eq!(m.escaped, 0, "bad bottles got through: {}", g.where_it_is());
    // The program counts a good bottle a moment after it has left.
    let good = count(g, GOOD) as i64 - (m.good + on_the_way) as i64;
    assert!((-1..=0).contains(&good), "{} and {on_the_way} on the way, {}", m.good, g.where_it_is());
    let bad = m.binned as i64 - (count(g, BY_WEIGHT) + count(g, BY_CAP)) as i64;
    assert!((0..=1).contains(&bad), "{} in the bin, {}", m.binned, g.where_it_is());
}

/// Runs on until `n` more good bottles are counted.
#[track_caller]
fn more(g: &mut Rig, n: u16, limit: f64) {
    let to = count(g, GOOD) + n;
    g.until(limit, |g| count(g, GOOD) >= to);
}

#[track_caller]
fn stopped_with(g: &mut Rig, limit: f64, error: u16) {
    let end = g.t + limit;
    while g.status().error == 0 && g.crash().is_none() && g.t < end {
        g.run(0.004);
    }
    assert_eq!((g.crash(), g.status().error), (None, error), "{}", g.where_it_is());
}

fn go_on(g: &mut Rig) {
    g.run(0.5);
    g.press(RESET);
    g.press(START);
}

#[test]
fn a_production_run_with_the_default_recipe() {
    let mut g = started(&[], 0);
    g.until(60.0, |g| count(g, GOOD) == 8);
    let t = g.t;
    let mut fills = Vec::new();
    while count(&g, GOOD) < 128 {
        g.run(0.004);
        g.sound();
        for b in line(&g).bottles.iter().filter(|b| b.x > X_CHECK + BODY) {
            assert!(b.cap && b.tight >= 1.0 && (b.fill - 500.0).abs() < 10.0 && b.y == 0.0, "{b:?}");
            fills.push(b.fill);
        }
        assert!(line(&g).puddle() == 0.0 && line(&g).bottles.iter().all(|b| b.foam < 1.0));
        assert!(g.t < 400.0, "{}", g.where_it_is());
    }
    let rate = 120.0 / (g.t - t) * 60.0;
    println!("{rate:.1} good bottles per minute, {}", g.where_it_is());
    assert!(rate > 27.0);
    assert!(fills.iter().any(|f| *f != fills[0]), "the cylinders differ a little");
    assert!(count(&g, BY_CAP) > 0 && count(&g, BY_WEIGHT) == 0, "a few threads are bad");
    assert_eq!(count(&g, FILLED) % 4, 0);
    honest(&g);
}

#[test]
fn stop_and_start_at_many_moments() {
    let mut g = started(&quick(&[]), 0);
    for n in 0..150 {
        g.run(0.35 + 0.093 * (n % 11) as f64);
        g.sound();
        g.press(STOP);
        g.run(if n % 3 == 0 { 0.4 } else { 0.0 });
        assert!(!g.status().running);
        if n % 3 == 0 {
            assert!(g.d.iter().all(|d| d.vel.abs() < 0.01));
        }
        g.press(START);
    }
    more(&mut g, 12, 60.0);
    assert_eq!(count(&g, BY_WEIGHT), 0);
    honest(&g);
}

/// Every step of every station meets the emergency stop.
#[test]
fn emergency_stop_in_every_step_and_the_machine_goes_on() {
    for (station, steps) in [
        (FILL, &[10, 20, 30, 40, 60, 70, 80, 100, 110][..]),
        (PUMP, &[10, 20, 30, 40, 50, 60]),
        (CAP, &[10, 20, 30, 40, 50, 70, 80]),
        (CHECK, &[10, 20, 30, 40]),
    ] {
        let mut g = started(&quick(&[]), 0);
        g.until(60.0, |g| count(g, GOOD) == 1);
        for s in steps {
            for late in [0.0, 0.05] {
                g.until(30.0, |g| step(g, station) == *s);
                g.run(late);
                g.s.machine.estop = true;
                g.run(1.5);
                assert_eq!((g.status().error, g.crash(), g.status().running), (ERR_ESTOP, None, false), "station {station} step {s}");
                g.s.machine.estop = false;
                g.press(START);
                assert!(!g.status().running, "an error needs a reset first");
                go_on(&mut g);
            }
        }
        more(&mut g, 6, 60.0);
        assert_eq!(count(&g, BY_WEIGHT), 0);
        honest(&g);
    }
}

#[test]
fn a_drive_fault_stops_the_machine_and_it_goes_on() {
    for (axis, station, at) in [(0, PUMP, 20), (0, FILL, 60), (1, FILL, 40), (1, FILL, 60), (2, CAP, 30), (2, CAP, 50)] {
        let mut g = started(&quick(&[]), 0);
        g.until(60.0, |g| count(g, GOOD) > 2 && step(g, station) == at);
        g.run(0.02);
        g.d[axis].set_fault(ERR_USER);
        g.run(0.5);
        assert_eq!((g.status().error, g.crash()), (ERR_AXIS, None), "axis {axis}");
        go_on(&mut g);
        more(&mut g, 8, 60.0);
        honest(&g);
    }
}

/// Orders from a real PLC arrive 3 to 6 cycles late.
#[test]
fn late_commands_as_with_a_real_plc() {
    for (values, n) in [(vec![], 14), (quick(&[]), 40), (quick(&[("fVolume", 50.0), ("fPumpAcc", 100.0)]), 10), (quick(&[("fBeltVel", 80.0), ("fLineVel", 400.0)]), 10)] {
        let mut g = started(&values, 6);
        more(&mut g, n, 200.0);
        assert_eq!(count(&g, BY_WEIGHT), 0);
        honest(&g);
        for k in 0..12 {
            g.run(0.7 + 0.13 * k as f64);
            g.press(STOP);
            g.press(START);
        }
        more(&mut g, 4, 60.0);
        assert_eq!(count(&g, BY_WEIGHT), 0);
        honest(&g);
    }
}

#[test]
fn corners_of_the_recipe() {
    let slow = [("fVolume", 200.0), ("fFillFlow", 20.0), ("fSuckFlow", 50.0), ("fPumpAcc", 100.0), ("fNozzleVel", 20.0), ("fNozzleAcc", 100.0), ("fHeadVel", 20.0), ("fHeadAcc", 100.0), ("fBeltVel", 80.0), ("fLineVel", 80.0), ("fBadCaps", 0.0)];
    for (values, n) in [
        (slow.to_vec(), 5),
        (vec![("fVolume", 800.0), ("fBottleH", 250.0), ("fTrim", 100.0)], 8),
        (quick(&[("fVolume", 50.0), ("fBottleH", 250.0)]), 8),
        (quick(&[("fVolume", 400.0)]), 8),
        (quick(&[("fVolume", 50.0), ("fDipGap", 5.0), ("fHeadAcc", 9000.0)]), 12),
        (quick(&[("fLineVel", 80.0)]), 8),
        (quick(&[("fEvery", 6.0)]), 5),
    ] {
        let mut g = started(&values, 0);
        more(&mut g, n, 400.0);
        assert_eq!(count(&g, BY_WEIGHT), 0, "{values:?}");
        honest(&g);
    }
}

/// Settings that cannot give good bottles end in an error or in the bin.
#[test]
fn bad_recipes_give_an_error() {
    // More water than the bottle holds.
    let mut g = started(&quick(&[("fVolume", 800.0)]), 0);
    stopped_with(&mut g, 20.0, 10);
    g.set("fVolume", 120.0);
    go_on(&mut g);
    more(&mut g, 4, 60.0);
    // Other bottles come while the old ones are still inside.
    g.set("fBottleH", 200.0);
    g.run(0.1);
    assert_eq!(g.status().error, 18);
    go_on(&mut g);
    assert_eq!(g.status().error, 18);
    g.recover();
    more(&mut g, 4, 60.0);
    assert_eq!((count(&g, BY_WEIGHT), line(&g).escaped), (0, 0));
    // The pump is off by more than the scale allows.
    let mut g = started(&quick(&[("fTrim", 105.0)]), 0);
    stopped_with(&mut g, 60.0, 32);
    assert_eq!((count(&g, GOOD), count(&g, BY_WEIGHT)), (0, 5));
    honest(&g);
    g.set("fTrim", 100.0);
    go_on(&mut g);
    // The bottles that were filled before still go into the bin.
    while count(&g, GOOD) < 4 {
        g.run(0.1);
        assert!(g.crash().is_none() && g.t < 200.0);
        if g.status().error == 32 {
            go_on(&mut g);
        }
    }
    honest(&g);
    // From high above, the water foams over the brim.
    let mut g = started(&quick(&[("fVolume", 400.0), ("fDipGap", 60.0), ("fTol", 0.5)]), 0);
    stopped_with(&mut g, 60.0, 32);
    assert!(line(&g).puddle() > 0.0);
}

#[test]
fn a_new_volume_holds_from_the_next_batch() {
    let mut g = started(&quick(&[]), 0);
    more(&mut g, 5, 60.0);
    g.set("fVolume", 200.0);
    let end = g.t + 100.0;
    while line(&g).bottles.iter().filter(|b| b.x > X_CHECK + BODY && (b.fill - 200.0).abs() < 4.0).count() < 1 {
        g.run(0.02);
        assert!(g.crash().is_none() && g.t < end, "{}", g.where_it_is());
        if g.status().error == 32 {
            go_on(&mut g);
        }
    }
}

// ---- faults ----

#[test]
fn without_bottles_the_machine_waits() {
    let mut g = started(&quick(&[]), 0);
    more(&mut g, 4, 60.0);
    *g.faults() = 1;
    g.run(40.0);
    g.sound();
    assert_eq!((step(&g, FILL), step(&g, CAP), step(&g, CHECK)), (10, 10, 10));
    assert!(line(&g).bottles.len() < 4, "less than a batch stays inside");
    *g.faults() = 0;
    more(&mut g, 8, 60.0);
    honest(&g);
}

#[test]
fn a_clogged_nozzle_is_noticed_and_its_bottles_are_thrown_out() {
    for lag in [0, 6] {
        let mut g = started(&quick(&[]), lag);
        more(&mut g, 4, 60.0);
        g.until(20.0, |g| step(g, FILL) == 10);
        *g.faults() = 1 << CLOGGED;
        stopped_with(&mut g, 20.0, 14);
        let low: Vec<_> = line(&g).bottles.iter().filter(|b| b.fill > 1.0 && b.fill < 100.0).map(|b| b.x).collect();
        assert_eq!(low, [NOZZLES[2]]);
        *g.faults() = 0;
        go_on(&mut g);
        more(&mut g, 12, 60.0);
        assert_eq!(count(&g, BY_WEIGHT), 1);
        honest(&g);
        // Nobody cleans it: every batch stops again, and no bad bottle passes.
        *g.faults() = 1 << CLOGGED;
        for _ in 0..3 {
            stopped_with(&mut g, 20.0, 14);
            go_on(&mut g);
        }
        honest(&g);
    }
}

#[test]
fn no_caps_and_threads_that_slip() {
    let mut g = started(&quick(&[]), 0);
    *g.faults() = 1 << 2;
    stopped_with(&mut g, 90.0, 20);
    assert_eq!(count(&g, CAPPED), CHUTE as u16, "the caps in the chute are used up");
    go_on(&mut g);
    stopped_with(&mut g, 20.0, 20);
    *g.faults() = 0;
    go_on(&mut g);
    more(&mut g, 12, 60.0);
    assert_eq!(count(&g, BY_CAP), 0);
    honest(&g);
    *g.faults() = 1 << 3;
    stopped_with(&mut g, 60.0, 22);
    *g.faults() = 0;
    go_on(&mut g);
    more(&mut g, 6, 60.0);
    assert_eq!(count(&g, BY_CAP), 3);
    honest(&g);
}

#[test]
fn all_threads_are_bad() {
    let mut g = started(&quick(&[("fBadCaps", 100.0)]), 0);
    for _ in 0..3 {
        stopped_with(&mut g, 60.0, 22);
        go_on(&mut g);
    }
    assert_eq!((count(&g, GOOD), count(&g, CAPPED)), (0, 0));
    honest(&g);
}

#[test]
fn the_tank_is_refilled_or_runs_dry() {
    let mut g = started(&quick(&[("fVolume", 350.0)]), 0);
    let (mut low, mut high) = (f64::MAX, 0f64);
    while count(&g, GOOD) < 40 {
        g.run(0.02);
        g.sound();
        (low, high) = (low.min(line(&g).tank), high.max(line(&g).tank));
    }
    assert!((3_000.0..5_000.0).contains(&low) && (16_000.0..17_000.0).contains(&high), "{low} {high}");
    *g.faults() = 1 << 4;
    stopped_with(&mut g, 120.0, 17);
    go_on(&mut g);
    stopped_with(&mut g, 20.0, 17);
    *g.faults() = 0;
    go_on(&mut g);
    more(&mut g, 10, 90.0);
    assert_eq!(count(&g, BY_WEIGHT), 0);
    honest(&g);
}

#[test]
fn without_air_every_station_gives_up() {
    let mut seen = std::collections::BTreeSet::new();
    let mut g = started(&quick(&[]), 0);
    more(&mut g, 4, 60.0);
    for k in 0..16 {
        g.run(0.31 * k as f64);
        *g.faults() = 1 << 5;
        let end = g.t + 30.0;
        while g.status().error == 0 && g.t < end {
            g.run(0.1);
        }
        assert!(g.crash().is_none(), "{:?} {}", g.crash(), g.where_it_is());
        assert!([15, 16, 20, 21, 30, 31].contains(&g.status().error), "{}", g.where_it_is());
        seen.insert(g.status().error);
        *g.faults() = 0;
        go_on(&mut g);
        more(&mut g, 3, 60.0);
        honest(&g);
    }
    println!("errors without air: {seen:?}");
    assert!([15, 16, 21, 31].iter().all(|e| seen.contains(e)));
}

#[test]
fn dead_eyes_are_noticed() {
    let mut g = started(&quick(&[]), 0);
    more(&mut g, 4, 60.0);
    g.until(20.0, |g| step(g, FILL) == 100);
    *g.faults() = 1 << 6;
    stopped_with(&mut g, 30.0, 12);
    go_on(&mut g);
    g.run(20.0);
    assert_ne!(g.status().error, 0, "it does not go on without the eye");
    *g.faults() = 0;
    go_on(&mut g);
    more(&mut g, 8, 60.0);
    honest(&g);
    *g.faults() = 1 << 7;
    for _ in 0..4 {
        // The bottles that nobody sees wait before the finger.
        let end = g.t + 40.0;
        while g.status().error == 0 && g.t < end {
            g.run(0.1);
        }
        assert!(matches!(g.status().error, 30 | 31 | 21), "{}", g.where_it_is());
        assert!(g.crash().is_none());
        go_on(&mut g);
    }
    *g.faults() = 0;
    go_on(&mut g);
    more(&mut g, 12, 60.0);
    honest(&g);
}

/// The belt runs down after a stop. A second bottle that touches the first must not
/// follow it past the scale.
#[test]
fn a_stop_while_a_good_bottle_leaves_the_scale() {
    for lag in [0, 6] {
        let mut g = started(&quick(&[]), lag);
        for n in 0..14 {
            g.until(60.0, |g| count(g, GOOD) > n && step(g, CHECK) == 20);
            let m = line_mut(&mut g);
            let i = m.bottles.iter().position(|b| (b.x - X_CHECK).abs() < 1.0).unwrap();
            let second = Bottle { x: X_CHECK - 2.0 * BODY, cap: false, tight: 0.0, ..m.bottles[i].clone() };
            m.bottles.insert(i + 1, second);
            let old = count(&g, BY_CAP);
            g.until(10.0, |g| step(g, CHECK) == 30);
            g.run(0.008 * n as f64);
            g.s.machine.estop = true;
            g.run(0.6);
            g.s.machine.estop = false;
            go_on(&mut g);
            g.until(20.0, |g| count(g, BY_CAP) == old + 1);
            honest(&g);
        }
    }
}

// ---- hands in the machine ----

#[test]
fn a_bottle_vanishes_from_under_the_nozzles() {
    for lag in [0, 6] {
        for (at, wait) in [(10, 0.0), (20, 0.0), (30, 0.1), (40, 0.01), (50, 0.0), (60, 0.0), (60, 0.1), (70, 0.0), (80, 0.0)] {
            let mut g = started(&quick(&[("fVolume", 250.0)]), lag);
            g.until(60.0, |g| count(g, GOOD) > 0 && step(g, FILL) == at);
            g.run(wait);
            let old = count(&g, BY_WEIGHT);
            g.s.machine.machine.act(2);
            g.run(0.6);
            assert_eq!(g.crash(), None, "step {at}");
            assert!([0, 13].contains(&g.status().error), "step {at}: {}", g.where_it_is());
            assert!(!matches!(at, 40 | 50 | 60) || g.status().error == 13, "step {at}: {}", g.where_it_is());
            if g.status().error != 0 {
                go_on(&mut g);
            }
            more(&mut g, 10, 90.0);
            // The other three of a batch that was broken off are thrown out.
            assert_eq!(count(&g, BY_WEIGHT) - old, if at == 60 { 3 } else { 0 }, "step {at} after {wait} s");
            honest(&g);
        }
    }
}

#[test]
fn a_fallen_bottle_is_picked_up() {
    for (values, lag) in [(quick(&[]), 0), (quick(&[]), 6), (vec![], 0), (quick(&[("fBeltVel", 80.0), ("fEvery", 2.0)]), 3)] {
        let mut g = started(&values, lag);
        more(&mut g, 2, 60.0);
        g.s.machine.machine.act(0);
        stopped_with(&mut g, 60.0, 11);
        g.s.machine.machine.act(1);
        assert!(line(&g).bottles.iter().all(|b| !b.lying));
        go_on(&mut g);
        more(&mut g, 8, 90.0);
        honest(&g);
        // Nobody picks it up: it gets stuck, but nothing breaks.
        g.s.machine.machine.act(0);
        for _ in 0..6 {
            let end = g.t + 30.0;
            while g.status().error == 0 && g.t < end {
                g.run(0.1);
            }
            assert!([11, 12].contains(&g.status().error) && g.crash().is_none(), "{:?} {} {:?}", g.crash(), g.where_it_is(), line(&g).bottles.iter().map(|b| (b.x, b.lying)).collect::<Vec<_>>());
            go_on(&mut g);
        }
        g.s.machine.machine.act(1);
        go_on(&mut g);
        more(&mut g, 8, 90.0);
        honest(&g);
    }
}

/// Someone left bottles in the machine by hand; nobody knows what is in them.
#[test]
fn bottles_that_were_there_before_go_to_the_scale() {
    let mut g = Rig::with(&SPEC, &quick(&[]));
    g.run(0.1);
    g.s.set_auto(false);
    let put = |x: f64, fill: f64| Bottle { x, y: 0.0, high: 150.0, fill, foam: 0.0, cap: false, tight: 0.0, bad_cap: false, lying: false };
    line_mut(&mut g).bottles = vec![put(X_CAP, 120.0), put(NOZZLES[0], 60.0), put(NOZZLES[2], 0.0)];
    // The pump holds a rest as well.
    g.s.switch(Out::Suction, true);
    g.d[0].manual_move(80.0, 100.0, 1000.0).unwrap();
    g.d[1].manual_move(200.0, 500.0, 1000.0).unwrap();
    g.run(2.0);
    g.s.set_auto(true);
    g.press(START);
    more(&mut g, 8, 60.0);
    assert_eq!((count(&g, BY_WEIGHT), count(&g, BY_CAP)), (2, 1));
    honest(&g);
}

#[test]
fn emptying_a_sound_machine_is_noticed() {
    let mut g = started(&quick(&[]), 0);
    for at in [20, 60, 100] {
        g.until(60.0, |g| step(g, FILL) == at);
        g.s.machine.clear();
        g.run(0.3);
        assert_eq!((g.status().error, g.crash()), (ERR_CRASH, None));
        g.press(RESET);
        g.press(START);
        more(&mut g, 4, 60.0);
        assert_eq!(count(&g, BY_WEIGHT), 0);
    }
}

// ---- crashes ----

/// The mechanics alone, with outputs and axes by hand.
struct Hand {
    m: Line,
    r: Vec<f64>,
    axes: [f64; 3],
    out: Bits,
}

impl Hand {
    fn new() -> Hand {
        let mut r = Settings::default().recipe(&SPEC);
        r[set::Every] = 0.5;
        Hand { m: Line::new(), r, axes: [0.0; 3], out: Bits::default() }
    }
    fn set(&mut self, o: Out, on: bool) -> &mut Hand {
        self.out.set(o as u8, on);
        self
    }
    fn run(&mut self, seconds: f64) -> &mut Hand {
        for _ in 0..(seconds / 0.004) as usize {
            if self.m.crash().is_none() {
                self.m.step(0.004, self.out, self.axes, &self.r);
            }
        }
        self
    }
    fn go(&mut self, axis: usize, to: f64) -> &mut Hand {
        while (self.axes[axis] - to).abs() > 0.4 && self.m.crash().is_none() {
            self.axes[axis] += (to - self.axes[axis]).clamp(-0.4, 0.4);
            self.run(0.0041);
        }
        self
    }
    /// Four bottles under the nozzles, and the pump full.
    fn loaded() -> Hand {
        let mut h = Hand::new();
        h.set(Out::FillBelt, true).set(Out::GateIn, true).run(8.0);
        assert!(NOZZLES.iter().all(|x| h.m.bottles.iter().any(|b| (b.x - x).abs() < 0.01)), "{:?}", h.m.bottles);
        h.set(Out::FillBelt, false).set(Out::GateIn, false).set(Out::Suction, true).run(0.5);
        h.go(0, 100.0).set(Out::Suction, false).run(0.3);
        assert_eq!(h.m.crash(), None);
        h
    }
    #[track_caller]
    fn crashed(&self, word: &str) {
        let text = self.m.crash().unwrap_or("nothing");
        assert!(text.contains(word), "{word}: {text}");
    }
}

#[test]
fn every_mistake_breaks_the_right_thing() {
    // The nozzles and what is below them.
    let mut h = Hand::loaded();
    h.go(1, 275.0);
    assert_eq!(h.m.crash(), None);
    h.set(Out::FillBelt, true).run(0.2).crashed("Băng rót chạy khi vòi");
    Hand::loaded().go(1, 295.0).crashed("đáy chai");
    Hand::new().go(1, 295.0).crashed("đâm vào băng tải");
    let mut h = Hand::new();
    h.set(Out::FillBelt, true).set(Out::GateIn, true).run(3.85).set(Out::FillBelt, false).run(0.3);
    assert!(h.m.bottles.iter().any(|b| NOZZLES.iter().any(|x| (b.x - x).abs() > 6.0 && (b.x - x).abs() < 30.0)), "{:?}", h.m.bottles);
    h.go(1, 280.0).crashed("miệng chai");
    let mut h = Hand::new();
    h.m.act(0);
    h.set(Out::FillBelt, true).set(Out::GateIn, true).run(8.0).set(Out::FillBelt, false).run(0.3).go(1, 285.0).crashed("chai");

    // Pump and valves.
    Hand::loaded().go(0, 0.0).crashed("bục ống");
    let mut h = Hand::loaded();
    h.go(0, 200.0).crashed("chân không");
    let mut h = Hand::new();
    h.set(Out::Suction, true).run(0.3).go(0, 200.0).set(Out::Suction, false).set(Out::Outlet, true).run(0.3).go(0, 0.0).crashed("không có chai");
    let mut h = Hand::loaded();
    h.go(1, 200.0);
    for _ in 0..3 {
        h.set(Out::Outlet, true).run(0.3).go(0, 0.0).set(Out::Outlet, false).run(0.3).set(Out::Suction, true).run(0.3).go(0, 200.0).set(Out::Suction, false).run(0.3);
    }
    h.crashed("tràn miệng chai");
    Hand::new().set(Out::TankFill, true).run(20.0).crashed("tràn thùng");

    // Capper.
    let at_head = |cap: bool| {
        let mut h = Hand::loaded();
        h.m.chute = if cap { 3 } else { 0 };
        h.set(Out::GateOut, true).set(Out::FillBelt, true).set(Out::LineBelt, true).set(Out::CapIn, true).run(6.0);
        assert!(h.m.bottles.iter().any(|b| b.x == X_CAP), "{:?}", h.m.bottles);
        h
    };
    at_head(false).go(2, 160.0).crashed("đè bẹp");
    let mut h = at_head(true);
    h.go(2, 137.0);
    assert_eq!(h.m.crash(), None);
    h.set(Out::CapOut, true).run(0.5).crashed("quệt");
    let mut h = at_head(true);
    h.set(Out::CapOut, true).run(0.06).set(Out::Clamp, true).run(0.3).crashed("Kẹp chai");

    // Check: the pusher hits the next bottle, or lets go too early.
    let mut h = at_head(true);
    h.set(Out::CapOut, true).run(4.0).set(Out::LineBelt, false).run(0.5);
    assert!(h.m.bottles[0].x == X_CHECK && h.m.bottles[1].x == X_CHECK - 2.0 * BODY, "{:?}", h.m.bottles);
    let mut early = Hand { m: h.m.clone(), r: h.r.clone(), axes: h.axes, out: h.out };
    early.set(Out::Pusher, true).run(0.05).set(Out::Pusher, false).run(0.5).crashed("quá sớm");
    h.set(Out::Pusher, true).run(0.5).set(Out::LineBelt, true).run(0.5).crashed("Tay gạt");
    assert_eq!(h.m.binned, 1);
}

/// Without the clamp the bottle turns with the cap, and without a cap nothing holds.
#[test]
fn torque_needs_a_cap_and_a_clamp() {
    for (cap, clamp, want) in [(true, true, true), (true, false, false), (false, true, false)] {
        let mut h = Hand::loaded();
        h.m.chute = if cap { 8 } else { 0 };
        *h.m.faults() = 1 << 2;
        h.set(Out::GateOut, true).set(Out::FillBelt, true).set(Out::LineBelt, true).set(Out::CapIn, true).run(6.0);
        h.set(Out::Clamp, clamp).run(0.3).go(2, 137.0).set(Out::Spin, true).run(1.0);
        assert_eq!((h.m.sensors().input(In::TorqueOk), h.m.crash()), (want, None), "cap {cap}, clamp {clamp}");
    }
}

/// Air that the pump sucks instead of water is missing in the bottles.
#[test]
fn air_in_the_pump_gives_too_little() {
    let mut h = Hand::loaded();
    h.set(Out::Outlet, true).run(0.3).go(0, 200.0).go(1, 200.0).go(0, 0.0);
    let fill = h.m.bottles.iter().find(|b| b.x == NOZZLES[0]).unwrap().fill;
    assert!((fill - 100.0 * PISTON).abs() < 3.0, "{fill}");
    assert!(h.m.crash().is_none());
}

/// Any outputs, axes and settings: the machine may break, but not the simulation.
#[test]
fn random_outputs_never_panic() {
    let mut x = 0x0123_4567_89AB_CDEFu64;
    let mut dice = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..250 {
        let mut h = Hand::new();
        for (v, e) in h.r.iter_mut().zip(SPEC.entries) {
            *v = e.range.0 + (e.range.1 - e.range.0) * (dice() % 101) as f64 / 100.0;
        }
        h.r[set::Every] = 0.5;
        let calm = dice() % 3 != 0;
        let mut goal = [0.0; 3];
        for k in 0..60 {
            // First bottles come in, then the outputs change one by one.
            h.out = if k < 20 { Bits(0b11) } else { Bits(h.out.0 ^ 1 << (dice() % 13) ^ 1 << (dice() % 13)) };
            if !calm && k > 20 && dice() % 3 == 0 {
                goal = [0, 1, 2].map(|_| (dice() % 330) as f64 - 15.0);
            }
            if dice() % 16 == 0 {
                *h.m.faults() = dice() as u32 & 0xFF;
                h.m.act(dice() as usize % 4);
            }
            for _ in 0..80 {
                let gap = [0, 1, 2].map(|i| goal[i] - h.axes[i]);
                [0, 1, 2].into_iter().for_each(|i| h.axes[i] += gap[i].clamp(-2.0, 2.0));
                h.run(0.0041);
                let b = &h.m.bottles;
                assert!(h.m.crash().is_some() || b.windows(2).all(|w| w[0].y != 0.0 || w[1].y != 0.0 || w[0].x - w[0].half() >= w[1].x + w[1].half() - 1e-6), "{b:?}");
                assert!(b.iter().all(|b| b.fill.is_finite() && b.fill >= -1e-9 && b.fill <= volume(b.high, b.high) + 1e-6));
            }
        }
        h.m.sensors();
        seen.extend(h.m.crash());
        h.m.clear();
        assert_eq!(h.m.crash(), None);
    }
    println!("{seen:#?}");
    assert!(seen.len() >= 8);
    let mut h = Hand::new();
    h.axes = [f64::NAN, f64::INFINITY, -1e9];
    h.out = Bits(u32::MAX);
    h.run(2.0);
}

/// Faults, buttons, hands and settings at random moments: the program never breaks
/// the machine, and no bad bottle ever leaves as a good one.
#[test]
fn a_rough_day() {
    for seed in (1..=std::env::var("SEEDS").map_or(6, |s| s.parse().unwrap())).skip(std::env::var("SKIP").map_or(0, |s| s.parse().unwrap())) {
        let mut x = (seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut dice = move |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 8) % n
        };
        let mut g = started(&quick(&[("fVolume", 200.0), ("fBadCaps", 10.0)]), dice(7) as usize);
        for _ in 0..40 {
            g.run(dice(300) as f64 / 100.0);
            match dice(10) {
                0 | 1 => g.press(STOP),
                2 => {
                    g.s.machine.estop = true;
                    g.run(dice(100) as f64 / 100.0);
                    g.s.machine.estop = false;
                }
                3 | 4 => *g.faults() = 1 << dice(8),
                5 => g.s.machine.machine.act(dice(3) as usize),
                6 => g.d[dice(3) as usize].set_fault(ERR_USER),
                _ => *g.faults() = 0,
            }
            assert_eq!(g.crash(), None, "seed {seed}: {}", g.where_it_is());
            g.run(dice(200) as f64 / 100.0);
            g.press(RESET);
            g.press(START);
        }
        assert_eq!(g.crash(), None);
        assert_eq!(line(&g).escaped, 0, "seed {seed}");
        *g.faults() = 0;
        g.s.machine.machine.act(1);
        let to = count(&g, GOOD) + 8;
        let end = g.t + 150.0;
        while count(&g, GOOD) < to {
            assert!(g.t < end && g.crash().is_none(), "seed {seed}: {:?} {}", g.crash(), g.where_it_is());
            g.run(0.1);
            if g.status().error != 0 {
                g.s.machine.machine.act(1);
                go_on(&mut g);
            }
        }
        assert_eq!(line(&g).escaped, 0, "seed {seed}");
    }
}

/// Pictures of what goes wrong, into `target/shots`.
#[test]
#[ignore]
fn shots_of_faults() {
    let mut g = started(&[], 0);
    g.run(40.0);
    *g.faults() = 1 << 3;
    stopped_with(&mut g, 60.0, 22);
    *g.faults() = 1 << CLOGGED;
    go_on(&mut g);
    stopped_with(&mut g, 60.0, 14);
    g.shot("filler-clogged", 1, false);
    go_on(&mut g);
    g.s.machine.machine.act(0);
    g.run(16.5);
    println!("{}", g.where_it_is());
    g.shot("filler-bin", 2, true);
    g.shot("filler-lying", 0, true);
    let mut h = Hand::new();
    h.set(Out::Suction, true).run(0.3).go(0, 200.0).set(Out::Suction, false).set(Out::Outlet, true).run(0.3).go(0, 0.0);
    g.s.machine.machine = Box::new(h.m);
    g.shot("filler-spill", 1, false);
}
