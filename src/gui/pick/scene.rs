//! The pick and place machine in space, drawn with the blocks and tubes of the
//! palletizer. World coordinates as in `crate::pick`, in mm.

use crate::gui::pallet::scene::*;
use crate::path::Point;
use crate::pick::*;
use eframe::egui::Color32 as Color;

const GOOD_PART: Color = rgb(0x3FA7E0);
const BAD_PART: Color = rgb(0xE0453A);
const TRAY_COLOR: Color = rgb(0x59636D);
const CUP: Color = rgb(0xD8552B);

/// Ends of the space that the default view shows.
pub const BOUNDS: (Point, Point) = ([-1950.0, -1000.0, 0.0], [1560.0, 700.0, 2000.0]);

/// Middles of the gantry posts, and the top of the rails on them.
const POST_X: [f64; 2] = [-520.0, 620.0];
const POST_Y: [f64; 2] = [-1010.0, 330.0];
const RAIL_Z: f64 = 1440.0;
/// Enclosures of the I/O modules, in the order of `MODULES`: low corner and width.
const IO_BOX: [(Point, f64); 2] = [([-980.0, 150.0, 900.0], 240.0), ([-980.0, -1010.0, 330.0], 260.0)];
/// Near corner of the control cabinet.
const CABINET: [f64; 2] = [800.0, 260.0];

/// What one picture shows.
pub struct Shown {
    pub machine: Machine,
    pub inputs: Bits,
    pub outputs: Bits,
    pub dark: bool,
    /// Whether each I/O module is reachable, and whether it is in OP.
    pub modules: [(bool, bool); 2],
}

/// Names of the parts and the points that the lines to them end on.
pub fn names(s: &Shown) -> Vec<(Point, &'static str)> {
    let [x, y, z] = tip(s.machine.axes);
    let mut list = vec![
        ([-1750.0, -100.0, 1100.0], "Máng cấp phôi"),
        ([-1450.0, -700.0, 1250.0], "Kho khay rỗng"),
        ([-300.0, -80.0, BELT_Z], "Băng cấp phôi"),
        ([1050.0, TRAY_Y, BELT_Z + 20.0], "Khay đã xếp"),
        ([x, y, z + 20.0], "Đầu hút"),
        ([x, y - 30.0, z + 520.0], "Trục Z"),
        ([(x + POST_X[1]) / 2.0, y + 60.0, RAIL_Z + 90.0], "Trục X"),
        ([POST_X[1], (y + POST_Y[1]) / 2.0, RAIL_Z], "Trục Y"),
        ([STOPPER_X + 7.0, TRAY_Y - 120.0, BELT_Z + 30.0], "Chặn khay"),
        ([0.0, TRAY_Y - 230.0, BELT_Z + 25.0], "Kẹp khay"),
        ([300.0, BIN.1[1] - 40.0, BIN_Z], "Thùng phôi lỗi"),
        ([CABINET[0] + 300.0, CABINET[1], 1700.0], "Tủ điều khiển"),
    ];
    for (m, (at, w)) in MODULES.iter().zip(IO_BOX) {
        list.push(([at[0] + w / 2.0, at[1], at[2] + IO_HIGH / 2.0], m.name));
    }
    list
}

pub fn build(c: &mut Scene, s: &Shown) {
    let m = &s.machine;
    c.grid(s.dark, 500.0);
    let below = [
        ([-1930.0, 90.0], [-130.0, 130.0]),
        ([TRAY_BELT.0, TRAY_BELT.1], [TRAY_Y - 230.0, TRAY_Y + 230.0]),
        (BIN.0, BIN.1),
        ([CABINET[0], CABINET[0] + 600.0], [CABINET[1], CABINET[1] + 400.0]),
    ];
    c.shadows(&below, s.dark, 45.0);
    part_line(c, s);
    tray_line(c, s);
    bin(c, m);
    gantry(c, m);
    c.control_cabinet(CABINET, [s.outputs.output(Out::LampGreen), s.outputs.output(Out::LampRed)]);
    for ((at, w), state) in IO_BOX.into_iter().zip(s.modules) {
        c.io_module(at, w, state);
    }
    let trays = m.trays.iter().flat_map(|t| &t.parts);
    for p in m.parts.iter().chain(trays).chain(&m.held).chain(&m.dropped) {
        part(c, p.at, p.bad);
    }
}

fn part(c: &mut Scene, [x, y, z]: Point, bad: bool) {
    let h = PART / 2.0;
    let color = if bad { BAD_PART } else { GOOD_PART };
    c.block([x - h, x + h], [y - h, y + h], [z, z + PART_HEIGHT], color);
    // A turned step on top, where the cup holds it.
    c.tube([x, y, z + PART_HEIGHT], [x, y, z + PART_HEIGHT + 1.0], h * 0.7, if bad { rgb(0xF07A70) } else { rgb(0x8CD0F2) });
}

/// Feeder, belt, end stop, light barrier and colour sensor of the parts.
fn part_line(c: &mut Scene, s: &Shown) {
    let half = PART_BELT_WIDTH / 2.0;
    let (path, y) = ([[PART_BELT.0, BELT_Z], [PART_BELT.1, BELT_Z]], [-half, half]);
    c.belt(&path, y, s.machine.travel[0]);
    c.rails(&path, y, 80.0);
    for x in [-1100.0, -350.0, 40.0] {
        c.legs(x, [-half - 25.0, half + 25.0], BELT_Z - 80.0);
    }
    motor(c, [-60.0, half + 45.0, BELT_Z - 38.0], 1.0);
    // The feeder: a cabinet that the belt comes out of, with a hopper on it.
    c.block([-1930.0, -1535.0], [-200.0, 200.0], [870.0, 1150.0], STEEL);
    c.block([-1930.0, -1535.0], [-200.0, -90.0], [0.0, 870.0], STEEL);
    c.block([-1930.0, -1535.0], [90.0, 200.0], [0.0, 870.0], STEEL);
    c.block([-1930.0, -1710.0], [-90.0, 90.0], [0.0, 870.0], STEEL);
    c.block([-1880.0, -1585.0], [-206.0, -200.0], [930.0, 1090.0], BLUE);
    c.body(funnel([-1732.0, 0.0], 1150.0, [110.0, 110.0], 1420.0, [230.0, 230.0]), GREY);
    // End stop.
    c.block([PART_STOP, PART_STOP + 14.0], [-half, half], [BELT_Z + 2.0, BELT_Z + 40.0], ORANGE);
    eye(c, EYE_PICK, [-half - 25.0, half + 25.0], BELT_Z + 25.0, s.inputs.input(In::PartAtPick));
    // The colour sensor looks at the side of the part.
    c.block([-20.0, 0.0], [half + 10.0, half + 50.0], [BELT_Z + 10.0, BELT_Z + 45.0], BLACK);
    c.glow([-15.0, -5.0], [half + 20.0, half + 40.0], [BELT_Z + 45.0, BELT_Z + 55.0], if s.inputs.input(In::PartBad) { rgb(0xFF3020) } else { rgb(0x2E7D32) });
}

/// Magazine, belt, stopper, clamp and light barriers of the trays.
fn tray_line(c: &mut Scene, s: &Shown) {
    let m = &s.machine;
    let half = TRAY_BELT_WIDTH / 2.0;
    let (path, y) = ([[TRAY_BELT.0, BELT_Z], [TRAY_BELT.1, BELT_Z]], [TRAY_Y - half, TRAY_Y + half]);
    c.belt(&path, y, m.travel[1]);
    c.rails(&path, y, 80.0);
    for x in [-1600.0, -700.0, 200.0, 1350.0] {
        c.legs(x, [y[0] - 25.0, y[1] + 25.0], BELT_Z - 80.0);
    }
    motor(c, [1300.0, y[0] - 45.0, BELT_Z - 45.0], -1.0);
    for t in &m.trays {
        tray(c, t.x, BELT_Z);
    }
    // Empty trays wait in a frame above the start of the belt.
    let (x0, x1) = (TRAY_START - TRAY[0] / 2.0 - 25.0, TRAY_START + TRAY[0] / 2.0 + 25.0);
    for x in [[x0, x0 + 40.0], [x1 - 40.0, x1]] {
        for y in [[y[0] - 45.0, y[0] - 5.0], [y[1] + 5.0, y[1] + 45.0]] {
            c.block(x, y, [BELT_Z, 1290.0], STEEL);
        }
    }
    for y in [[y[0] - 45.0, y[0] - 15.0], [y[1] + 15.0, y[1] + 45.0]] {
        c.block([x0, x1], y, [845.0, 895.0], STEEL);
        c.block([x0, x1], y, [1250.0, 1290.0], STEEL);
    }
    for k in 0..9 {
        tray(c, TRAY_START, 860.0 + 40.0 * k as f64);
    }
    // The stopper rises between the trays, the clamp comes from both sides.
    let top = BELT_Z + 45.0 * (1.0 - m.stopper);
    if m.stopper < 1.0 {
        c.block([STOPPER_X, STOPPER_X + 14.0], [TRAY_Y - 130.0, TRAY_Y + 130.0], [BELT_Z - 5.0, top + 1.0], ORANGE);
    }
    for k in [-1.0, 1.0] {
        let face = TRAY[1] / 2.0 + 35.0 * (1.0 - m.clamp);
        let span = |a: f64, b: f64| if k > 0.0 { [TRAY_Y + a, TRAY_Y + b] } else { [TRAY_Y - b, TRAY_Y - a] };
        c.block([-70.0, 70.0], span(face, face + 12.0), [BELT_Z + 6.0, BELT_Z + 32.0], ORANGE);
        c.block([-9.0, 9.0], span(face + 12.0, 262.0), [BELT_Z + 12.0, BELT_Z + 28.0], GREY);
        c.block([-32.0, 32.0], span(262.0, 345.0), [BELT_Z - 6.0, BELT_Z + 44.0], BLACK);
        c.block([-32.0, 32.0], span(246.0, 345.0), [BELT_Z - 50.0, BELT_Z - 6.0], STEEL);
    }
    let y = [y[0] - 25.0, y[1] + 25.0];
    eye(c, EYE_TRAY, y, BELT_Z + 20.0, s.inputs.input(In::TrayAtPlace));
    eye(c, EYE_OUT, y, BELT_Z + 20.0, s.inputs.input(In::TrayOut));
}

/// A tray with walls between its cells.
fn tray(c: &mut Scene, x: f64, z: f64) {
    let (hx, hy) = (TRAY[0] / 2.0, TRAY[1] / 2.0);
    let (rim, wall) = (z + TRAY_RIM, z + 24.0);
    c.block([x - hx, x + hx], [TRAY_Y - hy, TRAY_Y + hy], [z, z + TRAY_FLOOR], TRAY_COLOR);
    for k in [-1.0, 1.0] {
        let (a, b) = (x + k * (hx - 3.0), TRAY_Y + k * (hy - 3.0));
        c.block([a - 3.0, a + 3.0], [TRAY_Y - hy, TRAY_Y + hy], [z + TRAY_FLOOR, rim], TRAY_COLOR);
        c.block([x - hx + 6.0, x + hx - 6.0], [b - 3.0, b + 3.0], [z + TRAY_FLOOR, rim], TRAY_COLOR);
    }
    let at = |k: u32, cells: u32| (k as f64 - cells as f64 / 2.0) * PITCH;
    for k in 1..CELLS[0] {
        let a = x + at(k, CELLS[0]);
        c.block([a - 3.0, a + 3.0], [TRAY_Y - hy + 6.0, TRAY_Y + hy - 6.0], [z + TRAY_FLOOR, wall], TRAY_COLOR);
    }
    for k in 1..CELLS[1] {
        let b = TRAY_Y + at(k, CELLS[1]);
        c.block([x - hx + 6.0, x + hx - 6.0], [b - 3.0, b + 3.0], [z + TRAY_FLOOR, wall], TRAY_COLOR);
    }
}

fn bin(c: &mut Scene, m: &Machine) {
    let ([x0, x1], [y0, y1]) = BIN;
    let z = [560.0, BIN_Z];
    c.block([x0, x1], [y0, y1], [z[0] - 8.0, z[0]], DARK);
    for x in [[x0, x0 + 6.0], [x1 - 6.0, x1]] {
        c.block(x, [y0, y1], z, ORANGE);
    }
    for y in [[y0, y0 + 6.0], [y1 - 6.0, y1]] {
        c.block([x0 + 6.0, x1 - 6.0], y, z, ORANGE);
    }
    for x in [x0 + 25.0, x1 - 25.0] {
        for y in [y0 + 25.0, y1 - 25.0] {
            c.block([x - 15.0, x + 15.0], [y - 15.0, y + 15.0], [0.0, z[0] - 8.0], STEEL);
        }
    }
    // It never looks more than half full.
    for k in 0..m.binned.min(8) {
        let (column, row) = ((k % 2) as f64, (k / 2 % 2) as f64);
        let at = [x0 + 65.0 + 105.0 * column, y0 + 55.0 + 95.0 * row, z[0] + (k / 4) as f64 * PART_HEIGHT];
        part(c, at, true);
    }
}

/// Four posts with two rails in Y, the bridge with the X carriage, and the Z slide.
fn gantry(c: &mut Scene, m: &Machine) {
    let h = 35.0;
    for x in POST_X {
        for y in POST_Y {
            c.block([x - h, x + h], [y - h, y + h], [0.0, RAIL_Z - 80.0], STEEL);
            c.block([x - 65.0, x + 65.0], [y - 65.0, y + 65.0], [0.0, 12.0], GREY);
        }
        c.block([x - h, x + h], [POST_Y[0] - h, POST_Y[1] + h], [RAIL_Z - 80.0, RAIL_Z], STEEL);
        c.block([x - 12.0, x + 12.0], [POST_Y[0] + 20.0, POST_Y[1] - 20.0], [RAIL_Z, RAIL_Z + 14.0], GREY);
        c.block([x - 28.0, x + 28.0], [POST_Y[0] - 40.0, POST_Y[0] - h], [RAIL_Z - 70.0, RAIL_Z - 10.0], DARK);
    }
    c.block([POST_X[0] + h, POST_X[1] - h], [POST_Y[1] - h, POST_Y[1] + h], [RAIL_Z - 80.0, RAIL_Z], STEEL);
    motor(c, [POST_X[1], POST_Y[1] + h, RAIL_Z - 40.0], 1.0);

    let [x, y, z] = tip(m.axes);
    let bridge = [y + 50.0, y + 130.0];
    for post in POST_X {
        c.block([post - 45.0, post + 45.0], [y, y + 180.0], [RAIL_Z + 14.0, RAIL_Z + 45.0], DARK);
    }
    c.block([POST_X[0] - 60.0, POST_X[1] + 60.0], bridge, [RAIL_Z + 45.0, RAIL_Z + 135.0], STEEL);
    for up in [60.0, 108.0] {
        c.block([POST_X[0] + 40.0, POST_X[1] - 40.0], [bridge[0] - 8.0, bridge[0]], [RAIL_Z + up, RAIL_Z + up + 12.0], GREY);
    }
    c.tube([POST_X[0] - 60.0, y + 90.0, RAIL_Z + 90.0], [POST_X[0] - 190.0, y + 90.0, RAIL_Z + 90.0], 36.0, BLUE);
    c.tube([POST_X[0] - 190.0, y + 90.0, RAIL_Z + 90.0], [POST_X[0] - 210.0, y + 90.0, RAIL_Z + 90.0], 32.0, DARK);

    // The carriage holds the guide and the motor of the Z slide.
    c.block([x - 60.0, x + 60.0], [y + 26.0, y + 42.0], [RAIL_Z + 30.0, RAIL_Z + 215.0], YELLOW);
    c.tube([x + 62.0, y + 10.0, RAIL_Z + 150.0], [x + 175.0, y + 10.0, RAIL_Z + 150.0], 32.0, BLUE);
    c.block([x - 28.0, x + 28.0], [y - 26.0, y + 26.0], [z + 75.0, z + 830.0], GREY);
    c.block([x - 6.0, x + 6.0], [y - 31.0, y - 26.0], [z + 90.0, z + 815.0], DARK);
    c.block([x - 36.0, x + 36.0], [y - 36.0, y + 36.0], [z + 60.0, z + 75.0], DARK);
    // Spring, then the cup.
    c.tube([x, y, z + 24.0], [x, y, z + 60.0], 10.0, STEEL);
    c.tube([x, y, z + 8.0], [x, y, z + 24.0], 14.0, CUP);
    c.tube([x, y, z], [x, y, z + 8.0], 20.0, CUP);
}

/// Corners of a funnel around the point `at`, from half sizes `a` to `b`.
fn funnel([x, y]: [f64; 2], low: f64, a: [f64; 2], high: f64, b: [f64; 2]) -> [Point; 8] {
    let level = |[dx, dy]: [f64; 2], z: f64| [[x - dx, y - dy, z], [x + dx, y - dy, z], [x + dx, y + dy, z], [x - dx, y + dy, z]];
    let ([a, b, c, d], [e, f, g, h]) = (level(a, low), level(b, high));
    [a, b, c, d, e, f, g, h]
}

/// A small motor along Y; `way` is -1 towards the viewer and 1 away from it.
fn motor(c: &mut Scene, [x, y, z]: Point, way: f64) {
    let to = |d: f64| y + way * d;
    c.block([x - 42.0, x + 42.0], [y.min(to(25.0)), y.max(to(25.0))], [z - 42.0, z + 42.0], YELLOW);
    c.tube([x, to(25.0), z], [x, to(135.0), z], 33.0, BLUE);
    c.tube([x, to(135.0), z], [x, to(150.0), z], 29.0, DARK);
}

/// Light barrier across a belt: two heads, and the light between them.
fn eye(c: &mut Scene, x: f64, [y0, y1]: [f64; 2], z: f64, on: bool) {
    let lamp = if on { rgb(0xFF3020) } else { rgb(0x2E7D32) };
    for y in [y0, y1] {
        c.block([x - 9.0, x + 9.0], [y - 11.0, y + 11.0], [z - 15.0, z + 15.0], BLACK);
        c.block([x - 5.0, x + 5.0], [y - 5.0, y + 5.0], [z - 45.0, z - 15.0], GREY);
        c.glow([x - 7.0, x + 7.0], [y - 8.0, y + 8.0], [z + 15.0, z + if on { 27.0 } else { 20.0 }], lamp);
    }
    let (r, color) = if on { (4.0, rgb(0xFF2A1A)) } else { (1.5, rgb(0xC05048)) };
    c.glow([x - r, x + r], [y0 + 11.0, y1 - 11.0], [z - r, z + r], color);
}
