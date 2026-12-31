//! The machine in space, drawn with the blocks and tubes of the palletizer. A
//! bottle or a glass cylinder shows only the inner side of its far wall, so that
//! one looks into it.

use super::machine::*;
use super::*;
use crate::gui::{BLACK, BLUE, DARK, GREY, IO_HIGH, ORANGE, STEEL, YELLOW, rgb};
use crate::path::sub;
use eframe::egui::Color32 as Color;
use std::f64::consts::TAU;

const GLASS: Color = rgb(0xCFE3EC);
const EDGE: Color = rgb(0x9DBFCF);
const SHINE: Color = rgb(0xF4FBFF);
const LIQUID: Color = rgb(0xF29A1C);
const SURFACE: Color = rgb(0xFFC25A);
const FOAM: Color = rgb(0xFFF6E2);
const CAP: Color = rgb(0xD0342C);
const PIPE: Color = rgb(0xB9C6D0);

/// Half width of the belts, and height of their frames.
const WIDE: f64 = 55.0;
const FRAME: f64 = 90.0;
/// Middles of the four cylinders of the pump, and the lower end of the pistons' way.
const CYLINDERS: [f64; 4] = [-690.0, -780.0, -870.0, -960.0];
const PUMP_Y: f64 = 330.0;
const PUMP_Z: f64 = 1110.0;
/// Middle, radius and bottom of the tank.
const TANK: ([f64; 2], f64, f64) = ([-1230.0, 420.0], 112.0, 1330.0);
/// Length of a nozzle.
const NOZZLE_LONG: f64 = 330.0;
const COLUMN: [f64; 2] = [870.0, 260.0];
/// Middle of the bowl for the caps.
const BOWL: Point = [500.0, 400.0, 1560.0];
const BIN: ([f64; 2], [f64; 2], [f64; 2]) = ([900.0, 1160.0], [-520.0, -200.0], [550.0, 700.0]);
const CABINET: [f64; 2] = [1230.0, 380.0];
/// Enclosures of the I/O modules, in the order of the table: low corner and width.
const IO_BOX: [(Point, f64); 4] = [([-330.0, -330.0, 160.0], 250.0), ([-930.0, -330.0, 160.0], 250.0), ([560.0, -330.0, 160.0], 250.0), ([1280.0, -330.0, 160.0], 220.0)];

pub fn names(s: &Shown) -> Vec<(Point, &'static str)> {
    let [pump, nozzle, head] = s.axes;
    let tip = BELT_Z + TIP - nozzle;
    let mut list = vec![
        ([-1330.0, -150.0, 1150.0], "Chai rỗng vào"),
        ([TANK.0[0], TANK.0[1] - TANK.1, TANK.2 + 300.0], "Thùng chứa"),
        ([CYLINDERS[2], PUMP_Y - 36.0, PUMP_Z + pump], "Bơm pít tông"),
        ([NOZZLES[2], 0.0, tip + 120.0], "Vòi rót"),
        ([-330.0, 0.0, tip + NOZZLE_LONG + 20.0], "Cầu vòi"),
        ([GATES[0], -100.0, BELT_Z + 40.0], "Chặn vào"),
        ([GATES[1], -100.0, BELT_Z + 40.0], "Chặn ra"),
        ([BOWL[0], BOWL[1] - 130.0, BOWL[2] + 40.0], "Phễu nắp"),
        ([X_CAP, -22.0, BELT_Z + PAD - head + 60.0], "Đầu siết"),
        ([X_CHECK, -80.0, BELT_Z - 30.0], "Cân"),
        ([X_CHECK, 200.0, BELT_Z + 60.0], "Tay gạt"),
        ([1030.0, BIN.1[0], 600.0], "Thùng chai lỗi"),
        ([1720.0, -150.0, 1150.0], "Chai đạt ra"),
        ([CABINET[0] + 300.0, CABINET[1], 1700.0], "Tủ điều khiển"),
    ];
    for (m, (at, w)) in SPEC.modules.iter().zip(IO_BOX) {
        list.push(([at[0] + w / 2.0, at[1], at[2] + IO_HIGH / 2.0], m.name));
    }
    list
}

pub fn draw(m: &Line, c: &mut Scene, s: &Shown) {
    c.grid(s.dark, 500.0);
    let (bx, by, _) = BIN;
    c.shadows(
        &[
            ([-1470.0, 1860.0], [-110.0, 110.0]),
            ([-1040.0, -600.0], [260.0, 420.0]),
            ([-1340.0, -1120.0], [310.0, 530.0]),
            ([-440.0, 150.0], [170.0, 290.0]),
            (bx, by),
            ([CABINET[0], CABINET[0] + 600.0], [CABINET[1], CABINET[1] + 400.0]),
        ],
        s.dark,
        45.0,
    );
    belts(m, c);
    tank(m, c, s);
    pump(m, c, s);
    filler(m, c, s);
    capper(m, c, s);
    checker(m, c, s);
    for b in &m.bottles {
        bottle(c, b);
    }
    c.control_cabinet(CABINET, s.lamps());
    for ((at, w), state) in IO_BOX.into_iter().zip(&s.modules) {
        c.io_module(at, w, *state);
    }
}

// ---- round bodies ----

/// The side of a body around a vertical axis through `at`, from rings of radius and
/// height. `into` shows its inner side instead.
fn lathe(c: &mut Scene, at: Point, rings: &[(f64, f64)], color: Color, into: bool) {
    const N: usize = 14;
    let spot = |k: usize, (r, z): (f64, f64)| {
        let (s, c) = (k as f64 * TAU / N as f64).sin_cos();
        [at[0] + r * c, at[1] + r * s, at[2] + z]
    };
    for w in rings.windows(2) {
        for k in 0..N {
            let [a, b, d, e] = [spot(k, w[0]), spot(k + 1, w[0]), spot(k + 1, w[1]), spot(k, w[1])];
            c.side(if into { [e, d, b, a] } else { [a, b, d, e] }, color);
        }
    }
}

/// Narrow lights on the near side of a glass body.
fn shine(c: &mut Scene, at: Point, r: f64, [z0, z1]: [f64; 2]) {
    for k in 0..4 {
        let (a, wide) = (TAU * (0.125 + 0.25 * k as f64) - 0.12, 0.1);
        let p = |a: f64, z: f64| [at[0] + r * a.cos(), at[1] + r * a.sin(), at[2] + z];
        c.side([p(a, z0), p(a + wide, z0), p(a + wide, z1), p(a, z1)], SHINE);
    }
}

fn bottle(c: &mut Scene, b: &Bottle) {
    let at = [b.x, b.y, BELT_Z + 2.0];
    let h = b.high;
    let (a, n) = (h - SHOULDER[0], h - SHOULDER[1]);
    if b.lying {
        let (x, z) = (b.x - h / 2.0, at[2] + BODY);
        c.tube([x, b.y, z], [x + a, b.y, z], BODY, GLASS);
        c.tube([x + a, b.y, z], [x + n, b.y, z], (BODY + NECK) / 2.0, GLASS);
        c.tube([x + n, b.y, z], [x + h, b.y, z], NECK, EDGE);
        return;
    }
    lathe(c, at, &[(0.0, 1.0), (BODY, 1.0), (BODY, a), (NECK, n), (NECK, h)], GLASS, true);
    lathe(c, at, &[(BODY + 0.4, 0.0), (BODY + 0.4, 5.0)], EDGE, false);
    lathe(c, at, &[(NECK + 0.5, h - 5.0), (NECK + 0.5, h)], EDGE, false);
    lathe(c, at, &[(NECK + 2.5, n + 2.0), (NECK + 2.5, n + 5.0)], EDGE, false);
    shine(c, at, BODY, [8.0, a - 4.0]);
    let [wet, foam] = b.levels();
    if b.fill > 0.5 {
        fluid(c, at, h, [FLOOR, wet], LIQUID, SURFACE);
    }
    if b.foam > 1.0 {
        fluid(c, at, h, [wet, foam], FOAM, FOAM);
    }
    if b.cap {
        let up = CAP_TOP + if b.tight >= 1.0 { 0.0 } else { LOOSE };
        cap(c, [b.x, b.y, at[2] + h + up]);
    }
}

/// What fills the bottle of height `h` between two levels.
fn fluid(c: &mut Scene, at: Point, h: f64, [z0, z1]: [f64; 2], color: Color, top: Color) {
    let ring = |z: f64| (inside(h, z) - 0.5, z);
    let mut rings = vec![ring(z0)];
    rings.extend([h - SHOULDER[0], h - SHOULDER[1]].into_iter().filter(|z| *z > z0 && *z < z1).map(ring));
    rings.push(ring(z1));
    lathe(c, at, &rings, color, false);
    lathe(c, at, &[ring(z1), (0.0, z1)], top, false);
}

/// `at` is the middle of its top.
fn cap(c: &mut Scene, at: Point) {
    c.tube([at[0], at[1], at[2] - 18.0], at, 18.5, CAP);
}

/// Bent pipe from `a` over `b` to `d`.
fn hose(c: &mut Scene, [a, b, d]: [Point; 3], r: f64, color: Color) {
    let at = |t: f64| [0, 1, 2].map(|i| a[i] * (1.0 - t) * (1.0 - t) + 2.0 * b[i] * t * (1.0 - t) + d[i] * t * t);
    for k in 0..10 {
        let (p, q) = (at(k as f64 / 10.0), at((k as f64 + 1.0) / 10.0));
        let way = sub(q, p);
        // Each piece reaches a little into the next.
        c.tube(p, [0, 1, 2].map(|i| q[i] + way[i] * 0.08), r, color);
    }
}

fn lamp(c: &mut Scene, [x, y, z]: Point, on: bool) {
    c.glow([x - 7.0, x + 7.0], [y - 7.0, y + 7.0], [z, z + if on { 12.0 } else { 7.0 }], if on { rgb(0xFF3020) } else { rgb(0x2E7D32) });
}

/// Light barrier across a belt at the height `z`.
fn eye(c: &mut Scene, x: f64, z: f64, on: bool) {
    for y in [-WIDE - 45.0, WIDE + 45.0] {
        c.block([x - 7.0, x + 7.0], [y - 9.0, y + 9.0], [z - 13.0, z + 13.0], BLACK);
        c.block([x - 4.0, x + 4.0], [y - 4.0, y + 4.0], [BELT_Z, z - 13.0], GREY);
        lamp(c, [x, y, z + 13.0], on);
    }
    let (r, color) = if on { (2.5, rgb(0xFF2A1A)) } else { (1.2, rgb(0xC05048)) };
    c.glow([x - r, x + r], [-WIDE - 36.0, WIDE + 36.0], [z - r, z + r], color);
}

/// Motor standing on `at`.
fn motor_up(c: &mut Scene, [x, y, z]: Point) {
    c.block([x - 45.0, x + 45.0], [y - 45.0, y + 45.0], [z, z + 30.0], YELLOW);
    c.tube([x, y, z + 30.0], [x, y, z + 150.0], 38.0, BLUE);
    c.tube([x, y, z + 150.0], [x, y, z + 170.0], 32.0, DARK);
}

// ---- parts of the machine ----

fn belts(m: &Line, c: &mut Scene) {
    let y = [-WIDE, WIDE];
    for (x, travel, motor) in [([X_START - 90.0, SPLIT - 3.0], m.travel[0], -440.0), ([SPLIT + 3.0, X_END + 90.0], m.travel[1], 1540.0)] {
        let path = [[x[0], BELT_Z], [x[1], BELT_Z]];
        c.belt(&path, y, travel);
        c.rails(&path, y, FRAME);
        // Its motor hangs below the frame.
        let (x, z) = (motor, BELT_Z - 165.0);
        c.block([x - 45.0, x + 45.0], [-30.0, 30.0], [z - 45.0, z + 75.0], YELLOW);
        c.tube([x, -30.0, z], [x, -170.0, z], 38.0, BLUE);
        c.tube([x, -170.0, z], [x, -186.0, z], 32.0, DARK);
    }
    for x in [-1080.0, -560.0, 130.0, 480.0, 1230.0] {
        c.legs(x, [-WIDE - 25.0, WIDE + 25.0], BELT_Z - FRAME);
    }
    // Guides that keep the bottles in the middle; the pusher needs a gap.
    for (x0, x1) in [(-1200.0, 950.0), (1110.0, 1600.0)] {
        for y in [-WIDE + 10.0, WIDE - 10.0] {
            c.tube([x0, y, BELT_Z + 62.0], [x1, y, BELT_Z + 62.0], 4.0, STEEL);
        }
    }
    // Here the bottles come out of the washer, and there they go into the packer.
    for (x, color) in [([-1500.0, -1205.0], BLUE), ([1605.0, 1880.0], rgb(0x35A853))] {
        c.block(x, [-170.0, -80.0], [0.0, 1300.0], STEEL);
        c.block(x, [80.0, 170.0], [0.0, 1300.0], STEEL);
        c.block(x, [-80.0, 80.0], [1170.0, 1300.0], STEEL);
        c.block(x, [-176.0, -170.0], [1190.0, 1270.0], color);
        c.block([x[0] + 40.0, x[1] - 40.0], [-174.0, -170.0], [930.0, 1120.0], rgb(0x35556E));
        let inner = if x[0] < 0.0 { [x[0], x[0] + 20.0] } else { [x[1] - 20.0, x[1]] };
        c.block(inner, [-80.0, 80.0], [0.0, 1170.0], DARK);
    }
}

fn tank(m: &Line, c: &mut Scene, s: &Shown) {
    let ([x, y], r, z) = TANK;
    let mm = 1e3 / (std::f64::consts::PI * (r - 3.0) * (r - 3.0));
    let high = TANK_FULL * mm;
    for (dx, dy) in [(-85.0, -85.0), (85.0, -85.0), (85.0, 85.0), (-85.0, 85.0)] {
        c.block([x + dx - 16.0, x + dx + 16.0], [y + dy - 16.0, y + dy + 16.0], [0.0, z - 20.0], STEEL);
    }
    for up in [500.0, 1000.0] {
        c.block([x - 85.0, x + 85.0], [y - 95.0, y - 75.0], [up, up + 25.0], STEEL);
    }
    c.tube([x, y, z - 25.0], [x, y, z], r + 6.0, GREY);
    let at = [x, y, z];
    lathe(c, at, &[(r, 0.0), (r, high)], GLASS, true);
    shine(c, at, r, [10.0, high - 10.0]);
    let level = m.tank.clamp(0.0, TANK_FULL) * mm;
    lathe(c, at, &[(r - 3.0, 0.0), (r - 3.0, level)], LIQUID, false);
    lathe(c, at, &[(r - 3.0, level), (0.0, level)], SURFACE, false);
    c.tube([x, y, z + high], [x, y, z + high + 25.0], r + 6.0, GREY);
    for (ml, on) in [(5_000.0, In::TankLow), (16_000.0, In::TankHigh)] {
        let up = z + ml * mm;
        c.block([x + r, x + r + 45.0], [y - 60.0, y - 36.0], [up - 12.0, up + 12.0], BLACK);
        lamp(c, [x + r + 30.0, y - 48.0, up + 12.0], s.inputs.input(on));
    }
    // Supply from above with its valve.
    let top = z + high + 25.0;
    c.tube([x, y, top], [x, y, top + 130.0], 16.0, PIPE);
    c.tube([x, y, top + 130.0], [x, y + 260.0, top + 130.0], 16.0, PIPE);
    valve(c, [x, y, top + 60.0], m.valves[2]);
    if m.valves[2] > 0.5 && !m.fault(4) {
        c.tube([x, y, z + level], [x, y, z + high], 9.0, SURFACE);
    }
}

/// A valve on a vertical pipe; its lamp is green when it is open.
fn valve(c: &mut Scene, [x, y, z]: Point, open: f64) {
    c.block([x - 24.0, x + 24.0], [y - 24.0, y + 24.0], [z - 22.0, z + 22.0], BLUE);
    c.tube([x, y - 24.0, z], [x, y - 70.0, z], 17.0, DARK);
    let color = if open >= 1.0 { rgb(0x30FF60) } else if open <= 0.0 { rgb(0xFF3A30) } else { rgb(0xFFC20E) };
    c.glow([x - 10.0, x + 10.0], [y - 74.0, y - 70.0], [z - 10.0, z + 10.0], color);
}

fn pump(m: &Line, c: &mut Scene, s: &Shown) {
    let pos = s.axes[0].clamp(-5.0, 310.0);
    let (x0, x1) = (CYLINDERS[3] - 75.0, CYLINDERS[0] + 75.0);
    let y = PUMP_Y;
    let top = 1890.0;
    for x in [x0, x1] {
        c.block([x - 22.0, x + 22.0], [y - 22.0, y + 22.0], [0.0, top], STEEL);
        c.block([x - 50.0, x + 50.0], [y - 60.0, y + 60.0], [0.0, 12.0], GREY);
    }
    c.block([x0 - 22.0, x1 + 22.0], [y - 45.0, y + 45.0], [top, top + 35.0], STEEL);
    // Manifold: one pipe from the tank, four hoses to the nozzles.
    c.block([x0, x1], [y - 45.0, y + 45.0], [PUMP_Z - 90.0, PUMP_Z - 14.0], GREY);
    let bottom = [TANK.0[0], TANK.0[1], TANK.2 - 25.0];
    c.tube(bottom, [bottom[0], bottom[1], PUMP_Z - 52.0], 16.0, PIPE);
    c.tube([bottom[0], bottom[1], PUMP_Z - 52.0], [x0, y, PUMP_Z - 52.0], 16.0, PIPE);
    valve(c, [bottom[0], bottom[1], PUMP_Z + 90.0], m.valves[0]);
    for (k, x) in CYLINDERS.into_iter().enumerate() {
        let at = [x, y, PUMP_Z];
        let long = 320.0;
        c.tube([x, y, PUMP_Z - 14.0], [x, y, PUMP_Z], 42.0, STEEL);
        lathe(c, at, &[(34.0, 0.0), (34.0, long)], GLASS, true);
        shine(c, at, 34.0, [6.0, long - 6.0]);
        let wet = (m.cylinders[k] / PISTON).min(pos);
        if wet > 0.5 {
            lathe(c, at, &[(31.5, 0.0), (31.5, wet)], LIQUID, false);
            lathe(c, at, &[(31.5, wet), (0.0, wet)], SURFACE, false);
        }
        let z = PUMP_Z + pos.max(0.0);
        c.tube([x, y, z], [x, y, z + 14.0], 32.0, BLACK);
        c.tube([x, y, z + 14.0], [x, y, z + 370.0], 9.0, STEEL);
        lathe(c, at, &[(37.0, long), (37.0, long + 8.0)], GREY, false);
    }
    // The beam that moves all four, its screw and motor.
    let z = PUMP_Z + pos + 370.0;
    c.block([x0 + 30.0, x1 - 30.0], [y - 24.0, y + 24.0], [z, z + 45.0], ORANGE);
    for x in [x0, x1] {
        c.block([x - 34.0, x + 34.0], [y - 34.0, y + 34.0], [z - 10.0, z + 55.0], DARK);
    }
    let middle = (x0 + x1) / 2.0;
    c.tube([middle, y, z + 45.0], [middle, y, top], 13.0, GREY);
    motor_up(c, [middle, y, top + 35.0]);
    // Gauge of the pressure.
    lamp(c, [x1 - 20.0, y - 52.0, PUMP_Z - 40.0], s.inputs.input(In::PressureHigh));
}

fn filler(m: &Line, c: &mut Scene, s: &Shown) {
    let tip = BELT_Z + TIP - s.axes[1];
    let bridge = tip + NOZZLE_LONG;
    let (x0, x1, y) = (-410.0, 110.0, 230.0);
    let top = 1840.0;
    for x in [x0, x1] {
        c.block([x - 28.0, x + 28.0], [y - 28.0, y + 28.0], [0.0, top], STEEL);
        c.block([x - 60.0, x + 60.0], [y - 60.0, y + 60.0], [0.0, 12.0], GREY);
        c.block([x - 8.0, x + 8.0], [y - 36.0, y - 28.0], [1150.0, 1740.0], DARK);
        // The bridge slides on both posts.
        c.block([x - 34.0, x + 34.0], [y - 52.0, y - 36.0], [bridge - 45.0, bridge + 65.0], YELLOW);
        c.block([x - 14.0, x + 14.0], [15.0, y - 52.0], [bridge - 8.0, bridge + 32.0], GREY);
    }
    c.block([x0 - 28.0, x1 + 28.0], [y - 28.0, y + 28.0], [top, top + 45.0], STEEL);
    c.block([x0 - 14.0, x1 + 14.0], [-24.0, 24.0], [bridge - 14.0, bridge + 26.0], ORANGE);
    let middle = (x0 + x1) / 2.0;
    c.block([middle - 20.0, middle + 20.0], [24.0, y - 20.0], [bridge - 8.0, bridge + 22.0], GREY);
    c.tube([middle, y - 40.0, bridge], [middle, y - 40.0, top], 12.0, GREY);
    c.block([middle - 40.0, middle + 40.0], [y - 85.0, y - 28.0], [top, top + 45.0], STEEL);
    motor_up(c, [middle, y - 40.0, top + 45.0]);
    for (k, x) in NOZZLES.into_iter().enumerate() {
        c.tube([x, 0.0, tip + 14.0], [x, 0.0, bridge - 14.0], 8.0, STEEL);
        c.tube([x, 0.0, tip], [x, 0.0, tip + 14.0], 6.0, if k == 2 && m.fault(CLOGGED) { rgb(0x8A3B12) } else { GREY });
        c.tube([x, 0.0, bridge + 26.0], [x, 0.0, bridge + 60.0], 13.0, DARK);
        let from = [CYLINDERS[k], PUMP_Y - 45.0, PUMP_Z - 52.0];
        let wet = m.flow[k] > 1.0;
        hose(c, [[x, 0.0, bridge + 60.0], [(x + from[0]) / 2.0 + 90.0, 150.0, 2050.0 + 25.0 * k as f64], from], 9.0, if wet { SURFACE } else { PIPE });
        if wet {
            let under = m.bottles.iter().find(|b| !b.lying && (b.x - x).abs() < 6.0);
            let to = under.map_or(BELT_Z + 3.0, |b| BELT_Z + 2.0 + b.levels()[0]);
            if to < tip {
                c.tube([x, 0.0, to], [x, 0.0, tip], 5.0, LIQUID);
            }
        }
    }
    // The valve before the hoses.
    let pipe = [CYLINDERS[0] + 50.0, PUMP_Y - 45.0, PUMP_Z - 52.0];
    valve(c, pipe, m.valves[1]);
    // Drip tray, and what runs over into it.
    c.block([-330.0, 40.0], [-150.0, 150.0], [BELT_Z - 190.0, BELT_Z - 170.0], STEEL);
    let wet = (m.puddle() / 120.0).min(1.0);
    if wet > 0.02 {
        c.block([-320.0, -320.0 + 350.0 * wet.sqrt()], [-140.0, 140.0], [BELT_Z - 170.0, BELT_Z - 166.0], LIQUID);
        c.mark([-300.0, 20.0 - 100.0 * (1.0 - wet)], [-WIDE, WIDE], BELT_Z + 2.5, LIQUID);
    }

    let i = |i: In| s.inputs.input(i);
    let eye_z = BELT_Z + s.recipe[set::BottleH] - 20.0;
    eye(c, EYE_IN, BELT_Z + 25.0, i(In::InLow));
    eye(c, EYE_IN, eye_z, i(In::InNeck));
    for (x, n) in NOZZLES.into_iter().zip([In::Neck1, In::Neck2, In::Neck3, In::Neck4]) {
        eye(c, x - EYE_ASIDE, eye_z, i(n));
    }
    gate(c, GATES[0], m.gates[0]);
    gate(c, GATES[1], m.gates[1]);
}

/// A finger between two bottles, with its cylinder before the belt.
fn gate(c: &mut Scene, x: f64, out: f64) {
    let y = -48.0 + 46.0 * out;
    c.block([x - 5.0, x + 5.0], [-110.0, y], [BELT_Z + 30.0, BELT_Z + 50.0], ORANGE);
    c.block([x - 16.0, x + 16.0], [-190.0, -106.0], [BELT_Z + 22.0, BELT_Z + 58.0], BLACK);
    c.block([x - 10.0, x + 10.0], [-130.0, -110.0], [BELT_Z - 60.0, BELT_Z + 22.0], GREY);
    lamp(c, [x, -170.0, BELT_Z + 58.0], out >= 1.0);
}

fn capper(m: &Line, c: &mut Scene, s: &Shown) {
    let pad = BELT_Z + 2.0 + PAD - s.axes[2];
    let ([x, y], top) = (COLUMN, 1800.0);
    c.block([x - 40.0, x + 40.0], [y - 40.0, y + 40.0], [0.0, top], STEEL);
    c.block([x - 90.0, x + 90.0], [y - 90.0, y + 90.0], [0.0, 14.0], GREY);
    c.block([x - 10.0, x + 10.0], [y - 48.0, y - 40.0], [1130.0, 1740.0], DARK);
    motor_up(c, [x, y, top]);
    // The slide carries the spindle and the motor that turns it.
    let z = pad + 170.0;
    c.block([x - 48.0, x + 48.0], [y - 66.0, y - 48.0], [z - 10.0, z + 150.0], YELLOW);
    c.block([X_CAP - 45.0, x + 48.0], [-45.0, y - 66.0], [z + 20.0, z + 55.0], GREY);
    c.drum([X_CAP, 0.0, pad], [X_CAP, 0.0, pad + 60.0], SKIRT.1, DARK, Some(m.turned));
    c.tube([X_CAP, 0.0, pad - SKIRT.0], [X_CAP, 0.0, pad], SKIRT.1, ORANGE);
    c.drum([X_CAP, 0.0, pad + 60.0], [X_CAP, 0.0, z + 20.0], 13.0, STEEL, Some(m.turned));
    c.tube([X_CAP, 0.0, z + 55.0], [X_CAP, 0.0, z + 190.0], 40.0, BLUE);
    c.tube([X_CAP, 0.0, z + 190.0], [X_CAP, 0.0, z + 210.0], 34.0, DARK);
    lamp(c, [X_CAP - 30.0, -52.0, z + 55.0], s.inputs.input(In::TorqueOk));

    // Two jaws around the body of the bottle.
    for k in [-1.0, 1.0] {
        let face = BODY + 14.0 * (1.0 - m.clamp);
        let span = |a: f64, b: f64| if k > 0.0 { [a, b] } else { [-b, -a] };
        c.block([X_CAP - 24.0, X_CAP + 24.0], span(face, face + 12.0), [BELT_Z + 72.0, BELT_Z + 98.0], ORANGE);
        c.block([X_CAP - 6.0, X_CAP + 6.0], span(face + 12.0, 108.0), [BELT_Z + 78.0, BELT_Z + 92.0], GREY);
        c.block([X_CAP - 20.0, X_CAP + 20.0], span(106.0, 165.0), [BELT_Z + 66.0, BELT_Z + 104.0], BLACK);
        c.block([X_CAP - 12.0, X_CAP + 12.0], span(106.0, 128.0), [BELT_Z - 60.0, BELT_Z + 66.0], GREY);
    }

    // Caps slide out of the bowl down to where the necks pass.
    let mouth = [X_CHUTE, 0.0, BELT_Z + s.recipe[set::BottleH] + 34.0];
    let end = [BOWL[0], BOWL[1] - 60.0, BOWL[2] - 20.0];
    let at = |t: f64| [0, 1, 2].map(|i| mouth[i] + (end[i] - mouth[i]) * t);
    let plate = |t: f64, dx: f64, up: f64| { let p = at(t); [p[0] + dx, p[1] + dx * 0.6, p[2] + up] };
    c.body([plate(0.0, -24.0, -16.0), plate(0.0, 24.0, -16.0), plate(1.0, 24.0, -16.0), plate(1.0, -24.0, -16.0), plate(0.0, -24.0, -12.0), plate(0.0, 24.0, -12.0), plate(1.0, 24.0, -12.0), plate(1.0, -24.0, -12.0)], GREY);
    for dx in [-24.0, 24.0] {
        let shift = |p: Point, up: f64| [p[0] + dx, p[1] + dx * 0.6, p[2] + up];
        c.tube(shift(at(0.0), -8.0), shift(at(1.0), -8.0), 5.0, STEEL);
        c.tube(shift(at(0.0), 14.0), shift(at(1.0), 14.0), 4.0, STEEL);
    }
    let long = { let d = sub(end, mouth); (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() };
    for k in 0..m.chute {
        let p = at((k as f64 + 0.2) * 44.0 / long);
        cap(c, [p[0], p[1], p[2] + 12.0]);
    }
    let [bx, by, bz] = BOWL;
    c.tube([bx, by, 0.0], [bx, by, bz - 60.0], 28.0, STEEL);
    c.tube([bx, by, 0.0], [bx, by, 14.0], 90.0, GREY);
    c.tube([bx, by, bz - 60.0], [bx, by, bz - 20.0], 95.0, DARK);
    lathe(c, BOWL, &[(100.0, -20.0), (140.0, 90.0)], GREY, false);
    lathe(c, BOWL, &[(98.0, -20.0), (138.0, 90.0)], STEEL, true);
    if !m.fault(2) {
        for k in 0..14 {
            let (s, c0) = (k as f64 * 2.4).sin_cos();
            let r = 22.0 + 6.0 * k as f64;
            cap(c, [bx + r * c0, by + r * s, bz + 38.0 + (k % 3) as f64 * 9.0]);
        }
        c.tube([bx, by, bz - 20.0], [bx, by, bz + 26.0], 100.0, CAP);
    }
    lamp(c, [X_CHUTE - 40.0, 40.0, mouth[2] + 30.0], s.inputs.input(In::CapReady));

    let i = |i: In| s.inputs.input(i);
    eye(c, EYE_QUEUE, BELT_Z + 25.0, i(In::Queue));
    eye(c, X_CAP, BELT_Z + s.recipe[set::BottleH] - 20.0, i(In::CapBottle));
    gate(c, GATES[2], m.gates[2]);
    gate(c, GATES[3], m.gates[3]);
}

fn checker(m: &Line, c: &mut Scene, s: &Shown) {
    let i = |i: In| s.inputs.input(i);
    let x = X_CHECK;
    // The scale stands under the belt, its display before it.
    c.block([x - 70.0, x + 70.0], [-WIDE - 50.0, WIDE + 50.0], [BELT_Z - 150.0, BELT_Z - 95.0], BLACK);
    c.block([x + 80.0, x + 230.0], [-118.0, -104.0], [BELT_Z - 85.0, BELT_Z + 5.0], BLACK);
    c.block([x + 88.0, x + 175.0], [-121.0, -118.0], [BELT_Z - 75.0, BELT_Z - 5.0], rgb(0x9FD8B0));
    for (k, on) in [In::WeightOk, In::CapOk].into_iter().enumerate() {
        let z = BELT_Z - 70.0 + 36.0 * k as f64;
        c.glow([x + 188.0, x + 214.0], [-124.0, -118.0], [z, z + 22.0], if i(on) { rgb(0x30FF60) } else { rgb(0x1F5230) });
    }
    let high = s.recipe[set::BottleH];
    eye(c, x, BELT_Z + high - 20.0, i(In::CheckBottle));
    // The eye for the caps looks down from its post.
    c.block([x + 50.0, x + 66.0], [WIDE + 50.0, WIDE + 66.0], [BELT_Z - 60.0, BELT_Z + high + 130.0], GREY);
    c.block([x - 8.0, x + 66.0], [WIDE + 50.0, WIDE + 66.0], [BELT_Z + high + 116.0, BELT_Z + high + 130.0], GREY);
    c.block([x - 8.0, x + 8.0], [0.0, WIDE + 66.0], [BELT_Z + high + 116.0, BELT_Z + high + 130.0], GREY);
    c.block([x - 20.0, x + 20.0], [-20.0, 20.0], [BELT_Z + high + 86.0, BELT_Z + high + 130.0], BLACK);
    gate(c, GATES[4], m.gates[4]);
    // Pusher from behind, bin in front.
    let y = 52.0 - PUSH_WAY * m.pusher;
    c.block([x - 30.0, x + 30.0], [y, y + 12.0], [BELT_Z + 20.0, BELT_Z + 105.0], BLUE);
    c.tube([x, y + 12.0, BELT_Z + 62.0], [x, y + 360.0, BELT_Z + 62.0], 9.0, STEEL);
    c.block([x - 26.0, x + 26.0], [115.0, 470.0], [BELT_Z + 36.0, BELT_Z + 88.0], BLACK);
    for y in [150.0, 430.0] {
        c.block([x - 18.0, x + 18.0], [y - 18.0, y + 18.0], [0.0, BELT_Z + 36.0], STEEL);
    }
    lamp(c, [x, 440.0, BELT_Z + 88.0], i(In::PusherBack));
    lamp(c, [x, 140.0, BELT_Z + 88.0], i(In::PusherOut));

    let ([x0, x1], [y0, y1], [z0, z1]) = BIN;
    c.block([x0, x1], [y0, y1], [z0 - 8.0, z0], DARK);
    let red = rgb(0xC9443B);
    c.block([x0, x0 + 6.0], [y0, y1], [z0, z1], red);
    c.block([x1 - 6.0, x1], [y0, y1], [z0, z1], red);
    c.block([x0 + 6.0, x1 - 6.0], [y0, y0 + 6.0], [z0, z1], red);
    c.block([x0 + 6.0, x1 - 6.0], [y1 - 6.0, y1], [z0, z1], red);
    // A slide from the belt.
    c.body(
        [[x0 + 20.0, y1 - 40.0, z1 + 10.0], [x1 - 20.0, y1 - 40.0, z1 + 10.0], [x1 - 60.0, -WIDE - 48.0, BELT_Z - 14.0], [x0 + 60.0, -WIDE - 48.0, BELT_Z - 14.0], [x0 + 20.0, y1 - 40.0, z1 + 18.0], [x1 - 20.0, y1 - 40.0, z1 + 18.0], [x1 - 60.0, -WIDE - 48.0, BELT_Z - 6.0], [x0 + 60.0, -WIDE - 48.0, BELT_Z - 6.0]],
        STEEL,
    );
    for x in [x0 + 20.0, x1 - 20.0] {
        for y in [y0 + 20.0, y1 - 20.0] {
            c.block([x - 13.0, x + 13.0], [y - 13.0, y + 13.0], [0.0, z0 - 8.0], STEEL);
        }
    }
    for (k, b) in m.bin.iter().enumerate() {
        let (row, layer) = ((k % 3) as f64, (k / 3) as f64);
        let (y, z) = (y0 + 60.0 + 88.0 * row, z0 + 40.0 + 72.0 * layer);
        let (a, n) = (b.high - SHOULDER[0], b.high - SHOULDER[1]);
        let x = x0 + 10.0;
        c.tube([x, y, z], [x + a, y, z], BODY - 1.0, if b.fill > 20.0 { LIQUID } else { GLASS });
        c.tube([x + a, y, z], [x + n, y, z], 26.0, GLASS);
        c.tube([x + n, y, z], [x + b.high.min(238.0), y, z], NECK, if b.cap { CAP } else { EDGE });
    }
}
