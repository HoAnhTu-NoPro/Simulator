//! The wrapper in space, drawn with the blocks and tubes of the palletizer. The
//! renderer has no glass, so film on a load is mixed into the colours below it, and
//! free film is drawn as strips with gaps.

use super::machine::*;
use super::*;
use crate::gui::{BLACK, BLUE, DARK, GREY, IO_HIGH, ORANGE, STEEL, YELLOW, rgb};
use eframe::egui::Color32 as Color;

const FILM_COLOR: Color = rgb(0xD3ECFF);
const CARTON: [Color; 2] = [rgb(0xC9985A), rgb(0xBE8C4E)];
const SEAM: Color = rgb(0x7D5A30);
const WOOD: Color = rgb(0xD9AA6A);
const WOOD2: Color = rgb(0xB98A4E);
const RED: Color = rgb(0xFF3020);
const GREEN: Color = rgb(0x30E060);
const OFF: Color = rgb(0x1F5230);

/// Half sizes of the load, which stands a little inside the edge of its pallet.
const LOAD: [f64; 2] = [580.0, 480.0];
/// Mast of the film, column of the press, and where the film leaves its last roller.
const MAST: [f64; 2] = [0.0, -1420.0];
const COLUMN: [f64; 2] = [500.0, 1420.0];
const NOZZLE: [f64; 2] = [0.0, -1050.0];
/// The clamp on the edge of the table, while that is at home.
const CLAMP: f64 = -845.0;
const CABINET: [f64; 2] = [1500.0, 1000.0];
/// Low corners and widths of the enclosures of the I/O modules, in their order.
const IO_BOX: [(Point, f64); 3] = [([-2250.0, -700.0, 165.0], 250.0), ([1150.0, -700.0, 165.0], 270.0), ([-120.0, -1607.0, 1300.0], 240.0)];

fn mix(a: Color, b: Color, k: f64) -> Color {
    let m = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * k) as u8;
    Color::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// What `n` layers of film leave of a colour.
fn wrapped(color: Color, n: u8) -> Color {
    mix(color, FILM_COLOR, (1.0 - 0.74f64.powi(n as i32)).min(0.74))
}

/// A place on something that turns about the vertical axis at `x`.
fn turn([x, y, z]: Point, (c, s): (f64, f64), at: f64) -> Point {
    [at + x * c - y * s, x * s + y * c, z]
}

fn way(angle: f64) -> (f64, f64) {
    let (s, c) = angle.to_radians().sin_cos();
    (c, s)
}

pub fn draw(m: &Wrapper, c: &mut Scene, s: &Shown) {
    c.grid(s.dark, 500.0);
    let below = [
        (INFEED, [-560.0, 560.0]),
        (OUTFEED, [-560.0, 560.0]),
        ([-780.0, 780.0], [-780.0, 780.0]),
        ([MAST[0] - 200.0, MAST[0] + 200.0], [-1600.0, -1280.0]),
        ([COLUMN[0] - 200.0, COLUMN[0] + 200.0], [1280.0, 1600.0]),
        ([CABINET[0], CABINET[0] + 600.0], [CABINET[1], CABINET[1] + 400.0]),
    ];
    c.shadows(&below, s.dark, 60.0);
    let on = |i: In| s.inputs.input(i);
    conveyor(c, INFEED, m.travel[0]);
    conveyor(c, OUTFEED, m.travel[2]);
    c.motor([-2550.0, -555.0, ROLL_Z - 120.0]);
    c.motor([2250.0, -555.0, ROLL_Z - 120.0]);
    c.block([OUT_STOP + 5.0, OUT_STOP + 30.0], [-540.0, 540.0], [ROLL_Z - 110.0, ROLL_Z + 90.0], YELLOW);
    eye(c, EYE_WAIT, on(In::PalletWait));
    eye(c, EYE_IN, !on(In::GapInFree));
    eye(c, EYE_GAP, !on(In::GapOutFree));
    eye(c, EYE_OUT, !on(In::OutFree));
    gauge(c, on(In::TooHigh) || on(In::Shifted));
    camera(c, m, on(In::WrapOk));

    table(c, m, on(In::PalletOn));
    arms(c, m);
    for l in &m.loads {
        let angle = if l.x.abs() <= CENTRED { m.axes[TABLE] } else { 0.0 };
        pallet(c, l, way(angle));
        load(c, l, way(angle));
    }
    mast(c, m, s);
    press(c, m, on(In::PressOn));
    web(c, m);
    c.control_cabinet(CABINET, s.lamps());
    for ((at, w), state) in IO_BOX.into_iter().zip(&s.modules) {
        c.io_module(at, w, *state);
    }
}

pub fn names(m: &Wrapper, s: &Shown) -> Vec<(Point, &'static str)> {
    let film = ROLL_Z + s.axes[CARRIAGE];
    let plate = ROLL_Z + PRESS_TOP - s.axes[PRESS];
    let clamp = turn([0.0, CLAMP, ROLL_Z + 20.0], way(m.axes[TABLE]), 0.0);
    let mut list = vec![
        ([-2100.0, -540.0, ROLL_Z - 40.0], "Băng vào"),
        ([2000.0, -540.0, ROLL_Z - 40.0], "Băng ra"),
        ([560.0, -560.0, 375.0], "Bàn xoay"),
        ([300.0, -1200.0, film + 250.0], "Cuộn màng"),
        ([100.0, -1250.0, film + 530.0], "Cụm màng"),
        ([MAST[0], -1500.0, 3000.0], "Cột nâng màng"),
        ([150.0, 0.0, plate + 30.0], "Tấm ép"),
        ([COLUMN[0], 1300.0, 3000.0], "Cột tấm ép"),
        (clamp, "Kẹp màng"),
        ([600.0, -940.0, ROLL_Z + 200.0], "Tay cắt màng"),
        ([-600.0, -940.0, ROLL_Z + 200.0], "Tay gạt màng"),
        ([EYE_LOAD, -640.0, ROLL_Z + TOO_HIGH], "Mắt thần chiều cao"),
        ([1900.0, 720.0, 1900.0], "Camera kiểm màng"),
        ([CABINET[0] + 300.0, CABINET[1], 1700.0], "Tủ điều khiển"),
    ];
    for (io, (at, w)) in SPEC.modules.iter().zip(IO_BOX) {
        list.push(([at[0] + w / 2.0, at[1], at[2] + IO_HIGH / 2.0], io.name));
    }
    list
}

// ---- conveyors and table ----

const ROLLER: f64 = 40.0;

fn conveyor(c: &mut Scene, [x0, x1]: [f64; 2], travel: f64) {
    let n = ((x1 - x0) / 130.0).round();
    let pitch = (x1 - x0) / n;
    for k in 0..n as usize {
        let x = x0 + pitch * (k as f64 + 0.5);
        c.drum([x, -515.0, ROLL_Z - ROLLER], [x, 515.0, ROLL_Z - ROLLER], ROLLER, GREY, Some(travel / ROLLER));
    }
    for y in [[-550.0, -515.0], [515.0, 550.0]] {
        c.block([x0, x1], y, [ROLL_Z - 110.0, ROLL_Z - 8.0], STEEL);
    }
    for x in [x0 + 130.0, x1 - 130.0] {
        c.legs(x, [-532.0, 532.0], ROLL_Z - 110.0);
    }
}

fn table(c: &mut Scene, m: &Wrapper, seen: bool) {
    let w = way(m.axes[TABLE]);
    // Fixed base with the drive, then what turns.
    c.tube([0.0, 0.0, 0.0], [0.0, 0.0, 260.0], 560.0, STEEL);
    c.tube([0.0, 0.0, 260.0], [0.0, 0.0, 330.0], 620.0, YELLOW);
    c.block([-330.0, -110.0], [560.0, 840.0], [30.0, 230.0], YELLOW);
    c.tube([-220.0, 700.0, 230.0], [-220.0, 700.0, 300.0], 90.0, BLUE);
    c.tube([-330.0, 700.0, 130.0], [-560.0, 700.0, 130.0], 75.0, BLUE);
    c.tube([-560.0, 700.0, 130.0], [-590.0, 700.0, 130.0], 66.0, DARK);
    c.drum([0.0, 0.0, 335.0], [0.0, 0.0, 378.0], 800.0, GREY, Some(m.axes[TABLE].to_radians()));
    let at = |p: Point| turn(p, w, 0.0);
    let frame = |c: &mut Scene, x: [f64; 2], y: [f64; 2], z: [f64; 2], color| c.turned([0.0; 3], w, x, y, z, color);
    let count = 10;
    let pitch = 2.0 * BED / count as f64;
    for k in 0..count {
        let x = -BED + pitch * (k as f64 + 0.5);
        c.drum(at([x, -480.0, ROLL_Z - ROLLER]), at([x, 480.0, ROLL_Z - ROLLER]), ROLLER, GREY, Some(m.travel[1] / ROLLER));
    }
    for y in [[-515.0, -480.0], [480.0, 515.0]] {
        frame(c, [-BED, BED], y, [378.0, ROLL_Z - 8.0], ORANGE);
    }
    // The eye that sees the pallet is fixed beside the table.
    let lamp = if seen { RED } else { OFF };
    c.block([610.0, 650.0], [860.0, 900.0], [0.0, ROLL_Z + 40.0], GREY);
    c.block([600.0, 660.0], [850.0, 910.0], [ROLL_Z + 40.0, ROLL_Z + 100.0], BLACK);
    c.glow([615.0, 645.0], [865.0, 895.0], [ROLL_Z + 100.0, ROLL_Z + 118.0], lamp);
    // Clamp: a fixed jaw and one that folds away with it when it opens.
    let top = 575.0 - 130.0 * m.cylinders[0];
    let gap = 6.0 + 60.0 * m.cylinders[0];
    frame(c, [-90.0, 90.0], [-880.0, -760.0], [378.0, 400.0], DARK);
    frame(c, [-60.0, -gap], [CLAMP - 22.0, CLAMP + 22.0], [400.0, top], RED);
    frame(c, [gap, 60.0 + gap], [CLAMP - 22.0, CLAMP + 22.0], [400.0, top], RED);
}

/// The cutter comes from the right and the brush from the left, both low enough for
/// the film to pass above their rails.
fn arms(c: &mut Scene, m: &Wrapper) {
    let [_, cut, wipe] = m.cylinders;
    for (k, color) in [(1.0, ORANGE), (-1.0, BLUE)] {
        let span = |a: f64, b: f64| if k > 0.0 { [a, b] } else { [-b, -a] };
        c.block(span(120.0, 760.0), [-965.0, -925.0], [395.0, 430.0], STEEL);
        c.block(span(690.0, 760.0), [-975.0, -915.0], [0.0, 395.0], STEEL);
        c.block(span(140.0, 180.0), [-965.0, -925.0], [0.0, 395.0], STEEL);
        c.tube([k * 760.0, -945.0, 412.0], [k * 900.0, -945.0, 412.0], 24.0, DARK);
        let x = k * (640.0 - 670.0 * if k > 0.0 { cut } else { wipe });
        c.block([x - 45.0, x + 45.0], [-975.0, -915.0], [430.0, 465.0], DARK);
        c.block([x - 20.0, x + 20.0], [-960.0, -925.0], [465.0, 1040.0], color);
    }
    let x = 640.0 - 670.0 * cut;
    for z in [470.0, 1015.0] {
        c.block([x - 14.0, x + 14.0], [-930.0, -690.0], [z, z + 25.0], ORANGE);
    }
    let wire = mix(DARK, rgb(0xFF5A20), m.heat);
    c.glow([x - 6.0, x + 6.0], [-706.0, -694.0], [495.0, 1015.0], wire);
    let x = -640.0 + 670.0 * wipe;
    c.block([x - 14.0, x + 14.0], [-930.0, -600.0], [760.0, 790.0], BLUE);
    c.block([x - 40.0, x + 40.0], [-600.0, -570.0], [540.0, 1010.0], BLUE);
    c.block([x - 34.0, x + 34.0], [-570.0, -500.0], [550.0, 1000.0], BLACK);
}

/// Light barrier across a conveyor: two heads, and the light between them.
fn eye(c: &mut Scene, x: f64, on: bool) {
    let z = ROLL_Z + 60.0;
    for y in [-600.0, 600.0] {
        c.block([x - 10.0, x + 10.0], [y - 10.0, y + 10.0], [300.0, z - 25.0], GREY);
        c.block([x - 22.0, x + 22.0], [y - 22.0, y + 22.0], [z - 25.0, z + 30.0], BLACK);
        c.glow([x - 15.0, x + 15.0], [y - 15.0, y + 15.0], [z + 30.0, z + 48.0], if on { RED } else { OFF });
    }
    let (r, color) = if on { (6.0, RED) } else { (3.0, rgb(0xC05048)) };
    c.glow([x - r, x + r], [-578.0, 578.0], [z - r, z + r], color);
}

/// Two posts with light barriers above and beside the load.
fn gauge(c: &mut Scene, on: bool) {
    let x = EYE_LOAD;
    let top = ROLL_Z + TOO_HIGH;
    for y in [-640.0, 640.0] {
        c.block([x - 22.0, x + 22.0], [y - 22.0, y + 22.0], [0.0, top + 40.0], STEEL);
        c.block([x - 60.0, x + 60.0], [y - 60.0, y + 60.0], [0.0, 12.0], GREY);
        c.block([x - 30.0, x + 30.0], [y - 34.0, y + 34.0], [top - 40.0, top + 50.0], BLACK);
        c.glow([x - 18.0, x + 18.0], [y - 18.0, y + 18.0], [top + 50.0, top + 72.0], if on { RED } else { OFF });
    }
    let (r, color) = if on { (6.0, RED) } else { (3.0, rgb(0xC05048)) };
    c.glow([x - r, x + r], [-606.0, 606.0], [top - r, top + r], color);
}

/// Looks at the film of the pallet on the outfeed.
fn camera(c: &mut Scene, m: &Wrapper, good: bool) {
    let (x, y) = (1880.0, 760.0);
    c.block([x - 25.0, x + 25.0], [y - 25.0, y + 25.0], [0.0, 1850.0], STEEL);
    c.block([x - 80.0, x + 80.0], [y - 80.0, y + 80.0], [0.0, 12.0], GREY);
    c.block([x - 55.0, x + 55.0], [y - 60.0, y + 60.0], [1850.0, 1960.0], BLACK);
    c.tube([x, y - 60.0, 1900.0], [x, y - 110.0, 1900.0], 34.0, rgb(0x35556E));
    let bad = m.loads.iter().any(|l| l.good == Some(false));
    c.glow([x - 25.0, x + 25.0], [y - 25.0, y + 25.0], [1960.0, 1995.0], if good { GREEN } else if bad { RED } else { DARK });
}

// ---- pallet, load and the film on it ----

fn pallet(c: &mut Scene, l: &Load, w: (f64, f64)) {
    let at = [l.x, 0.0, ROLL_Z];
    let [hx, hy] = [PALLET[0] / 2.0, PALLET[1] / 2.0];
    for k in [-1.0, 0.0, 1.0] {
        let y = k * (hy - 50.0);
        c.turned(at, w, [-hx, hx], [y - 50.0, y + 50.0], [0.0, 20.0], WOOD2);
        for j in [-1.0, 0.0, 1.0] {
            let x = j * (hx - 70.0);
            c.turned(at, w, [x - 70.0, x + 70.0], [y - 50.0, y + 50.0], [20.0, 108.0], WOOD2);
        }
    }
    c.turned(at, w, [-hx, hx], [-hy, hy], [108.0, PALLET[2]], WOOD);
}

/// Corners of the rectangle of half sizes `h` and the edges of the sectors, against
/// the clock: angle in degrees and place.
fn outline(h: [f64; 2]) -> Vec<(f64, [f64; 2])> {
    let corner = h[1].atan2(h[0]).to_degrees();
    let mut angles: Vec<f64> = (0..SECTORS).map(|k| k as f64 * 360.0 / SECTORS as f64).collect();
    angles.extend([corner, 180.0 - corner, 180.0 + corner, 360.0 - corner]);
    angles.sort_by(f64::total_cmp);
    let place = |a: f64| {
        let (s, c) = a.to_radians().sin_cos();
        let t = (h[0] / c.abs().max(1e-9)).min(h[1] / s.abs().max(1e-9));
        [c * t, s * t]
    };
    angles.push(360.0);
    angles.into_iter().map(|a| (a, place(a))).collect()
}

/// The boxes, with the film on them mixed into their colours.
fn load(c: &mut Scene, l: &Load, w: (f64, f64)) {
    let rows = ((l.height - PALLET[2]) / 250.0).round().max(1.0);
    let high = (l.height - PALLET[2]) / rows;
    // Above the load the film folds onto its top.
    let bands_to = |z: f64| ((z / BAND).round() as usize).min(BANDS);
    let top_band = bands_to(l.height);
    let place = |[x, y]: [f64; 2], out: f64, z: f64| {
        let k = 1.0 + out / x.hypot(y).max(1.0);
        turn([x * k, y * k + l.shift, ROLL_Z + z], w, l.x)
    };
    let (pallet_line, load_line) = (outline([PALLET[0] / 2.0, PALLET[1] / 2.0]), outline(LOAD));
    c.turned([l.x, 0.0, ROLL_Z], w, [-LOAD[0] + 4.0, LOAD[0] - 4.0], [l.shift - LOAD[1] + 4.0, l.shift + LOAD[1] - 4.0], [PALLET[2], l.height - 2.0], SEAM);
    for (pair, below) in load_line.windows(2).zip(pallet_line.windows(2)) {
        let [(a, p), (b, q)] = [pair[0], pair[1]];
        if b - a < 0.01 {
            continue;
        }
        let sector = ((a + b) / 2.0 / 360.0 * SECTORS as f64) as usize % SECTORS;
        let film = &l.film[sector * BANDS..(sector + 1) * BANDS];
        // Film around the pallet itself.
        let foot = film[..bands_to(PALLET[2])].iter().copied().max().unwrap_or(0);
        if foot > 0 {
            let (p, q) = (below[0].1, below[1].1);
            let flat = |[x, y]: [f64; 2], z: f64| turn([x * 1.004, y * 1.004, ROLL_Z + z], w, l.x);
            c.side([flat(p, 0.0), flat(q, 0.0), flat(q, PALLET[2]), flat(p, PALLET[2])], wrapped(WOOD2, foot));
        }
        // Runs of the same number of layers.
        let mut from = bands_to(PALLET[2]);
        while from < top_band {
            let n = film[from];
            let to = (from..top_band).find(|k| film[*k] != n).unwrap_or(top_band);
            let (z0, z1) = ((from as f64 * BAND).max(PALLET[2]), if to == top_band { l.height } else { to as f64 * BAND });
            strip(c, &place, (p, q), [z0, z1], n, high);
            from = to;
        }
        let over = (top_band..BANDS).take_while(|k| film[*k] > 0).count();
        if over > 0 {
            let n = film[top_band];
            let inner = |[x, y]: [f64; 2]| [x * (1.0 - over as f64 * BAND / LOAD[0]), y * (1.0 - over as f64 * BAND / LOAD[1])];
            c.side([place(p, 0.0, l.height + 3.0), place(q, 0.0, l.height + 3.0), place(inner(q), 0.0, l.height + 3.0), place(inner(p), 0.0, l.height + 3.0)], wrapped(CARTON[0], n));
        }
    }
    // The tops of the boxes.
    let third = |k: usize, h: f64| [-h + 2.0 * h / 3.0 * k as f64 + 4.0, -h + 2.0 * h / 3.0 * (k + 1) as f64 - 4.0];
    for i in 0..3 {
        for j in 0..3 {
            let [y0, y1] = third(j, LOAD[1]);
            c.turned([l.x, 0.0, ROLL_Z], w, third(i, LOAD[0]), [y0 + l.shift, y1 + l.shift], [l.height - 2.0, l.height], CARTON[(i + j) % 2]);
        }
    }
    if l.tail {
        // The end of the film stands off the load.
        let (root, end) = (place([120.0, -LOAD[1]], 4.0, 0.0), place([330.0, -LOAD[1] - 130.0], 0.0, 0.0));
        free_film(c, root, end, [ROLL_Z + 30.0, ROLL_Z + 470.0], [ROLL_Z + 10.0, ROLL_Z + 420.0]);
    }
}

/// One upright strip of a face between two heights: the seams, and the boxes on them.
fn strip(c: &mut Scene, place: &dyn Fn([f64; 2], f64, f64) -> Point, (p, q): ([f64; 2], [f64; 2]), [z0, z1]: [f64; 2], n: u8, high: f64) {
    let quad = |c: &mut Scene, p: [f64; 2], q: [f64; 2], out: f64, z0: f64, z1: f64, color: Color| {
        c.side([place(p, out, z0), place(q, out, z0), place(q, out, z1), place(p, out, z1)], color);
    };
    quad(c, p, q, 0.0, z0, z1, wrapped(SEAM, n));
    // The face runs along X or along Y.
    let k = if (p[1] - q[1]).abs() < 1.0 { 0 } else { 1 };
    let third = 2.0 * LOAD[k] / 3.0;
    let (first, last) = (p[k].min(q[k]), p[k].max(q[k]));
    let mut row = ((z0 - PALLET[2]) / high).floor();
    while PALLET[2] + row * high < z1 {
        let (low, up) = (PALLET[2] + row * high + 5.0, PALLET[2] + (row + 1.0) * high - 5.0);
        for i in 0..3 {
            let (a, b) = (-LOAD[k] + third * i as f64 + 5.0, -LOAD[k] + third * (i + 1) as f64 - 5.0);
            let (a, b) = (a.max(first), b.min(last));
            let (lo, hi) = (low.max(z0), up.min(z1));
            if a < b && lo < hi {
                let point = |v: f64| if k == 0 { [v, p[1]] } else { [p[0], v] };
                let (p, q) = if p[k] < q[k] { (point(a), point(b)) } else { (point(b), point(a)) };
                quad(c, p, q, 3.0, lo, hi, wrapped(CARTON[(row as usize + i) % 2], n));
                // A strip of tape across the middle of each box.
                let (t0, t1) = ((low + up) / 2.0 - 14.0, (low + up) / 2.0 + 14.0);
                if t0.max(z0) < t1.min(z1) {
                    quad(c, p, q, 4.5, t0.max(z0), t1.min(z1), wrapped(rgb(0xE3C48E), n));
                }
            }
        }
        row += 1.0;
    }
}

// ---- film, mast and press ----

/// Film in the air between two upright lines: strips with gaps, seen from both sides.
fn free_film(c: &mut Scene, a: Point, b: Point, za: [f64; 2], zb: [f64; 2]) {
    const COUNT: usize = 26;
    for k in 0..COUNT {
        let z = |[lo, hi]: [f64; 2], part: f64| lo + (hi - lo) * (k as f64 + part) / COUNT as f64;
        let edge = k == 0 || k == COUNT - 1;
        let part = if edge { 1.0 } else { 0.55 };
        let p = [[a[0], a[1], z(za, 0.0)], [b[0], b[1], z(zb, 0.0)], [b[0], b[1], z(zb, part)], [a[0], a[1], z(za, part)]];
        let color = if edge { rgb(0xF4FAFF) } else { rgb(0xC4E0F4) };
        c.side(p, color);
        c.side([p[3], p[2], p[1], p[0]], color);
    }
}

fn web(c: &mut Scene, m: &Wrapper) {
    let low = ROLL_Z + m.axes[CARRIAGE];
    let from = [NOZZLE[0], NOZZLE[1], 0.0];
    let full = [low + 4.0, low + FILM - 4.0];
    if !m.web.whole {
        // It hangs down from its roller.
        free_film(c, from, [90.0, NOZZLE[1] + 60.0, 0.0], full, [low - 160.0, low + 120.0]);
        return;
    }
    let w = way(m.axes[TABLE]);
    let clamp = turn([0.0, CLAMP, 0.0], w, 0.0);
    let rope = [ROLL_Z + 15.0, ROLL_Z + 70.0];
    let Some(l) = m.on_table().filter(|_| m.web.reach > 45.0 || m.web.grips()) else {
        return free_film(c, from, clamp, full, rope);
    };
    // The film touches the corner that lies farthest in the way of the turn.
    let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[i, k]| turn([i * LOAD[0], k * LOAD[1] + l.shift, 0.0], w, l.x));
    let side = |p: &Point| (from[0] - p[0]) / (p[1] - from[1]).max(1.0) * m.web.way;
    let touch = corners.into_iter().min_by(|a, b| side(a).total_cmp(&side(b))).unwrap_or(from);
    if m.web.caught {
        free_film(c, from, clamp, full, rope);
        free_film(c, clamp, touch, rope, full);
        return;
    }
    free_film(c, from, touch, full, full);
    if m.web.begin {
        let near = |p: &Point| (p[0] - clamp[0]).hypot(p[1] - clamp[1]);
        let hold = corners.into_iter().min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(clamp);
        free_film(c, clamp, hold, rope, [ROLL_Z + 40.0, ROLL_Z + 330.0]);
    }
}

fn mast(c: &mut Scene, m: &Wrapper, s: &Shown) {
    let [x, y] = MAST;
    let top = 3250.0;
    c.block([x - 200.0, x + 200.0], [y - 200.0, y + 160.0], [0.0, 30.0], GREY);
    c.block([x - 100.0, x + 100.0], [y - 100.0, y + 80.0], [30.0, top], STEEL);
    for k in [-70.0, 70.0] {
        c.block([x + k - 14.0, x + k + 14.0], [y + 80.0, y + 98.0], [330.0, top - 40.0], DARK);
    }
    c.block([x - 110.0, x + 110.0], [y - 110.0, y + 100.0], [top, top + 60.0], YELLOW);
    c.tube([x, y - 110.0, top - 90.0], [x, y - 330.0, top - 90.0], 70.0, BLUE);
    c.tube([x, y - 330.0, top - 90.0], [x, y - 360.0, top - 90.0], 62.0, DARK);

    // Carriage: a plate on the rails with an upper and a lower shelf for the rollers.
    let z = ROLL_Z + m.axes[CARRIAGE];
    let front = y + 98.0;
    c.block([x - 130.0, x + 340.0], [front, front + 45.0], [z - 40.0, z + FILM + 60.0], YELLOW);
    for shelf in [[z - 40.0, z - 14.0], [z + FILM + 14.0, z + FILM + 40.0]] {
        c.block([x - 130.0, x + 340.0], [front + 45.0, NOZZLE[1] + 45.0], shelf, DARK);
    }
    let left = (m.roll / m.full.max(1.0)).clamp(0.0, 1.0);
    let radius = (45f64.powi(2) + left * (125f64.powi(2) - 45f64.powi(2))).sqrt();
    let roll = [x + 205.0, -1165.0];
    // The roll is thinner than its core once it is empty.
    let pulled = m.travel_of_film();
    if left > 0.0 {
        c.drum([roll[0], roll[1], z], [roll[0], roll[1], z + FILM], radius, rgb(0xD5E9F7), Some(pulled / radius));
    }
    c.tube([roll[0], roll[1], z - 14.0], [roll[0], roll[1], z + FILM + 30.0], 38.0, rgb(0x9A7B55));
    // Two driven rollers stretch the film; the dancer shows its pull.
    let slack = if m.web.whole { (m.pull / 300.0).clamp(0.0, 1.0) } else { 0.0 };
    for (at, r) in [([x + 40.0, -1225.0], 32.0), ([x - 50.0, -1180.0], 32.0), ([x - 90.0 + 40.0 * slack, -1095.0], 20.0), ([NOZZLE[0] - 20.0, NOZZLE[1]], 20.0)] {
        c.drum([at[0], at[1], z - 14.0], [at[0], at[1], z + FILM + 14.0], r, GREY, Some(pulled / r));
    }
    c.tube([x - 50.0, -1180.0, z + FILM + 40.0], [x - 50.0, -1180.0, z + FILM + 200.0], 48.0, BLUE);
    c.tube([x - 50.0, -1180.0, z + FILM + 200.0], [x - 50.0, -1180.0, z + FILM + 222.0], 42.0, DARK);
    let lamp = if s.inputs.input(In::FilmOk) { GREEN } else { RED };
    c.glow([x - 120.0, x - 90.0], [NOZZLE[1] + 10.0, NOZZLE[1] + 40.0], [z + FILM + 40.0, z + FILM + 62.0], lamp);
    // The eye that finds the top.
    let (eye, on) = (z + EYE_UP, s.inputs.input(In::LoadTop));
    c.block([x - 160.0, x - 130.0], [front + 45.0, NOZZLE[1] + 40.0], [eye - 40.0, eye - 14.0], DARK);
    c.block([x - 170.0, x - 125.0], [NOZZLE[1] + 30.0, NOZZLE[1] + 90.0], [eye - 24.0, eye + 24.0], BLACK);
    c.glow([x - 160.0, x - 135.0], [NOZZLE[1] + 45.0, NOZZLE[1] + 75.0], [eye + 24.0, eye + 44.0], if on { RED } else { OFF });
    let r = if on { 5.0 } else { 2.5 };
    let end = if on { -500.0 } else { -200.0 };
    c.glow([x - 147.0 - r, x - 147.0 + r], [NOZZLE[1] + 90.0, end], [eye - r, eye + r], if on { RED } else { rgb(0xC05048) });
}

fn press(c: &mut Scene, m: &Wrapper, on: bool) {
    let [x, y] = COLUMN;
    let top = 3250.0;
    c.block([x - 200.0, x + 200.0], [y - 160.0, y + 200.0], [0.0, 30.0], GREY);
    c.block([x - 100.0, x + 100.0], [y - 90.0, y + 110.0], [30.0, top], STEEL);
    c.block([x - 110.0, x + 110.0], [y - 100.0, y + 120.0], [top, top + 60.0], YELLOW);
    c.tube([x, y + 120.0, top - 90.0], [x, y + 340.0, top - 90.0], 70.0, BLUE);
    c.tube([x, y + 340.0, top - 90.0], [x, y + 370.0, top - 90.0], 62.0, DARK);

    let z = ROLL_Z + PRESS_TOP - m.axes[PRESS];
    c.block([x - 130.0, x + 130.0], [y - 130.0, y + 140.0], [z + 40.0, z + 420.0], YELLOW);
    // The arm reaches from the column to the middle of the table.
    let length = x.hypot(y);
    let w = (-x / length, -y / length);
    c.turned([x, y, z], w, [100.0, length + 90.0], [-55.0, 55.0], [170.0, 300.0], YELLOW);
    c.tube([0.0, 0.0, z + 70.0], [0.0, 0.0, z + 170.0], 60.0, GREY);
    c.tube([0.0, 0.0, z + 40.0], [0.0, 0.0, z + 70.0], 130.0, DARK);
    c.drum([0.0, 0.0, z + 14.0], [0.0, 0.0, z + 40.0], PLATE, STEEL, Some(m.axes[TABLE].to_radians()));
    c.tube([0.0, 0.0, z], [0.0, 0.0, z + 14.0], PLATE - 8.0, BLACK);
    c.glow([-20.0, 20.0], [-20.0, 20.0], [z + 300.0, z + 325.0], if on { RED } else { OFF });
}
