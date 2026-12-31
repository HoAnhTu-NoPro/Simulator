//! A bag palletizer of the high-level type: bags climb a belt, are pressed flat,
//! turned, grouped into rows and pushed row by row onto a split plate. The plate
//! opens and the layer drops on the pallet that stands on the hoist below it.
//!
//! World in mm: X runs downstream along the belts, Y away from the viewer, Z up.
//! The layer covers X 0..1200, Y -1500..-500. The floor is Z = 0.

mod auto;
mod machine;

pub use auto::Auto;
pub use machine::Machine;
pub use crate::station::{Axis, Bits, Goal, Source};

use crate::sii;
use crate::station::{Module, Plant, Signal};
use serde::{Deserialize, Serialize};

// ---- bags and pallets ----

pub const BAG_LENGTH: f64 = 600.0;
pub const BAG_WIDTH: f64 = 400.0;
/// Height of a bag before the press belt, as a multiple of its final height.
pub const RAW_HEIGHT: f64 = 1.25;
pub const PALLET_HEIGHT: f64 = 150.0;
pub const LAYER_X: f64 = 1200.0;
pub const LAYER_Y: f64 = 1000.0;
/// Pallets in a full magazine.
pub const MAGAZINE: u32 = 10;

/// Rows of a layer in the order in which they are pushed: how many bags, and
/// whether they are turned by 90 degrees. Layers alternate so that bags bond.
pub fn rows(layer: u32) -> [(u32, bool); 2] {
    if layer % 2 == 0 { [(2, false), (3, true)] } else { [(3, true), (2, false)] }
}

/// Depth of a row in Y.
pub fn row_depth(turned: bool) -> f64 {
    if turned { BAG_LENGTH } else { BAG_WIDTH }
}

// ---- layout, X unless noted ----

/// Bags appear here, lying lengthwise.
pub const BAG_START: f64 = -7500.0;
/// The infeed belt is level, climbs between these two points, and is level again.
pub const CLIMB: (f64, f64) = (-6900.0, -3100.0);
pub const INFEED_Z: f64 = 700.0;
/// Top of the press, turn and row belts.
pub const BELT_Z: f64 = 2440.0;
/// Ends of the infeed, press, turn and row belts.
pub const INFEED_BELT: (f64, f64) = (-7900.0, -2900.0);
pub const PRESS_BELT: (f64, f64) = (-2900.0, -1500.0);
pub const TURN_BELT: (f64, f64) = (-1500.0, -100.0);
pub const ROW_BELT: (f64, f64) = (-100.0, 1250.0);
pub const PRESS_ROLL: f64 = -2200.0;
/// Middle of the clamp that turns a bag.
pub const TURN_X: f64 = -800.0;
/// The end stop of the row belt.
pub const ROW_STOP: f64 = LAYER_X;
pub const BELT_WIDTH: f64 = 700.0;

/// Photo eyes across the belts.
pub const EYE_PRESS: f64 = -1560.0;
pub const EYE_TURN: f64 = -500.0;
pub const EYE_ROW_IN: f64 = -50.0;
pub const EYE_ROW_FULL: f64 = 60.0;
pub const EYE_ROW_END: f64 = 1190.0;

/// Y of the pusher face at axis position 0; it moves toward -Y.
pub const PUSHER_Y: f64 = 400.0;
/// Axis position at which the face stands on the near edge of the layer.
pub const PUSH_END: f64 = 900.0;
/// Middle of the layer, the hoist and all pallet conveyors in Y.
pub const LAYER_MID_Y: f64 = -1000.0;
/// Top and underside of the split plate.
pub const PLATE_TOP: f64 = 2430.0;
pub const PLATE_BOTTOM: f64 = 2400.0;
/// Top of the pallet conveyors, and of the hoist at axis position 0.
pub const PALLET_Z: f64 = 500.0;
/// Distance from there to the underside of the plate.
pub const HOIST_TOP: f64 = PLATE_BOTTOM - PALLET_Z;
/// Room that the program leaves between the stack and the plate.
pub const GAP: f64 = 20.0;

/// Middle X of a pallet in the magazine, waiting, on the hoist, and at the end
/// of the outfeed. Pallets are LAYER_X long.
pub const MAGAZINE_X: f64 = -2200.0;
pub const WAIT_X: f64 = -800.0;
pub const HOIST_X: f64 = 600.0;
pub const PALLET_BELT: (f64, f64) = (-2900.0, -50.0);
pub const HOIST_ROLLERS: (f64, f64) = (0.0, 1200.0);
pub const OUTFEED: (f64, f64) = (1250.0, 5350.0);
/// The pallet stands clear of the hoist when nothing overlaps this range.
pub const OUTFEED_ENTRY: (f64, f64) = (1200.0, 2600.0);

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
    BagPress,
    BagTurn,
    BagRowIn,
    BagRowEnd,
    RowFull,
    ClampOpen,
    ClampClosed,
    PusherUp,
    PusherDown,
    SqueezeOpen,
    SqueezeClosed,
    PressUp,
    PressDown,
    PlateClosed,
    PlateOpen,
    /// At least one pallet is left in the magazine.
    PalletStock,
    PalletWaiting,
    PalletOnHoist,
    OutfeedFree,
    /// The stack reaches up to within 10 mm of the plate, or higher.
    StackHigh,
    LayerOnPlate,
}

/// Outputs of the PLC, numbered in the same way.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Out {
    /// Lets the bagging machine put bags on the infeed belt.
    BagRequest = 1,
    InfeedBelt,
    /// Press belt and its rollers.
    PressBelt,
    TurnBelt,
    RowBelt,
    ClampClose,
    PusherDown,
    SqueezeClose,
    PressDown,
    PlateOpen,
    /// A rising edge drops one pallet out of the magazine.
    PalletRelease,
    PalletBelt,
    HoistRollers,
    Outfeed,
    LampGreen,
    LampRed,
}

/// The modules in the order of the slaves, behind the operator panel. That one
/// carries the signals that are missing here.
pub const MODULES: [Module<In, Out>; 3] = [
    Module {
        name: "IO_CapBao",
        place: "Trạm cấp và xoay bao",
        inputs: &[In::BagPress, In::BagTurn, In::ClampOpen, In::ClampClosed],
        outputs: &[Out::BagRequest, Out::InfeedBelt, Out::PressBelt, Out::TurnBelt, Out::ClampClose],
    },
    Module {
        name: "IO_XepLop",
        place: "Trạm xếp hàng và thả lớp",
        inputs: &[
            In::BagRowIn,
            In::BagRowEnd,
            In::RowFull,
            In::PusherUp,
            In::PusherDown,
            In::SqueezeOpen,
            In::SqueezeClosed,
            In::PressUp,
            In::PressDown,
            In::PlateClosed,
            In::PlateOpen,
            In::StackHigh,
            In::LayerOnPlate,
        ],
        outputs: &[Out::RowBelt, Out::PusherDown, Out::SqueezeClose, Out::PressDown, Out::PlateOpen],
    },
    Module {
        name: "IO_Pallet",
        place: "Trạm pallet",
        inputs: &[In::PalletStock, In::PalletWaiting, In::PalletOnHoist, In::OutfeedFree],
        outputs: &[Out::PalletRelease, Out::PalletBelt, Out::HoistRollers, Out::Outfeed],
    },
];

pub const INPUTS: [(In, &str); 26] = [
    (In::Start, "Nút Chạy"),
    (In::Stop, "Nút Dừng"),
    (In::Reset, "Nút Xóa lỗi"),
    (In::EstopOk, "Dừng khẩn cấp đã nhả"),
    (In::MachineOk, "Máy không va chạm"),
    (In::BagPress, "Bao cuối băng ép"),
    (In::BagTurn, "Bao tại kẹp xoay"),
    (In::BagRowIn, "Bao vào băng xếp hàng"),
    (In::BagRowEnd, "Bao tại chặn cuối"),
    (In::RowFull, "Hàng đã đầy"),
    (In::ClampOpen, "Kẹp đã mở"),
    (In::ClampClosed, "Kẹp đã đóng"),
    (In::PusherUp, "Tấm đẩy ở trên"),
    (In::PusherDown, "Tấm đẩy ở dưới"),
    (In::SqueezeOpen, "Ép vuông đã mở"),
    (In::SqueezeClosed, "Ép vuông đã ép"),
    (In::PressUp, "Tấm nén ở trên"),
    (In::PressDown, "Tấm nén ở dưới"),
    (In::PlateClosed, "Cửa lớp đã đóng"),
    (In::PlateOpen, "Cửa lớp đã mở"),
    (In::PalletStock, "Kho còn pallet"),
    (In::PalletWaiting, "Pallet ở vị trí chờ"),
    (In::PalletOnHoist, "Pallet trên bàn nâng"),
    (In::OutfeedFree, "Đầu băng ra trống"),
    (In::StackHigh, "Chồng bao sát cửa lớp"),
    (In::LayerOnPlate, "Có bao trên cửa lớp"),
];

pub const OUTPUTS: [(Out, &str); 16] = [
    (Out::BagRequest, "Xin cấp bao"),
    (Out::InfeedBelt, "Băng tải nghiêng"),
    (Out::PressBelt, "Băng ép bao"),
    (Out::TurnBelt, "Băng xoay bao"),
    (Out::RowBelt, "Băng xếp hàng"),
    (Out::ClampClose, "Đóng kẹp xoay"),
    (Out::PusherDown, "Hạ tấm đẩy"),
    (Out::SqueezeClose, "Ép vuông lớp bao"),
    (Out::PressDown, "Hạ tấm nén"),
    (Out::PlateOpen, "Mở cửa lớp"),
    (Out::PalletRelease, "Nhả pallet khỏi kho"),
    (Out::PalletBelt, "Băng cấp pallet"),
    (Out::HoistRollers, "Con lăn bàn nâng"),
    (Out::Outfeed, "Băng ra pallet"),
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

// ---- axes ----

/// The three servo axes, in the order of the slaves.
pub const TURN: usize = 0;
pub const PUSH: usize = 1;
pub const HOIST: usize = 2;

// ---- settings ----

/// Entries of the palletizer view, kept in the settings.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Recipe {
    pub layers: u32,
    pub bag_height: f64,
    /// Shortest time between two bags out of the bagging machine, in seconds.
    pub bag_interval: f64,
    /// Infeed and press belts, mm/s. The turn and row belts run 1.6 times as fast.
    pub belt_vel: f64,
    pub turn_vel: f64,
    pub turn_acc: f64,
    pub push_vel: f64,
    pub push_acc: f64,
    pub hoist_vel: f64,
    pub hoist_acc: f64,
    /// A forklift takes full pallets from the end of the outfeed.
    pub forklift: bool,
    pub camera: [f32; 3],
}

pub const PALLET_CAMERA: [f32; 3] = [-60.0, 22.0, 1.0];

impl Default for Recipe {
    fn default() -> Self {
        Recipe {
            layers: 6,
            bag_height: 130.0,
            bag_interval: 3.5,
            belt_vel: 500.0,
            turn_vel: 180.0,
            turn_acc: 720.0,
            push_vel: 900.0,
            push_acc: 2500.0,
            hoist_vel: 400.0,
            hoist_acc: 800.0,
            forklift: true,
            camera: PALLET_CAMERA,
        }
    }
}

impl Recipe {
    /// Ranges that keep a full stack below the plate.
    pub fn check(&self) -> Result<(), String> {
        for (what, v, lo, hi) in [
            ("Số lớp", self.layers as f64, 1.0, 10.0),
            ("Chiều cao bao", self.bag_height, 60.0, 170.0),
            ("Nhịp cấp bao", self.bag_interval, 0.5, 60.0),
            ("Tốc độ băng", self.belt_vel, 50.0, 1000.0),
            ("Tốc độ xoay", self.turn_vel, 5.0, 360.0),
            ("Gia tốc xoay", self.turn_acc, 10.0, 2500.0),
            ("Tốc độ đẩy", self.push_vel, 10.0, 2000.0),
            ("Gia tốc đẩy", self.push_acc, 10.0, 8000.0),
            ("Tốc độ nâng", self.hoist_vel, 5.0, 800.0),
            ("Gia tốc nâng", self.hoist_acc, 10.0, 1800.0),
        ] {
            if !(lo..=hi).contains(&v) {
                return Err(format!("{what} phải từ {lo} đến {hi}"));
            }
        }
        Ok(())
    }
}

impl Plant for Machine {
    type Recipe = Recipe;
    type Program = Auto;
    type Status = Status;
    fn kind(&self) -> &'static sii::Kind {
        &sii::PALLET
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
        vec![r.layers as f64, r.bag_height, r.turn_vel, r.turn_acc, r.push_vel, r.push_acc, r.hoist_vel, r.hoist_acc]
    }
    fn cycle(p: &mut Auto, dt: f64, inp: Bits, axes: [Axis; 3], recipe: &Recipe) -> (Bits, [Option<Goal>; 3]) {
        p.step(dt, inp, axes, recipe)
    }
    fn status(&self, p: &Auto) -> Status {
        p.status
    }
    fn report(&self, v: &dyn Fn(u8) -> u16) -> Status {
        Status { running: v(1) != 0, error: v(2), step: [v(3), v(4), v(5), v(6)], bags: v(7), rows: v(8), layers: v(9), pallets: v(10) }
    }
}

// ---- what the window draws ----

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bag {
    pub id: u64,
    /// Middle of the bag in X and Y, its underside in Z. World coordinates.
    pub at: [f64; 3],
    /// Degrees about Z; at 0 the long side lies along X.
    pub angle: f64,
    pub height: f64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Pallet {
    pub id: u64,
    /// Middle of the pallet in X, its underside in Z. Y is always LAYER_MID_Y.
    pub x: f64,
    pub z: f64,
    /// Bags on it, in WORLD coordinates that follow the pallet.
    pub bags: Vec<Bag>,
    pub layers: u32,
}

/// Cylinders from 0, at rest, to 1, fully out: clamp closed, pusher down, side
/// plates pressed on, press plate down, split plate open.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Cylinders {
    pub clamp: f64,
    pub pusher: f64,
    pub squeeze: f64,
    pub press: f64,
    pub plate: f64,
}

/// A mistake of the program that breaks something. It latches, and the machine
/// stands still, until it is cleared.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Crash {
    /// The plate opened without a pallet right below it.
    LayerDropped,
    /// The hoist lifted the stack into the closed plate.
    StackHitsPlate,
    /// The pusher came down on bags, or a bag ran into the lowered pusher.
    PusherHitsBag,
    /// The pusher moved a row while the plate was not closed, or while the side
    /// plates were in.
    PushBlocked,
    /// More bags than fit ran onto the row belt.
    RowOverflow,
    /// A bag left the clamp askew, or the belt pulled on a clamped bag.
    BagAskew,
    /// A pallet ran against the hoist while the hoist was not down.
    PalletBlocked,
}

impl Crash {
    pub fn text(self) -> &'static str {
        match self {
            Crash::LayerDropped => "Cửa lớp mở khi chưa có pallet ngay bên dưới, lớp bao đã rơi",
            Crash::StackHitsPlate => "Bàn nâng đẩy chồng bao vào cửa lớp đang đóng",
            Crash::PusherHitsBag => "Tấm đẩy va vào bao",
            Crash::PushBlocked => "Đẩy hàng khi cửa lớp chưa đóng hoặc tấm ép vuông chưa mở",
            Crash::RowOverflow => "Quá nhiều bao trên băng xếp hàng",
            Crash::BagAskew => "Bao bị lệch tại kẹp xoay",
            Crash::PalletBlocked => "Pallet chạy vào khi bàn nâng chưa hạ hết",
        }
    }
}

/// Faults that the user injects.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Faults {
    pub estop: bool,
    /// The bagging machine delivers nothing.
    pub no_bags: bool,
    /// Bags stick at the turn clamp although the belt runs.
    pub bag_jam: bool,
    /// Compressed air is off: no cylinder moves.
    pub no_air: bool,
    /// The photo eye at the turn clamp sees nothing.
    pub eye_dead: bool,
}

// ---- state of the program ----

pub const ERR_ESTOP: u16 = 1;
pub const ERR_CRASH: u16 = 2;
pub const ERR_AXIS: u16 = 3;
/// Only the PLC reports this; the built-in program does not need the network.
pub const ERR_IO: u16 = 4;
pub const ERR_TURN: u16 = 10;
pub const ERR_ROW: u16 = 20;
pub const ERR_LAYER: u16 = 30;
pub const ERR_PALLET: u16 = 40;

pub fn error_text(code: u16) -> &'static str {
    match code {
        0 => "",
        ERR_ESTOP => "Dừng khẩn cấp",
        ERR_CRASH => "Máy bị va chạm",
        ERR_AXIS => "Một trục servo chưa sẵn sàng hoặc báo lỗi",
        ERR_IO => "Mất kết nối với một module I/O. Nối lại cáp rồi bấm Xóa lỗi.",
        ERR_TURN => "Quá thời gian ở trạm xoay bao",
        ERR_ROW => "Quá thời gian ở trạm xếp hàng và đẩy",
        ERR_LAYER => "Quá thời gian ở trạm thả lớp",
        ERR_PALLET => "Quá thời gian khi chuyển pallet",
        _ => "Lỗi khác",
    }
}

/// Reported by the built-in program and by the PLC in the same way.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Status {
    pub running: bool,
    pub error: u16,
    /// Steps of the turn, row, layer and pallet stations, see `step_text`.
    pub step: [u16; 4],
    /// Bags in the current row, rows on the plate, layers on the pallet.
    pub bags: u16,
    pub rows: u16,
    pub layers: u16,
    pub pallets: u16,
}

pub const STATIONS: [&str; 4] = ["Xoay bao", "Xếp hàng và đẩy", "Thả lớp", "Pallet"];

/// The steps of the four stations. The PLC program uses the same numbers.
pub fn step_text(station: usize, step: u16) -> &'static str {
    match (station, step) {
        (0, 0) => "Chờ bao tới kẹp",
        (0, 10) => "Đóng kẹp",
        (0, 20) => "Xoay bao 90°",
        (0, 30) => "Mở kẹp",
        (0, 40) => "Chờ băng xếp hàng nhận bao",
        (0, 50) => "Đưa bao sang băng xếp hàng",
        (1, 0) => "Gom đủ bao cho một hàng",
        (1, 10) => "Chờ cửa lớp sẵn sàng",
        (1, 20) => "Hạ tấm đẩy",
        (1, 30) => "Đẩy hàng vào lớp",
        (1, 40) => "Nâng tấm đẩy",
        (1, 50) => "Rút tấm đẩy về",
        (2, 0) => "Chờ đủ một lớp",
        (2, 10) => "Ép vuông lớp bao",
        (2, 20) => "Chờ bàn nâng tới vị trí",
        (2, 30) => "Mở cửa lớp",
        (2, 40) => "Nén lớp bao xuống",
        (2, 50) => "Nâng tấm nén",
        (2, 60) => "Hạ bàn nâng một lớp",
        (2, 70) => "Đóng cửa lớp, mở ép vuông",
        (3, 0) => "Chờ pallet rỗng",
        (3, 10) => "Đưa pallet vào bàn nâng",
        (3, 20) => "Nâng pallet lên",
        (3, 30) => "Đang xếp bao",
        (3, 40) => "Hạ pallet đầy xuống",
        (3, 50) => "Chờ băng ra trống",
        (3, 60) => "Đưa pallet đầy ra",
        _ => "",
    }
}
