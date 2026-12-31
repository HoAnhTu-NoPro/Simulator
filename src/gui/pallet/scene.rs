//! The palletizer in space, built anew for every picture out of boxes, tubes,
//! bags and pallets. World coordinates as in `crate::pallet`, in mm.

use super::raster::{Paint, Side, Vertex, shade};
use crate::gui::robot::Camera;
use crate::pallet::*;
use crate::path::{Point, cross, size, sub};
use eframe::egui::Color32 as Color;
use std::f64::consts::TAU;

pub(in crate::gui) const fn rgb(v: u32) -> Color {
    Color::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
pub(in crate::gui) const STEEL: Color = rgb(0xF1F3F5);
pub(in crate::gui) const GREY: Color = rgb(0xAEB4BA);
pub(in crate::gui) const DARK: Color = rgb(0x4A4F55);
pub(in crate::gui) const BLACK: Color = rgb(0x2A2D30);
const GREEN: Color = rgb(0x35A853);
const CLEAT: Color = rgb(0x1E7A39);
pub(in crate::gui) const YELLOW: Color = rgb(0xFFC20E);
pub(in crate::gui) const BLUE: Color = rgb(0x2C6FD1);
pub(in crate::gui) const ORANGE: Color = rgb(0xF47A1F);
const WOOD: Color = rgb(0xD9AA6A);
const WOOD2: Color = rgb(0xC39352);

/// Ends of the space that the default view shows.
pub const BOUNDS: (Point, Point) = ([-8000.0, -1750.0, 0.0], [5450.0, 1300.0, 3450.0]);
/// Colour of the floor, which fills the picture wherever nothing stands.
pub fn ground(dark: bool) -> Color {
    if dark { rgb(0x2B2E31) } else { rgb(0xDDE0E3) }
}

const LEG: f64 = 80.0;
/// Rear posts under the rails of the pusher.
const PUSH_REAR: f64 = 820.0;
const TOP: f64 = 3450.0;
/// Inner faces of the tower posts in X, and their middles in Y.
const POST_X: [f64; 2] = [-170.0, 1370.0];
const POST_Y: [f64; 2] = [-1620.0, -410.0];
/// Underside of the forklift's forks and of a pallet on them.
const RIDE: f64 = 560.0;

/// Enclosures of the I/O modules, in the order of `MODULES`: low corner and width.
const IO_BOX: [(Point, f64); 3] = [([-1440.0, -470.0, 1350.0], 330.0), ([-300.0, -1760.0, 1450.0], 260.0), ([-1790.0, -1650.0, 1350.0], 260.0)];
pub(in crate::gui) const IO_HIGH: f64 = 380.0;

/// What one picture shows.
pub struct Shown {
    pub machine: Machine,
    pub inputs: Bits,
    pub outputs: Bits,
    pub bag_height: f64,
    /// Y of the forklift mast, and the pallet that it drives away with.
    pub forklift: Option<f64>,
    pub carried: Option<Pallet>,
    pub dark: bool,
    /// Whether each I/O module is reachable, and whether it is in OP.
    pub modules: [(bool, bool); 3],
}

/// Names of the parts and the points that the lines to them end on.
pub fn names(s: &Shown) -> Vec<(Point, &'static str)> {
    let push = PUSHER_Y - s.machine.axes[PUSH];
    let mut list = vec![
        ([-7550.0, 0.0, 2250.0], "Máy đóng bao"),
        ([-5000.0, -350.0, 1570.0], "Băng tải nghiêng"),
        ([PRESS_ROLL, 0.0, BELT_Z + 330.0], "Con lăn ép bao"),
        ([TURN_X, 0.0, 3420.0], "Kẹp xoay"),
        ([1240.0, -340.0, BELT_Z], "Băng xếp hàng"),
        ([900.0, push + 90.0, 2930.0], "Tấm đẩy"),
        ([600.0, LAYER_MID_Y, press_z(s) + 60.0], "Tấm nén"),
        ([-60.0, -1480.0, 2540.0], "Tấm ép vuông"),
        ([1180.0, -1500.0, PLATE_BOTTOM], "Cửa lớp"),
        ([600.0, -1500.0, PALLET_Z + s.machine.axes[HOIST] - 90.0], "Bàn nâng"),
        ([MAGAZINE_X, -1500.0, 1500.0], "Kho pallet"),
        ([WAIT_X, -1500.0, PALLET_Z], "Băng cấp pallet"),
        ([3300.0, -1500.0, PALLET_Z], "Băng ra pallet"),
        ([2050.0, 300.0, 1900.0], "Tủ điều khiển"),
    ];
    for (m, (at, w)) in MODULES.iter().zip(IO_BOX) {
        list.push(([at[0] + w / 2.0, at[1], at[2] + IO_HIGH / 2.0], m.name));
    }
    if let Some(y) = s.forklift {
        list.push(([4750.0, y + 900.0, 2100.0], "Xe nâng"));
    }
    list
}

fn press_z(s: &Shown) -> f64 {
    let down = PLATE_BOTTOM - GAP + s.bag_height;
    3080.0 + (down - 3080.0) * s.machine.cylinders.press
}

/// Height of the infeed belt.
fn infeed_z(x: f64) -> f64 {
    let k = ((x - CLIMB.0) / (CLIMB.1 - CLIMB.0)).clamp(0.0, 1.0);
    INFEED_Z + (BELT_Z - INFEED_Z) * k
}

/// Turns the point `p` by the direction (cos, sin) about Z and moves it to `at`.
fn placed(p: Point, (c, s): (f64, f64), at: Point) -> Point {
    [at[0] + p[0] * c - p[1] * s, at[1] + p[0] * s + p[1] * c, at[2] + p[2]]
}

/// The skin of a lying bag of one height: corners with their outward directions.
struct Sack {
    height: f64,
    corners: Vec<(Point, Point, [f32; 2])>,
}

const LONG: [f64; 7] = [-1.0, -0.94, -0.62, 0.0, 0.62, 0.94, 1.0];
const WIDE: [f64; 5] = [-1.0, -0.88, 0.0, 0.88, 1.0];

impl Sack {
    fn new(height: f64) -> Sack {
        let bulge = |s: f64| (1.0 - s.abs().powi(7)).max(0.0).sqrt();
        let spot = |s: f64, t: f64| {
            let x = BAG_LENGTH / 2.0 * s * (1.0 - 0.05 * t.powi(4));
            let y = BAG_WIDTH / 2.0 * t * (1.0 - 0.06 * s.powi(6));
            [x, y, height * (0.68 + 0.32 * bulge(s) * bulge(t))]
        };
        let mut corners = Vec::new();
        for t in WIDE {
            for s in LONG {
                // Steeper towards the rim, flat in the middle.
                let tilt = |k: f64, half: f64| k.signum() * (k.abs().powi(6) * 1.6) * height / half;
                let n = [tilt(s, BAG_LENGTH / 6.0), tilt(t, BAG_WIDTH / 6.0), 1.0];
                corners.push((spot(s, t), n.map(|x| x / size(n)), [(s * 0.5 + 0.5) as f32, (t * 0.5 + 0.5) as f32]));
            }
        }
        // The lower half goes in again towards the ground.
        for above in RIM {
            let (p, n, uv) = corners[above];
            let n = [n[0], n[1], -0.25];
            corners.push(([p[0] * 0.95, p[1] * 0.94, height * 0.02], n.map(|x| x / size(n)), uv));
        }
        Sack { height, corners }
    }
}

/// Corners of the grid along the edge of a bag, against the clock.
const RIM: [usize; 20] = [0, 1, 2, 3, 4, 5, 6, 13, 20, 27, 34, 33, 32, 31, 30, 29, 28, 21, 14, 7];

pub struct Scene<'a> {
    camera: &'a Camera,
    /// Pixels of the raster for one point of the window, and its left top corner.
    scale: f32,
    corner: [f32; 2],
    light: Point,
    sacks: Vec<Sack>,
    pub sides: Vec<Side>,
}

fn dot3(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl<'a> Scene<'a> {
    pub fn new(camera: &'a Camera, corner: [f32; 2], scale: f32, room: Vec<Side>) -> Scene<'a> {
        // From above and from the left of the eye, as for the robots.
        let light = [0, 1, 2].map(|i| 0.5 * camera.toward[i] - 0.4 * camera.right[i] + 0.68 * [0.0, 0.0, 1.0][i]);
        let mut sides = room;
        sides.clear();
        Scene { camera, scale, corner, light: light.map(|x| x / size(light)), sacks: Vec::new(), sides }
    }

    fn lit(&self, normal: Point) -> f32 {
        (0.6 + 0.44 * dot3(normal, self.light).max(0.0)).min(1.0) as f32
    }

    fn vertex(&self, p: Point) -> Vertex {
        let q = self.camera.at(p);
        let [x0, y0] = self.corner;
        Vertex { x: (q.x - x0) * self.scale, y: (q.y - y0) * self.scale, z: dot3(p, self.camera.toward) as f32, light: 1.0, u: 0.0, v: 0.0 }
    }

    fn ring(&mut self, v: [Vertex; 4], paint: Paint) {
        if matches!(paint, Paint::Bag) {
            // Its corners do not lie in one plane.
            self.sides.push(Side { at: [v[0], v[1], v[2], v[2]], paint });
            self.sides.push(Side { at: [v[0], v[2], v[3], v[3]], paint });
        } else {
            self.sides.push(Side { at: v, paint });
        }
    }

    fn sees(&self, normal: Point) -> bool {
        dot3(normal, self.camera.toward) > 1e-9
    }

    /// A flat side; its corners go against the clock seen from outside.
    pub(in crate::gui) fn side(&mut self, p: [Point; 4], color: Color) {
        let n = cross(sub(p[2], p[0]), sub(p[3], p[1]));
        let length = size(n);
        if length < 1e-9 || !self.sees(n) {
            return;
        }
        let paint = Paint::Flat(shade(color, self.lit(n.map(|x| x / length))));
        self.ring(p.map(|q| self.vertex(q)), paint);
    }

    /// A flat mark facing up that keeps its colour in any light.
    pub(in crate::gui) fn mark(&mut self, [x0, x1]: [f64; 2], [y0, y1]: [f64; 2], z: f64, color: Color) {
        if self.sees([0.0, 0.0, 1.0]) {
            let p = [[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]];
            self.ring(p.map(|q| self.vertex(q)), Paint::Flat(color));
        }
    }

    /// A body of six sides: four corners below, and the four above them.
    pub(in crate::gui) fn body(&mut self, p: [Point; 8], color: Color) {
        self.side([p[4], p[5], p[6], p[7]], color);
        self.side([p[3], p[2], p[1], p[0]], color);
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.side([p[i], p[j], p[j + 4], p[i + 4]], color);
        }
    }

    pub(in crate::gui) fn block(&mut self, [x0, x1]: [f64; 2], y: [f64; 2], [z0, z1]: [f64; 2], color: Color) {
        self.beam([x0, z0], [x1, z0], z1 - z0, y, color);
    }

    /// A bar in the plane of X and Z; `from` and `to` lie on its underside.
    fn beam(&mut self, from: [f64; 2], to: [f64; 2], high: f64, [y0, y1]: [f64; 2], color: Color) {
        let at = |[x, z]: [f64; 2], y: f64, up: f64| [x, y, z + up];
        let level = |up: f64| [at(from, y0, up), at(to, y0, up), at(to, y1, up), at(from, y1, up)];
        let ([a, b, c, d], [e, f, g, h]) = (level(0.0), level(high));
        self.body([a, b, c, d, e, f, g, h], color);
    }

    /// A box turned about Z through its own middle.
    pub(in crate::gui) fn turned(&mut self, at: Point, way: (f64, f64), [x0, x1]: [f64; 2], [y0, y1]: [f64; 2], [z0, z1]: [f64; 2], color: Color) {
        let p = [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]];
        self.body(p.map(|q| placed(q, way, at)), color);
    }

    pub(in crate::gui) fn tube(&mut self, from: Point, to: Point, radius: f64, color: Color) {
        self.drum(from, to, radius, color, None);
    }

    /// A closed cylinder. With `turn` in rad it wears stripes that show how it turns.
    pub(in crate::gui) fn drum(&mut self, from: Point, to: Point, radius: f64, color: Color, turn: Option<f64>) {
        let pixels = radius as f32 * self.camera.scale as f32 * self.scale;
        let count = if pixels < 3.0 { 6 } else if pixels < 14.0 { 12 } else { 24 };
        let d = sub(to, from);
        let axis = d.map(|x| x / size(d));
        let helper = if axis[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let u = cross(axis, helper);
        let u = u.map(|x| x / size(u));
        let w = cross(axis, u);
        let out = |k: usize| {
            let (s, c) = (k as f64 * TAU / count as f64 + turn.unwrap_or(0.0)).sin_cos();
            [0, 1, 2].map(|i| u[i] * c + w[i] * s)
        };
        let rim = |from: Point, o: Point| [0, 1, 2].map(|i| from[i] + o[i] * radius);
        for k in 0..count {
            let (a, b) = (out(k), out(k + 1));
            let corner = |p: Point, n: Point| Vertex { light: self.lit(n), ..self.vertex(rim(p, n)) };
            if self.sees([0, 1, 2].map(|i| a[i] + b[i])) {
                let v = [corner(from, a), corner(from, b), corner(to, b), corner(to, a)];
                let striped = turn.is_some() && k % (count / 2) < count / 6;
                self.ring(v, Paint::Smooth(if striped { shade(color, 0.6) } else { color }));
            }
            self.side([from, from, rim(from, b), rim(from, a)], color);
            self.side([to, to, rim(to, a), rim(to, b)], color);
        }
    }

    /// `covered`: another layer lies on it, so only its rim can be seen.
    fn bag(&mut self, b: &Bag, covered: bool) {
        let i = self.sacks.iter().position(|s| (s.height - b.height).abs() < 0.5).unwrap_or_else(|| {
            self.sacks.push(Sack::new(b.height));
            self.sacks.len() - 1
        });
        let (s, c) = b.angle.to_radians().sin_cos();
        // On the climb a bag lies along the belt under it.
        let (mut at, mut tilt) = (b.at, (1.0, 0.0));
        if b.at[0] < INFEED_BELT.1 && b.at[1].abs() < BELT_WIDTH / 2.0 {
            let (lo, hi) = (infeed_z(at[0] - 220.0), infeed_z(at[0] + 220.0));
            at[2] += (lo + hi) / 2.0 - infeed_z(at[0]);
            let length = 440f64.hypot(hi - lo);
            tilt = (440.0 / length, (hi - lo) / length);
        }
        let lean = |p: Point| [p[0] * tilt.0 - p[2] * tilt.1, p[1], p[0] * tilt.1 + p[2] * tilt.0];
        let mut v = [Vertex { x: 0.0, y: 0.0, z: 0.0, light: 0.0, u: 0.0, v: 0.0 }; 55];
        for (v, (p, n, [tu, tv])) in v.iter_mut().zip(&self.sacks[i].corners) {
            let n = lean(placed(*n, (c, s), [0.0; 3]));
            *v = Vertex { light: self.lit(n), u: *tu, v: *tv, ..self.vertex(placed(lean(placed(*p, (c, s), [0.0; 3])), (1.0, 0.0), at)) };
        }
        let mut quad = |k: [usize; 4]| {
            let q = k.map(|k| v[k]);
            // On the screen Y points down, so the front goes round the other way.
            let area = (q[2].x - q[0].x) * (q[3].y - q[1].y) - (q[3].x - q[1].x) * (q[2].y - q[0].y);
            if area < 0.0 {
                self.ring(q, Paint::Bag);
            }
        };
        for t in 0..WIDE.len() - 1 {
            for s in 0..LONG.len() - 1 {
                if !covered || t == 0 || t == WIDE.len() - 2 || s == 0 || s == LONG.len() - 2 {
                    let k = t * LONG.len() + s;
                    quad([k, k + 1, k + LONG.len() + 1, k + LONG.len()]);
                }
            }
        }
        for (i, above) in RIM.into_iter().enumerate() {
            let j = (i + 1) % RIM.len();
            quad([35 + i, 35 + j, RIM[j], above]);
        }
    }

    fn pallet(&mut self, x: f64, y: f64, z: f64) {
        let (l, r) = (x - LAYER_X / 2.0, x + LAYER_X / 2.0);
        let (n, f) = (y - LAYER_Y / 2.0, y + LAYER_Y / 2.0);
        for k in [0.0, 0.5, 1.0] {
            let a = n + k * (LAYER_Y - 100.0);
            self.block([l, r], [a, a + 100.0], [z, z + 20.0], WOOD2);
            for m in [0.0, 0.5, 1.0] {
                let b = l + m * (LAYER_X - 140.0);
                self.block([b, b + 140.0], [a, a + 100.0], [z + 20.0, z + 108.0], WOOD2);
            }
            self.block([l, r], [a, a + 100.0], [z + 108.0, z + 128.0], WOOD2);
        }
        for k in 0..7 {
            let a = l + k as f64 / 6.0 * (LAYER_X - 130.0);
            self.block([a, a + 130.0], [n, f], [z + 128.0, z + PALLET_HEIGHT], WOOD);
        }
    }

    fn load(&mut self, p: &Pallet, shift: f64) {
        self.pallet(p.x, LAYER_MID_Y + shift, p.z);
        let top = p.bags.iter().map(|b| b.at[2]).fold(f64::MIN, f64::max);
        for b in &p.bags {
            let b = Bag { at: [b.at[0], b.at[1] + shift, b.at[2]], ..*b };
            self.bag(&b, b.at[2] < top - 30.0);
        }
    }

    /// A green belt along points in X and Z, with cleats that run with it.
    pub(in crate::gui) fn belt(&mut self, path: &[[f64; 2]], [y0, y1]: [f64; 2], travel: f64) {
        const PITCH: f64 = 280.0;
        let mut run = 0.0;
        for w in path.windows(2) {
            let ([xa, za], [xb, zb]) = (w[0], w[1]);
            let length = (xb - xa).hypot(zb - za);
            let at = |s: f64, y: f64, up: f64| [xa + (xb - xa) * s / length, y, za + (zb - za) * s / length + up];
            let strip = |a: f64, b: f64, up: f64| [at(a, y0, up), at(b, y0, up), at(b, y1, up), at(a, y1, up)];
            self.side(strip(0.0, length, 0.0), GREEN);
            let under = strip(0.0, length, -70.0);
            self.side([under[3], under[2], under[1], under[0]], CLEAT);
            let mut s = (travel - run).rem_euclid(PITCH);
            while s < length {
                self.side(strip(s, (s + 45.0).min(length), 2.0), CLEAT);
                s += PITCH;
            }
            run += length;
        }
        let [first, last] = [path[0], path[path.len() - 1]];
        for [x, z] in [first, last] {
            let x = x + if x == first[0] { 38.0 } else { -38.0 };
            self.drum([x, y0, z - 38.0], [x, y1, z - 38.0], 37.0, GREEN, Some(travel / 37.0));
        }
    }

    /// Frames on both sides of a belt or of rollers.
    pub(in crate::gui) fn rails(&mut self, path: &[[f64; 2]], [y0, y1]: [f64; 2], high: f64) {
        for w in path.windows(2) {
            for y in [[y0 - 45.0, y0 - 4.0], [y1 + 4.0, y1 + 45.0]] {
                self.beam([w[0][0], w[0][1] - high], [w[1][0], w[1][1] - high], high + 14.0, y, STEEL);
            }
        }
    }

    /// Two posts with a tie, across the belts.
    pub(in crate::gui) fn legs(&mut self, x: f64, [y0, y1]: [f64; 2], top: f64) {
        let h = LEG / 2.0;
        for y in [y0, y1] {
            self.block([x - h, x + h], [y - h, y + h], [0.0, top], STEEL);
            self.block([x - 75.0, x + 75.0], [y - 75.0, y + 75.0], [0.0, 14.0], GREY);
        }
        let mut z = 250.0;
        while z < top - 200.0 {
            self.block([x - 25.0, x + 25.0], [y0 + h, y1 - h], [z, z + 50.0], STEEL);
            z += 900.0;
        }
    }

    /// Blue motor with a yellow cover over its drive, along Y towards the viewer.
    pub(in crate::gui) fn motor(&mut self, [x, y, z]: Point) {
        self.block([x - 90.0, x + 90.0], [y - 45.0, y], [z - 90.0, z + 90.0], YELLOW);
        self.tube([x, y - 45.0, z], [x, y - 260.0, z], 68.0, BLUE);
        self.tube([x, y - 260.0, z], [x, y - 290.0, z], 60.0, DARK);
    }

    /// A block that shines in the same way on every side.
    pub(in crate::gui) fn glow(&mut self, x: [f64; 2], y: [f64; 2], z: [f64; 2], color: Color) {
        let light = std::mem::replace(&mut self.light, [0.0; 3]);
        self.block(x, y, z, shade(color, 1.0 / 0.6));
        self.light = light;
    }

    /// Photo eye across a belt: two heads, and the light between them.
    fn eye(&mut self, x: f64, on: bool) {
        let z = BELT_Z + 75.0;
        for y in [-425.0, 425.0] {
            self.block([x - 28.0, x + 28.0], [y - 30.0, y + 30.0], [z - 35.0, z + 35.0], BLACK);
            self.block([x - 12.0, x + 12.0], [y - 12.0, y + 12.0], [z - 160.0, z - 35.0], GREY);
            let lamp = if on { rgb(0xFF3020) } else { rgb(0x2E7D32) };
            self.block([x - 20.0, x + 20.0], [y - 20.0, y + 20.0], [z + 35.0, z + if on { 75.0 } else { 50.0 }], lamp);
        }
        let (r, color) = if on { (13.0, rgb(0xFF2A1A)) } else { (4.0, rgb(0xC05048)) };
        self.glow([x - r, x + r], [-395.0, 395.0], [z - r, z + r], color);
    }

    /// A yellow railing between two points of a floor.
    fn railing(&mut self, a: Point, b: Point) {
        let d = sub(b, a);
        let n = (size(d) / 900.0).ceil().max(1.0);
        let at = |k: f64, up: f64| [a[0] + d[0] * k / n, a[1] + d[1] * k / n, a[2] + d[2] * k / n + up];
        for k in 0..=n as usize {
            self.tube(at(k as f64, 0.0), at(k as f64, 1000.0), 20.0, YELLOW);
        }
        for up in [520.0, 1000.0] {
            self.tube(at(0.0, up), at(n, up), 20.0, YELLOW);
        }
    }

    pub fn build(&mut self, s: &Shown) {
        self.floor(s);
        self.bagging();
        self.infeed(s);
        self.press(s);
        self.clamp(s);
        self.row(s);
        self.tower(s);
        self.pusher(s);
        self.hoist(s);
        self.pallets(s);
        self.walkway();
        self.cabinet(s);
        self.modules(s);
        if let Some(y) = s.forklift {
            self.forklift(y, s);
        }
        for b in &s.machine.bags {
            self.bag(b, false);
        }
        let i = |i: In| s.inputs.input(i);
        for (x, on) in [(EYE_PRESS, i(In::BagPress)), (EYE_TURN, i(In::BagTurn)), (EYE_ROW_IN, i(In::BagRowIn)), (EYE_ROW_FULL, i(In::RowFull)), (EYE_ROW_END, i(In::BagRowEnd))] {
            self.eye(x, on);
        }
    }

    fn floor(&mut self, s: &Shown) {
        self.grid(s.dark, 1000.0);
        let mut below = vec![
            ([-7950.0, -7150.0], [-420.0, 1250.0]),
            ([-7150.0, ROW_BELT.1], [-390.0, 390.0]),
            ([MAGAZINE_X - 650.0, MAGAZINE_X + 650.0], [-1550.0, -450.0]),
            ([PALLET_BELT.0, OUTFEED.1], [-1540.0, -460.0]),
            ([-2900.0, -260.0], [420.0, 1150.0]),
            ([1750.0, 2350.0], [100.0, 500.0]),
        ];
        if let Some(y) = s.forklift {
            below.push(([4300.0, 5200.0], [y, y + 1800.0]));
        }
        self.shadows(&below, s.dark, 110.0);
    }

    /// Lines on the floor, wide enough to fill the window at the smallest zoom.
    pub(in crate::gui) fn grid(&mut self, dark: bool, pitch: f64) {
        let line = if dark { rgb(0x383C40) } else { rgb(0xCBCFD3) };
        let half = pitch * 0.006;
        let all = [-40.0 * pitch, 40.0 * pitch];
        for k in -24..=24 {
            let at = [k as f64 * pitch - half, k as f64 * pitch + half];
            self.mark(at, all, 1.0, line);
            self.mark(all, at, 1.0, line);
        }
    }

    /// Shadows straight below the large parts; the soft rims go first.
    pub(in crate::gui) fn shadows(&mut self, below: &[([f64; 2], [f64; 2])], dark: bool, soft: f64) {
        let (rim, deep) = if dark { (rgb(0x24272A), rgb(0x1C1E20)) } else { (rgb(0xCDD1D5), rgb(0xB9BEC3)) };
        for (grow, color, z) in [(soft, rim, 2.0), (-soft * 0.2, deep, 4.0)] {
            for (x, y) in below {
                self.mark([x[0] - grow, x[1] + grow], [y[0] - grow, y[1] + grow], z, color);
            }
        }
    }

    /// The bagging machine: a cabinet behind the belt, a hopper and a spout over it.
    fn bagging(&mut self) {
        self.block([-7920.0, -7180.0], [400.0, 1250.0], [0.0, 2150.0], STEEL);
        self.block([-7920.0, -7180.0], [400.0, 1250.0], [2150.0, 2190.0], GREY);
        self.block([-7920.0, -7180.0], [-430.0, 400.0], [1080.0, 2150.0], STEEL);
        self.block([-7920.0, -7180.0], [-430.0, 400.0], [2150.0, 2190.0], GREY);
        for x in [-7880.0, -7220.0] {
            self.block([x - 40.0, x + 40.0], [-430.0, -350.0], [0.0, 1080.0], STEEL);
        }
        // Door with a window, a panel and a name plate on the side of the viewer.
        self.block([-7860.0, -7240.0], [-440.0, -430.0], [1150.0, 1880.0], GREY);
        self.block([-7820.0, -7480.0], [-446.0, -440.0], [1230.0, 1820.0], rgb(0x35556E));
        self.block([-7420.0, -7280.0], [-452.0, -440.0], [1480.0, 1780.0], BLACK);
        self.block([-7400.0, -7300.0], [-456.0, -452.0], [1620.0, 1760.0], rgb(0x5FB4E8));
        for (k, color) in [rgb(0x25B84A), rgb(0xE23B3B)].into_iter().enumerate() {
            let x = -7385.0 + 70.0 * k as f64;
            self.tube([x, -452.0, 1545.0], [x, -470.0, 1545.0], 20.0, color);
        }
        self.block([-7920.0, -7180.0], [-436.0, -430.0], [1940.0, 2080.0], BLUE);
        // Strips of rubber where the bags come out.
        for k in 0..6 {
            let y = -330.0 + 112.0 * k as f64;
            self.block([-7186.0, -7180.0], [y, y + 100.0], [960.0, 1080.0], DARK);
        }
        // Hopper with a rim.
        let (x, y) = ([-7550.0, 300.0], [220.0, 480.0]);
        let level = |r: [f64; 2], z: f64| [[x[0] - r[0], x[1] - r[1], z], [x[0] + r[0], x[1] - r[1], z], [x[0] + r[0], x[1] + r[1], z], [x[0] - r[0], x[1] + r[1], z]];
        let ([a, b, c, d], [e, f, g, h]) = (level([y[0], y[0]], 2190.0), level([y[1], y[1]], 2900.0));
        self.body([a, b, c, d, e, f, g, h], GREY);
        self.block([-8050.0, -7050.0], [-200.0, 800.0], [2900.0, 3200.0], STEEL);
        self.block([-8000.0, -7100.0], [-150.0, 750.0], [3200.0, 3204.0], DARK);
        self.tube([-7550.0, 1000.0, 2190.0], [-7550.0, 1000.0, 2560.0], 95.0, BLUE);
    }

    fn infeed(&mut self, s: &Shown) {
        let path = [[INFEED_BELT.0, INFEED_Z], [CLIMB.0, INFEED_Z], [CLIMB.1, BELT_Z], [INFEED_BELT.1, BELT_Z]];
        let y = [-BELT_WIDTH / 2.0, BELT_WIDTH / 2.0];
        self.belt(&path, y, s.machine.travel[0]);
        self.rails(&path, y, 130.0);
        for x in [-6980.0, -6100.0, -5200.0, -4300.0, -3400.0] {
            self.legs(x, [-375.0, 375.0], infeed_z(x) - 120.0);
        }
        // Yellow guides that keep the bags on the belt.
        for y in [-385.0, 385.0] {
            let up = |x: f64, z: f64| [x, y, z + 190.0];
            let line = [up(-7100.0, INFEED_Z), up(CLIMB.0, INFEED_Z), up(CLIMB.1, BELT_Z), up(-2560.0, BELT_Z)];
            for w in line.windows(2) {
                self.tube(w[0], w[1], 17.0, YELLOW);
            }
            for k in 0..=9 {
                let x = -7060.0 + 490.0 * k as f64;
                self.tube([x, y, infeed_z(x)], [x, y, infeed_z(x) + 190.0], 11.0, YELLOW);
            }
        }
        self.motor([-3000.0, -400.0, BELT_Z - 80.0]);
    }

    fn press(&mut self, s: &Shown) {
        let y = [-BELT_WIDTH / 2.0, BELT_WIDTH / 2.0];
        let path = [[PRESS_BELT.0 + 10.0, BELT_Z], [PRESS_BELT.1 - 5.0, BELT_Z]];
        self.belt(&path, y, s.machine.travel[1]);
        self.rails(&path, y, 170.0);
        self.legs(-2780.0, [-375.0, 375.0], BELT_Z - 170.0);
        self.legs(-1500.0, [-375.0, 375.0], BELT_Z - 170.0);
        let r = 115.0;
        let z = BELT_Z + s.bag_height + r;
        for x in [PRESS_ROLL - 150.0, PRESS_ROLL + 150.0] {
            self.drum([x, -335.0, z], [x, 335.0, z], r, DARK, Some(s.machine.travel[1] / r));
            self.tube([x, -400.0, z], [x, 400.0, z], 26.0, GREY);
        }
        for (y0, y1) in [(-405.0, -365.0), (365.0, 405.0)] {
            self.block([PRESS_ROLL - 330.0, PRESS_ROLL + 330.0], [y0, y1], [z - 45.0, z + 45.0], STEEL);
            for x in [PRESS_ROLL - 330.0, PRESS_ROLL + 270.0] {
                self.block([x, x + 60.0], [y0, y1], [BELT_Z, z + 190.0], STEEL);
            }
            self.block([PRESS_ROLL - 330.0, PRESS_ROLL + 330.0], [y0, y1], [z + 190.0, z + 250.0], STEEL);
        }
        for x in [PRESS_ROLL - 300.0, PRESS_ROLL + 300.0] {
            self.block([x - 30.0, x + 30.0], [-365.0, 365.0], [z + 190.0, z + 250.0], STEEL);
        }
        self.motor([PRESS_ROLL + 150.0, -405.0, z]);
        self.motor([PRESS_BELT.1 - 150.0, -400.0, BELT_Z - 80.0]);
    }

    /// The clamp turns under its portal. Its plates swing up as they open, so
    /// that a turned bag can leave between the belts and them.
    fn clamp(&mut self, s: &Shown) {
        let y = [-BELT_WIDTH / 2.0, BELT_WIDTH / 2.0];
        let path = [[TURN_BELT.0 + 5.0, BELT_Z], [TURN_BELT.1 - 5.0, BELT_Z]];
        self.belt(&path, y, s.machine.travel[2]);
        self.rails(&path, y, 170.0);
        for y in [-460.0, 460.0] {
            self.block([TURN_X - 50.0, TURN_X + 50.0], [y - 50.0, y + 50.0], [0.0, 3300.0], STEEL);
            self.block([TURN_X - 90.0, TURN_X + 90.0], [y - 90.0, y + 90.0], [0.0, 14.0], GREY);
        }
        self.block([TURN_X - 70.0, TURN_X + 70.0], [-510.0, 510.0], [3180.0, 3300.0], STEEL);
        // Drive on top: gear, then the motor.
        self.block([TURN_X - 130.0, TURN_X + 130.0], [-130.0, 130.0], [3300.0, 3400.0], YELLOW);
        self.tube([TURN_X, 0.0, 3400.0], [TURN_X, 0.0, 3640.0], 85.0, BLUE);
        self.tube([TURN_X, 0.0, 3640.0], [TURN_X, 0.0, 3680.0], 72.0, DARK);
        self.tube([TURN_X, 0.0, 3040.0], [TURN_X, 0.0, 3180.0], 70.0, GREY);

        let at = [TURN_X, 0.0, 0.0];
        let (sin, cos) = s.machine.axes[TURN].to_radians().sin_cos();
        let way = (cos, sin);
        self.turned(at, way, [-60.0, 60.0], [-350.0, 350.0], [2960.0, 3040.0], YELLOW);
        let shut = s.machine.cylinders.clamp;
        for k in [-1.0, 1.0] {
            // Inner face of the plate.
            let face = BAG_WIDTH / 2.0 + 150.0 * (1.0 - shut);
            let lift = BELT_Z + 25.0 + 275.0 * (1.0 - shut);
            let span = |a: f64, b: f64| if k > 0.0 { [a, b] } else { [-b, -a] };
            self.turned(at, way, [-230.0, 230.0], span(face, face + 24.0), [lift, lift + 165.0], ORANGE);
            self.turned(at, way, [-40.0, 40.0], span(face + 24.0, face + 60.0), [lift + 40.0, 3000.0], GREY);
            self.turned(at, way, [-190.0, 190.0], span(face + 24.0, face + 44.0), [lift + 60.0, lift + 105.0], GREY);
        }
    }

    fn row(&mut self, s: &Shown) {
        let y = [-BELT_WIDTH / 2.0, BELT_WIDTH / 2.0];
        let path = [[ROW_BELT.0, BELT_Z], [ROW_BELT.1, BELT_Z]];
        self.belt(&path, y, s.machine.travel[3]);
        self.rails(&path, y, 170.0);
        for x in [-100.0, 1190.0] {
            self.legs(x, [-300.0, 300.0], BELT_Z - 170.0);
        }
        // End stop on two brackets.
        self.block([ROW_STOP + 2.0, ROW_STOP + 28.0], [-330.0, 330.0], [BELT_Z + 8.0, BELT_Z + 200.0], ORANGE);
        self.block([ROW_STOP + 28.0, ROW_STOP + 90.0], [-395.0, 395.0], [BELT_Z + 60.0, BELT_Z + 120.0], STEEL);
        self.motor([350.0, -400.0 + 45.0, BELT_Z - 250.0]);
    }

    fn tower(&mut self, s: &Shown) {
        let h = LEG / 2.0;
        for x in POST_X {
            for y in POST_Y {
                self.block([x - h, x + h], [y - h, y + h], [0.0, TOP], STEEL);
                self.block([x - 90.0, x + 90.0], [y - 90.0, y + 90.0], [0.0, 16.0], GREY);
            }
            self.block([x - h, x + h], [POST_Y[0] + h, POST_Y[1] - h], [TOP - 100.0, TOP], STEEL);
        }
        let inside = [POST_X[0] + h, POST_X[1] - h];
        for y in POST_Y {
            self.block(inside, [y - h, y + h], [TOP - 100.0, TOP], STEEL);
        }
        let c = s.machine.cylinders;

        // The split plate runs apart on two long rails.
        for y in [[-1575.0, -1515.0], [-485.0, -450.0]] {
            self.block([-640.0, 1840.0], y, [PLATE_BOTTOM - 85.0, PLATE_BOTTOM - 5.0], STEEL);
        }
        for x in [-640.0, 1800.0] {
            self.block([x, x + 40.0], [-1515.0, -485.0], [PLATE_BOTTOM - 85.0, PLATE_BOTTOM - 25.0], STEEL);
        }
        let open = 600.0 * c.plate;
        for (x, rib) in [([-open, 600.0 - open - 2.0], -open + 60.0), ([602.0 + open, 1200.0 + open], 1100.0 + open)] {
            self.block(x, [-1545.0, -462.0], [PLATE_BOTTOM, PLATE_TOP], GREY);
            self.block([rib, rib + 40.0], [-1540.0, -1500.0], [PLATE_TOP, PLATE_TOP + 45.0], YELLOW);
        }
        // Stop on the side of the viewer: two bars, so that the layer stays in sight.
        for z in [PLATE_TOP + 25.0, PLATE_TOP + 110.0] {
            self.block([-20.0, 1220.0], [-1535.0, -1512.0], [z, z + 28.0], YELLOW);
        }
        for x in [-20.0, 600.0, 1190.0] {
            self.block([x, x + 30.0], [-1565.0, -1535.0], [PLATE_BOTTOM - 5.0, PLATE_TOP + 138.0], STEEL);
        }

        // Plates that square the layer, each on two short cylinders.
        let gap = 75.0 * (1.0 - c.squeeze);
        for (x, way) in [(-gap, -1.0), (LAYER_X + gap, 1.0)] {
            let span = |a: f64, b: f64| if way > 0.0 { [x + a, x + b] } else { [x - b, x - a] };
            self.block(span(2.0, 24.0), [-1480.0, -520.0], [PLATE_TOP + 18.0, PLATE_TOP + 170.0], ORANGE);
            let wall = if way > 0.0 { POST_X[1] } else { POST_X[0] };
            for y in [-1250.0, -750.0] {
                self.tube([x + 24.0 * way, y, PLATE_TOP + 95.0], [wall, y, PLATE_TOP + 95.0], 16.0, GREY);
                self.tube([wall - 60.0 * way, y, PLATE_TOP + 95.0], [wall + 90.0 * way, y, PLATE_TOP + 95.0], 34.0, DARK);
            }
            self.block([wall - h, wall + h], [POST_Y[0] + h, POST_Y[1] - h], [PLATE_TOP + 20.0, PLATE_TOP + 60.0], STEEL);
        }

        // Press plate: slats under a frame, on two cylinders.
        let z = press_z(s);
        for k in 0..6 {
            let y = -1455.0 + 160.0 * k as f64;
            self.block([40.0, 1160.0], [y, y + 105.0], [z, z + 25.0], ORANGE);
        }
        for x in [200.0, 960.0] {
            self.block([x, x + 60.0], [-1455.0, -550.0], [z + 25.0, z + 75.0], STEEL);
        }
        for x in [230.0, 990.0] {
            self.tube([x, LAYER_MID_Y, z + 75.0], [x, LAYER_MID_Y, TOP - 80.0], 20.0, GREY);
            self.tube([x, LAYER_MID_Y, TOP - 100.0], [x, LAYER_MID_Y, TOP + 220.0], 48.0, DARK);
        }
        self.block(inside, [LAYER_MID_Y - 50.0, LAYER_MID_Y + 50.0], [TOP - 90.0, TOP - 10.0], STEEL);
    }

    fn pusher(&mut self, s: &Shown) {
        let low = 2740.0;
        for x in [[-105.0, -55.0], [1255.0, 1305.0]] {
            self.block(x, [-1580.0, PUSH_REAR], [low, low + 70.0], STEEL);
            self.block([x[0] - 15.0, x[1] + 15.0], [PUSH_REAR - 40.0, PUSH_REAR + 40.0], [0.0, low + 70.0], STEEL);
            self.block([x[0] - 55.0, x[1] + 55.0], [PUSH_REAR - 80.0, PUSH_REAR + 80.0], [0.0, 14.0], GREY);
            // Brackets to the posts of the tower.
            let bracket = if x[0] < 0.0 { [POST_X[0] - 40.0, x[1]] } else { [x[0], POST_X[1] + 40.0] };
            for y in POST_Y {
                self.block(bracket, [y - 20.0, y + 20.0], [low + 10.0, low + 60.0], STEEL);
            }
        }
        self.block([-55.0, 1255.0], [PUSH_REAR - 30.0, PUSH_REAR + 30.0], [low, low + 70.0], STEEL);

        let face = PUSHER_Y - s.machine.axes[PUSH];
        let z = BELT_Z + 18.0 + 262.0 * (1.0 - s.machine.cylinders.pusher);
        self.block([20.0, 1180.0], [face, face + 26.0], [z, z + 175.0], ORANGE);
        self.block([20.0, 1180.0], [face + 26.0, face + 60.0], [z + 130.0, z + 175.0], GREY);
        for x in [250.0, 950.0] {
            self.tube([x, face + 60.0, z + 150.0], [x, face + 60.0, 2900.0], 18.0, GREY);
            self.tube([x, face + 60.0, 2880.0], [x, face + 60.0, 3040.0], 40.0, DARK);
        }
        self.block([-120.0, 1320.0], [face + 25.0, face + 135.0], [low + 72.0, low + 170.0], YELLOW);
        self.block([560.0, 760.0], [face + 135.0, face + 300.0], [low + 80.0, low + 200.0], YELLOW);
        self.tube([760.0, face + 215.0, low + 140.0], [990.0, face + 215.0, low + 140.0], 60.0, BLUE);
    }

    fn hoist(&mut self, s: &Shown) {
        for x in [330.0, 870.0] {
            self.block([x - 60.0, x + 60.0], [-478.0, -402.0], [0.0, 2380.0], GREY);
            self.block([x - 25.0, x + 25.0], [-486.0, -478.0], [100.0, 2380.0], DARK);
        }
        self.block([270.0, 930.0], [-478.0, -402.0], [2300.0, 2380.0], GREY);
        self.block([500.0, 700.0], [-478.0, -402.0], [0.0, 210.0], YELLOW);
        self.tube([600.0, -402.0, 120.0], [600.0, -130.0, 120.0], 85.0, BLUE);
        let top = PALLET_Z + s.machine.axes[HOIST];
        for x in [330.0, 870.0] {
            self.block([x - 85.0, x + 85.0], [-520.0, -486.0], [top - 190.0, top + 190.0], YELLOW);
        }
        let x = [HOIST_ROLLERS.0, HOIST_ROLLERS.1];
        self.block(x, [-1480.0, -520.0], [top - 180.0, top - 95.0], STEEL);
        self.rollers(x, top, s.machine.travel[5]);
        // Folding cover down to the floor.
        for k in [220.0, 980.0] {
            self.tube([k, -1250.0, 30.0], [1200.0 - k, -1250.0, top - 180.0], 26.0, GREY);
            self.tube([k, -750.0, 30.0], [1200.0 - k, -750.0, top - 180.0], 26.0, GREY);
        }
        self.block([120.0, 1080.0], [-1320.0, -680.0], [0.0, 30.0], GREY);
    }

    /// Rollers across the way of the pallets between two side frames.
    fn rollers(&mut self, [x0, x1]: [f64; 2], top: f64, travel: f64) {
        const R: f64 = 42.0;
        let n = ((x1 - x0) / 133.0).round();
        let pitch = (x1 - x0) / n;
        for k in 0..n as usize {
            let x = x0 + pitch * (k as f64 + 0.5);
            self.drum([x, -1470.0, top - R], [x, -530.0, top - R], R, GREY, Some(travel / R));
        }
        for y in [[-1500.0, -1470.0], [-530.0, -500.0]] {
            self.block([x0, x1], y, [top - 110.0, top - 8.0], STEEL);
        }
    }

    fn pallets(&mut self, s: &Shown) {
        let m = &s.machine;
        // Three narrow green belts carry the empty pallets.
        let path = [[PALLET_BELT.0, PALLET_Z], [PALLET_BELT.1, PALLET_Z]];
        for y in [-1440.0, -1060.0, -680.0] {
            self.belt(&path, [y, y + 120.0], m.travel[4]);
        }
        for y in [[-1500.0, -1450.0], [-550.0, -500.0]] {
            self.block([PALLET_BELT.0, PALLET_BELT.1], y, [PALLET_Z - 130.0, PALLET_Z - 12.0], STEEL);
        }
        for x in [-2840.0, -1500.0, -120.0] {
            self.legs(x, [-1470.0, -530.0], PALLET_Z - 130.0);
            self.block([x - 30.0, x + 30.0], [-1450.0, -550.0], [PALLET_Z - 130.0, PALLET_Z - 80.0], STEEL);
        }
        self.motor([-420.0, -1500.0, PALLET_Z - 90.0]);

        // The magazine holds its stack above the belt.
        let (l, r) = (MAGAZINE_X - 640.0, MAGAZINE_X + 640.0);
        let high = 2300.0;
        for (x, xs) in [(l, 1.0), (r, -1.0)] {
            for (y, ys) in [(-1540.0, 1.0), (-460.0, -1.0)] {
                let span = |a: f64, w: f64, k: f64| if k > 0.0 { [a, a + w] } else { [a - w, a] };
                // An angle section around each corner.
                self.block(span(x, 150.0, xs), span(y, 14.0, ys), [0.0, high], STEEL);
                self.block(span(x, 14.0, xs), span(y, 150.0, ys), [0.0, high], STEEL);
            }
        }
        for y in [[-1560.0, -1541.0], [-459.0, -440.0]] {
            self.block([l, r], y, [high - 90.0, high], STEEL);
            self.block([l, r], y, [760.0, 830.0], YELLOW);
        }
        for x in [[l - 20.0, l - 1.0], [r + 1.0, r + 20.0]] {
            self.block(x, [-1560.0, -440.0], [high - 90.0, high], STEEL);
        }
        for x in [MAGAZINE_X - 300.0, MAGAZINE_X + 300.0] {
            self.tube([x, -1561.0, 795.0], [x, -1680.0, 795.0], 38.0, DARK);
        }
        for k in 0..m.magazine {
            self.pallet(MAGAZINE_X, LAYER_MID_Y, 690.0 + k as f64 * (PALLET_HEIGHT + 4.0));
        }

        self.rollers([OUTFEED.0, OUTFEED.1], PALLET_Z, m.travel[6]);
        for x in [1330.0, 2620.0, 3950.0, 5270.0] {
            self.legs(x, [-1485.0, -515.0], PALLET_Z - 110.0);
        }
        self.motor([1900.0, -1500.0, PALLET_Z - 90.0]);
        self.block([OUTFEED.1, OUTFEED.1 + 25.0], [-1500.0, -500.0], [PALLET_Z - 110.0, PALLET_Z + 60.0], YELLOW);
        for p in &m.pallets {
            self.load(p, 0.0);
        }
    }

    /// Service floor behind the belts, with its railing and a stair.
    fn walkway(&mut self) {
        let (x, y, z) = ([-2900.0, -300.0], [480.0, 1150.0], 1650.0);
        self.block(x, y, [z - 90.0, z], GREY);
        for a in [-2850.0, -1600.0, -350.0] {
            self.legs(a, [y[0] + 40.0, y[1] - 40.0], z - 90.0);
        }
        self.railing([x[0], y[1], z], [x[1], y[1], z]);
        self.railing([x[1], y[0], z], [x[1], y[1], z]);
        let foot = -4500.0;
        for y in [y[0], y[1] - 40.0] {
            self.beam([foot, 0.0], [x[0], z - 160.0], 160.0, [y, y + 40.0], STEEL);
        }
        for k in 1..8 {
            let t = k as f64 / 8.0;
            let a = foot + (x[0] - foot) * t;
            self.block([a - 110.0, a + 110.0], [y[0] + 40.0, y[1] - 40.0], [z * t, z * t + 30.0], GREY);
        }
        self.railing([foot + 100.0, y[1] - 20.0, 100.0], [x[0], y[1] - 20.0, z]);
    }

    fn cabinet(&mut self, s: &Shown) {
        self.control_cabinet([1750.0, 100.0], [s.outputs.output(Out::LampGreen), s.outputs.output(Out::LampRed)]);
    }

    /// Control cabinet with the two lamps of the machine; `x` and `y` are its near corner.
    pub(in crate::gui) fn control_cabinet(&mut self, [x, y]: [f64; 2], [green, red]: [bool; 2]) {
        self.block([x, x + 600.0], [y, y + 400.0], [100.0, 1900.0], STEEL);
        self.block([x, x + 600.0], [y, y + 400.0], [0.0, 100.0], DARK);
        self.block([x + 130.0, x + 470.0], [y - 10.0, y], [1250.0, 1520.0], BLACK);
        self.block([x + 150.0, x + 450.0], [y - 14.0, y - 10.0], [1280.0, 1500.0], rgb(0x5FB4E8));
        let (x, y) = (x + 300.0, y + 200.0);
        self.tube([x, y, 1900.0], [x, y, 2100.0], 25.0, DARK);
        let lamp = |on: bool, lit: u32, off: u32| rgb(if on { lit } else { off });
        self.tube([x, y, 2100.0], [x, y, 2260.0], 65.0, lamp(green, 0x30FF60, 0x1F5230));
        self.tube([x, y, 2265.0], [x, y, 2425.0], 65.0, lamp(red, 0xFF3A30, 0x5A2322));
        self.tube([x, y, 2425.0], [x, y, 2450.0], 65.0, DARK);
    }

    fn modules(&mut self, s: &Shown) {
        for ((at, w), state) in IO_BOX.into_iter().zip(s.modules) {
            self.io_module(at, w, state);
        }
    }

    /// An I/O module in its enclosure: a row of terminals, and the lamp of the network.
    pub(in crate::gui) fn io_module(&mut self, [x, y, z]: Point, w: f64, (online, op): (bool, bool)) {
        let deep = 85.0;
        self.block([x, x + w], [y, y + deep], [z, z + IO_HIGH], GREY);
        self.block([x + 20.0, x + w - 20.0], [y - 4.0, y], [z + 20.0, z + IO_HIGH - 20.0], BLACK);
        let n = 6;
        let step = (w - 60.0) / n as f64;
        for k in 0..n {
            let left = x + 30.0 + k as f64 * step;
            self.block([left, left + step * 0.8], [y - 22.0, y - 4.0], [z + 60.0, z + 230.0], if k == 0 { BLUE } else { STEEL });
        }
        let lamp = match (online, op) {
            (false, _) => rgb(0xFF3A30),
            (_, true) => rgb(0x30FF60),
            _ => rgb(0x6C7278),
        };
        self.block([x + 30.0, x + 90.0], [y - 22.0, y - 4.0], [z + 270.0, z + 330.0], lamp);
        self.tube([x + w / 2.0, y + deep / 2.0, z - 160.0], [x + w / 2.0, y + deep / 2.0, z], 16.0, DARK);
    }

    /// Orange forklift behind the end of the outfeed. `y` is its mast.
    fn forklift(&mut self, y: f64, s: &Shown) {
        let x = 4750.0;
        for k in [-200.0, 200.0] {
            self.block([x + k - 55.0, x + k + 55.0], [y - 1050.0, y], [RIDE - 45.0, RIDE], DARK);
        }
        self.block([x - 400.0, x + 400.0], [y - 5.0, y + 40.0], [RIDE - 60.0, RIDE + 380.0], DARK);
        for k in [-330.0, 270.0] {
            self.block([x + k, x + k + 60.0], [y + 40.0, y + 130.0], [60.0, 2250.0], DARK);
        }
        self.block([x - 330.0, x + 330.0], [y + 40.0, y + 130.0], [2190.0, 2250.0], DARK);
        self.block([x - 430.0, x + 430.0], [y + 150.0, y + 1650.0], [180.0, 760.0], ORANGE);
        self.block([x - 430.0, x + 430.0], [y + 1100.0, y + 1700.0], [760.0, 1080.0], ORANGE);
        self.block([x - 250.0, x + 250.0], [y + 700.0, y + 1100.0], [760.0, 900.0], BLACK);
        self.block([x - 250.0, x + 250.0], [y + 1000.0, y + 1100.0], [900.0, 1350.0], BLACK);
        for (a, b) in [(-420.0, 260.0), (360.0, 260.0), (-420.0, 1560.0), (360.0, 1560.0)] {
            self.block([x + a, x + a + 60.0], [y + b, y + b + 60.0], [760.0, 2080.0], BLACK);
        }
        self.block([x - 430.0, x + 430.0], [y + 240.0, y + 1640.0], [2080.0, 2130.0], ORANGE);
        for (a, b) in [(-450.0, -330.0), (330.0, 450.0)] {
            for (at, r) in [(420.0, 240.0), (1400.0, 210.0)] {
                self.tube([x + a, y + at, r], [x + b, y + at, r], r, BLACK);
                self.tube([x + a - 6.0, y + at, r], [x + b + 6.0, y + at, r], r * 0.5, GREY);
            }
        }
        if let Some(p) = &s.carried {
            let up = RIDE - p.z;
            let mut p = p.clone();
            p.z += up;
            p.bags.iter_mut().for_each(|b| b.at[2] += up);
            self.load(&p, y - 540.0 - LAYER_MID_Y);
        }
    }
}
