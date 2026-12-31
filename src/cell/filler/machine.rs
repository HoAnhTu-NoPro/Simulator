//! Bottles, gates, tank, pump, nozzles, caps, scale and the sensors.
//!
//! Heights of the nozzles and of the head count from the top of the belt.

use super::*;
use std::f64::consts::PI;

/// Top of both belts above the floor.
pub const BELT_Z: f64 = 900.0;
/// Radius of a bottle, of the outside of its neck, and of the liquid in both.
pub const BODY: f64 = 38.0;
pub const NECK: f64 = 15.0;
const INSIDE: [f64; 2] = [36.0, 13.0];
/// The shoulder begins and ends this far below the mouth.
pub const SHOULDER: [f64; 2] = [60.0, 25.0];
/// Thickness of the bottom.
pub const FLOOR: f64 = 3.0;

/// The bottles come and go here.
pub const X_START: f64 = -1250.0;
pub const X_END: f64 = 1650.0;
/// The first belt ends and the second begins.
pub const SPLIT: f64 = 20.0;
/// Middles of the bottles under the nozzles, under the head and on the scale.
pub const NOZZLES: [f64; 4] = [-38.0, -114.0, -190.0, -266.0];
pub const X_CAP: f64 = 760.0;
pub const X_CHECK: f64 = 1030.0;
/// Fingers that stop the bottles, from the infeed to the scale.
pub const GATES: [f64; 5] = [-304.0, 0.0, X_CAP - BODY, X_CAP + BODY, X_CHECK + BODY];
const GATE_OUTS: [Out; 5] = [Out::GateIn, Out::GateOut, Out::CapIn, Out::CapOut, Out::CheckOut];
/// A bottle takes its cap when it passes here.
pub const X_CHUTE: f64 = X_CAP - BODY;
/// Eyes at the infeed, and for the tail of the queue before the head.
pub const EYE_IN: f64 = -342.0;
pub const EYE_QUEUE: f64 = 370.0;
/// The eyes look past the nozzles at the rim of the necks.
pub const EYE_ASIDE: f64 = 10.0;

/// Height of the tip of the nozzles and of the pad of the head at position 0.
pub const TIP: f64 = 290.0;
pub const PAD: f64 = 330.0;
const NOZZLE: f64 = 8.0;
/// The skirt of the head hangs below its pad; its radius.
pub const SKIRT: (f64, f64) = (15.0, 22.0);
/// Top of a tight cap above the mouth, and how much higher a loose one is.
pub const CAP_TOP: f64 = 3.0;
pub const LOOSE: f64 = 5.0;
/// The head sits on a spring that gives this much.
const SPRING: f64 = 10.0;

/// Room in one cylinder per mm of the piston, in ml, and how the four differ.
pub const PISTON: f64 = PI * 30.0 * 30.0 / 1000.0;
const DIFFER: [f64; 4] = [0.002, -0.003, 0.004, -0.001];

/// The tank in ml: at first, both sensors, below which the pump sucks air, and full.
const TANK_START: f64 = 12_000.0;
const TANK_MARKS: [f64; 2] = [5_000.0, 16_000.0];
const TANK_DRY: f64 = 300.0;
pub const TANK_FULL: f64 = 20_000.0;
/// ml per second through the supply.
const SUPPLY: f64 = 1_000.0;

/// Full strokes per second.
const GATE_RATE: f64 = 1.0 / 0.12;
const CLAMP_RATE: f64 = 1.0 / 0.2;
const PUSHER_RATE: f64 = 1.0 / 0.3;
const VALVE_RATE: f64 = 1.0 / 0.15;
/// A finger further out than this stops bottles, and a bottle in its way holds it there.
const HOLDS: f64 = 0.7;
/// A finger slips in between two round bodies that touch.
const WEDGE: f64 = 8.0;
/// Belts speed up and slow down, in mm/s².
const BELT_ACC: f64 = 1500.0;
const VALVE_FLOWS: f64 = 0.2;

pub const PUSH_WAY: f64 = 330.0;
/// A bottle this far from the middle of the belt slides on by itself, with this speed,
/// and falls into the bin.
const OVER_EDGE: f64 = 75.0;
const SLIDE: f64 = 500.0;
const IN_BIN: f64 = 190.0;
/// Caps in a full chute, time between two caps from the hopper, and until the next
/// one has slid to the mouth.
pub const CHUTE: u32 = 8;
const CAP_EVERY: f64 = 0.5;
const CAP_SLIDE: f64 = 0.25;
/// Time to tighten a cap, and until the scale has settled.
const TIGHTEN: f64 = 0.4;
const WEIGH: f64 = 0.25;
/// Pressures in bar: the switch, and where the hose bursts.
const SWITCH: f64 = 5.0;
const BURST: f64 = 10.0;
/// ml that the drip tray takes before it runs over, and what it drains per second.
const TRAY: f64 = 120.0;
const DRAIN: f64 = 5.0;

const NO_BOTTLES: u32 = 0;
pub const CLOGGED: u32 = 1;
const NO_CAPS: u32 = 2;
const SLIPS: u32 = 3;
const NO_WATER: u32 = 4;
const NO_AIR: u32 = 5;
const BLIND_NOZZLE: u32 = 6;
const BLIND_CHECK: u32 = 7;
const CLOGGED_NOZZLE: usize = 2;

#[derive(Clone, Debug)]
pub struct Bottle {
    pub x: f64,
    /// Not 0 only while the pusher moves it.
    pub y: f64,
    pub high: f64,
    /// Liquid and foam in ml.
    pub fill: f64,
    pub foam: f64,
    pub cap: bool,
    /// 1 is tight.
    pub tight: f64,
    /// The thread of the cap is broken.
    pub bad_cap: bool,
    pub lying: bool,
}

impl Bottle {
    pub fn half(&self) -> f64 {
        if self.lying { self.high / 2.0 } else { BODY }
    }
    /// Level of the liquid, and of the foam on it.
    pub fn levels(&self) -> [f64; 2] {
        [level(self.high, self.fill), level(self.high, self.fill + self.foam)]
    }
    fn good(&self, r: &[f64]) -> bool {
        self.weight_ok(r) && self.cap && self.tight >= 1.0
    }
    fn weight_ok(&self, r: &[f64]) -> bool {
        (self.fill - r[set::Volume]).abs() <= r[set::Volume] * r[set::Tol] / 100.0
    }
}

/// Outer radius of a standing bottle at the height `z`; 0 above its mouth.
pub fn radius(high: f64, z: f64) -> f64 {
    let (a, b) = (high - SHOULDER[0], high - SHOULDER[1]);
    match () {
        _ if z > high => 0.0,
        _ if z > b => NECK,
        _ if z > a => BODY + (NECK - BODY) * (z - a) / (b - a),
        _ => BODY,
    }
}

/// Height of a standing bottle `d` away from its middle, and nothing beside it.
fn outline(high: f64, d: f64) -> f64 {
    match () {
        _ if d < NECK => high,
        _ if d < BODY => high - SHOULDER[1] - (d - NECK) / (BODY - NECK) * (SHOULDER[0] - SHOULDER[1]),
        _ => f64::NEG_INFINITY,
    }
}

/// ml in a bottle that is filled up to the height `z`.
pub fn volume(high: f64, z: f64) -> f64 {
    let z = z.clamp(FLOOR, high);
    let [r, n] = INSIDE;
    let (a, b) = (high - SHOULDER[0], high - SHOULDER[1]);
    let mut v = PI * r * r * (z.min(a) - FLOOR);
    if z > a {
        let up = z.min(b) - a;
        let top = r + (n - r) * up / (b - a);
        v += PI / 3.0 * up * (r * r + r * top + top * top);
    }
    if z > b {
        v += PI * n * n * (z - b);
    }
    v / 1000.0
}

pub fn level(high: f64, ml: f64) -> f64 {
    let (mut lo, mut hi) = (FLOOR, high);
    for _ in 0..24 {
        let z = (lo + hi) / 2.0;
        if volume(high, z) < ml { lo = z } else { hi = z }
    }
    lo
}

/// Radius of the liquid at the height `z`.
pub fn inside(high: f64, z: f64) -> f64 {
    let (a, b) = (high - SHOULDER[0], high - SHOULDER[1]);
    INSIDE[0] + (INSIDE[1] - INSIDE[0]) * ((z - a) / (b - a)).clamp(0.0, 1.0)
}

/// Fields are read by the scene and the tests.
#[derive(Clone)]
pub struct Line {
    /// On the belts, the foremost first.
    pub bottles: Vec<Bottle>,
    /// The last ones that fell into the bin, and how many it were.
    pub bin: Vec<Bottle>,
    pub binned: u32,
    /// Good and bad bottles that left at the end of the line.
    pub good: u32,
    pub escaped: u32,
    /// 1 is out, so that no bottle passes.
    pub gates: [f64; 5],
    pub clamp: f64,
    pub pusher: f64,
    /// Suction, outlet and supply; 1 is open.
    pub valves: [f64; 3],
    /// Speeds and ways of the belts.
    belts: [f64; 2],
    pub travel: [f64; 2],
    pub tank: f64,
    /// Liquid in each cylinder in ml. The rest of its room is air.
    pub cylinders: [f64; 4],
    /// Flow out of each nozzle in ml/s, for the picture.
    pub flow: [f64; 4],
    pressure: f64,
    vacuum: f64,
    /// ml beside the bottles: without a bottle, over the brim, and out of foam.
    spilled: [f64; 3],
    pub chute: u32,
    chute_t: f64,
    mouth_t: f64,
    pub turned: f64,
    torque: bool,
    rest_t: f64,
    weight_ok: bool,
    feed_t: f64,
    next_id: u64,
    /// The next bottle comes lying.
    knock: bool,
    eye_z: f64,
    axes: Option<[f64; 3]>,
    crash: Option<&'static str>,
    faults: u32,
}

/// Something happens in `rate` percent of all cases: a sequence that looks random and
/// is the same each time.
fn chance(id: u64, rate: f64) -> bool {
    let mut x = id.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ x >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ x >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ x >> 31) % 1000) as f64 / 10.0 < rate
}

impl Line {
    pub fn new() -> Line {
        Line {
            bottles: Vec::new(),
            bin: Vec::new(),
            binned: 0,
            good: 0,
            escaped: 0,
            gates: [1.0; 5],
            clamp: 0.0,
            pusher: 0.0,
            valves: [0.0; 3],
            belts: [0.0; 2],
            travel: [0.0; 2],
            tank: TANK_START,
            cylinders: [0.0; 4],
            flow: [0.0; 4],
            pressure: 0.0,
            vacuum: 0.0,
            spilled: [0.0; 3],
            chute: CHUTE,
            chute_t: 0.0,
            mouth_t: 1.0,
            turned: 0.0,
            torque: false,
            rest_t: 0.0,
            weight_ok: false,
            feed_t: 1e3,
            next_id: 1,
            knock: false,
            eye_z: 175.0,
            axes: None,
            crash: None,
            faults: 0,
        }
    }

    pub fn fault(&self, k: u32) -> bool {
        self.faults >> k & 1 != 0
    }

    pub fn puddle(&self) -> f64 {
        self.spilled.iter().sum()
    }

    fn fail(&mut self, why: &'static str) {
        self.crash.get_or_insert(why);
    }

    fn move_cylinders(&mut self, dt: f64, on: &dyn Fn(Out) -> bool) {
        let toward = |x: &mut f64, out: bool, rate: f64| *x = (*x + if out { rate * dt } else { -rate * dt }).clamp(0.0, 1.0);
        for ((c, o), x) in self.gates.iter_mut().zip(GATE_OUTS).zip(GATES) {
            toward(c, !on(o), GATE_RATE);
            // A body in the way: the finger rests on it and slips in behind it.
            if self.bottles.iter().any(|b| b.y > -BODY && (b.x - x).abs() < b.half() - WEDGE) {
                *c = c.min(HOLDS);
            }
        }
        toward(&mut self.clamp, on(Out::Clamp), CLAMP_RATE);
        toward(&mut self.pusher, on(Out::Pusher), PUSHER_RATE);
        for (v, o) in self.valves.iter_mut().zip([Out::Suction, Out::Outlet]) {
            toward(v, on(o), VALVE_RATE);
        }
    }

    fn move_bottles(&mut self, dt: f64, run: [bool; 2], r: &[f64]) {
        for (i, vel) in [r[set::BeltVel], r[set::LineVel]].into_iter().enumerate() {
            let to = if run[i] { vel } else { 0.0 };
            self.belts[i] += (to - self.belts[i]).clamp(-BELT_ACC * dt, BELT_ACC * dt);
            self.travel[i] += self.belts[i] * dt;
        }
        self.mouth_t += dt;
        let held = self.clamp > 0.5;
        let mut end = f64::INFINITY;
        for b in &mut self.bottles {
            let half = b.half();
            if b.y < 0.0 {
                // On its way across the belt; soon the next one has room.
                if b.y > -2.0 * BODY {
                    end = b.x - half;
                }
                continue;
            }
            let mut to = b.x + self.belts[(b.x > SPLIT) as usize] * dt;
            for (x, c) in GATES.into_iter().zip(self.gates) {
                if c > HOLDS && b.x <= x - half + WEDGE {
                    to = to.min(x - half);
                }
            }
            if held && !b.lying && (b.x - X_CAP).abs() <= 12.0 {
                to = X_CAP;
            }
            to = to.min(end - half);
            if !b.lying && !b.cap && b.x < X_CHUTE && to >= X_CHUTE && self.chute > 0 && self.mouth_t >= CAP_SLIDE {
                (b.cap, b.tight) = (true, 0.0);
                self.next_id += 1;
                b.bad_cap = chance(self.next_id, r[set::BadCaps]);
                self.chute -= 1;
                self.mouth_t = 0.0;
            }
            b.x = to;
            end = to - half;
        }
        while self.bottles.first().is_some_and(|b| b.x > X_END) {
            let b = self.bottles.remove(0);
            let count = if b.good(r) { &mut self.good } else { &mut self.escaped };
            *count = count.wrapping_add(1);
        }
        self.feed_t += dt;
        let half = if self.knock { r[set::BottleH] / 2.0 } else { BODY };
        if self.feed_t >= r[set::Every] && !self.fault(NO_BOTTLES) && self.bottles.last().is_none_or(|b| b.x - b.half() > X_START + half) {
            let lying = std::mem::take(&mut self.knock);
            self.bottles.push(Bottle { x: X_START, y: 0.0, high: r[set::BottleH], fill: 0.0, foam: 0.0, cap: false, tight: 0.0, bad_cap: false, lying });
            self.feed_t = 0.0;
        }
        self.chute_t += dt;
        if self.chute < CHUTE && self.chute_t >= CAP_EVERY && !self.fault(NO_CAPS) {
            self.chute += 1;
            self.chute_t = 0.0;
        }
    }

    fn push_and_weigh(&mut self, dt: f64, r: &[f64]) {
        let at = (BODY - 31.0 - PUSH_WAY * self.pusher).min(0.0);
        let mut why = None;
        for b in &mut self.bottles {
            let d = (b.x - X_CHECK).abs();
            if at < 0.0 && b.y == 0.0 && d > 10.0 && d < b.half() + 20.0 {
                why = Some("Tay gạt quệt đổ chai bên cạnh");
            } else if d <= 10.0 || b.y < 0.0 {
                b.y = b.y.min(at);
            }
            if b.y < -OVER_EDGE {
                b.y -= SLIDE * dt;
            } else if b.y < 0.0 && self.pusher <= 0.0 {
                // The guide straightens it only if it stands on the belt.
                if b.y < -30.0 {
                    why = Some("Tay gạt rút về quá sớm, chai lỗi đổ ngang băng");
                }
                b.y = 0.0;
            }
        }
        if let Some(why) = why {
            self.fail(why);
        }
        if let Some(i) = self.bottles.iter().position(|b| b.y < -IN_BIN) {
            let b = self.bottles.remove(i);
            self.bin.push(b);
            if self.bin.len() > 8 {
                self.bin.remove(0);
            }
            self.binned = self.binned.wrapping_add(1);
        }
        let on_scale = self.bottles.iter().find(|b| (b.x - X_CHECK).abs() < 1.0 && b.y == 0.0 && !b.lying);
        self.rest_t = if on_scale.is_some() { self.rest_t + dt } else { 0.0 };
        self.weight_ok = self.rest_t >= WEIGH && on_scale.is_some_and(|b| b.weight_ok(r));
    }

    fn pump(&mut self, dt: f64, was: f64, now: f64, tip: f64) {
        if self.valves[2] > 0.5 && !self.fault(NO_WATER) {
            self.tank += SUPPLY * dt;
        }
        self.flow = [0.0; 4];
        let [to_tank, to_nozzle] = [self.valves[0] > VALVE_FLOWS, self.valves[1] > VALVE_FLOWS];
        let (mut dead, mut high) = (0.0, false);
        for k in 0..4 {
            let area = PISTON * (1.0 + DIFFER[k]);
            let (room, move_ml) = (was.max(0.0) * area, (was - now) * area);
            if move_ml > 0.0 {
                // Air in the cylinder comes out with the liquid.
                let wet = if room > 0.0 { (self.cylinders[k] / room).min(1.0) } else { 0.0 };
                let ml = (move_ml * wet).min(self.cylinders[k]);
                match () {
                    _ if to_tank => self.tank += ml,
                    _ if to_nozzle => {
                        let blocked = k == CLOGGED_NOZZLE && self.fault(CLOGGED);
                        // The relief valve of that nozzle leads the rest back.
                        let out = if blocked { ml * 0.25 } else { ml };
                        self.tank += ml - out;
                        high |= blocked && move_ml > 2.0 * dt;
                        self.flow[k] = out / dt.max(1e-6);
                        self.pour(k, out, self.flow[k], tip);
                    }
                    _ => {
                        dead += move_ml / 4.0;
                        continue;
                    }
                }
                self.cylinders[k] -= ml;
            } else if to_tank {
                let ml = (-move_ml).min((self.tank - TANK_DRY).max(0.0));
                self.tank -= ml;
                self.cylinders[k] += ml;
            } else if !to_nozzle {
                self.vacuum -= move_ml / 4.0;
            }
        }
        if to_tank || to_nozzle {
            let to = if high { 6.5 } else { self.flow[0] / 200.0 };
            self.pressure += (to - self.pressure) * (dt / 0.05).min(1.0);
            self.vacuum = 0.0;
        }
        self.pressure += dead * 0.5;
        if self.pressure > BURST {
            self.fail("Bơm đẩy khi các van đều đóng, áp suất làm bục ống");
        }
        if self.vacuum > 20.0 {
            self.fail("Bơm hút khi các van đều đóng, chân không làm hỏng gioăng pít tông");
        }
        if self.tank > TANK_FULL {
            self.fail("Nước tràn thùng chứa vì van cấp không đóng");
        }
        for s in &mut self.spilled {
            *s = (*s - DRAIN * dt).max(0.0);
        }
        for b in &mut self.bottles {
            b.foam *= 1.0 - (dt / 4.0).min(1.0);
        }
    }

    /// `ml` come out of nozzle `k`.
    fn pour(&mut self, k: usize, ml: f64, flow: f64, tip: f64) {
        let under = |b: &&mut Bottle| !b.lying && (b.x - NOZZLES[k]).abs() <= INSIDE[1] - NOZZLE && tip < b.high + 80.0;
        let Some(b) = self.bottles.iter_mut().find(under) else {
            self.spilled[0] += ml;
            if self.spilled[0] > TRAY {
                self.fail("Nước rót ra ngoài vì không có chai dưới vòi");
            }
            return;
        };
        // Falling into the bottle makes foam; close above the liquid does not.
        let drop = tip - level(b.high, b.fill) - 25.0;
        if drop > 0.0 {
            b.foam += ml * (drop / 100.0).min(0.5) * (flow / 200.0).min(2.0);
        }
        b.fill += ml;
        let room = volume(b.high, b.high);
        let over = b.fill + b.foam - room;
        if over > 0.0 {
            // Foam goes over first and takes a little liquid along.
            let foam = over.min(b.foam);
            b.foam -= foam;
            b.fill -= foam * 0.15;
            let wet = (b.fill + b.foam - room).max(0.0);
            b.fill -= wet;
            self.spilled[1] += wet;
            self.spilled[2] = (self.spilled[2] + foam * 0.15).min(TRAY);
        }
        if self.spilled[1] > TRAY {
            self.fail("Nước tràn miệng chai xuống băng tải");
        }
    }

    fn check_nozzles(&mut self, tip: f64) {
        let moving = self.belts[0] > 20.0;
        let mut why = None;
        for b in &self.bottles {
            for x in NOZZLES {
                let d = (b.x - x).abs();
                if b.lying {
                    if d < b.half() + NOZZLE && tip < 2.0 * BODY {
                        why = Some("Vòi rót đâm vào chai đổ");
                    }
                } else if d <= INSIDE[1] - NOZZLE {
                    if tip < FLOOR {
                        why = Some("Vòi rót đâm vào đáy chai");
                    } else if tip < b.high && moving {
                        why = Some("Băng rót chạy khi vòi còn trong cổ chai");
                    }
                } else if tip < outline(b.high, (d - NOZZLE).max(0.0)) {
                    why = Some("Vòi rót đâm vào miệng chai vì chai không đứng đúng dưới vòi");
                }
            }
        }
        if tip < 0.0 {
            why = why.or(Some("Vòi rót đâm vào băng tải"));
        }
        if let Some(why) = why {
            self.fail(why);
        }
    }

    fn tighten(&mut self, dt: f64, pad: f64, spin: bool) {
        self.torque = false;
        if spin {
            self.turned += 12.0 * dt;
        }
        let (held, slips) = (self.clamp > 0.5, self.fault(SLIPS));
        let low = pad - SKIRT.0;
        let mut why = None;
        for b in &mut self.bottles {
            let d = (b.x - X_CAP).abs();
            if held && d > 12.0 && d < b.half() + 17.0 || held && b.lying && d < b.half() {
                why = Some("Kẹp chai đóng khi chai chưa đứng đúng chỗ, làm đổ chai");
            }
            if b.lying {
                if d < b.half() + SKIRT.1 && low < 2.0 * BODY {
                    why = Some("Đầu siết đâm vào chai đổ");
                }
            } else if d > 6.0 {
                if low < outline(b.high, (d - SKIRT.1).max(0.0)) {
                    why = Some("Đầu siết quệt vào chai không đứng đúng chỗ");
                }
            } else {
                let top = b.high + if b.cap { CAP_TOP } else { 0.0 };
                if pad < top - SPRING {
                    why = Some("Đầu siết đè bẹp cổ chai");
                }
                if spin && held && b.cap && pad <= top + 4.0 {
                    if !slips && !b.bad_cap {
                        b.tight = (b.tight + dt / TIGHTEN).min(1.0);
                    }
                    self.torque = b.tight >= 1.0;
                }
            }
        }
        if let Some(why) = why {
            self.fail(why);
        }
    }

    /// An eye at the height of the necks.
    fn neck(&self, x: f64) -> bool {
        self.bottles.iter().any(|b| !b.lying && b.y > -NECK && (b.x - x).abs() < radius(b.high, self.eye_z))
    }
    /// An eye just above the belt. Its beam is wider than the seam between two bodies.
    fn body(&self, x: f64) -> bool {
        self.bottles.iter().any(|b| b.y > -BODY && (b.x - x).abs() < b.half() + 1.0)
    }
}

impl Machine for Line {
    fn copy(&self) -> Box<dyn Machine> {
        Box::new(self.clone())
    }

    fn step(&mut self, dt: f64, out: Bits, axes: [f64; 3], r: &[f64]) {
        let axes = axes.map(|a| if a.is_finite() { a.clamp(-100.0, 1000.0) } else { 0.0 });
        let was = self.axes.replace(axes).unwrap_or(axes);
        let on = |o: Out| out.output(o);
        self.eye_z = r[set::BottleH] - 20.0;
        if !self.fault(NO_AIR) {
            self.move_cylinders(dt, &on);
        }
        // The supply has a magnet valve, which needs no air.
        self.valves[2] = (self.valves[2] + if on(Out::TankFill) { VALVE_RATE * dt } else { -VALVE_RATE * dt }).clamp(0.0, 1.0);
        self.move_bottles(dt, [on(Out::FillBelt), on(Out::LineBelt)], r);
        self.push_and_weigh(dt, r);
        let tip = TIP - axes[1];
        self.pump(dt, was[0], axes[0], tip);
        self.check_nozzles(tip);
        self.tighten(dt, PAD - axes[2], on(Out::Spin));
    }

    fn sensors(&self) -> Bits {
        let mut b = Bits::default();
        let nozzle = |k: usize| self.neck(NOZZLES[k] - EYE_ASIDE);
        let shut = |k: usize| self.gates[k] >= 1.0;
        let check = self.neck(X_CHECK);
        for (i, on) in [
            (In::InLow, self.body(EYE_IN)),
            (In::InNeck, self.neck(EYE_IN)),
            (In::Neck1, nozzle(0) && !self.fault(BLIND_NOZZLE)),
            (In::Neck2, nozzle(1)),
            (In::Neck3, nozzle(2)),
            (In::Neck4, nozzle(3)),
            (In::GateInShut, shut(0)),
            (In::GateOutShut, shut(1)),
            (In::SuctionOpen, self.valves[0] >= 1.0),
            (In::SuctionShut, self.valves[0] <= 0.0),
            (In::OutletOpen, self.valves[1] >= 1.0),
            (In::OutletShut, self.valves[1] <= 0.0),
            (In::TankLow, self.tank >= TANK_MARKS[0]),
            (In::TankHigh, self.tank >= TANK_MARKS[1]),
            (In::PressureHigh, self.pressure > SWITCH),
            (In::Queue, self.body(EYE_QUEUE)),
            (In::CapReady, self.chute > 0 && self.mouth_t >= CAP_SLIDE),
            (In::CapBottle, self.neck(X_CAP)),
            (In::CapInShut, shut(2)),
            (In::CapOutShut, shut(3)),
            (In::ClampShut, self.clamp >= 1.0),
            (In::TorqueOk, self.torque),
            (In::CheckBottle, check && !self.fault(BLIND_CHECK)),
            (In::WeightOk, self.weight_ok),
            (In::CapOk, self.bottles.iter().any(|b| (b.x - X_CHECK).abs() < NECK && b.cap && b.tight >= 1.0)),
            (In::PusherBack, self.pusher <= 0.0),
            (In::PusherOut, self.pusher >= 1.0),
        ] {
            b.set(i as u8, on);
        }
        b
    }

    fn crash(&self) -> Option<&'static str> {
        self.crash
    }

    fn clear(&mut self) {
        let mut new = Line { faults: self.faults, axes: self.axes, travel: self.travel, binned: self.binned, good: self.good, escaped: self.escaped, next_id: self.next_id, ..Line::new() };
        // The pistons stand where they stood; what is behind them is liquid again.
        let pump = self.axes.map_or(0.0, |a| a[0].max(0.0));
        new.cylinders = DIFFER.map(|d| pump * PISTON * (1.0 + d));
        *self = new;
    }

    fn faults(&mut self) -> &mut u32 {
        &mut self.faults
    }

    fn act(&mut self, action: usize) {
        match action {
            0 => self.knock = true,
            1 => self.bottles.retain(|b| !b.lying),
            _ => self.bottles.retain(|b| b.lying || (b.x - NOZZLES[1]).abs() > BODY),
        }
    }

    fn made(&self) -> u32 {
        self.good
    }
    fn draw(&self, c: &mut Scene, s: &Shown) {
        scene::draw(self, c, s);
    }
    fn names(&self, s: &Shown) -> Vec<(Point, &'static str)> {
        scene::names(s)
    }
}
