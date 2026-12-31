//! The machine itself: parts, trays, belts, the suction cup and the sensors.

use super::*;

/// Full strokes per second of the stopper and the clamp.
const CYLINDER_RATE: [f64; 2] = [1.0 / 0.3, 1.0 / 0.3];
const TRAY_VEL: f64 = 250.0;
/// Bumpers keep the trays this far apart.
const TRAY_GAP: f64 = 150.0;
/// Middle of a tray at the end of its belt, and how long it stands there.
const TRAY_END: f64 = TRAY_BELT.1 - TRAY[0] / 2.0;
const TAKE_TIME: f64 = 2.0;
/// Free length between two new parts, so that the next one does not touch the
/// part that is being lifted.
const PART_GAP: f64 = 30.0;
/// The cup sits on a spring that gives this much.
const SPRING: f64 = 10.0;
/// The cup grips from this far above a part, and this far beside its middle.
const REACH: f64 = 2.0;
const ASIDE: f64 = 25.0;
const CUP: f64 = 15.0;
/// Parts are a little smaller than the room they get, as sides that touch are no crash.
const SLIM: f64 = PART / 2.0 - 1.0;
/// A part survives a fall from this height.
const SOFT: f64 = 20.0;
/// Time until the vacuum switch notices a part, and until it lets go of it.
const SUCTION: f64 = 0.15;
const RELEASE: f64 = 0.05;
/// How long `MachineOk` drops when the machine is emptied without a crash, so that
/// the program notices that its counts are void.
const EMPTIED: f64 = 0.1;

/// Fields are public because the window draws from a copy.
#[derive(Clone)]
pub struct Machine {
    /// Parts on their belt.
    pub parts: Vec<Part>,
    pub trays: Vec<Tray>,
    /// The part on the cup, and one that lies where it fell in a crash.
    pub held: Option<Part>,
    pub dropped: Option<Part>,
    /// Stopper down and clamp closed, from 0 to 1.
    pub stopper: f64,
    pub clamp: f64,
    /// Distance that the part belt and the tray belt have run, to animate them.
    pub travel: [f64; 2],
    /// X, Y and Z as of the last step.
    pub axes: [f64; 3],
    pub crash: Option<Crash>,
    pub faults: Faults,
    /// Good and bad parts that reached their place, full or not trays that left.
    pub placed: u32,
    pub binned: u32,
    pub taken: u32,
    next_id: u64,
    feed_t: f64,
    end_t: f64,
    emptied_t: f64,
    /// Suction that the vacuum switch sees, in seconds.
    grip_t: f64,
    /// How long there has been no vacuum.
    loose_t: f64,
    /// Middle of the held part beside the cup.
    offset: [f64; 2],
}

/// Part number `id` is bad: a sequence that looks random and is the same each time.
fn is_bad(id: u64, rate: f64) -> bool {
    let mut x = id.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ x >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ x >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ x >> 31) % 1000) as f64 / 10.0 < rate
}

fn finite(v: f64, lo: f64, hi: f64) -> f64 {
    if v.is_finite() { v.clamp(lo, hi) } else { lo }
}

/// Two ranges, given by middle and half length, overlap.
fn meets(a: f64, ha: f64, b: f64, hb: f64) -> bool {
    (a - b).abs() < ha + hb
}

impl Machine {
    pub fn new() -> Machine {
        Machine {
            parts: Vec::new(),
            trays: Vec::new(),
            held: None,
            dropped: None,
            stopper: 0.0,
            clamp: 0.0,
            travel: [0.0; 2],
            axes: [0.0; 3],
            crash: None,
            faults: Faults::default(),
            placed: 0,
            binned: 0,
            taken: 0,
            next_id: 1,
            feed_t: 1e3,
            end_t: 0.0,
            emptied_t: 0.0,
            grip_t: 0.0,
            loose_t: 0.0,
            offset: [0.0; 2],
        }
    }

    /// Moves on by `dt` seconds with the outputs of the program and the positions
    /// of the axes in mm.
    pub fn step(&mut self, dt: f64, out: Bits, axes: [f64; 3], recipe: &Recipe) {
        let dt = finite(dt, 0.0, 0.1);
        self.emptied_t = (self.emptied_t - dt).max(0.0);
        if self.crash.is_some() {
            return;
        }
        for (a, v) in self.axes.iter_mut().zip(axes) {
            if v.is_finite() {
                *a = v.clamp(-1e5, 1e5);
            }
        }
        let on = |o: Out| !self.faults.estop && out.output(o);
        let run = [on(Out::InfeedBelt), on(Out::TrayBelt)];
        if !self.faults.estop && !self.faults.no_air {
            self.move_cylinders(dt, out);
        }
        self.move_parts(dt, run[0], recipe);
        self.move_trays(dt, run[1]);

        let [x, y, z] = tip(self.axes);
        if let Some(p) = &mut self.held {
            // It keeps the place on the cup where it was gripped.
            p.at = [x + self.offset[0], y + self.offset[1], z - PART_HEIGHT];
        }
        self.collide([x, y, z]);
        // The emergency stop leaves the vacuum as it is, so that nothing falls.
        if !self.faults.estop || self.faults.no_air || self.faults.leak {
            let vacuum = out.output(Out::Vacuum) || self.faults.estop;
            self.suck(dt, vacuum && !self.faults.no_air && !self.faults.leak, [x, y, z]);
        }
    }

    fn move_cylinders(&mut self, dt: f64, out: Bits) {
        for ((c, o), rate) in [&mut self.stopper, &mut self.clamp].into_iter().zip([Out::StopperDown, Out::ClampClose]).zip(CYLINDER_RATE) {
            let way = if out.output(o) { rate * dt } else { -rate * dt };
            *c = (*c + way).clamp(0.0, 1.0);
            // The stopper cannot rise under a tray.
            let above = |t: &Tray| meets(t.x, TRAY[0] / 2.0 - 2.0, STOPPER_X + 7.0, 7.0);
            if o == Out::StopperDown && way < 0.0 && self.trays.iter().any(above) {
                *c = c.max(0.6);
            }
        }
    }

    fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn move_parts(&mut self, dt: f64, run: bool, recipe: &Recipe) {
        self.feed_t += dt;
        if !run {
            return;
        }
        let way = finite(recipe.belt_vel, 0.0, 5000.0) * dt;
        self.travel[0] += way;
        self.parts.sort_by(|a, b| b.at[0].total_cmp(&a.at[0]));
        let mut end = 0.0;
        for p in &mut self.parts {
            p.at[0] = (p.at[0] + way).min(end).max(p.at[0]);
            end = p.at[0] - PART;
        }
        if !self.faults.no_parts && self.feed_t >= recipe.part_interval && self.parts.last().is_none_or(|p| p.at[0] >= PART_START + PART + PART_GAP) {
            let id = self.new_id();
            self.parts.push(Part { id, at: [PART_START, 0.0, BELT_Z], bad: is_bad(id, recipe.bad_rate) });
            self.feed_t = 0.0;
        }
    }

    fn move_trays(&mut self, dt: f64, run: bool) {
        let way = if run { TRAY_VEL * dt } else { 0.0 };
        self.travel[1] += way;
        self.trays.sort_by(|a, b| b.x.total_cmp(&a.x));
        let mut end = TRAY_END;
        for t in &mut self.trays {
            let old = t.x;
            let mut to = (old + way).min(end);
            if self.stopper < 0.9 && old <= 1.0 {
                to = to.min(0.0);
            }
            if old.abs() < 20.0 && self.clamp > 0.5 {
                // The clamp holds the tray, and brings it to the middle.
                to = old + (0.0 - old).clamp(-100.0 * dt, 100.0 * dt);
            } else {
                to = to.max(old);
            }
            t.x = to;
            t.parts.iter_mut().for_each(|p| p.at[0] += to - old);
            end = to - TRAY[0] - TRAY_GAP;
        }
        if run && !self.faults.no_trays && self.trays.last().is_none_or(|t| t.x >= TRAY_START + TRAY[0] + TRAY_GAP) {
            let id = self.new_id();
            self.trays.push(Tray { id, x: TRAY_START, parts: Vec::new() });
        }
        self.end_t = if self.trays.first().is_some_and(|t| t.x >= TRAY_END - 5.0) { self.end_t + dt } else { 0.0 };
        if self.end_t >= TAKE_TIME {
            self.trays.remove(0);
            self.taken = self.taken.wrapping_add(1);
            self.end_t = 0.0;
        }
    }

    /// Height of the highest thing under a square of half size `h`.
    fn surface(&self, x: f64, y: f64, h: f64) -> f64 {
        let over = |[x0, x1]: [f64; 2], [y0, y1]: [f64; 2]| x + h > x0 && x - h < x1 && y + h > y0 && y - h < y1;
        let mut z: f64 = 0.0;
        let mut rise = |yes: bool, to: f64| {
            if yes {
                z = z.max(to);
            }
        };
        let (half, tray) = (PART_BELT_WIDTH / 2.0, TRAY_BELT_WIDTH / 2.0);
        rise(over([PART_BELT.0, PART_BELT.1], [-half, half]), BELT_Z);
        rise(over([PART_STOP, PART_STOP + 20.0], [-half, half]), BELT_Z + 40.0);
        rise(over([TRAY_BELT.0, TRAY_BELT.1], [TRAY_Y - tray, TRAY_Y + tray]), BELT_Z);
        let (bx, by) = BIN;
        let inside = x - h > bx[0] + 5.0 && x + h < bx[1] - 5.0 && y - h > by[0] + 5.0 && y + h < by[1] - 5.0;
        rise(over(bx, by) && !inside, BIN_Z);
        let part = |p: &Part| meets(p.at[0], SLIM, x, h) && meets(p.at[1], SLIM, y, h);
        rise(self.parts.iter().any(part), BELT_Z + PART_HEIGHT);
        for t in &self.trays {
            let (hx, hy) = (TRAY[0] / 2.0, TRAY[1] / 2.0);
            if meets(t.x, hx, x, h) && meets(TRAY_Y, hy, y, h) {
                let rim = (x - t.x).abs() + h > hx - 6.0 || (y - TRAY_Y).abs() + h > hy - 6.0;
                rise(true, BELT_Z + if rim { TRAY_RIM } else { TRAY_FLOOR });
                rise(t.parts.iter().any(part), BELT_Z + TRAY_FLOOR + PART_HEIGHT);
            }
        }
        z
    }

    fn collide(&mut self, [x, y, z]: [f64; 3]) {
        let hit = match &self.held {
            Some(p) => p.at[2] < self.surface(p.at[0], p.at[1], SLIM) - SPRING,
            None => z < self.surface(x, y, CUP) - SPRING,
        };
        if hit {
            self.fail(Crash::HeadHits);
        }
    }

    fn suck(&mut self, dt: f64, vacuum: bool, [x, y, z]: [f64; 3]) {
        if vacuum {
            if self.held.is_none() {
                let near = |p: &Part| (p.at[0] - x).abs() <= ASIDE && (p.at[1] - y).abs() <= ASIDE && z <= p.at[2] + PART_HEIGHT + REACH;
                let from = std::iter::once(&mut self.parts).chain(self.trays.iter_mut().map(|t| &mut t.parts));
                self.held = from.into_iter().find_map(|l| l.iter().position(near).map(|i| l.remove(i)));
                if let Some(p) = &mut self.held {
                    self.offset = [p.at[0] - x, p.at[1] - y];
                    self.grip_t = 0.0;
                }
            }
            self.grip_t = if self.held.is_some() { self.grip_t + dt } else { 0.0 };
            self.loose_t = 0.0;
            return;
        }
        self.loose_t += dt;
        if self.loose_t >= RELEASE {
            self.grip_t = 0.0;
            if let Some(p) = self.held.take() {
                self.let_go(p);
            }
        }
    }

    /// The part `p` falls onto whatever is below it.
    fn let_go(&mut self, mut p: Part) {
        let [x, y, z] = p.at;
        let (bx, by) = BIN;
        if x > bx[0] + 20.0 && x < bx[1] - 20.0 && y > by[0] + 20.0 && y < by[1] - 20.0 {
            self.binned = self.binned.wrapping_add(1);
            return;
        }
        let ground = self.surface(x, y, SLIM);
        let soft = z - ground <= SOFT;
        p.at[2] = ground;
        let tray = self.trays.iter_mut().find(|t| (t.x - x).abs() < TRAY[0] / 2.0 && (TRAY_Y - y).abs() < TRAY[1] / 2.0);
        if let Some(t) = tray.filter(|_| soft && ground == BELT_Z + TRAY_FLOOR) {
            // Distance from the middle of the nearest cell.
            let off = |d: f64, cells: u32| {
                let first = (cells as f64 - 1.0) / 2.0;
                let n = (d / PITCH + first).round().clamp(0.0, cells as f64 - 1.0);
                (d - (n - first) * PITCH).abs()
            };
            if off(x - t.x, CELLS[0]) <= CELL_PLAY && off(y - TRAY_Y, CELLS[1]) <= CELL_PLAY {
                t.parts.push(p);
                self.placed = self.placed.wrapping_add(1);
                return;
            }
            self.dropped = Some(p);
            self.fail(Crash::PartMisplaced);
            return;
        }
        if soft && ground == BELT_Z && y.abs() <= PART_BELT_WIDTH / 4.0 && x <= 0.0 {
            p.at[1] = 0.0;
            self.parts.push(p);
            return;
        }
        self.dropped = Some(p);
        self.fail(Crash::PartDropped);
    }

    fn fail(&mut self, c: Crash) {
        self.crash.get_or_insert(c);
    }

    /// Every sensor. The three buttons are left FALSE.
    pub fn inputs(&self) -> Bits {
        let at_pick = self.parts.iter().find(|p| meets(p.at[0], PART / 2.0, EYE_PICK, 0.0));
        let tray_at = |x: f64| self.trays.iter().any(|t| meets(t.x, TRAY[0] / 2.0, x, 0.0));
        let mut b = Bits::default();
        for (i, on) in [
            (In::EstopOk, !self.faults.estop),
            (In::MachineOk, self.crash.is_none() && self.emptied_t <= 0.0),
            (In::PartAtPick, at_pick.is_some() && !self.faults.eye_dead),
            (In::PartBad, at_pick.is_some_and(|p| p.bad)),
            (In::VacuumOk, self.held.is_some() && self.grip_t >= SUCTION),
            (In::TrayAtPlace, tray_at(EYE_TRAY)),
            (In::TrayOut, tray_at(EYE_OUT)),
            (In::StopperUp, self.stopper <= 0.0),
            (In::StopperDown, self.stopper >= 1.0),
            (In::ClampOpen, self.clamp <= 0.0),
            (In::ClampClosed, self.clamp >= 1.0),
        ] {
            b.set(i as u8, on);
        }
        b
    }

    /// Takes away all parts and trays and forgets the crash. The counters and the
    /// injected faults stay.
    pub fn clear(&mut self) {
        let emptied = self.crash.is_none() && !(self.parts.is_empty() && self.trays.is_empty() && self.held.is_none());
        *self = Machine {
            travel: self.travel,
            axes: self.axes,
            faults: self.faults,
            placed: self.placed,
            binned: self.binned,
            taken: self.taken,
            next_id: self.next_id,
            emptied_t: if emptied { EMPTIED } else { 0.0 },
            ..Machine::new()
        };
    }

    /// Reports the machine as emptied, for a program that did not see it happen.
    pub fn tell_emptied(&mut self) {
        self.emptied_t = EMPTIED;
    }
}
