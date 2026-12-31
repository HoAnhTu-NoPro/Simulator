//! Pipe, line, saw, clamps, outfeed and their sensors.

use super::*;
use std::f64::consts::TAU;

/// The pipe comes out of the feeder here, passes the eye that sees its end, and is
/// pushed by the puller.
pub const FEEDER: f64 = -1950.0;
pub const LEFT_EYE: f64 = -1850.0;
pub const PULLER: f64 = -650.0;
/// Front of the pipe in the empty machine.
const FIRST: f64 = -420.0;

/// Seconds for a full stroke of the clamps and of the tilting table.
const CLAMP_TIME: f64 = 0.12;
const TILT_TIME: f64 = 0.35;
/// Seconds until the blade turns at full speed, and until it stands again.
const SPIN_UP: f64 = 1.5;
const SPIN_DOWN: f64 = 3.0;
/// Feed that a sharp and a worn blade can take, and that breaks any blade, in mm/s.
const SHARP: f64 = 200.0;
const WORN: f64 = 80.0;
const BREAKS: f64 = 350.0;
/// Below this the blade cuts into the bed of the clamps.
const BED: f64 = 205.0;
/// The clamps float this far on their springs before the pipe bends.
const FLOAT: f64 = 12.0;
/// Pieces on the rollers speed up and slow down by friction, in mm/s².
const FRICTION: f64 = 3000.0;
/// Time until a piece has rolled into the bin.
pub const ROLL_TIME: f64 = 0.5;
/// How far and how fast the chains carry a bundle out, in mm.
pub const BUNDLE_WAY: f64 = 900.0;
const BUNDLE_VEL: f64 = 450.0;
const BIN_ROOM: usize = 40;

/// A piece on the outfeed.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub tail: f64,
    pub len: f64,
    pub vel: f64,
    /// Within the tolerance.
    pub ok: bool,
}

impl Piece {
    pub fn front(&self) -> f64 {
        self.tail + self.len
    }
}

/// Fields are read by the scene and by the tests.
#[derive(Clone)]
pub struct Saw {
    /// Front of the pipe, and its end if the material has run out.
    pub front: f64,
    pub end: Option<f64>,
    pub dia: f64,
    pub line_vel: f64,
    set_vel: f64,
    acc: f64,
    time: f64,
    /// Way of the pipe and of the rollers, and angle of the blade.
    pub travel: f64,
    wheel: f64,
    pub rolled: f64,
    pub turn: f64,

    pub axes: [f64; 3],
    first: bool,
    car_vel: f64,
    /// Speed of the pipe against the carriage, and of the blade downwards, smoothed:
    /// the position of a drive may be half a millisecond old.
    differ: f64,
    down: f64,
    /// Clamps from 0 open to 1 closed. While they hold, the front is this far
    /// before the blade, and the pipe behind them has run ahead by `slip`.
    pub clamp: f64,
    held: Option<f64>,
    slip: f64,
    /// The pipe under the clamps is cut through.
    pub severed: bool,
    /// Speed of the blade from 0 to 1.
    pub spin: f64,
    motor: bool,
    pub cutting: bool,
    pub broken: bool,

    pub pieces: Vec<Piece>,
    /// Lengths of all pieces, for the tests.
    #[cfg(test)]
    pub lengths: Vec<f64>,
    tolerance: f64,
    length: f64,
    /// Tilting table from -1 (scrap) to 1 (bundle).
    pub tilt: f64,
    /// Pieces that roll off the table: seconds, piece, and whether to the bundle.
    pub rolling: Vec<(f64, Piece, bool)>,
    pub bin: Vec<Piece>,
    pub bin_way: f64,
    pub scrap: Vec<Piece>,

    pub made: u32,
    crash: Option<&'static str>,
    faults: u32,
}

const FAST_LINE: u32 = 0;
const WORN_BLADE: u32 = 1;
const BROKEN_BLADE: u32 = 2;
const CLAMP_STUCK: u32 = 3;
const EYE_DEAD: u32 = 4;
const EYE_DIRTY: u32 = 5;
const NO_PIPE: u32 = 6;
const MOTOR_TRIP: u32 = 7;
const WHEEL_STUCK: u32 = 8;
const END_EYE_DEAD: u32 = 9;

fn finite(v: f64, lo: f64, hi: f64) -> f64 {
    if v.is_finite() { v.clamp(lo, hi) } else { lo }
}

fn approach(v: f64, to: f64, by: f64) -> f64 {
    v + (to - v).clamp(-by, by)
}

impl Saw {
    pub fn new() -> Saw {
        Saw {
            front: FIRST,
            end: None,
            dia: 60.0,
            line_vel: 0.0,
            set_vel: 0.0,
            acc: 1000.0,
            time: 0.0,
            travel: 0.0,
            wheel: 0.0,
            rolled: 0.0,
            turn: 0.0,
            axes: [0.0; 3],
            first: true,
            car_vel: 0.0,
            differ: 0.0,
            down: 0.0,
            clamp: 0.0,
            held: None,
            slip: 0.0,
            severed: false,
            spin: 0.0,
            motor: false,
            cutting: false,
            broken: false,
            pieces: Vec::new(),
            #[cfg(test)]
            lengths: Vec::new(),
            tolerance: 1.0,
            length: 0.0,
            tilt: 0.0,
            rolling: Vec::new(),
            bin: Vec::new(),
            bin_way: 0.0,
            scrap: Vec::new(),
            made: 0,
            crash: None,
            faults: 0,
        }
    }

    fn fault(&self, k: u32) -> bool {
        self.faults >> k & 1 != 0
    }

    fn hit(&mut self, what: &'static str) {
        self.crash.get_or_insert(what);
    }

    /// The blade touches a pipe from this position on.
    pub fn contact(&self) -> f64 {
        BLADE_GAP - self.dia
    }

    pub fn eye_x(&self) -> f64 {
        EYE_ZERO + self.axes[2]
    }

    /// Pipe or piece at `x`.
    fn tube_at(&self, x: f64) -> bool {
        x < self.front && self.end.is_none_or(|e| x > e) || self.pieces.iter().any(|p| p.tail < x && x < p.front())
    }

    /// The puller moves the pipe. It never stops for the saw.
    fn move_line(&mut self, dt: f64, run: bool, r: &[f64]) {
        let want = finite(r[set::LineVel], 0.0, 2000.0);
        self.set_vel = if run && self.line_vel > 0.0 { approach(self.set_vel, want, LINE_DRIFT * dt) } else { want };
        if self.held.is_none() {
            self.acc = finite(r[set::SyncAcc], 10.0, 1e5);
        }
        // Slow waves of the speed, as from a puller with a worn roller.
        let mut wave = finite(r[set::SpeedWave], 0.0, 20.0) / 100.0;
        let mut fast = 1.0;
        if self.fault(FAST_LINE) {
            wave += 0.01;
            fast = 1.06;
        }
        let real = self.set_vel * (fast + wave * (0.7 * (TAU * self.time / 7.3).sin() + 0.3 * (TAU * self.time / 3.1).sin()));
        self.line_vel = approach(self.line_vel, if run { real } else { 0.0 }, self.acc * dt);

        if self.fault(NO_PIPE) {
            self.end.get_or_insert(FEEDER);
        } else {
            self.end = None; // the new pipe is welded to the old one
        }
        let driven = self.end.is_none_or(|e| e < PULLER);
        let way = if driven { self.line_vel * dt } else { 0.0 };
        if !driven {
            self.line_vel = 0.0;
        }
        self.travel += way;
        if let Some(e) = &mut self.end {
            *e += way;
        }
        if !self.fault(WHEEL_STUCK) {
            self.wheel += way * (1.0 + finite(r[set::WheelError], -50.0, 50.0) / 100.0);
        }
        if self.held.is_some() {
            self.slip += way;
        } else {
            self.front += way;
        }
    }

    fn move_clamp(&mut self, dt: f64, close: bool) {
        let to = if close && !self.fault(CLAMP_STUCK) { 1.0 } else { 0.0 };
        self.clamp = approach(self.clamp, to, dt / CLAMP_TIME);
        let x = self.axes[0];
        if self.clamp >= 0.95 && self.held.is_none() && self.tube_at(x - 100.0) {
            if self.differ.abs() > (0.06 * self.line_vel).max(15.0) {
                self.hit("Kẹp đóng khi bàn cưa chưa chạy cùng tốc độ với ống, hàm kẹp cào rách ống");
            }
            self.held = Some(self.front - x);
            self.slip = self.car_vel * dt; // `hold` takes this step off again
        } else if self.clamp < 0.9
            && let Some(ahead) = self.held.take()
        {
            if self.severed && self.axes[1] > self.contact() {
                self.hit("Kẹp mở khi lưỡi cưa còn ở trong ống, ống xô gãy lưỡi");
            }
            // The springs of the clamps let the pipe go to where it wants to be.
            self.front = x + ahead + self.slip - self.car_vel * dt;
            self.severed = false;
        }
    }

    /// The clamps carry the pipe along with the carriage.
    fn hold(&mut self, dt: f64) {
        let Some(ahead) = self.held else { return };
        let x = self.axes[0];
        self.slip -= self.car_vel * dt;
        self.front = x + ahead;
        if self.severed
            && let Some(p) = self.pieces.last_mut()
        {
            (p.tail, p.vel) = (x, self.car_vel);
        }
        if self.differ.abs() > (0.15 * self.line_vel).max(40.0) || self.slip.abs() > FLOAT {
            self.hit(if x > STROKE - 60.0 {
                "Bàn cưa chạy hết hành trình khi kẹp còn giữ ống, ống đẩy cong bàn cưa"
            } else if self.axes[1] > self.contact() {
                "Bàn cưa lệch tốc độ với ống khi lưỡi đang ở trong ống, lưỡi cưa gãy"
            } else {
                "Kẹp giữ ống mà bàn cưa chạy lệch tốc độ, ống bị kéo cong"
            });
        }
    }

    fn move_blade(&mut self, dt: f64, r: &[f64]) {
        let ([x, z, _], down) = (self.axes, self.down);
        self.broken |= self.fault(BROKEN_BLADE);
        if !self.fault(BROKEN_BLADE) && z < 5.0 {
            self.broken = false;
        }
        let running = self.motor && !self.fault(MOTOR_TRIP);
        let in_pipe = z > self.contact() && self.tube_at(x);
        self.cutting = in_pipe && down > 1.0 && self.spin > 0.1 && !self.broken;
        let load = if in_pipe && down > 0.0 { down / if self.fault(WORN_BLADE) { WORN } else { SHARP } } else { 0.0 };
        self.spin = if load > 1.0 {
            self.spin - (load - 1.0) * 3.0 * dt
        } else if running {
            self.spin + dt / SPIN_UP
        } else {
            self.spin - dt / SPIN_DOWN
        }
        .clamp(0.0, 1.0);
        self.turn = (self.turn - 40.0 * self.spin * dt).rem_euclid(TAU);

        if z > BED {
            self.hit("Lưỡi cưa xuống quá sâu, cắt vào bàn kẹp");
        }
        if in_pipe && self.clamp < 0.9 {
            self.hit("Lưỡi cưa chạm ống khi kẹp chưa giữ ống, ống xô gãy lưỡi");
        } else if in_pipe && down > BREAKS {
            self.hit("Lưỡi cưa ăn quá nhanh, gãy lưỡi");
        } else if in_pipe && down > 5.0 && self.spin < 0.5 {
            self.hit("Lưỡi cưa quay chưa đủ nhanh mà đã ấn vào ống, gãy lưỡi");
        }
        if in_pipe && z >= THROUGH && !self.broken && self.held.is_some() && !self.severed {
            let len = self.front - x;
            self.severed = true;
            let ok = (len - self.length).abs() <= self.tolerance;
            self.pieces.push(Piece { tail: x, len, vel: self.car_vel, ok });
            #[cfg(test)]
            self.lengths.push(len);
            self.held = Some(-KERF);
            self.front = x - KERF;
        }
        self.length = finite(r[set::Length], 1.0, 1e5);
        self.tolerance = finite(r[set::Tolerance], 0.0, 1e3) + 1e-9;
    }

    fn move_pieces(&mut self, dt: f64, run: bool, r: &[f64]) {
        let table = if run { finite(r[set::TableVel], 0.0, 5000.0) } else { 0.0 };
        self.rolled += table * dt;
        // The oldest piece is the first one.
        let held = self.severed && self.held.is_some();
        let n = self.pieces.len();
        let mut stop = TILT[1];
        for (i, p) in self.pieces.iter_mut().enumerate() {
            if held && i + 1 == n {
                break;
            }
            p.vel = approach(p.vel, table, FRICTION * dt);
            let to = p.front() + p.vel * dt;
            if to >= stop {
                p.vel = 0.0;
                p.tail = p.tail.max(stop - p.len);
            } else {
                p.tail += p.vel * dt;
            }
            stop = p.tail;
        }
        // What is slower than the pipe behind it gets pushed.
        let mut push = self.front;
        for p in self.pieces.iter_mut().rev() {
            if p.tail < push {
                p.tail = push;
                p.vel = p.vel.max(self.line_vel);
            }
            push = p.front();
        }
        if push > TILT[1] + 5.0 {
            self.hit(if self.pieces.is_empty() { "Ống ra mà không được cắt, đâm vào chặn cuối bàn ra" } else { "Ống mới đẩy các đoạn trước dồn vào chặn cuối bàn ra" });
        }
    }

    fn move_tilt(&mut self, dt: f64, good: bool, scrap: bool) {
        let to = match (good, scrap) {
            (true, false) => 1.0,
            (false, true) => -1.0,
            (false, false) => 0.0,
            _ => self.tilt,
        };
        self.tilt = approach(self.tilt, to, dt / TILT_TIME);
        if self.tilt.abs() > 0.05 {
            if self.front > TILT[0] {
                self.hit("Máng lật nâng trúng ống đang ra");
            }
            if self.pieces.iter().any(|p| p.front() > TILT[0] && (p.front() < TILT[1] - 25.0 || p.vel > 50.0)) {
                self.hit("Đoạn ống đang chạy đâm vào máng lật");
            }
        }
        if self.tilt.abs() >= 0.6
            && let Some(i) = self.pieces.iter().position(|p| p.front() >= TILT[1] - 25.0)
        {
            let p = self.pieces.remove(i);
            self.rolling.push((0.0, p, self.tilt > 0.0));
        }
        for p in &mut self.rolling {
            p.0 += dt;
        }
        while self.rolling.first().is_some_and(|p| p.0 >= ROLL_TIME) {
            let (_, p, to_bin) = self.rolling.remove(0);
            if !to_bin {
                self.scrap.push(p);
                if self.scrap.len() > 12 {
                    self.scrap.remove(0);
                }
                continue;
            }
            if self.bin_way > 0.0 {
                self.hit("Ống rơi xuống khi bó đang đi ra khỏi máng");
            }
            self.bin.push(p);
            self.made += p.ok as u32;
            if self.bin.len() > BIN_ROOM {
                self.hit("Máng bó đầy tràn, ống rơi ra ngoài");
            }
        }
    }

    fn move_bundle(&mut self, dt: f64, run: bool) {
        if run && !self.bin.is_empty() {
            self.bin_way += BUNDLE_VEL * dt;
            if self.bin_way >= BUNDLE_WAY {
                self.bin.clear();
                self.bin_way = 0.0;
            }
        }
    }
}

impl Machine for Saw {
    fn copy(&self) -> Box<dyn Machine> {
        Box::new(self.clone())
    }

    fn step(&mut self, dt: f64, out: Bits, axes: [f64; 3], r: &[f64]) {
        let dt = finite(dt, 1e-4, 0.1);
        let on = |o: Out| out.output(o);
        self.time += dt;
        let old = self.axes;
        for (a, v) in self.axes.iter_mut().zip(axes) {
            if v.is_finite() {
                *a = v.clamp(-1e4, 1e4);
            }
        }
        let mut down = (self.axes[1] - old[1]) / dt;
        self.car_vel = (self.axes[0] - old[0]) / dt;
        if std::mem::take(&mut self.first) {
            (self.car_vel, down) = (0.0, 0.0);
        }
        self.down += 0.3 * (down - self.down);
        self.motor = on(Out::SawMotor);
        // Another pipe is put in while the line stands and nothing touches it.
        let dia = finite(r[set::PipeDia], 1.0, 150.0);
        if self.line_vel == 0.0 && self.clamp == 0.0 && self.axes[1] < BLADE_GAP - dia.max(self.dia) {
            self.dia = dia;
        }
        self.move_line(dt, on(Out::LineRun), r);
        self.differ += 0.3 * (self.line_vel - self.car_vel - self.differ);
        self.move_clamp(dt, on(Out::ClampClose));
        self.hold(dt);
        self.move_blade(dt, r);
        self.move_pieces(dt, on(Out::Rollers), r);
        self.move_tilt(dt, on(Out::TiltGood), on(Out::TiltScrap));
        self.move_bundle(dt, on(Out::BundleOut));
        if self.axes[0] + NOSE > self.eye_x() - 15.0 {
            self.hit("Bàn cưa đâm vào mắt đo chiều dài");
        }
    }

    fn sensors(&self) -> Bits {
        let mut b = Bits::default();
        let mut put = |i: In, v: bool| b.set(i as u8, v);
        put(In::PipeLeft, self.end.is_none_or(|e| e < LEFT_EYE));
        put(In::PipeAtSaw, self.tube_at(SAW_EYE));
        put(In::WheelPulse, (self.wheel / PULSE).rem_euclid(2.0) >= 1.0);
        put(In::ClampOpen, self.clamp <= 0.02);
        put(In::ClampClosed, self.clamp >= 0.98 && self.held.is_some());
        put(In::SawAtSpeed, self.spin > 0.92);
        put(In::SawMotorOk, !self.fault(MOTOR_TRIP));
        put(In::BladeWhole, self.axes[1] < 5.0 && !self.broken && !self.fault(BROKEN_BLADE));
        put(In::LengthEye, self.fault(EYE_DIRTY) || !self.fault(EYE_DEAD) && self.tube_at(self.eye_x()));
        put(In::TiltEntry, self.tube_at(TILT_EYE));
        let last = self.pieces.first().filter(|p| p.front() > TILT[1] - 15.0);
        put(In::PieceAtEnd, last.is_some() && !self.fault(END_EYE_DEAD));
        put(In::LengthOk, last.is_some_and(|p| p.vel == 0.0 && p.ok));
        put(In::TiltHome, self.tilt.abs() < 0.02);
        put(In::TiltDown, self.tilt.abs() > 0.98);
        put(In::BinEmpty, self.bin.is_empty());
        b
    }

    fn crash(&self) -> Option<&'static str> {
        self.crash
    }
    fn clear(&mut self) {
        *self = Saw { faults: self.faults, made: self.made, dia: self.dia, time: self.time, axes: self.axes, spin: self.spin, ..Saw::new() };
    }
    fn faults(&mut self) -> &mut u32 {
        &mut self.faults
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
