//! A pick and place machine: parts come on a belt to a stop, a gantry of three
//! servo axes lifts them with a suction cup and fills trays that stand on a second
//! belt. Bad parts go into a bin between the belts.
//!
//! World in mm: X runs downstream along both belts, Y away from the viewer, Z up.
//! The floor is Z = 0. The axes start in one corner above everything; positive Y
//! comes towards the viewer and positive Z goes down.

mod auto;
mod machine;

pub use crate::station::{Axis, Bits, Goal};
pub use auto::Auto;
pub use machine::Machine;

use crate::sii;
use crate::station::{Module, Plant, Signal};
use serde::{Deserialize, Serialize};

// ---- parts and trays ----

/// Side of the square parts, and their height.
pub const PART: f64 = 80.0;
pub const PART_HEIGHT: f64 = 50.0;
/// Cells of a tray in X and Y, and the distance between their middles.
pub const CELLS: [u32; 2] = [4, 3];
pub const PITCH: f64 = 110.0;
/// Outside of a tray, the thickness of its floor, and the height of its rim.
pub const TRAY: [f64; 2] = [480.0, 370.0];
pub const TRAY_FLOOR: f64 = 10.0;
pub const TRAY_RIM: f64 = 32.0;
/// How far from the middle of a cell a part may lie.
pub const CELL_PLAY: f64 = 8.0;

// ---- layout ----

/// Strokes of X, Y and Z, and the tip of the suction cup with all axes at 0.
pub const STROKE: [f64; 3] = [600.0, 1000.0, 350.0];
pub const ORIGIN: [f64; 3] = [-250.0, 150.0, 1150.0];
/// Top of both belts.
pub const BELT_Z: f64 = 800.0;
/// Ends of the part belt; its middle is Y = 0.
pub const PART_BELT: (f64, f64) = (-1700.0, 90.0);
pub const PART_BELT_WIDTH: f64 = 160.0;
pub const PART_START: f64 = -1600.0;
/// The end stop holds a part with its middle at X = 0, where the light barrier sees it.
pub const PART_STOP: f64 = PART / 2.0;
pub const EYE_PICK: f64 = 37.0;
/// Ends and middle line of the tray belt.
pub const TRAY_BELT: (f64, f64) = (-1700.0, 1500.0);
pub const TRAY_Y: f64 = -650.0;
pub const TRAY_BELT_WIDTH: f64 = 400.0;
pub const TRAY_START: f64 = -1420.0;
/// The stopper holds a tray with its middle at X = 0.
pub const STOPPER_X: f64 = TRAY[0] / 2.0;
pub const EYE_TRAY: f64 = STOPPER_X - 5.0;
pub const EYE_OUT: f64 = STOPPER_X + 50.0;
/// The reject bin in X and Y, and the height of its rim.
pub const BIN: ([f64; 2], [f64; 2]) = ([180.0, 420.0], [-400.0, -190.0]);
pub const BIN_Z: f64 = 900.0;

/// Tip of the suction cup for the positions of the axes.
pub fn tip(axes: [f64; 3]) -> [f64; 3] {
    [ORIGIN[0] + axes[X], ORIGIN[1] - axes[Y], ORIGIN[2] - axes[Z]]
}

// ---- signals ----

/// Inputs of the PLC. The number is bit n-1 of `Bits`; `MODULES` tells the channel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum In {
    /// Buttons; a click lasts 0.2 s.
    Start = 1,
    Stop,
    Reset,
    /// TRUE while the emergency stop is released.
    EstopOk,
    /// FALSE after a crash, until the machine is cleared.
    MachineOk,
    PartAtPick,
    /// The colour sensor at the pick point sees a bad part.
    PartBad,
    /// The vacuum switch: a part hangs on the cup.
    VacuumOk,
    TrayAtPlace,
    /// A tray passes the eye behind the stopper.
    TrayOut,
    StopperUp,
    StopperDown,
    ClampOpen,
    ClampClosed,
}

/// Outputs of the PLC, numbered in the same way.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Out {
    InfeedBelt = 1,
    Vacuum,
    TrayBelt,
    StopperDown,
    ClampClose,
    LampGreen,
    LampRed,
}

/// The modules in the order of the slaves, behind the operator panel. That one
/// carries the signals that are missing here.
pub const MODULES: [Module<In, Out>; 2] = [
    Module { name: "IO_Gap", place: "Trạm gắp phôi", inputs: &[In::PartAtPick, In::PartBad, In::VacuumOk], outputs: &[Out::InfeedBelt, Out::Vacuum] },
    Module {
        name: "IO_Khay",
        place: "Trạm khay",
        inputs: &[In::TrayAtPlace, In::TrayOut, In::StopperUp, In::StopperDown, In::ClampOpen, In::ClampClosed],
        outputs: &[Out::TrayBelt, Out::StopperDown, Out::ClampClose],
    },
];

pub const INPUTS: [(In, &str); 14] = [
    (In::Start, "Nút Chạy"),
    (In::Stop, "Nút Dừng"),
    (In::Reset, "Nút Xóa lỗi"),
    (In::EstopOk, "Dừng khẩn cấp đã nhả"),
    (In::MachineOk, "Máy không va chạm"),
    (In::PartAtPick, "Phôi tại điểm gắp"),
    (In::PartBad, "Phôi lỗi"),
    (In::VacuumOk, "Đã hút được phôi"),
    (In::TrayAtPlace, "Khay tại điểm đặt"),
    (In::TrayOut, "Khay đang ra"),
    (In::StopperUp, "Chặn khay ở trên"),
    (In::StopperDown, "Chặn khay ở dưới"),
    (In::ClampOpen, "Kẹp khay đã mở"),
    (In::ClampClosed, "Kẹp khay đã kẹp"),
];

pub const OUTPUTS: [(Out, &str); 7] = [
    (Out::InfeedBelt, "Băng cấp phôi"),
    (Out::Vacuum, "Hút chân không"),
    (Out::TrayBelt, "Băng khay"),
    (Out::StopperDown, "Hạ chặn khay"),
    (Out::ClampClose, "Kẹp khay"),
    (Out::LampGreen, "Đèn xanh"),
    (Out::LampRed, "Đèn đỏ"),
];

impl In {
    pub fn name(self) -> &'static str {
        INPUTS[self as usize - 1].1
    }
}

impl Out {
    pub fn name(self) -> &'static str {
        OUTPUTS[self as usize - 1].1
    }
}

impl Signal for In {
    fn number(self) -> u8 {
        self as u8
    }
}

impl Signal for Out {
    fn number(self) -> u8 {
        self as u8
    }
}

/// The servo axes, in the order of the slaves.
pub const X: usize = 0;
pub const Y: usize = 1;
pub const Z: usize = 2;

// ---- settings ----

/// Entries of the view, kept in the settings. Positions are those of the axes.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Recipe {
    /// Cells of the tray that are filled, and the distance between them.
    pub columns: u32,
    pub rows: u32,
    pub pitch: [f64; 2],
    pub pick: [f64; 3],
    /// The first cell.
    pub place: [f64; 3],
    pub reject: [f64; 2],
    /// Height at which the head travels.
    pub safe_z: f64,
    /// Shortest time for suction before the part is lifted, in seconds.
    pub vacuum_time: f64,
    pub xy_vel: f64,
    pub xy_acc: f64,
    pub z_vel: f64,
    pub z_acc: f64,
    /// Shortest time between two parts, in seconds, and the speed of their belt.
    pub part_interval: f64,
    pub belt_vel: f64,
    /// How many of a hundred parts are bad.
    pub bad_rate: f64,
    pub camera: [f32; 3],
}

pub const PICK_CAMERA: [f32; 3] = [-68.0, 30.0, 1.0];

impl Default for Recipe {
    fn default() -> Self {
        Recipe {
            columns: 4,
            rows: 3,
            pitch: [PITCH; 2],
            pick: [250.0, 150.0, 300.0],
            place: [85.0, 690.0, 290.0],
            reject: [550.0, 445.0],
            safe_z: 100.0,
            vacuum_time: 0.2,
            xy_vel: 1000.0,
            xy_acc: 5000.0,
            z_vel: 600.0,
            z_acc: 5000.0,
            part_interval: 1.0,
            belt_vel: 300.0,
            bad_rate: 10.0,
            camera: PICK_CAMERA,
        }
    }
}

/// Ranges of the entries, which the window uses as well.
pub const VEL_XY: (f64, f64) = (10.0, 1500.0);
pub const ACC_XY: (f64, f64) = (50.0, 15000.0);
pub const VEL_Z: (f64, f64) = (10.0, 1000.0);
pub const ACC_Z: (f64, f64) = (50.0, 15000.0);
pub const SAFE_Z: (f64, f64) = (0.0, 200.0);

impl Recipe {
    pub fn check(&self) -> Result<(), String> {
        for (what, v, (lo, hi)) in [
            ("Số cột", self.columns as f64, (1.0, CELLS[0] as f64)),
            ("Số hàng", self.rows as f64, (1.0, CELLS[1] as f64)),
            ("Bước cột", self.pitch[0], (PART, 200.0)),
            ("Bước hàng", self.pitch[1], (PART, 200.0)),
            ("X điểm gắp", self.pick[0], (0.0, STROKE[X])),
            ("Y điểm gắp", self.pick[1], (0.0, STROKE[Y])),
            ("Z điểm gắp", self.pick[2], (0.0, STROKE[Z])),
            ("X ô đầu", self.place[0], (0.0, STROKE[X])),
            ("Y ô đầu", self.place[1], (0.0, STROKE[Y])),
            ("Z đặt", self.place[2], (0.0, STROKE[Z])),
            ("X thùng lỗi", self.reject[0], (0.0, STROKE[X])),
            ("Y thùng lỗi", self.reject[1], (0.0, STROKE[Y])),
            ("Z an toàn", self.safe_z, SAFE_Z),
            ("Thời gian hút", self.vacuum_time, (0.0, 5.0)),
            ("Tốc độ XY", self.xy_vel, VEL_XY),
            ("Gia tốc XY", self.xy_acc, ACC_XY),
            ("Tốc độ Z", self.z_vel, VEL_Z),
            ("Gia tốc Z", self.z_acc, ACC_Z),
            ("Nhịp cấp phôi", self.part_interval, (0.3, 60.0)),
            ("Tốc độ băng", self.belt_vel, (50.0, 600.0)),
            ("Tỉ lệ phôi lỗi", self.bad_rate, (0.0, 100.0)),
        ] {
            if !(lo..=hi).contains(&v) {
                return Err(format!("{what} phải từ {lo} đến {hi}"));
            }
        }
        Ok(())
    }

    /// Axis positions X and Y of the cell `n` in a tray with so many columns, along
    /// one row after the other. They stay within the strokes; the machine finds out
    /// when the cell is elsewhere.
    pub fn cell(&self, n: u32, columns: u32) -> [f64; 2] {
        let columns = columns.max(1);
        let x = self.place[0] + (n % columns) as f64 * self.pitch[0];
        let y = self.place[1] + (n / columns) as f64 * self.pitch[1];
        [x.min(STROKE[X]), y.min(STROKE[Y])]
    }
}

impl Plant for Machine {
    type Recipe = Recipe;
    type Program = Auto;
    type Status = Status;
    fn kind(&self) -> &'static sii::Kind {
        &sii::PICK
    }
    fn lamps(&self) -> [u8; 2] {
        [Out::LampGreen as u8, Out::LampRed as u8]
    }
    fn program(&self) -> Auto {
        Auto::new()
    }
    fn advance(&mut self, dt: f64, out: Bits, axes: [f64; 3], recipe: &Recipe) {
        self.step(dt, out, axes, recipe);
    }
    fn sensors(&self) -> Bits {
        self.inputs()
    }
    fn emptied(&mut self) {
        self.tell_emptied();
    }
    fn entries(&self, r: &Recipe) -> Vec<f64> {
        let ([px, py], [ax, ay, az], [bx, by, bz], [rx, ry]) = (r.pitch, r.pick, r.place, r.reject);
        vec![
            r.columns as f64, r.rows as f64, px, py, ax, ay, az, bx, by, bz, rx, ry, r.safe_z, r.vacuum_time, r.xy_vel, r.xy_acc, r.z_vel, r.z_acc,
        ]
    }
    fn cycle(p: &mut Auto, dt: f64, inp: Bits, axes: [Axis; 3], recipe: &Recipe) -> (Bits, [Option<Goal>; 3]) {
        p.step(dt, inp, axes, recipe)
    }
    fn status(&self, p: &Auto) -> Status {
        p.status
    }
    fn report(&self, v: &dyn Fn(u8) -> u16) -> Status {
        Status { running: v(1) != 0, error: v(2), step: [v(3), v(4)], placed: v(5), good: v(6), rejected: v(7), trays: v(8) }
    }
}

// ---- what the window draws ----

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Part {
    pub id: u64,
    /// Middle of the part in X and Y, its underside in Z. World coordinates.
    pub at: [f64; 3],
    pub bad: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Tray {
    pub id: u64,
    /// Its middle; Y is always TRAY_Y.
    pub x: f64,
    /// Parts in it, in WORLD coordinates that follow the tray.
    pub parts: Vec<Part>,
}

/// A mistake of the program, or of the taught points, that breaks something. It
/// latches, and the machine stands still, until it is cleared.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Crash {
    /// The cup, or the part on it, was pushed into something.
    HeadHits,
    /// A part fell from the cup, or was let go too high or beside its place.
    PartDropped,
    /// A part was put down beside the middle of a cell.
    PartMisplaced,
}

impl Crash {
    pub fn text(self) -> &'static str {
        match self {
            Crash::HeadHits => "Đầu hút hoặc phôi đang gắp đâm vào vật bên dưới",
            Crash::PartDropped => "Phôi bị rơi: mất chân không, hoặc nhả phôi sai chỗ, quá cao",
            Crash::PartMisplaced => "Phôi đặt lệch ô khay. Kiểm tra điểm đặt và bước ô.",
        }
    }
}

/// Faults that the user injects.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Faults {
    pub estop: bool,
    pub no_parts: bool,
    pub no_trays: bool,
    /// Compressed air is off: no cylinder moves, and there is no vacuum.
    pub no_air: bool,
    /// The cup leaks: there is no vacuum.
    pub leak: bool,
    /// The light barrier at the pick point sees nothing.
    pub eye_dead: bool,
}

// ---- state of the program ----

pub const ERR_ESTOP: u16 = 1;
pub const ERR_CRASH: u16 = 2;
pub const ERR_AXIS: u16 = 3;
/// Only the PLC reports this; the built-in program does not need the network.
pub const ERR_IO: u16 = 4;
pub const ERR_VACUUM: u16 = 10;
pub const ERR_HEAD: u16 = 20;
pub const ERR_TRAY: u16 = 30;

pub fn error_text(code: u16) -> &'static str {
    match code {
        0 => "",
        ERR_ESTOP => "Dừng khẩn cấp",
        ERR_CRASH => "Máy bị va chạm",
        ERR_AXIS => "Một trục servo chưa sẵn sàng hoặc báo lỗi",
        ERR_IO => "Mất kết nối với một module I/O. Nối lại cáp rồi bấm Xóa lỗi.",
        ERR_VACUUM => "Không hút được phôi",
        ERR_HEAD => "Quá thời gian khi chạy đầu gắp",
        ERR_TRAY => "Quá thời gian ở trạm khay",
        _ => "Lỗi khác",
    }
}

/// Reported by the built-in program and by the PLC in the same way.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Status {
    pub running: bool,
    pub error: u16,
    /// Steps of the head and of the tray station, see `step_text`.
    pub step: [u16; 2],
    /// Parts in the current tray, then totals.
    pub placed: u16,
    pub good: u16,
    pub rejected: u16,
    pub trays: u16,
}

pub const STATIONS: [&str; 2] = ["Đầu gắp", "Khay"];

/// The steps of the two stations. The PLC program uses the same numbers.
pub fn step_text(station: usize, step: u16) -> &'static str {
    match (station, step) {
        (0, 0) => "Nâng đầu hút lên độ cao an toàn",
        (0, 10) => "Chạy tới điểm gắp",
        (0, 20) => "Chờ phôi tới điểm gắp",
        (0, 30) => "Hạ đầu hút xuống phôi",
        (0, 40) => "Hút chân không",
        (0, 50) => "Nâng phôi lên",
        (0, 60) => "Chạy tới ô khay",
        (0, 70) => "Chờ khay sẵn sàng",
        (0, 80) => "Hạ phôi vào ô khay",
        (0, 90) => "Nhả phôi",
        (0, 100) => "Nâng đầu hút lên",
        (0, 110) => "Đưa phôi lỗi tới thùng",
        (0, 120) => "Thả phôi lỗi",
        (1, 0) => "Chờ khay rỗng tới",
        (1, 10) => "Kẹp khay",
        (1, 20) => "Đang xếp phôi vào khay",
        (1, 30) => "Mở kẹp, hạ chặn",
        (1, 40) => "Đưa khay ra",
        (1, 50) => "Nâng chặn khay",
        _ => "",
    }
}
