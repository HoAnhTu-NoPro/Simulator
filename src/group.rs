//! Two or three axes that move together along a path, or the joints of an arm.
//!
//! The slave carries the buttons of the interpolation view to the PLC. Without
//! a PLC, `Run` moves the axes from here.

use crate::arm::{Arm, ArmPath, Limits, Move};
use crate::config::AxisConfig;
use crate::device::{Buttons, Device, common_objects};
use crate::drive::Drive;
use crate::od::*;
use crate::path::{Path, PathError, Shape};
use crate::sii;

/// Time between the setpoints of a manual run, in seconds.
const CYCLE: f64 = 0.004;

/// Panel commands, by subindex of 0x2000.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Line = 1,
    Arc,
    Circle,
    Stop,
    Reset,
    /// For the arm the same channel starts a joint move.
    Clockwise,
    LargeArc,
    Repeat,
}

pub struct Group {
    od: Od,
    t: f64,
    buttons: Buttons,
    /// Positions of the axes in the chain: two, the three of a robot or the six
    /// joints of an arm.
    pub axes: Vec<usize>,
    pub run: Option<Run>,
    pub outcome: Option<Result<(), PathError>>,
}

enum Route {
    Axes(Path),
    Arm(Box<ArmPath>),
}

impl Route {
    fn length(&self) -> f64 {
        match self {
            Route::Axes(p) => p.length,
            Route::Arm(p) => p.length,
        }
    }
    fn closed(&self) -> bool {
        match self {
            Route::Axes(p) => p.closed(),
            Route::Arm(p) => p.closed(),
        }
    }
    /// Setpoints of the axes; two axes ignore the third.
    fn at(&mut self, s: f64) -> Result<Vec<f64>, PathError> {
        match self {
            Route::Axes(p) => Ok(p.at(s).into()),
            Route::Arm(p) => p.at(s).map(Vec::from),
        }
    }
}

/// A manual run in progress.
pub struct Run {
    path: Route,
    vel: f64,
    acc: f64,
    dwell: f64,
    pub repeat: bool,
    pub stopping: bool,
    /// Travel along the path and its speed.
    s: f64,
    v: f64,
    back: bool,
    /// Start of the pause between two passes.
    since: Option<f64>,
    t: f64,
}

impl Run {
    /// Moves on by one cycle; false when the run is over.
    fn step(&mut self) -> bool {
        let left = self.path.length() - self.s;
        if left > 0.0 || self.v > 0.0 {
            let dv = self.acc * CYCLE;
            // The speed that whole cycles of braking bring to rest at the end.
            let brake = ((dv / 2.0).powi(2) + 2.0 * self.acc * left).sqrt() - dv / 2.0;
            let want = if self.stopping { 0.0 } else { self.vel.min(brake) };
            self.v = if self.v < want { (self.v + dv).min(want) } else { (self.v - dv * 1.05).max(want) };
            if self.stopping && self.v == 0.0 {
                return false;
            }
            self.s += self.v * CYCLE;
            if self.s >= self.path.length() - 1e-6 {
                self.s = self.path.length();
                self.v = 0.0;
            }
            return true;
        }
        if !self.repeat || self.stopping {
            return false;
        }
        if self.t - *self.since.get_or_insert(self.t) >= self.dwell {
            self.since = None;
            self.back = !self.back && !self.path.closed();
            self.s = 0.0;
        }
        true
    }

    fn position(&mut self) -> Result<Vec<f64>, PathError> {
        self.path.at(if self.back { self.path.length() - self.s } else { self.s })
    }
}

impl Group {
    pub fn new(axes: &[usize]) -> Group {
        let axes = axes.to_vec();
        Group { od: common_objects(kind(axes.len()), 0), t: 0.0, buttons: Buttons::default(), axes, run: None, outcome: None }
    }

    pub fn hold_button(&mut self, b: Button, on: bool) {
        self.buttons.hold(b as u8, on);
    }
    pub fn click_button(&mut self, b: Button) {
        self.buttons.click(b as u8, self.t);
    }

    pub fn start(&mut self, drives: Vec<&mut Drive>, shape: Shape, vel: f64, acc: f64, dwell: f64) -> Result<(), PathError> {
        if self.run.is_some() || drives.iter().any(|d| !d.can_follow()) {
            return Err(PathError::NotReady);
        }
        let path = Path::new([0, 1, 2].map(|i| drives.get(i).map_or(0.0, |d| d.setpoint())), shape)?;
        if !path.inside(&drives.iter().map(|d| d.stroke()).collect::<Vec<_>>()) {
            return Err(PathError::OutsideStroke);
        }
        let most = |f: fn(&Drive) -> f64| drives.iter().map(|d| f(d)).fold(f64::MAX, f64::min);
        // On a curve the axes brake and turn at the same time.
        let acc = acc.clamp(1.0, most(|d| d.cfg.max_acceleration_mm_s2) * 0.6);
        let vel = path.speed(vel.clamp(0.1, most(|d| d.cfg.max_velocity_mm_s)), acc);
        self.go(drives, Route::Axes(path), [vel, acc], [vel, acc], dwell);
        Ok(())
    }

    /// Moves the joints of an arm. The limits hold for every joint.
    #[allow(clippy::too_many_arguments)]
    pub fn start_arm(&mut self, drives: Vec<&mut Drive>, arm: &Arm, shape: Move, vel: f64, acc: f64, joint: [f64; 2], dwell: f64) -> Result<(), PathError> {
        if self.run.is_some() || drives.len() != crate::arm::JOINTS || drives.iter().any(|d| !d.can_follow()) {
            return Err(PathError::NotReady);
        }
        let from = [0, 1, 2, 3, 4, 5].map(|i| drives[i].setpoint());
        let path = ArmPath::new(arm, from, shape, vel.max(0.1), acc.max(1.0), &joint_limits(drives.iter().map(|d| (d.stroke(), &d.cfg)), joint))?;
        let motion = [path.vel, path.acc];
        self.go(drives, Route::Arm(Box::new(path)), motion, joint, dwell);
        Ok(())
    }

    /// `ramp` is how the axes stop when something breaks the run.
    fn go(&mut self, drives: Vec<&mut Drive>, path: Route, [vel, acc]: [f64; 2], ramp: [f64; 2], dwell: f64) {
        for d in drives {
            d.start_follow(ramp[0], ramp[1]);
        }
        self.outcome = None;
        self.run =
            Some(Run { path, vel, acc, dwell, repeat: false, stopping: false, s: 0.0, v: 0.0, back: false, since: None, t: self.t });
    }

    /// Feeds the drives up to the time `t`.
    pub fn advance_run(&mut self, mut drives: Vec<&mut Drive>, t: f64) {
        let Some(run) = &mut self.run else { return };
        run.t = run.t.max(t - 1.0); // the host slept; do not replay the gap
        while run.t + CYCLE <= t {
            run.t += CYCLE;
            let mut result = None;
            for d in &mut drives {
                d.advance(run.t);
            }
            if drives.iter().any(|d| !d.follows()) {
                result = Some(Err(PathError::Aborted));
            } else if !run.step() {
                result = Some(Ok(()));
            }
            let mut p = Vec::new();
            if result.is_none() {
                match run.position() {
                    Ok(q) => p = q,
                    Err(e) => result = Some(Err(e)),
                }
            }
            if result.is_some() {
                for d in drives {
                    d.end_follow();
                }
                // A run that was stopped is neither done nor failed.
                self.outcome = result.filter(|r| r.is_err() || !run.stopping);
                self.run = None;
                return;
            }
            for (d, x) in drives.iter_mut().zip(p) {
                d.follow(run.t, x, CYCLE);
            }
        }
    }

    fn forget_plc(&mut self) {
        self.buttons = Buttons::default();
        for e in sii::GROUP_RX {
            self.od.set(e.key(), 0);
        }
    }
}

/// What the joints may do: the entries of the window, within the drives' own limits.
pub fn joint_limits<'a>(drives: impl Iterator<Item = ((f64, f64), &'a AxisConfig)>, [vel, acc]: [f64; 2]) -> Limits {
    let mut l = Limits { range: [(0.0, 0.0); crate::arm::JOINTS], vel: vel.max(0.1), acc: acc.max(1.0) };
    for (range, (stroke, cfg)) in l.range.iter_mut().zip(drives) {
        *range = stroke;
        l.vel = l.vel.min(cfg.max_velocity_mm_s);
        l.acc = l.acc.min(cfg.max_acceleration_mm_s2 * 0.6);
    }
    l
}

fn kind(axes: usize) -> &'static sii::Kind {
    match axes {
        3 => &sii::ROBOT,
        6 => &sii::ARM,
        _ => &sii::PAIR,
    }
}

impl Device for Group {
    fn kind(&self) -> &'static sii::Kind {
        kind(self.axes.len())
    }

    fn od(&self) -> &Od {
        &self.od
    }
    fn od_mut(&mut self) -> &mut Od {
        &mut self.od
    }
    fn live(&self, k: u32) -> Option<i64> {
        match k {
            0x200001..=0x200008 => Some(self.buttons.get(k as u8, self.t) as i64),
            0x200201 | 0x200202 => Some(self.axes[k as usize - 0x200201] as i64 + 1),
            _ => None,
        }
    }
    fn advance(&mut self, t: f64) {
        self.t = self.t.max(t);
    }
    fn enter_op(&mut self) {
        self.outcome = None;
        self.forget_plc();
    }
    fn leave_op(&mut self) {
        self.forget_plc();
    }
    fn comm_lost(&mut self) {
        self.forget_plc();
    }
}
