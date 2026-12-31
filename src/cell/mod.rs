//! Machines that a table describes: signals, settings, axes, steps and texts.
//! The window, the EtherCAT slaves and the CODESYS sample all come out of the
//! table, so a machine adds only its mechanics, its program and its picture.
//!
//! Every machine has three servo axes, an operator panel and I/O modules.

mod codesys;
pub mod filler;
#[cfg(test)]
pub mod rig;
pub mod saw;
pub mod sorter;
#[cfg(test)]
mod st;
pub mod storage;
pub mod wrapper;

pub use crate::gui::Scene;
pub use crate::path::Point;
pub use crate::station::{Axis, Bits, Goal, Module};
pub use codesys::write as write_codesys;

use crate::config::{AxisConfig, Function};
use crate::sii;
use crate::station::{Plant, Signal};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// All machines, in the order of the window.
pub const SPECS: [&Spec; 5] = [&sorter::SPEC, &storage::SPEC, &filler::SPEC, &saw::SPEC, &wrapper::SPEC];

pub fn spec(f: Function) -> Option<&'static Spec> {
    SPECS.into_iter().find(|s| s.function == f)
}

// ---- the table ----

pub struct Spec {
    pub function: Function,
    /// Name for `--function` and in the settings.
    pub id: &'static str,
    pub title: &'static str,
    /// One line for the choice of functions.
    pub about: &'static str,
    /// Ends the names of the CODESYS objects, as in `FB_Sorter`.
    pub tag: &'static str,
    /// The operator panel as a slave: name, English words for its title, product code.
    pub slave: &'static str,
    pub english: &'static str,
    pub product: u32,
    pub machine: fn() -> Box<dyn Machine>,
    pub program: fn() -> Box<dyn Program>,
    pub axes: [AxisSpec; 3],
    /// Inputs from number 6 on and outputs from number 1 on, see `signals!`.
    pub inputs: &'static [Wire],
    pub outputs: &'static [Wire],
    /// Every input and output is wired to exactly one module.
    pub modules: &'static [Module<u8, u8>],
    pub entries: &'static [Entry],
    /// The steps that the program reports, then its counters.
    pub stations: &'static [StepList],
    pub counters: &'static [Counter],
    /// Error codes from 10 on. 1 to 4 are the same for all, see `error_text`.
    pub errors: &'static [(u16, &'static str)],
    /// Simulated faults: button and hint. Fault k is bit k of `Machine::faults`.
    pub faults: &'static [(&'static str, &'static str)],
    /// Buttons that do something to the machine from outside, see `Machine::act`.
    pub actions: &'static [(&'static str, &'static str)],
    /// What the button that clears the machine takes out.
    pub clear: &'static str,
    /// Name of `Machine::made` per minute.
    pub rate: &'static str,
    /// Views; the first is the default. Yaw and pitch in degrees, zoom, and the
    /// point in the middle of the picture.
    pub views: &'static [(&'static str, [f32; 3], Point)],
    /// Width and height in mm that the picture shows at zoom 1.
    pub size: [f64; 2],
    /// The point in the middle of the picture stays within these corners.
    pub bounds: (Point, Point),
}

/// One signal. Its variable is `b` and `var`.
pub struct Wire {
    pub name: &'static str,
    pub var: &'static str,
}

/// Lengths are in mm, or in degrees for a rotary axis. The encoders are absolute.
pub struct AxisSpec {
    pub name: &'static str,
    /// ASCII; ends the names `Truc_...` and `AxisSim_...` in CODESYS.
    pub var: &'static str,
    pub rotary: bool,
    pub stroke: f64,
    /// Machine position at which the axis reads 0.
    pub zero: f64,
    /// Machine position after power on.
    pub start: f64,
    pub vel: f64,
    pub acc: f64,
    pub mass: f64,
}

/// A setting of the window. Those with an English name go to the PLC.
pub struct Entry {
    /// Section of the panel; entries of one section stand together.
    pub section: &'static str,
    pub label: &'static str,
    /// Set by `entries!`, for example `fBeltVel`.
    pub var: &'static str,
    /// Name of the channel with its unit, like `belt velocity (mm/s)`.
    pub english: &'static str,
    pub default: f64,
    pub range: (f64, f64),
    pub digits: usize,
    pub unit: &'static str,
    /// A button takes the value from this axis while the machine is moved by hand.
    pub teach: Option<usize>,
}

impl Entry {
    pub const fn new(section: &'static str, label: &'static str, english: &'static str, unit: &'static str, default: f64, range: (f64, f64), digits: usize) -> Entry {
        Entry { section, label, var: "", english, default, range, digits, unit, teach: None }
    }
    /// A setting of the world around the machine, which the PLC does not get.
    pub const fn world(section: &'static str, label: &'static str, unit: &'static str, default: f64, range: (f64, f64), digits: usize) -> Entry {
        Entry::new(section, label, "", unit, default, range, digits)
    }
    pub const fn teach(mut self, axis: usize) -> Entry {
        self.teach = Some(axis);
        self
    }
    pub const fn named(mut self, var: &'static str) -> Entry {
        self.var = var;
        self
    }
    pub fn plc(&self) -> bool {
        !self.english.is_empty()
    }
}

/// The steps of one station. Its variable is `nStep` and `var`.
pub struct StepList {
    pub name: &'static str,
    pub var: &'static str,
    /// Name of the channel, like `head`.
    pub english: &'static str,
    pub text: fn(u16) -> &'static str,
}

/// Its variable is `n` and `var`.
pub struct Counter {
    pub name: &'static str,
    pub var: &'static str,
    pub english: &'static str,
}

/// Declares the signals of a machine: `signals!(In, 6; EyeIn = "Mắt thần vào", ...)`
/// makes `In::EyeIn` with the number 6 and so on, and the list `In::WIRES`.
macro_rules! signals {
    ($name:ident, $first:expr; $($var:ident = $text:literal),+ $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        #[allow(dead_code)]
        pub enum $name { Below = $first - 1, $($var),+ }
        impl $name {
            pub const WIRES: &'static [$crate::cell::Wire] = &[$($crate::cell::Wire { name: $text, var: stringify!($var) }),+];
        }
        impl $crate::station::Signal for $name {
            fn number(self) -> u8 { self as u8 }
        }
    };
}

pub(crate) use signals;

/// Declares the settings: `entries!(set; BeltVel = Entry::new(...), ...)` makes the
/// index `set::BeltVel` into the values `r`, and the list `set::LIST`.
macro_rules! entries {
    ($name:ident; $($var:ident = $entry:expr),+ $(,)?) => {
        #[allow(non_upper_case_globals, dead_code)]
        pub mod $name {
            use $crate::cell::*;
            enum Index { $($var),+ }
            $(pub const $var: usize = Index::$var as usize;)+
            pub const LIST: &[Entry] = &[$($entry.named(concat!("f", stringify!($var)))),+];
        }
    };
}

pub(crate) use entries;

// ---- what a machine brings along ----

/// The mechanics. World in mm: X to the right, Y away from the viewer, Z up, the
/// floor at Z = 0. `Any` lets tests look inside.
pub trait Machine: Send + std::any::Any {
    fn copy(&self) -> Box<dyn Machine>;
    /// Moves on by `dt` seconds. Not called after a crash. `r` are the settings.
    fn step(&mut self, dt: f64, out: Bits, axes: [f64; 3], r: &[f64]);
    /// The own sensors, from number 6 on.
    fn sensors(&self) -> Bits;
    /// What broke by a mistake of the program. It latches until `clear`.
    fn crash(&self) -> Option<&'static str>;
    /// Takes everything out and mends the machine; faults stay as they are.
    fn clear(&mut self);
    /// Bits that the user sets, see `Spec::faults`.
    fn faults(&mut self) -> &mut u32;
    fn act(&mut self, _action: usize) {}
    /// Products finished since the program start, for the rate.
    fn made(&self) -> u32;
    fn draw(&self, c: &mut Scene, s: &Shown);
    /// Names of the parts and the points that the lines to them end on.
    fn names(&self, s: &Shown) -> Vec<(Point, &'static str)>;
}

/// The built-in program. `codesys/FB_<tag>` does the same in every cycle.
pub trait Program: Send {
    /// One cycle: the outputs, and where the axes go while the program runs. The
    /// lamps are not its business.
    fn step(&mut self, dt: f64, inp: Bits, axes: [Axis; 3], r: &[f64]) -> (Bits, Option<[Goal; 3]>);
    /// Running, error, the steps and the counters, in the order of the table.
    fn report(&self) -> Vec<u16>;
}

/// What a picture shows besides the machine itself.
pub struct Shown {
    /// Positions of the axes as the program sees them.
    pub axes: [f64; 3],
    pub inputs: Bits,
    pub outputs: Bits,
    #[allow(dead_code)]
    pub recipe: Vec<f64>,
    pub dark: bool,
    /// Whether each I/O module is reachable, and whether it is in OP.
    pub modules: Vec<(bool, bool)>,
}

impl Shown {
    /// Green and red lamp, for `Scene::control_cabinet`.
    pub fn lamps(&self) -> [bool; 2] {
        LAMPS.map(|n| self.outputs.get(n))
    }
}

// ---- the same in every machine ----

pub const START: u8 = 1;
pub const STOP: u8 = 2;
pub const RESET: u8 = 3;
/// TRUE while the emergency stop is released.
pub const ESTOP_OK: u8 = 4;
/// FALSE after a crash, until the machine is cleared.
pub const MACHINE_OK: u8 = 5;
pub const PANEL_IN: [Wire; 5] = [
    Wire { name: "Nút Chạy", var: "Start" },
    Wire { name: "Nút Dừng", var: "Stop" },
    Wire { name: "Nút Xóa lỗi", var: "Reset" },
    Wire { name: "Dừng khẩn cấp đã nhả", var: "EstopOk" },
    Wire { name: "Máy không va chạm", var: "MachineOk" },
];
/// Numbers of the green and the red lamp.
pub const LAMPS: [u8; 2] = [31, 32];
pub const PANEL_OUT: [Wire; 2] = [Wire { name: "Đèn xanh", var: "LampGreen" }, Wire { name: "Đèn đỏ", var: "LampRed" }];

pub const ERR_ESTOP: u16 = 1;
pub const ERR_CRASH: u16 = 2;
pub const ERR_AXIS: u16 = 3;
/// Only the PLC reports this; the built-in program does not need the network.
pub const ERR_IO: u16 = 4;

/// How long `MachineOk` drops when the machine is emptied without a crash, so that
/// the program notices that its counts are void.
const EMPTIED: f64 = 0.1;

/// The part of a program that is the same in every machine: buttons, errors, and
/// axes that stand still.
#[derive(Clone, Default)]
pub struct Core {
    pub running: bool,
    pub error: u16,
    /// Started since the last fresh cycle, and: the machine was emptied, so the
    /// next Reset has to begin a fresh cycle.
    begun: bool,
    restart: bool,
    /// Cycles for which each axis has stood still.
    still: [u32; 3],
}

/// What a program has to do after `Core::begin`, in this order.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Begin {
    /// Forget everything but the totals: the machine is empty.
    pub fresh: bool,
    /// The first start: set the goals to where the axes stand.
    pub first: bool,
    /// Any start: set the timers that watch the steps to 0.
    pub started: bool,
}

impl Core {
    const STILL_CYCLES: u32 = 3;
    /// A standing axis this close to its goal has arrived, in mm or degrees.
    const IN_POSITION: f64 = 0.5;

    /// First thing in every cycle.
    pub fn begin(&mut self, inp: Bits, axes: &[Axis; 3]) -> Begin {
        let mut b = Begin::default();
        for (still, a) in self.still.iter_mut().zip(axes) {
            *still = if a.moving { 0 } else { (*still + 1).min(Core::STILL_CYCLES) };
        }
        if inp.get(RESET) && inp.get(ESTOP_OK) && inp.get(MACHINE_OK) {
            self.error = 0;
            if self.restart {
                *self = Core { still: self.still, ..Core::default() };
                b.fresh = true;
            }
        }
        if !inp.get(MACHINE_OK) {
            self.error = ERR_CRASH;
            self.restart = self.begun;
        } else if self.error == ERR_CRASH && !self.begun {
            self.error = 0; // nothing was started, so nothing has to be reset
        }
        if !inp.get(ESTOP_OK) && self.error == 0 {
            self.error = ERR_ESTOP;
        }
        if inp.get(STOP) || self.error != 0 {
            self.running = false;
        } else if inp.get(START) && !self.running {
            self.running = true;
            b.started = true;
            b.first = !self.begun;
            self.begun = true;
        }
        if self.running && !axes.iter().all(|a| a.ready) {
            self.stop_with(ERR_AXIS);
        }
        b
    }

    /// The machine stops with an error; the first one counts.
    pub fn stop_with(&mut self, error: u16) {
        self.running = false;
        if self.error == 0 {
            self.error = error;
        }
    }

    /// Axis `i` stands at the position `goal`.
    pub fn arrived(&self, axes: &[Axis; 3], i: usize, goal: f64) -> bool {
        self.still[i] >= Core::STILL_CYCLES && (axes[i].pos - goal).abs() < Core::IN_POSITION
    }
}

// ---- the machine behind its panel ----

/// A machine of the table as the station sees it.
pub struct Cell {
    pub spec: &'static Spec,
    pub machine: Box<dyn Machine>,
    pub estop: bool,
    emptied: f64,
    /// Runs the CODESYS block beside the built-in program and compares them.
    #[cfg(test)]
    pub twin: bool,
    /// Cycles that the outputs and the goals come late, as with a real PLC.
    #[cfg(test)]
    pub lag: usize,
}

impl Cell {
    pub fn new(spec: &'static Spec) -> Cell {
        Cell {
            spec,
            machine: (spec.machine)(),
            estop: false,
            emptied: 0.0,
            #[cfg(test)]
            twin: false,
            #[cfg(test)]
            lag: 0,
        }
    }

    /// Takes everything out of the machine.
    pub fn clear(&mut self) {
        self.machine.clear();
        self.emptied = EMPTIED;
    }

    /// For the window, which draws from a copy.
    pub fn copy(&self) -> Cell {
        Cell { spec: self.spec, machine: self.machine.copy(), estop: self.estop, ..Cell::new(self.spec) }
    }

    pub fn error_text(&self, code: u16) -> &'static str {
        match code {
            0 => "",
            ERR_ESTOP => "Dừng khẩn cấp",
            ERR_CRASH => "Máy bị va chạm",
            ERR_AXIS => "Một trục servo chưa sẵn sàng hoặc báo lỗi",
            ERR_IO => "Mất kết nối với một module I/O. Nối lại cáp rồi bấm Xóa lỗi.",
            _ => self.spec.errors.iter().find(|e| e.0 == code).map_or("Lỗi khác", |e| e.1),
        }
    }
}

/// Reported by the built-in program and by the PLC in the same way.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Status {
    pub running: bool,
    pub error: u16,
    pub steps: Vec<u16>,
    pub counters: Vec<u16>,
}

impl Status {
    fn of(spec: &Spec, v: &dyn Fn(u8) -> u16) -> Status {
        let n = spec.stations.len() as u8;
        let end = n + spec.counters.len() as u8;
        Status { running: v(1) != 0, error: v(2), steps: (0..n).map(|k| v(3 + k)).collect(), counters: (n..end).map(|k| v(3 + k)).collect() }
    }
}

impl Plant for Cell {
    type Recipe = Vec<f64>;
    type Program = Box<dyn Program>;
    type Status = Status;
    fn kind(&self) -> &'static sii::Kind {
        kind(self.spec)
    }
    fn lamps(&self) -> [u8; 2] {
        LAMPS
    }
    fn program(&self) -> Box<dyn Program> {
        #[cfg(test)]
        if self.twin {
            return Box::new(st::Twin::new(self.spec, self.lag));
        }
        (self.spec.program)()
    }
    fn advance(&mut self, dt: f64, out: Bits, axes: [f64; 3], r: &Vec<f64>) {
        self.emptied -= dt;
        if self.machine.crash().is_none() {
            self.machine.step(dt, out, axes, r);
        }
    }
    fn sensors(&self) -> Bits {
        let mut b = self.machine.sensors();
        b.0 &= !0x1F;
        b.set(ESTOP_OK, !self.estop);
        b.set(MACHINE_OK, self.machine.crash().is_none() && self.emptied <= 0.0);
        b
    }
    fn emptied(&mut self) {
        self.emptied = EMPTIED;
    }
    fn entries(&self, r: &Vec<f64>) -> Vec<f64> {
        self.spec.entries.iter().zip(r).filter(|(e, _)| e.plc()).map(|(_, v)| *v).collect()
    }
    fn cycle(p: &mut Box<dyn Program>, dt: f64, inp: Bits, axes: [Axis; 3], r: &Vec<f64>) -> (Bits, [Option<Goal>; 3]) {
        let (mut out, goals) = p.step(dt, inp, axes, r);
        let v = p.report();
        out.set(LAMPS[0], v[0] != 0);
        out.set(LAMPS[1], v[1] != 0);
        (out, goals.map_or([None; 3], |g| g.map(Some)))
    }
    fn status(&self, p: &Box<dyn Program>) -> Status {
        let v = p.report();
        Status::of(self.spec, &|k| v[k as usize - 1])
    }
    fn report(&self, v: &dyn Fn(u8) -> u16) -> Status {
        Status::of(self.spec, v)
    }
}

// ---- settings ----

/// What the file keeps of a machine besides its axes.
#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Settings {
    /// By variable name; those that are missing have their default.
    pub values: BTreeMap<String, f64>,
    pub camera: Option<[f32; 3]>,
}

impl Settings {
    /// The values in the order of the table, rounded as the PLC gets them.
    pub fn recipe(&self, s: &Spec) -> Vec<f64> {
        s.entries.iter().map(|e| self.values.get(e.var).copied().unwrap_or(e.default) as f32 as f64).collect()
    }

    pub fn check(&self, s: &Spec) -> Result<(), String> {
        for e in s.entries {
            let (v, (lo, hi)) = (self.values.get(e.var).copied().unwrap_or(e.default), e.range);
            if !(lo..=hi).contains(&v) {
                return Err(format!("{} phải từ {lo} đến {hi}", e.label));
            }
        }
        Ok(())
    }
}

impl Spec {
    pub fn axis_configs(&self) -> Vec<AxisConfig> {
        let axis = |a: &AxisSpec| AxisConfig {
            name: a.name.into(),
            stroke_mm: a.stroke,
            zero_mm: a.zero,
            start_position_mm: a.start,
            max_velocity_mm_s: a.vel,
            max_acceleration_mm_s2: a.acc,
            mass_kg: a.mass,
            home_switch_mm: 0.0,
            rotary: a.rotary,
            ..Default::default()
        };
        self.axes.iter().map(axis).collect()
    }

    /// Sample variables of the panel's channels, in their order: inputs, settings,
    /// lamps, reports.
    pub fn panel_variables(&self) -> Vec<(&'static str, String)> {
        let mut list: Vec<_> = PANEL_IN.iter().map(|w| (w.name, format!("stVao.b{}", w.var))).collect();
        list.extend(self.entries.iter().filter(|e| e.plc()).map(|e| (e.label, format!("stCongThuc.{}", e.var))));
        list.extend(PANEL_OUT.iter().map(|w| (w.name, format!("stRa.b{}", w.var))));
        list.extend([("PLC báo: đang chạy", "stTrangThai.nRunning".into()), ("PLC báo: mã lỗi", "stTrangThai.nErrorID".into())]);
        list.extend(self.stations.iter().map(|s| (s.name, format!("stTrangThai.nStep{}", s.var))));
        list.extend(self.counters.iter().map(|c| (c.name, format!("stTrangThai.n{}", c.var))));
        list
    }

    /// The wire of an input or output by its number.
    pub fn input(&self, n: u8) -> &'static Wire {
        &self.inputs[n as usize - 6]
    }
    pub fn output(&self, n: u8) -> &'static Wire {
        &self.outputs[n as usize - 1]
    }
}

impl Signal for u8 {
    fn number(self) -> u8 {
        self
    }
}

/// The operator panel of a machine as a slave.
pub fn kind(s: &Spec) -> &'static sii::Kind {
    static KINDS: OnceLock<Vec<sii::Kind>> = OnceLock::new();
    let all = KINDS.get_or_init(|| SPECS.iter().map(|s| build_kind(s)).collect());
    all.iter().find(|k| k.product == s.product).expect("the machine is in the list")
}

fn build_kind(s: &Spec) -> sii::Kind {
    use sii::PdoEntry;
    let text = |t: String| -> &'static str { t.leak() };
    let bits = |sub: u8, name| PdoEntry::new(0x2000, sub, name, sii::BOOL);
    let mut tx: Vec<_> = (1..).zip(["DI button start", "DI button stop", "DI button reset", "DI emergency stop OK", "DI machine OK"]).map(|(i, n)| bits(i, n)).collect();
    tx.extend([PdoEntry::gap(3), PdoEntry::gap(8)]);
    let entries = s.entries.iter().filter(|e| e.plc());
    tx.extend((1..).zip(entries).map(|(i, e)| PdoEntry::new(0x2001, i, text(format!("Recipe {}", e.english)), sii::REAL)));
    let mut rx: Vec<_> = LAMPS.into_iter().zip(["DO lamp green", "DO lamp red"]).map(|(i, n)| PdoEntry::new(0x2010, i, n, sii::BOOL)).collect();
    rx.extend([PdoEntry::gap(6), PdoEntry::gap(8)]);
    let mut names = vec!["PLC running".to_string(), "PLC error ID".into()];
    names.extend(s.stations.iter().map(|k| format!("PLC step {}", k.english)));
    names.extend(s.counters.iter().map(|c| format!("PLC {}", c.english)));
    rx.extend((1..).zip(names).map(|(i, n)| PdoEntry::new(0x2011, i, text(n), sii::UINT)));
    sii::Kind::panel(s.product, s.slave, text(format!("AxisSim {} operator panel", s.english)), rx.leak(), tx.leak())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mistakes in the table of a machine.
    fn check(s: &Spec) {
        let ascii = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_alphanumeric());
        assert_eq!(s.inputs.len() + 5 + s.outputs.len(), s.modules.iter().map(|m| m.inputs.len() + m.outputs.len()).sum::<usize>() + 5, "{}: channels", s.id);
        assert!(s.inputs.len() <= 27 && s.outputs.len() <= 30);
        for n in 6..6 + s.inputs.len() as u8 {
            assert_eq!(s.modules.iter().filter(|m| m.inputs.contains(&n)).count(), 1, "{}: input {} is wired once", s.id, s.input(n).var);
        }
        for n in 1..=s.outputs.len() as u8 {
            assert_eq!(s.modules.iter().filter(|m| m.outputs.contains(&n)).count(), 1, "{}: output {} is wired once", s.id, s.output(n).var);
        }
        assert!((1..=4).contains(&s.modules.len()) && s.modules.iter().all(|m| m.inputs.len() <= 16 && m.outputs.len() <= 16));
        let mut vars: Vec<String> = s.inputs.iter().chain(&PANEL_IN).map(|w| format!("i{}", w.var)).collect();
        vars.extend(s.outputs.iter().chain(&PANEL_OUT).map(|w| format!("o{}", w.var)));
        vars.extend(s.entries.iter().map(|e| format!("e{}", e.var)));
        vars.extend(s.stations.iter().map(|e| format!("rStep{}", e.var)).chain(s.counters.iter().map(|c| format!("r{}", c.var))));
        vars.extend(s.axes.iter().map(|a| format!("a{}", a.var)));
        vars.extend(s.modules.iter().map(|m| m.name.replace('_', "")));
        assert!(vars.iter().all(|v| ascii(v)), "{}: {vars:?}", s.id);
        let n = vars.len();
        vars.iter_mut().for_each(|v| *v = v.to_lowercase());
        vars.sort();
        vars.dedup();
        assert_eq!(vars.len(), n, "{}: every variable is there once", s.id);
        for e in s.entries {
            assert!(e.english.is_ascii() && (e.range.0..=e.range.1).contains(&e.default), "{}: {}", s.id, e.label);
        }
        assert!(s.entries.iter().filter(|e| e.plc()).count() <= 24, "{}: too many settings for the PLC", s.id);
        assert!((2..=4).contains(&s.stations.len()) && (2..=6).contains(&s.counters.len()));
        assert!(s.errors.iter().all(|e| e.0 >= 10));
        assert!(!s.views.is_empty());
        for (k, l) in s.stations.iter().enumerate() {
            assert!(!(l.text)(0).is_empty(), "{}: station {k} needs a text for step 0", s.id);
        }
        assert_eq!((s.program)().report().len(), 2 + s.stations.len() + s.counters.len(), "{}: report", s.id);
        s.axis_configs().iter().for_each(|a| a.check().unwrap());
        Settings::default().check(s).unwrap();
        // No sensor may use the numbers of the panel, and no fault is on at first.
        let mut m = (s.machine)();
        assert_eq!((m.sensors().0 & 0x1F, *m.faults(), m.crash()), (0, 0, None), "{}", s.id);
        assert!(s.faults.len() < 32);
        assert_eq!(sii::image(kind(s), 1).len(), 2048, "{}", s.id);
    }

    #[test]
    fn the_tables_are_sound() {
        SPECS.into_iter().for_each(check);
        let mut ids: Vec<_> = SPECS.iter().flat_map(|s| [s.id, s.tag, s.slave]).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 15);
    }

    /// Every fault and action at every time: no panic, and clearing always helps.
    #[test]
    fn faults_and_actions_do_no_harm_to_the_simulation() {
        for s in SPECS {
            for fault in 0..s.faults.len() {
                let mut g = rig::Rig::new(s);
                g.start();
                g.run(20.0);
                *g.faults() = 1 << fault;
                g.run(30.0);
                (0..s.actions.len()).for_each(|k| g.s.machine.machine.act(k));
                g.run(10.0);
                *g.faults() = 0;
                g.recover();
                assert_eq!((g.s.machine.machine.crash(), g.status().error, g.status().running), (None, 0, true), "{}: {}", s.id, s.faults[fault].0);
            }
        }
    }
}
