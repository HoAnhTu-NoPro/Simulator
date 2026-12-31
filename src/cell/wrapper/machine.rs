//! Pallets, conveyors, turntable, press plate, film with its clamp and cutter, and
//! the sensors.

use super::*;

/// Speed and acceleration of all driven rollers.
const ROLL_VEL: f64 = 350.0;
const ROLL_ACC: f64 = 1800.0;
/// Where a new pallet is set down, by its middle, and how far the way must be free.
const SPAWN: f64 = -2250.0;
const SPAWN_FREE: f64 = -850.0;
/// Eyes along X.
pub const EYE_WAIT: f64 = -1000.0;
/// A pallet that runs on by mistake still stops before the way of the table.
pub const EYE_IN: f64 = -920.0;
pub const EYE_LOAD: f64 = -1250.0;
const EYE_ON: f64 = 565.0;
pub const EYE_GAP: f64 = 880.0;
pub const EYE_OUT: f64 = 2400.0;
/// The end stop of the outfeed.
pub const OUT_STOP: f64 = 2570.0;
/// Farthest reach of things that turn with the table.
const SWEEP: f64 = 850.0;
/// A pallet this near to the middle turns with the table.
pub const CENTRED: f64 = 60.0;
/// Degrees from home at which the home switch lets go, and at which a pallet jams.
const HOME: f64 = 1.5;
const JAM: f64 = 3.0;
/// The plate hangs on springs: way until its switch closes, and until it crushes.
const TOUCH: f64 = 5.0;
const CRUSH: f64 = 80.0;
pub const PLATE: f64 = 300.0;
/// Faster than this in degrees per second a load needs the plate.
const TUMBLE: f64 = 25.0;

/// Full strokes per second of clamp, cutter arm and wiper arm.
const CYLINDER: [f64; 3] = [1.0 / 0.4, 1.0 / 0.6, 1.0 / 0.6];
/// Seconds until the wire cuts.
const HEAT: f64 = 0.8;
/// The clamp reaches the film if its lower edge is not higher than this.
const CLAMP_REACH: f64 = 250.0;

/// The film on a load is counted in cells of this height and of this many degrees.
pub const BAND: f64 = 25.0;
pub const BANDS: usize = 96;
pub const SECTORS: usize = 24;
const SECTOR: f64 = 360.0 / SECTORS as f64;
/// Length of film around a load in m.
const AROUND: f64 = 4.28;
/// The film touches the load this far ahead of the mast in the way of the turn.
const AHEAD: f64 = 45.0;
/// Height up to which a load needs the layers of the foot.
const FOOT_ZONE: f64 = 300.0;
/// Force in N that tears the film, for up to 200 % stretch.
const STRENGTH: f64 = 300.0;
/// Force in N for each degree per second squared, as the roll must follow, and at
/// 12 turns per minute from the corners of the load.
const INERTIA: f64 = 0.68;
const CORNERS: f64 = 8.0;
/// Film that is slacker than this does not count as a layer.
const SLACK: f64 = 20.0;
/// Degrees that the table may turn while the film unit stands, and may turn back.
const STARVE: f64 = 15.0;
const UNWIND: f64 = 45.0;
/// One turn on top of itself holds the film without the clamp.
const GRIP: f64 = 360.0;

/// Bits of the simulated faults, in the order of `Spec::faults`.
#[derive(Clone, Copy)]
#[repr(u8)]
pub enum Fault {
    Tear,
    RollEmpty,
    NoWarning,
    ClampSlips,
    High,
    Shift,
    TopDead,
    TopStuck,
    OnDead,
    GapDead,
    WaitDead,
    NearDead,
    TouchDead,
    NoAir,
    WireCold,
    NoPallets,
}

#[derive(Clone)]
pub struct Load {
    /// Middle of the pallet along X.
    pub x: f64,
    /// Top above the rollers.
    pub height: f64,
    /// The load stands this far aside on its pallet, along Y.
    pub shift: f64,
    /// Layers of film: `BANDS` for each sector. The sectors count against the clock
    /// from the X axis of the pallet.
    pub film: Vec<u8>,
    /// The end of the film hangs loose.
    pub tail: bool,
    /// What the camera says.
    pub good: Option<bool>,
}

impl Load {
    fn covers(&self, x: f64) -> bool {
        (self.x - x).abs() < PALLET[0] / 2.0
    }
    /// Layers at the thinnest place of a band.
    pub fn layers(&self, band: usize) -> u8 {
        self.film.iter().skip(band).step_by(BANDS).copied().min().unwrap_or(0)
    }
    /// The film reaches from the foot to the top without a gap.
    fn judge(&self, layers: f64, foot: f64) -> bool {
        let need = |z: f64| if z < FOOT_ZONE { foot.max(layers) } else { layers };
        let middle = |b: usize| (b as f64 + 0.5) * BAND;
        #[cfg(test)]
        eprintln!("JUDGE {} {:?}", self.tail, (0..40).map(|b| self.layers(b)).collect::<Vec<_>>());
        !self.tail && (0..BANDS).take_while(|b| middle(*b) < self.height).all(|b| self.layers(b) as f64 >= need(middle(b)).round())
    }
}

/// The film between the carriage and the load.
#[derive(Clone)]
pub struct Web {
    /// FALSE once it tore or slipped away; somebody has to thread it again.
    pub whole: bool,
    /// The clamp holds the beginning of the film.
    pub begin: bool,
    /// The clamp holds the film between carriage and load, ready to be cut.
    pub caught: bool,
    /// Somebody stuck the film onto a load that is wrapped in part.
    stuck: bool,
    /// Angle of the table where the film began, the way it turns, and how far it came.
    from: f64,
    pub way: f64,
    pub reach: f64,
}

impl Web {
    fn new() -> Web {
        Web { whole: true, begin: true, caught: false, stuck: false, from: 0.0, way: 0.0, reach: 0.0 }
    }
    /// The load holds the film by itself.
    pub fn grips(&self) -> bool {
        self.whole && (self.stuck || self.reach >= GRIP)
    }
}

/// Fields are read by the scene.
#[derive(Clone)]
pub struct Wrapper {
    pub loads: Vec<Load>,
    pub web: Web,
    /// m of film on the roll, and on a new one.
    pub roll: f64,
    pub full: f64,
    /// Pull of the film in N.
    pub pull: f64,
    /// Clamp open, cutter arm out, wiper out, from 0 to 1.
    pub cylinders: [f64; 3],
    pub heat: f64,
    /// Ways of the rollers of infeed, table and outfeed, and their speeds.
    pub travel: [f64; 3],
    speed: [f64; 3],
    pub axes: [f64; 3],
    /// Speed of the table in degrees per second.
    pub turning: f64,
    starve: f64,
    fresh: bool,
    wait: f64,
    stand: f64,
    number: u32,
    made: u32,
    crash: Option<&'static str>,
    faults: u32,
}

/// Degrees to the nearest home position.
pub fn off_home(angle: f64) -> f64 {
    angle - (angle / 360.0).round() * 360.0
}

/// 0 to 1, looks random and is the same each time.
fn random(n: u32) -> f64 {
    let mut x = (n as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ x >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ x >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ x >> 31) % 1000) as f64 / 999.0
}

impl Wrapper {
    pub fn new() -> Wrapper {
        Wrapper {
            loads: Vec::new(),
            web: Web::new(),
            roll: SPEC.entries[set::Roll].default,
            full: SPEC.entries[set::Roll].default,
            pull: 0.0,
            cylinders: [0.0; 3],
            heat: 0.0,
            travel: [0.0; 3],
            speed: [0.0; 3],
            axes: [0.0; 3],
            turning: 0.0,
            starve: 0.0,
            fresh: true,
            wait: 1e3,
            stand: 0.0,
            number: 0,
            made: 0,
            crash: None,
            faults: 0,
        }
    }

    pub fn has(&self, f: Fault) -> bool {
        self.faults >> f as u8 & 1 != 0
    }

    fn fail(&mut self, text: &'static str) {
        self.crash.get_or_insert(text);
    }

    /// Way of the film at the rollers of the carriage in mm, to turn them in the picture.
    pub fn travel_of_film(&self) -> f64 {
        self.full.max(self.roll) * 1000.0 - self.roll * 1000.0
    }

    /// The load that turns with the table.
    pub fn on_table(&self) -> Option<&Load> {
        self.loads.iter().find(|l| l.x.abs() <= CENTRED)
    }

    /// Underside of the plate above the rollers.
    fn plate(&self) -> f64 {
        PRESS_TOP - self.axes[PRESS]
    }

    /// How deep the plate is in the load below it; less than 0 is a gap.
    fn depth(&self) -> Option<f64> {
        self.loads.iter().filter(|l| l.x.abs() < PALLET[0] / 2.0 + PLATE).map(|l| l.height - self.plate()).max_by(f64::total_cmp)
    }

    fn move_rollers(&mut self, dt: f64, out: Bits, r: &[f64]) {
        for (k, o) in [Out::InfeedRun, Out::TableRun, Out::OutfeedRun].into_iter().enumerate() {
            let to = if out.output(o) { ROLL_VEL } else { 0.0 };
            self.speed[k] += (to - self.speed[k]).clamp(-ROLL_ACC * dt, ROLL_ACC * dt);
            self.travel[k] += self.speed[k] * dt;
        }
        let depth = self.depth();
        self.loads.sort_by(|a, b| b.x.total_cmp(&a.x));
        let (mut end, mut last) = (OUT_STOP - PALLET[0] / 2.0, true);
        let mut crash = None;
        for l in &mut self.loads {
            // The rollers below the greater part of the pallet move it.
            let part = [INFEED, [-BED, BED], OUTFEED].map(|[a, b]| (l.x + PALLET[0] / 2.0).min(b) - (l.x - PALLET[0] / 2.0).max(a));
            let k = (0..3).max_by(|a, b| part[*a].total_cmp(&part[*b])).unwrap_or(0);
            let (old, mut to) = (l.x, l.x + self.speed[k] * dt);
            if to > end {
                if !last {
                    crash = Some("Hai pallet đâm vào nhau");
                }
                to = end.max(old);
            }
            l.x = to;
            if to > old {
                let below = PALLET[0] / 2.0 + PLATE;
                if old <= -below && to > -below && l.height > PRESS_TOP - self.axes[PRESS] {
                    crash = Some("Tải đâm vào tấm ép");
                } else if to.abs() < below && self.speed[k] > 5.0 && depth.is_some_and(|d| d > 0.0) {
                    crash = Some("Pallet bị kéo đi khi tấm ép còn ép trên tải");
                }
            }
            (end, last) = (l.x - PALLET[0], false);
        }
        if let Some(c) = crash {
            self.fail(c);
        }

        self.wait += dt;
        let free = self.loads.last().is_none_or(|l| l.x > SPAWN_FREE);
        if free && self.wait >= r[set::Every] && !self.has(Fault::NoPallets) {
            self.wait = 0.0;
            self.number = self.number.wrapping_add(1);
            let (a, b) = (r[set::LoadLow].min(r[set::LoadHigh]), r[set::LoadLow].max(r[set::LoadHigh]));
            let height = if self.has(Fault::High) { 2300.0 } else { ((a + (b - a) * random(self.number)) / 10.0).round() * 10.0 };
            let shift = if self.has(Fault::Shift) { 130.0 } else { 0.0 };
            self.loads.push(Load { x: SPAWN, height, shift, film: vec![0; BANDS * SECTORS], tail: false, good: None });
        }
        // The camera looks at a pallet that has left the table, and the forklift
        // takes it once it stands at the end.
        let mut made = 0;
        for l in &mut self.loads {
            if l.good.is_none() && l.x - PALLET[0] / 2.0 > EYE_GAP {
                l.good = Some(l.judge(r[set::Layers], r[set::FootLayers]));
                made += 1;
            }
        }
        self.made = self.made.wrapping_add(made);
        let there = self.loads.first().is_some_and(|l| l.covers(EYE_OUT) && l.x - PALLET[0] / 2.0 > EYE_GAP) && self.speed[2] == 0.0;
        self.stand = if there { self.stand + dt } else { 0.0 };
        if self.stand > r[set::Take] {
            self.loads.remove(0);
            self.stand = 0.0;
        }
    }

    fn move_cylinders(&mut self, dt: f64, out: Bits) {
        if !self.has(Fault::NoAir) {
            for ((c, o), rate) in self.cylinders.iter_mut().zip([Out::ClampOpen, Out::Cutter, Out::Wiper]).zip(CYLINDER) {
                *c = (*c + if out.output(o) { rate * dt } else { -rate * dt }).clamp(0.0, 1.0);
            }
        }
        let hot = out.output(Out::WireHeat) && !self.has(Fault::WireCold);
        self.heat = (self.heat + if hot { dt / HEAT } else { -dt / HEAT }).clamp(0.0, 1.0);
    }

    /// What must not happen with the table, the plate and the arms.
    fn collide(&mut self) {
        let off = off_home(self.axes[TABLE]).abs();
        let turns = self.turning.abs() > 2.0;
        if off > JAM {
            // A pallet that is not in the middle reaches into the way of the table.
            if self.loads.iter().any(|l| l.x.abs() > CENTRED && l.x.abs() - PALLET[0] / 2.0 < SWEEP) {
                self.fail(if turns { "Bàn xoay quay khi pallet còn vắt ngang khe" } else { "Pallet lăn vào bàn xoay đang lệch góc" });
            }
            if self.on_table().is_some() && self.speed[1] > 20.0 {
                self.fail("Con lăn bàn xoay chạy khi bàn lệch góc nhận");
            }
            if self.on_table().is_some_and(|l| (PALLET[0] / 2.0).hypot(PALLET[1] / 2.0 - 20.0 + l.shift) > SWEEP) {
                self.fail("Tải lệch quệt vào kẹp màng");
            }
        }
        if turns && self.cylinders[1].max(self.cylinders[2]) > 0.1 {
            self.fail("Bàn xoay quay khi tay cắt hoặc tay gạt còn vươn ra");
        }
        let depth = self.depth();
        if depth.is_some_and(|d| d > CRUSH) {
            self.fail("Tấm ép xuống quá sâu, làm bẹp tải");
        }
        if self.on_table().is_some() && self.turning.abs() > TUMBLE && depth.is_none_or(|d| d <= 0.0) {
            self.fail("Tải đổ vì bàn xoay quay nhanh khi chưa ép");
        }
        // The film ties the load to the carriage or to the clamp.
        let tied = self.web.grips() || self.web.begin && self.web.reach > 30.0;
        if tied && self.web.whole && self.loads.iter().any(|l| l.x > CENTRED && l.x - PALLET[0] / 2.0 < BED) {
            self.fail("Pallet đi ra khi màng chưa cắt hoặc còn trong kẹp");
        }
    }

    fn tear(&mut self) {
        self.web = Web { whole: false, begin: false, ..Web::new() };
    }

    fn run_film(&mut self, dt: f64, out: Bits, r: &[f64], turned: f64, speed_up: f64) {
        self.full = r[set::Roll];
        if self.fresh {
            self.roll = self.full;
            self.fresh = false;
        }
        if self.has(Fault::RollEmpty) {
            self.roll = self.roll.min(12.0);
        }
        let [open, cut, wipe] = self.cylinders;
        let angle = self.axes[TABLE];
        let home = off_home(angle).abs() < JAM;
        if wipe >= 1.0 && home && let Some(l) = self.loads.iter_mut().find(|l| l.x.abs() <= CENTRED) {
            l.tail = false;
        }
        if !self.web.whole {
            self.pull = 0.0;
            return;
        }
        if open > 0.5 {
            self.web.caught = false;
            self.web.begin = false;
            if !self.web.grips() {
                return self.tear();
            }
        } else if open <= 0.0 && self.web.grips() && !self.web.begin && home && self.axes[CARRIAGE] <= CLAMP_REACH {
            self.web.caught = true;
        }
        let tension = r[set::Tension];
        let Some(at) = self.loads.iter().position(|l| l.x.abs() <= CENTRED) else {
            // Without a load the film only hangs between carriage and clamp.
            if !self.web.begin {
                return self.tear();
            }
            self.web = Web { from: angle, ..Web::new() };
            self.pull = tension * 0.3;
            return;
        };
        if cut >= 1.0 && self.heat >= 1.0 && self.web.grips() {
            let held = self.web.caught && !self.has(Fault::ClampSlips);
            self.loads[at].tail = true;
            if !held {
                return self.tear();
            }
            self.web = Web { from: angle, ..Web::new() };
        }
        if self.has(Fault::ClampSlips) && !self.web.grips() && (angle - self.web.from).abs() > 10.0 {
            return self.tear();
        }

        // How far the film came around the load.
        if self.web.way == 0.0 && (angle - self.web.from).abs() > 1.0 {
            self.web.way = (angle - self.web.from).signum();
        }
        let now = (angle - self.web.from) * self.web.way;
        if now < self.web.reach - UNWIND {
            return self.tear();
        }
        self.starve = if out.output(Out::FilmFeed) { 0.0 } else { self.starve + turned.abs() };
        if self.starve > STARVE {
            return self.tear();
        }
        let force = tension + INERTIA * speed_up * self.web.way + CORNERS * (self.turning / 72.0).powi(2);
        self.pull += (force.max(0.0) - self.pull) * (dt / 0.05).min(1.0);
        if self.pull > STRENGTH - 1.5 * (r[set::Stretch] - 200.0).max(0.0) || self.has(Fault::Tear) && self.web.reach > 4.0 * 360.0 {
            return self.tear();
        }
        if now <= self.web.reach {
            return;
        }
        // It lies on the load where it touches now.
        let (first, last) = ((self.web.reach / SECTOR).floor() as i64 + 1, (now / SECTOR).floor() as i64);
        for k in first..=last {
            let angle = -90.0 + self.web.way * (AHEAD - (k as f64 - 0.5) * SECTOR) - self.web.from;
            let sector = (angle.rem_euclid(360.0) / SECTOR) as usize % SECTORS;
            if self.pull < SLACK {
                continue;
            }
            for b in 0..BANDS {
                let z = (b as f64 + 0.5) * BAND;
                if z > self.axes[CARRIAGE] && z < self.axes[CARRIAGE] + FILM {
                    let cell = &mut self.loads[at].film[sector * BANDS + b];
                    *cell = cell.saturating_add(1);
                }
            }
        }
        self.roll -= (now - self.web.reach) / 360.0 * AROUND / (1.0 + r[set::Stretch] / 100.0);
        self.web.reach = now;
        if self.roll <= 0.0 {
            self.roll = 0.0;
            self.tear();
        }
    }

    /// Somebody puts the end of the film into the clamp, or sticks it onto a load
    /// that has film already.
    fn thread(&mut self) {
        if self.roll <= 0.0 || self.web.whole || self.turning.abs() > 1.0 {
            return;
        }
        let stuck = self.on_table().is_some_and(|l| l.film.iter().any(|n| *n > 1));
        if stuck || self.cylinders[0] < 0.5 {
            self.web = Web { stuck, begin: !stuck, from: self.axes[TABLE], ..Web::new() };
            self.starve = 0.0;
        }
    }
}

impl Machine for Wrapper {
    fn copy(&self) -> Box<dyn Machine> {
        Box::new(self.clone())
    }

    fn step(&mut self, dt: f64, out: Bits, axes: [f64; 3], r: &[f64]) {
        let dt = dt.max(1e-4);
        let old = std::mem::replace(&mut self.axes, axes);
        // After power on the first position is no motion.
        let turned = if self.fresh { 0.0 } else { axes[TABLE] - old[TABLE] };
        let speed = self.turning + (turned / dt - self.turning) * (dt / 0.03).min(1.0);
        let speed_up = (speed - self.turning) / dt;
        self.turning = speed;
        self.move_rollers(dt, out, r);
        self.move_cylinders(dt, out);
        self.collide();
        self.run_film(dt, out, r, turned, speed_up);
    }

    fn sensors(&self) -> Bits {
        let mut b = Bits::default();
        let seen = |x: f64| self.loads.iter().any(|l| l.covers(x));
        let waiting = self.loads.iter().find(|l| l.covers(EYE_LOAD));
        let gap = |x: f64| !seen(x) && !self.has(Fault::GapDead);
        let last = self.loads.iter().find(|l| l.x - PALLET[0] / 2.0 > EYE_GAP);
        let eye = self.axes[CARRIAGE] + EYE_UP;
        let depth = self.depth();
        let [open, cut, wipe] = self.cylinders;
        for (i, on) in [
            (In::PalletWait, seen(EYE_WAIT) && !self.has(Fault::WaitDead)),
            (In::TooHigh, waiting.is_some_and(|l| l.height > TOO_HIGH)),
            (In::Shifted, waiting.is_some_and(|l| l.shift.abs() > 40.0)),
            (In::GapInFree, gap(EYE_IN)),
            (In::PalletOn, seen(EYE_ON) && self.loads.iter().any(|l| l.x < BED && l.covers(EYE_ON)) && !self.has(Fault::OnDead)),
            (In::GapOutFree, gap(EYE_GAP)),
            (In::OutFree, !seen(EYE_OUT)),
            (In::WrapOk, last.is_some_and(|l| l.good == Some(true))),
            (In::TableHome, off_home(self.axes[TABLE]).abs() < HOME),
            (In::ClampOpened, open >= 1.0),
            (In::ClampShut, open <= 0.0),
            (In::CutOut, cut >= 1.0),
            (In::CutHome, cut <= 0.0),
            (In::WireHot, self.heat >= 1.0),
            (In::WipeOut, wipe >= 1.0),
            (In::WipeHome, wipe <= 0.0),
            (In::LoadTop, self.has(Fault::TopStuck) || self.on_table().is_some_and(|l| l.height > eye) && !self.has(Fault::TopDead)),
            (In::PressNear, depth.is_some_and(|d| d > -NEAR) && !self.has(Fault::NearDead)),
            (In::PressOn, depth.is_some_and(|d| d >= TOUCH) && !self.has(Fault::TouchDead)),
            (In::FilmOk, self.web.whole),
            (In::FilmLow, self.roll < LOW && !self.has(Fault::NoWarning)),
        ] {
            b.set(i as u8, on);
        }
        b
    }

    fn crash(&self) -> Option<&'static str> {
        self.crash
    }

    fn clear(&mut self) {
        let roll = if self.roll < LOW { self.full } else { self.roll };
        *self = Wrapper {
            web: Web { from: self.axes[TABLE], ..Web::new() },
            roll,
            full: self.full,
            travel: self.travel,
            axes: self.axes,
            fresh: self.fresh,
            number: self.number,
            made: self.made,
            faults: self.faults,
            wait: 0.0,
            ..Wrapper::new()
        };
    }

    fn faults(&mut self) -> &mut u32 {
        &mut self.faults
    }

    fn act(&mut self, action: usize) {
        match action {
            0 if self.turning.abs() <= 1.0 => {
                self.roll = self.full;
                self.thread();
            }
            1 => self.thread(),
            2 => {
                for l in self.loads.iter_mut().filter(|l| l.x + PALLET[0] / 2.0 < -SWEEP) {
                    l.shift = 0.0;
                    l.height = l.height.min(1800.0);
                }
            }
            _ => {}
        }
    }

    fn made(&self) -> u32 {
        self.made
    }
    fn draw(&self, c: &mut Scene, s: &Shown) {
        scene::draw(self, c, s);
    }
    fn names(&self, s: &Shown) -> Vec<(Point, &'static str)> {
        scene::names(self, s)
    }
}
