//! Flying saw: a line pushes out a pipe without ever stopping. The saw runs along
//! with the pipe, clamps it, cuts it and returns. A light barrier on its own axis
//! sees the front of the pipe a little before the saw has to start.
//!
//! World in mm: X along the pipe with the blade in its waiting place at 0, the
//! middle of the pipe at Y = 0.

mod auto;
mod machine;
mod scene;
#[cfg(test)]
mod tests;

use super::*;

/// Stroke of the carriage, and how far its nose stands before the blade.
const STROKE: f64 = 1000.0;
const NOSE: f64 = 250.0;
/// Place of the length eye in X when its axis reads 0.
const EYE_ZERO: f64 = 300.0;
/// Eye before the saw, which sees the pipe come.
const SAW_EYE: f64 = -320.0;
/// Way of the measuring wheel from one change of its signal to the next.
const PULSE: f64 = 10.0;
/// The blade takes this much of the pipe away.
const KERF: f64 = 3.0;
/// The lowest tooth stands this far above the underside of the pipe while the blade is up.
const BLADE_GAP: f64 = 175.0;
/// From here on the blade is through every pipe.
const THROUGH: f64 = 185.0;
/// Ends of the tilting table, and the eye before it.
const TILT: [f64; 2] = [2150.0, 3750.0];
const TILT_EYE: f64 = 1850.0;
/// The line follows a new speed setting only this fast, in mm/s².
const LINE_DRIFT: f64 = 4.0;

pub static SPEC: Spec = Spec {
    function: Function::Saw,
    id: "saw",
    title: "Cưa bay cắt ống",
    about: "Ống ra liên tục không dừng. Bàn cưa chạy đuổi cho cùng tốc độ, kẹp, cắt rồi quay về.",
    tag: "Saw",
    slave: "AXISSIM-SAW",
    english: "flying saw",
    product: 0x0004_020B,
    machine: || Box::new(machine::Saw::new()),
    program: || Box::new(auto::Auto::default()),
    axes: [
        AxisSpec { name: "Bàn cưa", var: "BanCua", rotary: false, stroke: STROKE, zero: 0.0, start: 0.0, vel: 2000.0, acc: 8000.0, mass: 120.0 },
        AxisSpec { name: "Lưỡi cưa", var: "LuoiCua", rotary: false, stroke: 230.0, zero: 0.0, start: 0.0, vel: 800.0, acc: 8000.0, mass: 30.0 },
        AxisSpec { name: "Mắt đo", var: "MatDo", rotary: false, stroke: 1000.0, zero: 0.0, start: 0.0, vel: 600.0, acc: 3000.0, mass: 10.0 },
    ],
    inputs: In::WIRES,
    outputs: Out::WIRES,
    modules: &[
        Module { name: "IO_Tuyen", place: "Tuyến ra ống", inputs: &[In::PipeLeft as u8, In::PipeAtSaw as u8, In::WheelPulse as u8], outputs: &[Out::LineRun as u8] },
        Module {
            name: "IO_Cua",
            place: "Bàn cưa",
            inputs: &[In::ClampOpen as u8, In::ClampClosed as u8, In::SawAtSpeed as u8, In::SawMotorOk as u8, In::BladeWhole as u8],
            outputs: &[Out::ClampClose as u8, Out::SawMotor as u8],
        },
        Module {
            name: "IO_Ra",
            place: "Bàn ra",
            inputs: &[In::LengthEye as u8, In::TiltEntry as u8, In::PieceAtEnd as u8, In::LengthOk as u8, In::TiltHome as u8, In::TiltDown as u8, In::BinEmpty as u8],
            outputs: &[Out::Rollers as u8, Out::TiltGood as u8, Out::TiltScrap as u8, Out::BundleOut as u8],
        },
    ],
    entries: set::LIST,
    stations: &[
        StepList { name: "Bàn cưa", var: "Saw", english: "saw", text: saw_text },
        StepList { name: "Đo chiều dài", var: "Eye", english: "length eye", text: |n| ["Đặt mắt đo", "Chờ đoạn trước đi qua", "Chờ đầu ống", "Đã thấy đầu ống"].get(n as usize / 10).unwrap_or(&"") },
        StepList { name: "Bàn ra", var: "Out", english: "outfeed", text: |n| ["Chờ đoạn ống tới cuối bàn", "Chờ được lật", "Lật ống", "Hạ máng lật"].get(n as usize / 10).unwrap_or(&"") },
        StepList { name: "Bó ống", var: "Bundle", english: "bundle", text: |n| if n == 0 { "Đang gom" } else { "Đưa bó ra" } },
    ],
    counters: &[
        Counter { name: "Ống đạt", var: "Good", english: "good pieces" },
        Counter { name: "Ống loại", var: "Scrap", english: "scrap pieces" },
        Counter { name: "Trong bó", var: "InBundle", english: "pieces in bundle" },
        Counter { name: "Bó xong", var: "Bundles", english: "bundles" },
        Counter { name: "Vừa cắt (0,1 mm)", var: "LastLength", english: "last length (0.1 mm)" },
        Counter { name: "Trễ lệnh (ms)", var: "Delay", english: "command delay (ms)" },
    ],
    errors: &[
        (10, "Hành trình bàn cưa không đủ. Giảm tốc độ tuyến, hoặc tăng tốc độ ăn hay gia tốc đồng bộ."),
        (11, "Chiều dài cắt quá ngắn: bàn cưa sẽ đâm vào mắt đo. Tăng chiều dài hoặc giảm tốc độ tuyến."),
        (12, "Bàn cưa không kịp chạy về trước nhát cắt kế tiếp. Tăng chiều dài, tốc độ về, hoặc giảm tốc độ tuyến."),
        (13, "Bàn lăn ra quá chậm so với nhịp cắt"),
        (20, "Bàn cưa không đạt tốc độ của ống"),
        (21, "Sắp hết hành trình mà chưa cắt xong"),
        (22, "Quá thời gian khi bàn cưa chuẩn bị hoặc chạy về"),
        (23, "Tới lúc cắt mà lưỡi cưa chưa vào vị trí"),
        (24, "Kẹp không giữ được ống"),
        (25, "Kẹp không mở"),
        (30, "Mắt đo chiều dài không thấy đầu ống"),
        (31, "Mắt đo chiều dài báo khi ống chưa tới. Lau bụi trên mắt đo."),
        (32, "Tốc độ tuyến lệch quá 15% so với cài đặt"),
        (33, "Không có xung từ bánh đo"),
        (34, "Hết ống trong tuyến"),
        (35, "Ống thò ra quá dài. Hãy dọn máy."),
        (40, "Lưỡi cưa bị gãy, cần thay lưỡi"),
        (41, "Lưỡi cưa không đạt tốc độ quay"),
        (42, "Lưỡi cưa bị ghì khi cắt. Giảm tốc độ ăn hoặc thay lưỡi mòn."),
        (43, "Motor lưỡi cưa nhảy bảo vệ"),
        (50, "Đoạn ống không tới cuối bàn ra"),
        (51, "Không lật được đoạn ống"),
        (52, "Bàn ra còn nhiều ống, không cắt tiếp được"),
        (53, "Ba ống liền nhau sai chiều dài"),
        (60, "Bó ống không ra khỏi máng"),
    ],
    faults: &[
        ("Tuyến chạy nhanh", "Ống ra nhanh hơn cài đặt 6% và lúc nhanh lúc chậm"),
        ("Lưỡi cưa mòn", "Lưỡi mòn chỉ chịu được tốc độ ăn 80 mm/s"),
        ("Gãy lưỡi cưa", "Lưỡi mất răng, không cắt được nữa"),
        ("Kẹp không đóng", "Van kẹp kẹt, kẹp đứng ở vị trí mở"),
        ("Hỏng mắt đo", "Mắt đo chiều dài không thấy ống"),
        ("Bụi che mắt đo", "Mắt đo chiều dài luôn báo có ống"),
        ("Hết ống", "Đuôi ống đi vào tuyến. Tắt sự cố thì ống mới được hàn nối vào."),
        ("Nhảy motor cưa", "Rơ le nhiệt ngắt motor lưỡi cưa"),
        ("Kẹt bánh đo", "Bánh đo không quay nên không có xung"),
        ("Hỏng mắt cuối bàn", "Mắt ở cuối bàn ra không thấy đoạn ống"),
    ],
    actions: &[],
    clear: "Lấy hết ống ra, thay lưỡi cưa và đặt đầu ống về trước bàn cưa",
    rate: "Ống/phút",
    views: &[
        ("Toàn cảnh", [-62.0, 28.0, 0.95], [620.0, -100.0, 900.0]),
        ("Cụm cưa", [-52.0, 22.0, 2.5], [250.0, 0.0, 1080.0]),
        ("Bàn ra", [-55.0, 32.0, 2.0], [2850.0, -250.0, 700.0]),
        ("Trên", [-90.0, 89.0, 0.95], [600.0, -100.0, 700.0]),
    ],
    size: [6600.0, 3600.0],
    bounds: ([-2700.0, -1500.0, 0.0], [4000.0, 1200.0, 2200.0]),
};

fn saw_text(n: u16) -> &'static str {
    match n {
        0 => "Nhấc lưỡi, mở kẹp",
        10 => "Về vị trí chờ",
        11 | 12 => "Chạy thử để đo độ trễ",
        20 => "Chờ lưỡi cưa quay đủ nhanh",
        30 => "Chờ đúng lúc xuất phát",
        40 => "Đuổi cho kịp ống",
        50 => "Kẹp ống",
        60 => "Cắt",
        70 => "Nhấc lưỡi",
        80 => "Mở kẹp",
        90 => "Kiểm tra lưỡi",
        100 => "Chạy về",
        _ => "",
    }
}

signals!(In, 6;
    PipeLeft = "Còn ống vào tuyến",
    PipeAtSaw = "Ống tới bàn cưa",
    WheelPulse = "Xung bánh đo",
    ClampOpen = "Kẹp đã mở",
    ClampClosed = "Kẹp đã giữ ống",
    SawAtSpeed = "Lưỡi cưa đủ tốc độ",
    SawMotorOk = "Motor cưa bình thường",
    BladeWhole = "Lưỡi cưa còn nguyên",
    LengthEye = "Mắt đo chiều dài",
    TiltEntry = "Ống tới bàn lật",
    PieceAtEnd = "Ống ở cuối bàn",
    LengthOk = "Chiều dài đạt",
    TiltHome = "Máng lật nằm ngang",
    TiltDown = "Máng lật hết cỡ",
    BinEmpty = "Máng bó trống",
);

signals!(Out, 1;
    LineRun = "Cho tuyến chạy",
    ClampClose = "Đóng kẹp",
    SawMotor = "Motor lưỡi cưa",
    Rollers = "Bàn lăn ra",
    TiltGood = "Lật vào máng bó",
    TiltScrap = "Lật vào thùng loại",
    BundleOut = "Đưa bó ra",
);

entries!(set;
    LineVel = Entry::new("Ống", "Tốc độ tuyến", "line velocity (mm/s)", " mm/s", 250.0, (50.0, 400.0), 0),
    Length = Entry::new("Ống", "Chiều dài cắt", "cut length (mm)", " mm", 1000.0, (400.0, 1300.0), 1),
    PipeDia = Entry::new("Ống", "Đường kính ống", "pipe diameter (mm)", " mm", 60.0, (30.0, 90.0), 0),
    BundleSize = Entry::new("Ống", "Số ống một bó", "bundle size", "", 7.0, (1.0, 30.0), 0),
    Tolerance = Entry::world("Ống", "Dung sai", " mm", 2.0, (0.2, 20.0), 1),
    CutFeed = Entry::new("Cưa", "Tốc độ ăn lưỡi", "cutting feed (mm/s)", " mm/s", 120.0, (10.0, 300.0), 0),
    SyncAcc = Entry::new("Cưa", "Gia tốc đồng bộ", "synchronous acceleration (mm/s2)", " mm/s²", 1000.0, (300.0, 3000.0), 0),
    ReturnVel = Entry::new("Cưa", "Tốc độ chạy về", "return velocity (mm/s)", " mm/s", 1000.0, (100.0, 1800.0), 0),
    ReturnAcc = Entry::new("Cưa", "Gia tốc chạy về", "return acceleration (mm/s2)", " mm/s²", 4000.0, (500.0, 7000.0), 0),
    Trim = Entry::new("Cưa", "Bù chiều dài", "length trim (mm)", " mm", 0.0, (-20.0, 20.0), 1),
    DelayComp = Entry::new("Cưa", "Tự bù trễ (1: có)", "delay compensation (0 or 1)", "", 1.0, (0.0, 1.0), 0),
    TableVel = Entry::new("Bàn ra", "Tốc độ bàn lăn", "outfeed table velocity (mm/s)", " mm/s", 900.0, (200.0, 1200.0), 0),
    SpeedWave = Entry::world("Tuyến thực tế", "Dao động tốc độ", " %", 0.5, (0.0, 2.0), 1),
    WheelError = Entry::world("Tuyến thực tế", "Sai số bánh đo", " %", 0.3, (-2.0, 2.0), 1),
);
