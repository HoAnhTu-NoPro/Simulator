//! The flying saw in space, drawn with the blocks and tubes of the palletizer.

use super::machine::{BUNDLE_WAY, FEEDER, LEFT_EYE, PULLER, Piece, ROLL_TIME, Saw};
use super::*;
use crate::gui::{BLACK, BLUE, DARK, GREY, IO_HIGH, ORANGE, STEEL, YELLOW, rgb};
use eframe::egui::Color32 as Color;
use std::f64::consts::{PI, TAU};

const PIPE: Color = rgb(0xB4C6D4);
const BAD: Color = rgb(0xE0453A);
const BLADE: Color = rgb(0xEDF1F5);

/// Underside of the pipe, and radius of the blade.
const BASE: f64 = 900.0;
const RADIUS: f64 = 175.0;
/// Top of the rails of the carriage, and their middles in Y.
const RAIL: f64 = 520.0;
const RAIL_Y: f64 = 250.0;
/// Rollers that sink while the carriage is above them, up to `BED_END`.
const ROLL: f64 = 34.0;
const BED_END: f64 = 1330.0;
/// Middle of the measuring wheel, and its radius.
const WHEEL: (f64, f64) = (-480.0, 55.0);
/// Rail of the length eye in Y and Z.
const EYE_RAIL: [f64; 2] = [450.0, 1130.0];
/// Bin of the bundle in Y, and its floor. The scrap goes to the other side.
const BIN: ([f64; 2], f64) = ([-860.0, -470.0], 300.0);
const SCRAP: [f64; 2] = [330.0, 720.0];
/// Enclosures of the I/O modules, in the order of the table: low corner and width.
const IO_BOX: [(Point, f64); 3] = [([-1180.0, -430.0, 170.0], 260.0), ([-60.0, -430.0, 60.0], 260.0), ([1720.0, -430.0, 170.0], 280.0)];
/// Near corner of the control cabinet.
const CABINET: [f64; 2] = [-1500.0, 620.0];

fn lamp(on: bool) -> Color {
    if on { rgb(0xFF3020) } else { rgb(0x2E7D32) }
}

pub fn names(m: &Saw, _s: &Shown) -> Vec<(Point, &'static str)> {
    let x = m.axes[0];
    let head = BASE + 2.0 * RADIUS - m.axes[1];
    let mut list = vec![
        ([-2300.0, -330.0, 1100.0], "Máy cán ống"),
        ([-900.0, -160.0, 1080.0], "Bộ kéo ống"),
        ([WHEEL.0, -40.0, BASE + m.dia + WHEEL.1], "Bánh đo"),
        ([x - 200.0, -300.0, RAIL + 60.0], "Bàn cưa"),
        ([x, -60.0, head + 100.0], "Lưỡi cưa"),
        ([x + 150.0, -150.0, BASE + 30.0], "Kẹp ống"),
        ([m.eye_x(), 0.0, 1180.0], "Mắt đo chiều dài"),
        ([1600.0, -120.0, BASE - 20.0], "Bàn lăn ra"),
        ([2700.0, -90.0, BASE - 30.0], "Máng lật"),
        ([2950.0, -640.0, BIN.1 + 120.0], "Máng bó ống"),
        ([3000.0, SCRAP[0], 600.0], "Thùng ống loại"),
        ([CABINET[0] + 300.0, CABINET[1], 1700.0], "Tủ điều khiển"),
    ];
    for (k, (at, w)) in SPEC.modules.iter().zip(IO_BOX) {
        list.push(([at[0] + w / 2.0, at[1], at[2] + IO_HIGH / 2.0], k.name));
    }
    list
}

pub fn draw(m: &Saw, c: &mut Scene, s: &Shown) {
    c.grid(s.dark, 500.0);
    let below = [
        ([-2640.0, FEEDER], [-330.0, 380.0]),
        ([FEEDER, -300.0], [-120.0, 120.0]),
        ([-330.0, BED_END], [-300.0, 480.0]),
        ([BED_END, TILT[1] + 40.0], [-150.0, 150.0]),
        ([TILT[0] + 50.0, TILT[1]], [BIN.0[0] - 60.0, BIN.0[1]]),
        ([TILT[0] + 50.0, TILT[1]], SCRAP),
        ([CABINET[0], CABINET[0] + 600.0], [CABINET[1], CABINET[1] + 400.0]),
    ];
    c.shadows(&below, s.dark, 45.0);
    line(m, c, s);
    bed(m, c);
    carriage(m, c, s);
    length_eye(m, c, s);
    table(m, c, s);
    tilting(m, c, s);
    bins(m, c);
    pipe(c, m.end.unwrap_or(FEEDER).max(FEEDER), m.front, [0.0, BASE + m.dia / 2.0], m.dia, PIPE);
    for p in &m.pieces {
        let held = p.front() > TILT[1] - 25.0;
        let k = if held { m.tilt } else { 0.0 };
        pipe(c, p.tail, p.front(), [-70.0 * k, BASE + m.dia / 2.0 + 60.0 * k.abs()], m.dia, if p.ok { PIPE } else { BAD });
    }
    c.control_cabinet(CABINET, s.lamps());
    for ((at, w), state) in IO_BOX.into_iter().zip(&s.modules) {
        c.io_module(at, w, *state);
    }
}

/// A piece of pipe along X with its middle at `at`; the ends look hollow.
fn pipe(c: &mut Scene, from: f64, to: f64, [y, z]: [f64; 2], dia: f64, color: Color) {
    if to - from < 1.0 {
        return;
    }
    c.tube([from, y, z], [to, y, z], dia / 2.0, color);
    for (a, b) in [(from - 0.6, from), (to, to + 0.6)] {
        c.tube([a, y, z], [b, y, z], dia * 0.38, BLACK);
    }
}

/// Feeder, puller, measuring wheel and the two eyes of the line.
fn line(m: &Saw, c: &mut Scene, s: &Shown) {
    let top = BASE + m.dia;
    c.block([-2640.0, FEEDER], [-320.0, 380.0], [80.0, 1500.0], STEEL);
    c.block([-2620.0, FEEDER - 20.0], [-300.0, 360.0], [0.0, 80.0], DARK);
    c.block([-2640.0, FEEDER], [-326.0, -320.0], [1340.0, 1430.0], BLUE);
    c.block([-2560.0, -2180.0], [-328.0, -320.0], [720.0, 1220.0], rgb(0x35556E));
    c.block([-2110.0, -2000.0], [-328.0, -320.0], [820.0, 1120.0], GREY);
    c.block([FEEDER, FEEDER + 25.0], [-110.0, 110.0], [BASE - 80.0, BASE + 180.0], DARK);
    c.tube([-2450.0, 30.0, 1500.0], [-2450.0, 30.0, 1660.0], 110.0, BLUE);

    // Beam that carries the parts of the line.
    c.block([FEEDER, -360.0], [-60.0, 60.0], [560.0, 660.0], STEEL);
    for x in [-1700.0, -1250.0, -560.0] {
        c.legs(x, [-120.0, 120.0], 560.0);
        c.block([x - 40.0, x + 40.0], [-120.0, 120.0], [560.0, 600.0], STEEL);
    }
    for x in [-1560.0, -1290.0, -560.0] {
        v_roller(c, x, BASE, m.travel, 660.0);
    }
    // The puller: a track above the pipe and one below.
    let (x0, x1, r) = (PULLER - 470.0, PULLER, 62.0);
    for (z, way) in [(BASE - r, 1.0), (top + r, -1.0)] {
        for x in [x0 + r, x1 - r] {
            c.drum([x, -55.0, z], [x, 55.0, z], r, DARK, Some(way * m.travel / r));
        }
        for up in [r - 9.0, -r] {
            c.block([x0 + r, x1 - r], [-55.0, 55.0], [z + up, z + up + 9.0], BLACK);
        }
        let mut k = (way * m.travel).rem_euclid(70.0);
        while k < x1 - x0 - 2.0 * r - 25.0 {
            let z = if way > 0.0 { z - r - 5.0 } else { z + r };
            c.block([x0 + r + k, x0 + r + k + 25.0], [-55.0, 55.0], [z, z + 5.0], GREY);
            k += 70.0;
        }
        c.block([x0 + r, x1 - r], [58.0, 95.0], [z - 45.0, z + 45.0], YELLOW);
        c.tube([x1 - r, 95.0, z], [x1 - r, 290.0, z], 50.0, BLUE);
        c.tube([x1 - r, 290.0, z], [x1 - r, 310.0, z], 44.0, DARK);
    }
    for x in [x0 + 90.0, x1 - 130.0] {
        c.block([x, x + 40.0], [95.0, 130.0], [600.0, top + 230.0], STEEL);
    }
    c.block([x0 + 60.0, x1 - 60.0], [20.0, 130.0], [top + 200.0, top + 240.0], STEEL);
    c.tube([(x0 + x1) / 2.0, 40.0, top + 95.0], [(x0 + x1) / 2.0, 40.0, top + 200.0], 22.0, GREY);

    // Measuring wheel on an arm with its encoder.
    let (x, r) = WHEEL;
    let z = top + r;
    c.drum([x, -12.0, z], [x, 12.0, z], r, ORANGE, Some(-m.travel / r));
    c.tube([x, -16.0, z], [x, 70.0, z], 9.0, GREY);
    c.tube([x, 24.0, z], [x, 78.0, z], 27.0, BLACK);
    c.block([x - 14.0, x + 100.0], [78.0, 92.0], [z - 14.0, z + 14.0], GREY);
    c.block([x + 80.0, x + 110.0], [70.0, 100.0], [600.0, z + 20.0], STEEL);
    eye(c, LEFT_EYE, 80.0, BASE + m.dia / 2.0, s.inputs.input(In::PipeLeft));
    // Behind the nose of the carriage in its waiting place.
    eye(c, SAW_EYE - 25.0, 80.0, BASE + m.dia / 2.0, s.inputs.input(In::PipeAtSaw));
}

/// A light barrier across the pipe on two posts.
fn eye(c: &mut Scene, x: f64, half: f64, z: f64, on: bool) {
    for y in [-half, half] {
        c.block([x - 11.0, x + 11.0], [y - 13.0, y + 13.0], [z - 18.0, z + 18.0], BLACK);
        c.block([x - 6.0, x + 6.0], [y - 6.0, y + 6.0], [600.0, z - 18.0], GREY);
        c.glow([x - 9.0, x + 9.0], [y - 10.0, y + 10.0], [z + 18.0, z + if on { 34.0 } else { 26.0 }], lamp(on));
    }
    let (r, color) = if on { (4.0, rgb(0xFF2A1A)) } else { (1.8, rgb(0xC05048)) };
    c.glow([x - r, x + r], [13.0 - half, half - 13.0], [z - r, z + r], color);
}

/// Roller with raised rims on a stand; `top` is where the pipe lies.
fn v_roller(c: &mut Scene, x: f64, top: f64, travel: f64, foot: f64) {
    let z = top - ROLL;
    c.drum([x, -50.0, z], [x, 50.0, z], ROLL, GREY, Some(travel / ROLL));
    for y in [[-62.0, -50.0], [50.0, 62.0]] {
        c.drum([x, y[0], z], [x, y[1], z], ROLL + 14.0, DARK, Some(travel / ROLL));
    }
    for y in [[-78.0, -66.0], [66.0, 78.0]] {
        c.block([x - 14.0, x + 14.0], y, [foot, z + 12.0], STEEL);
    }
}

/// Bed with the rails of the carriage and the rollers that sink below it.
fn bed(m: &Saw, c: &mut Scene) {
    let (x0, x1) = (-330.0, BED_END);
    for y in [-RAIL_Y, RAIL_Y] {
        c.block([x0, x1], [y - 45.0, y + 45.0], [RAIL - 130.0, RAIL - 30.0], STEEL);
        c.block([x0 + 20.0, x1 - 20.0], [y - 14.0, y + 14.0], [RAIL - 30.0, RAIL], GREY);
        for x in [x0 + 10.0, x1 - 30.0] {
            c.block([x, x + 20.0], [y - 25.0, y + 25.0], [RAIL - 30.0, RAIL + 45.0], ORANGE);
        }
    }
    for x in [x0 + 60.0, (x0 + x1) / 2.0, x1 - 60.0] {
        c.legs(x, [-RAIL_Y, RAIL_Y], RAIL - 130.0);
        c.block([x - 40.0, x + 40.0], [-RAIL_Y + 45.0, RAIL_Y - 45.0], [RAIL - 130.0, RAIL - 70.0], STEEL);
    }
    // Rack that the pinion of the carriage runs on.
    let mut x = x0 + 30.0;
    while x < x1 - 40.0 {
        c.block([x, x + 14.0], [-RAIL_Y - 56.0, -RAIL_Y - 45.0], [RAIL - 62.0, RAIL - 40.0], DARK);
        x += 28.0;
    }
    let mut x = 370.0;
    while x < BED_END - 30.0 {
        let near = ((x - m.axes[0]).abs() - NOSE - 45.0).clamp(0.0, 70.0) / 70.0;
        v_roller(c, x, BASE - 400.0 * (1.0 - near), m.rolled, RAIL - 230.0 - 60.0 * (1.0 - near));
        x += 230.0;
    }
    c.block([300.0, BED_END], [-40.0, 40.0], [180.0, 235.0], STEEL);
}

/// The carriage with its motor, the clamps, and the saw head on its column.
fn carriage(m: &Saw, c: &mut Scene, s: &Shown) {
    let [x, down, _] = m.axes;
    let plate = RAIL + 60.0;
    for y in [-RAIL_Y, RAIL_Y] {
        for k in [-200.0, 120.0] {
            c.block([x + k, x + k + 80.0], [y - 34.0, y + 34.0], [RAIL - 18.0, RAIL + 22.0], DARK);
        }
    }
    c.block([x - NOSE, x + NOSE], [-310.0, 310.0], [RAIL + 22.0, plate], YELLOW);
    // Servo motor with its gear, below the front edge.
    c.block([x - 215.0, x - 115.0], [-375.0, -310.0], [RAIL - 60.0, plate], DARK);
    c.tube([x - 165.0, -375.0, RAIL + 5.0], [x - 165.0, -560.0, RAIL + 5.0], 46.0, BLUE);
    c.tube([x - 165.0, -560.0, RAIL + 5.0], [x - 165.0, -585.0, RAIL + 5.0], 41.0, BLACK);

    // Clamps on both sides of the cut: a bed, and jaws from the front and the back.
    let shut = m.clamp;
    let reach = m.dia / 2.0 + 45.0 * (1.0 - shut);
    for a in [x - 200.0, x + 60.0] {
        let along = [a, a + 140.0];
        c.block([a + 20.0, a + 120.0], [-60.0, 60.0], [plate, BASE - 26.0], STEEL);
        c.block(along, [-110.0, 110.0], [BASE - 26.0, BASE - 2.0], GREY);
        for k in [-1.0, 1.0] {
            let span = |p: f64, q: f64| if k > 0.0 { [p, q] } else { [-q, -p] };
            c.block(along, span(reach, reach + 26.0), [BASE + 1.0, BASE + m.dia.max(40.0)], ORANGE);
            c.block([a + 58.0, a + 82.0], span(reach + 26.0, 168.0), [BASE + 14.0, BASE + 34.0], STEEL);
            c.block([a + 35.0, a + 105.0], span(150.0, 235.0), [BASE - 12.0, BASE + 58.0], BLACK);
            c.block([a + 45.0, a + 95.0], span(100.0, 235.0), [BASE - 50.0, BASE - 12.0], STEEL);
        }
    }
    let ok = s.inputs.input(In::ClampClosed);
    c.glow([x + 95.0, x + 165.0], [-238.0, -235.0], [BASE + 10.0, BASE + 34.0], if ok { rgb(0x30FF60) } else { rgb(0x1F5230) });

    // Column with the slide of the blade.
    let hub = BASE + BLADE_GAP + RADIUS - down;
    c.block([x - 95.0, x + 95.0], [215.0, 305.0], [plate, 1720.0], STEEL);
    for k in [-70.0, 50.0] {
        c.block([x + k, x + k + 20.0], [203.0, 215.0], [plate + 220.0, 1700.0], GREY);
    }
    c.block([x - 95.0, x + 95.0], [205.0, 315.0], [1720.0, 1745.0], DARK);
    c.block([x - 50.0, x + 50.0], [215.0, 305.0], [1745.0, 1790.0], YELLOW);
    c.tube([x, 260.0, 1790.0], [x, 260.0, 1960.0], 44.0, BLUE);
    c.tube([x, 260.0, 1960.0], [x, 260.0, 1982.0], 39.0, BLACK);
    c.block([x - 85.0, x + 85.0], [183.0, 203.0], [hub - 90.0, hub + 170.0], YELLOW);
    c.block([x - 85.0, x - 32.0], [-45.0, 183.0], [hub - 45.0, hub + 45.0], DARK);
    // Motor of the blade beside it.
    c.tube([x - 85.0, 0.0, hub], [x - 300.0, 0.0, hub], 70.0, BLUE);
    c.tube([x - 300.0, 0.0, hub], [x - 325.0, 0.0, hub], 62.0, BLACK);
    blade(m, c, x, hub);
    if m.cutting {
        sparks(m, c, x, hub);
    }
}

/// Toothed blade across the pipe, under a guard that covers its upper half.
fn blade(m: &Saw, c: &mut Scene, x: f64, hub: f64) {
    const TEETH: usize = 24;
    let at = |a: f64, r: f64, x: f64| [x, r * a.cos(), hub + r * a.sin()];
    c.drum([x - 1.5, 0.0, hub], [x + 1.5, 0.0, hub], RADIUS - 24.0, if m.broken { rgb(0x8A6A60) } else { BLADE }, None);
    for k in 0..TEETH {
        // A broken blade has lost a part of its rim.
        if m.broken && k % 7 > 3 {
            continue;
        }
        let a = m.turn + k as f64 * TAU / TEETH as f64;
        let step = TAU / TEETH as f64;
        let ring = |x| [at(a, RADIUS - 28.0, x), at(a + step, RADIUS - 28.0, x), at(a + 0.8 * step, RADIUS - 20.0, x), at(a + 0.05 * step, RADIUS, x)];
        let (l, r) = (ring(x - 2.0), ring(x + 2.0));
        c.side(l, BLADE);
        c.side([r[3], r[2], r[1], r[0]], BLADE);
    }
    // Slots and marks show that it turns.
    for k in 0..5 {
        let a = m.turn + k as f64 * TAU / 5.0;
        let ring = |x| [at(a, 60.0, x), at(a + 0.2, 60.0, x), at(a + 0.1, RADIUS - 40.0, x), at(a, RADIUS - 40.0, x)];
        let (l, r) = (ring(x - 5.0), ring(x + 5.0));
        c.side(l, DARK);
        c.side([r[3], r[2], r[1], r[0]], DARK);
    }
    c.tube([x - 85.0, 0.0, hub], [x + 9.0, 0.0, hub], 32.0, DARK);
    c.tube([x + 9.0, 0.0, hub], [x + 16.0, 0.0, hub], 14.0, STEEL);
    let n = 10;
    for k in 0..n {
        let (a, b) = (PI * k as f64 / n as f64, PI * (k + 1) as f64 / n as f64);
        let ring = |r: f64, x0: f64, x1: f64| [at(a, r, x0), at(a, r, x1), at(b, r, x1), at(b, r, x0)];
        let ([p0, p1, p2, p3], [q0, q1, q2, q3]) = (ring(RADIUS + 8.0, x - 26.0, x + 26.0), ring(RADIUS + 20.0, x - 26.0, x + 26.0));
        c.body([p0, p1, p2, p3, q0, q1, q2, q3], ORANGE);
        // Its cheek on the side of the motor.
        let ([p0, p1, p2, p3], [q0, q1, q2, q3]) = (ring(20.0, x - 26.0, x - 20.0), ring(RADIUS + 8.0, x - 26.0, x - 20.0));
        c.body([p0, p1, p2, p3, q0, q1, q2, q3], ORANGE);
    }
}

/// Sparks fly off to the front where the teeth leave the pipe.
fn sparks(m: &Saw, c: &mut Scene, x: f64, hub: f64) {
    let z = (hub - RADIUS + 25.0).max(BASE + 5.0);
    for k in 0..40 {
        let a = (k as f64 * 0.618 + m.turn / TAU * 3.0).rem_euclid(1.0);
        let spread = ((k * 23 % 40) as f64 / 40.0 - 0.5) * 2.0;
        let (far, fall) = (60.0 + 330.0 * a, 40.0 * a - 330.0 * a * a + 40.0 * spread * a);
        let r = 7.0 * (1.15 - a);
        let color = if a < 0.35 { rgb(0xFFE24A) } else if a < 0.7 { rgb(0xFF9A1E) } else { rgb(0xEE4B12) };
        let (px, py, pz) = (x + 60.0 * spread * a, -far, z + fall);
        // Marks keep their full colour, so they shine.
        c.mark([px - r, px + r], [py - 4.0 * r, py + 4.0 * r], pz, color);
    }
}

/// The length eye hangs over the pipe from a slide on its own rail.
fn length_eye(m: &Saw, c: &mut Scene, s: &Shown) {
    let [y, z] = EYE_RAIL;
    let (x0, x1) = (EYE_ZERO - 90.0, EYE_ZERO + 1090.0);
    c.block([x0, x1], [y - 35.0, y + 35.0], [z - 80.0, z], STEEL);
    c.block([x0 + 10.0, x1 - 10.0], [y - 10.0, y + 10.0], [z, z + 12.0], GREY);
    for x in [x0 + 45.0, x1 - 45.0] {
        c.block([x - 35.0, x + 35.0], [y - 35.0, y + 35.0], [0.0, z - 80.0], STEEL);
        c.block([x - 65.0, x + 65.0], [y - 65.0, y + 65.0], [0.0, 12.0], GREY);
    }
    c.block([x1, x1 + 30.0], [y - 40.0, y + 40.0], [z - 80.0, z + 10.0], YELLOW);
    c.tube([x1 + 30.0, y, z - 35.0], [x1 + 170.0, y, z - 35.0], 34.0, BLUE);
    c.tube([x1 + 170.0, y, z - 35.0], [x1 + 188.0, y, z - 35.0], 30.0, BLACK);
    let x = m.eye_x();
    c.block([x - 45.0, x + 45.0], [y - 50.0, y + 50.0], [z + 12.0, z + 40.0], DARK);
    c.block([x - 12.0, x + 12.0], [-15.0, y - 40.0], [z + 14.0, z + 38.0], GREY);
    let on = s.inputs.input(In::LengthEye);
    c.block([x - 20.0, x + 20.0], [-22.0, 22.0], [z - 50.0, z + 14.0], BLACK);
    c.glow([x - 16.0, x + 16.0], [-18.0, 18.0], [z + 38.0, z + if on { 66.0 } else { 52.0 }], lamp(on));
    let low = if on { BASE + m.dia } else { BASE - 60.0 };
    let (r, color) = if on { (4.0, rgb(0xFF2A1A)) } else { (2.0, rgb(0xE05048)) };
    c.glow([x - r, x + r], [-r, r], [low, z - 50.0], color);
}

/// Fixed rollers between the bed and the tilting table, and under the table.
fn table(m: &Saw, c: &mut Scene, s: &Shown) {
    let end = TILT[1];
    for y in [[-140.0, -95.0], [95.0, 140.0]] {
        c.block([BED_END, end + 30.0], y, [BASE - 130.0, BASE - 40.0], STEEL);
    }
    for x in [BED_END + 60.0, 2000.0, 2870.0, end - 40.0] {
        c.legs(x, [-117.0, 117.0], BASE - 130.0);
    }
    let mut x = BED_END + 60.0;
    while x < end - 40.0 {
        v_roller(c, x, BASE, m.rolled, BASE - 90.0);
        x += 200.0;
    }
    // Motor with the chain cover of the rollers.
    c.block([BED_END + 20.0, 2080.0], [140.0, 165.0], [BASE - 115.0, BASE - 55.0], YELLOW);
    c.tube([1560.0, 165.0, BASE - 85.0], [1560.0, 330.0, BASE - 85.0], 55.0, BLUE);
    c.tube([1560.0, 330.0, BASE - 85.0], [1560.0, 350.0, BASE - 85.0], 48.0, BLACK);
    let z = BASE + m.dia / 2.0;
    low_eye(c, TILT_EYE, z, s.inputs.input(In::TiltEntry));
    low_eye(c, end - 20.0, z, s.inputs.input(In::PieceAtEnd));
    // End stop, and the gauge that looks for the other end of the piece.
    c.block([end + 1.0, end + 26.0], [-70.0, 70.0], [BASE - 60.0, BASE + 110.0], ORANGE);
    c.block([end + 26.0, end + 60.0], [-140.0, 140.0], [BASE - 130.0, BASE + 40.0], STEEL);
}

fn low_eye(c: &mut Scene, x: f64, z: f64, on: bool) {
    for y in [-128.0, 128.0] {
        c.block([x - 12.0, x + 12.0], [y - 13.0, y + 13.0], [z - 20.0, z + 20.0], BLACK);
        c.block([x - 6.0, x + 6.0], [y - 6.0, y + 6.0], [BASE - 40.0, z - 20.0], GREY);
        c.glow([x - 10.0, x + 10.0], [y - 11.0, y + 11.0], [z + 20.0, z + if on { 40.0 } else { 30.0 }], lamp(on));
    }
    let (r, color) = if on { (4.0, rgb(0xFF2A1A)) } else { (1.8, rgb(0xC05048)) };
    c.glow([x - r, x + r], [-115.0, 115.0], [z - r, z + r], color);
}

/// Arms that lift the piece off the rollers and tip it to one side.
fn tilting(m: &Saw, c: &mut Scene, s: &Shown) {
    let (sin, cos) = (-0.62 * m.tilt).sin_cos();
    let lift = 60.0 * m.tilt.abs();
    let at = |x: f64, y: f64, up: f64| [x, y * cos + up * sin, BASE - 14.0 + lift - y * sin + up * cos];
    for k in 0..5 {
        let x = TILT[0] + 145.0 + 300.0 * k as f64;
        let (a, b) = (x - 16.0, x + 16.0);
        let body = |y0: f64, y1: f64, z0: f64, z1: f64| [at(a, y0, z0), at(b, y0, z0), at(b, y1, z0), at(a, y1, z0), at(a, y0, z1), at(b, y0, z1), at(b, y1, z1), at(a, y1, z1)];
        c.body(body(-92.0, 92.0, -26.0, 0.0), ORANGE);
        c.block([x - 9.0, x + 9.0], [-9.0, 9.0], [BASE - 330.0, BASE - 30.0 + lift], GREY);
        c.block([x - 28.0, x + 28.0], [-28.0, 28.0], [BASE - 430.0, BASE - 170.0], BLACK);
        // Skids to both sides.
        skid(c, x, [-150.0, BASE - 25.0], [BIN.0[1] - 15.0, 640.0]);
        skid(c, x, [150.0, BASE - 25.0], [SCRAP[0] + 15.0, 660.0]);
    }
    // Beam under the lower ends of the skids, on the stakes of the bin.
    c.block([TILT[0] + 60.0, TILT[1]], [BIN.0[1], BIN.0[1] + 40.0], [560.0, 612.0], STEEL);
    c.block([TILT[0] + 110.0, TILT[1] - 120.0], [-45.0, 45.0], [BASE - 480.0, BASE - 430.0], STEEL);
    let ok = s.inputs.input(In::LengthOk);
    let x = TILT[1] - 400.0;
    c.block([x - 60.0, x + 60.0], [150.0, 190.0], [BASE + 110.0, BASE + 190.0], BLACK);
    c.block([x - 10.0, x + 10.0], [165.0, 180.0], [BASE - 60.0, BASE + 110.0], GREY);
    c.glow([x - 45.0, x + 45.0], [146.0, 150.0], [BASE + 130.0, BASE + 170.0], if ok { rgb(0x30FF60) } else { rgb(0x1F5230) });
}

/// A sloping bar from the table down to a bin; both ends in Y and Z.
fn skid(c: &mut Scene, x: f64, [y0, z0]: [f64; 2], [y1, z1]: [f64; 2]) {
    let (a, b) = (x + 40.0, x + 58.0);
    let ([yl, zl], [yr, zr]) = if y0 < y1 { ([y0, z0], [y1, z1]) } else { ([y1, z1], [y0, z0]) };
    let level = |up: f64| [[a, yl, zl + up], [b, yl, zl + up], [b, yr, zr + up], [a, yr, zr + up]];
    let ([p, q, r, s], [t, u, v, w]) = (level(-32.0), level(0.0));
    c.body([p, q, r, s, t, u, v, w], GREY);
}

/// Middle of pipe `k` in a heap between two walls, in Y and Z.
fn heap(k: usize, [y0, y1]: [f64; 2], floor: f64, dia: f64) -> [f64; 2] {
    let wide = (((y1 - y0) / dia).floor() as usize).max(2);
    let (mut row, mut left) = (0, k);
    // Every second row has one less.
    while left >= wide - row % 2 {
        left -= wide - row % 2;
        row += 1;
    }
    let y = y0 + (y1 - y0 - wide as f64 * dia) / 2.0 + dia * (left as f64 + 0.5 + 0.5 * (row % 2) as f64);
    [y, floor + dia * (0.5 + 0.866 * row as f64)]
}

fn bins(m: &Saw, c: &mut Scene) {
    let ([y0, y1], floor) = BIN;
    let [x0, x1] = [TILT[0] + 60.0, TILT[1] + 10.0];
    let sunk = if m.bin_way > 0.0 { 1.0 } else { 0.0 };
    // Two chains carry the bundle to the front.
    for x in [x0 + 260.0, x1 - 260.0] {
        let y = [y0 - BUNDLE_WAY - 40.0, y1 + 40.0];
        c.block([x - 45.0, x + 45.0], y, [floor - 110.0, floor - 14.0], STEEL);
        c.block([x - 18.0, x + 18.0], y, [floor - 14.0, floor], DARK);
        for y in [y[0] + 60.0, (y[0] + y[1]) / 2.0, y[1] - 60.0] {
            c.block([x - 35.0, x + 35.0], [y - 35.0, y + 35.0], [0.0, floor - 110.0], STEEL);
        }
        let mut k = m.bin_way.rem_euclid(120.0);
        while k < y[1] - y[0] - 20.0 {
            c.block([x - 24.0, x + 24.0], [y[1] - k - 14.0, y[1] - k], [floor, floor + 5.0], GREY);
            k += 120.0;
        }
        c.tube([x + 45.0, y[0] + 60.0, floor - 62.0], [x + 190.0, y[0] + 60.0, floor - 62.0], 45.0, BLUE);
    }
    // Stakes on both sides; those in front sink before the bundle leaves.
    for x in [x0 + 130.0, (x0 + x1) / 2.0, x1 - 130.0] {
        c.block([x - 18.0, x + 18.0], [y1, y1 + 30.0], [0.0, 560.0], STEEL);
        c.block([x - 18.0, x + 18.0], [y0 - 30.0, y0], [0.0, 610.0 - 330.0 * sunk], ORANGE);
    }
    let tube = |c: &mut Scene, p: &Piece, at: [f64; 2]| pipe(c, x1 - 10.0 - p.len, x1 - 10.0, at, m.dia, if p.ok { PIPE } else { BAD });
    for (k, p) in m.bin.iter().enumerate() {
        let [y, z] = heap(k, BIN.0, floor, m.dia);
        tube(c, p, [y - m.bin_way, z]);
    }
    // Scrap box behind the table.
    let [y2, y3] = SCRAP;
    c.block([x0, x1], [y2, y3], [150.0, 165.0], DARK);
    c.block([x0, x1], [y2, y2 + 10.0], [165.0, 600.0], rgb(0xB8433A));
    c.block([x0, x1], [y3 - 10.0, y3], [165.0, 600.0], rgb(0xB8433A));
    for x in [[x0, x0 + 10.0], [x1 - 10.0, x1]] {
        c.block(x, [y2 + 10.0, y3 - 10.0], [165.0, 600.0], rgb(0xB8433A));
    }
    for x in [x0 + 200.0, x1 - 260.0] {
        c.block([x, x + 60.0], [y2 + 30.0, y3 - 30.0], [0.0, 150.0], STEEL);
    }
    let inner = [y2 + 15.0, y3 - 15.0];
    for (k, p) in m.scrap.iter().enumerate() {
        tube(c, p, heap(k, inner, 165.0, m.dia));
    }
    for (t, p, good) in &m.rolling {
        let k = (t / ROLL_TIME).clamp(0.0, 1.0);
        let r = m.dia / 2.0;
        let (side, end) = if *good { (-1.0, heap(m.bin.len(), BIN.0, floor, m.dia)) } else { (1.0, heap(m.scrap.len(), inner, 165.0, m.dia)) };
        let edge = [side * 440.0, 660.0 + r];
        let at = if k < 0.65 {
            let u = (k / 0.65).powi(2);
            [side * (45.0 + (440.0 - 45.0) * u), BASE + 45.0 + r + (edge[1] - BASE - 45.0 - r) * u]
        } else {
            let u = (k - 0.65) / 0.35;
            [edge[0] + (end[0] - edge[0]) * u, edge[1] + (end[1] - edge[1]) * u * u]
        };
        tube(c, p, at);
    }
}
