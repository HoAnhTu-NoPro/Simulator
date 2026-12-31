//! CiA 402 servo drive with a motor and a linear axis attached.
//!
//! Positions are kept in millimetres on the machine; the fieldbus side uses
//! increments relative to the drive's own zero.

use crate::config::{AxisConfig, HARD_STOP, OVERTRAVEL};
use crate::device::{Buttons, Device, common_objects};
use crate::od::*;
use crate::sii;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Power {
    Off,
    Ready,
    SwitchedOn,
    Enabled,
    QuickStop,
    Fault,
}

pub const MODE_PP: i8 = 1;
pub const MODE_PV: i8 = 3;
pub const MODE_HOMING: i8 = 6;
pub const MODE_CSP: i8 = 8;
pub const MODE_CSV: i8 = 9;
pub const MODE_CST: i8 = 10;

pub const ERR_FOLLOWING: u16 = 0x8611;
pub const ERR_COMM: u16 = 0x7500;
pub const ERR_END_STOP: u16 = 0x7380;
pub const ERR_USER: u16 = 0xFF01;

/// Panel commands, by subindex of 0x2000.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Power = 1,
    Stop,
    JogNeg,
    JogPos,
    Move,
    Shuttle,
    Home,
    Reset,
}

const STEP: f64 = 0.0005; // s
const POS_GAIN: f64 = 80.0; // 1/s
const VEL_GAIN: f64 = 600.0; // 1/s
const HOME_CAM: f64 = 10.0; // mm, width of the home cam
const INDEX_PITCH: f64 = 10.0; // mm between encoder index marks

#[derive(Clone, Copy, PartialEq)]
enum HomeKind {
    Here,
    NegLimit,
    PosLimit,
    Cam,
    Index,
}

fn home_kind(method: i64) -> Option<HomeKind> {
    Some(match method {
        35 | 37 => HomeKind::Here,
        1 | 17 => HomeKind::NegLimit,
        2 | 18 => HomeKind::PosLimit,
        3..=14 | 19..=30 => HomeKind::Cam,
        33 | 34 => HomeKind::Index,
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq)]
enum HomeStage {
    Search,
    Stop,
    Leave,
}

#[derive(Clone, Copy)]
struct Homing {
    stage: HomeStage,
    method: i64,
    fast: f64,
    slow: f64,
    acc: f64,
}

/// Speed and acceleration of the internal position profile, in mm.
#[derive(Clone, Copy)]
struct Profile {
    vel: f64,
    acc: f64,
    dec: f64,
}

/// Endless travel between two machine positions, started from the panel.
struct Shuttle {
    ends: [f64; 2],
    next: usize,
    dwell: f64,
    since: Option<f64>,
}

/// Operation from the panel instead of the PLC.
struct Manual {
    profile: Profile,
    shuttle: Option<Shuttle>,
}

pub struct Drive {
    pub cfg: AxisConfig,
    pub od: Od,
    pub power: Power,
    pub fault: u16,
    prev_cw: u16,
    t: f64,
    pub pos: f64,
    pub vel: f64,
    /// Per mille of the rated force.
    pub torque: f64,
    /// Machine position where the drive reads 0.
    pub offset: f64,
    pub jam: bool,
    pub force_neg: bool,
    pub force_pos: bool,
    pub probe: bool,
    probe_prev: bool,
    err_since: Option<f64>,
    pub mode: i8,
    ref_from: f64,
    ref_to: f64,
    ref_at: f64,
    ref_period: f64,
    /// Position setpoint after interpolation.
    pub reference: f64,
    ref_vel: f64,
    /// Velocity of the internal profile generator.
    gen_vel: f64,
    pp_target: Option<f64>,
    pp_ack: bool,
    homing: Option<Homing>,
    homed: bool,
    home_err: bool,
    /// Homed since power-up, for the display.
    pub referenced: bool,
    manual: Option<Manual>,
    /// The slave is in OP, so the drive belongs to the PLC.
    op: bool,
    buttons: Buttons,
}

impl Device for Drive {
    fn kind(&self) -> &'static sii::Kind {
        &sii::DRIVE
    }

    fn od(&self) -> &Od {
        &self.od
    }
    fn od_mut(&mut self) -> &mut Od {
        &mut self.od
    }

    fn live(&self, k: u32) -> Option<i64> {
        let cpm = self.cfg.counts_per_mm;
        Some(match (k >> 8) as u16 {
            0x1001 => (self.power == Power::Fault) as i64,
            0x603F => self.fault as i64,
            0x6041 => self.status() as i64,
            0x6061 => self.mode as i64,
            0x6062 => self.counts(self.reference),
            0x6063 | 0x6064 => self.counts(self.pos),
            0x606B => i32_of(self.ref_vel * cpm),
            0x606C => i32_of(self.vel * cpm),
            0x6074 | 0x6077 | 0x6078 => self.torque.round() as i64,
            0x60F4 => i32_of((self.reference - self.pos) * cpm),
            0x60FD => self.inputs(),
            0x2000 if k as u8 > 0 => self.buttons.get(k as u8, self.t) as i64,
            _ => return None,
        })
    }

    fn check(&self, index: u16, v: i64) -> Result<(), u32> {
        match index {
            0x605A if !(0..=7).contains(&v) => Err(ABORT_RANGE),
            0x6098 if home_kind(v).is_none() => Err(ABORT_RANGE),
            _ => Ok(()),
        }
    }

    fn written(&mut self, index: u16) {
        if index >= 0x6000 {
            self.control();
        }
    }

    fn advance(&mut self, t: f64) {
        self.advance_to(t);
    }

    fn new_outputs(&mut self, t: f64, period: f64) {
        if self.manual.is_some() {
            return;
        }
        let was = self.power;
        self.control();
        if self.mode != MODE_CSP {
            return;
        }
        let to = self.machine((self.od.val(0x607A, 0) + self.od.val(0x60B0, 0)) as i32 as i64);
        // The first setpoint after enabling is taken without interpolation.
        self.ref_from = if was == Power::Enabled { self.ref_to } else { to };
        self.ref_to = to;
        self.ref_at = t;
        self.ref_period = period.clamp(0.0002, 0.1);
    }

    fn enter_op(&mut self) {
        self.set_manual(false); // the PLC takes over
        self.op = true;
        self.buttons = Buttons::default(); // pressed for a PLC that was not there
    }

    fn leave_op(&mut self) {
        self.op = false;
        if self.manual.is_none() {
            self.switch_off();
        }
        self.clear_controlword();
    }

    fn comm_lost(&mut self) {
        self.op = false;
        if self.manual.is_none() && matches!(self.power, Power::SwitchedOn | Power::Enabled | Power::QuickStop) {
            self.set_fault(ERR_COMM);
        }
        self.clear_controlword();
    }
}

fn approach(v: f64, to: f64, dv: f64) -> f64 {
    if v < to { (v + dv).min(to) } else { (v - dv).max(to) }
}

fn i32_of(v: f64) -> i64 {
    v.round().clamp(i32::MIN as f64, i32::MAX as f64) as i64
}

impl Drive {
    pub fn new(cfg: &AxisConfig) -> Drive {
        let cpm = cfg.counts_per_mm;
        let mut o = common_objects(&sii::DRIVE, 0x0002_0192);
        let fixed: &[(u16, u8, u8, i64)] = &[
            (0x6076, 0, 32, 1270),
            (0x6079, 0, 32, 325_000),
            (0x607D, 0, 8, 2),
            (0x6099, 0, 8, 2),
            (0x60B9, 0, 16, 0),
            (0x60BA, 0, 32, 0),
            (0x60BB, 0, 32, 0),
            (0x60BC, 0, 32, 0),
            (0x60BD, 0, 32, 0),
            (0x60C2, 0, 8, 2),
            (0x6502, 0, 32, 0x3A5), // PP, PV, HM, CSP, CSV, CST
            // Computed in `read`:
            (0x603F, 0, 16, 0),
            (0x6041, 0, 16, 0),
            (0x6061, 0, 8, 0),
            (0x6062, 0, 32, 0),
            (0x6063, 0, 32, 0),
            (0x6064, 0, 32, 0),
            (0x606B, 0, 32, 0),
            (0x606C, 0, 32, 0),
            (0x6074, 0, 16, 0),
            (0x6077, 0, 16, 0),
            (0x6078, 0, 16, 0),
            (0x60F4, 0, 32, 0),
            (0x60FD, 0, 32, 0),
        ];
        for &(i, s, bits, v) in fixed {
            o.add(i, s, bits, false, v);
        }
        let mm = |v: f64| i32_of(v * cpm);
        let writable: &[(u16, u8, u8, i64)] = &[
            (0x6040, 0, 16, 0),
            (0x605A, 0, 16, 2),
            (0x605B, 0, 16, 1),
            (0x605C, 0, 16, 1),
            (0x605D, 0, 16, 1),
            (0x605E, 0, 16, 2),
            (0x6060, 0, 8, MODE_CSP as i64),
            (0x6065, 0, 32, mm(10.0)),
            (0x6066, 0, 16, 100),
            (0x6067, 0, 32, mm(0.05).max(1)),
            (0x6068, 0, 16, 0),
            (0x6071, 0, 16, 0),
            (0x6072, 0, 16, 1000),
            (0x607A, 0, 32, 0),
            (0x607C, 0, 32, 0),
            (0x607D, 1, 32, 0),
            (0x607D, 2, 32, 0),
            (0x607E, 0, 8, 0),
            (0x607F, 0, 32, mm(cfg.max_velocity_mm_s)),
            (0x6080, 0, 32, 6000),
            (0x6081, 0, 32, mm(100.0)),
            (0x6083, 0, 32, mm(1000.0)),
            (0x6084, 0, 32, mm(1000.0)),
            (0x6085, 0, 32, mm(5000.0)),
            (0x6086, 0, 16, 0),
            (0x6098, 0, 8, 35),
            (0x6099, 1, 32, mm(50.0)),
            (0x6099, 2, 32, mm(5.0)),
            (0x609A, 0, 32, mm(500.0)),
            (0x60B0, 0, 32, 0),
            (0x60B1, 0, 32, 0),
            (0x60B2, 0, 16, 0),
            (0x60B8, 0, 16, 0),
            (0x60C2, 1, 8, 1),
            (0x60C2, 2, 8, -3),
            (0x60C5, 0, 32, mm(cfg.max_acceleration_mm_s2)),
            (0x60C6, 0, 32, mm(cfg.max_acceleration_mm_s2)),
            (0x60FF, 0, 32, 0),
        ];
        for &(i, s, bits, v) in writable {
            o.add(i, s, bits, true, v);
        }
        for i in [0x608F, 0x6091, 0x6092, 0x6096] {
            o.add(i, 0, 8, false, 2);
            o.add(i, 1, 32, true, 1);
            o.add(i, 2, 32, true, 1);
        }
        let p = cfg.start_position_mm;
        Drive {
            cfg: cfg.clone(),
            od: o,
            power: Power::Off,
            fault: 0,
            prev_cw: 0,
            t: 0.0,
            pos: p,
            vel: 0.0,
            torque: 0.0,
            offset: cfg.zero_mm,
            jam: false,
            force_neg: false,
            force_pos: false,
            probe: false,
            probe_prev: false,
            err_since: None,
            mode: 0,
            ref_from: p,
            ref_to: p,
            ref_at: 0.0,
            ref_period: 0.0,
            reference: p,
            ref_vel: 0.0,
            gen_vel: 0.0,
            pp_target: None,
            pp_ack: false,
            homing: None,
            homed: false,
            home_err: false,
            referenced: false,
            manual: None,
            op: false,
            buttons: Buttons::default(),
        }
    }

    // ---- object access ----

    fn mm(&self, index: u16, sub: u8) -> f64 {
        self.od.val(index, sub) as f64 / self.cfg.counts_per_mm
    }

    fn counts(&self, p: f64) -> i64 {
        ((p - self.offset) * self.cfg.counts_per_mm).round() as i64 as i32 as i64
    }

    fn machine(&self, counts: i64) -> f64 {
        counts as f64 / self.cfg.counts_per_mm + self.offset
    }

    // ---- sensors and status ----

    pub fn neg_limit(&self) -> bool {
        self.force_neg || self.pos <= -OVERTRAVEL
    }
    pub fn pos_limit(&self) -> bool {
        self.force_pos || self.pos >= self.cfg.stroke_mm + OVERTRAVEL
    }
    pub fn home_switch(&self) -> bool {
        (self.pos - self.cfg.home_switch_mm).abs() <= HOME_CAM / 2.0
    }

    fn inputs(&self) -> i64 {
        self.neg_limit() as i64 | (self.pos_limit() as i64) << 1 | (self.home_switch() as i64) << 2 | (self.probe as i64) << 16
    }

    pub fn controlword(&self) -> u16 {
        self.od.val(0x6040, 0) as u16
    }

    pub fn status(&self) -> u16 {
        let mut w = match self.power {
            Power::Off => 0x0040,
            Power::Ready => 0x0031,
            Power::SwitchedOn => 0x0033,
            Power::Enabled => 0x0037,
            Power::QuickStop => 0x0017,
            Power::Fault => 0x0008,
        };
        if self.manual.is_none() {
            w |= 0x0200; // remote: the PLC is in charge
        }
        if self.neg_limit() || self.pos_limit() {
            w |= 0x0800;
        }
        let on = self.power == Power::Enabled;
        let still = self.vel.abs() < 0.05;
        let (reached, bit12) = match self.mode {
            MODE_PP => (on && self.pp_target.is_none() && (self.reference - self.pos).abs() <= self.mm(0x6067, 0), self.pp_ack),
            MODE_PV => (on && (self.vel - self.mm(0x60FF, 0)).abs() < 1.0, still),
            MODE_HOMING => (self.homing.is_none() && still, self.homed && self.homing.is_none()),
            _ => (on, on), // bit 12: the drive follows the command value
        };
        w |= (reached as u16) << 10 | (bit12 as u16) << 12;
        if self.mode == MODE_HOMING && self.home_err {
            w |= 0x2000;
        }
        w
    }

    // ---- power state machine ----

    pub fn set_fault(&mut self, code: u16) {
        if self.power != Power::Fault {
            self.power = Power::Fault;
            self.fault = code;
            self.homing = None;
            self.pp_target = None;
            if let Some(m) = &mut self.manual {
                m.shuttle = None;
            }
        }
    }

    fn switch_off(&mut self) {
        if self.power != Power::Fault {
            self.power = Power::Off;
        }
        self.homing = None;
        self.pp_target = None;
    }

    /// The PLC program is no longer there, so its inputs and reports are void.
    fn clear_controlword(&mut self) {
        self.buttons = Buttons::default();
        for e in sii::PANEL_RX {
            self.od.set(e.key(), 0);
        }
        self.prev_cw = 0;
        self.od.set(key(0x6040, 0), 0);
    }

    /// Makes the current position the setpoint.
    fn hold(&mut self) {
        self.reference = self.pos;
        self.ref_from = self.pos;
        self.ref_to = self.pos;
        self.ref_vel = 0.0;
        self.gen_vel = 0.0;
        self.pp_target = None;
        self.homing = None;
        self.err_since = None;
    }

    /// Evaluates the controlword and the requested mode.
    fn control(&mut self) {
        if self.manual.is_some() {
            return;
        }
        let cw = self.controlword();
        let m = self.od.val(0x6060, 0) as i8;
        if m != self.mode && matches!(m, 0 | MODE_PP | MODE_PV | MODE_HOMING | MODE_CSP | MODE_CSV | MODE_CST) {
            let v = self.ref_vel;
            self.mode = m;
            self.hold();
            self.gen_vel = v;
            self.homed = false;
            self.home_err = false;
        }
        let rise = cw & !self.prev_cw;
        self.prev_cw = cw;
        use Power::*;
        match self.power {
            Fault => {
                if rise & 0x80 != 0 {
                    self.reset_fault();
                }
                return;
            }
            Off => {
                if cw & 0x87 == 0x06 {
                    self.power = Ready;
                }
                return;
            }
            _ => {}
        }
        if cw & 0x82 == 0 {
            self.power = Off; // disable voltage
        } else if cw & 0x86 == 0x02 {
            // quick stop
            match self.power {
                Enabled => {
                    self.power = QuickStop;
                    self.gen_vel = self.vel;
                    self.pp_target = None;
                    self.homing = None;
                }
                Ready | SwitchedOn => self.power = Off,
                _ => {}
            }
        } else if cw & 0x87 == 0x06 {
            if self.power != QuickStop {
                self.power = Ready;
            }
        } else if cw & 0x8F == 0x07 {
            if matches!(self.power, Ready | Enabled) {
                self.power = SwitchedOn;
            }
        } else if cw & 0x8F == 0x0F {
            match self.power {
                Ready => self.power = SwitchedOn,
                SwitchedOn | QuickStop => {
                    self.power = Enabled;
                    self.hold();
                }
                _ => {}
            }
        }
        if self.power != Enabled {
            return;
        }
        match self.mode {
            MODE_PP => {
                if rise & 0x10 != 0 {
                    let p = self.mm(0x607A, 0);
                    self.pp_target = Some(if cw & 0x40 != 0 { self.reference + p } else { p + self.offset });
                    self.pp_ack = true;
                }
                if cw & 0x10 == 0 {
                    self.pp_ack = false;
                }
            }
            MODE_HOMING => {
                if rise & 0x10 != 0 {
                    self.start_homing(Homing {
                        stage: HomeStage::Search,
                        method: self.od.val(0x6098, 0),
                        fast: self.mm(0x6099, 1).max(0.1),
                        slow: self.mm(0x6099, 2).max(0.1),
                        acc: self.mm(0x609A, 0).max(1.0),
                    });
                }
                if cw & 0x10 == 0 {
                    self.homing = None;
                }
            }
            _ => {}
        }
    }

    pub fn reset_fault(&mut self) {
        if self.power == Power::Fault && self.vel.abs() < 1.0 {
            self.power = Power::Off;
            self.fault = 0;
        }
    }

    fn start_homing(&mut self, h: Homing) {
        self.homed = false;
        self.home_err = false;
        self.gen_vel = 0.0;
        self.homing = Some(h);
    }

    // ---- panel buttons for the PLC ----

    pub fn is_pressed(&self, b: Button) -> bool {
        self.buttons.get(b as u8, self.t)
    }

    pub fn hold_button(&mut self, b: Button, on: bool) {
        self.buttons.hold(b as u8, on);
    }

    pub fn click_button(&mut self, b: Button) {
        self.buttons.click(b as u8, self.t);
    }

    pub fn set_home_method(&mut self, method: i64) {
        self.od.set(key(0x6098, 0), method);
    }

    // ---- panel operation without a PLC ----

    pub fn is_manual(&self) -> bool {
        self.manual.is_some()
    }

    /// Does nothing in OP: the window may still show the drive as free when the
    /// PLC has just taken it.
    pub fn set_manual(&mut self, on: bool) {
        if on == self.manual.is_some() || on && self.op {
            return;
        }
        self.switch_off();
        self.clear_controlword();
        self.manual = on.then_some(Manual { profile: Profile { vel: 100.0, acc: 1000.0, dec: 1000.0 }, shuttle: None });
        self.mode = if on { MODE_PP } else { 0 };
        self.homed = false;
        self.home_err = false;
    }

    pub fn manual_power(&mut self, on: bool) {
        if self.manual.is_none() {
            return;
        }
        if on && self.power == Power::Off {
            self.mode = MODE_PP;
            self.power = Power::Enabled;
            self.hold();
        } else if !on {
            self.manual_stop();
            self.switch_off();
        }
    }

    /// Ends every motion that the panel started; the axis ramps down.
    pub fn manual_stop(&mut self) {
        if let Some(m) = &mut self.manual {
            m.shuttle = None;
            self.pp_target = None;
            if self.homing.take().is_some() {
                self.mode = MODE_PP;
            }
            self.end_follow();
        }
    }

    fn panel(&mut self, vel: f64, acc: f64) -> Result<(), String> {
        if self.power != Power::Enabled {
            return Err("Hãy cấp nguồn cho trục trước".into());
        }
        if self.homing.is_some() {
            return Err("Trục đang về home".into());
        }
        if self.follows() {
            return Err("Trục đang chạy nội suy".into());
        }
        let Some(m) = &mut self.manual else { return Err("Trục đang do PLC điều khiển".into()) };
        let vel = vel.clamp(0.1, self.cfg.max_velocity_mm_s);
        let acc = acc.clamp(1.0, self.cfg.max_acceleration_mm_s2 * 0.9);
        m.profile = Profile { vel, acc, dec: acc };
        m.shuttle = None;
        self.mode = MODE_PP;
        Ok(())
    }

    fn inside(&self, target: f64) -> Result<f64, String> {
        let p = target + self.offset;
        let (lo, hi) = self.stroke();
        if p < -1e-6 || p > self.cfg.stroke_mm + 1e-6 {
            return Err(format!("Vị trí phải từ {lo:.1} đến {hi:.1} mm"));
        }
        Ok(p)
    }

    /// Moves to a drive position in mm.
    pub fn manual_move(&mut self, target: f64, vel: f64, acc: f64) -> Result<(), String> {
        let p = self.inside(target)?;
        self.panel(vel, acc)?;
        self.pp_target = Some(p);
        Ok(())
    }

    /// Moves toward an end of the stroke until `manual_stop`.
    pub fn manual_jog(&mut self, positive: bool, vel: f64, acc: f64) -> Result<(), String> {
        let end = if positive { self.cfg.stroke_mm } else { 0.0 };
        self.panel(vel, acc)?;
        self.pp_target = Some(end);
        Ok(())
    }

    pub fn manual_shuttle(&mut self, a: f64, b: f64, dwell: f64, vel: f64, acc: f64) -> Result<(), String> {
        let ends = [self.inside(a)?, self.inside(b)?];
        self.panel(vel, acc)?;
        self.pp_target = Some(ends[0]);
        if let Some(m) = &mut self.manual {
            m.shuttle = Some(Shuttle { ends, next: 1, dwell: dwell.clamp(0.0, 60.0), since: None });
        }
        Ok(())
    }

    pub fn manual_home(&mut self, method: i64, vel: f64, acc: f64) -> Result<(), String> {
        self.panel(vel, acc)?;
        self.pp_target = None;
        self.reference = self.pos;
        self.mode = MODE_HOMING;
        // A search that is too fast cannot stop between the switch and the end.
        let fast = vel.clamp(1.0, 150.0);
        self.start_homing(Homing { stage: HomeStage::Search, method, fast, slow: (fast / 10.0).max(1.0), acc: acc.max(100.0) });
        Ok(())
    }

    pub fn is_shuttling(&self) -> bool {
        self.manual.as_ref().is_some_and(|m| m.shuttle.is_some())
    }

    pub fn is_homing(&self) -> bool {
        self.homing.is_some()
    }

    pub fn homing_failed(&self) -> bool {
        self.home_err
    }

    // ---- setpoints from a two-axis path ----

    /// Setpoint in the coordinates of the drive.
    pub fn setpoint(&self) -> f64 {
        self.reference - self.offset
    }

    /// Ends of the stroke in the coordinates of the drive.
    pub fn stroke(&self) -> (f64, f64) {
        (-self.offset, self.cfg.stroke_mm - self.offset)
    }

    pub fn can_follow(&self) -> bool {
        let free = self.homing.is_none() && self.pp_target.is_none() && self.gen_vel == 0.0 && !self.is_shuttling();
        self.manual.is_some() && self.power == Power::Enabled && free
    }

    pub fn start_follow(&mut self, vel: f64, acc: f64) {
        if let Some(m) = &mut self.manual {
            m.profile = Profile { vel, acc, dec: acc };
        }
        self.mode = MODE_CSP;
        self.ref_to = self.reference;
        self.ref_from = self.reference;
    }

    /// False as soon as anything else moves or stops the axis.
    pub fn follows(&self) -> bool {
        self.manual.is_some() && self.power == Power::Enabled && self.mode == MODE_CSP
    }

    pub fn follow(&mut self, t: f64, position: f64, period: f64) {
        self.ref_from = self.ref_to;
        self.ref_to = position + self.offset;
        self.ref_at = t;
        self.ref_period = period;
    }

    /// Hands the axis back to the panel; a speed that is left ramps down.
    pub fn end_follow(&mut self) {
        if self.follows() {
            self.mode = MODE_PP;
            self.gen_vel = self.ref_vel;
        }
    }

    fn run_panel(&mut self) {
        if self.mode == MODE_HOMING && self.homing.is_none() && self.gen_vel == 0.0 {
            self.mode = MODE_PP;
        }
        let settled = self.pp_target.is_none() && self.gen_vel == 0.0;
        let t = self.t;
        let Some(Manual { shuttle: Some(s), .. }) = &mut self.manual else { return };
        if !settled {
            s.since = None;
        } else if t - *s.since.get_or_insert(t) >= s.dwell {
            self.pp_target = Some(s.ends[s.next]);
            s.next ^= 1;
            s.since = None;
        }
    }

    // ---- motion ----

    fn advance_to(&mut self, t: f64) {
        if t - self.t > 1.0 {
            self.t = t - 1.0; // the host slept; do not replay the gap
        }
        while self.t + STEP <= t {
            self.t += STEP;
            self.step(STEP);
        }
    }

    fn step(&mut self, h: f64) {
        let max_acc = self.cfg.max_acceleration_mm_s2;
        let max_force = self.cfg.mass_kg * max_acc / 1000.0 * 1.3; // N, leaves room for friction
        let friction = 0.05 * max_force;
        let vmax = self.cfg.max_velocity_mm_s.min(self.mm(0x607F, 0));
        let halt = self.manual.is_none() && self.controlword() & 0x100 != 0;
        if self.manual.is_some() && self.power == Power::Enabled {
            self.run_panel();
        }

        let mut closed = false; // position loop closed
        let mut motor = true;
        let mut force_mode = false;
        let mut vcmd = 0.0;
        match self.power {
            Power::QuickStop => {
                self.gen_vel = approach(self.gen_vel, 0.0, self.mm(0x6085, 0).max(1.0) * h);
                vcmd = self.gen_vel;
                self.reference = self.pos;
                self.ref_vel = self.gen_vel;
                if self.gen_vel == 0.0 && self.vel.abs() < 0.5 && self.od.val(0x605A, 0) <= 4 {
                    self.power = Power::Off;
                }
            }
            Power::Enabled => match self.mode {
                MODE_CSP => {
                    closed = true;
                    let period = self.ref_period.max(0.0002);
                    let dt = self.t - self.ref_at;
                    self.reference = self.ref_from + (self.ref_to - self.ref_from) * (dt / period).clamp(0.0, 1.0);
                    self.ref_vel = if dt < 2.0 * period { (self.ref_to - self.ref_from) / period } else { 0.0 };
                    vcmd = self.ref_vel + self.mm(0x60B1, 0);
                }
                MODE_CSV => {
                    self.ref_vel = self.mm(0x60FF, 0) + self.mm(0x60B1, 0);
                    self.reference = self.pos;
                    vcmd = self.ref_vel;
                }
                MODE_CST => {
                    force_mode = true;
                    self.reference = self.pos;
                    self.ref_vel = self.vel;
                }
                MODE_PV => {
                    let to = if halt { 0.0 } else { self.mm(0x60FF, 0) };
                    let slower = to.abs() < self.gen_vel.abs();
                    let ramp = self.mm(if slower { 0x6084 } else { 0x6083 }, 0).max(1.0);
                    self.gen_vel = approach(self.gen_vel, to, ramp * h);
                    self.reference = self.pos;
                    self.ref_vel = self.gen_vel;
                    vcmd = self.gen_vel;
                }
                MODE_PP => {
                    closed = true;
                    self.profile(h, halt, vmax);
                    vcmd = self.gen_vel;
                }
                MODE_HOMING => {
                    closed = true;
                    self.home_step(h);
                    self.reference += self.gen_vel * h;
                    self.ref_vel = self.gen_vel;
                    vcmd = self.gen_vel;
                }
                _ => closed = true,
            },
            _ => {
                motor = false;
                self.reference = self.pos;
                self.ref_vel = 0.0;
                self.gen_vel = 0.0;
            }
        }

        let mut force = 0.0;
        let mut acc;
        if !motor {
            acc = (approach(self.vel, 0.0, max_acc.max(1000.0) * h) - self.vel) / h; // brake
        } else if force_mode {
            force = self.od.val(0x6071, 0) as f64 / 1000.0 * max_force;
            let along = if self.vel != 0.0 { self.vel } else { force };
            let net = if self.vel == 0.0 && force.abs() <= friction { 0.0 } else { force - friction.copysign(along) };
            acc = net / self.cfg.mass_kg * 1000.0;
            if self.vel != 0.0 && (self.vel + acc * h) * self.vel < 0.0 && force.abs() <= friction {
                acc = -self.vel / h; // friction stops the axis, it does not reverse it
            }
            if self.vel.abs() >= vmax && self.vel * acc > 0.0 {
                acc = 0.0;
            }
        } else {
            if closed {
                vcmd += POS_GAIN * (self.reference - self.pos);
            }
            vcmd = vcmd.clamp(-vmax, vmax);
            acc = ((vcmd - self.vel) * VEL_GAIN).clamp(-max_acc, max_acc);
            force = self.cfg.mass_kg * acc / 1000.0;
            if self.vel.abs() > 0.01 {
                force += friction.copysign(self.vel);
            }
        }
        if self.jam {
            self.vel = 0.0;
            acc = 0.0;
        }
        self.vel += acc * h;
        self.pos += self.vel * h;
        self.torque += (force / max_force * 1000.0 - self.torque) * (h / 0.002).min(1.0);

        let (lo, hi) = (-HARD_STOP, self.cfg.stroke_mm + HARD_STOP);
        if self.pos < lo || self.pos > hi {
            let hit = self.vel.abs() > 1.0;
            self.pos = self.pos.clamp(lo, hi);
            self.vel = 0.0;
            if hit && motor {
                self.set_fault(ERR_END_STOP);
            }
        }
        let window = self.od.val(0x6065, 0);
        if closed && self.power == Power::Enabled && window != 0xFFFF_FFFF && (self.reference - self.pos).abs() > self.mm(0x6065, 0) {
            let since = *self.err_since.get_or_insert(self.t);
            if self.t - since >= self.od.val(0x6066, 0) as f64 / 1000.0 {
                self.set_fault(ERR_FOLLOWING);
            }
        } else {
            self.err_since = None;
        }
        self.touch_probe();
    }

    /// Trapezoidal velocity profile toward `pp_target`.
    fn profile(&mut self, h: f64, halt: bool, vmax: f64) {
        if self.pp_target.is_some() || self.gen_vel != 0.0 {
            let p = match &self.manual {
                Some(m) => m.profile,
                None => Profile { vel: self.mm(0x6081, 0), acc: self.mm(0x6083, 0).max(1.0), dec: self.mm(0x6084, 0).max(1.0) },
            };
            let mut want = 0.0;
            if let Some(target) = self.pp_target.filter(|_| !halt) {
                let dist = target - self.reference;
                want = p.vel.min(vmax).min((2.0 * p.dec * dist.abs()).sqrt()).copysign(dist);
            }
            let ramp = if want.abs() < self.gen_vel.abs() { p.dec * 1.05 } else { p.acc };
            self.gen_vel = approach(self.gen_vel, want, ramp * h);
            match self.pp_target {
                Some(target) if !halt && (target - self.reference).abs() <= self.gen_vel.abs() * h + 1e-6 => {
                    self.reference = target;
                    self.gen_vel = 0.0;
                    self.pp_target = None;
                }
                _ => self.reference += self.gen_vel * h,
            }
        }
        self.ref_vel = self.gen_vel;
    }

    /// Searches the switch, stops on it, leaves it slowly and takes the edge.
    fn home_step(&mut self, h: f64) {
        let Some(mut p) = self.homing else {
            self.gen_vel = approach(self.gen_vel, 0.0, self.mm(0x6085, 0).max(1.0) * h);
            return;
        };
        let ramp = p.acc * h;
        let (active, dir) = match home_kind(p.method) {
            Some(HomeKind::NegLimit) => (self.neg_limit(), -1.0),
            Some(HomeKind::PosLimit) => (self.pos_limit(), 1.0),
            Some(HomeKind::Cam) => (self.home_switch(), if self.pos > self.cfg.home_switch_mm { -1.0 } else { 1.0 }),
            Some(HomeKind::Index) => {
                let dir = if p.method == 33 { -1.0 } else { 1.0 };
                self.gen_vel = approach(self.gen_vel, dir * p.slow, ramp);
                if (self.pos / INDEX_PITCH).floor() != ((self.pos - self.vel * h) / INDEX_PITCH).floor() {
                    self.home_done();
                }
                return;
            }
            Some(HomeKind::Here) | None => return self.home_done(),
        };
        let cam = home_kind(p.method) == Some(HomeKind::Cam);
        match p.stage {
            HomeStage::Search => {
                if active {
                    p.stage = HomeStage::Stop;
                } else if cam && (dir < 0.0 && self.neg_limit() || dir > 0.0 && self.pos_limit()) {
                    self.home_err = true;
                    self.homing = None;
                    return;
                } else {
                    self.gen_vel = approach(self.gen_vel, dir * p.fast, ramp);
                }
            }
            HomeStage::Stop => {
                self.gen_vel = approach(self.gen_vel, 0.0, ramp.max(self.mm(0x6085, 0) * h));
                if self.gen_vel == 0.0 {
                    p.stage = HomeStage::Leave;
                }
            }
            HomeStage::Leave => {
                let out = if cam { -1.0 } else { -dir };
                self.gen_vel = approach(self.gen_vel, out * p.slow, ramp);
                if !active {
                    return self.home_done();
                }
            }
        }
        self.homing = Some(p);
    }

    fn home_done(&mut self) {
        let origin = if self.manual.is_some() { 0.0 } else { self.mm(0x607C, 0) };
        self.offset = self.pos - origin;
        self.reference = self.pos;
        self.gen_vel = 0.0;
        self.homing = None;
        self.homed = true;
        self.referenced = true;
    }

    /// Probe 1 on the positive edge of the panel input.
    fn touch_probe(&mut self) {
        let f = self.od.val(0x60B8, 0);
        let mut st = self.od.val(0x60B9, 0);
        if f & 1 == 0 {
            st = 0;
        } else {
            st |= 1;
            if f & 0x10 == 0 {
                st &= !2;
            } else if self.probe && !self.probe_prev && (f & 2 != 0 || st & 2 == 0) {
                st |= 2;
                self.od.set(key(0x60BA, 0), self.counts(self.pos));
            }
        }
        self.od.set(key(0x60B9, 0), st);
        self.probe_prev = self.probe;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::set_entries;

    fn run(d: &mut Drive, ms: usize) {
        for _ in 0..ms / 4 + 1 {
            let t = d.t + 0.004;
            d.new_outputs(t, 0.004);
            d.advance(t);
        }
    }

    fn enabled(mode: i8, at: f64) -> Drive {
        let mut d = Drive::new(&AxisConfig { start_position_mm: at, home_switch_mm: 20.0, ..Default::default() });
        d.od.set(key(0x6060, 0), mode as i64);
        d.od.set(key(0x607A, 0), (at * 10000.0) as i64);
        for cw in [0, 6, 7, 15] {
            d.od.set(key(0x6040, 0), cw);
            run(&mut d, 5);
        }
        assert_eq!(d.power, Power::Enabled);
        d
    }

    #[test]
    fn profile_position_reaches_target() {
        let mut d = enabled(MODE_PP, 0.0);
        d.od.set(key(0x607A, 0), 2_000_000);
        d.od.set(key(0x6040, 0), 0x1F);
        run(&mut d, 1000);
        assert_eq!(d.status() & 0x0400, 0, "target reached too early");
        run(&mut d, 2000);
        assert!((d.pos - 200.0).abs() < 0.01, "pos {}", d.pos);
        assert_ne!(d.status() & 0x0400, 0);
    }

    #[test]
    fn homing_methods_take_the_right_edge() {
        for (m, want) in [(17, -5.0), (18, 1005.0), (24, 15.0), (35, 100.0)] {
            let mut d = enabled(MODE_HOMING, 100.0);
            d.od.set(key(0x6098, 0), m);
            d.od.set(key(0x6099, 1), 1_000_000);
            d.od.set(key(0x6040, 0), 0x1F);
            run(&mut d, 12000);
            assert!(d.homed && d.referenced, "method {m} did not finish");
            assert!((d.offset - want).abs() < 0.05, "method {m}: {} instead of {want}", d.offset);
        }
    }

    #[test]
    fn jam_raises_a_following_error_that_can_be_reset() {
        let mut d = enabled(MODE_CSP, 0.0);
        d.jam = true;
        for i in 0..200 {
            d.od.set(key(0x607A, 0), i * 4000);
            run(&mut d, 1);
        }
        assert_eq!(d.fault, ERR_FOLLOWING);
        d.jam = false;
        for cw in [0, 0x80] {
            d.od.set(key(0x6040, 0), cw);
            run(&mut d, 8);
        }
        assert_eq!(d.power, Power::Off);
    }

    #[test]
    fn panel_data_is_packed_by_bits() {
        let mut d = Drive::new(&AxisConfig::default());
        let tx = d.od.mapping(0x1C13, 2);
        let mut out = vec![0xFF; byte_len(&tx)];
        d.hold_button(Button::Power, true);
        d.click_button(Button::Move);
        set_entries(&mut d.od, &[250.0, 1000.0, 12.5, 0.0, 0.0, 0.0, 0.0, 0.0]);
        d.pack(&tx, &mut out);
        let own = byte_len(&d.od.mapping(0x1C13, 1));
        assert_eq!((own, out.len()), (30, 64));
        assert_eq!(out[own..own + 2], [0b0001_0001, 0]);
        assert_eq!(out[own + 2..own + 6], 250f32.to_le_bytes());
        assert_eq!(out[own + 10..own + 14], 12.5f32.to_le_bytes());
        d.advance(0.3);
        d.pack(&tx, &mut out);
        assert_eq!(out[own], 1, "a click ends by itself, a held button does not");

        let rx = d.od.mapping(0x1C12, 2);
        let mut data = vec![0; byte_len(&rx)];
        assert_eq!(data.len(), 20);
        data[16] = 0b0001_0100;
        data[18] = 77;
        d.unpack(&rx, &data);
        let seen: Vec<i64> = (1..=5).map(|i| d.od.val(0x2010, i)).collect();
        assert_eq!((seen, d.od.val(0x2011, 0)), (vec![0, 0, 1, 0, 1], 77));
        d.leave_op();
        assert!(!d.is_pressed(Button::Power) && d.od.val(0x2011, 0) == 0);
    }

    #[test]
    fn manual_operation_without_a_plc() {
        let mut d = Drive::new(&AxisConfig::default());
        d.set_manual(true);
        assert!(d.manual_move(100.0, 200.0, 2000.0).is_err(), "moved without power");
        d.manual_power(true);
        d.manual_move(100.0, 200.0, 2000.0).unwrap();
        run(&mut d, 1500);
        assert!((d.pos - 100.0).abs() < 0.01, "pos {}", d.pos);
        assert!(d.manual_move(1500.0, 200.0, 2000.0).is_err(), "accepted a target outside the stroke");

        d.manual_jog(false, 100.0, 2000.0).unwrap();
        run(&mut d, 300);
        d.manual_stop();
        run(&mut d, 300);
        assert!(d.vel.abs() < 0.01 && d.pos > 50.0 && d.pos < 90.0, "pos {} vel {}", d.pos, d.vel);
        d.manual_jog(true, 1500.0, 9000.0).unwrap();
        run(&mut d, 3000);
        assert!((d.pos - 1000.0).abs() < 0.05 && d.fault == 0, "jog must end inside the stroke: {} {:X}", d.pos, d.fault);

        d.manual_home(24, 100.0, 1000.0).unwrap();
        run(&mut d, 15000);
        assert!(d.referenced && (d.offset - 95.0).abs() < 0.05, "offset {}", d.offset);
        d.manual_shuttle(0.0, 50.0, 0.1, 200.0, 2000.0).unwrap();
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        for _ in 0..1500 {
            run(&mut d, 1);
            lo = lo.min(d.pos - d.offset);
            hi = hi.max(d.pos - d.offset);
        }
        assert!(d.is_shuttling() && lo.abs() < 0.1 && (hi - 50.0).abs() < 0.1, "{lo} {hi}");

        d.set_manual(false);
        assert_eq!(d.power, Power::Off);
    }
}
