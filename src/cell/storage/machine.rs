//! Racks, conveyors, crane and fork, the totes on them, and the sensors.

use super::*;

const BELT_VEL: f64 = 400.0;
/// Totes that run up against each other keep this distance between their middles.
const NEXT: f64 = TOTE[1] + 10.0;
/// Free length behind a tote before the next one is put on the infeed.
const FEED_GAP: f64 = 60.0;
/// Where the fault makes a tote stick between the two infeed belts.
const SNAG: f64 = -1150.0;
/// The fork may stand this far beside the middle of a column, and a tote this far.
const FORK_PLAY: f64 = 60.0;
const TOTE_PLAY: f64 = (PITCH_X - POST - TOTE[0]) / 2.0;
/// A tote rests safely in a bin this far from its place, and on a conveyor this far.
const BIN_PLAY: f64 = 62.0;
const STATION_PLAY: f64 = 105.0;
/// A tote stays on the fork if its middle is this close to that of the fork.
const BALANCE: f64 = 110.0;
/// How far a slipping tote stays behind.
const SLIP: f64 = 120.0;
/// Beams at both sides of the carriage that see a tote or the fork sticking out.
const BARRIER: f64 = 360.0;
/// Height of the bin eyes above the fork, and what they can see of it in Y.
const EYE_HIGH: f64 = 60.0;
/// Kind of a tote that someone put there by hand; it has no code.
pub const STRANGE: u8 = 0;

const JAM: u32 = 1;
const NOBODY: u32 = 1 << 1;
const CENTRE_DEAD: u32 = 1 << 2;
const SLIPPERY: u32 = 1 << 3;
const EYE_BLIND: u32 = 1 << 4;
const EYE_STUCK: u32 = 1 << 5;
const LOAD_DEAD: u32 = 1 << 6;
const PICKUP_DEAD: u32 = 1 << 7;
const NO_CODE: u32 = 1 << 8;
const NO_SUPPLY: u32 = 1 << 9;

/// A tote. `x` is measured from the middle of the column, or of the fork while a tote is on
/// it. So is `y` in a bin (positive: too deep in Y) and on the fork; on a conveyor it
/// is the place in the world.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Load {
    pub id: u32,
    /// 1 to 3, or `STRANGE`.
    pub kind: u8,
    pub x: f64,
    pub y: f64,
}

/// Fields are read by the scene.
#[derive(Clone)]
pub struct Store {
    pub bins: [Option<Load>; BINS],
    /// Totes on the infeed and on the outfeed, the one that is furthest first.
    pub feed: Vec<Load>,
    pub exit: Vec<Load>,
    pub held: Option<Load>,
    /// Ways that the belts have run, in the order of the outputs.
    pub travel: [f64; 4],
    /// Axes as of the last step, and none before the first one.
    last: Option<[f64; 3]>,
    /// The fork was freed by hand from where it stood, and hits nothing until it is back.
    freed: bool,
    feed_t: f64,
    end_t: f64,
    chance: u32,
    next: u32,
    done: u32,
    pub crash: Option<&'static str>,
    pub faults: u32,
}

/// The crane in the world: column with the way beside it, top and middle of the fork.
#[derive(Clone, Copy)]
struct Crane {
    column: usize,
    aside: f64,
    top: f64,
    fork: f64,
}

impl Crane {
    fn at([x, z, fork]: [f64; 3]) -> Crane {
        let column = (x / PITCH_X).round().clamp(0.0, COLUMNS as f64 - 1.0);
        Crane { column: column as usize, aside: x - column * PITCH_X, top: Z0 + z, fork }
    }
}

fn overlap(a: [f64; 2], b: [f64; 2]) -> bool {
    a[0] < b[1] && b[0] < a[1]
}

/// Levels on one side of the aisle in a column.
fn levels(side: f64, column: usize) -> std::ops::Range<usize> {
    match (side > 0.0, column < NEAR_FIRST) {
        (true, _) => 0..LEVELS,
        (_, false) => 0..NEAR_LEVELS,
        _ => 1..2,
    }
}

/// Underside of the totes in a level.
fn shelf(level: usize) -> f64 {
    SHELF + PITCH_Z * level as f64
}

/// Top of the posts of a rack, or of the guides of a conveyor.
fn post_top(side: f64, column: usize) -> f64 {
    let top = shelf(levels(side, column).end - 1);
    top + if side < 0.0 && column < NEAR_FIRST { 120.0 } else { 300.0 }
}

fn is_station(side: f64, column: usize) -> bool {
    side < 0.0 && column < NEAR_FIRST
}

/// Number of the bin; not for the conveyors.
fn bin(side: f64, column: usize, level: usize) -> usize {
    if side > 0.0 { level * COLUMNS + column } else { FAR_BINS + level * NEAR_COLUMNS + column - NEAR_FIRST }
}

impl Store {
    pub fn new() -> Store {
        Store {
            bins: [None; BINS],
            feed: Vec::new(),
            exit: Vec::new(),
            held: None,
            travel: [0.0; 4],
            last: None,
            freed: false,
            feed_t: 1e3,
            end_t: 0.0,
            chance: 0x02F6_E2B1,
            next: 0,
            done: 0,
            crash: None,
            faults: 0,
        }
    }

    fn fault(&self, bit: u32) -> bool {
        self.faults & bit != 0
    }

    /// A number below `n` that looks random and is the same in every run.
    fn random(&mut self, n: usize) -> usize {
        self.chance ^= self.chance << 13;
        self.chance ^= self.chance >> 17;
        self.chance ^= self.chance << 5;
        self.chance as usize % n.max(1)
    }

    fn new_tote(&mut self, kind: u8, y: f64) -> Load {
        self.next = self.next.wrapping_add(1);
        Load { id: self.next, kind, x: 0.0, y }
    }

    fn fail(&mut self, text: &'static str) {
        self.crash.get_or_insert(text);
    }

    fn move_feed(&mut self, dt: f64, run: [bool; 2], every: f64) {
        self.feed_t += dt;
        let way = run.map(|on| if on { BELT_VEL * dt } else { 0.0 });
        let jam = self.fault(JAM);
        let mut end = -REACH;
        for t in &mut self.feed {
            let mut to = t.y + way[(t.y > BELT_SPLIT) as usize];
            if jam && t.y <= SNAG {
                to = to.min(SNAG);
            }
            t.y = to.min(end).max(t.y);
            end = t.y - NEXT;
        }
        let room = self.feed.last().is_none_or(|t| t.y >= OUTER + TOTE[1] + FEED_GAP);
        if room && self.feed_t >= every && !self.fault(NO_SUPPLY) {
            self.feed_t = 0.0;
            let kind = 1 + self.random(3) as u8;
            let t = self.new_tote(kind, OUTER);
            self.feed.push(t);
        }
    }

    fn move_exit(&mut self, dt: f64, run: [bool; 2], take: f64) {
        let way = run.map(|on| if on { BELT_VEL * dt } else { 0.0 });
        let mut end = OUTER;
        for t in &mut self.exit {
            t.y = (t.y - way[(t.y <= BELT_SPLIT) as usize]).max(end).min(t.y);
            end = t.y + NEXT;
        }
        let there = self.exit.first().is_some_and(|t| t.y <= OUTER + 5.0) && !self.fault(NOBODY);
        self.end_t = if there { self.end_t + dt } else { 0.0 };
        if self.end_t >= take {
            self.exit.remove(0);
            self.end_t = 0.0;
        }
    }

    /// What the fork and the tote on it run into, pick up and set down.
    fn handle(&mut self, old: Crane, now: Crane) {
        self.fork_in_rack(old, now);
        if self.crash.is_none() {
            self.tote_in_rack(old, now);
        }
        if self.crash.is_none() {
            self.meet_totes(old, now);
        }
        if self.crash.is_none() {
            self.set_down(old, now);
        }
    }

    fn fork_in_rack(&mut self, old: Crane, now: Crane) {
        if now.fork.abs() + FORK_HALF <= FACE {
            return;
        }
        let (side, inside) = (now.fork.signum(), old.fork.abs() + FORK_HALF > FACE);
        let body = [now.top - FORK_HIGH, now.top];
        let station = is_station(side, now.column);
        if now.aside.abs() > FORK_PLAY && body[0] < post_top(side, now.column) {
            self.fail(match (station, inside) {
                (true, true) => "Cẩu chạy ngang khi càng còn thò ra, càng đâm vào khung băng tải",
                (true, false) => "Càng thò ra lệch tâm băng tải, đâm vào khung băng tải",
                (_, true) => "Cẩu chạy ngang khi càng còn thò ra, càng đâm vào cột kệ",
                _ => "Càng thò ra lệch cột, đâm vào cột kệ",
            });
        } else if levels(side, now.column).any(|l| overlap(body, BEAM.map(|b| shelf(l) + b))) {
            self.fail(match (station, inside) {
                (true, true) => "Bàn nâng chạy khi càng còn thò ra, càng đâm vào khung băng tải",
                (true, false) => "Càng thò ra sai độ cao, đâm vào khung băng tải",
                (_, true) => "Bàn nâng chạy khi càng còn thò ra, càng đâm vào thanh ngang của kệ",
                _ => "Càng thò ra sai độ cao, đâm vào thanh ngang của kệ",
            });
        }
    }

    /// Sides of the held tote that stick into a rack.
    fn tote_side(&self, c: Crane) -> Option<f64> {
        let y = c.fork + self.held?.y;
        (y.abs() + TOTE[1] / 2.0 > FACE).then(|| y.signum())
    }

    fn tote_in_rack(&mut self, old: Crane, now: Crane) {
        let (Some(t), Some(side)) = (self.held, self.tote_side(now)) else { return };
        let body = [now.top, now.top + TOTE[2]];
        let slipped = now.fork.abs() + FORK_HALF <= FACE;
        if (now.aside + t.x).abs() > TOTE_PLAY && body[0] < post_top(side, now.column) {
            self.fail(match (slipped, self.tote_side(old).is_some()) {
                (true, _) => "Thùng nhô khỏi bàn nâng, đâm vào kệ khi cẩu chạy",
                (_, true) => "Cẩu chạy ngang khi thùng còn trong ô, thùng đâm vào cột kệ",
                _ => "Đưa thùng vào lệch cột, thùng đâm vào cột kệ",
            });
        } else if levels(side, now.column).any(|l| overlap(body, BEAM.map(|b| shelf(l) + b))) {
            self.fail(if slipped { "Thùng nhô khỏi bàn nâng, đâm vào kệ khi bàn nâng chạy" } else { "Thùng trên càng đâm vào thanh ngang của kệ" });
        }
    }

    /// Totes in the bins or on the conveyor in front of the fork.
    fn meet_totes(&mut self, old: Crane, now: Crane) {
        // The fork may stand on one side while a slipped tote sticks out on the other.
        for side in [1.0, -1.0] {
            let fork = [now.fork - FORK_HALF, now.fork + FORK_HALF];
            let station = is_station(side, now.column);
            let held = self.held.map(|t| [now.fork + t.y - TOTE[1] / 2.0, now.fork + t.y + TOTE[1] / 2.0]);
            for level in levels(side, now.column) {
                let z = shelf(level);
                let count = if station { self.belt(now.column).len() } else { 1 };
                for k in 0..count {
                    let found = if station { self.belt(now.column).get(k).copied() } else { self.bins[bin(side, now.column, level)] };
                    let Some(t) = found else { continue };
                    let y = if station { t.y } else { side * REACH + t.y };
                    let span = [y - TOTE[1] / 2.0, y + TOTE[1] / 2.0];
                    let body = [z, z + TOTE[2]];
                    if let Some(h) = held {
                        let hit = overlap(h, span) && overlap([now.top, now.top + TOTE[2]], body) || overlap(fork, span) && overlap([now.top - FORK_HIGH, now.top], body);
                        if hit {
                            self.fail(if station { "Thùng trên càng đâm vào thùng trên băng tải" } else { "Đưa thùng vào ô đã có thùng, hai thùng đâm vào nhau" });
                            return;
                        }
                        continue;
                    }
                    if !(overlap(fork, span) && overlap([now.top - FORK_HIGH, now.top], body)) {
                        continue;
                    }
                    let was_under = old.top <= z && old.top > z - PITCH_Z / 2.0 && overlap([old.fork - FORK_HALF, old.fork + FORK_HALF], span);
                    if !was_under {
                        self.fail("Càng đâm vào thùng");
                    } else if (now.fork - y).abs() > BALANCE {
                        self.fail("Nâng khi càng chưa vào giữa thùng, thùng bị lật");
                    } else {
                        self.held = Some(Load { x: t.x - now.aside, y: y - now.fork, ..t });
                        if station {
                            self.belt(now.column).remove(k);
                        } else {
                            self.bins[bin(side, now.column, level)] = None;
                        }
                    }
                    return;
                }
            }
        }
    }

    /// Totes on the conveyor in one of the first two columns.
    fn belt(&mut self, column: usize) -> &mut Vec<Load> {
        if column == 0 { &mut self.feed } else { &mut self.exit }
    }

    /// The tote rests on the shelf as soon as the fork is lower.
    fn set_down(&mut self, old: Crane, now: Crane) {
        let (Some(t), Some(side)) = (self.held, self.tote_side(now)) else { return };
        let Some(level) = levels(side, now.column).find(|&l| now.top < shelf(l) && now.top + TOTE[2] > shelf(l) - 30.0) else { return };
        let was_over = old.top >= shelf(level) && self.tote_side(old) == Some(side);
        let y = now.fork + t.y;
        let off = y - side * REACH;
        if now.fork.abs() + FORK_HALF <= FACE {
            self.fail("Thùng nhô khỏi bàn nâng, đâm vào kệ khi bàn nâng chạy");
        } else if !was_over {
            self.fail("Thùng trên càng đâm vào ke đỡ của ô vì vào quá thấp");
        } else if is_station(side, now.column) && off.abs() <= STATION_PLAY {
            let list = self.belt(now.column);
            let at = list.iter().position(|o| if now.column == 0 { o.y < y } else { o.y > y }).unwrap_or(list.len());
            list.insert(at, Load { x: 0.0, y, ..t });
            self.held = None;
            self.done = self.done.wrapping_add(1);
        } else if !is_station(side, now.column) && off.abs() <= BIN_PLAY {
            self.bins[bin(side, now.column, level)] = Some(Load { x: now.aside + t.x, y: off, ..t });
            self.held = None;
            self.done = self.done.wrapping_add(1);
        } else {
            self.fail("Hạ thùng khi chưa vào hết ô, thùng rơi xuống lối đi");
        }
    }

    /// A bin that nobody can reach because the crane stands before it.
    fn crane_there(&self, k: usize) -> bool {
        let (_, column, level) = place(k);
        let [x, z, _] = self.last.unwrap_or_default();
        (x - column as f64 * PITCH_X).abs() < PITCH_X / 2.0 && (Z0 + z - shelf(level)).abs() < PITCH_Z * 0.6
    }

    /// The eye of the carriage that looks to one side.
    fn sees(&self, c: Crane, x: f64, side: f64) -> bool {
        let z = c.top + EYE_HIGH;
        if (x - PLATE).abs() < 60.0 && (330.0..390.0).contains(&z) {
            return true;
        }
        if z > post_top(side, c.column) || x < -PITCH_X / 2.0 - POST / 2.0 {
            return false;
        }
        if c.aside.abs() > (PITCH_X - POST) / 2.0 {
            return !is_station(side, c.column); // a post
        }
        let before = |t: &Load| (c.aside - t.x).abs() < TOTE[0] / 2.0;
        levels(side, c.column).any(|l| {
            let high = (shelf(l)..shelf(l) + TOTE[2]).contains(&z);
            high && match (is_station(side, c.column), c.column) {
                (true, 0) => self.feed.iter().any(|t| t.y > -900.0 && before(t)),
                (true, _) => self.exit.iter().any(|t| t.y > -900.0 && before(t)),
                _ => self.bins[bin(side, c.column, l)].iter().any(before),
            }
        })
    }
}

impl Machine for Store {
    fn copy(&self) -> Box<dyn Machine> {
        Box::new(self.clone())
    }

    fn step(&mut self, dt: f64, out: Bits, axes: [f64; 3], r: &[f64]) {
        let axes = axes.map(|a| if a.is_finite() { a.clamp(-1e5, 1e5) } else { 0.0 });
        let run = [Out::FeedBelt, Out::PickBelt, Out::DropBelt, Out::ExitBelt].map(|o| out.output(o));
        for (t, on) in self.travel.iter_mut().zip(run) {
            *t += if on { BELT_VEL * dt } else { 0.0 };
        }
        self.move_feed(dt, [run[0], run[1]], r[set::Every]);
        self.move_exit(dt, [run[2], run[3]], r[set::TakeTime]);

        let last = self.last.replace(axes).unwrap_or(axes);
        let (old, now) = (Crane::at(last), Crane::at(axes));
        let back = old.fork.abs() - now.fork.abs();
        if self.fault(SLIPPERY)
            && back > 0.0
            && let Some(t) = &mut self.held
        {
            t.y = (t.y + old.fork.signum() * back * 0.4).clamp(-SLIP, SLIP);
        }
        self.freed &= now.fork.abs() + FORK_HALF > FACE;
        if !self.freed {
            self.handle(old, now);
        }
    }

    fn sensors(&self) -> Bits {
        let axes = self.last.unwrap_or_default();
        let c = Crane::at(axes);
        let half = TOTE[1] / 2.0;
        let at = |list: &[Load], y: f64| list.iter().find(|t| (t.y - y).abs() < half).copied();
        let pickup = at(&self.feed, -REACH + half - 20.0);
        let kind = if self.fault(NO_CODE) { 0 } else { pickup.map_or(0, |t| t.kind) };
        let above = (0..LEVELS).map(|l| c.top - shelf(l)).min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(1e3);
        let out = |y: f64| y.abs() + half > BARRIER;
        let eye = |side: f64| self.fault(EYE_STUCK) || !self.fault(EYE_BLIND) && self.last.is_some() && self.sees(c, axes[X], side);
        let mut b = Bits::default();
        for (i, on) in [
            (In::FeedReady, at(&self.feed, EYE_FEED).is_some()),
            (In::AtPickup, pickup.is_some() && !self.fault(PICKUP_DEAD)),
            (In::CodeA, kind & 1 != 0),
            (In::CodeB, kind & 2 != 0),
            (In::AtDrop, at(&self.exit, EYE_DROP).is_some()),
            (In::OutPassed, at(&self.exit, EYE_PASSED).is_some()),
            (In::AtExit, at(&self.exit, OUTER - half + 20.0).is_some()),
            (In::ToteOnFork, self.held.is_some() && !self.fault(LOAD_DEAD)),
            (In::ForkCentred, c.fork.abs() < 3.0 && !self.fault(CENTRE_DEAD)),
            (In::CarriageClear, !out(c.fork) && !self.held.is_some_and(|t| out(c.fork + t.y))),
            (In::BinFar, eye(1.0)),
            (In::BinNear, eye(-1.0)),
            (In::AtColumn, c.aside.abs() <= 8.0),
            (In::LevelLow, (above + 25.0).abs() <= 10.0),
            (In::LevelHigh, (above - 30.0).abs() <= 10.0),
        ] {
            b.set(i as u8, on);
        }
        b
    }

    fn crash(&self) -> Option<&'static str> {
        self.crash
    }

    fn clear(&mut self) {
        *self = Store { travel: self.travel, last: self.last, freed: true, chance: self.chance, next: self.next, done: self.done, faults: self.faults, ..Store::new() };
    }

    fn faults(&mut self) -> &mut u32 {
        &mut self.faults
    }

    fn act(&mut self, action: usize) {
        if self.crash.is_some() {
            return;
        }
        if action == 2 {
            if let Some(t) = &mut self.held {
                (t.x, t.y) = (0.0, 0.0);
            }
            return;
        }
        let list: Vec<usize> = (0..BINS).filter(|&k| self.bins[k].is_some() == (action == 1) && !self.crane_there(k)).collect();
        if !list.is_empty() {
            let k = list[self.random(list.len())];
            self.bins[k] = (action == 0).then(|| self.new_tote(STRANGE, 0.0));
        }
    }

    fn made(&self) -> u32 {
        self.done
    }
    fn draw(&self, c: &mut Scene, s: &Shown) {
        scene::draw(self, c, s);
    }
    fn names(&self, s: &Shown) -> Vec<(Point, &'static str)> {
        scene::names(self, s)
    }
}
