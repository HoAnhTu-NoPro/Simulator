//! The machine in space, drawn with the blocks and tubes of the palletizer.

use super::machine::*;
use super::*;
use crate::gui::{BLACK, BLUE, DARK, GREY, IO_HIGH, ORANGE, STEEL, YELLOW, rgb};
use eframe::egui::Color32 as Color;

/// Colours of the six chutes, and of what goes to the end.
const COLORS: [Color; 7] = [rgb(0x2F74E8), rgb(0xF58A2A), rgb(0xD8362E), rgb(0x9B51E0), rgb(0xF2C230), rgb(0x1FBFC4), rgb(0xB08D62)];
const TYRE: Color = rgb(0xE8602C);
const PLATE: Color = rgb(0x3A4046);
const LIT: Color = rgb(0xFF3020);
const UNLIT: Color = rgb(0x2E7D32);

/// Low corners and widths of the enclosures of the I/O modules, in the order of the table.
const IO_BOX: [(Point, f64); 4] = [([-2960.0, 400.0, 1000.0], 270.0), ([-300.0, 350.0, 1000.0], 250.0), ([1240.0, 350.0, 1000.0], 250.0), ([2640.0, 350.0, 1000.0], 250.0)];
const CABINET: [f64; 2] = [-1900.0, 950.0];
/// Radius and width of a wheel, and how many stand along and across a bed.
const WHEEL: (f64, f64) = (42.0, 34.0);
const ROWS: [usize; 2] = [6, 6];
/// The unloading door hides where the parcels come from.
const DOOR: [f64; 2] = [FEED - 120.0, FEED + 640.0];
/// Floor of a cage, and how far its middle is beyond the end of the chute.
const CAGE_FLOOR: f64 = 150.0;
const CAGE_AT: f64 = 420.0;

/// Height of a chute.
fn chute_z(s: f64) -> f64 {
    TOP - SLOPE * s.max(0.0)
}

pub fn draw(m: &Line, c: &mut Scene, s: &Shown) {
    c.grid(s.dark, 1000.0);
    let mut below = vec![([DOOR[0], END], [-340.0, 340.0]), ([END, END + chute(LAST).end + CAGE_AT + 350.0], [-330.0, 330.0]), ([CABINET[0], CABINET[0] + 600.0], [CABINET[1], CABINET[1] + 400.0])];
    for k in 0..LAST {
        // A slanting chute has a shadow of steps.
        for i in 0..9 {
            let [x, y] = chute(k).world(250.0 * i as f64 + 150.0, 0.0);
            below.push(([x - 330.0, x + 330.0], [y - 200.0, y + 200.0]));
        }
    }
    c.shadows(&below, s.dark, 70.0);
    infeed(m, c);
    main_line(m, c);
    scanner(c, s);
    for k in 0..3 {
        bed(m, c, k, s.axes[k]);
    }
    for k in 0..=LAST {
        slide(c, k, s);
        cage(c, k, &m.cages[k]);
    }
    for (x, i) in [(EYE_METER, In::EyeMeter), (EYE_SCAN, In::EyeScan), (EYE_BED[0], In::EyeBed1), (EYE_BED[1], In::EyeBed2), (EYE_BED[2], In::EyeBed3), (EYE_END, In::EyeEnd)] {
        eye(c, [x, -HALF - 25.0], [x, HALF + 25.0], TOP + 45.0, s.inputs.input(i));
    }
    for p in &m.parcels {
        parcel(c, p);
    }
    c.control_cabinet(CABINET, s.lamps());
    for ((at, w), state) in IO_BOX.into_iter().zip(&s.modules) {
        // On a post beside the line.
        c.block([at[0] + w / 2.0 - 25.0, at[0] + w / 2.0 + 25.0], [at[1] + 85.0, at[1] + 135.0], [0.0, at[2] + IO_HIGH - 40.0], STEEL);
        c.io_module(at, w, *state);
    }
}

/// The door, the feeding belt and the faster metering belt.
fn infeed(m: &Line, c: &mut Scene) {
    let y = [-HALF, HALF];
    for (path, travel) in [([[FEED - 60.0, TOP], [METER - 4.0, TOP]], m.travel[0]), ([[METER + 4.0, TOP], [MAIN - 4.0, TOP]], m.travel[1])] {
        c.belt(&path, y, travel);
        c.rails(&path, y, 110.0);
    }
    for x in [FEED + 900.0, METER, MAIN] {
        c.legs(x, [-HALF - 25.0, HALF + 25.0], TOP - 110.0);
    }
    motor(c, METER - 130.0, TOP - 60.0);
    motor(c, MAIN - 130.0, TOP - 60.0);
    // Guides along both belts.
    for y in [-HALF - 25.0, HALF + 25.0] {
        c.tube([DOOR[1], y, TOP + 110.0], [MAIN - 160.0, y, TOP + 110.0], 14.0, YELLOW);
        for k in 0..5 {
            let x = DOOR[1] + 60.0 + 330.0 * k as f64;
            c.tube([x, y, TOP], [x, y, TOP + 110.0], 10.0, YELLOW);
        }
    }
    let [x0, x1] = DOOR;
    c.block([x0, x1], [-480.0, -345.0], [0.0, 1500.0], STEEL);
    c.block([x0, x1], [345.0, 480.0], [0.0, 1500.0], STEEL);
    c.block([x0, x1], [-345.0, 345.0], [1180.0, 1500.0], STEEL);
    c.block([x0, x0 + 40.0], [-345.0, 345.0], [0.0, 1180.0], STEEL);
    c.block([x0 - 20.0, x1 + 20.0], [-500.0, 500.0], [1500.0, 1540.0], GREY);
    c.block([x0 + 90.0, x1 - 90.0], [-486.0, -480.0], [900.0, 1330.0], BLUE);
    // Strips of rubber hang in the opening.
    for k in 0..6 {
        let y = -330.0 + 112.0 * k as f64;
        c.block([x1 - 10.0, x1 - 4.0], [y, y + 98.0], [1010.0, 1180.0], DARK);
    }
}

/// The main belt between the beds, with its encoder.
fn main_line(m: &Line, c: &mut Scene) {
    let y = [-HALF, HALF];
    let parts = [[MAIN, BED[0]], [BED[0] + BED_LEN, BED[1]], [BED[1] + BED_LEN, BED[2]], [BED[2] + BED_LEN, END]];
    for (k, [x0, x1]) in parts.into_iter().enumerate() {
        c.belt(&[[x0 + 4.0, TOP], [x1 - 4.0, TOP]], y, m.travel[2]);
        // The side frame is open where a chute begins.
        let from = if k == 0 { x0 } else { BED[k - 1] + MOUTH.1 };
        let to = if k == 3 { x1 } else { x1 + MOUTH.0 };
        c.rails(&[[from, TOP], [to, TOP]], y, 110.0);
        for side in [[-HALF - 45.0, -HALF - 4.0], [HALF + 4.0, HALF + 45.0]] {
            for low in [[x0, from], [to, x1]] {
                if low[1] > low[0] {
                    c.block(low, side, [TOP - 130.0, TOP - 40.0], STEEL);
                }
            }
        }
        c.legs(x1 - 60.0, [-HALF - 25.0, HALF + 25.0], TOP - 110.0);
    }
    c.legs(-1300.0, [-HALF - 25.0, HALF + 25.0], TOP - 110.0);
    motor(c, -1500.0, TOP - 60.0);
    // A measuring wheel runs under the belt.
    let (x, z) = (-1000.0, TOP - 100.0);
    c.drum([x, -HALF - 50.0, z], [x, -HALF - 72.0, z], 48.0, ORANGE, Some(m.travel[2] / 48.0));
    c.tube([x, -HALF - 72.0, z], [x, -HALF - 120.0, z], 30.0, BLACK);
}

/// A portal with the reading heads.
fn scanner(c: &mut Scene, s: &Shown) {
    let x = SCAN;
    for y in [-HALF - 110.0, HALF + 50.0] {
        c.block([x - 40.0, x + 40.0], [y, y + 60.0], [0.0, 1560.0], STEEL);
        c.block([x - 80.0, x + 80.0], [y - 30.0, y + 90.0], [0.0, 14.0], GREY);
    }
    c.block([x - 90.0, x + 90.0], [-HALF - 110.0, HALF + 110.0], [1560.0, 1700.0], YELLOW);
    c.block([x - 60.0, x + 60.0], [-HALF - 114.0, -HALF - 110.0], [1590.0, 1670.0], BLACK);
    for y in [-160.0, 160.0] {
        c.block([x - 70.0, x + 70.0], [y - 75.0, y + 75.0], [1430.0, 1560.0], BLACK);
        c.block([x - 50.0, x + 50.0], [y - 55.0, y + 55.0], [1418.0, 1430.0], if s.outputs.output(Out::Scan) { rgb(0xFF5040) } else { rgb(0x6A2A28) });
    }
    let lamp = if s.inputs.input(In::ReadDone) { rgb(0x30FF60) } else if s.inputs.input(In::NoRead) { LIT } else { rgb(0x6C7278) };
    c.glow([x - 30.0, x + 30.0], [-HALF - 90.0, -HALF - 30.0], [1700.0, 1760.0], lamp);
    if s.outputs.output(Out::Scan) {
        // The fan of light, seen as its two rims and the line on the belt.
        c.glow([x - 5.0, x + 5.0], [-HALF + 10.0, HALF - 10.0], [TOP + 2.0, TOP + 8.0], rgb(0xFF2A1A));
        for y in [-1.0, 1.0] {
            c.tube([x, y * 160.0, 1418.0], [x, y * (HALF - 15.0), TOP + 6.0], 4.0, rgb(0xFF6A5A));
        }
    }
}

/// Rows of small driven wheels, all steered by one servo motor.
fn bed(m: &Line, c: &mut Scene, k: usize, angle: f64) {
    let x0 = BED[k];
    let (r, w) = WHEEL;
    let low = TOP - 48.0;
    c.block([x0 + 4.0, x0 + BED_LEN - 4.0], [-HALF, HALF], [low - 30.0, low], PLATE);
    let (sin, cos) = angle.to_radians().sin_cos();
    let [nx, ny] = ROWS;
    for i in 0..nx {
        for j in 0..ny {
            let x = x0 + BED_LEN * (i as f64 + 0.5) / nx as f64;
            let y = -HALF + 2.0 * HALF * (j as f64 + 0.5) / ny as f64;
            // The turntable of a wheel, and a mark on it that shows where it points.
            c.tube([x, y, low], [x, y, low + 10.0], 46.0, GREY);
            let at = |along: f64, across: f64| [x + cos * along - sin * across, y + sin * along + cos * across, TOP - r];
            c.drum(at(0.0, -w / 2.0), at(0.0, w / 2.0), r, TYRE, Some(m.travel[3 + k] / r));
        }
    }
    // Under the plate: the steering servo with its toothed belt, and the drive.
    let x = x0 + BED_LEN / 2.0;
    c.block([x0 + 60.0, x0 + BED_LEN - 60.0], [-220.0, 220.0], [low - 90.0, low - 30.0], DARK);
    c.block([x - 90.0, x + 90.0], [-HALF + 10.0, -HALF + 190.0], [low - 170.0, low - 90.0], YELLOW);
    c.tube([x, -HALF + 100.0, low - 170.0], [x, -HALF + 100.0, low - 420.0], 70.0, BLUE);
    c.tube([x, -HALF + 100.0, low - 420.0], [x, -HALF + 100.0, low - 450.0], 60.0, DARK);
    for x in [x0 + 30.0, x0 + BED_LEN - 30.0] {
        c.legs(x, [-HALF + 40.0, HALF - 40.0], low - 30.0);
    }
}

/// Chute `k`: rollers between two walls in the colour of the destination.
fn slide(c: &mut Scene, k: usize, s: &Shown) {
    let (h, color) = (chute(k), COLORS[k]);
    let at = |s: f64, u: f64, up: f64| {
        let [x, y] = h.world(s, u);
        [x, y, chute_z(s) + up]
    };
    // Its mouth is cut off along the side of the line.
    let start = |u: f64| if k == LAST { 0.0 } else { u };
    let bar = |c: &mut Scene, s: [f64; 2], u: [f64; 2], up: [f64; 2], color: Color| {
        let ring = |z: f64| [at(s[0], u[0], z), at(s[1], u[0], z), at(s[1], u[1], z), at(s[0], u[1], z)];
        // Seen from above the corners must go against the clock.
        let turn = |r: [Point; 4]| if k < LAST && k % 2 == 1 { r } else { [r[3], r[2], r[1], r[0]] };
        let ([a, b, c0, d], [e, f, g, i]) = (turn(ring(up[0])), turn(ring(up[1])));
        c.body([a, b, c0, d, e, f, g, i], color);
    };
    let half = h.half;
    // The walls stand on the sides of the parcels.
    for side in [-1.0, 1.0] {
        let u = if side < 0.0 { [-half - 30.0, -half] } else { [half, half + 30.0] };
        let from = start(side * half).max(0.0) + if side < 0.0 { 0.0 } else { 20.0 };
        let from = if side < 0.0 { start(-half) + 20.0 } else { from };
        bar(c, [from, h.end], u, [-90.0, 90.0], STEEL);
        bar(c, [from, h.end], u, [90.0, 112.0], color);
    }
    let mut s0 = start(-half) + 30.0;
    while s0 < h.end - 20.0 {
        // Near the mouth a roller reaches as far as the belt lets it.
        let right = if k == LAST { half } else { half.min(s0 - 25.0) };
        c.tube(at(s0, -half, -24.0), at(s0, right, -24.0), 24.0, GREY);
        s0 += 85.0;
    }
    bar(c, [h.end, h.end + 25.0], [-half, half], [-60.0, 70.0], ORANGE);
    for s1 in [700.0, h.end - 200.0] {
        for u in [-half + 30.0, half - 30.0] {
            let [x, y, z] = at(s1, u, -110.0);
            c.block([x - 30.0, x + 30.0], [y - 30.0, y + 30.0], [0.0, z], STEEL);
            c.block([x - 60.0, x + 60.0], [y - 60.0, y + 60.0], [0.0, 12.0], GREY);
        }
    }
    let lights = [(EYE_ARRIVE, In::InLeft1 as u8 + k as u8, k < LAST), (h.full, In::FullLeft1 as u8 + k as u8, true)];
    for (s1, i, there) in lights {
        if there {
            let (a, b) = (h.world(s1, -half - 15.0), h.world(s1, half + 15.0));
            let z = chute_z(s1);
            for p in [a, b] {
                c.block([p[0] - 14.0, p[0] + 14.0], [p[1] - 14.0, p[1] + 14.0], [z + 112.0, z + 130.0], BLACK);
            }
            eye(c, a, b, z + 45.0, s.inputs.get(i));
        }
    }
    // A lamp on a post tells that the chute is full.
    let [x, y, z] = at(h.full + 200.0, -half - 55.0, 0.0);
    let on = s.outputs.get(Out::LampLeft1 as u8 + k as u8);
    c.tube([x, y, 0.0], [x, y, z + 520.0], 16.0, DARK);
    c.tube([x, y, z + 520.0], [x, y, z + 640.0], 45.0, if on { rgb(0xFF3A30) } else { rgb(0x5A2322) });
    c.tube([x, y, z + 640.0], [x, y, z + 655.0], 45.0, DARK);
    c.block([x - 90.0, x + 90.0], [y - 8.0, y + 8.0], [z + 330.0, z + 480.0], color);
}

/// Rolling cage with the parcels of its chute. A full one goes and an empty one comes.
fn cage(c: &mut Scene, k: usize, m: &Cage) {
    let h = chute(k);
    let far = 1100.0 * (1.0 - (2.0 * m.swap / SWAP_TIME - 1.0).abs()) * (m.swap > 0.0) as u8 as f64;
    let [x, y] = h.world(h.end + CAGE_AT + far, 0.0);
    let (at, way) = ([x, y, 0.0], (h.way[0], h.way[1]));
    let (a, b) = (360.0, 440.0);
    c.turned(at, way, [-a, a], [-b, b], [CAGE_FLOOR - 40.0, CAGE_FLOOR], PLATE);
    for s in [-a + 20.0, a - 20.0] {
        for u in [-b + 20.0, b - 20.0] {
            c.turned(at, way, [s - 16.0, s + 16.0], [u - 16.0, u + 16.0], [CAGE_FLOOR, 1250.0], GREY);
            c.turned(at, way, [s - 35.0, s + 35.0], [u - 14.0, u + 14.0], [0.0, 100.0], BLACK);
        }
    }
    for z in [420.0, 700.0, 980.0, 1225.0] {
        c.turned(at, way, [a - 30.0, a - 12.0], [-b + 36.0, b - 36.0], [z, z + 22.0], GREY);
        for u in [-b + 12.0, b - 30.0] {
            c.turned(at, way, [-a + 36.0, a - 36.0], [u, u + 18.0], [z, z + 22.0], GREY);
        }
    }
    for (side, stack) in [-1.0, 1.0].into_iter().zip(&m.stacks) {
        for p in stack {
            let [l, w, high] = p.size;
            let (l, w) = (l.min(660.0) / 2.0, w / 2.0);
            let u = side * 205.0;
            let z = CAGE_FLOOR + p.z;
            c.turned(at, way, [-l, l], [u - w, u + w], [z, z + high - 4.0], paint(p.dest));
            c.turned(at, way, [-l - 1.0, l + 1.0], [u - 22.0, u + 22.0], [z + 1.0, z + high - 2.0], tape(paint(p.dest)));
        }
    }
}

fn paint(dest: u16) -> Color {
    COLORS[if (1..=6).contains(&dest) { dest as usize - 1 } else { 6 }]
}

/// A lighter shade for the tape on a carton.
fn tape(c: Color) -> Color {
    let up = |v: u8| v + (255 - v) / 2;
    Color::from_rgb(up(c.r()), up(c.g()), up(c.b()))
}

/// A carton with tape and a barcode label, in the colour of its destination.
fn parcel(c: &mut Scene, p: &Parcel) {
    // In a chute it leans with the rollers.
    let height = |q: [f64; 2]| match p.chute {
        Some(k) => {
            let h = chute(k);
            let mid = h.local(p.at)[0];
            let lean = (mid / 250.0).clamp(0.0, 1.0);
            chute_z(mid) - lean * SLOPE * (h.local(q)[0] - mid)
        }
        None => TOP,
    };
    let at = |a: f64, b: f64, up: f64| {
        let q = p.point(a, b);
        [q[0], q[1], height(q) + 2.0 + up]
    };
    let [l, w, high] = p.size;
    let ring = |a: f64, b: f64, up: f64| [at(-a, -b, up), at(a, -b, up), at(a, b, up), at(-a, b, up)];
    let shape = |a: f64, b: f64, z: [f64; 2]| {
        let ([a0, b0, c0, d0], [e, f, g, h]) = (ring(a, b, z[0]), ring(a, b, z[1]));
        [a0, b0, c0, d0, e, f, g, h]
    };
    // A label that nobody can read is on a brown carton.
    let color = paint(if p.unreadable { 0 } else { p.dest });
    c.body(shape(0.5, 0.5, [0.0, high]), color);
    c.body(shape(0.5 + 1.0 / l, 25.0 / w, [1.0, high + 2.0]), tape(color));
    let mut patch = |a: [f64; 2], b: [f64; 2], up: f64, color: Color| {
        let f = |x: f64, y: f64| at(x / l, y / w, up);
        c.side([f(a[0], b[0]), f(a[1], b[0]), f(a[1], b[1]), f(a[0], b[1])], color);
    };
    patch([-60.0, 60.0], [-45.0, 45.0], high + 5.0, rgb(0xFFFFFF));
    let dark = if p.unreadable { rgb(0xB9BEC3) } else { BLACK };
    for (x, wide) in [(-48.0, 8.0), (-32.0, 14.0), (-10.0, 6.0), (4.0, 14.0), (26.0, 8.0), (40.0, 10.0)] {
        patch([x, x + wide], [-32.0, 32.0], high + 8.0, dark);
    }
}

/// Light barrier between two points: two heads, and the light between them.
fn eye(c: &mut Scene, a: [f64; 2], b: [f64; 2], z: f64, on: bool) {
    for [x, y] in [a, b] {
        c.block([x - 16.0, x + 16.0], [y - 18.0, y + 18.0], [z - 25.0, z + 25.0], BLACK);
        c.block([x - 8.0, x + 8.0], [y - 8.0, y + 8.0], [z - 60.0, z - 25.0], GREY);
        c.glow([x - 13.0, x + 13.0], [y - 14.0, y + 14.0], [z + 25.0, z + if on { 58.0 } else { 40.0 }], if on { LIT } else { UNLIT });
    }
    let (r, color) = if on { (7.0, rgb(0xFF2A1A)) } else { (2.5, rgb(0xC05048)) };
    c.tube([a[0], a[1], z], [b[0], b[1], z], r, color);
}

/// A gear motor on the side of the viewer.
fn motor(c: &mut Scene, x: f64, z: f64) {
    let y = -HALF - 45.0;
    c.block([x - 65.0, x + 65.0], [y - 40.0, y], [z - 65.0, z + 65.0], YELLOW);
    c.tube([x, y - 40.0, z], [x, y - 230.0, z], 50.0, BLUE);
    c.tube([x, y - 230.0, z], [x, y - 255.0, z], 44.0, DARK);
}

pub fn names(_: &Shown) -> Vec<(Point, &'static str)> {
    let mid = |k: usize, s: f64| {
        let [x, y] = chute(k).world(s, 0.0);
        [x, y, chute_z(s)]
    };
    let mut list = vec![
        ([DOOR[1], -400.0, 1400.0], "Cửa nhận hàng"),
        ([-3700.0, 0.0, TOP], "Băng cấp"),
        ([-3000.0, 0.0, TOP], "Băng tách"),
        ([SCAN, -HALF - 110.0, 1630.0], "Máy quét mã vạch"),
        ([-1000.0, -HALF - 70.0, TOP - 100.0], "Bộ đo băng"),
        ([BED[0] + 325.0, 0.0, TOP], "Bàn bánh xe 1"),
        ([BED[1] + 325.0, 0.0, TOP], "Bàn bánh xe 2"),
        ([BED[2] + 325.0, 0.0, TOP], "Bàn bánh xe 3"),
        (mid(6, 900.0), "Cuối băng"),
        ([CABINET[0] + 300.0, CABINET[1], 1700.0], "Tủ điều khiển"),
    ];
    for (k, name) in ["Máng trái 1", "Máng phải 1", "Máng trái 2", "Máng phải 2", "Máng trái 3", "Máng phải 3"].into_iter().enumerate() {
        list.push((mid(k, 1100.0), name));
    }
    for (m, ([x, y, z], w)) in SPEC.modules.iter().zip(IO_BOX) {
        list.push(([x + w / 2.0, y, z + IO_HIGH / 2.0], m.name));
    }
    list
}
