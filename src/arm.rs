//! An articulated robot arm with six joints and a spherical wrist. Lengths in
//! mm, angles in degrees. The PLC block FB_TayMay6Truc uses the same formulas.
//!
//! With all joints at zero the upper arm stands upright and the forearm points
//! forward along X. J1 turns about the vertical, J2, J3 and J5 pitch, and
//! positive angles lean forward and down. J4 and J6 roll about the forearm and
//! the tool.

use crate::path::{Path, PathError, Point, Shape, cross, dot, size, sub};
use serde::{Deserialize, Serialize};

pub const JOINTS: usize = 6;
pub type Joints = [f64; JOINTS];
/// Position X, Y, Z and orientation A, B, C: turns about Z, then Y, then X.
/// The tool points along its own Z.
pub type Pose = [f64; 6];
/// Columns: the axes of a frame.
type Frame = [Point; 3];

/// Points at which a path is checked before it starts.
const CHECKS: usize = 200;
/// Closer than this to a stretched wrist, J4 and J6 would spin.
const WRIST_MARGIN: f64 = 0.0175;
/// Smallest distance of the wrist from the axis of J1, in mm.
const SHOULDER_MARGIN: f64 = 10.0;
/// A joint that turns more than this between two checks has changed its branch.
const JUMP: f64 = 30.0;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Arm {
    /// Height of the axis of J2 above the floor.
    pub base: f64,
    /// From the axis of J1 forward to that of J2.
    pub shoulder: f64,
    pub upper: f64,
    /// From the axis of J3 up to that of J4.
    pub elbow: f64,
    pub fore: f64,
    /// From the axis of J5 to the tip of the tool.
    pub tool: f64,
}

impl Default for Arm {
    fn default() -> Self {
        Arm { base: 450.0, shoulder: 150.0, upper: 600.0, elbow: 100.0, fore: 640.0, tool: 200.0 }
    }
}

fn turn(axis: usize, degrees: f64, v: Point) -> Point {
    let (s, c) = degrees.to_radians().sin_cos();
    let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut r = v;
    r[i] = c * v[i] - s * v[j];
    r[j] = s * v[i] + c * v[j];
    r
}

fn add(p: Point, f: &Frame, v: Point) -> Point {
    [0, 1, 2].map(|i| p[i] + f[0][i] * v[0] + f[1][i] * v[1] + f[2][i] * v[2])
}

const WORLD: Frame = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// `f` after a turn about its own axis.
fn rotated(f: &Frame, axis: usize, degrees: f64) -> Frame {
    WORLD.map(|v| add([0.0; 3], f, turn(axis, degrees, v)))
}

/// The angle of the same direction that is nearest to `to`.
fn near(a: f64, to: f64) -> f64 {
    a + ((to - a) / 360.0).round() * 360.0
}

/// Which of the possible postures the arm keeps along a path, as signs.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Posture {
    shoulder: f64,
    elbow: f64,
    wrist: f64,
}

/// The arm in one position, for drawing.
pub struct Links {
    /// Shoulder, elbow, start of the forearm, wrist, tip.
    pub shoulder: Point,
    pub elbow: Point,
    pub fore: Point,
    pub wrist: Point,
    pub tip: Point,
    /// Direction of the axes of J2 and J3, and of J5.
    pub pitch: Point,
    pub bend: Point,
    /// The tool frame.
    pub tool: Frame,
}

impl Arm {
    pub fn check(&self) -> Result<(), String> {
        for (what, v, lo, hi) in [
            ("Chiều cao vai", self.base, 0.0, 5000.0),
            ("Độ lệch vai", self.shoulder, 0.0, 2000.0),
            ("Tay trên", self.upper, 50.0, 5000.0),
            ("Độ lệch khuỷu", self.elbow, 0.0, 2000.0),
            ("Cẳng tay", self.fore, 50.0, 5000.0),
            ("Dụng cụ", self.tool, 0.0, 2000.0),
        ] {
            if !(lo..=hi).contains(&v) {
                return Err(format!("{what} phải từ {lo} đến {hi} mm"));
            }
        }
        Ok(())
    }

    pub fn links(&self, q: &Joints) -> Links {
        let f1 = rotated(&WORLD, 2, q[0]);
        let shoulder = add([0.0, 0.0, self.base], &f1, [self.shoulder, 0.0, 0.0]);
        let f2 = rotated(&f1, 1, q[1]);
        let elbow = add(shoulder, &f2, [0.0, 0.0, self.upper]);
        let f3 = rotated(&f2, 1, q[2]);
        let fore = add(elbow, &f3, [0.0, 0.0, self.elbow]);
        let wrist = add(fore, &f3, [self.fore, 0.0, 0.0]);
        let f5 = rotated(&rotated(&f3, 0, q[3]), 1, q[4]);
        let f6 = rotated(&f5, 0, q[5]);
        let tip = add(wrist, &f6, [self.tool, 0.0, 0.0]);
        Links { shoulder, elbow, fore, wrist, tip, pitch: f1[1], bend: f5[1], tool: [f6[2].map(|x| -x), f6[1], f6[0]] }
    }

    pub fn pose(&self, q: &Joints) -> Pose {
        let l = self.links(q);
        let [a, b, c] = angles(&l.tool);
        [l.tip[0], l.tip[1], l.tip[2], a, b, c]
    }

    fn posture(&self, q: &Joints) -> Posture {
        let sign = |x: f64| if x < 0.0 { -1.0 } else { 1.0 };
        let w = self.links(q).wrist;
        let (s, c) = q[0].to_radians().sin_cos();
        let bend = q[2].to_radians() + self.fore.atan2(self.elbow);
        Posture { shoulder: sign(w[0] * c + w[1] * s), elbow: sign(bend.sin()), wrist: sign(q[4].to_radians().sin()) }
    }

    /// Joint angles that bring the tool to `tip` in the given posture, on the
    /// turn that is nearest to `last`.
    fn solve(&self, tip: Point, tool: &Frame, p: Posture, last: &Joints) -> Result<Joints, PathError> {
        let ahead = tool[2];
        let w = [0, 1, 2].map(|i| tip[i] - ahead[i] * self.tool);
        let r = w[0].hypot(w[1]);
        if r < SHOULDER_MARGIN {
            return Err(PathError::Singular);
        }
        let q1 = (w[1] * p.shoulder).atan2(w[0] * p.shoulder).to_degrees();
        // The arm seen from the side: forward and up from the shoulder.
        let (x, z) = (r * p.shoulder - self.shoulder, w[2] - self.base);
        let low = self.elbow.hypot(self.fore);
        let bend = (x * x + z * z - self.upper * self.upper - low * low) / (2.0 * self.upper * low);
        if !(-1.0..=1.0).contains(&bend) {
            return Err(PathError::OutOfReach);
        }
        let bend = bend.acos() * p.elbow;
        let q2 = (x.atan2(z) - (low * bend.sin()).atan2(self.upper + low * bend.cos())).to_degrees();
        let q3 = (bend - self.fore.atan2(self.elbow)).to_degrees();
        // What is left of the orientation belongs to the wrist.
        let f3 = rotated(&rotated(&WORLD, 2, q1), 1, q2 + q3);
        let (y, up) = (tool[1], tool[0].map(|v| -v));
        let side = dot(f3[0], y).hypot(dot(f3[0], up));
        if side < WRIST_MARGIN {
            return Err(PathError::Singular);
        }
        let k = p.wrist;
        let q5 = (side * k).atan2(dot(f3[0], ahead)).to_degrees();
        let q4 = (dot(f3[1], ahead) * k).atan2(-dot(f3[2], ahead) * k).to_degrees();
        let q6 = (dot(f3[0], y) * k).atan2(dot(f3[0], up) * k).to_degrees();
        let q = [q1, q2, q3, q4, q5, q6];
        Ok([0, 1, 2, 3, 4, 5].map(|i| near(q[i], last[i])))
    }
}

/// Turns about Z, Y and X that make up a frame.
fn angles(f: &Frame) -> Point {
    let flat = f[0][0].hypot(f[0][1]);
    let b = (-f[0][2]).atan2(flat);
    let (a, c) = if flat > 1e-6 {
        (f[0][1].atan2(f[0][0]), f[1][2].atan2(f[2][2]))
    } else {
        // Straight up or down, only the sum of the two counts.
        ((-f[1][0]).atan2(f[1][1]), 0.0)
    };
    [a, b, c].map(f64::to_degrees)
}

fn frame([a, b, c]: Point) -> Frame {
    rotated(&rotated(&rotated(&WORLD, 2, a), 1, b), 0, c)
}

/// Axis and angle in degrees that turn one frame into another.
fn between(from: &Frame, to: &Frame) -> (Point, f64) {
    // The turn as a matrix: r[i][j] is row i, column j.
    let r = [0, 1, 2].map(|i| [0, 1, 2].map(|j| (0..3).map(|k| to[k][i] * from[k][j]).sum::<f64>()));
    let skew = [r[2][1] - r[1][2], r[0][2] - r[2][0], r[1][0] - r[0][1]];
    let angle = size(skew).atan2(r[0][0] + r[1][1] + r[2][2] - 1.0);
    if angle < 1e-6 {
        return ([0.0, 0.0, 1.0], 0.0);
    }
    // The skew part vanishes at half a turn, the symmetric part does not.
    let i = (0..3).max_by(|a, b| r[*a][*a].total_cmp(&r[*b][*b])).unwrap_or(0);
    let axis = if angle < 3.0 {
        skew
    } else {
        let v = [0, 1, 2].map(|j| r[i][j] + r[j][i] - if i == j { 2.0 * angle.cos() } else { 0.0 });
        if dot(v, skew) < 0.0 { v.map(|x| -x) } else { v }
    };
    (axis.map(|x| x / size(axis)), angle.to_degrees())
}

/// `f` after a turn about an axis in space.
fn turned(f: &Frame, axis: Point, degrees: f64) -> Frame {
    let (s, c) = degrees.to_radians().sin_cos();
    f.map(|v| {
        let (side, along) = (cross(axis, v), dot(axis, v) * (1.0 - c));
        [0, 1, 2].map(|i| v[i] * c + side[i] * s + axis[i] * along)
    })
}

/// What the arm shall do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Move {
    /// All joints start and arrive together.
    Joints(Joints),
    Line(Pose),
    /// Through a point to a pose; a full circle keeps the orientation.
    Through { via: Point, to: Pose, full: bool },
}

/// Most that a joint may do, in degrees.
#[derive(Clone, Copy)]
pub struct Limits {
    pub range: [(f64, f64); JOINTS],
    pub vel: f64,
    pub acc: f64,
}

#[derive(Clone)]
enum Kind {
    Joints(Joints),
    Tool {
        arm: Arm,
        posture: Posture,
        tip: Point,
        /// Missing when only the orientation changes.
        path: Option<Path>,
        frame: Frame,
        axis: Point,
        angle: f64,
    },
}

/// A checked motion of the arm.
#[derive(Clone)]
pub struct ArmPath {
    from: Joints,
    kind: Kind,
    /// In mm of the tool, or in degrees of the joint that turns most.
    pub length: f64,
    pub vel: f64,
    pub acc: f64,
    last: Joints,
}

impl ArmPath {
    /// `vel` and `acc` belong to the tool. They are lowered where a joint would
    /// have to turn faster than its limit.
    pub fn new(arm: &Arm, from: Joints, shape: Move, vel: f64, acc: f64, limits: &Limits) -> Result<ArmPath, PathError> {
        let inside = |q: &Joints| q.iter().zip(limits.range).all(|(x, (lo, hi))| *x >= lo - 0.001 && *x <= hi + 0.001);
        let (to, via) = match shape {
            Move::Joints(to) => {
                let length = (0..JOINTS).map(|i| (to[i] - from[i]).abs()).fold(0.0, f64::max);
                if length < 0.001 {
                    return Err(PathError::TooShort);
                }
                if !inside(&to) {
                    return Err(PathError::OutsideStroke);
                }
                return Ok(ArmPath { from, kind: Kind::Joints(to), length, vel: limits.vel, acc: limits.acc, last: from });
            }
            Move::Line(to) => (to, None),
            Move::Through { via, to, full } => (to, Some((via, full))),
        };
        let start = arm.links(&from);
        let end = [to[0], to[1], to[2]];
        let (mut axis, mut angle) = between(&start.tool, &frame([to[3], to[4], to[5]]));
        let path = match via {
            Some((via, full)) => {
                if full {
                    (axis, angle) = ([0.0, 0.0, 1.0], 0.0);
                }
                Some(Path::new(start.tip, Shape::Through { via, to: end, full })?)
            }
            None if size(sub(end, start.tip)) < 0.001 => None,
            None => Some(Path::new(start.tip, Shape::Line { to: end })?),
        };
        // A turn on the spot counts one degree as one millimetre.
        let length = path.map_or(0.0, |p| p.length).max(if via.is_none() { angle } else { 0.0 });
        if length < 0.001 {
            return Err(PathError::TooShort);
        }
        let kind = Kind::Tool { arm: *arm, posture: arm.posture(&from), tip: start.tip, path, frame: start.tool, axis, angle };
        let mut p = ArmPath { from, kind, length, vel: path.map_or(vel, |p| p.speed(vel, acc)), acc, last: from };
        p.at(0.0)?;
        let step = length / CHECKS as f64;
        let mut before = [0.0; JOINTS];
        for k in 1..=CHECKS {
            let old = p.last;
            let q = p.at(step * k as f64)?;
            if !inside(&q) {
                return Err(PathError::OutsideStroke);
            }
            for i in 0..JOINTS {
                let d = q[i] - old[i];
                if d.abs() > JUMP {
                    return Err(PathError::Singular);
                }
                // Half of the joint acceleration for the ramps, half for the curves.
                let slope = d.abs() / step;
                p.vel = p.vel.min(limits.vel / slope.max(1e-9));
                p.acc = p.acc.min(limits.acc / 2.0 / slope.max(1e-9));
                if k > 1 {
                    let curve = (d - before[i]).abs() / (step * step);
                    p.vel = p.vel.min((limits.acc / 2.0 / curve.max(1e-9)).sqrt());
                }
                before[i] = d;
            }
        }
        // A circle that winds a joint up could not be repeated.
        let wound = p.closed() && (0..JOINTS).any(|i| (p.last[i] - from[i]).abs() > 1.0);
        if wound || p.vel < vel.min(1.0) {
            return Err(PathError::Singular);
        }
        p.last = from;
        Ok(p)
    }

    /// Joint angles after `s` of travel. Must be called with small steps,
    /// because each joint stays on the turn that it was on.
    pub fn at(&mut self, s: f64) -> Result<Joints, PathError> {
        let part = s / self.length;
        self.last = match &self.kind {
            Kind::Joints(to) => [0, 1, 2, 3, 4, 5].map(|i| self.from[i] + (to[i] - self.from[i]) * part),
            Kind::Tool { arm, posture, tip, path, frame, axis, angle } => {
                let p = path.map_or(*tip, |p| p.at(p.length * part));
                arm.solve(p, &turned(frame, *axis, angle * part), *posture, &self.last)?
            }
        };
        Ok(self.last)
    }

    pub fn closed(&self) -> bool {
        matches!(self.kind, Kind::Tool { path: Some(p), .. } if p.closed())
    }

    /// Points of the tool tip for drawing.
    pub fn outline(&self, arm: &Arm) -> Vec<Point> {
        match &self.kind {
            Kind::Joints(to) => (0..=60)
                .map(|k| arm.links(&[0, 1, 2, 3, 4, 5].map(|i| self.from[i] + (to[i] - self.from[i]) * k as f64 / 60.0)).tip)
                .collect(),
            Kind::Tool { path, .. } => path.map(|p| p.outline()).unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits {
        range: [(-170.0, 170.0), (-90.0, 130.0), (-180.0, 70.0), (-200.0, 200.0), (-120.0, 120.0), (-360.0, 360.0)],
        vel: 180.0,
        acc: 900.0,
    };
    const HOME: Joints = [0.0, 0.0, 0.0, 0.0, 90.0, 0.0];

    fn gap(a: &[f64], b: &[f64]) -> f64 {
        a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max)
    }

    #[test]
    fn zero_and_home_stand_where_the_drawing_says() {
        let a = Arm::default();
        let p = a.links(&[0.0; 6]);
        assert!(gap(&p.tip, &[150.0 + 640.0 + 200.0, 0.0, 450.0 + 600.0 + 100.0]) < 1e-9);
        assert!(gap(&p.tool[2], &[1.0, 0.0, 0.0]) < 1e-9);
        let p = a.links(&HOME);
        assert!(gap(&p.tip, &[790.0, 0.0, 950.0]) < 1e-9 && gap(&p.tool[2], &[0.0, 0.0, -1.0]) < 1e-9);
        assert!(a.links(&[0.0, 10.0, 0.0, 0.0, 0.0, 0.0]).elbow[0] > 150.0, "positive J2 leans forward");
        assert!(a.links(&[90.0, 0.0, 0.0, 0.0, 0.0, 0.0]).tip[1] > 900.0, "positive J1 turns to the left");
    }

    #[test]
    fn inverse_finds_every_posture_again() {
        let a = Arm::default();
        let mut seed = 7u64;
        let mut any = |lo: f64, hi: f64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            lo + (hi - lo) * (seed >> 33) as f64 / (1u64 << 31) as f64
        };
        let mut solved = 0;
        for _ in 0..20_000 {
            let q = LIMITS.range.map(|(lo, hi)| any(lo, hi));
            let l = a.links(&q);
            let pose = a.pose(&q);
            assert!(gap(&frame([pose[3], pose[4], pose[5]]).concat(), &l.tool.concat()) < 1e-6);
            match a.solve(l.tip, &l.tool, a.posture(&q), &q) {
                Ok(r) => {
                    assert!(gap(&r, &q) < 1e-5, "{q:?} {r:?}");
                    solved += 1;
                }
                Err(e) => assert_eq!(e, PathError::Singular),
            }
        }
        assert!(solved > 19_000);
    }

    #[test]
    fn frames_turn_into_each_other() {
        for (f, t) in [([10.0, 20.0, 30.0], [40.0, -50.0, 60.0]), ([0.0; 3], [180.0, 0.0, 0.0]), ([5.0, 0.0, 180.0], [185.0, 0.0, 180.0]), ([0.0; 3], [0.0, 179.9, 0.0]), ([0.0; 3], [0.0; 3])] {
            let (f, t) = (frame(f), frame(t));
            let (axis, angle) = between(&f, &t);
            assert!(gap(&turned(&f, axis, angle).concat(), &t.concat()) < 1e-6, "{axis:?} {angle}");
        }
    }

    /// Follows a path in small steps and checks the tool and the joints.
    fn follow(shape: Move, vel: f64) -> ArmPath {
        let a = Arm::default();
        let mut p = ArmPath::new(&a, HOME, shape, vel, 2000.0, &LIMITS).unwrap();
        let whole = p.clone();
        let n = 4000;
        let dt = p.length / n as f64 / p.vel;
        let mut old = HOME;
        for k in 0..=n {
            let q = p.at(p.length * k as f64 / n as f64).unwrap();
            assert!((0..6).all(|i| (q[i] - old[i]).abs() <= LIMITS.vel * dt * 1.03 + 1e-9), "a joint is too fast at {k}");
            old = q;
        }
        whole
    }

    #[test]
    fn the_tool_follows_lines_arcs_and_circles() {
        let a = Arm::default();
        let to = [600.0, 400.0, 500.0, 30.0, 0.0, 160.0];
        let end = |p: &ArmPath| {
            let mut p = p.clone();
            for k in 1..=100 {
                p.at(p.length * k as f64 / 100.0).unwrap();
            }
            a.links(&p.last)
        };
        let p = follow(Move::Line(to), 5000.0);
        assert!(p.vel < 5000.0, "the joints cannot keep up");
        let l = end(&p);
        assert!(gap(&l.tip, &to[..3]) < 1e-6 && gap(&l.tool.concat(), &frame([30.0, 0.0, 160.0]).concat()) < 1e-6);
        let mut half = p.clone();
        let q = half.at(p.length / 2.0).unwrap();
        assert!(gap(&a.links(&q).tip, &[695.0, 200.0, 725.0]) < 1e-6);
        let via = [700.0, 300.0, 800.0];
        assert!(gap(&end(&follow(Move::Through { via, to, full: false }, 200.0)).tip, &to[..3]) < 1e-6);
        let p = follow(Move::Through { via: [720.0, 100.0, 950.0], to: [650.0, 0.0, 950.0, 0.0, 0.0, 0.0], full: true }, 200.0);
        assert!(p.closed() && gap(&end(&p).tip, &a.links(&HOME).tip) < 1e-6);
        // On the spot, only the orientation changes.
        let pose = a.pose(&HOME);
        let p = follow(Move::Line([pose[0], pose[1], pose[2], pose[3], pose[4], pose[5] + 30.0]), 100.0);
        assert!((p.length - 30.0).abs() < 1e-6);
    }

    #[test]
    fn bad_targets_are_refused() {
        let a = Arm::default();
        let new = |from, shape| ArmPath::new(&a, from, shape, 100.0, 1000.0, &LIMITS).map(|_| ()).unwrap_err();
        let pose = a.pose(&HOME);
        assert_eq!(new(HOME, Move::Line(pose)), PathError::TooShort);
        assert_eq!(new(HOME, Move::Line([3000.0, 0.0, 900.0, pose[3], pose[4], pose[5]])), PathError::OutOfReach);
        assert_eq!(new([0.0; 6], Move::Line([900.0, 0.0, 1100.0, 0.0, 90.0, 0.0])), PathError::Singular);
        // The forearm would fold back beyond the limit of J3.
        assert_eq!(new(HOME, Move::Line([-790.0, 0.0, 950.0, pose[3], pose[4], pose[5]])), PathError::OutsideStroke);
        assert_eq!(new(HOME, Move::Joints([0.0, 131.0, 0.0, 0.0, 90.0, 0.0])), PathError::OutsideStroke);
        assert_eq!(new(HOME, Move::Joints(HOME)), PathError::TooShort);
    }
}
