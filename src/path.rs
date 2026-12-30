//! Straight lines, arcs and circles of two or three axes. Lengths in mm.
//!
//! Two axes leave the third coordinate at zero. The PLC blocks FB_NoiSuy2Truc
//! and FB_Robot3Truc use the same formulas and error numbers.

use std::f64::consts::{PI, TAU};

pub type Point = [f64; 3];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape {
    Line { to: Point },
    /// In the plane of the first two axes, like the circle around a center.
    Arc { to: Point, radius: f64, clockwise: bool, large: bool },
    Circle { center: [f64; 2], clockwise: bool },
    /// Anywhere in space, passing `via` before `to`; `full` goes on to the start.
    Through { via: Point, to: Point, full: bool },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PathError {
    TooShort = 65001,
    RadiusTooSmall = 65002,
    OutsideStroke = 65003,
    NotReady = 65004,
    BadPair = 65005,
    Aborted = 65006,
    NoCircle = 65007,
    OutOfReach = 65008,
    Singular = 65009,
}

impl PathError {
    pub const ALL: [PathError; 9] = [
        Self::TooShort,
        Self::RadiusTooSmall,
        Self::OutsideStroke,
        Self::NotReady,
        Self::BadPair,
        Self::Aborted,
        Self::NoCircle,
        Self::OutOfReach,
        Self::Singular,
    ];

    pub fn text(self) -> &'static str {
        match self {
            Self::TooShort => "Điểm đích trùng điểm đang đứng",
            Self::RadiusTooSmall => "Bán kính nhỏ hơn nửa khoảng cách tới đích",
            Self::OutsideStroke => "Đường chạy vượt ra ngoài hành trình",
            Self::NotReady => "Các trục phải có nguồn và đứng yên",
            Self::BadPair => "Hai trục được chọn không hợp lệ",
            Self::Aborted => "Một trục bị dừng hoặc báo lỗi khi đang nội suy",
            Self::NoCircle => "Ba điểm thẳng hàng hoặc trùng nhau, không tạo được cung tròn",
            Self::OutOfReach => "Điểm đích hoặc đường chạy ngoài tầm với của tay máy",
            Self::Singular => "Đường chạy qua điểm kỳ dị, tay máy không giữ được hướng. Hãy chạy khớp tới tư thế khác",
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Line { to: Point },
    /// `u` points from the center to the start, `w` along the motion there.
    Arc { center: Point, radius: f64, u: Point, w: Point, sweep: f64 },
}

#[derive(Clone, Copy, Debug)]
pub struct Path {
    from: Point,
    kind: Kind,
    pub length: f64,
}

pub fn sub(a: Point, b: Point) -> Point {
    [0, 1, 2].map(|i| a[i] - b[i])
}
pub fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: Point, b: Point) -> Point {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn size(a: Point) -> f64 {
    dot(a, a).sqrt()
}

impl Path {
    pub fn new(from: Point, shape: Shape) -> Result<Path, PathError> {
        let (kind, length) = match shape {
            Shape::Line { to } => (Kind::Line { to }, size(sub(to, from))),
            Shape::Arc { to, radius, clockwise, large } => {
                let chord = (to[0] - from[0]).hypot(to[1] - from[1]);
                if chord < 0.001 {
                    return Err(PathError::TooShort);
                }
                if radius < chord / 2.0 - 1e-6 {
                    return Err(PathError::RadiusTooSmall);
                }
                // The center lies on the left of the chord for a short
                // counterclockwise arc and for a long clockwise one.
                let height = (radius * radius - chord * chord / 4.0).max(0.0).sqrt();
                let side = if clockwise == large { height } else { -height } / chord;
                let center = [
                    (from[0] + to[0]) / 2.0 - side * (to[1] - from[1]),
                    (from[1] + to[1]) / 2.0 + side * (to[0] - from[0]),
                    from[2],
                ];
                let half = (chord / 2.0 / radius).min(1.0).asin() * 2.0;
                arc(from, center, flat(clockwise), if large { TAU - half } else { half })
            }
            Shape::Circle { center: [x, y], clockwise } => arc(from, [x, y, from[2]], flat(clockwise), TAU),
            Shape::Through { via, to, full } => {
                let (b, c) = (sub(via, from), sub(to, from));
                let n = cross(b, c);
                if size(sub(to, via)).min(size(b)).min(size(c)) < 0.001 || size(n) < 1e-4 * size(b) * size(c) {
                    return Err(PathError::NoCircle);
                }
                let (p, q) = (cross(n, b), cross(c, n));
                let center = [0, 1, 2].map(|i| from[i] + (dot(c, c) * p[i] + dot(b, b) * q[i]) / (2.0 * dot(n, n)));
                let axis = n.map(|x| x / size(n));
                let end = sub(to, center);
                let u = sub(from, center);
                let turn = dot(end, cross(axis, u)).atan2(dot(end, u)).rem_euclid(TAU);
                arc(from, center, axis, if full { TAU } else { turn })
            }
        };
        if length < 0.001 { Err(PathError::TooShort) } else { Ok(Path { from, kind, length }) }
    }

    /// Position after `s` mm of travel.
    pub fn at(&self, s: f64) -> Point {
        let part = s / self.length;
        match self.kind {
            Kind::Line { to } => [0, 1, 2].map(|i| self.from[i] + (to[i] - self.from[i]) * part),
            Kind::Arc { center, radius, u, w, sweep } => {
                let (sin, cos) = (sweep * part).sin_cos();
                [0, 1, 2].map(|i| center[i] + radius * (u[i] * cos + w[i] * sin))
            }
        }
    }

    /// True when the whole path stays between the limits of the given axes.
    pub fn inside(&self, limits: &[(f64, f64)]) -> bool {
        limits.iter().enumerate().all(|(i, (lo, hi))| {
            let fits = |x: f64| x >= lo - 0.001 && x <= hi + 0.001;
            let mut ok = fits(self.at(0.0)[i]) && fits(self.at(self.length)[i]);
            if let Kind::Arc { center, radius, u, w, sweep } = self.kind {
                // An axis turns back at two opposite points of the circle.
                let reach = radius * u[i].hypot(w[i]);
                let far = w[i].atan2(u[i]);
                for (angle, x) in [(far, center[i] + reach), (far + PI, center[i] - reach)] {
                    ok &= angle.rem_euclid(TAU) > sweep || fits(x);
                }
            }
            ok
        })
    }

    /// Lowers a speed so that the curve needs no more than `acc`.
    pub fn speed(&self, vel: f64, acc: f64) -> f64 {
        match self.kind {
            Kind::Line { .. } => vel,
            Kind::Arc { radius, .. } => vel.min((acc * radius).sqrt()),
        }
    }

    pub fn closed(&self) -> bool {
        matches!(self.kind, Kind::Arc { sweep, .. } if sweep >= TAU)
    }

    /// Points for drawing.
    pub fn outline(&self) -> Vec<Point> {
        let n = if matches!(self.kind, Kind::Line { .. }) { 1 } else { 96 };
        (0..=n).map(|i| self.at(self.length * i as f64 / n as f64)).collect()
    }
}

/// Direction around which a flat arc turns.
fn flat(clockwise: bool) -> Point {
    [0.0, 0.0, if clockwise { -1.0 } else { 1.0 }]
}

/// `sweep` is positive, counterclockwise around `axis`.
fn arc(from: Point, center: Point, axis: Point, sweep: f64) -> (Kind, f64) {
    let d = sub(from, center);
    let radius = size(d);
    let u = d.map(|x| x / radius.max(1e-9));
    (Kind::Arc { center, radius, u, w: cross(axis, u), sweep }, radius * sweep)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Point, b: [f64; 2]) -> bool {
        (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6 && a[2] == 0.0
    }

    #[test]
    fn arcs_end_at_the_target_and_turn_the_right_way() {
        // From (10, 0) to (0, 10) around the origin: short and counterclockwise.
        for (clockwise, large, middle, turn) in [
            (false, false, [0.5f64.sqrt() * 10.0; 2], 0.25),
            (true, true, [-(0.5f64.sqrt()) * 10.0; 2], 0.75),
            (true, false, [10.0 - 0.5f64.sqrt() * 10.0; 2], 0.25),
            (false, true, [10.0 + 0.5f64.sqrt() * 10.0; 2], 0.75),
        ] {
            let p = Path::new([10.0, 0.0, 0.0], Shape::Arc { to: [0.0, 10.0, 0.0], radius: 10.0, clockwise, large }).unwrap();
            assert!((p.length - turn * TAU * 10.0).abs() < 1e-6);
            assert!(near(p.at(0.0), [10.0, 0.0]) && near(p.at(p.length), [0.0, 10.0]));
            assert!(near(p.at(p.length / 2.0), middle), "{clockwise} {large}: {:?}", p.at(p.length / 2.0));
        }
    }

    #[test]
    fn half_circle_and_bad_radius() {
        let arc = |radius| Path::new([0.0; 3], Shape::Arc { to: [100.0, 0.0, 0.0], radius, clockwise: true, large: false });
        assert!(near(arc(50.0).unwrap().at(25.0 * std::f64::consts::PI), [50.0, 50.0]));
        assert_eq!(arc(49.0).unwrap_err(), PathError::RadiusTooSmall);
    }

    #[test]
    fn bulge_of_an_arc_counts_against_the_stroke() {
        let p = Path::new([0.0; 3], Shape::Arc { to: [100.0, 0.0, 0.0], radius: 50.0, clockwise: true, large: false }).unwrap();
        assert!(p.inside(&[(0.0, 100.0), (0.0, 50.0)]));
        assert!(!p.inside(&[(0.0, 100.0), (0.0, 49.0)]));
        let c = Path::new([60.0, 50.0, 0.0], Shape::Circle { center: [50.0, 50.0], clockwise: false }).unwrap();
        assert!(c.closed() && c.inside(&[(40.0, 60.0); 2]) && !c.inside(&[(41.0, 60.0), (40.0, 60.0)]));
    }

    #[test]
    fn an_arc_in_space_passes_its_points() {
        let (a, b, c) = ([100.0, 50.0, 20.0], [180.0, 90.0, 75.0], [60.0, 200.0, 110.0]);
        let gap = |p: Point, q: Point| size(sub(p, q));
        for full in [false, true] {
            let p = Path::new(a, Shape::Through { via: b, to: c, full }).unwrap();
            let steps: Vec<Point> = (0..=20000).map(|i| p.at(p.length * i as f64 / 20000.0)).collect();
            let hit = |q: Point| (0..steps.len()).min_by(|i, j| gap(steps[*i], q).total_cmp(&gap(steps[*j], q))).unwrap();
            assert!(gap(steps[hit(b)], b) < 0.05 && gap(steps[hit(c)], c) < 0.05 && hit(b) < hit(c));
            assert!(gap(p.at(p.length), if full { a } else { c }) < 1e-6);
            // The limits are exactly what the points reach.
            let reach = [0, 1, 2].map(|i| steps.iter().fold((f64::MAX, f64::MIN), |(l, h), q| (l.min(q[i]), h.max(q[i]))));
            assert!(p.inside(&reach));
            for i in 0..3 {
                let mut tight = reach;
                tight[i].0 += 0.01;
                assert!(!p.inside(&tight));
                tight = reach;
                tight[i].1 -= 0.01;
                assert!(!p.inside(&tight));
            }
        }
        let line = Shape::Through { via: [1.0, 1.0, 1.0], to: [2.0, 2.0, 2.0], full: true };
        assert_eq!(Path::new([0.0; 3], line).unwrap_err(), PathError::NoCircle);
    }
}
