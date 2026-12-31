use super::auto::*;
use super::machine::{Load, Store};
use super::rig::Rig;
use super::*;
use crate::cell::st::Twin;
use crate::drive::{ERR_USER, Power};

const STORED: usize = 0;
const FETCHED: usize = 1;
const STOCK: usize = 2;
const DOUBLES: usize = 3;
const RETURNED: usize = 4;
const MISMATCHES: usize = 5;

/// Short trips, much work and small stocks.
const QUICK: &[(&str, f64)] = &[
    ("fEvery", 1.0),
    ("fTakeTime", 0.5),
    ("fTargetA", 1.0),
    ("fTargetB", 1.0),
    ("fTargetC", 1.0),
    ("fXVel", 3000.0),
    ("fXAcc", 5000.0),
    ("fZVel", 1500.0),
    ("fZAcc", 5000.0),
    ("fForkVel", 2000.0),
    ("fForkAcc", 8000.0),
];

fn count(g: &Rig, k: usize) -> u16 {
    g.status().counters[k]
}
fn step(g: &Rig) -> u16 {
    g.status().steps[0]
}
/// A copy of the mechanics, to look inside. The table knows them only as a `Machine`.
fn store(g: &Rig) -> Store {
    let copy = g.s.machine.machine.copy();
    // Every machine of this table is a `Store`.
    unsafe { *Box::from_raw(Box::into_raw(copy) as *mut Store) }
}
fn in_bins(g: &Rig) -> usize {
    store(g).bins.iter().flatten().count()
}
/// Runs until the program stops with the error `code`; nothing may break.
#[track_caller]
fn stops_with(g: &mut Rig, limit: f64, code: u16) {
    let end = g.t + limit;
    while g.status().error == 0 {
        g.run(0.02);
        assert!(g.t < end, "no error in {}", g.where_it_is());
    }
    assert_eq!((g.status().error, g.crash()), (code, None), "{}", g.where_it_is());
    assert!(!g.status().running);
}
fn go_on(g: &mut Rig) {
    g.press(RESET);
    g.press(START);
}
/// Two more totes go out without trouble, and the map fits the racks at the end.
#[track_caller]
fn works(g: &mut Rig) {
    let n = count(g, FETCHED);
    g.until(200.0, |g| count(g, FETCHED) >= n + 2);
    g.until(30.0, |g| step(g) == 0);
    assert_eq!(count(g, STOCK) as usize, in_bins(g), "{}", g.where_it_is());
}

#[test]
fn a_run_with_the_default_recipe() {
    let mut g = Rig::new(&SPEC);
    g.start();
    let mut before: Vec<Load> = Vec::new();
    let mut times = Vec::new();
    while count(&g, FETCHED) < 30 {
        let n = (count(&g, FETCHED), count(&g, STOCK));
        g.until(60.0, |g| (count(g, FETCHED), count(g, STOCK)) != n);
        let m = store(&g);
        let now: Vec<Load> = m.bins.iter().flatten().copied().collect();
        // Whatever left a bin was the oldest of its kind.
        for t in before.iter().filter(|t| !now.iter().any(|o| o.id == t.id)) {
            assert!(now.iter().all(|o| o.kind != t.kind || o.id > t.id), "{t:?} went before an older one");
        }
        assert_eq!(count(&g, STOCK) as usize, now.len());
        before = now;
        if count(&g, FETCHED) != n.0 {
            times.push(g.t);
        }
    }
    let each = (times[29] - times[9]) / 20.0;
    println!("first out after {:.0} s, then one in and one out every {each:.1} s", times[0]);
    assert!(each < 14.0);
    let s = g.status().counters;
    assert!(s[DOUBLES] >= 25 && s[RETURNED] == 0 && s[MISMATCHES] == 0, "{s:?}");
    assert_eq!(s[STORED] - s[FETCHED], s[STOCK] + m_on_fork(&g));
    assert!((18..=20).contains(&s[STOCK]), "{s:?}");
}

/// A fetched tote that is still on the fork.
fn m_on_fork(g: &Rig) -> u16 {
    (store(g).held.is_some() && matches!(g.status().steps[1], 2 | 3)) as u16
}

#[test]
fn late_commands_as_with_a_real_plc() {
    for lag in [3, 6, 10] {
        let mut g = Rig::late(&SPEC, QUICK, lag);
        g.start();
        g.until(400.0, |g| count(g, FETCHED) == 15);
        g.s.machine.machine.act(0);
        g.s.machine.machine.act(1);
        g.until(400.0, |g| count(g, FETCHED) == 25);
        for k in 0..12 {
            g.run(1.3 + 0.31 * k as f64);
            g.press(STOP);
            g.press(START);
        }
        works_with_strangers(&mut g);
    }
    let mut g = Rig::late(&SPEC, &[], 6);
    g.start();
    g.until(300.0, |g| count(g, FETCHED) == 5);
}

#[test]
fn stop_and_start_at_any_moment() {
    let mut g = Rig::with(&SPEC, QUICK);
    g.start();
    g.until(100.0, |g| count(g, FETCHED) == 3);
    for n in 0..110 {
        g.run(0.6 + 0.057 * n as f64 % 4.0);
        g.press(STOP);
        g.run(0.6);
        g.sound();
        assert!(!g.status().running && g.d.iter().all(|d| d.vel.abs() < 0.01));
        g.press(START);
    }
    works(&mut g);
    assert_eq!(count(&g, MISMATCHES), 0);
}

#[test]
fn emergency_stop_at_any_moment() {
    let mut g = Rig::with(&SPEC, QUICK);
    g.start();
    g.until(100.0, |g| count(g, FETCHED) == 3);
    for n in 0..70 {
        g.run(0.5 + 0.083 * n as f64 % 5.0);
        g.s.machine.estop = true;
        g.run(0.8);
        assert_eq!((g.status().error, g.crash()), (ERR_ESTOP, None));
        assert!(g.d.iter().all(|d| d.vel.abs() < 0.01));
        g.s.machine.estop = false;
        g.press(START);
        assert!(!g.status().running, "an error needs a reset first");
        go_on(&mut g);
    }
    works(&mut g);
    assert_eq!(count(&g, MISMATCHES), 0);
}

#[test]
fn a_drive_fault_in_every_step() {
    for axis in 0..3 {
        for at in [10, 30, 40, 50, 60, 80, 90, 100] {
            let mut g = Rig::with(&SPEC, QUICK);
            g.start();
            g.until(100.0, |g| count(g, FETCHED) == 1);
            g.until(100.0, |g| step(g) == at);
            g.run(0.1);
            g.d[axis].set_fault(ERR_USER);
            g.run(1.5);
            assert_eq!((g.status().error, g.d[axis].power, g.crash()), (ERR_AXIS, Power::Fault, None), "axis {axis}, step {at}");
            g.press(RESET);
            g.run(0.5);
            g.press(START);
            works(&mut g);
        }
    }
}

fn started(faults: u32) -> Rig {
    let mut g = Rig::with(&SPEC, QUICK);
    g.start();
    g.until(100.0, |g| count(g, FETCHED) == 2);
    *g.faults() = faults;
    g
}

/// Every fault stops the machine with its own error, again and again until it is gone.
#[test]
fn faults_stop_the_machine_until_they_are_mended() {
    for (bit, code) in [(0, ERR_INFEED), (1, ERR_FULL), (2, ERR_NOT_CENTRED), (3, ERR_SLIPPED), (4, ERR_EYE_BLIND), (5, ERR_EYE_STUCK), (6, ERR_NO_TOTE), (7, ERR_INFEED)] {
        for wait in [0.0, 2.3] {
            let mut g = started(0);
            g.run(wait);
            *g.faults() = 1 << bit;
            // On the way with a tote the sensor on the fork is missed at once.
            let code = if bit == 6 && matches!(step(&g), 50 | 60 | 70) { ERR_TOTE_LOST } else { code };
            stops_with(&mut g, 130.0, code);
            go_on(&mut g);
            let limit = g.t + 90.0;
            while g.status().error == 0 {
                g.run(0.05);
                assert!(g.t < limit, "fault {bit} went by: {}", g.where_it_is());
            }
            assert_eq!(g.crash(), None, "fault {bit}: {}", g.where_it_is());
            *g.faults() = 0;
            if bit == 3 {
                g.s.machine.machine.act(2);
            }
            go_on(&mut g);
            works(&mut g);
            assert_eq!(count(&g, MISMATCHES), 0, "fault {bit}: nothing was lost");
        }
    }
}

#[test]
fn a_slipped_tote_must_be_put_right_first() {
    let mut g = started(1 << 3);
    stops_with(&mut g, 60.0, ERR_SLIPPED);
    *g.faults() = 0;
    go_on(&mut g);
    stops_with(&mut g, 60.0, ERR_SLIPPED);
    g.s.machine.machine.act(2);
    go_on(&mut g);
    works(&mut g);
}

/// Nobody takes totes away: storing goes on until the warehouse is full. Nothing breaks.
#[test]
fn totes_without_a_code_go_out_again_and_no_supply_is_no_error() {
    let mut g = started(1 << 8);
    let n = count(&g, RETURNED);
    g.until(120.0, |g| count(g, RETURNED) == n + 4);
    *g.faults() = 0;
    works(&mut g);
    *g.faults() = 1 << 9;
    g.run(60.0);
    g.sound();
    assert_eq!((step(&g), g.status().steps[1]), (0, 0));
    // Asked for less, it fetches without storing.
    g.set("fTargetA", 0.0);
    g.set("fTargetB", 0.0);
    g.set("fTargetC", 0.0);
    g.until(60.0, |g| count(g, STOCK) == 0);
    g.run(10.0);
    assert_eq!(in_bins(&g), 0);
    *g.faults() = 0;
    works(&mut g);
}

#[test]
fn totes_that_come_and_go_by_hand_are_noticed() {
    let mut g = started(0);
    for _ in 0..35 {
        g.s.machine.machine.act(0);
    }
    g.until(400.0, |g| count(g, FETCHED) == 6);
    for _ in 0..8 {
        (0..4).for_each(|_| g.s.machine.machine.act(1));
        g.run(5.0);
        (0..4).for_each(|_| g.s.machine.machine.act(0));
        g.run(7.0);
        g.sound();
    }
    assert!(count(&g, MISMATCHES) >= 3 && count(&g, RETURNED) >= 1, "{}", g.where_it_is());
    // Bins that nobody looked into may still hold a strange tote.
    let n = count(&g, FETCHED);
    g.until(200.0, |g| count(g, FETCHED) == n + 5);
    let strange = |g: &Rig| store(g).bins.iter().flatten().filter(|t| t.kind == 0).count();
    assert!(in_bins(&g) - strange(&g) <= count(&g, STOCK) as usize + 1);
}

/// All bins are taken by strangers: the program finds out, and brings all of them out.
#[test]
fn a_warehouse_full_of_strange_totes() {
    let mut g = started(0);
    for _ in 0..BINS {
        g.s.machine.machine.act(0);
    }
    assert!(in_bins(&g) >= BINS - 2);
    g.until(400.0, |g| count(g, STOCK) as usize >= BINS - 3);
    g.until(3000.0, |g| store(g).bins.iter().flatten().all(|t| t.kind != 0));
    works(&mut g);
}

/// With a high target and a small warehouse the oldest tote makes room.
#[test]
fn a_full_warehouse() {
    let values: Vec<_> = QUICK.iter().map(|&(n, v)| (n, if n.starts_with("fTarget") { 24.0 } else { v })).collect();
    let mut g = Rig::with(&SPEC, &values);
    for _ in 0..12 {
        g.s.machine.machine.act(0);
    }
    g.start();
    // Strangers keep coming in, so the bins run out below the targets.
    let mut full = false;
    for _ in 0..900 {
        g.run(1.0);
        g.sound();
        if count(&g, STOCK) < BINS as u16 {
            g.s.machine.machine.act(0);
        }
        full |= count(&g, STOCK) >= BINS as u16 - 1;
    }
    assert!(full, "{}", g.where_it_is());
}

/// The program was changed or the PLC started anew: the map is empty, but the racks
/// are not, and the fork may be anywhere.
#[test]
fn a_new_program_in_a_running_machine() {
    for n in 0..24 {
        let mut g = started(0);
        g.run(n as f64 * 0.37);
        g.s.set_auto(false);
        g.run(0.5);
        g.s.set_auto(true);
        g.start();
        works_with_strangers(&mut g);
    }
}
#[track_caller]
fn works_with_strangers(g: &mut Rig) {
    let n = count(g, FETCHED);
    g.until(200.0, |g| count(g, FETCHED) >= n + 2);
}

/// One trouble after the other, at any time, with commands that come late. None of
/// them may break the machine or lose a tote.
#[test]
fn a_long_day() {
    for seed in 1..=3 {
        long_day(seed);
    }
}
fn long_day(seed: u32) {
    println!("seed {seed}");
    let mut x = seed.wrapping_mul(0x9E37_79B9) | 1;
    let mut next = move |n: u32| {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x % n
    };
    let mut g = Rig::late(&SPEC, QUICK, seed as usize % 7);
    ["fTargetA", "fTargetB", "fTargetC"].map(|n| g.set(n, (next(6)) as f64));
    g.start();
    for _ in 0..25 {
        g.run(1.0 + next(2000) as f64 / 100.0);
        let bit = next(12);
        match bit {
            // With blind eyes a strange tote cannot be seen, so these come alone.
            0..=9 if bit != 4 || in_bins(&g) == count(&g, STOCK) as usize => {
                *g.faults() = 1 << bit;
                g.run(1.0 + next(4000) as f64 / 100.0);
                if next(2) == 0 {
                    go_on(&mut g);
                    g.run(1.0 + next(1000) as f64 / 100.0);
                }
                *g.faults() = 0;
                g.s.machine.machine.act(2);
            }
            4 | 10 => {
                g.press(STOP);
                (0..next(6)).for_each(|_| g.s.machine.machine.act(1));
            }
            _ => {
                g.s.machine.estop = true;
                g.run(0.3);
                (0..next(12)).for_each(|_| g.s.machine.machine.act(0));
                g.s.machine.estop = false;
            }
        }
        g.run(0.1);
        assert_eq!(g.crash(), None, "seed {seed}, trouble {bit}: {}", g.where_it_is());
        if !g.status().running {
            go_on(&mut g);
        }
    }
    // A wait that began during the last trouble may still run out.
    g.run(10.0);
    if !g.status().running {
        go_on(&mut g);
    }
    let n = count(&g, FETCHED);
    ["fTargetA", "fTargetB", "fTargetC"].map(|n| g.set(n, 1.0));
    g.until(300.0, |g| count(g, FETCHED) >= n + 5);
    // The map is wrong only where someone meddled and nobody has looked since.
    let known = store(&g).bins.iter().flatten().filter(|t| t.kind != 0).count();
    assert!(known <= count(&g, STOCK) as usize, "seed {seed}: {known} totes, {}", g.where_it_is());
}

#[test]
fn crash_and_clear_at_any_moment() {
    for n in 0..12 {
        let mut g = started(0);
        g.run(n as f64 * 0.71);
        g.s.machine.clear();
        g.run(0.3);
        assert_eq!((g.status().error, g.crash()), (ERR_CRASH, None));
        g.recover();
        assert_eq!(count(&g, STOCK), 0);
        works(&mut g);
    }
}

#[test]
fn corners_of_the_recipe() {
    let all = |f: fn(&Entry) -> f64| -> Vec<(&'static str, f64)> { set::LIST.iter().filter(|e| ["Nhịp", "Tốc độ"].contains(&e.section)).map(|e| (e.var, f(e))).collect() };
    // Slow, and fast.
    let mut slow = all(|e| e.range.0);
    slow.extend([("fTargetA", 0.0), ("fTargetB", 0.0), ("fTargetC", 0.0)]);
    let mut g = Rig::with(&SPEC, &slow);
    g.start();
    g.until(900.0, |g| count(g, FETCHED) == 1);
    let mut fast = all(|e| e.range.1);
    fast.extend([("fEvery", 1.0), ("fTakeTime", 0.5), ("fTargetA", 0.0), ("fTargetB", 2.5), ("fTargetC", 0.0)]);
    let mut g = Rig::with(&SPEC, &fast);
    g.start();
    g.until(200.0, |g| count(g, FETCHED) == 10);
    // A reach within its range works in every bin.
    for reach in [690.0, 750.0] {
        let mut g = Rig::with(&SPEC, &[QUICK, &[("fReach", reach), ("fFirstX", 7.0), ("fFirstZ", 107.0), ("fStationZ", 493.0)]].concat());
        g.start();
        g.until(400.0, |g| count(g, FETCHED) == 8);
    }
}

/// Wrong places end in an error before anything breaks.
#[test]
fn wrong_places_give_an_error() {
    for (values, code) in [
        (&[("fFirstX", 100.0), ("fPitchX", 540.0)][..], ERR_STROKE),
        (&[("fFirstZ", 200.0), ("fPitchZ", 420.0)], ERR_STROKE),
        (&[("fFirstZ", 0.0)], ERR_STROKE),
        (&[("fFirstX", -100.0)], ERR_NOT_AT_BIN),
        (&[("fFirstX", 9.0)], ERR_NOT_AT_BIN),
        (&[("fStationZ", 511.0)], ERR_NOT_AT_BIN),
        (&[("fStationZ", 400.0)], ERR_NOT_AT_BIN),
        (&[("fPitchX", 500.0)], ERR_NOT_AT_BIN),
        (&[("fPitchX", 540.0)], ERR_STROKE),
        (&[("fPitchX", 525.0)], ERR_NOT_AT_BIN),
        (&[("fPitchZ", 380.0)], ERR_NOT_AT_BIN),
        (&[("fFirstZ", 130.0)], ERR_NOT_AT_BIN),
    ] {
        // Enough stock to need the third column.
        let mut g = Rig::with(&SPEC, &[QUICK, &[("fTargetA", 9.0), ("fTargetB", 9.0), ("fTargetC", 9.0)], values].concat());
        g.start();
        if g.status().error == 0 {
            stops_with(&mut g, 120.0, code);
        }
        assert_eq!((g.status().error, g.crash()), (code, None), "{values:?}");
        // Taught anew, it goes on from where it stands.
        for (n, _) in values {
            let e = set::LIST.iter().find(|e| e.var == *n).unwrap();
            g.set(n, e.default);
        }
        ["fTargetA", "fTargetB", "fTargetC"].map(|n| g.set(n, 1.0));
        go_on(&mut g);
        works(&mut g);
    }
}

// ---- the mechanics by hand ----

/// Moves the axes one after the other as fast as they are, without a program.
struct Hand {
    m: Store,
    at: [f64; 3],
    out: Bits,
}

impl Hand {
    fn new(at: [f64; 3]) -> Hand {
        let mut h = Hand { m: Store::new(), at, out: Bits::default() };
        h.wait(0.004);
        h
    }
    fn wait(&mut self, seconds: f64) {
        let r = Settings::default().recipe(&SPEC);
        for _ in 0..(seconds / 0.004).ceil() as u32 {
            if self.m.crash.is_none() {
                self.m.step(0.004, self.out, self.at, &r);
            }
        }
    }
    fn to(&mut self, axis: usize, goal: f64) -> &mut Hand {
        while self.at[axis] != goal && self.m.crash.is_none() {
            self.at[axis] += (goal - self.at[axis]).clamp(-5.0, 5.0);
            self.wait(0.004);
        }
        self
    }
    fn on(&self, i: In) -> bool {
        self.m.sensors().input(i)
    }
    fn tote(&mut self, bin: usize) -> &mut Hand {
        self.m.bins[bin] = Some(Load { id: 1, kind: 1, x: 0.0, y: 0.0 });
        self
    }
    #[track_caller]
    fn breaks(&self, words: &str) {
        assert!(self.m.crash.is_some_and(|c| c.contains(words)), "{:?}, not {words}", self.m.crash);
    }
    #[track_caller]
    fn whole(&self) {
        assert_eq!(self.m.crash, None);
    }
}

/// Column 3 and level 2 of the high rack: bin 12, with X 1040 and Z 500.
const BIN: usize = 12;
const LOW: [f64; 3] = [1040.0, 475.0, 0.0];
const HIGH: f64 = 530.0;

#[test]
fn the_fork_picks_up_and_sets_down() {
    let mut h = Hand::new(LOW);
    h.tote(BIN);
    assert!(h.on(In::BinFar) && !h.on(In::BinNear) && h.on(In::ForkCentred) && h.on(In::LevelLow) && h.on(In::AtColumn));
    h.to(FORK, 720.0).to(Z, HIGH);
    assert!(h.on(In::ToteOnFork) && h.on(In::LevelHigh) && !h.on(In::CarriageClear) && h.m.bins[BIN].is_none());
    h.to(FORK, 0.0);
    assert!(h.on(In::CarriageClear) && !h.on(In::BinFar));
    // Over to the low rack, first column: bin 68 counted from 0.
    h.to(FORK, -720.0).to(Z, 475.0).to(FORK, 0.0).whole();
    assert!(h.m.held.is_none() && h.m.bins[FAR_BINS + NEAR_COLUMNS].is_some() && h.on(In::BinNear));
}

#[test]
fn every_wrong_move_breaks_something() {
    let new = || {
        let mut h = Hand::new(LOW);
        h.tote(BIN);
        h
    };
    let loaded = || {
        let mut h = new();
        h.to(FORK, 720.0).to(Z, HIGH).to(FORK, 0.0).whole();
        h
    };
    new().to(FORK, 720.0).to(X, 1300.0).breaks("Cẩu chạy ngang khi càng còn thò ra, càng đâm vào cột kệ");
    new().to(X, 1200.0).to(FORK, 720.0).breaks("Càng thò ra lệch cột");
    new().to(FORK, 720.0).to(Z, 300.0).breaks("Bàn nâng chạy khi càng còn thò ra");
    new().to(Z, 420.0).to(FORK, 720.0).breaks("Càng thò ra sai độ cao, đâm vào thanh ngang");
    new().to(Z, 560.0).to(FORK, 720.0).breaks("Càng đâm vào thùng");
    new().to(FORK, 500.0).to(Z, HIGH).breaks("thùng bị lật");
    loaded().to(FORK, 720.0).to(X, 1300.0).breaks("Cẩu chạy ngang khi");
    loaded().to(X, 1090.0).to(FORK, 720.0).breaks("Đưa thùng vào lệch cột");
    loaded().to(FORK, 720.0).to(Z, 700.0).breaks("thanh ngang");
    loaded().to(Z, 475.0).to(FORK, 720.0).breaks("vào quá thấp");
    loaded().to(FORK, 400.0).to(Z, 475.0).breaks("rơi xuống lối đi");
    loaded().tote(BIN).to(FORK, 720.0).breaks("ô đã có thùng");
    // At the conveyors.
    let mut h = Hand::new([0.0, 475.0, 0.0]);
    h.to(FORK, -720.0).to(X, 200.0).breaks("càng đâm vào khung băng tải");
    let mut h = Hand::new([0.0, 420.0, 0.0]);
    h.to(FORK, -720.0).breaks("sai độ cao, đâm vào khung băng tải");
    let mut h = Hand::new([0.0, 475.0, 0.0]);
    h.to(FORK, -720.0).to(Z, 300.0).breaks("Bàn nâng chạy khi càng còn thò ra, càng đâm vào khung băng tải");
    let mut h = Hand::new([100.0, 475.0, 0.0]);
    h.to(FORK, -720.0).breaks("lệch tâm băng tải");
    // A tote runs against the fork, and against another one on it.
    let mut h = Hand::new([0.0, 530.0, 0.0]);
    h.out = Bits(3);
    h.to(FORK, -720.0).wait(12.0);
    h.breaks("Càng đâm vào thùng");
    let mut h = loaded();
    h.to(X, 0.0);
    h.out = Bits(3);
    h.wait(12.0);
    h.to(FORK, -720.0).breaks("thùng trên băng tải");
    // A slipped tote.
    let mut h = loaded();
    h.m.held.as_mut().unwrap().y = 110.0;
    assert!(!h.on(In::CarriageClear));
    h.to(X, 1300.0).breaks("Thùng nhô khỏi bàn nâng, đâm vào kệ khi cẩu chạy");
    let mut h = loaded();
    h.m.held.as_mut().unwrap().y = 110.0;
    h.to(Z, 700.0).breaks("Thùng nhô khỏi bàn nâng");
    let mut h = loaded();
    h.m.held.as_mut().unwrap().y = 110.0;
    h.to(Z, 300.0).breaks("Thùng nhô khỏi bàn nâng");
}

#[test]
fn random_outputs_and_axes_never_panic() {
    let mut x = 1u32;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x
    };
    let spec: Vec<_> = set::LIST.iter().map(|e| e.range).collect();
    let mut crashes = 0;
    for round in 0..300 {
        let mut m = Store::new();
        let mut at = [0.0, 475.0, 0.0f64];
        let mut goal = at;
        let mut out = Bits::default();
        let r: Vec<f64> = spec.iter().map(|(a, b)| a + (b - a) * (next() % 1000) as f64 / 999.0).collect();
        for _ in 0..3000 {
            match next() % 400 {
                0..=3 => out = Bits(next()),
                4..=8 => goal[FORK] = [0.0, 720.0, -720.0, next() as f64 % 1500.0 - 750.0][next() as usize % 4],
                9..=11 => goal[X] = (next() % 11) as f64 * PITCH_X - PITCH_X,
                12..=15 => goal[Z] = (next() % 6) as f64 * PITCH_Z + [75.0, 130.0, 0.0][next() as usize % 3],
                16 => m.act(next() as usize % 4),
                17 => *m.faults() = next() & next() & next(),
                18 if next() % 8 == 0 => m.clear(),
                19 if round % 10 == 0 => at = [f64::NAN, f64::INFINITY, -1e300],
                _ => {}
            }
            for i in 0..3 {
                at[i] = if at[i].is_finite() { at[i] + (goal[i] - at[i]).clamp(-8.0, 8.0) } else { goal[i] };
            }
            if m.crash().is_none() {
                m.step(0.004, out, at, &r);
            } else {
                crashes += 1;
                m.clear();
            }
            m.sensors();
        }
    }
    assert!(crashes > 100, "{crashes}");
}

/// Sensors that lie at random: both programs do the same in every branch, and reach
/// every step and every error.
#[test]
fn both_programs_agree_on_nonsense() {
    let mut x = 77u32;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x
    };
    let mut seen = std::collections::BTreeSet::new();
    for round in 0..60u32 {
        let mut p = Twin::new(&SPEC, 0);
        let mut r = Settings::default().recipe(&SPEC);
        r[set::TargetA] = (next() % 3) as f64;
        r[set::TargetB] = (next() % 3) as f64;
        let mut axes = [Axis { pos: 0.0, ready: true, moving: false }; 3];
        let mut goal = [0.0; 3];
        // Sensors as they should be for most of the time, with some that lie for long.
        let (mut lie, mut force) = (0u32, 0u32);
        let mut bits = Bits::default();
        for k in 0..9000u32 {
            if next() % 500 == 0 {
                (lie, force) = (if next() % 3 == 0 { 0 } else { 1 << (next() % 27) & !0x1F }, next());
            }
            let v = p.report();
            let (at, fork) = (v[2], axes[2].pos);
            if next() % 20 == 0 {
                bits = Bits(next());
            }
            let mut b = Bits((bits.0 & 0x7FF) | 0x18);
            b.set(START, next() % 200 == 0 || k < 5);
            b.set(STOP, next() % 2000 == 0);
            b.set(RESET, next() % 300 == 0);
            if next() % 4000 == 0 {
                b.set(MACHINE_OK, false);
            }
            let odd = round % 2 == 1 && next() % 400 == 0;
            b.set(In::AtPickup as u8, v[4] == 10 && next() % 100 != 0 || v[4] == 20);
            b.set(In::AtDrop as u8, matches!(at, 90 | 100) || v[5] == 10 && k % 300 < 100);
            b.set(In::OutPassed as u8, v[5] == 10 && k % 300 > 80 && k % 300 < 200 || v[5] == 20);
            b.set(In::ToteOnFork as u8, matches!(at, 40 | 50 | 60 | 70 | 80) || at >= 200 && k % 2000 > 1000);
            b.set(In::ForkCentred as u8, fork.abs() < 1.0);
            b.set(In::CarriageClear as u8, fork.abs() < 60.0);
            b.set(In::BinFar as u8, matches!(at, 20 | 110) ^ odd || at == 200);
            b.set(In::BinNear as u8, matches!(at, 20 | 110) ^ odd || at == 200);
            b.set(In::AtColumn as u8, true);
            b.set(In::LevelLow as u8, matches!(at, 20 | 90));
            b.set(In::LevelHigh as u8, matches!(at, 40 | 70));
            b = Bits(b.0 & !lie | force & lie);
            let (_, g) = p.step(0.02, b, axes, &r);
            goal = g.map_or(goal, |g| g.map(|g| g.pos));
            for i in 0..3 {
                let way = (goal[i] - axes[i].pos).clamp(-150.0, 150.0);
                axes[i] = Axis { pos: axes[i].pos + way, ready: next() % 30000 != 0, moving: way != 0.0 };
                if lie == 1 << 26 {
                    axes[i] = Axis { moving: false, pos: 3.0, ..axes[i] };
                }
            }
            seen.insert((0, p.report()[2]));
            seen.insert((1, p.report()[1]));
        }
    }
    let steps: Vec<u16> = seen.iter().filter(|s| s.0 == 0).map(|s| s.1).collect();
    let errors: Vec<u16> = seen.iter().filter(|s| s.0 == 1).map(|s| s.1).collect();
    println!("{steps:?} {errors:?}");
    for s in [0, 5, 10, 20, 30, 40, 45, 47, 50, 60, 70, 80, 90, 100, 105, 110, 200, 210] {
        assert!(steps.contains(&s) && !crane_text(s).is_empty(), "step {s}");
    }
    for e in SPEC.errors.iter().filter(|e| e.0 != ERR_STROKE) {
        assert!(errors.contains(&e.0), "error {}", e.0);
    }
}

/// Pictures while a tote goes into a bin: `cargo test storage::tests::look -- --ignored`.
#[test]
#[ignore]
fn look() {
    let mut g = Rig::new(&SPEC);
    g.start();
    g.until(600.0, |g| count(g, DOUBLES) == 14 && step(g) == 80 && g.status().steps[1] == 1);
    g.run(0.35);
    for k in 0..4 {
        g.shot(&format!("storage-{k}"), k, false);
        g.shot(&format!("storage-dark-{k}"), k, true);
    }
}
