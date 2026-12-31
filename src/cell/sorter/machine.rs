//! Parcels, belts, wheels, chutes and sensors.
//!
//! A parcel lies on a grid of points. Under each of them runs a belt, a row of
//! wheels or a roller of a chute, and drags the parcel along with friction. So it
//! shifts and turns by itself when the wheels under it are steered.

use super::*;

// ---- along the line, X in mm ----

/// Height of the belts, and half the width of the line.
pub const TOP: f64 = 800.0;
pub const HALF: f64 = 300.0;
/// Starts of the feeding belt, the metering belt and the main belt.
pub const FEED: f64 = -4700.0;
pub const METER: f64 = -3400.0;
pub const MAIN: f64 = -2600.0;
/// Start of each wheel bed, and its length.
pub const BED: [f64; 3] = [0.0, 1400.0, 2800.0];
pub const BED_LEN: f64 = 650.0;
/// End of the last belt, where the chute of the rejected parcels begins.
pub const END: f64 = 4050.0;

pub const EYE_METER: f64 = MAIN - 150.0;
pub const EYE_SCAN: f64 = -2300.0;
/// Line of the barcode scanner.
pub const SCAN: f64 = -2150.0;
pub const EYE_BED: [f64; 3] = [BED[0] - 350.0, BED[1] - 350.0, BED[2] - 350.0];
pub const EYE_END: f64 = 3950.0;

// ---- chutes ----

/// The open side of the line at a bed, from its start: here a chute begins.
pub const MOUTH: (f64, f64) = (-80.0, 1080.0);
/// Along a chute, from the middle of its mouth, to the first eye.
pub const EYE_ARRIVE: f64 = 420.0;
/// A chute goes down by this much per mm.
pub const SLOPE: f64 = 0.12;
/// The chute at the end of the line.
pub const LAST: usize = 6;

/// Distance between two edges of the belt encoder.
pub const PULSE: f64 = 50.0;

/// Speeds of the first two belts, as parts of the speed of the main belt.
const FEED_RATE: f64 = 0.32;
const METER_RATE: f64 = 0.6;
/// Parcels slide down a chute with this speed.
const SLIDE: f64 = 1200.0;
/// Belts and wheels start and stop with this acceleration.
pub const RAMP: f64 = 6000.0;
/// Friction on rubber and on the rollers of a chute, as acceleration.
const GRIP: f64 = 7500.0;
const ROLLER_GRIP: f64 = 4000.0;
/// Below this slip the friction grows with the slip.
const CREEP: f64 = 90.0;
/// How long the scanner shows its result.
const READ_TIME: f64 = 0.08;
/// The edge of a chute may press into a carton this far.
const DENT: f64 = 25.0;
/// Faster than this, a parcel that runs into a standing one is wrecked.
const BUMP: f64 = 500.0;
/// A cage takes two stacks of this height, and is then changed.
pub const CAGE_HIGH: f64 = 900.0;
pub const SWAP_TIME: f64 = 3.0;
/// Where the fault "kẹt kiện" holds a parcel by its front.
const STUCK_AT: f64 = EYE_BED[1] + 60.0;

pub const LENGTH: (f64, f64) = (200.0, 600.0);

/// Fields of all the types here are read by the scene.
#[derive(Clone)]
pub struct Parcel {
    pub id: u64,
    /// Middle, and the angle of its length to the line in rad.
    pub at: [f64; 2],
    pub angle: f64,
    vel: [f64; 2],
    spin: f64,
    /// Length, width and height.
    pub size: [f64; 3],
    /// What the label says: chute 1 to 6.
    pub dest: u16,
    pub unreadable: bool,
    /// The chute that it slid into.
    pub chute: Option<usize>,
    stuck: bool,
}

#[derive(Clone)]
pub struct Stacked {
    pub size: [f64; 3],
    pub z: f64,
    pub dest: u16,
}

/// Rolling cage at the end of a chute.
#[derive(Clone, Default)]
pub struct Cage {
    pub stacks: [Vec<Stacked>; 2],
    /// More than 0 while the full one is rolled away and an empty one comes.
    pub swap: f64,
    /// How long the next parcel has been waiting.
    wait: f64,
}

/// A chute: middle of its mouth, its direction, the direction across it, and half
/// its width. The second eye is at `full`, the end stop at `end`.
#[derive(Clone, Copy)]
pub struct Chute {
    pub from: [f64; 2],
    pub way: [f64; 2],
    pub across: [f64; 2],
    pub half: f64,
    pub full: f64,
    pub end: f64,
}

pub const fn chute(k: usize) -> Chute {
    const C: f64 = std::f64::consts::FRAC_1_SQRT_2;
    if k >= LAST {
        return Chute { from: [END, 0.0], way: [1.0, 0.0], across: [0.0, -1.0], half: HALF, full: 850.0, end: 1500.0 };
    }
    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
    let x = BED[k / 2] + (MOUTH.0 + MOUTH.1) / 2.0;
    Chute { from: [x, side * HALF], way: [C, side * C], across: [C, -side * C], half: (MOUTH.1 - MOUTH.0) / 2.0 * C, full: 1300.0, end: 2150.0 }
}

impl Chute {
    /// Along and across the chute.
    pub fn local(&self, p: [f64; 2]) -> [f64; 2] {
        let d = [p[0] - self.from[0], p[1] - self.from[1]];
        [d[0] * self.way[0] + d[1] * self.way[1], d[0] * self.across[0] + d[1] * self.across[1]]
    }
    pub fn world(&self, s: f64, u: f64) -> [f64; 2] {
        [0, 1].map(|i| self.from[i] + s * self.way[i] + u * self.across[i])
    }
    fn angle(&self) -> f64 {
        self.way[1].atan2(self.way[0])
    }
}

impl Parcel {
    fn axes(&self) -> [[f64; 2]; 2] {
        let (s, c) = self.angle.sin_cos();
        [[c, s], [-s, c]]
    }
    /// The point at the fractions `a` and `b` of the length and the width.
    pub fn point(&self, a: f64, b: f64) -> [f64; 2] {
        let [u, v] = self.axes();
        [0, 1].map(|i| self.at[i] + u[i] * a * self.size[0] + v[i] * b * self.size[1])
    }
    pub fn corners(&self) -> [[f64; 2]; 4] {
        [self.point(-0.5, -0.5), self.point(0.5, -0.5), self.point(0.5, 0.5), self.point(-0.5, 0.5)]
    }
    /// Lowest and highest value of `f` over the corners.
    fn span(&self, f: impl Fn([f64; 2]) -> f64) -> (f64, f64) {
        self.corners().into_iter().map(f).fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
    }
    /// How deep the point `p` lies inside along the length and the width, and the
    /// ways out for the parcel.
    fn depth(&self, p: [f64; 2]) -> Option<[(f64, [f64; 2]); 2]> {
        let d = [p[0] - self.at[0], p[1] - self.at[1]];
        let axes = self.axes();
        let list = [0, 1].map(|i| {
            let q = d[0] * axes[i][0] + d[1] * axes[i][1];
            (self.size[i] / 2.0 - q.abs(), axes[i].map(|x| -x * q.signum()))
        });
        (list[0].0 > 0.0 && list[1].0 > 0.0).then_some(list)
    }
    /// How deep both overlap, and the direction from `other` to this one.
    fn overlap(&self, other: &Parcel) -> Option<(f64, [f64; 2])> {
        let d = [self.at[0] - other.at[0], self.at[1] - other.at[1]];
        if d[0].hypot(d[1]) > (self.size[0].hypot(self.size[1]) + other.size[0].hypot(other.size[1])) / 2.0 {
            return None;
        }
        let mut best: Option<(f64, [f64; 2])> = None;
        for a in self.axes().into_iter().chain(other.axes()) {
            let half = |p: &Parcel| p.axes().iter().zip(p.size).map(|(e, l)| (e[0] * a[0] + e[1] * a[1]).abs() * l / 2.0).sum::<f64>();
            let q = d[0] * a[0] + d[1] * a[1];
            let deep = half(self) + half(other) - q.abs();
            if deep <= 0.0 {
                return None;
            }
            if best.is_none_or(|b| deep < b.0) {
                best = Some((deep, a.map(|x| if q < 0.0 { -x } else { x })));
            }
        }
        best
    }
    fn push(&mut self, n: [f64; 2], by: f64) {
        self.at = [0, 1].map(|i| self.at[i] + n[i] * by);
        let v = self.vel[0] * n[0] + self.vel[1] * n[1];
        if v < 0.0 {
            self.vel = [0, 1].map(|i| self.vel[i] - n[i] * v);
        }
    }
    /// Turns a little towards the direction `to`, lengthwise or crosswise.
    fn align(&mut self, to: f64, by: f64) {
        let quarter = std::f64::consts::FRAC_PI_2;
        let off = self.angle - to;
        let off = off - (off / quarter).round() * quarter;
        self.angle -= off.clamp(-by, by);
        if off * self.spin > 0.0 {
            self.spin = 0.0;
        }
    }
    /// How far it has come, to tell who runs into whom.
    fn progress(&self) -> f64 {
        match self.chute {
            Some(k) => 1e5 + chute(k).local(self.at)[0],
            None => self.at[0],
        }
    }
}

#[derive(Clone)]
pub struct Line {
    /// Everything on the belts and in the chutes; the first is the farthest.
    pub parcels: Vec<Parcel>,
    pub cages: [Cage; 7],
    /// Distance that the feeding, metering and main belt and each bed of wheels
    /// have run, and their speeds.
    pub travel: [f64; 6],
    vel: [f64; 6],
    /// Angles of the wheels in degrees.
    pub wheels: [f64; 3],
    encoder: f64,
    /// Result of the scanner, and how long it still shows.
    read: (u16, f64),
    scanned: u64,
    wait: f64,
    next_id: u64,
    /// Parcels that slid into each chute, and those that belong elsewhere.
    pub landed: [u32; 7],
    pub wrong: u32,
    /// Taken off and put on by hand.
    pub taken: u32,
    pub added: u32,
    crash: Option<&'static str>,
    faults: u32,
}

/// Bits of `faults`, in the order of the table.
pub mod fault {
    pub const LABEL: u32 = 0;
    pub const SCANNER: u32 = 1;
    pub const NO_WORKER: u32 = 2;
    pub const EYE_BED: u32 = 3;
    pub const EYE_CHUTE: u32 = 4;
    pub const EYE_METER: u32 = 5;
    pub const ENCODER: u32 = 6;
    pub const STUCK: u32 = 7;
    pub const NO_PARCELS: u32 = 8;
}

/// Numbers that look random and are the same each time, from 0 to 1.
fn dice(id: u64, k: u64) -> f64 {
    let mut x = (id * 16 + k).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ x >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ x >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ x >> 31) % 10_000) as f64 / 10_000.0
}

fn approach(v: f64, to: f64, by: f64) -> f64 {
    v + (to - v).clamp(-by, by)
}

impl Line {
    pub fn new() -> Line {
        Line {
            parcels: Vec::new(),
            cages: Default::default(),
            travel: [0.0; 6],
            vel: [0.0; 6],
            wheels: [0.0; 3],
            encoder: 0.0,
            read: (0, 0.0),
            scanned: 0,
            wait: 1e3,
            next_id: 1,
            landed: [0; 7],
            wrong: 0,
            taken: 0,
            added: 0,
            crash: None,
            faults: 0,
        }
    }

    fn broken(&self, k: u32) -> bool {
        self.faults >> k & 1 != 0
    }

    /// Speed and grip of whatever carries a parcel at the point `p`.
    fn surface(&self, [x, y]: [f64; 2]) -> Option<([f64; 2], f64)> {
        if y.abs() <= HALF {
            if x > END {
                return (x < END + chute(LAST).end).then_some(([SLIDE, 0.0], ROLLER_GRIP));
            }
            if let Some(k) = BED.iter().position(|b| (*b..b + BED_LEN).contains(&x)) {
                let (s, c) = self.wheels[k].to_radians().sin_cos();
                let v = self.vel[3 + k];
                return Some(([c * v, s * v], GRIP));
            }
            let belt = if x < FEED {
                return None;
            } else if x < METER {
                0
            } else if x < MAIN {
                1
            } else {
                2
            };
            return Some(([self.vel[belt], 0.0], GRIP));
        }
        let side = (y < 0.0) as usize;
        (0..3).map(|k| chute(2 * k + side)).find_map(|c| {
            let [s, u] = c.local([x, y]);
            (u.abs() <= c.half && s < c.end).then(|| (c.way.map(|w| w * SLIDE), ROLLER_GRIP))
        })
    }

    /// Friction moves and turns parcel `i`.
    fn drag(&mut self, i: usize, dt: f64) {
        const ALONG: [f64; 5] = [-0.45, -0.225, 0.0, 0.225, 0.45];
        const ACROSS: [f64; 3] = [-0.42, 0.0, 0.42];
        let p = &self.parcels[i];
        let (mut n, mut force, mut torque) = (0.0, [0.0; 2], 0.0);
        for a in ALONG {
            for b in ACROSS {
                let q = p.point(a, b);
                let Some((v, grip)) = self.surface(q) else { continue };
                let r = [q[0] - p.at[0], q[1] - p.at[1]];
                let slip = [v[0] - p.vel[0] + p.spin * r[1], v[1] - p.vel[1] - p.spin * r[0]];
                let f = grip / slip[0].hypot(slip[1]).max(CREEP);
                n += 1.0;
                force = [force[0] + slip[0] * f, force[1] + slip[1] * f];
                torque += (r[0] * slip[1] - r[1] * slip[0]) * f;
            }
        }
        if n == 0.0 {
            self.crash = Some("Kiện rơi khỏi băng tải");
            return;
        }
        let p = &mut self.parcels[i];
        let [l, w, _] = p.size;
        p.vel = [0, 1].map(|k| (p.vel[k] + force[k] / n * dt).clamp(-5000.0, 5000.0));
        p.spin = (p.spin + torque / n / ((l * l + w * w) / 12.0) * dt).clamp(-20.0, 20.0);
        p.at = [0, 1].map(|k| p.at[k] + p.vel[k] * dt);
        p.angle += p.spin * dt;
    }

    /// Side frames, the edges of the chutes and their walls hold parcel `i`.
    fn guide(&mut self, i: usize) {
        let p = &mut self.parcels[i];
        if p.chute.is_none() {
            for k in 0..3 {
                for side in [1.0, -1.0] {
                    // The mouth begins with an edge along which a parcel slides.
                    if let Some([a, b]) = p.depth([BED[k] + MOUTH.0, side * HALF]) {
                        let (deep, out) = if a.0 < b.0 { a } else { b };
                        p.push(out, deep);
                    }
                    // It ends with one that a parcel must not hit with more than
                    // a corner.
                    let Some([a, b]) = p.depth([BED[k] + MOUTH.1, side * HALF]) else { continue };
                    let (near, other) = if a.0 < b.0 { (a, b) } else { (b, a) };
                    let speed = p.vel[0].hypot(p.vel[1]);
                    let head_on = -(p.vel[0] * near.1[0] + p.vel[1] * near.1[1]) > 0.5 * speed;
                    if head_on && speed > BUMP / 2.0 && other.0 > DENT {
                        self.crash = Some("Kiện đâm vào mép máng: bánh xe rẽ không đủ hoặc xoay khi kiện đang ở trên bàn");
                        return;
                    }
                    let (deep, out) = if head_on && other.0 <= DENT { other } else { near };
                    p.push(out, deep);
                }
            }
            let inside = |x: f64| BED.iter().any(|b| x > b + MOUTH.0 && x < b + MOUTH.1);
            let far = p.corners().into_iter().filter(|c| !inside(c[0])).map(|c| c[1]);
            let (lo, hi) = far.fold((0.0f64, 0.0f64), |(lo, hi), y| (lo.min(y), hi.max(y)));
            for (out, n) in [(hi - HALF, [0.0, -1.0]), (-HALF - lo, [0.0, 1.0])] {
                if out > 0.0 {
                    p.push(n, out);
                    p.align(0.0, out / p.size[0]);
                }
            }
            let [x, y] = p.at;
            let slid = if x > END {
                Some(LAST)
            } else if y.abs() > HALF {
                let k = 2 * BED.iter().rposition(|b| x > *b).unwrap_or(0);
                Some(k + (y < 0.0) as usize)
            } else {
                None
            };
            if let Some(k) = slid {
                p.chute = Some(k);
                self.landed[k] = self.landed[k].wrapping_add(1);
                self.wrong = self.wrong.wrapping_add((k != LAST && p.dest != k as u16 + 1) as u32);
            }
        }
        if let Some(k) = p.chute {
            let c = chute(k);
            let (lo, hi) = p.span(|q| c.local(q)[1]);
            for (out, n) in [(hi - c.half, c.across.map(|x| -x)), (-c.half - lo, c.across)] {
                if out > 0.0 {
                    p.push(n, out);
                    p.align(c.angle(), out / p.size[0]);
                }
            }
            let (_, end) = p.span(|q| c.local(q)[0]);
            if end > c.end {
                p.push(c.way.map(|x| -x), end - c.end);
                p.align(c.angle(), 0.01);
            }
        }
    }

    /// Parcels do not run through each other: the one behind is held.
    fn collide(&mut self, i: usize) {
        for j in 0..i {
            let (front, back) = self.parcels.split_at_mut(i);
            let (a, b) = (&front[j], &mut back[0]);
            let Some((deep, n)) = b.overlap(a) else { continue };
            let toward = |p: &Parcel| -(p.vel[0] * n[0] + p.vel[1] * n[1]);
            let fast = toward(b) - toward(a);
            // On the first two belts and down in a chute they may touch.
            let entering = b.chute.is_none_or(|k| chute(k).local(b.at)[0] < 180.0);
            if entering && b.at[0] > MAIN && fast > BUMP {
                self.crash = Some(if a.chute.is_some() { "Kiện đâm vào kiện đang kẹt ở cửa máng" } else { "Kiện sau đâm vào kiện đang kẹt trên băng" });
                return;
            }
            // The speed that it keeps is that of the one in front.
            let keep = [a.vel, b.vel];
            b.push(n, deep);
            if fast > 0.0 {
                let own = keep[1][0] * n[0] + keep[1][1] * n[1];
                let to = keep[0][0] * n[0] + keep[0][1] * n[1];
                b.vel = [0, 1].map(|k| keep[1][k] + (to - own) * n[k]);
            }
        }
    }

    fn feed(&mut self, dt: f64, r: &[f64]) {
        self.wait += dt;
        let longest = r[set::Longest].clamp(LENGTH.0, LENGTH.1);
        let id = self.next_id;
        let length = LENGTH.0 + dice(id, 0) * (longest - LENGTH.0);
        let gap = 10.0 + 60.0 * dice(id, 7);
        let end = self.parcels.iter().filter(|p| p.at[0] < METER + 600.0).map(|p| p.span(|q| q[0]).0).fold(f64::MAX, f64::min);
        // A new one drops onto the belt behind the last.
        if self.broken(fault::NO_PARCELS) || self.wait < r[set::Every] || end - gap - length < FEED {
            return;
        }
        self.wait = 0.0;
        self.next_id += 1;
        let at = [FEED + length / 2.0 + 10.0, 30.0 * (dice(id, 1) - 0.5)];
        self.parcels.push(Parcel { angle: 0.1 * (dice(id, 2) - 0.5), ..Line::parcel(id, at, length, r) });
    }

    fn parcel(id: u64, at: [f64; 2], length: f64, r: &[f64]) -> Parcel {
        let width = 150.0 + dice(id, 3) * (length.min(400.0) - 150.0);
        Parcel {
            id,
            at,
            angle: 0.0,
            vel: [0.0; 2],
            spin: 0.0,
            size: [length, width, 80.0 + 220.0 * dice(id, 4)],
            dest: 1 + (dice(id, 5) * 6.0) as u16,
            unreadable: dice(id, 6) * 100.0 < r[set::Unreadable],
            chute: None,
            stuck: false,
        }
    }

    fn scan(&mut self, dt: f64, on: bool) {
        self.read.1 -= dt;
        if !on || self.broken(fault::SCANNER) {
            return;
        }
        let Some(p) = self.parcels.iter().find(|p| p.chute.is_none() && p.id > self.scanned && p.at[0] >= SCAN && p.at[0] < SCAN + 60.0) else { return };
        self.scanned = p.id;
        self.read = (if p.unreadable || self.broken(fault::LABEL) { 0 } else { p.dest }, READ_TIME);
    }

    /// A worker takes the parcels at the ends of the chutes into the cages.
    fn unload(&mut self, dt: f64, r: &[f64]) {
        for (k, cage) in self.cages.iter_mut().enumerate() {
            if k == 0 && self.faults >> fault::NO_WORKER & 1 != 0 {
                continue;
            }
            if cage.swap > 0.0 {
                cage.swap -= dt;
                if cage.swap < SWAP_TIME / 2.0 {
                    cage.stacks.iter_mut().for_each(Vec::clear);
                }
                continue;
            }
            let there = |p: &Parcel| p.chute == Some(k) && p.vel[0].hypot(p.vel[1]) < 60.0 && p.span(|q| chute(k).local(q)[0]).1 > chute(k).end - 15.0;
            let Some(i) = self.parcels.iter().position(there) else {
                cage.wait = 0.0;
                continue;
            };
            cage.wait += dt;
            if cage.wait < r[set::Take] {
                continue;
            }
            cage.wait = 0.0;
            let p = self.parcels.remove(i);
            let high = |s: &Vec<Stacked>| s.last().map_or(0.0, |b| b.z + b.size[2]);
            let low = (high(&cage.stacks[1]) < high(&cage.stacks[0])) as usize;
            let z = high(&cage.stacks[low]);
            cage.stacks[low].push(Stacked { size: p.size, z, dest: if k == LAST { 0 } else { p.dest } });
            if cage.stacks.iter().all(|s| high(s) > CAGE_HIGH - 250.0) {
                cage.swap = SWAP_TIME;
            }
        }
    }
}

impl Machine for Line {
    fn copy(&self) -> Box<dyn Machine> {
        Box::new(self.clone())
    }

    fn step(&mut self, dt: f64, out: Bits, axes: [f64; 3], r: &[f64]) {
        let main = r[set::BeltVel];
        let on = |o: Out| out.output(o);
        let speeds = [(Out::FeedBelt, FEED_RATE), (Out::MeterBelt, METER_RATE), (Out::MainBelt, 1.0), (Out::Wheels1, 1.0), (Out::Wheels2, 1.0), (Out::Wheels3, 1.0)];
        for (i, (o, rate)) in speeds.into_iter().enumerate() {
            self.vel[i] = approach(self.vel[i], if on(o) { main * rate } else { 0.0 }, RAMP * dt);
            self.travel[i] += self.vel[i] * dt;
        }
        for (w, a) in self.wheels.iter_mut().zip(axes) {
            if a.is_finite() {
                *w = a.clamp(-90.0, 90.0);
            }
        }
        if !self.broken(fault::ENCODER) {
            self.encoder += self.vel[2] * dt;
        }
        self.feed(dt, r);
        self.parcels.sort_by(|a, b| b.progress().total_cmp(&a.progress()));
        let stuck = self.broken(fault::STUCK);
        if !stuck {
            self.parcels.iter_mut().for_each(|p| p.stuck = false);
        } else if self.parcels.iter().all(|p| !p.stuck)
            && let Some(p) = self.parcels.iter_mut().find(|p| p.chute.is_none() && (STUCK_AT..STUCK_AT + 40.0).contains(&p.span(|q| q[0]).1))
        {
            p.stuck = true;
        }
        for i in 0..self.parcels.len() {
            if self.parcels[i].stuck {
                (self.parcels[i].vel, self.parcels[i].spin) = ([0.0; 2], 0.0);
                continue;
            }
            self.drag(i, dt);
            if self.crash.is_none() {
                self.guide(i);
            }
            if self.crash.is_none() {
                self.collide(i);
            }
            if self.crash.is_some() {
                return;
            }
        }
        self.scan(dt, on(Out::Scan));
        self.unload(dt, r);
    }

    fn sensors(&self) -> Bits {
        let mut b = Bits::default();
        let line = |x: f64| self.parcels.iter().any(|p| p.chute.is_none_or(|k| k == LAST) && (p.at[0] - x).abs() < 400.0 && {
            let (lo, hi) = p.span(|q| q[0]);
            lo < x && x < hi
        });
        let slide = |k: usize, s: f64| self.parcels.iter().any(|p| p.chute == Some(k) && {
            let (lo, hi) = p.span(|q| chute(k).local(q)[0]);
            lo < s && s < hi
        });
        let mut set = |i: In, on: bool| b.set(i as u8, on);
        set(In::EyeMeter, line(EYE_METER) && !self.broken(fault::EYE_METER));
        set(In::EyeScan, line(EYE_SCAN));
        set(In::Pulse, (self.encoder / PULSE) as u64 % 2 != 0);
        let shown = self.read.1 > 0.0;
        set(In::ReadDone, shown && self.read.0 != 0);
        set(In::NoRead, shown && self.read.0 == 0);
        for (i, bit) in [(In::Address1, 1), (In::Address2, 2), (In::Address4, 4)] {
            set(i, shown && self.read.0 & bit != 0);
        }
        for (k, i) in [In::EyeBed1, In::EyeBed2, In::EyeBed3].into_iter().enumerate() {
            set(i, line(EYE_BED[k]) && !(k == 1 && self.broken(fault::EYE_BED)));
        }
        for k in 0..6 {
            b.set(In::InLeft1 as u8 + k, slide(k as usize, EYE_ARRIVE) && !(k == 0 && self.broken(fault::EYE_CHUTE)));
        }
        for k in 0..7 {
            b.set(In::FullLeft1 as u8 + k, slide(k as usize, chute(k as usize).full));
        }
        b.set(In::EyeEnd as u8, line(EYE_END));
        b
    }

    fn crash(&self) -> Option<&'static str> {
        self.crash
    }

    /// The cages stay: they hold what is already done.
    fn clear(&mut self) {
        let old = std::mem::replace(self, Line::new());
        self.cages = old.cages;
        self.cages.iter_mut().for_each(|c| c.wait = 0.0);
        (self.travel, self.wheels, self.encoder) = (old.travel, old.wheels, old.encoder);
        (self.scanned, self.next_id) = (old.scanned, old.next_id);
        (self.landed, self.wrong, self.taken, self.added, self.faults) = (old.landed, old.wrong, old.taken, old.added, old.faults);
    }

    fn faults(&mut self) -> &mut u32 {
        &mut self.faults
    }

    fn act(&mut self, action: usize) {
        if self.crash.is_some() {
            return;
        }
        let on_belt = |x: f64| x > EYE_SCAN && !BED.iter().any(|b| (b - 600.0..b + MOUTH.1).contains(&x)) && x < EYE_END;
        if action == 0 {
            // Someone lifts off the parcel nearest to the first bed.
            let near = |p: &Parcel| (p.at[0] - BED[0]).abs();
            let list = self.parcels.iter().enumerate().filter(|(_, p)| p.chute.is_none() && on_belt(p.at[0]));
            if let Some((i, _)) = list.min_by(|a, b| near(a.1).total_cmp(&near(b.1))) {
                self.parcels.remove(i);
                self.taken = self.taken.wrapping_add(1);
            }
            return;
        }
        // Someone puts a small one behind the scanner, in the middle of the
        // largest free space.
        let room = |x: f64| self.parcels.iter().filter(|p| p.chute.is_none()).map(|p| (p.at[0] - x).abs() - p.size[0] / 2.0).fold(3000.0, f64::min);
        let places = (0..12).map(|k| SCAN + 400.0 + 100.0 * k as f64);
        let Some(x) = places.max_by(|a, b| room(*a).total_cmp(&room(*b))).filter(|x| room(*x) > 160.0) else { return };
        let mut p = Line::parcel(self.next_id, [x, 0.0], 220.0, &[0.0; 32]);
        p.vel = [self.vel[2], 0.0];
        self.next_id += 1;
        self.added = self.added.wrapping_add(1);
        self.parcels.push(p);
    }

    fn made(&self) -> u32 {
        self.landed.iter().fold(0, |a, b| a.wrapping_add(*b))
    }
    fn draw(&self, c: &mut Scene, s: &Shown) {
        scene::draw(self, c, s);
    }
    fn names(&self, s: &Shown) -> Vec<(Point, &'static str)> {
        scene::names(s)
    }
}

#[cfg(test)]
impl Line {
    /// Belts and wheels at full speed under one parcel of the given size.
    pub fn with_parcel(at: [f64; 2], size: [f64; 3], vel: f64) -> Line {
        let mut m = Line { vel: [0.0, 0.0, vel, vel, vel, vel], faults: 1 << fault::NO_PARCELS, ..Line::new() };
        m.put(at, size, vel);
        m
    }
    /// Whether parcel `i` touches the first and the second edge of the first mouths.
    pub fn at_edge(&self, i: usize) -> [bool; 2] {
        [MOUTH.0, MOUTH.1].map(|x| [HALF, -HALF].iter().any(|y| self.parcels[i].depth([BED[0] + x, *y]).is_some()))
    }
    pub fn put(&mut self, at: [f64; 2], size: [f64; 3], vel: f64) {
        self.next_id += 1;
        self.parcels.push(Parcel { size, vel: [vel, 0.0], ..Line::parcel(self.next_id, at, size[0], &[0.0; 32]) });
    }
}
