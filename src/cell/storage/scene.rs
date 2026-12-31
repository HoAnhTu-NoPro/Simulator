//! The warehouse in space, drawn with the blocks and tubes of the palletizer.

use super::machine::{Load, STRANGE, Store};
use super::*;
use crate::gui::{BLACK, BLUE, DARK, GREY, IO_HIGH, ORANGE, STEEL, YELLOW, rgb};
use eframe::egui::Color32 as Color;

const FRAME: Color = rgb(0x3E5A78);
const BELT_GREEN: Color = rgb(0x35A853);
const CLEAT: Color = rgb(0x1E7A39);
const RED: Color = rgb(0xFF3020);
const UNLIT: Color = rgb(0x2E7D32);

/// Back of the racks, and the outer faces of the frames of a conveyor.
const DEEP: f64 = 1040.0;
const FRAME_X: [f64; 2] = [208.0, 248.0];
const MAST_TOP: f64 = 2980.0;
/// Middles of the two masts beside the middle of the carriage.
const MAST: f64 = 335.0;
/// Low corner and width of the enclosures at the conveyors, in the order of the modules.
const IO_BOX: [(Point, f64); 2] = [([X0 - 640.0, -2350.0, 800.0], 250.0), ([X0 + PITCH_X + 330.0, -2350.0, 800.0], 250.0)];
/// The one on the crane, beside the position of X.
const IO_CRANE: (Point, f64) = ([430.0, -70.0, 420.0], 240.0);
const CABINET: [f64; 2] = [2950.0, -1050.0];

/// Middle of the infeed and of the outfeed.
const LINES: [f64; 2] = [X0, X0 + PITCH_X];

fn color(kind: u8) -> Color {
    match kind {
        1 => rgb(0xD94A3D),
        2 => rgb(0x2BA58A),
        3 => rgb(0x3B7FD9),
        _ => rgb(0x9C5BC4),
    }
}

fn darker(c: Color) -> Color {
    let k = |x: u8| (x as f32 * 0.62) as u8;
    Color::from_rgb(k(c.r()), k(c.g()), k(c.b()))
}

pub fn draw(m: &Store, c: &mut Scene, s: &Shown) {
    c.grid(s.dark, 500.0);
    floor(c, s);
    rack(c, 1.0, 0);
    rack(c, -1.0, NEAR_FIRST);
    conveyors(c, m, s);
    for (k, t) in m.bins.iter().enumerate() {
        if let Some(t) = t {
            let (side, column, level) = place(k);
            tote(c, t, [X0 + PITCH_X * column as f64 + t.x, side * REACH + t.y, SHELF + PITCH_Z * level as f64]);
        }
    }
    for (list, x) in [&m.feed, &m.exit].into_iter().zip(LINES) {
        list.iter().for_each(|t| tote(c, t, [x, t.y, BELT]));
    }
    plates(c);
    crane(c, m, s);
    c.control_cabinet(CABINET, s.lamps());
    for ((at, w), state) in IO_BOX.into_iter().zip(&s.modules) {
        c.io_module(at, w, *state);
        let x = at[0] + w / 2.0;
        c.block([x - 25.0, x + 25.0], [at[1] + 20.0, at[1] + 70.0], [0.0, at[2]], STEEL);
        c.block([x - 90.0, x + 90.0], [at[1] - 40.0, at[1] + 130.0], [0.0, 12.0], GREY);
    }
}

fn floor(c: &mut Scene, s: &Shown) {
    let line = |x: f64| ([x - 250.0, x + 250.0], [BELT_NEAR, BELT_FAR]);
    let end = X0 + 9.5 * PITCH_X;
    let below = [
        ([X0 - 260.0, end], [FACE, DEEP]),
        ([X0 + 1.5 * PITCH_X, end], [-DEEP, -FACE]),
        line(LINES[0]),
        line(LINES[1]),
        ([CABINET[0], CABINET[0] + 600.0], [CABINET[1], CABINET[1] + 400.0]),
    ];
    c.shadows(&below, s.dark, 60.0);
    // Yellow edge of the aisle, where nobody may walk.
    for x in [[X0 - 1050.0, X0 - 1000.0], [2340.0 + 1150.0, 2340.0 + 1200.0]] {
        c.mark(x, [-FACE, FACE], 6.0, YELLOW);
    }
    // Arrows before the conveyors: in on the left, out on the right.
    for (x, way, color) in [(LINES[0], 1.0, rgb(0x2FA84F)), (LINES[1], -1.0, ORANGE)] {
        let y = BELT_NEAR - 330.0;
        c.mark([x - 45.0, x + 45.0], [y - 170.0, y + 170.0], 6.0, color);
        let (tip, foot) = (y + way * 260.0, y + way * 40.0);
        let (l, r) = ([x - way * 150.0, foot, 7.0], [x + way * 150.0, foot, 7.0]);
        c.side([l, r, [x, tip, 7.0], [x, tip, 7.0]], color);
    }
    // Rail of the crane on the floor, and the guide above.
    let x = [X0 - 960.0, 2340.0 + 1110.0];
    c.block(x, [-75.0, 75.0], [0.0, 12.0], GREY);
    c.block(x, [-28.0, 28.0], [12.0, 70.0], DARK);
    c.block(x, [-22.0, 22.0], [MAST_TOP + 60.0, MAST_TOP + 110.0], DARK);
    for x in x {
        let y = if x < 0.0 { x + 15.0 } else { x - 15.0 };
        c.block([y - 20.0, y + 20.0], [-60.0, 60.0], [12.0, 230.0], ORANGE);
    }
    for k in [0, 5, 10] {
        let x = X0 + PITCH_X * (k as f64 - 0.5);
        c.block([x - 20.0, x + 20.0], [22.0, FACE + 40.0], [MAST_TOP + 70.0, MAST_TOP + 105.0], DARK);
        c.block([x - 20.0, x + 20.0], [FACE + 5.0, FACE + 45.0], [SHELF + 5.0 * PITCH_Z + 300.0, MAST_TOP + 70.0], DARK);
    }
}

/// Posts, beams and the brackets that carry the totes; the middle stays open for the fork.
fn rack(c: &mut Scene, side: f64, first: usize) {
    let levels = if side > 0.0 { LEVELS } else { NEAR_LEVELS };
    let y = |a: f64, b: f64| if side > 0.0 { [a, b] } else { [-b, -a] };
    let edge = |k: usize| X0 + PITCH_X * (k as f64 - 0.5);
    let top = SHELF + PITCH_Z * (levels as f64 - 1.0) + 300.0;
    let half = POST / 2.0;
    let whole = [edge(first) - half, edge(COLUMNS) + half];
    for k in first..=COLUMNS {
        let x = edge(k);
        for y in [y(FACE + 2.0, FACE + 52.0), y(DEEP - 50.0, DEEP)] {
            c.block([x - half, x + half], y, [0.0, top], FRAME);
            c.block([x - 60.0, x + 60.0], [y[0] - 20.0, y[1] + 20.0], [0.0, 10.0], GREY);
        }
        // Braces between the front post and the rear one.
        for l in 0..levels {
            let z = SHELF + PITCH_Z * l as f64;
            c.block([(x - 95.0).max(whole[0]), (x + 95.0).min(whole[1])], y(FACE + 5.0, DEEP - 5.0), [z - 14.0, z], GREY);
        }
    }
    for l in 0..levels {
        let z = SHELF + PITCH_Z * l as f64;
        for y in [y(FACE, FACE + 30.0), y(DEEP - 28.0, DEEP + 2.0)] {
            c.block(whole, y, [z + BEAM[0], z + BEAM[1]], ORANGE);
        }
    }
    c.block(whole, y(DEEP - 30.0, DEEP), [top - 40.0, top], FRAME);
}

/// A plastic box with a rim, filled, with a label on both short sides.
fn tote(c: &mut Scene, t: &Load, [x, y, z]: Point) {
    let color = color(t.kind);
    let [hx, hy, high] = [TOTE[0] / 2.0, TOTE[1] / 2.0, TOTE[2]];
    c.block([x - hx + 14.0, x + hx - 14.0], [y - hy + 14.0, y + hy - 14.0], [z, z + high - 34.0], color);
    c.block([x - hx, x + hx], [y - hy, y + hy], [z + high - 34.0, z + high], color);
    c.mark([x - hx + 22.0, x + hx - 22.0], [y - hy + 22.0, y + hy - 22.0], z + high + 0.5, darker(color));
    // Cartons inside, not the same in every tote.
    for k in 0..4u32 {
        if k != t.id % 4 && t.id.wrapping_mul(7) >> k & 1 == 0 {
            continue;
        }
        let a = x + if k % 2 == 0 { -85.0 } else { 85.0 };
        let b = y + if k < 2 { -130.0 } else { 130.0 };
        c.mark([a - 72.0, a + 72.0], [b - 112.0, b + 112.0], z + high + 1.0, if k % 3 == 0 { rgb(0xC9A778) } else { rgb(0xB8925F) });
    }
    if t.kind != STRANGE {
        for [a, b] in [[y - hy + 11.0, y - hy + 14.0], [y + hy - 14.0, y + hy - 11.0]] {
            c.block([x - 75.0, x + 75.0], [a, b], [z + 60.0, z + 140.0], rgb(0xF6F7F8));
        }
    }
}

fn conveyors(c: &mut Scene, m: &Store, s: &Shown) {
    let on = |i: In| s.inputs.input(i);
    // Every conveyor has a long belt outside and a short one at the crane.
    let parts = [[BELT_NEAR, BELT_SPLIT - 20.0], [BELT_SPLIT + 20.0, BELT_FAR]];
    for (k, x) in LINES.into_iter().enumerate() {
        let runs = if k == 0 { [m.travel[0], m.travel[1]] } else { [-m.travel[3], -m.travel[2]] };
        for (y, run) in parts.into_iter().zip(runs) {
            strands(c, x, y, run);
            for side in [-1.0, 1.0] {
                let a = [x + side * FRAME_X[0], x + side * FRAME_X[1]];
                c.block([a[0].min(a[1]), a[0].max(a[1])], y, [BELT - 120.0, BELT + 12.0], STEEL);
            }
        }
        for y in [BELT_NEAR + 250.0, -2300.0, BELT_SPLIT, BELT_FAR - 90.0] {
            for side in [-1.0, 1.0] {
                let a = x + side * 228.0;
                c.block([a - 25.0, a + 25.0], [y - 25.0, y + 25.0], [0.0, BELT - 120.0], STEEL);
                c.block([a - 50.0, a + 50.0], [y - 50.0, y + 50.0], [0.0, 10.0], GREY);
            }
            c.block([x - 205.0, x + 205.0], [y - 18.0, y + 18.0], [BELT - 165.0, BELT - 125.0], STEEL);
        }
        // Guides beside the totes, but not where the crane works.
        for side in [-1.0, 1.0] {
            let a = x + side * 226.0;
            c.tube([a, BELT_NEAR + 40.0, BELT + 95.0], [a, -1120.0, BELT + 95.0], 9.0, YELLOW);
            for y in [BELT_NEAR + 60.0, -2650.0, -1950.0, -1200.0] {
                c.tube([a, y, BELT + 10.0], [a, y, BELT + 95.0], 7.0, YELLOW);
            }
        }
        // Motors under the outer belt and the inner one, on the free side.
        let way = if k == 0 { -1.0 } else { 1.0 };
        for y in [-1750.0, -1180.0] {
            motor(c, [x + way * FRAME_X[1], y, BELT - 60.0], way);
        }
    }
    // End stops of the infeed, low enough for a lifted tote, and of the outfeed.
    for a in [-150.0, 150.0] {
        c.block([X0 + a - 35.0, X0 + a + 35.0], [-REACH + 302.0, -REACH + 316.0], [BELT - 20.0, BELT + 24.0], ORANGE);
    }
    c.block([LINES[1] - 205.0, LINES[1] + 205.0], [OUTER - 316.0, OUTER - 302.0], [BELT - 20.0, BELT + 70.0], ORANGE);
    for (x, y, i) in [
        (LINES[0], EYE_FEED, In::FeedReady),
        (LINES[0], -REACH + 280.0, In::AtPickup),
        (LINES[1], EYE_DROP, In::AtDrop),
        (LINES[1], EYE_PASSED, In::OutPassed),
        (LINES[1], OUTER - 280.0, In::AtExit),
    ] {
        eye(c, x, y, on(i));
    }
    // The code reader looks at the side of the tote.
    let (x, y) = (X0 - 330.0, -REACH - 60.0);
    c.block([x - 20.0, x + 20.0], [y - 20.0, y + 20.0], [0.0, BELT + 70.0], STEEL);
    c.block([x - 45.0, x + 45.0], [y - 45.0, y + 45.0], [BELT + 70.0, BELT + 150.0], BLACK);
    let read = on(In::CodeA) || on(In::CodeB);
    c.glow([x + 45.0, x + 50.0], [y - 30.0, y + 30.0], [BELT + 90.0, BELT + 130.0], if read { RED } else { rgb(0x702020) });
    c.glow([x - 25.0, x + 25.0], [y - 25.0, y + 25.0], [BELT + 150.0, BELT + 165.0], if read { rgb(0x30FF60) } else { UNLIT });
}

/// Two narrow belts along Y with room for the fork between them.
fn strands(c: &mut Scene, x: f64, [y0, y1]: [f64; 2], run: f64) {
    const PITCH: f64 = 180.0;
    for side in [-1.0, 1.0] {
        let (a, b) = (x + side * 110.0, x + side * 195.0);
        let x = [a.min(b), a.max(b)];
        c.block(x, [y0 + 35.0, y1 - 35.0], [BELT - 70.0, BELT], BELT_GREEN);
        for y in [y0 + 35.0, y1 - 35.0] {
            c.drum([x[0], y, BELT - 35.0], [x[1], y, BELT - 35.0], 35.0, BELT_GREEN, Some(-run / 35.0));
        }
        let mut y = y0 + 35.0 + run.rem_euclid(PITCH);
        while y < y1 - 70.0 {
            c.mark(x, [y, y + 35.0], BELT + 0.8, CLEAT);
            y += PITCH;
        }
    }
}

/// A motor along X with its gear; `way` is 1 to the right.
fn motor(c: &mut Scene, [x, y, z]: Point, way: f64) {
    let to = |d: f64| x + way * d;
    c.block([x.min(to(50.0)), x.max(to(50.0))], [y - 55.0, y + 55.0], [z - 55.0, z + 55.0], YELLOW);
    c.tube([to(50.0), y, z], [to(190.0), y, z], 42.0, BLUE);
    c.tube([to(190.0), y, z], [to(210.0), y, z], 37.0, DARK);
}

/// Light barrier across a conveyor: two heads, and the light between them.
fn eye(c: &mut Scene, x: f64, y: f64, on: bool) {
    let z = BELT + 50.0;
    for a in [x - 262.0, x + 262.0] {
        c.block([a - 14.0, a + 14.0], [y - 14.0, y + 14.0], [z - 60.0, z + 22.0], BLACK);
        c.glow([a - 11.0, a + 11.0], [y - 11.0, y + 11.0], [z + 22.0, z + if on { 46.0 } else { 34.0 }], if on { RED } else { UNLIT });
    }
    let (r, color) = if on { (4.0, rgb(0xFF2A1A)) } else { (2.0, rgb(0xC05048)) };
    c.glow([x - 248.0, x + 248.0], [y - r, y + r], [z - r, z + r], color);
}

/// Plates for the test of the bin eyes, on posts left of the racks.
fn plates(c: &mut Scene) {
    let x = X0 + PLATE;
    for side in [-1.0, 1.0] {
        let y = |a: f64, b: f64| if side > 0.0 { [a, b] } else { [-b, -a] };
        c.block([x - 20.0, x + 20.0], y(FACE + 50.0, FACE + 90.0), [0.0, 390.0], STEEL);
        c.block([x - 60.0, x + 60.0], y(FACE + 30.0, FACE + 50.0), [330.0, 390.0], YELLOW);
    }
}

fn crane(c: &mut Scene, m: &Store, s: &Shown) {
    let on = |i: In| s.inputs.input(i);
    let (x, top, y) = (X0 + s.axes[X], Z0 + s.axes[Z], s.axes[FORK]);
    // Truck with its wheels, and the drive of X.
    c.block([x - 520.0, x + 700.0], [-65.0, 65.0], [85.0, 200.0], YELLOW);
    for a in [-450.0, 620.0] {
        c.drum([x + a, -34.0, 125.0], [x + a, 34.0, 125.0], 55.0, DARK, Some(s.axes[X] / 55.0));
        c.block([x + a - 75.0, x + a + 75.0], [-72.0, 72.0], [110.0, 215.0], DARK);
    }
    c.block([x - 510.0, x - 400.0], [-130.0, -65.0], [95.0, 205.0], YELLOW);
    c.tube([x - 455.0, -130.0, 150.0], [x - 455.0, -290.0, 150.0], 46.0, BLUE);
    c.tube([x - 455.0, -290.0, 150.0], [x - 455.0, -312.0, 150.0], 40.0, DARK);
    // Two masts with the guide of the carriage, and the head with its rollers.
    for a in [-MAST, MAST] {
        c.block([x + a - 45.0, x + a + 45.0], [-60.0, 60.0], [200.0, MAST_TOP], YELLOW);
        let inner = x + a - a.signum() * 49.0;
        c.block([inner - 4.0, inner + 4.0], [-22.0, 22.0], [230.0, MAST_TOP - 40.0], GREY);
    }
    c.block([x - MAST - 90.0, x + MAST + 90.0], [-60.0, 60.0], [MAST_TOP, MAST_TOP + 45.0], YELLOW);
    for a in [-MAST, MAST] {
        for b in [-42.0, 42.0] {
            c.tube([x + a, b, MAST_TOP + 45.0], [x + a, b, MAST_TOP + 95.0], 20.0, BLACK);
        }
    }
    // Hoist: motor at the foot of a mast, belts up to the head and down to the carriage.
    let a = x + MAST + 45.0;
    c.block([a, a + 60.0], [-70.0, 70.0], [215.0, 355.0], DARK);
    c.tube([x + MAST, -60.0, 285.0], [x + MAST, -240.0, 285.0], 55.0, BLUE);
    c.tube([x + MAST, -240.0, 285.0], [x + MAST, -265.0, 285.0], 48.0, DARK);
    for a in [-240.0, 240.0] {
        c.block([x + a - 5.0, x + a + 5.0], [-18.0, 18.0], [top - 60.0, MAST_TOP], BLACK);
    }
    // Beacon that tells people that the crane is at work.
    let lit = s.outputs.output(Out::Beacon);
    c.tube([x, 0.0, MAST_TOP + 45.0], [x, 0.0, MAST_TOP + 65.0], 45.0, DARK);
    c.tube([x, 0.0, MAST_TOP + 65.0], [x, 0.0, MAST_TOP + 160.0], 40.0, if lit { rgb(0xFFB428) } else { rgb(0x7A5A20) });

    // Carriage: a table between the masts with walls beside the tote.
    c.block([x - 286.0, x + 286.0], [-335.0, 335.0], [top - 130.0, top - 78.0], STEEL);
    for a in [-1.0, 1.0] {
        let wall = [x + a * 262.0 - 12.0, x + a * 262.0 + 12.0];
        c.block(wall, [-150.0, 150.0], [top - 78.0, top + 200.0], STEEL);
        c.block(wall, [-335.0, 335.0], [top - 78.0, top + 20.0], STEEL);
        // Beams that see whether something sticks out, up both edges.
        for b in [-345.0, 345.0] {
            c.block([wall[0], wall[1]], [b - 10.0, b + 10.0], [top - 40.0, top + 70.0], BLACK);
        }
    }
    let clear = on(In::CarriageClear);
    for b in [-345.0, 345.0] {
        let (r, color) = if clear { (1.5, rgb(0xC05048)) } else { (4.0, rgb(0xFF2A1A)) };
        c.glow([x - 250.0, x + 250.0], [b - r, b + r], [top + 48.0 - r, top + 48.0 + r], color);
    }
    // Eyes that look into the bins, one to each side.
    for (side, i) in [(1.0, In::BinFar), (-1.0, In::BinNear)] {
        let y = |a: f64, b: f64| if side > 0.0 { [a, b] } else { [-b, -a] };
        c.block([x + 215.0, x + 250.0], y(300.0, 350.0), [top + 35.0, top + 85.0], BLACK);
        c.glow([x + 218.0, x + 247.0], y(305.0, 345.0), [top + 85.0, top + 100.0], if on(i) { RED } else { UNLIT });
    }
    c.glow([x - 250.0, x - 215.0], [-320.0, -290.0], [top + 20.0, top + 40.0], if on(In::ForkCentred) { rgb(0x30FF60) } else { rgb(0x702020) });
    // The three parts of the fork; the middle one goes half the way.
    c.block([x - 105.0, x + 105.0], [-FORK_HALF, FORK_HALF], [top - 78.0, top - 52.0], DARK);
    c.block([x - 62.0, x + 62.0], [y / 2.0 - FORK_HALF, y / 2.0 + FORK_HALF], [top - 52.0, top - 26.0], GREY);
    c.block([x - 80.0, x + 80.0], [y - FORK_HALF, y + FORK_HALF], [top - 26.0, top], rgb(0xD5DADF));
    for k in [-1.0, 1.0] {
        c.mark([x + k * 55.0 - 14.0, x + k * 55.0 + 14.0], [y - FORK_HALF + 30.0, y + FORK_HALF - 30.0], top + 0.8, DARK);
    }
    c.tube([x - 105.0, 200.0, top - 105.0], [x - 240.0, 200.0, top - 105.0], 34.0, BLUE);
    if let Some(t) = &m.held {
        tote(c, t, [x + t.x, y + t.y, top]);
    }
    let ([a, b, z], w) = IO_CRANE;
    if let Some(state) = s.modules.get(2) {
        c.io_module([x + a, b, z], w, *state);
        c.block([x + a + w / 2.0 - 30.0, x + a + w / 2.0 + 30.0], [b + 20.0, b + 65.0], [200.0, z], DARK);
    }
}

pub fn names(m: &Store, s: &Shown) -> Vec<(Point, &'static str)> {
    let (x, top, y) = (X0 + s.axes[X], Z0 + s.axes[Z], s.axes[FORK]);
    let mut list = vec![
        ([1300.0, FACE, SHELF + 4.6 * PITCH_Z], "Kệ cao"),
        ([1800.0, -DEEP, SHELF + 60.0], "Kệ thấp"),
        ([LINES[0], BELT_NEAR + 150.0, BELT], "Băng nhập"),
        ([LINES[1], BELT_NEAR + 150.0, BELT], "Băng xuất"),
        ([X0 - 330.0, -REACH - 60.0, BELT + 150.0], "Đầu đọc mã"),
        ([x + MAST, 0.0, 2500.0], "Cột cẩu"),
        ([x - 286.0, -335.0, top - 100.0], "Bàn nâng"),
        ([x, y - FORK_HALF, top], "Càng co duỗi"),
        ([x - 455.0, -300.0, 150.0], "Động cơ X"),
        ([x + MAST, -250.0, 285.0], "Động cơ Z"),
        ([x, 0.0, MAST_TOP + 130.0], "Đèn báo cẩu chạy"),
        ([X0 + PLATE, -FACE - 40.0, 360.0], "Tấm thử mắt thần"),
        ([CABINET[0] + 300.0, CABINET[1], 1700.0], "Tủ điều khiển"),
        ([x + IO_CRANE.0[0] + IO_CRANE.1 / 2.0, IO_CRANE.0[1], IO_CRANE.0[2] + IO_HIGH / 2.0], "IO_Cau"),
    ];
    for ((at, w), name) in IO_BOX.into_iter().zip(["IO_Nhap", "IO_Xuat"]) {
        list.push(([at[0] + w / 2.0, at[1], at[2] + IO_HIGH / 2.0], name));
    }
    if m.held.is_some() {
        list.push(([x, y - 300.0, top + 110.0], "Thùng trên càng"));
    }
    list
}
