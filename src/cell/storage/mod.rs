//! An automatic warehouse for totes: a stacker crane runs on a rail between a high
//! rack and a low one, and its telescopic fork reaches into both. Totes come in on
//! one conveyor and leave on another, both at the left end of the low rack.
//!
//! World in mm: X along the aisle, Y away from the viewer with the rail at 0, Z up.
//! The high rack is on the far side (Y > 0), the low one on the near side.

mod auto;
mod machine;
mod scene;
#[cfg(test)]
mod tests;

use super::*;

const X: usize = 0;
const Z: usize = 1;
const FORK: usize = 2;

// ---- measures that the mechanics and the picture share ----

/// Bins of the high rack come first, level by level from below, then the low rack.
const COLUMNS: usize = 10;
const LEVELS: usize = 6;
const FAR_BINS: usize = COLUMNS * LEVELS;
/// The low rack begins at the third column; the conveyors have the first two.
const NEAR_FIRST: usize = 2;
const NEAR_LEVELS: usize = 2;
const NEAR_COLUMNS: usize = COLUMNS - NEAR_FIRST;
const BINS: usize = FAR_BINS + NEAR_COLUMNS * NEAR_LEVELS;

/// Middle of the first column, where axis X reads 0, and the way to the next.
const X0: f64 = -2340.0;
const PITCH_X: f64 = 520.0;
/// Top of the fork where axis Z reads 0, underside of the totes in the lowest level,
/// and the way to the next level.
const Z0: f64 = 300.0;
const SHELF: f64 = 400.0;
const PITCH_Z: f64 = 400.0;
/// The conveyors are as high as the second level.
const BELT: f64 = SHELF + PITCH_Z;
/// Middle of a tote in its bin or on the end of a conveyor, seen from the rail.
const REACH: f64 = 720.0;
/// Width, depth and height of a tote.
const TOTE: Point = [400.0, 600.0, 220.0];
/// Faces of the racks towards the aisle.
const FACE: f64 = 400.0;
/// Width of a rack post in X.
const POST: f64 = 50.0;
/// Beam below every shelf, seen from the underside of its totes.
const BEAM: [f64; 2] = [-115.0, -80.0];
const FORK_HALF: f64 = 300.0;
const FORK_HIGH: f64 = 40.0;

/// Where the conveyors begin and end in Y, and where a tote changes from one belt to
/// the next.
const BELT_FAR: f64 = -400.0;
const BELT_SPLIT: f64 = -1460.0;
const BELT_NEAR: f64 = -3320.0;
/// Middle of a tote at the outer end of a conveyor.
const OUTER: f64 = -3000.0;
/// Light barriers across the belts. Those of the outfeed stand so close that no tote
/// can hide between them.
const EYE_FEED: f64 = -1500.0;
const EYE_DROP: f64 = -950.0;
const EYE_PASSED: f64 = -1520.0;

/// Plates that the bin eyes must see in a test, left of the racks: position of axis X.
const PLATE: f64 = -400.0;

/// Side (1 far, -1 near), column and level of a bin, counted from 0.
fn place(bin: usize) -> (f64, usize, usize) {
    if bin < FAR_BINS {
        (1.0, bin % COLUMNS, bin / COLUMNS)
    } else {
        let k = bin - FAR_BINS;
        (-1.0, NEAR_FIRST + k % NEAR_COLUMNS, k / NEAR_COLUMNS)
    }
}

pub static SPEC: Spec = Spec {
    function: Function::Storage,
    id: "storage",
    title: "Kho tự động AS/RS",
    about: "Cẩu xếp dỡ chạy giữa hai dãy kệ, càng co duỗi cất thùng vào ô trống gần nhất và lấy ra theo thứ tự nhập trước xuất trước.",
    tag: "Storage",
    slave: "AXISSIM-ASR",
    english: "storage crane",
    product: 0x0004_0209,
    machine: || Box::new(machine::Store::new()),
    program: || Box::new(auto::Auto::default()),
    axes: [
        AxisSpec { name: "X dọc lối đi", var: "X", rotary: false, stroke: 5200.0, zero: 450.0, start: 450.0, vel: 3000.0, acc: 5000.0, mass: 300.0 },
        AxisSpec { name: "Z nâng hạ", var: "Z", rotary: false, stroke: 2200.0, zero: 0.0, start: 475.0, vel: 1500.0, acc: 5000.0, mass: 80.0 },
        AxisSpec { name: "Càng", var: "Cang", rotary: false, stroke: 1500.0, zero: 750.0, start: 750.0, vel: 2000.0, acc: 8000.0, mass: 40.0 },
    ],
    inputs: In::WIRES,
    outputs: Out::WIRES,
    modules: &[
        Module {
            name: "IO_Nhap",
            place: "Băng nhập",
            inputs: &[In::FeedReady as u8, In::AtPickup as u8, In::CodeA as u8, In::CodeB as u8],
            outputs: &[Out::FeedBelt as u8, Out::PickBelt as u8],
        },
        Module { name: "IO_Xuat", place: "Băng xuất", inputs: &[In::AtDrop as u8, In::OutPassed as u8, In::AtExit as u8], outputs: &[Out::DropBelt as u8, Out::ExitBelt as u8] },
        Module {
            name: "IO_Cau",
            place: "Trên cẩu",
            inputs: &[
                In::ToteOnFork as u8,
                In::ForkCentred as u8,
                In::CarriageClear as u8,
                In::BinFar as u8,
                In::BinNear as u8,
                In::AtColumn as u8,
                In::LevelLow as u8,
                In::LevelHigh as u8,
            ],
            outputs: &[Out::Beacon as u8],
        },
    ],
    entries: set::LIST,
    stations: &[
        StepList { name: "Cẩu", var: "Crane", english: "crane", text: crane_text },
        StepList {
            name: "Lệnh",
            var: "Job",
            english: "job",
            text: |n| ["Không có lệnh", "Nhập kho", "Xuất kho", "Nhập rồi xuất cùng chuyến", "Đưa thùng lạ ra", "Kiểm tra sai lệch"].get(n as usize).unwrap_or(&""),
        },
        StepList {
            name: "Băng nhập",
            var: "Infeed",
            english: "infeed",
            text: |n| ["Chờ thùng", "Đưa thùng tới điểm lấy", "Thùng chờ cẩu", "Cẩu đang lấy thùng"].get(n as usize / 10).unwrap_or(&""),
        },
        StepList { name: "Băng xuất", var: "Outfeed", english: "outfeed", text: |n| ["Sẵn sàng", "Đưa thùng ra", "Đầy, chờ lấy bớt thùng"].get(n as usize / 10).unwrap_or(&"") },
    ],
    counters: &[
        Counter { name: "Đã cất", var: "Stored", english: "stored" },
        Counter { name: "Đã xuất", var: "Retrieved", english: "retrieved" },
        Counter { name: "Đang tồn", var: "Stock", english: "stock" },
        Counter { name: "Chuyến kép", var: "Doubles", english: "double cycles" },
        Counter { name: "Thùng lạ đã đưa ra", var: "Returned", english: "returned" },
        Counter { name: "Sai lệch", var: "Mismatches", english: "mismatches" },
    ],
    errors: &[
        (auto::ERR_POSITION, "Cẩu đứng yên mà không tới được vị trí cần tới"),
        (auto::ERR_STROKE, "Vị trí cột hoặc tầng trong cài đặt vượt hành trình của trục"),
        (auto::ERR_NOT_CENTRED, "Càng chưa ở giữa hoặc hỏng cảm biến càng ở giữa"),
        (auto::ERR_CENTRED_STUCK, "Càng đã thò ra mà cảm biến vẫn báo càng ở giữa"),
        (auto::ERR_NOT_AT_BIN, "Cẩu không đứng đúng ô. Xem lại vị trí cột và tầng trong cài đặt."),
        (auto::ERR_NO_TOTE, "Đã nâng mà không thấy thùng trên càng. Bấm Xóa lỗi rồi Chạy, cẩu hạ lại và làm lại."),
        (auto::ERR_TOTE_STUCK, "Càng phải trống mà cảm biến vẫn báo có thùng"),
        (auto::ERR_TOTE_LOST, "Mất tín hiệu thùng trên càng khi đang mang thùng"),
        (auto::ERR_SLIPPED, "Thùng hoặc càng nhô ra khỏi bàn nâng. Bấm Chỉnh thùng trên càng rồi Xóa lỗi."),
        (auto::ERR_EYE_BLIND, "Mắt thần dò ô không thấy tấm thử"),
        (auto::ERR_EYE_STUCK, "Mắt thần dò ô vẫn báo có thùng ở chỗ trống"),
        (auto::ERR_INFEED, "Thùng không tới điểm lấy: kẹt băng nhập hoặc hỏng mắt thần"),
        (auto::ERR_PICKUP_STUCK, "Đã lấy thùng đi mà mắt thần điểm lấy vẫn báo có thùng"),
        (auto::ERR_FULL, "Băng xuất đầy quá lâu, không ai lấy thùng"),
        (auto::ERR_OUTFEED, "Thùng không rời chỗ đặt: kẹt băng xuất hoặc hỏng mắt thần"),
        (auto::ERR_DROP_BLIND, "Đã đặt thùng lên băng xuất mà mắt thần không thấy"),
    ],
    faults: &[
        ("Kẹt băng nhập", "Thùng mắc giữa hai đoạn băng nhập"),
        ("Không ai lấy thùng ra", "Thùng dồn lại ở cuối băng xuất"),
        ("Hỏng cảm biến càng ở giữa", "Cảm biến luôn báo càng chưa ở giữa"),
        ("Thùng trượt trên càng", "Khi càng thu về, thùng bị tụt lại và nhô ra khỏi bàn nâng"),
        ("Mắt thần dò ô bị mù", "Hai mắt thần dò ô không thấy gì"),
        ("Mắt thần dò ô bị kẹt", "Hai mắt thần dò ô luôn báo có thùng"),
        ("Hỏng cảm biến thùng trên càng", "Cảm biến luôn báo càng trống"),
        ("Hỏng mắt thần điểm lấy", "Mắt thần ở điểm lấy không thấy thùng"),
        ("Không đọc được mã", "Đầu đọc mã không nhận ra loại hàng, thùng được đưa thẳng ra"),
        ("Hết thùng nhập", "Không ai đặt thùng lên băng nhập"),
    ],
    actions: &[
        ("Đặt một thùng vào ô bất kỳ", "Ai đó để một thùng vào ô trống mà chương trình không biết"),
        ("Lấy trộm một thùng", "Ai đó lấy một thùng khỏi kệ mà chương trình không biết"),
        ("Chỉnh thùng trên càng", "Đặt thùng bị trượt về lại giữa bàn nâng"),
    ],
    clear: "Lấy hết thùng ra khỏi kho, cẩu và băng tải",
    rate: "Lượt cất và xuất/phút",
    views: &[
        ("Toàn cảnh", [-68.0, 28.0, 1.02], [-60.0, -900.0, 1300.0]),
        ("Lối đi", [-160.0, 30.0, 0.84], [150.0, -700.0, 1150.0]),
        ("Từ băng tải", [-122.0, 32.0, 0.88], [150.0, -1050.0, 1180.0]),
        ("Trên", [-90.0, 89.0, 0.95], [100.0, -1100.0, 700.0]),
    ],
    size: [8200.0, 5200.0],
    bounds: ([-4000.0, -3600.0, 0.0], [4000.0, 1300.0, 3200.0]),
};

fn crane_text(n: u16) -> &'static str {
    match n {
        0 => "Chờ lệnh",
        5 => "Thu càng về giữa",
        10 => "Chạy tới chỗ lấy",
        20 => "Dò thùng cần lấy",
        30 => "Thò càng xuống dưới thùng",
        40 => "Nâng thùng",
        45 => "Hạ lại chỗ cũ",
        47 => "Thu càng, chưa lấy được thùng",
        50 => "Thu càng cùng thùng",
        60 => "Mang thùng tới chỗ đặt",
        70 => "Dò ô trống",
        80 => "Đưa thùng vào",
        90 => "Hạ thùng",
        100 => "Thu càng về",
        105 => "Quay lại ô vừa cất",
        110 => "Dò thùng vừa cất",
        200 => "Chạy tới tấm thử mắt thần",
        210 => "Thử mắt thần ở chỗ trống",
        _ => "",
    }
}

signals!(In, 6;
    FeedReady = "Thùng cuối băng nhập 1",
    AtPickup = "Thùng ở điểm lấy",
    CodeA = "Mã loại hàng bit 0",
    CodeB = "Mã loại hàng bit 1",
    AtDrop = "Thùng ở chỗ đặt",
    OutPassed = "Thùng qua băng xuất 2",
    AtExit = "Thùng ở cuối băng xuất",
    ToteOnFork = "Có thùng trên càng",
    ForkCentred = "Càng ở giữa",
    CarriageClear = "Không có gì nhô khỏi bàn nâng",
    BinFar = "Ô kệ cao có thùng",
    BinNear = "Ô kệ thấp có thùng",
    AtColumn = "Đúng tâm cột",
    LevelLow = "Đúng tầng, càng dưới đáy thùng",
    LevelHigh = "Đúng tầng, càng trên đáy ô",
);

signals!(Out, 1;
    FeedBelt = "Băng nhập 1",
    PickBelt = "Băng nhập 2 (điểm lấy)",
    DropBelt = "Băng xuất 1 (chỗ đặt)",
    ExitBelt = "Băng xuất 2",
    Beacon = "Đèn báo cẩu chạy",
);

entries!(set;
    TargetA = Entry::new("Tồn kho giữ lại", "Loại A (đỏ)", "stock target A", " thùng", 6.0, (0.0, 24.0), 0),
    TargetB = Entry::new("Tồn kho giữ lại", "Loại B (lục)", "stock target B", " thùng", 6.0, (0.0, 24.0), 0),
    TargetC = Entry::new("Tồn kho giữ lại", "Loại C (lam)", "stock target C", " thùng", 6.0, (0.0, 24.0), 0),
    Every = Entry::world("Nhịp", "Nhịp đặt thùng nhập", " s", 5.0, (1.0, 120.0), 1),
    TakeTime = Entry::world("Nhịp", "Thời gian lấy thùng ra", " s", 3.0, (0.5, 120.0), 1),
    XVel = Entry::new("Tốc độ", "Tốc độ X", "X velocity (mm/s)", " mm/s", 2000.0, (50.0, 3000.0), 0),
    XAcc = Entry::new("Tốc độ", "Gia tốc X", "X acceleration (mm/s2)", " mm/s²", 2500.0, (100.0, 5000.0), 0),
    ZVel = Entry::new("Tốc độ", "Tốc độ Z", "Z velocity (mm/s)", " mm/s", 1000.0, (50.0, 1500.0), 0),
    ZAcc = Entry::new("Tốc độ", "Gia tốc Z", "Z acceleration (mm/s2)", " mm/s²", 2500.0, (100.0, 5000.0), 0),
    ForkVel = Entry::new("Tốc độ", "Tốc độ càng", "fork velocity (mm/s)", " mm/s", 1200.0, (50.0, 2000.0), 0),
    ForkAcc = Entry::new("Tốc độ", "Gia tốc càng", "fork acceleration (mm/s2)", " mm/s²", 4000.0, (100.0, 8000.0), 0),
    FirstX = Entry::new("Vị trí ô", "X của cột 1", "X of column 1 (mm)", " mm", 0.0, (-100.0, 100.0), 1).teach(0),
    PitchX = Entry::new("Vị trí ô", "Bước cột", "column pitch (mm)", " mm", 520.0, (500.0, 540.0), 1),
    FirstZ = Entry::new("Vị trí ô", "Z đáy thùng tầng 1", "Z of level 1 (mm)", " mm", 100.0, (0.0, 200.0), 1).teach(1),
    PitchZ = Entry::new("Vị trí ô", "Bước tầng", "level pitch (mm)", " mm", 400.0, (380.0, 420.0), 1),
    StationZ = Entry::new("Vị trí ô", "Z đáy thùng trên băng", "Z of the conveyors (mm)", " mm", 500.0, (400.0, 600.0), 1).teach(1),
    Reach = Entry::new("Vị trí ô", "Tầm thò của càng", "fork reach (mm)", " mm", 720.0, (690.0, 750.0), 1).teach(2),
);
