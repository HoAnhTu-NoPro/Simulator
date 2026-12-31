use super::machine::{Fault, Wrapper};
use super::rig::Rig;
use super::*;

/// Low loads and a quick table, so that a pallet takes about 40 s.
const QUICK: [(&str, f64); 9] = [
    ("fRpm", 20.0),
    ("fTableAcc", 120.0),
    ("fFootWraps", 2.0),
    ("fTopWraps", 2.0),
    ("fPressSlow", 150.0),
    ("fLoadLow", 900.0),
    ("fLoadHigh", 900.0),
    ("fEvery", 1.0),
    ("fTake", 1.0),
];

const FEED: usize = 0;
const WRAP: usize = 1;
const GOOD: usize = 0;
const BAD: usize = 1;
const BREAKS: usize = 2;

fn quick() -> Rig {
    Rig::with(&SPEC, &QUICK)
}

fn step(g: &Rig) -> u16 {
    g.status().steps[WRAP]
}

fn count(g: &Rig, k: usize) -> u16 {
    g.status().counters[k]
}

/// Runs until the program stops with the error `code`.
#[track_caller]
fn fails(g: &mut Rig, limit: f64, code: u16) {
    let end = g.t + limit;
    while g.status().error == 0 && g.t < end {
        g.run(0.004);
        assert_eq!(g.crash(), None, "{}", g.where_it_is());
    }
    assert_eq!(g.status().error, code, "{}", g.where_it_is());
}

#[track_caller]
fn again(g: &mut Rig) {
    g.press(RESET);
    g.press(START);
    g.sound();
}

fn act(g: &mut Rig, k: usize) {
    g.s.machine.machine.act(k);
}

fn fault(g: &mut Rig, f: Fault, on: bool) {
    let bit = 1 << f as u32;
    let all = g.faults();
    *all = if on { *all | bit } else { *all & !bit };
}

#[test]
fn six_pallets_with_the_default_recipe() {
    let mut g = Rig::new(&SPEC);
    g.start();
    g.until(620.0, |g| count(g, GOOD) == 6);
    assert_eq!((count(&g, BAD), count(&g, BREAKS), g.s.machine.machine.made()), (0, 0, 6));
    println!("6 pallets in {:.0} s", g.t);
}

#[test]
fn late_commands_as_with_a_real_plc() {
    let mut g = Rig::late(&SPEC, &[], 6);
    g.start();
    g.until(220.0, |g| count(g, GOOD) == 2);
    let mut g = Rig::late(&SPEC, &QUICK, 6);
    g.start();
    g.until(300.0, |g| count(g, GOOD) == 5);
    assert_eq!(count(&g, BAD), 0);
}

#[test]
fn stops_at_many_moments_and_goes_on() {
    for (lag, first) in [(0, 0.7), (6, 1.9)] {
        let mut g = Rig::late(&SPEC, &QUICK, lag);
        g.start();
        g.run(first);
        while count(&g, GOOD) < 5 {
            g.press(STOP);
            assert!(!g.status().running);
            // Sometimes the table still runs out.
            g.run(if g.t as u32 % 2 == 0 { 0.0 } else { 1.3 });
            g.press(START);
            g.run(3.1);
            g.sound();
            assert!(count(&g, BAD) == 0 && g.t < 700.0, "{}", g.where_it_is());
        }
    }
}

#[test]
fn emergency_stop_at_many_moments() {
    let mut g = quick();
    g.start();
    while count(&g, GOOD) < 5 {
        g.s.machine.estop = true;
        g.run(1.1);
        assert_eq!((g.status().error, g.crash()), (ERR_ESTOP, None));
        g.s.machine.estop = false;
        again(&mut g);
        g.run(3.7);
        g.sound();
        assert!(count(&g, BAD) == 0 && g.t < 700.0, "{}", g.where_it_is());
    }
}

#[test]
fn drive_faults_of_every_axis() {
    for axis in 0..3 {
        let mut g = quick();
        g.start();
        while count(&g, GOOD) + count(&g, BAD) < 2 {
            g.run(6.3);
            g.sound();
            g.d[axis].set_fault(crate::drive::ERR_USER);
            g.run(1.5);
            assert_eq!((g.status().error, g.crash()), (ERR_AXIS, None), "axis {axis}: {}", g.where_it_is());
            again(&mut g);
            assert!(g.t < 400.0, "{}", g.where_it_is());
        }
        assert_eq!(count(&g, BREAKS), 0, "axis {axis}");
    }
}

/// The film tears in every step of the wrapping; the program goes on a little before
/// that place, and the pallet still gets all its layers.
#[test]
fn a_torn_film_is_threaded_and_the_pallet_becomes_good() {
    for at in [50, 60, 70, 80, 90, 100] {
        let mut g = quick();
        g.start();
        g.until(60.0, |g| step(g) == at);
        g.run(if at == 80 { 0.5 } else { 1.6 });
        assert_eq!(step(&g), at);
        // Whoever holds the roll makes it tear.
        g.set("fTension", 300.0);
        fails(&mut g, 2.0, if at == 50 { 41 } else { 40 });
        g.set("fTension", 120.0);
        // Without film it does not go on.
        g.run(1.5);
        g.press(RESET);
        g.press(START);
        assert_eq!(g.status().error, if at == 50 { 41 } else { 40 });
        act(&mut g, 1);
        again(&mut g);
        g.until(90.0, |g| count(g, GOOD) == 1);
        assert_eq!(count(&g, BREAKS), (at != 50) as u16);
    }
}

#[test]
fn a_tear_comes_back_until_the_film_is_good() {
    let mut g = quick();
    g.start();
    fault(&mut g, Fault::Tear, true);
    for _ in 0..2 {
        fails(&mut g, 60.0, 40);
        g.run(1.5);
        act(&mut g, 1);
        again(&mut g);
    }
    fault(&mut g, Fault::Tear, false);
    g.until(90.0, |g| count(g, GOOD) == 2);
}

#[test]
fn the_roll_runs_out() {
    // The warning comes in time: the machine takes no new pallet.
    let mut g = quick();
    fault(&mut g, Fault::RollEmpty, true);
    g.start();
    fails(&mut g, 20.0, 42);
    assert_eq!(step(&g), 10);
    fault(&mut g, Fault::RollEmpty, false);
    act(&mut g, 0);
    again(&mut g);
    g.until(60.0, |g| step(g) == 70);

    // Without a warning the film ends on the pallet.
    g.until(90.0, |g| count(g, GOOD) == 1 && step(g) == 60);
    fault(&mut g, Fault::NoWarning, true);
    fault(&mut g, Fault::RollEmpty, true);
    g.set("fStretch", 0.0);
    fails(&mut g, 60.0, 40);
    g.set("fStretch", 200.0);
    fault(&mut g, Fault::RollEmpty, false);
    g.run(1.5);
    act(&mut g, 1); // no film on the roll, so this does not help
    g.press(RESET);
    g.press(START);
    assert_eq!(g.status().error, 40);
    act(&mut g, 0);
    again(&mut g);
    g.until(90.0, |g| count(g, GOOD) == 2);
}

#[test]
fn a_clamp_that_does_not_hold() {
    let mut g = quick();
    g.start();
    g.until(30.0, |g| step(g) == 30);
    fault(&mut g, Fault::ClampSlips, true);
    fails(&mut g, 20.0, 41);
    g.run(1.5);
    act(&mut g, 1);
    again(&mut g);
    fails(&mut g, 20.0, 41);
    fault(&mut g, Fault::ClampSlips, false);
    g.run(1.5);
    act(&mut g, 1);
    again(&mut g);
    g.until(60.0, |g| step(g) == 100);
    // Now it lets go after the cut: the pallet is good, but there is no film for the next.
    fault(&mut g, Fault::ClampSlips, true);
    fails(&mut g, 40.0, 41);
    assert_eq!(step(&g), 10);
    fault(&mut g, Fault::ClampSlips, false);
    act(&mut g, 1);
    again(&mut g);
    g.until(60.0, |g| count(g, GOOD) == 2);
}

#[test]
fn loads_that_are_too_high_or_stand_aside() {
    for (f, code) in [(Fault::High, 11), (Fault::Shift, 12)] {
        let mut g = quick();
        fault(&mut g, f, true);
        g.start();
        fails(&mut g, 20.0, code);
        again(&mut g);
        fails(&mut g, 5.0, code);
        fault(&mut g, f, false);
        act(&mut g, 2);
        again(&mut g);
        g.until(90.0, |g| count(g, GOOD) == 1);
    }
}

#[test]
fn the_eye_for_the_top_must_agree_with_the_press() {
    for (f, at) in [(Fault::TopDead, 50), (Fault::TopDead, 70), (Fault::TopStuck, 60)] {
        let mut g = quick();
        g.start();
        g.until(60.0, |g| step(g) == at);
        fault(&mut g, f, true);
        fails(&mut g, 60.0, 44);
        g.run(1.0);
        fault(&mut g, f, false);
        again(&mut g);
        g.until(90.0, |g| count(g, GOOD) == 1);
    }
}

/// Eyes, the switch of the plate, air and wire: each stops the machine with its
/// error, and it goes on when it works again. No pallet gets lost.
#[test]
fn dead_sensors_and_cylinders() {
    for (f, at, code) in [
        (Fault::OnDead, 20, 21),
        (Fault::GapDead, 20, 21),
        (Fault::WaitDead, 60, 13),
        (Fault::NearDead, 20, 31),
        (Fault::TouchDead, 20, 30),
        (Fault::NoAir, 30, 50),
        (Fault::NoAir, 100, 50),
        (Fault::NoAir, 120, 52),
        (Fault::WireCold, 70, 51),
    ] {
        let mut g = quick();
        g.start();
        g.until(60.0, |g| step(g) == at);
        fault(&mut g, f, true);
        fails(&mut g, 90.0, code);
        // Pressing the buttons alone does not hide it.
        g.press(RESET);
        g.press(START);
        fails(&mut g, 30.0, code);
        fault(&mut g, f, false);
        again(&mut g);
        let done = |g: &Rig| count(g, GOOD) + count(g, BAD);
        g.until(200.0, |g| done(g) == 3);
        let lost = if matches!(f, Fault::OnDead) { 2 } else { 0 };
        assert_eq!((count(&g, BAD), g.s.machine.machine.made() as u16), (lost, done(&g)), "fault {}", f as u8);
    }
}

/// Somebody turns the table by hand, and eyes that die at bad moments: the rollers
/// stop, and the machine goes on after it is cleared.
#[test]
fn the_rollers_wait_for_table_and_eyes() {
    for at in [10, 20, 150, 160] {
        let mut g = quick();
        g.set("fTake", 100.0);
        fault(&mut g, Fault::NoPallets, at == 10);
        g.start();
        g.until(150.0, |g| step(g) == at && (at != 150 || count(g, GOOD) == 1));
        g.run(0.5);
        let turned = g.d[TABLE].pos - g.d[TABLE].offset + 2.0;
        g.d[TABLE].manual_move(turned, 10.0, 60.0).unwrap();
        fails(&mut g, 1.0, 22);
        fault(&mut g, Fault::NoPallets, false);
        g.recover();
        g.set("fTake", 1.0);
        let before = count(&g, GOOD);
        g.until(120.0, |g| count(g, GOOD) > before);
    }
    for (f, at, code) in [(Fault::OnDead, 22, 21), (Fault::GapDead, 4, 21), (Fault::GapDead, 160, 60)] {
        let mut g = quick();
        g.start();
        g.until(60.0, |g| step(g) == at);
        fault(&mut g, f, true);
        fails(&mut g, 30.0, code);
        fault(&mut g, f, false);
        again(&mut g);
        g.until(90.0, |g| count(g, GOOD) == 1);
        assert_eq!(count(&g, BAD), 0);
    }
    // A pallet in the gap of a table that is not at home.
    let mut g = quick();
    g.start();
    g.until(30.0, |g| step(g) == 20);
    g.run(2.0);
    g.s.set_auto(false);
    g.d[TABLE].manual_move(2.0, 10.0, 60.0).unwrap();
    g.run(1.0);
    g.s.set_auto(true);
    g.press(START);
    assert_eq!((g.status().error, g.crash()), (21, None));
}

/// The film tears late in a plan that just fits, so the turns do not suffice.
#[test]
fn the_table_comes_to_its_last_home() {
    let mut g = quick();
    g.set("fLoadLow", 2000.0);
    g.set("fLoadHigh", 2000.0);
    g.start();
    g.until(30.0, |g| step(g) == 60);
    for (name, v) in [("fFootWraps", 10.0), ("fTopWraps", 10.0), ("fOverlap", 80.0)] {
        g.set(name, v);
    }
    g.run(24.0);
    g.set("fTension", 300.0);
    fails(&mut g, 2.0, 40);
    g.set("fTension", 120.0);
    g.run(2.0);
    act(&mut g, 1);
    again(&mut g);
    fails(&mut g, 200.0, 43);
    assert!(step(&g) > 60);
    g.set("fOverlap", 50.0);
    g.recover();
    g.until(150.0, |g| count(g, GOOD) == 1);
}

#[test]
fn no_pallets_is_no_error() {
    let mut g = quick();
    fault(&mut g, Fault::NoPallets, true);
    g.start();
    g.run(40.0);
    g.sound();
    fault(&mut g, Fault::NoPallets, false);
    g.until(60.0, |g| count(g, GOOD) == 1);
}

/// The camera sees gaps and thin places; three bad pallets stop the machine.
#[test]
fn thin_film_is_found() {
    let mut g = Rig::with(&SPEC, &[&QUICK[..], &[("fLayers", 6.0)]].concat());
    g.start();
    fails(&mut g, 200.0, 61);
    assert_eq!((count(&g, GOOD), count(&g, BAD)), (0, 3));
    // Without the foot wraps of the default the foot is too thin.
    let mut g = Rig::with(&SPEC, &[&QUICK[..], &[("fFootLayers", 6.0)]].concat());
    g.start();
    g.until(90.0, |g| count(g, BAD) == 1);
    g.set("fFootWraps", 7.0);
    g.until(150.0, |g| count(g, GOOD) == 1);
    // Film that hangs loose gives no layers.
    let mut g = Rig::with(&SPEC, &[&QUICK[..], &[("fTopWraps", 1.0), ("fOver", 0.0), ("fOverlap", 0.0), ("fLayers", 3.0)]].concat());
    g.start();
    g.until(90.0, |g| count(g, BAD) == 1);
}

/// Each setting at both ends, all at one end, and mixtures: an error at worst, never
/// a crash, and pallets come out if there is none.
#[test]
fn corners_of_the_recipe() {
    let mut sets: Vec<Vec<(&str, f64)>> = Vec::new();
    for e in SPEC.entries.iter().filter(|e| !["fEvery", "fTake", "fLoadLow", "fLoadHigh"].contains(&e.var)) {
        for v in [e.range.0, e.range.1] {
            let mut s: Vec<_> = QUICK.into_iter().filter(|q| q.0 != e.var).collect();
            s.push((e.var, v));
            sets.push(s);
        }
    }
    let end = |hi: bool| SPEC.entries.iter().filter(|e| e.var != "fEvery").map(move |e| (e.var, if hi { e.range.1 } else { e.range.0 })).collect::<Vec<_>>();
    sets.extend([end(false), end(true)]);
    for load in [800.0, 2000.0] {
        sets.push([&QUICK[..5], &[("fLoadLow", load), ("fLoadHigh", load), ("fOver", 200.0), ("fFoot", 100.0), ("fPressVel", 500.0), ("fPressAcc", 2500.0)]].concat());
    }
    let mut seed = 7u32;
    for _ in 0..12 {
        let mut pick = |e: &Entry| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let k = (seed >> 24) as f64 / 255.0;
            e.range.0 + (e.range.1 - e.range.0) * k
        };
        sets.push(SPEC.entries.iter().filter(|e| e.var != "fEvery" && e.var != "fTake").map(|e| (e.var, pick(e))).collect());
    }
    for s in sets {
        let mut g = Rig::late(&SPEC, &s, 6);
        g.start();
        let limit = if s.contains(&("fRpm", 2.0)) || s.len() > 12 { 260.0 } else { 100.0 };
        while g.t < limit && g.status().error == 0 && g.s.machine.machine.made() == 0 {
            g.run(0.1);
        }
        let e = g.status().error;
        assert!(g.crash().is_none() && [0, 40, 41, 43].contains(&e), "{s:?}: {:?} {}", g.crash(), g.where_it_is());
        assert!(e != 0 || g.s.machine.machine.made() > 0 || s.len() > 12 || limit > 100.0, "{s:?}: {}", g.where_it_is());
    }
}

/// Hard starts and a strong pull tear the film, and a plan that is too long is refused.
#[test]
fn recipes_that_cannot_work_give_an_error() {
    for (name, v, code) in [("fTension", 280.0, 41), ("fTableAcc", 400.0, 41), ("fStretch", 300.0, 41), ("fFootWraps", 10.0, 43)] {
        let mut g = Rig::with(&SPEC, &QUICK);
        g.set(name, v);
        if code == 43 {
            g.set("fOverlap", 80.0);
            g.set("fTopWraps", 10.0);
            g.set("fLoadLow", 2000.0);
            g.set("fLoadHigh", 2000.0);
        }
        g.start();
        fails(&mut g, 40.0, code);
        for (name, v) in [("fTension", 120.0), ("fTableAcc", 120.0), ("fStretch", 200.0), ("fFootWraps", 2.0), ("fTopWraps", 2.0), ("fOverlap", 50.0)] {
            g.set(name, v);
        }
        g.run(1.0);
        act(&mut g, 1);
        again(&mut g);
        g.until(130.0, |g| count(g, GOOD) == 1);
    }
}

#[test]
fn the_machine_is_emptied_at_many_moments() {
    let mut g = quick();
    g.start();
    for k in 0..14 {
        g.run(1.0 + 3.1 * k as f64);
        g.sound();
        g.recover();
        assert_eq!((g.crash(), g.status().error, g.status().running), (None, 0, true), "{}", g.where_it_is());
    }
    let before = count(&g, GOOD);
    g.until(90.0, |g| count(g, GOOD) > before);
    assert_eq!(count(&g, BAD), 0);
}

/// The program finds a pallet that somebody else left on the table.
#[test]
fn takes_over_a_pallet_on_the_table() {
    for at in [20, 30, 160] {
        let mut g = quick();
        g.start();
        g.until(60.0, |g| step(g) == at);
        g.run(if at == 30 { 0.5 } else { 3.0 });
        g.s.set_auto(false);
        g.run(1.0);
        g.s.set_auto(true);
        g.press(START);
        g.until(90.0, |g| count(g, GOOD) + count(g, BAD) >= 1);
        assert_eq!(g.crash(), None);
        assert!(g.status().steps[FEED] <= 30);
    }
}

// ---- the mechanics alone ----

/// The machine with outputs and axes that go where the test wants.
struct Bench {
    m: Wrapper,
    axes: [f64; 3],
    out: Bits,
    r: Vec<f64>,
}

impl Bench {
    /// With a pallet in the middle of the table, and the rollers off.
    fn new() -> Bench {
        let mut b = Bench { m: Wrapper::new(), axes: [0.0; 3], out: Bits::default(), r: Settings::default().recipe(&SPEC) };
        b.on(&[Out::InfeedRun, Out::TableRun], true);
        let mut n = 0;
        while !b.m.sensors().input(In::PalletOn) {
            b.go(0.004);
            n += 1;
            assert!(n < 10_000);
        }
        b.on(&[Out::InfeedRun, Out::TableRun], false);
        b.go(0.5);
        assert!(b.m.on_table().is_some() && b.m.crash().is_none());
        b
    }
    fn on(&mut self, list: &[Out], on: bool) {
        list.iter().for_each(|o| self.out.set(*o as u8, on));
    }
    fn go(&mut self, seconds: f64) {
        for _ in 0..(seconds / 0.004).round() as usize {
            if self.m.crash().is_none() {
                self.m.step(0.004, self.out, self.axes, &self.r);
            }
        }
    }
    /// Moves an axis with this speed; the table starts and stops softly.
    fn axis(&mut self, i: usize, to: f64, speed: f64) {
        let (from, soft) = (self.axes[i], if i == TABLE { 60.0 } else { 1e6 });
        while self.axes[i] != to && self.m.crash().is_none() {
            let (gone, left) = ((self.axes[i] - from).abs(), (to - self.axes[i]).abs());
            let v = speed.min((2.0 * soft * gone.min(left)).sqrt() + 0.5);
            self.axes[i] += (to - self.axes[i]).clamp(-v * 0.004, v * 0.004);
            self.go(0.004);
        }
    }
    /// The plate onto the load.
    fn press(&mut self) {
        let height = self.m.on_table().unwrap().height;
        self.axis(PRESS, PRESS_TOP - height + 15.0, 300.0);
    }
    fn crash(&self) -> &'static str {
        self.m.crash().unwrap_or("")
    }
}

#[test]
fn every_mistake_breaks_something() {
    // Rollers with the plate on the load.
    let mut b = Bench::new();
    b.press();
    b.on(&[Out::TableRun], true);
    b.go(1.0);
    assert_eq!(b.crash(), "Pallet bị kéo đi khi tấm ép còn ép trên tải");
    // Rollers with the table off home.
    let mut b = Bench::new();
    b.axis(TABLE, 20.0, 10.0);
    b.on(&[Out::TableRun], true);
    b.go(1.0);
    assert_eq!(b.crash(), "Con lăn bàn xoay chạy khi bàn lệch góc nhận");
    // The plate much too deep.
    let mut b = Bench::new();
    b.press();
    b.axis(PRESS, b.axes[PRESS] + 100.0, 100.0);
    assert_eq!(b.crash(), "Tấm ép xuống quá sâu, làm bẹp tải");
    // The table turns with a pallet half on it.
    let mut b = Bench::new();
    b.on(&[Out::TableRun], true);
    b.go(1.0);
    b.on(&[Out::TableRun], false);
    b.go(0.5);
    b.axis(TABLE, 30.0, 20.0);
    assert_eq!(b.crash(), "Bàn xoay quay khi pallet còn vắt ngang khe");
    // A pallet runs into a table that stands askew.
    let mut b = Bench::new();
    b.axis(TABLE, 20.0, 10.0);
    b.go(1.0);
    b.on(&[Out::InfeedRun], true);
    b.go(20.0);
    assert_eq!(b.crash(), "Pallet lăn vào bàn xoay đang lệch góc");
    // A pallet runs into the one on the table while that stands at home.
    let mut b = Bench::new();
    b.on(&[Out::InfeedRun], true);
    b.go(20.0);
    assert_eq!(b.crash(), "Hai pallet đâm vào nhau");
    // Fast without the plate.
    let mut b = Bench::new();
    b.axis(TABLE, 90.0, 60.0);
    assert_eq!(b.crash(), "Tải đổ vì bàn xoay quay nhanh khi chưa ép");
    // An arm is out.
    for o in [Out::Cutter, Out::Wiper] {
        let mut b = Bench::new();
        b.press();
        b.on(&[o], true);
        b.go(1.0);
        b.axis(TABLE, 90.0, 60.0);
        assert_eq!(b.crash(), "Bàn xoay quay khi tay cắt hoặc tay gạt còn vươn ra");
    }
    // The film still ties the load to the carriage.
    let mut b = Bench::new();
    b.press();
    b.on(&[Out::FilmFeed], true);
    b.axis(TABLE, 720.0, 60.0);
    b.on(&[Out::ClampOpen], true);
    b.go(1.0);
    b.axis(PRESS, 0.0, 300.0);
    b.on(&[Out::TableRun, Out::OutfeedRun], true);
    b.go(3.0);
    assert_eq!(b.crash(), "Pallet đi ra khi màng chưa cắt hoặc còn trong kẹp");
    // A high load meets the plate, and one that stands aside meets the clamp.
    for (f, text) in [(Fault::High, "Tải đâm vào tấm ép"), (Fault::Shift, "Tải lệch quệt vào kẹp màng")] {
        let mut b = Bench { m: Wrapper::new(), axes: [0.0; 3], out: Bits::default(), r: Settings::default().recipe(&SPEC) };
        *b.m.faults() = 1 << f as u8;
        b.on(&[Out::InfeedRun, Out::TableRun], true);
        while b.m.on_table().is_none() && b.m.crash().is_none() {
            b.go(0.004);
        }
        b.on(&[Out::InfeedRun, Out::TableRun], false);
        b.go(1.0);
        b.axis(TABLE, 30.0, 10.0);
        assert_eq!(b.crash(), text);
    }
}

/// The film lies where the carriage is, and nowhere else.
#[test]
fn film_lies_where_the_carriage_was() {
    let mut b = Bench::new();
    b.press();
    b.on(&[Out::FilmFeed], true);
    b.axis(TABLE, 360.0 * 3.0, 60.0);
    let layers = |b: &Bench, z: f64| b.m.on_table().unwrap().layers((z / machine::BAND) as usize);
    assert_eq!((layers(&b, 10.0), layers(&b, 490.0), layers(&b, 510.0)), (3, 3, 0));
    b.on(&[Out::ClampOpen], true);
    // Two quick a rise leaves a gap: half a turn for the whole width.
    b.axis(CARRIAGE, 900.0, 500.0);
    b.axis(TABLE, 360.0 * 5.0, 60.0);
    assert_eq!((layers(&b, 490.0), layers(&b, 700.0), layers(&b, 910.0), layers(&b, 1390.0)), (3, 0, 2, 2));
    // Without the film unit the film tears.
    assert!(b.m.sensors().input(In::FilmOk));
    b.on(&[Out::FilmFeed], false);
    b.axis(TABLE, 360.0 * 5.0 + 30.0, 60.0);
    assert!(!b.m.sensors().input(In::FilmOk) && b.m.crash().is_none());
}

/// The clamp loses film that does not hold by itself, and a cut needs the clamp.
#[test]
fn clamp_and_cut() {
    let mut b = Bench::new();
    b.press();
    b.on(&[Out::FilmFeed], true);
    b.axis(TABLE, 200.0, 60.0);
    b.on(&[Out::ClampOpen], true);
    b.go(1.0);
    assert!(!b.m.sensors().input(In::FilmOk));

    for (up, caught) in [(0.0, true), (600.0, false)] {
        let mut b = Bench::new();
        b.press();
        b.on(&[Out::FilmFeed], true);
        b.axis(TABLE, 500.0, 60.0);
        b.on(&[Out::ClampOpen], true);
        b.axis(TABLE, 720.0, 60.0);
        b.axis(CARRIAGE, up, 300.0);
        b.on(&[Out::ClampOpen], false);
        b.go(1.0);
        // A cold wire does not cut.
        b.on(&[Out::Cutter], true);
        b.go(1.0);
        assert!(b.m.sensors().input(In::FilmOk) && !b.m.on_table().unwrap().tail);
        b.on(&[Out::WireHeat], true);
        b.go(1.0);
        assert_eq!((b.m.sensors().input(In::FilmOk), b.m.on_table().unwrap().tail), (caught, true));
        b.on(&[Out::Wiper], true);
        b.go(1.0);
        assert!(!b.m.on_table().unwrap().tail);
    }
}

/// Outputs, axes, actions and faults without any sense: no panic, and the machine
/// runs after it is cleared.
#[test]
fn random_outputs_never_panic() {
    let mut x = 1u64;
    let mut dice = move |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % n
    };
    for round in 0..40 {
        let mut b = Bench { m: Wrapper::new(), axes: [0.0; 3], out: Bits::default(), r: Settings::default().recipe(&SPEC) };
        for (v, e) in b.r.iter_mut().zip(SPEC.entries) {
            *v = e.range.0 + (e.range.1 - e.range.0) * dice(5) as f64 / 4.0;
        }
        b.r[set::Every] = 1.0;
        for _ in 0..400 {
            b.out = Bits(dice(1 << 32) as u32 | if round % 2 == 0 { 0b111 } else { 0 });
            if dice(9) == 0 {
                *b.m.faults() = dice(1 << 16) as u32;
            }
            if dice(20) == 0 {
                b.m.act(dice(4) as usize);
            }
            let i = dice(3) as usize;
            let to = dice(SPEC.axes[i].stroke as u64) as f64;
            let near = b.axes[i] + (to - b.axes[i]) * if round % 3 == 0 { 0.02 } else { 0.3 };
            b.axis(i, near, SPEC.axes[i].vel * 4.0);
            b.go(0.2);
            b.m.sensors();
            if b.m.crash().is_some() {
                b.m.clear();
            }
        }
    }
}

/// `cargo test --release wrapper::tests::pictures -- --ignored` draws moments that
/// the common test cannot reach.
#[test]
#[ignore]
fn pictures() {
    let mut g = Rig::new(&SPEC);
    g.start();
    g.until(60.0, |g| step(g) == 60);
    g.shot("wrapper-dark", 0, true);
    g.until(60.0, |g| step(g) == 90);
    g.run(6.0);
    g.shot("wrapper-down", 1, true);
    fault(&mut g, Fault::Tear, true);
    g.run(3.0);
    g.shot("wrapper-torn", 1, false);
    fault(&mut g, Fault::Tear, false);
    act(&mut g, 1);
    again(&mut g);
    g.until(200.0, |g| count(g, GOOD) == 1);
    g.run(3.0);
    g.shot("wrapper-out", 0, false);
    g.until(60.0, |g| step(g) == 50);
    g.run(1.5);
    g.shot("wrapper-first", 2, true);
}
