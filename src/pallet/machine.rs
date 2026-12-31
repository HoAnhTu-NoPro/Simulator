//! The machine itself: bags, pallets, belts, cylinders and sensors.

use super::*;

/// Full strokes per second: clamp, pusher, side plates, press plate, split plate.
const CYLINDER_RATE: [f64; 5] = [1.0 / 0.3, 1.0 / 0.4, 1.0 / 0.4, 1.0 / 0.5, 1.0 / 0.6];
const PALLET_VEL: f64 = 300.0;
/// The turn belt among the belts of `travel`.
const TURN_RUN: usize = 2;
/// Middle of a pallet at the end of the outfeed.
const OUTFEED_END: f64 = OUTFEED.1 - LAYER_X / 2.0;
/// The eye that sees the leading edge of the waiting pallet.
const EYE_WAIT: f64 = WAIT_X + LAYER_X / 2.0;
const FORKLIFT_TIME: f64 = 6.0;
const GRAVITY: f64 = 9810.0;
/// Thickness of the pusher behind its face.
const PUSHER_DEPTH: f64 = 80.0;
/// A closed clamp holds a bag, and an opened plate lets the layer fall.
const CLOSED: f64 = 0.9;
/// How far a gripped bag is lifted.
const LIFT: f64 = 8.0;
/// How long `MachineOk` drops when the machine is emptied without a crash, so that
/// the program notices that its counts are void.
const EMPTIED: f64 = 0.1;

/// Fields are public because the window draws from a copy.
#[derive(Clone)]
pub struct Machine {
    /// Bags on the belts and on the split plate, not those on pallets.
    pub bags: Vec<Bag>,
    /// All pallets outside the magazine.
    pub pallets: Vec<Pallet>,
    /// Pallets left in the magazine.
    pub magazine: u32,
    pub cylinders: Cylinders,
    /// Distance that each belt has run, in mm, to animate it: infeed, press, turn,
    /// row, pallet belt, hoist rollers, outfeed.
    pub travel: [f64; 7],
    /// Turn, push and hoist axis as of the last step.
    pub axes: [f64; 3],
    pub crash: Option<Crash>,
    pub faults: Faults,
    /// Full pallets that the forklift took away, and bags that came in.
    pub taken: u32,
    pub fed: u32,
    next_id: u64,
    /// The axes have no history yet, so their first positions are no motion.
    fresh: bool,
    /// Time since the last bag came in, and since a pallet reached the end.
    feed_t: f64,
    end_t: f64,
    emptied_t: f64,
    release: bool,
    /// The bag in the clamp, and how long the belt has pulled on it.
    grip: Option<u64>,
    pull_t: f64,
    /// Speed of the falling layer.
    fall: Option<f64>,
}

/// Half the size of a bag along X and Y.
fn half(b: &Bag) -> (f64, f64) {
    if b.angle == 0.0 {
        return (BAG_LENGTH / 2.0, BAG_WIDTH / 2.0);
    }
    if b.angle == 90.0 {
        return (BAG_WIDTH / 2.0, BAG_LENGTH / 2.0);
    }
    let (s, c) = b.angle.to_radians().sin_cos();
    let (s, c) = (s.abs(), c.abs());
    ((BAG_LENGTH * c + BAG_WIDTH * s) / 2.0, (BAG_WIDTH * c + BAG_LENGTH * s) / 2.0)
}

/// The middle of the bag is over the plate.
fn on_plate(b: &Bag) -> bool {
    b.at[1] < LAYER_MID_Y + LAYER_Y / 2.0
}

fn on_belt(b: &Bag) -> bool {
    b.at[1] > -BELT_WIDTH / 2.0
}

fn belt_z(x: f64) -> f64 {
    INFEED_Z + (BELT_Z - INFEED_Z) * ((x - CLIMB.0) / (CLIMB.1 - CLIMB.0)).clamp(0.0, 1.0)
}

/// Overlap of two bags in X and in Y, negative for a gap.
fn overlap(a: &Bag, b: &Bag) -> (f64, f64) {
    let ((ax, ay), (bx, by)) = (half(a), half(b));
    (ax + bx - (a.at[0] - b.at[0]).abs(), ay + by - (a.at[1] - b.at[1]).abs())
}

/// The pallet stands on the hoist with its whole length.
fn on_hoist(p: &Pallet) -> bool {
    (p.x - HOIST_X).abs() <= 30.0
}

fn stack_top(p: &Pallet) -> f64 {
    p.bags.iter().map(|b| b.at[2] + b.height).fold(p.z + PALLET_HEIGHT, f64::max)
}

fn finite(v: f64, lo: f64, hi: f64) -> f64 {
    if v.is_finite() { v.clamp(lo, hi) } else { lo }
}

impl Machine {
    pub fn new() -> Machine {
        Machine {
            bags: Vec::new(),
            pallets: Vec::new(),
            magazine: MAGAZINE,
            cylinders: Cylinders::default(),
            travel: [0.0; 7],
            axes: [0.0; 3],
            crash: None,
            faults: Faults::default(),
            taken: 0,
            fed: 0,
            next_id: 1,
            fresh: true,
            feed_t: 1e3,
            end_t: 0.0,
            emptied_t: 0.0,
            release: false,
            grip: None,
            pull_t: 0.0,
            fall: None,
        }
    }

    /// Moves on by `dt` seconds with the outputs of the program and the positions
    /// of the axes in degrees and mm.
    pub fn step(&mut self, dt: f64, out: Bits, axes: [f64; 3], recipe: &Recipe) {
        let dt = finite(dt, 0.0, 0.1);
        self.emptied_t = (self.emptied_t - dt).max(0.0);
        if self.crash.is_some() {
            return;
        }
        let mut old = self.axes;
        for (a, v) in self.axes.iter_mut().zip(axes) {
            if v.is_finite() {
                *a = v.clamp(-1e5, 1e5);
            }
        }
        if self.fresh {
            old = self.axes;
            self.fresh = false;
        }
        let was_down = self.cylinders.pusher > 0.5;
        if !self.faults.estop && !self.faults.no_air {
            self.move_cylinders(dt, out);
        }
        let on = |o: Out| !self.faults.estop && out.output(o);
        let v = finite(recipe.belt_vel, 0.0, 5000.0);
        let mut run = [0.0; 7];
        for (r, (o, vel)) in run.iter_mut().zip([
            (Out::InfeedBelt, v),
            (Out::PressBelt, v),
            (Out::TurnBelt, 1.6 * v),
            (Out::RowBelt, 1.6 * v),
            (Out::PalletBelt, PALLET_VEL),
            (Out::HoistRollers, PALLET_VEL),
            (Out::Outfeed, PALLET_VEL),
        ]) {
            *r = if on(o) { vel * dt } else { 0.0 };
        }
        let request = on(Out::BagRequest) && run[0] > 0.0;
        let release = on(Out::PalletRelease);
        for (t, r) in self.travel.iter_mut().zip(run) {
            *t += r;
        }

        let height = finite(recipe.bag_height, 10.0, 400.0);
        self.feed_t += dt;
        if request && !self.faults.no_bags && self.feed_t >= recipe.bag_interval {
            self.feed(height);
        }
        self.move_bags(run, height);
        self.clamp(dt, run[TURN_RUN], self.axes[TURN] - old[TURN]);
        self.push(PUSHER_Y - old[PUSH], PUSHER_Y - self.axes[PUSH], was_down);
        self.squeeze(dt);
        for b in &mut self.bags {
            if self.fall.is_none() || !on_plate(b) {
                let slope = ((-300.0 - b.at[1]) / 200.0).clamp(0.0, 1.0);
                b.at[2] = belt_z(b.at[0]) + (PLATE_TOP - BELT_Z) * slope;
                if self.grip == Some(b.id) {
                    b.at[2] += LIFT;
                }
            }
        }
        if release && !self.release {
            self.release_pallet();
        }
        self.release = release;
        self.move_pallets(dt, &run[4..], recipe.forklift);
        self.drop_layer(dt);
    }

    fn move_cylinders(&mut self, dt: f64, out: Bits) {
        let c = &mut self.cylinders;
        let all = [&mut c.clamp, &mut c.pusher, &mut c.squeeze, &mut c.press, &mut c.plate];
        let valves = [Out::ClampClose, Out::PusherDown, Out::SqueezeClose, Out::PressDown, Out::PlateOpen];
        for ((c, o), rate) in all.into_iter().zip(valves).zip(CYLINDER_RATE) {
            let way = if out.output(o) { rate * dt } else { -rate * dt };
            *c = (*c + way).clamp(0.0, 1.0);
        }
    }

    fn feed(&mut self, height: f64) {
        let end = BAG_START + BAG_LENGTH / 2.0 + 10.0;
        if self.bags.iter().any(|b| on_belt(b) && b.at[0] - half(b).0 < end) {
            return;
        }
        let id = self.new_id();
        self.bags.push(Bag { id, at: [BAG_START, 0.0, belt_z(BAG_START)], angle: 0.0, height: height * RAW_HEIGHT });
        self.fed = self.fed.wrapping_add(1);
        self.feed_t = 0.0;
    }

    fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Belts carry every bag by its middle, up to the bag ahead or the end stop.
    fn move_bags(&mut self, run: [f64; 7], height: f64) {
        self.bags.sort_by(|a, b| b.at[0].total_cmp(&a.at[0]));
        for i in 0..self.bags.len() {
            let (ahead, rest) = self.bags.split_at_mut(i);
            let b = &mut rest[0];
            if !on_belt(b) || self.grip == Some(b.id) {
                continue;
            }
            let x = b.at[0];
            let jammed = self.faults.bag_jam && (TURN_X..TURN_X + 60.0).contains(&x);
            let d = match x {
                _ if jammed => 0.0,
                _ if x < INFEED_BELT.1 => run[0],
                _ if x < PRESS_BELT.1 => run[1],
                _ if x < TURN_BELT.1 => run[TURN_RUN],
                _ => run[3],
            };
            let hx = half(b).0;
            let mut end = ROW_STOP - hx;
            for a in ahead.iter().filter(|a| overlap(a, b).1 > 5.0) {
                end = end.min(a.at[0] - half(a).0 - hx);
            }
            b.at[0] = (x + d).min(end).max(x);
            let pressed = ((b.at[0] + hx - PRESS_ROLL) / (2.0 * hx)).clamp(0.0, 1.0);
            if pressed > 0.0 && b.at[0] - hx < PRESS_ROLL + 50.0 {
                b.height = b.height.min(height * (RAW_HEIGHT + (1.0 - RAW_HEIGHT) * pressed));
            }
        }
        let row = self.bags.iter().filter(|b| b.at[1] > -200.0 && b.at[0] + half(b).0 > -20.0);
        if row.map(|b| 2.0 * half(b).0).sum::<f64>() > LAYER_X + 50.0 {
            self.fail(Crash::RowOverflow);
        }
    }

    fn clamp(&mut self, dt: f64, belt: f64, turn: f64) {
        let c = self.cylinders.clamp;
        let held = self.grip.and_then(|id| self.bags.iter_mut().find(|b| b.id == id));
        if let Some(b) = held {
            b.angle = (b.angle + turn) % 360.0;
            if c >= CLOSED {
                self.pull_t = if belt > 0.0 { self.pull_t + dt } else { 0.0 };
                if self.pull_t > 0.04 {
                    self.fail(Crash::BagAskew);
                }
                return;
            }
            self.grip = None;
            let quarter = (b.angle / 90.0).round();
            let askew = (b.angle - quarter * 90.0).abs() > 5.0;
            if askew {
                self.fail(Crash::BagAskew);
            } else {
                b.angle = (quarter * 90.0).rem_euclid(180.0);
            }
            return;
        }
        self.grip = None;
        self.pull_t = 0.0;
        if c < 0.3 {
            return;
        }
        let near = |b: &Bag| (b.at[0] - TURN_X).abs();
        let bag = self.bags.iter_mut().filter(|b| on_belt(b)).min_by(|a, b| near(a).total_cmp(&near(b)));
        let Some(b) = bag.filter(|b| near(b) < 250.0) else { return };
        if c >= CLOSED {
            if near(b) > 100.0 {
                self.fail(Crash::BagAskew);
                return;
            }
            b.at[0] = TURN_X;
            self.grip = Some(b.id);
        } else if near(b) <= 100.0 && belt == 0.0 {
            let way = 400.0 * dt;
            b.at[0] += (TURN_X - b.at[0]).clamp(-way, way);
        }
    }

    /// The lowered pusher moves its face from `old` to `face`, in Y.
    fn push(&mut self, old: f64, face: f64, was_down: bool) {
        if self.cylinders.pusher <= 0.5 {
            return;
        }
        // Coming down it stands still for this purpose: only what is under it counts.
        let old = if was_down { old } else { face };
        self.bags.sort_by(|a, b| b.at[1].total_cmp(&a.at[1]));
        let mut moved = false;
        let mut hit = false;
        for i in 0..self.bags.len() {
            let (nearer, rest) = self.bags.split_at_mut(i);
            let b = &mut rest[0];
            let (hx, hy) = half(b);
            if b.at[0] + hx <= 0.0 || b.at[0] - hx >= LAYER_X || self.fall.is_some() && on_plate(b) {
                continue;
            }
            let near = b.at[1] + hy;
            if near > old + 5.0 {
                hit |= b.at[1] - hy < old.max(face) + PUSHER_DEPTH;
                continue;
            }
            let mut limit = face;
            for a in nearer.iter().filter(|a| overlap(a, b).0 > 5.0 && a.at[1] - half(a).1 < old) {
                limit = limit.min(a.at[1] - half(a).1);
            }
            if near <= limit {
                continue;
            }
            let far = LAYER_MID_Y - LAYER_Y / 2.0;
            moved |= near - limit > 1e-3;
            // It must lie wholly before the pusher, and there must be room beyond it.
            hit |= b.at[0] - hx < -20.0 || limit - 2.0 * hy < far - 30.0;
            b.at[1] = (limit - hy).max(far + hy).min(b.at[1]);
        }
        if hit {
            self.fail(Crash::PusherHitsBag);
        } else if moved && (self.cylinders.plate > 0.02 || self.cylinders.squeeze > 0.02) {
            self.fail(Crash::PushBlocked);
        }
    }

    /// The side plates bring the bags on the split plate to the grid of the layer.
    fn squeeze(&mut self, dt: f64) {
        let s = self.cylinders.squeeze;
        if s < 0.5 || self.fall.is_some() {
            return;
        }
        let way = if s >= 1.0 { f64::INFINITY } else { 300.0 * dt };
        for b in self.bags.iter_mut().filter(|b| on_plate(b)) {
            let (hx, hy) = half(b);
            for (i, start) in [(0, hx), (1, LAYER_MID_Y - LAYER_Y / 2.0 + hy)] {
                // Both sides of a bag are a multiple of 200 mm long.
                let goal = ((b.at[i] - start) / 200.0).round() * 200.0 + start;
                b.at[i] += (goal - b.at[i]).clamp(-way, way);
            }
        }
    }

    fn release_pallet(&mut self) {
        if self.magazine == 0 || self.pallets.iter().any(|p| (p.x - MAGAZINE_X).abs() < LAYER_X) {
            return;
        }
        self.magazine -= 1;
        let id = self.new_id();
        self.pallets.push(Pallet { id, x: MAGAZINE_X, z: PALLET_Z, bags: Vec::new(), layers: 0 });
    }

    /// `run` is the travel of the pallet belt, the hoist rollers and the outfeed.
    fn move_pallets(&mut self, dt: f64, run: &[f64], forklift: bool) {
        let hoist = self.axes[HOIST];
        let mut end = OUTFEED_END;
        let mut blocked = false;
        self.pallets.sort_by(|a, b| b.x.total_cmp(&a.x));
        for p in &mut self.pallets {
            let d = match p.x {
                x if x < (PALLET_BELT.1 + HOIST_ROLLERS.0) / 2.0 => run[0],
                x if x < (HOIST_ROLLERS.1 + OUTFEED.0) / 2.0 => run[1],
                _ => run[2],
            };
            let mut dx = (p.x + d).min(end).max(p.x) - p.x;
            if hoist > 5.0 && on_hoist(p) && d == 0.0 {
                // Pins on the lifted hoist centre the pallet.
                dx = (HOIST_X - p.x).clamp(-100.0 * dt, 100.0 * dt);
            }
            let z = if on_hoist(p) { PALLET_Z + hoist } else { PALLET_Z };
            let dz = z - p.z;
            p.x += dx;
            p.z = z;
            for b in &mut p.bags {
                b.at[0] += dx;
                b.at[2] += dz;
            }
            let (tail, front) = (p.x - LAYER_X / 2.0, p.x + LAYER_X / 2.0);
            blocked |= hoist.abs() > 5.0 && !on_hoist(p) && front > HOIST_ROLLERS.0 - 2.0 && tail < HOIST_ROLLERS.1 - 5.0;
            end = end.min(p.x - LAYER_X);
        }
        if blocked {
            self.fail(Crash::PalletBlocked);
        }
        self.end_t = if self.pallets.first().is_some_and(|p| p.x >= OUTFEED_END - 5.0) { self.end_t + dt } else { 0.0 };
        if forklift && self.end_t >= FORKLIFT_TIME {
            self.take_pallet();
        }
    }

    fn drop_layer(&mut self, dt: f64) {
        let plate = self.cylinders.plate;
        let below = self.pallets.iter_mut().find(|p| on_hoist(p));
        let top = below.as_ref().map(|p| stack_top(p));
        if self.fall.is_none() && plate >= CLOSED && self.bags.iter().any(on_plate) {
            if top.is_none_or(|t| t < PLATE_BOTTOM - 150.0) {
                self.fail(Crash::LayerDropped);
                return;
            }
            self.fall = Some(0.0);
        }
        if let Some(v) = self.fall {
            let Some(p) = below else {
                self.fail(Crash::LayerDropped);
                return;
            };
            let v = v + GRAVITY * dt;
            self.fall = Some(v);
            let stack = p.bags.clone();
            self.bags.retain_mut(|b| {
                if !on_plate(b) {
                    return true;
                }
                let under = stack.iter().filter(|a| a.id != b.id && overlap(a, b).0 > 5.0 && overlap(a, b).1 > 5.0);
                let rest = under.map(|a| a.at[2] + a.height).fold(p.z + PALLET_HEIGHT, f64::max);
                b.at[2] = (b.at[2] - v * dt).max(rest);
                if b.at[2] == rest {
                    p.bags.push(*b);
                }
                b.at[2] > rest
            });
            if !self.bags.iter().any(on_plate) {
                p.layers += 1;
                self.fall = None;
            }
        }
        if plate < CLOSED - 0.05 && top.is_some_and(|t| t > PLATE_BOTTOM + 1.0) {
            self.fail(Crash::StackHitsPlate);
        }
    }

    fn fail(&mut self, c: Crash) {
        self.crash.get_or_insert(c);
    }

    /// Every sensor. The three buttons are left FALSE.
    pub fn inputs(&self) -> Bits {
        let eye = |x: f64| self.bags.iter().any(|b| b.at[1] + half(b).1 > -300.0 && (b.at[0] - x).abs() <= half(b).0);
        let pallet_at = |x: f64| self.pallets.iter().any(|p| (p.x - x).abs() <= LAYER_X / 2.0);
        let c = &self.cylinders;
        let mut b = Bits::default();
        for (i, on) in [
            (In::EstopOk, !self.faults.estop),
            (In::MachineOk, self.crash.is_none() && self.emptied_t <= 0.0),
            (In::BagPress, eye(EYE_PRESS)),
            (In::BagTurn, eye(EYE_TURN) && !self.faults.eye_dead),
            (In::BagRowIn, eye(EYE_ROW_IN)),
            (In::BagRowEnd, eye(EYE_ROW_END)),
            (In::RowFull, eye(EYE_ROW_FULL)),
            (In::ClampOpen, c.clamp <= 0.0),
            (In::ClampClosed, c.clamp >= 1.0),
            (In::PusherUp, c.pusher <= 0.0),
            (In::PusherDown, c.pusher >= 1.0),
            (In::SqueezeOpen, c.squeeze <= 0.0),
            (In::SqueezeClosed, c.squeeze >= 1.0),
            (In::PressUp, c.press <= 0.0),
            (In::PressDown, c.press >= 1.0),
            (In::PlateClosed, c.plate <= 0.0),
            (In::PlateOpen, c.plate >= 1.0),
            (In::PalletStock, self.magazine > 0),
            (In::PalletWaiting, pallet_at(EYE_WAIT)),
            (In::PalletOnHoist, self.pallets.iter().any(|p| (-1.0..=15.0).contains(&(p.x - HOIST_X)))),
            // A pallet that stands on the hoist may reach 20 mm into the entry.
            (In::OutfeedFree, !self.pallets.iter().any(|p| p.x + LAYER_X / 2.0 > OUTFEED_ENTRY.0 + 20.0 && p.x - LAYER_X / 2.0 < OUTFEED_ENTRY.1)),
            (In::StackHigh, self.pallets.iter().any(|p| on_hoist(p) && stack_top(p) >= PLATE_BOTTOM - 10.0)),
            (In::LayerOnPlate, self.fall.is_none() && self.bags.iter().any(on_plate)),
        ] {
            b.set(i as u8, on);
        }
        b
    }

    /// Takes away all bags and pallets and forgets the crash. The magazine, the
    /// counters and the injected faults stay.
    pub fn clear(&mut self) {
        let emptied = self.crash.is_none() && !(self.bags.is_empty() && self.pallets.is_empty());
        *self = Machine {
            magazine: self.magazine,
            travel: self.travel,
            axes: self.axes,
            faults: self.faults,
            taken: self.taken,
            fed: self.fed,
            next_id: self.next_id,
            release: self.release,
            emptied_t: if emptied { EMPTIED } else { 0.0 },
            ..Machine::new()
        };
    }

    /// Reports the machine as emptied, for a program that did not see it happen.
    pub fn tell_emptied(&mut self) {
        self.emptied_t = EMPTIED;
    }

    /// Takes the pallet at the end of the outfeed away, for use without the forklift.
    pub fn take_pallet(&mut self) {
        if let Some(i) = self.pallets.iter().position(|p| p.x >= OUTFEED_END - 5.0) {
            self.pallets.remove(i);
            self.taken = self.taken.wrapping_add(1);
            self.end_t = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 0.004;

    fn bits(on: &[Out]) -> Bits {
        let mut b = Bits::default();
        on.iter().for_each(|&o| b.set(o as u8, true));
        b
    }
    fn run(m: &mut Machine, t: f64, on: &[Out], axes: [f64; 3]) {
        for _ in 0..(t / DT) as usize {
            m.step(DT, bits(on), axes, &Recipe::default());
        }
    }
    /// Moves one axis at 500 a second.
    fn glide(m: &mut Machine, on: &[Out], axis: usize, to: f64) {
        while m.axes[axis] != to && m.crash.is_none() {
            let mut a = m.axes;
            a[axis] += (to - a[axis]).clamp(-2.0, 2.0);
            m.step(DT, bits(on), a, &Recipe::default());
        }
    }
    fn bag(x: f64, y: f64, angle: f64) -> Bag {
        Bag { id: 900 + (x + 10.0 * y) as i64 as u64 % 100_000, at: [x, y, BELT_Z], angle, height: 130.0 }
    }
    fn with(bags: &[Bag]) -> Machine {
        let mut m = Machine::new();
        m.bags = bags.to_vec();
        run(&mut m, 0.02, &[], [0.0; 3]);
        assert_eq!(m.crash, None);
        m
    }
    fn on_the_hoist(hoist: f64) -> Machine {
        let mut m = Machine::new();
        m.pallets.push(Pallet { id: 1, x: HOIST_X, z: PALLET_Z, bags: vec![], layers: 0 });
        glide(&mut m, &[], HOIST, hoist);
        m
    }
    const BELTS: [Out; 5] = [Out::BagRequest, Out::InfeedBelt, Out::PressBelt, Out::TurnBelt, Out::RowBelt];

    #[test]
    fn bags_climb_get_pressed_and_queue_without_overlap() {
        let mut m = Machine::new();
        run(&mut m, 4.0, &BELTS, [0.0; 3]);
        assert_eq!((m.fed, m.bags[0].height), (2, 130.0 * RAW_HEIGHT));
        let climbing = m.bags[0].at[2];
        assert!(climbing > INFEED_Z && climbing < BELT_Z);
        // Two bags reach the row belt, the others wait on the standing press belt.
        while !m.inputs().input(In::BagRowEnd) || !m.inputs().input(In::RowFull) {
            run(&mut m, DT * 1.5, &BELTS, [0.0; 3]);
            assert_eq!(m.crash, None);
        }
        run(&mut m, 60.0, &[Out::BagRequest, Out::InfeedBelt, Out::RowBelt], [0.0; 3]);
        assert_eq!(m.crash, None);
        assert_eq!((m.bags[0].at[0], m.bags[0].height), (900.0, 130.0));
        for (i, a) in m.bags.iter().enumerate() {
            assert!(m.bags[..i].iter().all(|b| overlap(a, b).0 < 1e-6));
        }
        run(&mut m, 60.0, &BELTS, [0.0; 3]);
        assert_eq!(m.crash, Some(Crash::RowOverflow));
        let x = m.bags[0].at[0];
        run(&mut m, 1.0, &BELTS, [0.0; 3]);
        assert_eq!(m.bags[0].at[0], x);
        assert!(!m.inputs().input(In::MachineOk));
        m.clear();
        assert!(m.inputs().input(In::MachineOk) && m.bags.is_empty() && m.crash.is_none());
    }

    #[test]
    fn faults_hold_belts_cylinders_and_eyes() {
        let mut m = with(&[bag(TURN_X, 0.0, 0.0)]);
        assert!(m.inputs().input(In::BagTurn));
        m.faults = Faults { eye_dead: true, bag_jam: true, no_air: true, no_bags: true, ..Faults::default() };
        assert!(!m.inputs().input(In::BagTurn));
        run(&mut m, 2.0, &[BELTS.as_slice(), &[Out::ClampClose]].concat(), [0.0; 3]);
        assert_eq!((m.bags[0].at[0], m.fed, m.cylinders.clamp), (TURN_X, 0, 0.0));
        m.faults = Faults { estop: true, ..Faults::default() };
        let travel = m.travel;
        run(&mut m, 2.0, &[BELTS.as_slice(), &[Out::PressDown]].concat(), [0.0; 3]);
        assert_eq!((m.bags[0].at[0], m.travel, m.cylinders.press), (TURN_X, travel, 0.0));
        assert!(!m.inputs().input(In::EstopOk));
        m.faults.estop = false;
        run(&mut m, 0.5, &BELTS, [0.0; 3]);
        assert!(m.bags.iter().any(|b| b.at[0] > TURN_X) && m.fed == 1);
    }

    #[test]
    fn the_clamp_turns_or_breaks() {
        let mut m = with(&[bag(TURN_X + 5.0, 0.0, 0.0)]);
        run(&mut m, 0.4, &[Out::ClampClose], [0.0; 3]);
        assert_eq!(m.bags[0].at, [TURN_X, 0.0, BELT_Z + LIFT]);
        glide(&mut m, &[Out::ClampClose], TURN, 90.0);
        let mut askew = m.clone();
        run(&mut m, 0.4, &[], [90.0, 0.0, 0.0]);
        glide(&mut m, &[], TURN, 0.0);
        assert_eq!((m.bags[0].angle, m.crash), (90.0, None));

        let mut pulled = askew.clone();
        run(&mut pulled, 0.1, &[Out::ClampClose, Out::TurnBelt], [90.0, 0.0, 0.0]);
        assert_eq!(pulled.crash, Some(Crash::BagAskew));
        glide(&mut askew, &[Out::ClampClose], TURN, 45.0);
        run(&mut askew, 0.4, &[], [45.0, 0.0, 0.0]);
        assert_eq!(askew.crash, Some(Crash::BagAskew));
        let mut off = with(&[bag(TURN_X + 150.0, 0.0, 0.0)]);
        run(&mut off, 0.4, &[Out::ClampClose], [0.0; 3]);
        assert_eq!(off.crash, Some(Crash::BagAskew));
    }

    #[test]
    fn the_pusher_moves_rows_or_breaks() {
        let row = [bag(900.0, 0.0, 0.0), bag(300.0, 0.0, 0.0)];
        let mut m = with(&row);
        run(&mut m, 0.5, &[Out::PusherDown], [0.0; 3]);
        let ready = m.clone();
        glide(&mut m, &[Out::PusherDown], PUSH, 1500.0);
        assert!(m.crash.is_none() && m.inputs().input(In::LayerOnPlate));
        assert!(m.bags.iter().all(|b| b.at[1] == -1300.0 && b.at[2] == PLATE_TOP));
        glide(&mut m, &[Out::PusherDown], PUSH, 1560.0);
        assert_eq!(m.crash, Some(Crash::PusherHitsBag), "beyond the far edge");

        for o in [Out::PlateOpen, Out::SqueezeClose] {
            let mut m = ready.clone();
            run(&mut m, 0.3, &[Out::PusherDown, o], [0.0; 3]);
            glide(&mut m, &[Out::PusherDown, o], PUSH, 1500.0);
            assert_eq!(m.crash, Some(Crash::PushBlocked));
        }
        // Down on a bag, a bag against it, and backward into a bag.
        let mut m = with(&row);
        run(&mut m, 0.5, &[Out::PusherDown], [0.0, 400.0, 0.0]);
        assert_eq!(m.crash, Some(Crash::PusherHitsBag));
        let mut m = with(&[bag(-400.0, 0.0, 0.0)]);
        run(&mut m, 2.0, &[Out::PusherDown, Out::TurnBelt, Out::RowBelt], [0.0, 400.0, 0.0]);
        assert_eq!(m.crash, Some(Crash::PusherHitsBag));
        let mut m = with(&row);
        run(&mut m, 0.5, &[Out::PusherDown], [0.0, 1500.0, 0.0]);
        assert_eq!(m.crash, None);
        glide(&mut m, &[Out::PusherDown], PUSH, 0.0);
        assert_eq!(m.crash, Some(Crash::PusherHitsBag));
    }

    #[test]
    fn a_layer_falls_on_the_pallet_or_the_floor() {
        let layer = [bag(303.0, -1300.0, 0.0), bag(897.0, -1290.0, 0.0)];
        let put = |m: &mut Machine| m.bags = layer.to_vec();
        let up = HOIST_TOP - PALLET_HEIGHT - GAP;
        let mut m = on_the_hoist(up);
        put(&mut m);
        run(&mut m, 0.5, &[Out::SqueezeClose], [0.0, 0.0, up]);
        run(&mut m, 1.0, &[Out::SqueezeClose, Out::PlateOpen], [0.0, 0.0, up]);
        assert_eq!((m.crash, m.bags.len(), m.pallets[0].layers), (None, 0, 1));
        assert!(m.inputs().input(In::StackHigh) && !m.inputs().input(In::LayerOnPlate));
        let mut at: Vec<_> = m.pallets[0].bags.iter().map(|b| b.at).collect();
        at.sort_by(|a, b| a[0].total_cmp(&b[0]));
        assert_eq!(at, [[300.0, -1300.0, 2380.0], [900.0, -1300.0, 2380.0]]);
        let mut closing = m.clone();
        run(&mut closing, 1.0, &[], [0.0, 0.0, up]);
        assert_eq!(closing.crash, Some(Crash::StackHitsPlate));
        glide(&mut m, &[Out::PlateOpen], HOIST, up - 130.0);
        run(&mut m, 1.0, &[], [0.0, 0.0, up - 130.0]);
        assert_eq!(m.crash, None);
        glide(&mut m, &[], HOIST, up);
        assert_eq!(m.crash, Some(Crash::StackHitsPlate));

        for mut m in [Machine::new(), on_the_hoist(up - 200.0)] {
            put(&mut m);
            let axes = m.axes;
            run(&mut m, 1.0, &[Out::PlateOpen], axes);
            assert_eq!(m.crash, Some(Crash::LayerDropped));
        }
    }

    #[test]
    fn pallets_travel_to_the_forklift() {
        let mut m = Machine::new();
        let all = [Out::PalletBelt, Out::HoistRollers, Out::Outfeed];
        m.step(DT, Bits::default(), [0.0; 3], &Recipe::default());
        m.step(DT, bits(&[Out::PalletRelease]), [0.0; 3], &Recipe::default());
        run(&mut m, 1.0, &[Out::PalletRelease], [0.0; 3]);
        assert_eq!((m.pallets.len(), m.magazine), (1, MAGAZINE - 1));
        while !m.inputs().input(In::PalletWaiting) {
            m.step(DT, bits(&all), [0.0; 3], &Recipe::default());
        }
        assert!((m.pallets[0].x - WAIT_X).abs() < 3.0);
        let mut high = m.clone();
        run(&mut high, 5.0, &all, [0.0, 0.0, 6.0]);
        assert_eq!(high.crash, Some(Crash::PalletBlocked));
        while !m.inputs().input(In::PalletOnHoist) {
            m.step(DT, bits(&all), [0.0; 3], &Recipe::default());
        }
        assert!((m.pallets[0].x - HOIST_X).abs() < 3.0 && m.inputs().input(In::OutfeedFree));
        let mut lifted = m.clone();
        glide(&mut lifted, &[], HOIST, 300.0);
        assert_eq!((lifted.pallets[0].x, lifted.pallets[0].z), (HOIST_X, PALLET_Z + 300.0));
        run(&mut m, 1.0, &all, [0.0; 3]);
        assert!(!m.inputs().input(In::PalletOnHoist) && !m.inputs().input(In::OutfeedFree));
        run(&mut m, 14.0, &all, [0.0; 3]);
        assert!(m.inputs().input(In::OutfeedFree) && m.pallets[0].x == OUTFEED_END && m.taken == 0);
        let mut by_hand = m.clone();
        by_hand.take_pallet();
        run(&mut m, 6.0, &[], [0.0; 3]);
        assert_eq!((m.taken, m.pallets.len(), by_hand.taken, by_hand.pallets.len()), (1, 0, 1, 0));
        m.magazine = 0;
        assert!(!m.inputs().input(In::PalletStock));
    }

    #[test]
    fn emptying_a_sound_machine_is_noticed() {
        let mut m = with(&[bag(0.0, 0.0, 0.0)]);
        m.clear();
        assert!(!m.inputs().input(In::MachineOk));
        run(&mut m, 0.12, &[], [0.0; 3]);
        assert!(m.inputs().input(In::MachineOk));
    }

    /// Whatever a user switches by hand, nothing panics or leaves the numbers.
    #[test]
    fn random_outputs_never_panic() {
        let mut seed = 12345u64;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut m = Machine::new();
        let mut out = Bits(0);
        let mut goal = [0.0; 3];
        let mut axes = [0.0; 3];
        let mut crashes = Vec::new();
        for n in 0..100_000 {
            if n % 50 == 0 {
                out.0 ^= 1 << (rnd() % 16);
                out.0 |= if rnd() % 3 == 0 { 0x1F } else { 0 };
                let i = (rnd() % 3) as usize;
                goal[i] = [(rnd() % 5) as f64 * 45.0 - 90.0, (rnd() % 1600) as f64, (rnd() % 1800) as f64][i];
                let f = rnd();
                m.faults = Faults { estop: f % 31 == 0, no_bags: f % 7 == 0, bag_jam: f % 11 == 0, no_air: f % 13 == 0, eye_dead: f % 5 == 0 };
                if f % 40 == 0 {
                    axes[i] = [f64::NAN, f64::INFINITY, 1e300][(f / 40 % 3) as usize];
                }
            }
            for (a, g) in axes.iter_mut().zip(goal) {
                *a = if a.is_finite() && a.abs() < 1e4 { *a + (g - *a).clamp(-4.0, 4.0) } else { g };
            }
            m.step(DT, out, axes, &Recipe { belt_vel: 900.0, bag_interval: 1.0, ..Recipe::default() });
            m.inputs();
            let on_pallets = m.pallets.iter().flat_map(|p| &p.bags);
            assert!(m.bags.iter().chain(on_pallets).all(|b| b.at.iter().all(|v| v.is_finite()) && b.angle.is_finite() && b.height > 0.0));
            if let Some(c) = m.crash {
                if !crashes.contains(&c) {
                    crashes.push(c);
                }
                if n % 100 == 99 {
                    m.clear();
                    m.magazine = MAGAZINE;
                }
            }
        }
        assert!(crashes.len() >= 3, "{crashes:?}");
    }
}
