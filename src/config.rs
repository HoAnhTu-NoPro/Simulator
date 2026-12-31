//! Settings, stored as `axissim.json` next to the program.

use crate::arm::{Arm, Joints, Pose};
use crate::cell;
use crate::pallet::Recipe;
use crate::pick;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Distance from the end of the stroke to the limit switch, in mm.
pub const OVERTRAVEL: f64 = 5.0;
/// Distance from the end of the stroke to the mechanical stop, in mm.
pub const HARD_STOP: f64 = 10.0;

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct AxisConfig {
    pub name: String,
    pub stroke_mm: f64,
    pub counts_per_mm: f64,
    pub max_velocity_mm_s: f64,
    pub max_acceleration_mm_s2: f64,
    pub mass_kg: f64,
    pub home_switch_mm: f64,
    pub start_position_mm: f64,
    /// Where the drive reads 0 before any homing, for an absolute encoder.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub zero_mm: f64,
    /// A joint: every length above is an angle in degrees.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rotary: bool,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Default for AxisConfig {
    fn default() -> Self {
        AxisConfig {
            name: "X".into(),
            stroke_mm: 1000.0,
            counts_per_mm: 10000.0,
            max_velocity_mm_s: 1500.0,
            max_acceleration_mm_s2: 15000.0,
            mass_kg: 20.0,
            home_switch_mm: 100.0,
            start_position_mm: 0.0,
            zero_mm: 0.0,
            rotary: false,
        }
    }
}

impl AxisConfig {
    pub fn check(&self) -> Result<(), String> {
        let a = self;
        if a.name.trim().is_empty() || a.name.chars().count() > 24 {
            return Err("Tên trục phải có từ 1 đến 24 ký tự".into());
        }
        for (what, v, lo, hi) in [
            ("Điểm không", a.zero_mm, -20000.0, 20000.0),
            ("Hành trình", a.stroke_mm, 10.0, 20000.0),
            (if a.rotary { "Số xung/độ" } else { "Số xung/mm" }, a.counts_per_mm, 1.0, 1e6),
            ("Tốc độ tối đa", a.max_velocity_mm_s, 1.0, 20000.0),
            ("Gia tốc tối đa", a.max_acceleration_mm_s2, 10.0, 200000.0),
            ("Khối lượng", a.mass_kg, 0.01, 100000.0),
            ("Vị trí cảm biến home", a.home_switch_mm, 0.0, a.stroke_mm),
            ("Vị trí ban đầu", a.start_position_mm, 0.0, a.stroke_mm),
        ] {
            if !(lo..=hi).contains(&v) {
                return Err(format!("{what} phải từ {lo} đến {hi}"));
            }
        }
        if (a.stroke_mm + HARD_STOP) * a.counts_per_mm > 2e9 {
            return Err("Hành trình nhân số xung/mm vượt quá 32 bit".into());
        }
        Ok(())
    }
}

pub const MAX_AXES: usize = 16;

/// The window runs one function at a time.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Function {
    /// Every axis on its own.
    Single,
    /// Two axes along lines and arcs.
    Pair,
    /// Three linear axes X, Y and Z that carry one tool.
    Robot,
    /// An arm of six joints.
    Arm,
    /// A bag palletizer with three servo axes.
    Pallet,
    /// A gantry with a suction cup that fills trays.
    Pick,
    /// The machines that `cell::SPECS` describes.
    Sorter,
    Storage,
    Filler,
    Saw,
    Wrapper,
}

impl Function {
    /// In the order of the window.
    pub const ALL: [Function; 11] = [
        Function::Single, Function::Pair, Function::Robot, Function::Arm, Function::Pallet, Function::Pick,
        Function::Sorter, Function::Storage, Function::Filler, Function::Saw, Function::Wrapper,
    ];

    /// Name on the command line.
    pub fn id(self) -> &'static str {
        match self {
            Function::Single => "single",
            Function::Pair => "pair",
            Function::Robot => "robot",
            Function::Arm => "arm",
            Function::Pallet => "pallet",
            Function::Pick => "pick",
            _ => cell::spec(self).map_or("", |s| s.id),
        }
    }

    /// A machine with sensors, valves and a program of its own.
    pub fn is_machine(self) -> bool {
        matches!(self, Function::Pallet | Function::Pick) || cell::spec(self).is_some()
    }

    /// The axes that move together, counted from 0.
    pub fn group(self, s: &Setup) -> Option<Vec<usize>> {
        match self {
            _ if self.is_machine() => None,
            Function::Pair => s.pair.map(Vec::from),
            Function::Robot => Some(vec![0, 1, 2]),
            Function::Arm => Some((0..6).collect()),
            _ => None,
        }
    }
}

/// Entries of the panel of one axis.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct AxisEntries {
    pub vel: f64,
    pub acc: f64,
    pub target: f64,
    pub a: f64,
    pub b: f64,
    pub dwell: f64,
    pub method: i64,
}

impl Default for AxisEntries {
    fn default() -> Self {
        AxisEntries::new(&AxisConfig::default())
    }
}

impl AxisEntries {
    pub fn new(a: &AxisConfig) -> AxisEntries {
        AxisEntries {
            vel: a.max_velocity_mm_s.min(100.0),
            acc: a.max_acceleration_mm_s2.min(1000.0),
            target: (a.stroke_mm / 2.0).round(),
            a: (a.stroke_mm * 0.1).round(),
            b: (a.stroke_mm * 0.9).round(),
            dwell: 0.5,
            method: 35,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    Line,
    Arc,
    Circle,
}

/// Entries of the interpolation view.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct PathEntries {
    pub form: Form,
    pub vel: f64,
    pub acc: f64,
    /// The third coordinate is for the robot only.
    #[serde(deserialize_with = "point")]
    pub target: [f64; 3],
    /// A point that the robot passes on an arc.
    pub via: [f64; 3],
    pub radius: f64,
    pub center: [f64; 2],
    pub clockwise: bool,
    pub large: bool,
    pub repeat: bool,
    pub dwell: f64,
    pub home_method: i64,
    /// Positive Z of the robot points down.
    pub z_down: bool,
    /// Direction of view on the robot in degrees, around and above, and zoom.
    pub camera: [f32; 3],
}

pub const CAMERA: [f32; 3] = [-60.0, 25.0, 1.0];

/// Version 0.6 stored two coordinates.
fn point<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[f64; 3], D::Error> {
    let v = Vec::<f64>::deserialize(d)?;
    Ok([0, 1, 2].map(|i| v.get(i).copied().unwrap_or(0.0)))
}

impl Default for PathEntries {
    fn default() -> Self {
        PathEntries {
            form: Form::Line,
            vel: 100.0,
            acc: 1000.0,
            target: [200.0, 100.0, 0.0],
            via: [150.0, 200.0, 150.0],
            radius: 150.0,
            center: [100.0, 100.0],
            clockwise: false,
            large: false,
            repeat: false,
            dwell: 0.5,
            home_method: 35,
            z_down: true,
            camera: CAMERA,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum ArmForm {
    Joints,
    Line,
    Arc,
    Circle,
}

/// Entries of the view of the arm.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct ArmEntries {
    pub arm: Arm,
    pub form: ArmForm,
    pub vel: f64,
    pub acc: f64,
    pub joint_vel: f64,
    pub joint_acc: f64,
    pub joints: Joints,
    pub target: Pose,
    pub via: [f64; 3],
    pub repeat: bool,
    pub dwell: f64,
    pub camera: [f32; 3],
}

/// Forearm level and tool pointing down.
pub const ARM_HOME: Joints = [0.0, 0.0, 0.0, 0.0, 90.0, 0.0];

impl Default for ArmEntries {
    fn default() -> Self {
        ArmEntries {
            arm: Arm::default(),
            form: ArmForm::Joints,
            vel: 200.0,
            acc: 1000.0,
            joint_vel: 60.0,
            joint_acc: 300.0,
            joints: [30.0, 20.0, 10.0, 0.0, 60.0, 0.0],
            target: [700.0, 300.0, 600.0, 180.0, 0.0, 180.0],
            via: [800.0, 200.0, 800.0],
            repeat: false,
            dwell: 0.5,
            camera: ARM_CAMERA,
        }
    }
}

pub const ARM_CAMERA: [f32; 3] = [-50.0, 20.0, 1.0];

/// Everything that one function keeps for itself.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Setup {
    pub axes: Vec<AxisConfig>,
    /// One for each axis.
    #[serde(default)]
    pub entries: Vec<AxisEntries>,
    #[serde(default)]
    pub selected: usize,
    /// The interpolated axes, counted from 0. Only for that function.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pair: Option<[usize; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<PathEntries>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arm: Option<ArmEntries>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pallet: Option<Recipe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<pick::Recipe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cell: Option<cell::Settings>,
}

impl Setup {
    fn single(axes: Vec<AxisConfig>) -> Setup {
        let entries = axes.iter().map(AxisEntries::new).collect();
        Setup { axes, entries, selected: 0, pair: None, path: None, arm: None, pallet: None, pick: None, cell: None }
    }

    /// Filled up to X, Y and Z, the axes of the sample CODESYS project.
    fn interpolation(axes: Vec<AxisConfig>, pair: Option<[usize; 2]>) -> Setup {
        let mut s = Setup { pair: Some(pair.unwrap_or([0, 1])), path: Some(PathEntries::default()), ..Setup::single(axes) };
        while s.axes.len() < 3 {
            s.push(AxisConfig { name: s.free_name(), ..Default::default() });
        }
        s
    }

    fn robot() -> Setup {
        let axis = |(name, stroke_mm): (&str, f64)| AxisConfig { name: name.into(), stroke_mm, ..Default::default() };
        let path = PathEntries { target: [400.0, 300.0, 200.0], ..Default::default() };
        Setup { path: Some(path), ..Setup::single([("X", 1000.0), ("Y", 800.0), ("Z", 400.0)].map(axis).into()) }
    }

    fn arm() -> Setup {
        let joint = |(i, (lo, hi, vel)): (usize, (f64, f64, f64))| AxisConfig {
            name: format!("J{}", i + 1),
            stroke_mm: hi - lo,
            zero_mm: -lo,
            start_position_mm: ARM_HOME[i] - lo,
            max_velocity_mm_s: vel,
            max_acceleration_mm_s2: 3000.0,
            home_switch_mm: 0.0,
            rotary: true,
            ..Default::default()
        };
        let limits = [
            (-170.0, 170.0, 180.0),
            (-90.0, 130.0, 180.0),
            (-180.0, 70.0, 180.0),
            (-200.0, 200.0, 360.0),
            (-120.0, 120.0, 360.0),
            (-360.0, 360.0, 450.0),
        ];
        Setup { arm: Some(ArmEntries::default()), ..Setup::single(limits.into_iter().enumerate().map(joint).collect()) }
    }

    /// Clamp, pusher and hoist, all with absolute encoders.
    fn pallet() -> Setup {
        let axis = |name: &str, stroke: f64, vel: f64, acc: f64, mass: f64| AxisConfig {
            name: name.into(),
            stroke_mm: stroke,
            max_velocity_mm_s: vel,
            max_acceleration_mm_s2: acc,
            mass_kg: mass,
            home_switch_mm: 0.0,
            ..Default::default()
        };
        let turn = AxisConfig { zero_mm: 100.0, start_position_mm: 100.0, rotary: true, ..axis("Xoay", 200.0, 360.0, 3000.0, 20.0) };
        let axes = vec![turn, axis("Đẩy", 1600.0, 2000.0, 10000.0, 80.0), axis("Nâng", 1800.0, 800.0, 2500.0, 1500.0)];
        Setup { pallet: Some(Recipe::default()), ..Setup::single(axes) }
    }

    fn cell(s: &cell::Spec) -> Setup {
        Setup { cell: Some(cell::Settings::default()), ..Setup::single(s.axis_configs()) }
    }

    /// Three linear axes with absolute encoders.
    fn pick() -> Setup {
        let axis = |(name, (stroke_mm, vel, acc, mass_kg)): (&str, (f64, f64, f64, f64))| AxisConfig {
            name: name.into(),
            stroke_mm,
            max_velocity_mm_s: vel,
            max_acceleration_mm_s2: acc,
            mass_kg,
            home_switch_mm: 0.0,
            ..Default::default()
        };
        let [x, y, z] = pick::STROKE;
        let axes = [("X", (x, 2000.0, 20000.0, 12.0)), ("Y", (y, 2000.0, 20000.0, 25.0)), ("Z", (z, 1500.0, 20000.0, 4.0))];
        Setup { pick: Some(pick::Recipe::default()), ..Setup::single(axes.map(axis).into()) }
    }

    pub fn push(&mut self, a: AxisConfig) {
        self.entries.push(AxisEntries::new(&a));
        self.axes.push(a);
    }

    /// Removes an axis; a pair that loses one falls back to the first two axes.
    pub fn remove(&mut self, i: usize) {
        self.axes.remove(i);
        self.entries.remove(i);
        if self.selected > i || self.selected == self.axes.len() {
            self.selected = self.selected.saturating_sub(1);
        }
        self.pair = self.pair.map(|p| if p.contains(&i) { [0, 1] } else { p.map(|a| a - (a > i) as usize) });
    }

    /// A name that no axis uses yet: X, Y, Z, then numbers.
    pub fn free_name(&self) -> String {
        let numbered = (1..).map(|i| format!("Trục {i}"));
        let taken = |n: &String| self.axes.iter().any(|a| a.name == *n);
        ["X", "Y", "Z"].map(String::from).into_iter().chain(numbered).find(|n| !taken(n)).unwrap_or_default()
    }

    fn check(&mut self) -> Result<(), String> {
        if self.axes.len() > MAX_AXES {
            return Err(format!("nhiều nhất {MAX_AXES} trục"));
        }
        if self.pair.is_some_and(|[a, b]| a == b || a.max(b) >= self.axes.len()) {
            return Err("cặp trục nội suy không hợp lệ".into());
        }
        self.axes.iter().try_for_each(|a| a.check().map_err(|e| format!("trục {}: {e}", a.name)))?;
        self.arm.as_ref().map_or(Ok(()), |a| a.arm.check())?;
        self.pallet.as_ref().map_or(Ok(()), Recipe::check)?;
        self.pick.as_ref().map_or(Ok(()), pick::Recipe::check)?;
        self.entries.truncate(self.axes.len());
        for a in &self.axes[self.entries.len()..] {
            self.entries.push(AxisEntries::new(a));
        }
        self.selected = self.selected.min(self.axes.len().saturating_sub(1));
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(from = "Stored")]
pub struct Config {
    pub adapter: String,
    pub light: bool,
    /// Size of the window in points.
    pub window: [f32; 2],
    pub maximized: bool,
    /// The function that was open last.
    pub last: Function,
    pub single: Setup,
    pub interpolation: Setup,
    pub robot: Setup,
    pub arm: Setup,
    pub pallet: Setup,
    pub pick: Setup,
    /// The machines of `cell::SPECS` by their names.
    pub cells: BTreeMap<String, Setup>,
}

/// The file as it may look, including the form up to version 0.4 with one
/// list of axes for everything.
#[derive(Deserialize)]
struct Stored {
    #[serde(default)]
    adapter: String,
    #[serde(default)]
    light: bool,
    window: Option<[f32; 2]>,
    #[serde(default)]
    maximized: bool,
    last: Option<Function>,
    axes: Option<Vec<AxisConfig>>,
    pair: Option<[usize; 2]>,
    single: Option<Setup>,
    interpolation: Option<Setup>,
    robot: Option<Setup>,
    arm: Option<Setup>,
    pallet: Option<Setup>,
    pick: Option<Setup>,
    #[serde(default)]
    cells: BTreeMap<String, Setup>,
}

impl From<Stored> for Config {
    fn from(s: Stored) -> Config {
        let axes = s.axes.unwrap_or_else(|| vec![AxisConfig::default()]);
        let mut interpolation = s.interpolation.unwrap_or_else(|| Setup::interpolation(axes.clone(), s.pair));
        interpolation.pair.get_or_insert([0, 1]);
        interpolation.path.get_or_insert_default();
        let mut robot = s.robot.unwrap_or_else(Setup::robot);
        robot.path.get_or_insert_default();
        let mut arm = s.arm.unwrap_or_else(Setup::arm);
        arm.arm.get_or_insert_default();
        let mut pallet = s.pallet.unwrap_or_else(Setup::pallet);
        pallet.pallet.get_or_insert_default();
        let mut pick = s.pick.unwrap_or_else(Setup::pick);
        pick.pick.get_or_insert_default();
        let mut cells = s.cells;
        for spec in cell::SPECS {
            cells.entry(spec.id.into()).or_insert_with(|| Setup::cell(spec)).cell.get_or_insert_default();
        }
        Config {
            adapter: s.adapter,
            light: s.light,
            window: s.window.unwrap_or([1240.0, 860.0]),
            maximized: s.maximized,
            last: s.last.unwrap_or(Function::Single),
            single: s.single.unwrap_or_else(|| Setup::single(axes)),
            interpolation,
            robot,
            arm,
            pallet,
            pick,
            cells,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Stored {
            adapter: String::new(),
            light: false,
            window: None,
            maximized: false,
            last: None,
            axes: None,
            pair: None,
            single: None,
            interpolation: None,
            robot: None,
            arm: None,
            pallet: None,
            pick: None,
            cells: BTreeMap::new(),
        }
        .into()
    }
}

impl Config {
    pub fn setup(&self, f: Function) -> &Setup {
        match f {
            Function::Single => &self.single,
            Function::Pair => &self.interpolation,
            Function::Robot => &self.robot,
            Function::Arm => &self.arm,
            Function::Pallet => &self.pallet,
            Function::Pick => &self.pick,
            _ => &self.cells[f.id()],
        }
    }

    pub fn setup_mut(&mut self, f: Function) -> &mut Setup {
        match f {
            Function::Single => &mut self.single,
            Function::Pair => &mut self.interpolation,
            Function::Robot => &mut self.robot,
            Function::Arm => &mut self.arm,
            Function::Pallet => &mut self.pallet,
            Function::Pick => &mut self.pick,
            _ => self.cells.get_mut(f.id()).expect("every machine has its settings"),
        }
    }

    /// Reads the file. A damaged one is kept as a copy, because the window
    /// writes its settings back.
    pub fn load(path: &Path) -> Result<Config, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Config::default()),
            Err(e) => return Err(format!("Không đọc được {}: {e}", path.display())),
        };
        Config::parse(&text).map_err(|e| {
            let copy = path.with_extension("json.bak");
            let kept = match std::fs::write(&copy, &text) {
                Ok(()) => format!(" Bản lỗi được giữ ở {}.", copy.display()),
                Err(_) => String::new(),
            };
            format!("{} bị lỗi: {e}. Đang dùng cấu hình mặc định.{kept}", path.display())
        })
    }

    fn parse(text: &str) -> Result<Config, String> {
        let mut c: Config = serde_json::from_str(text).map_err(|e| e.to_string())?;
        c.single.check()?;
        c.interpolation.check()?;
        c.robot.check()?;
        c.arm.check()?;
        c.pallet.check()?;
        c.pick.check()?;
        for s in cell::SPECS {
            let setup = c.setup_mut(s.function);
            setup.check()?;
            setup.cell.as_ref().map_or(Ok(()), |e| e.check(s)).map_err(|e| format!("{}: {e}", s.title))?;
            if setup.axes.iter().map(|a| a.rotary).ne(s.axes.iter().map(|a| a.rotary)) {
                return Err(format!("{} phải có đúng 3 trục: {}", s.title, s.axes.each_ref().map(|a| a.name).join(", ")));
            }
        }
        if c.robot.axes.len() != 3 {
            return Err("robot phải có đúng 3 trục".into());
        }
        if c.arm.axes.len() != 6 || c.arm.axes.iter().any(|a| !a.rotary) {
            return Err("tay máy phải có đúng 6 khớp xoay".into());
        }
        if c.pallet.axes.iter().map(|a| a.rotary).ne([true, false, false]) {
            return Err("palletizer phải có đúng 3 trục: xoay, đẩy, nâng".into());
        }
        if c.pick.axes.len() != 3 || c.pick.axes.iter().any(|a| a.rotary) {
            return Err("pick and place phải có đúng 3 trục: X, Y, Z".into());
        }
        c.window = [c.window[0].clamp(900.0, 8000.0), c.window[1].clamp(620.0, 8000.0)];
        Ok(c)
    }

    /// Writes a new file first, so that a crash never leaves half a file.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let new = path.with_extension("json.tmp");
        std::fs::write(&new, text + "\n")
            .and_then(|()| std::fs::rename(&new, path))
            .map_err(|e| format!("Không lưu được cấu hình vào {}: {e}", path.display()))
    }
}

/// A file next to the executable.
pub fn beside_exe(name: &str) -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(name))).unwrap_or_else(|| name.into())
}

/// Kept open by a window, because two of them would answer the same PLC.
/// Fails only when another window has it.
pub fn lock(path: &Path) -> Result<Option<std::fs::File>, ()> {
    let Ok(file) = std::fs::File::create(path.with_extension("lock")) else { return Ok(None) };
    match file.try_lock() {
        Err(std::fs::TryLockError::WouldBlock) => Err(()),
        _ => Ok(Some(file)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_from_version_0_4_fills_both_functions() {
        let axis = serde_json::to_string(&AxisConfig { stroke_mm: 750.0, ..Default::default() }).unwrap();
        let c = Config::parse(&format!("{{\"adapter\":\"card\",\"axes\":[{axis}]}}")).unwrap();
        assert_eq!((c.adapter.as_str(), c.single.axes.len(), c.single.pair), ("card", 1, None));
        assert_eq!((c.interpolation.axes.len(), c.interpolation.pair), (3, Some([0, 1])));
        assert_eq!((c.interpolation.axes[0].stroke_mm, c.interpolation.axes[1].name.as_str()), (750.0, "Y"));
        let c = Config::parse("{\"axes\":[]}").unwrap();
        assert_eq!((c.single.axes.len(), c.interpolation.axes.len()), (0, 3), "deleted axes stay deleted");
        let c = Config::parse(&format!("{{\"axes\":[{axis},{axis},{axis}],\"pair\":[2,0]}}")).unwrap();
        assert_eq!((c.interpolation.axes.len(), c.interpolation.pair), (3, Some([2, 0])));
    }

    #[test]
    fn settings_survive_a_round_trip_and_stay_apart() {
        let mut c = Config { light: true, last: Function::Pair, ..Default::default() };
        c.single.entries[0].vel = 321.0;
        c.interpolation.path.as_mut().unwrap().form = Form::Arc;
        c.interpolation.pair = Some([2, 1]);
        assert_eq!(Config::parse(&serde_json::to_string(&c).unwrap()).unwrap(), c);
        c.interpolation.remove(0);
        assert_eq!(c.interpolation.pair, Some([1, 0]));
        c.interpolation.push(AxisConfig::default());
        c.interpolation.remove(0);
        assert_eq!(c.interpolation.pair, Some([0, 1]));
        assert_eq!(c.single.axes.len(), 1);
        let old = Config::parse("{\"interpolation\":{\"axes\":[],\"pair\":[0,1],\"path\":{\"target\":[7,8]}}}");
        assert!(old.is_err(), "the pair needs its axes");
        let e: PathEntries = serde_json::from_str("{\"target\":[7,8]}").unwrap();
        assert_eq!(e.target, [7.0, 8.0, 0.0]);
        assert!(Config::parse("{\"single\":{\"axes\":[]},\"interpolation\":{\"axes\":[]}}").is_err());
    }
}
