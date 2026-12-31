use super::machine::*;
use super::rig::Rig;
use super::*;

/// Numbers of the counters.
const SORTED: usize = 0;
const MISSORTED: usize = 1;
const UNREAD: usize = 2;
const REFUSED: usize = 3;
const LOST: usize = 4;
const UNKNOWN: usize = 5;

fn line(g: &Rig) -> &Line {
    let m: &dyn Machine = &*g.s.machine.machine;
    // SAFETY: the table makes no other machine than a `Line`.
    unsafe { &*(m as *const dyn Machine as *const Line) }
}

fn count(g: &Rig, k: usize) -> u32 {
    g.status().counters[k] as u32
}

fn started(values: &[(&str, f64)], lag: usize) -> Rig {
    let mut g = Rig::late(&SPEC, values, lag);
    g.start();
    g
}

/// No more parcels come, and all of them run into the chutes. Then the program
/// has counted what really happened.
#[track_caller]
fn run_out(g: &mut Rig) {
    *g.faults() |= 1 << fault::NO_PARCELS;
    g.until(90.0, |g| line(g).parcels.is_empty());
    g.run(0.5);
    let m = line(g);
    let in_chutes = m.landed[..6].iter().sum::<u32>();
    assert_eq!(count(g, SORTED) + count(g, MISSORTED), in_chutes, "{:?}", m.landed);
    let end = count(g, UNREAD) + count(g, REFUSED) + count(g, UNKNOWN);
    // Without a parcel that got lost, every one at the end has its reason.
    if count(g, LOST) == 0 {
        assert_eq!(end, m.landed[6], "{}", g.where_it_is());
    }
    *g.faults() &= !(1 << fault::NO_PARCELS);
}

/// Everything went where it belongs.
#[track_caller]
fn all_right(g: &Rig) {
    assert_eq!((line(g).wrong, count(g, MISSORTED), count(g, LOST), count(g, UNKNOWN)), (0, 0, 0, 0), "{}", g.where_it_is());
}

/// Runs until the machine stops by itself with this error, without a crash.
#[track_caller]
fn stops_with(g: &mut Rig, limit: f64, error: u16) {
    let end = g.t + limit;
    while g.status().error == 0 {
        g.run(0.02);
        assert!(g.t < end, "no error: {}", g.where_it_is());
    }
    g.run(1.0);
    assert_eq!((g.status().error, g.crash(), g.status().running), (error, None, false), "{}", g.where_it_is());
}

#[test]
fn the_program_knows_the_real_lengths() {
    let from = |x: f64| x - EYE_SCAN;
    assert_eq!(auto::EYE, [from(EYE_BED[0]), from(EYE_BED[1]), from(EYE_BED[2]), from(EYE_END)]);
    assert_eq!(auto::BED, BED.map(from));
    assert_eq!((auto::BED_LEN, auto::PULSE, auto::RAMP), (BED_LEN, PULSE, RAMP));
}

#[test]
fn production() {
    let mut g = started(&[], 0);
    g.until(60.0, |g| line(g).made() == 1);
    let (t, n) = (g.t, line(&g).made());
    g.until(400.0, |g| line(g).made() == n + 200);
    let rate = 200.0 * 3600.0 / (g.t - t);
    println!("{rate:.0} parcels per hour, {}", g.where_it_is());
    assert!(rate > 2700.0);
    run_out(&mut g);
    all_right(&g);
    assert!(line(&g).landed[..6].iter().all(|n| *n > 15), "{:?}", line(&g).landed);
    assert!(count(&g, UNREAD) > 0 && count(&g, REFUSED) < 6);
}

#[test]
fn late_commands_as_with_a_real_plc() {
    for (values, lag) in [(&[][..], 6), (&[("BeltVel", 1800.0), ("Gap", 1450.0), ("Longest", 600.0)], 6), (&[("BeltVel", 1000.0), ("Every", 2.0)], 3)] {
        let values: Vec<_> = values.iter().map(|(n, v)| (format!("f{n}"), *v)).collect();
        let values: Vec<_> = values.iter().map(|(n, v)| (n.as_str(), *v)).collect();
        let mut g = started(&values, lag);
        g.until(130.0, |g| line(g).made() == 50);
        run_out(&mut g);
        all_right(&g);
    }
}

#[test]
fn stop_and_start_at_any_moment() {
    for (button, lag) in [(STOP, 0), (0, 6)] {
        let mut g = started(&[], lag);
        for n in 0..60 {
            g.run(0.4 + 0.037 * (n * 7 % 23) as f64);
            if button == STOP {
                g.press(STOP);
            } else {
                g.s.machine.estop = true;
                g.run(0.1);
                assert_eq!(g.status().error, ERR_ESTOP);
                g.s.machine.estop = false;
            }
            g.run(0.3);
            let standing = line(&g).travel;
            g.run(0.05);
            assert!(!g.status().running && line(&g).travel == standing && g.d.iter().all(|d| d.vel.abs() < 0.01));
            if button != STOP {
                g.press(RESET);
            }
            g.press(START);
            g.sound();
        }
        assert!(line(&g).made() > 20);
        run_out(&mut g);
        all_right(&g);
    }
}

#[test]
fn unreadable_labels_go_to_the_end() {
    let mut g = started(&[], 0);
    *g.faults() = 1 << fault::LABEL;
    g.until(60.0, |g| line(g).landed[6] == 12);
    assert_eq!(line(&g).landed[..6], [0; 6]);
    run_out(&mut g);
    all_right(&g);
    assert_eq!(count(&g, UNREAD), line(&g).landed[6]);
}

#[test]
fn dead_scanner() {
    let mut g = started(&[], 0);
    g.run(20.0);
    *g.faults() = 1 << fault::SCANNER;
    stops_with(&mut g, 20.0, 24);
    *g.faults() = 0;
    g.press(RESET);
    g.press(START);
    run_out(&mut g);
    all_right(&g);
}

#[test]
fn full_chute() {
    let mut g = started(&[], 0);
    *g.faults() = 1 << fault::NO_WORKER;
    g.until(200.0, |g| count(g, REFUSED) >= 5);
    assert!(g.s.outputs().output(Out::LampLeft1));
    let n = line(&g).landed[0];
    g.until(60.0, |g| count(g, REFUSED) >= 9);
    assert!(line(&g).landed[0] <= n + 1);
    *g.faults() = 0;
    g.until(60.0, |g| line(g).landed[0] > n + 1);
    run_out(&mut g);
    all_right(&g);
}

/// Labels for one chute only, which is unloaded slowly: it fills up again and again.
#[test]
fn a_chute_never_gets_more_than_it_holds() {
    let mut g = started(&[("fTake", 8.0), ("fLongest", 600.0), ("fUnreadable", 0.0)], 6);
    // The end fills up as well, and the line waits for it.
    for _ in 0..60_000 {
        g.run(0.004);
        g.sound();
    }
    all_right(&g);
    assert!(count(&g, REFUSED) > 10);
}

#[test]
fn nobody_unloads_the_end() {
    let mut g = started(&[("fTake", 60.0), ("fUnreadable", 100.0)], 0);
    stops_with(&mut g, 200.0, 64);
}

#[test]
fn dead_eye_before_a_bed() {
    let mut g = started(&[], 0);
    g.run(20.0);
    *g.faults() = 1 << fault::EYE_BED;
    stops_with(&mut g, 30.0, 32);
    *g.faults() = 0;
    g.press(RESET);
    g.press(START);
    run_out(&mut g);
    all_right(&g);
}

#[test]
fn dead_eye_of_a_chute() {
    let mut g = started(&[], 0);
    g.run(20.0);
    *g.faults() = 1 << fault::EYE_CHUTE;
    stops_with(&mut g, 60.0, 61);
    *g.faults() = 0;
    g.press(RESET);
    g.press(START);
    g.run(20.0);
    g.sound();
    assert_eq!((count(&g, LOST), line(&g).wrong), (1, 0));
}

#[test]
fn dead_eye_of_the_metering_belt() {
    for at in [0.0, 0.4, 20.0, 20.5] {
        let mut g = started(&[], 0);
        g.run(at);
        *g.faults() = 1 << fault::EYE_METER;
        stops_with(&mut g, 30.0, 21);
        *g.faults() = 0;
        g.press(RESET);
        g.press(START);
        run_out(&mut g);
        assert_eq!(line(&g).wrong, 0);
    }
}

#[test]
fn dead_encoder() {
    for lag in [0, 6] {
        let mut g = started(&[], lag);
        g.run(20.0);
        *g.faults() = 1 << fault::ENCODER;
        stops_with(&mut g, 2.0, 11);
        *g.faults() = 0;
        g.press(RESET);
        g.press(START);
        // What was on the belt goes to the end, unless it was on a bed already.
        g.until(60.0, |g| line(g).made() > 60);
        run_out(&mut g);
        assert_eq!(line(&g).wrong, 0);
    }
}

#[test]
fn stuck_parcel() {
    for lag in [0, 6] {
        let mut g = started(&[], lag);
        g.run(20.0);
        *g.faults() = 1 << fault::STUCK;
        stops_with(&mut g, 20.0, 42);
        // Starting again without help leads to the same error.
        g.press(RESET);
        g.press(START);
        stops_with(&mut g, 5.0, 42);
        *g.faults() = 0;
        g.recover();
        g.until(60.0, |g| count(g, SORTED) > 40);
        assert_eq!(line(&g).wrong, 0);
    }
}

#[test]
fn no_parcels() {
    let mut g = started(&[], 0);
    g.run(10.0);
    *g.faults() = 1 << fault::NO_PARCELS;
    g.run(60.0);
    g.sound();
    assert!(line(&g).parcels.is_empty());
    *g.faults() = 0;
    let n = count(&g, SORTED);
    g.until(30.0, |g| count(g, SORTED) > n + 3);
}

/// Hands take parcels off and put others on. All are found out.
#[test]
fn parcels_taken_and_added() {
    let mut g = started(&[("fUnreadable", 0.0)], 0);
    for n in 0..25 {
        g.run(3.0 + 0.13 * (n % 9) as f64);
        g.sound();
        g.s.machine.machine.act(0);
    }
    run_out(&mut g);
    println!("{}", g.where_it_is());
    assert_eq!((count(&g, LOST), line(&g).wrong, count(&g, UNKNOWN)), (line(&g).taken, 0, 0));
    assert!(line(&g).taken > 20);

    let mut g = started(&[], 0);
    for n in 0..25 {
        g.run(3.0 + 0.13 * (n % 9) as f64);
        g.sound();
        g.s.machine.machine.act(1);
    }
    run_out(&mut g);
    println!("{} added {} wrong {}", g.where_it_is(), line(&g).added, line(&g).wrong);
    assert_eq!((line(&g).wrong, count(&g, MISSORTED), count(&g, LOST), count(&g, UNKNOWN)), (0, 0, 0, line(&g).added));
    assert!(line(&g).added > 20);
}

#[test]
fn drive_fault() {
    for k in 0..3 {
        let mut g = started(&[], 0);
        g.run(15.0 + 0.7 * k as f64);
        g.d[k].set_fault(crate::drive::ERR_USER);
        stops_with(&mut g, 1.0, ERR_AXIS);
        g.press(RESET);
        g.press(START);
        run_out(&mut g);
        all_right(&g);
    }
}

#[test]
fn blocked_wheels() {
    for k in 0..3 {
        let mut g = started(&[], 0);
        g.run(12.0);
        // The drive holds, but does not follow a new command in time.
        g.set("fSteerVel", 900.0);
        g.d[k].jam = true;
        let end = g.t + 60.0;
        while g.status().error == 0 && g.t < end {
            g.run(0.05);
            if g.d[k].power == crate::drive::Power::Fault {
                break;
            }
        }
        g.run(0.1);
        assert!([ERR_AXIS, 51 + k as u16].contains(&g.status().error) && g.crash().is_none(), "{:?} {}", g.crash(), g.where_it_is());
    }
}

/// The program on its own: `inp` stands for all sensors.
fn alone(seconds: f64, axes: [f64; 3], mut inp: impl FnMut(f64, Bits) -> Bits) -> u16 {
    let mut p: Box<dyn Program> = Box::new(st::Twin::new(&SPEC, 0));
    let (mut t, mut run, mut out) = (0.0, 0.0, Bits(0));
    while t < seconds && p.report()[1] == 0 {
        t += 0.004;
        run += if out.output(Out::MainBelt) { 1400.0 * 0.004 } else { 0.0 };
        let mut b = inp(t, out);
        b.set(ESTOP_OK, true);
        b.set(MACHINE_OK, true);
        b.set(START, t < 0.1);
        b.set(In::Pulse as u8, (run / PULSE) as u64 % 2 != 0);
        out = p.step(0.004, b, axes.map(|pos| Axis { pos, ready: true, moving: false }), &recipe()).0;
    }
    p.report()[1]
}

#[test]
fn errors_of_the_program_alone() {
    let with = |list: &[In]| {
        let mut b = Bits(0);
        list.iter().for_each(|i| b.set(*i as u8, true));
        b
    };
    // Wheels that never come to their angle.
    for k in 0..3 {
        let axes = [0, 1, 2].map(|i| if i == k { 10.0 } else { 0.0 });
        assert_eq!(alone(10.0, axes, |_, _| with(&[])), 51 + k as u16);
    }
    // A parcel that does not leave the metering belt, and one that gets lost behind it.
    assert_eq!(alone(20.0, [0.0; 3], |_, _| with(&[In::EyeMeter])), 20);
    assert_eq!(alone(20.0, [0.0; 3], |t, _| if t < 1.5 { with(&[In::EyeMeter]) } else { with(&[]) }), 22);
    // Nobody comes to the end of the line.
    assert_eq!(alone(20.0, [0.0; 3], |_, _| with(&[In::FullEnd])), 0);
    assert_eq!(alone(40.0, [0.0; 3], |_, _| with(&[In::FullEnd])), 64);
}

#[test]
fn corners_of_the_recipe() {
    let mut bad = 0;
    for n in 0..64 {
        let pick = |bit: u32, a: f64, b: f64| if n >> bit & 1 == 0 { a } else { b };
        let values = [
            ("fBeltVel", pick(0, 600.0, 1800.0)),
            ("fGap", pick(1, 800.0, 4000.0)),
            ("fSteerVel", pick(2, 100.0, 1200.0)),
            ("fSteerAcc", pick(3, 500.0, 30000.0)),
            ("fAngle", pick(4, 40.0, 48.0)),
            ("fLongest", pick(5, 200.0, 600.0)),
            ("fEvery", 0.3),
        ];
        let mut g = started(&values, 6 * (n % 2));
        g.run(if n & 1 == 0 { 25.0 } else { 15.0 });
        assert_eq!((g.crash(), line(&g).wrong), (None, 0), "{values:?} {}", g.where_it_is());
        match g.status().error {
            0 => {
                all_right(&g);
                assert!(line(&g).made() > 0, "{values:?} {}", g.where_it_is());
            }
            10 => bad += 1,
            _ => panic!("{values:?} {}", g.where_it_is()),
        }
    }
    assert!((8..56).contains(&bad), "{bad}");
}

#[test]
fn slowest_belt() {
    let mut g = started(&[("fBeltVel", 300.0), ("fGap", 800.0), ("fLongest", 600.0)], 6);
    g.until(80.0, |g| line(g).made() == 10);
    run_out(&mut g);
    all_right(&g);
}

/// A parcel vanishes right before the bed that is steered for it.
#[test]
fn parcel_taken_from_steered_wheels() {
    let mut g = started(&[], 0);
    let there = |g: &Rig| line(g).parcels.iter().position(|p| p.chute.is_none() && p.dest <= 2 && !p.unreadable && (-150.0..-100.0).contains(&p.at[0]));
    g.until(30.0, |g| there(g).is_some());
    let i = there(&g).unwrap();
    let mut m = line(&g).clone();
    m.parcels.remove(i);
    g.s.machine.machine = Box::new(m);
    stops_with(&mut g, 5.0, 61);
    g.press(RESET);
    g.press(START);
    run_out(&mut g);
    assert_eq!((line(&g).wrong, count(&g, LOST), count(&g, UNKNOWN)), (0, 1, 0));
}

/// The settings may change at any time.
#[test]
fn settings_change_on_the_run() {
    let mut g = started(&[("fGap", 1700.0)], 6);
    for n in 0..12 {
        g.run(6.0);
        g.set("fBeltVel", [1000.0, 1800.0, 1400.0][n % 3]);
        g.set("fSteerVel", [600.0, 1200.0][n % 2]);
        g.sound();
    }
    run_out(&mut g);
    assert_eq!(line(&g).wrong, 0);
}

#[test]
fn emptied_and_crashed() {
    let mut g = started(&[], 0);
    g.run(15.0);
    g.s.machine.clear();
    g.run(0.3);
    assert_eq!(g.status().error, ERR_CRASH);
    g.press(RESET);
    g.press(START);
    g.until(60.0, |g| count(g, SORTED) > 30);
    all_right(&g);
}

// ---- the mechanics alone ----

fn running() -> Bits {
    let mut out = Bits::default();
    for o in [Out::MainBelt, Out::Wheels1, Out::Wheels2, Out::Wheels3] {
        out.set(o as u8, true);
    }
    out
}

fn recipe() -> Vec<f64> {
    Settings::default().recipe(&SPEC)
}

/// Moves on until something breaks or `seconds` are over.
fn drive(m: &mut Line, out: Bits, axes: [f64; 3], seconds: f64) -> &'static str {
    let mut t = 0.0;
    while t < seconds && m.crash().is_none() {
        m.step(0.004, out, axes, &recipe());
        t += 0.004;
    }
    m.crash().unwrap_or("")
}

#[test]
fn wheels_carry_parcels_of_all_sizes_into_the_chutes() {
    for angle in [40.0, 48.0] {
        for vel in [300.0, 600.0, 1400.0, 1800.0] {
            for size in [[200.0, 150.0, 90.0], [200.0, 200.0, 90.0], [400.0, 400.0, 90.0], [600.0, 150.0, 90.0], [600.0, 400.0, 90.0]] {
                for (k, way) in [(0, 1.0), (1, -1.0)] {
                    let mut m = Line::with_parcel([-600.0, 20.0], size, vel);
                    let mut r = recipe();
                    r[set::BeltVel] = vel;
                    let mut touched = [0; 2];
                    for _ in 0..(1700.0 / vel / 0.004) as usize {
                        m.step(0.004, running(), [way * angle, 0.0, 0.0], &r);
                        m.at_edge(0).into_iter().zip(&mut touched).for_each(|(on, n)| *n += on as u32);
                    }
                    assert_eq!((m.crash(), m.parcels[0].chute, touched[1]), (None, Some(k), 0), "{size:?} {angle} {vel}");
                    assert!(size[0] < 600.0 || vel < 1000.0 || m.parcels[0].angle * way > 0.1, "{size:?} {angle} {vel}: turned {}", m.parcels[0].angle);
                }
            }
        }
    }
}

#[test]
fn crashes() {
    let size = [400.0, 300.0, 200.0];
    // Wheels that point only a little to the side.
    let mut m = Line::with_parcel([-600.0, 0.0], size, 1400.0);
    assert!(drive(&mut m, running(), [20.0, 0.0, 0.0], 5.0).starts_with("Kiện đâm vào mép máng"));
    // Wheels that turn while the parcel is half over them.
    let mut m = Line::with_parcel([-600.0, 0.0], size, 1400.0);
    assert_eq!(drive(&mut m, running(), [0.0; 3], 0.7), "");
    assert!(drive(&mut m, running(), [-45.0, 0.0, 0.0], 5.0).starts_with("Kiện đâm vào mép máng"));
    // A chute that is full up to its mouth.
    let size = [250.0, 200.0, 200.0];
    let mut m = Line::with_parcel([-600.0, 0.0], size, 1400.0);
    for _ in 0..40 {
        assert_eq!(m.crash(), None);
        m.put([-600.0, 0.0], size, 1400.0);
        m.cages.iter_mut().for_each(|c| c.swap = 1e9);
        if !drive(&mut m, running(), [45.0, 0.0, 0.0], 1.5).is_empty() {
            break;
        }
    }
    assert_eq!(m.crash(), Some("Kiện đâm vào kiện đang kẹt ở cửa máng"));
    // The belt runs on behind a parcel that is stuck.
    let size = [400.0, 300.0, 200.0];
    let mut m = Line::with_parcel([400.0, 0.0], size, 1400.0);
    m.put([-800.0, 0.0], size, 1400.0);
    *m.faults() |= 1 << fault::STUCK;
    assert_eq!(drive(&mut m, running(), [0.0; 3], 5.0), "Kiện sau đâm vào kiện đang kẹt trên băng");
    // Taken out of the way, everything runs again.
    m.clear();
    assert!(m.crash().is_none() && m.parcels.is_empty());
}

/// Wheels turned at the wrong time sort wrongly, and the machine knows it.
#[test]
fn a_wrong_turn_is_a_missort() {
    let mut m = Line::with_parcel([-600.0, 0.0], [300.0, 200.0, 200.0], 1400.0);
    m.parcels[0].dest = 6;
    assert_eq!(drive(&mut m, running(), [45.0, 0.0, 0.0], 3.0), "");
    assert_eq!((m.landed[0], m.wrong), (1, 1));
}

#[test]
fn random_commands_never_panic() {
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut dice = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let mut crashes = std::collections::BTreeSet::new();
    for round in 0..60 {
        let mut m = Line::new();
        let r: Vec<f64> = SPEC.entries.iter().map(|e| e.range.0 + (e.range.1 - e.range.0) * (dice() % 100) as f64 / 99.0).collect();
        *m.faults() = dice() as u32 & dice() as u32 & 0x1FF;
        let (mut out, mut axes) = (Bits(0), [0.0; 3]);
        for k in 0..5000 {
            if k % 100 == 0 {
                // Mostly on, so that parcels get far.
                out = Bits((dice() | dice() | if round % 2 == 0 { 0x7F } else { 0 }) as u32);
                axes = [0; 3].map(|_| match dice() % 8 {
                    0 => f64::NAN,
                    1 => 1e12,
                    n => (n as f64 - 4.0) * 20.0,
                });
                m.act(dice() as usize % 4);
            }
            if m.crash().is_none() {
                m.step(0.004, out, axes, &r);
            }
            m.sensors();
        }
        m.parcels.iter().for_each(|p| assert!(p.at[0].is_finite() && p.angle.is_finite()));
        crashes.extend(m.crash());
        m.clear();
        assert!(m.crash().is_none());
    }
    println!("{crashes:#?}");
    assert!(crashes.len() >= 2);
}

/// Prints the gaps that the scanner sees, to set `START_UP`.
#[test]
#[ignore]
fn gaps() {
    for (v, gap, lag) in [(600.0, 1000.0, 0), (1400.0, 1250.0, 0), (1400.0, 1250.0, 6), (1800.0, 1450.0, 0), (1800.0, 1450.0, 6)] {
        let mut g = started(&[("fBeltVel", v), ("fGap", gap), ("fLongest", 600.0)], lag);
        let (mut eye, mut off, mut gaps) = (true, 0.0, vec![]);
        for _ in 0..25_000 {
            g.run(0.004);
            g.sound();
            if eye != g.s.inputs().input(In::EyeScan) {
                eye = !eye;
                if eye { gaps.push(line(&g).travel[2] - off) } else { off = line(&g).travel[2] }
            }
        }
        gaps.remove(0);
        gaps.sort_by(f64::total_cmp);
        println!("{v} {gap} {lag}: {:.0?}, {}", [gaps[0], gaps[1], gaps[2], gaps[gaps.len() / 2], gaps[gaps.len() - 1]], gaps.len());
    }
}

/// Every sensor that is dead or stuck is found out, and no parcel goes astray.
#[test]
fn every_dead_sensor_is_found() {
    use In::*;
    let dead = [(EyeMeter, 21), (EyeScan, 22), (Pulse, 11), (EyeBed1, 31), (EyeBed2, 32), (EyeBed3, 33), (EyeEnd, 34), (InLeft1, 61), (InRight1, 61), (InLeft2, 62), (InRight2, 62), (InLeft3, 63), (InRight3, 63)];
    let dead = dead.into_iter().chain([(FullLeft1, 71), (FullRight2, 72), (FullLeft3, 73), (FullEnd, 74)]).collect::<Vec<_>>();
    let stuck = [(EyeMeter, 21), (EyeScan, 23), (EyeBed1, 41), (EyeBed2, 42), (EyeBed3, 43), (EyeEnd, 44), (FullEnd, 64), (InLeft1, 71), (InRight2, 72), (InLeft3, 73)];
    let list = dead.iter().map(|(i, e)| (*i, false, *e)).chain(stuck.iter().map(|(i, e)| (*i, true, *e)));
    for (i, on, error) in list {
        let mut m = Line::new();
        let mut p: Box<dyn Program> = Box::new(st::Twin::new(&SPEC, 0));
        let mut r = recipe();
        r[set::Unreadable] = 30.0;
        if i == FullLeft1 {
            *m.faults() = 1 << fault::NO_WORKER;
        }
        if i == FullEnd && !on {
            (r[set::Unreadable], r[set::Take]) = (100.0, 60.0);
        }
        let (mut pos, mut t) = ([0.0f64; 3], 0.0);
        while p.report()[1] == 0 && t < 90.0 {
            t += 0.004;
            let mut inp = m.sensors();
            inp.set(ESTOP_OK, true);
            inp.set(MACHINE_OK, true);
            inp.set(START, t < 0.1);
            if t > 8.0 {
                inp.set(i as u8, on);
            }
            let (out, goals) = p.step(0.004, inp, pos.map(|pos| Axis { pos, ready: true, moving: false }), &r);
            for (x, g) in pos.iter_mut().zip(goals.into_iter().flatten()) {
                *x += (g.pos - *x).clamp(-3.0, 3.0);
            }
            m.step(0.004, out, pos, &r);
            assert_eq!(m.crash(), None, "{i:?}");
        }
        assert_eq!((p.report()[1], m.wrong), (error, 0), "{i:?} {on} after {t:.1} s");
    }
}

/// Windows lets the simulation stand still for a moment and then catch up, while
/// the PLC goes on: it sees nothing new, and then a jump.
#[test]
fn hiccups_of_the_network() {
    for vel in [1400.0, 1800.0] {
        let mut m = Line::new();
        let mut p: Box<dyn Program> = Box::new(st::Twin::new(&SPEC, 3));
        let mut r = recipe();
        (r[set::BeltVel], r[set::Gap]) = (vel, 1600.0);
        let (mut pos, mut out, mut goals) = ([0.0f64; 3], Bits(0), None);
        for k in 0..18_000u32 {
            // Up to 40 ms, again and again.
            let sleep = if k % 40 == 0 { k / 40 % 11 } else { 0 };
            if k > 14_000 {
                *m.faults() = 1 << fault::NO_PARCELS;
            }
            let mut inp = m.sensors();
            inp.set(ESTOP_OK, true);
            inp.set(MACHINE_OK, true);
            inp.set(START, k < 20);
            for _ in 0..=sleep {
                (out, goals) = p.step(0.004, inp, pos.map(|pos| Axis { pos, ready: true, moving: false }), &r);
            }
            for _ in 0..=sleep {
                for (x, g) in pos.iter_mut().zip(goals.iter().flatten()) {
                    *x += (g.pos - *x).clamp(-3.6, 3.6);
                }
                m.step(0.004, out, pos, &r);
            }
            assert_eq!((m.crash(), p.report()[1]), (None, 0), "{k}");
        }
        let n = p.report();
        assert!(m.parcels.is_empty() && n[6] > 40, "{n:?}");
        assert_eq!((m.wrong, n[7], n[10], n[11]), (0, 0, 0, 0), "{n:?}");
    }
}

/// Any sensor may stick or fail at any time. Both programs always do the same,
/// and between them they report every error that the table knows.
#[test]
fn both_programs_agree_whatever_the_sensors_say() {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let mut dice = |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 8) % n
    };
    let mut errors = std::collections::BTreeSet::new();
    for round in 0..22 {
        let mut m = Line::new();
        let mut p: Box<dyn Program> = Box::new(st::Twin::new(&SPEC, 0));
        let mut r = recipe();
        // Long times are shorter here than on the machine.
        r[set::Take] = if round % 5 == 0 { 60.0 } else { 0.5 };
        r[set::Every] = 0.3;
        r[set::Longest] = 600.0;
        let mut pos = [0.0f64; 3];
        let (mut on, mut off, mut flicker) = (0u32, 0u32, 0u32);
        let (mut slow, mut last) = (3, 0);
        for k in 0..5000 {
            if k % 250 == 249 && dice(3) == 0 {
                // One sensor sticks, or all are well again.
                let bit = 1u32 << (5 + (if dice(2) == 0 { round } else { dice(25) }) % 25);
                (on, off, flicker) = match dice(9) {
                    0 | 1 => (0, 0, 0),
                    2 | 3 => (bit, 0, 0),
                    4 => (0, 0, bit),
                    _ => (0, bit, 0),
                };
                slow = dice(12);
                m.act(dice(6) as usize);
            }
            let mut inp = m.sensors();
            inp.0 = inp.0 & !0x1F & !off | on;
            inp.0 ^= if dice(3) == 0 { flicker } else { 0 };
            inp.set(ESTOP_OK, dice(4000) != 0);
            inp.set(MACHINE_OK, m.crash().is_none());
            inp.set(STOP, dice(3000) == 0);
            // After an error someone presses Reset, and takes everything out now and then.
            if last != 0 && dice(150) == 0 {
                if m.crash().is_some() || dice(4) == 0 {
                    m.clear();
                }
                inp.set(RESET, true);
            }
            inp.set(START, last == 0 && dice(50) == 0);
            let axes = [0, 1, 2].map(|i| Axis { pos: pos[i], ready: dice(20_000) != 0, moving: false });
            let (out, goals) = p.step(0.004, inp, axes, &r);
            last = p.report()[1];
            errors.insert(last);
            for i in 0..3 {
                if let Some(g) = goals.filter(|_| slow != i as u64) {
                    pos[i] += (g[i].pos - pos[i]).clamp(-3.6, 3.6);
                }
            }
            if m.crash().is_none() {
                m.step(0.004, out, pos, &r);
            }
        }
    }
    assert!(errors.len() > 12, "{errors:?}");
}
