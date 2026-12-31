//! Stretch wrapper with a turntable. A roller conveyor brings a pallet onto the
//! rollers of the table, a plate presses on the load, and the table turns while a
//! carriage on a mast lets the film run up and down along the load. At the end a
//! clamp takes the film, a hot wire cuts it and a brush wipes its end down.
//!
//! World in mm: the middle of the table is at X = Y = 0, pallets move along X, and
//! the mast stands in front of the table. Heights of the load, of the film and of the
//! plate count from the top of the rollers, at Z = `ROLL_Z`.

mod auto;
mod machine;
mod scene;
#[cfg(test)]
mod tests;

use super::*;

const TABLE: usize = 0;
const CARRIAGE: usize = 1;
const PRESS: usize = 2;

/// Top of all rollers above the floor.
const ROLL_Z: f64 = 500.0;
/// Pallet along X and Y, and its height.
const PALLET: [f64; 3] = [1200.0, 1000.0, 144.0];
/// Ends of the infeed and of the outfeed along X, and half the length of the rollers
/// of the table. The corners of a pallet turn between the conveyors.
const INFEED: [f64; 2] = [-2900.0, -900.0];
const OUTFEED: [f64; 2] = [900.0, 2600.0];
const BED: f64 = 650.0;
/// Width of the film. The carriage at 0 lays its lower edge at the top of the rollers.
const FILM: f64 = 500.0;
/// The eye that finds the top of the load looks this far above the lower edge of the film.
const EYE_UP: f64 = 550.0;
/// Underside of the plate while axis 3 stands at 0; the axis counts downwards.
const PRESS_TOP: f64 = 2250.0;
/// The eye in the plate sees a load that is this near.
const NEAR: f64 = 250.0;
/// Highest load that the eye at the infeed lets through.
const TOO_HIGH: f64 = 2030.0;
/// Less film than this in m lets the sensor at the roll warn.
const LOW: f64 = 60.0;

pub static SPEC: Spec = Spec {
    function: Function::Wrapper,
    id: "wrapper",
    title: "Quấn màng pallet",
    about: "Bàn xoay quấn màng co quanh pallet: ép tải, quấn chân, quấn lên xuống theo chiều cao tải, kẹp và cắt màng.",
    tag: "Wrapper",
    slave: "AXISSIM-WRP",
    english: "pallet stretch wrapper",
    product: 0x0004_020C,
    machine: || Box::new(machine::Wrapper::new()),
    program: || Box::new(auto::Auto::default()),
    axes: [
        // 55 full turns. The table is at home at every multiple of 360 degrees.
        AxisSpec { name: "Bàn xoay", var: "Ban", rotary: true, stroke: 20000.0, zero: 100.0, start: 100.0, vel: 130.0, acc: 600.0, mass: 60.0 },
        AxisSpec { name: "Nâng màng", var: "Mang", rotary: false, stroke: 1800.0, zero: 0.0, start: 300.0, vel: 800.0, acc: 5000.0, mass: 80.0 },
        AxisSpec { name: "Tấm ép", var: "Ep", rotary: false, stroke: 1900.0, zero: 0.0, start: 0.0, vel: 800.0, acc: 10000.0, mass: 60.0 },
    ],
    inputs: In::WIRES,
    outputs: Out::WIRES,
    modules: &[
        Module {
            name: "IO_BangTai",
            place: "Băng vào và băng ra",
            inputs: &[In::PalletWait as u8, In::TooHigh as u8, In::Shifted as u8, In::GapInFree as u8, In::GapOutFree as u8, In::OutFree as u8, In::WrapOk as u8],
            outputs: &[Out::InfeedRun as u8, Out::OutfeedRun as u8],
        },
        Module {
            name: "IO_BanXoay",
            place: "Bàn xoay, kẹp và cắt màng",
            inputs: &[In::PalletOn as u8, In::TableHome as u8, In::ClampOpened as u8, In::ClampShut as u8, In::CutOut as u8, In::CutHome as u8, In::WireHot as u8, In::WipeOut as u8, In::WipeHome as u8],
            outputs: &[Out::TableRun as u8, Out::ClampOpen as u8, Out::WireHeat as u8, Out::Cutter as u8, Out::Wiper as u8],
        },
        Module {
            name: "IO_CotMang",
            place: "Cụm màng và tấm ép",
            inputs: &[In::LoadTop as u8, In::PressNear as u8, In::PressOn as u8, In::FilmOk as u8, In::FilmLow as u8],
            outputs: &[Out::FilmFeed as u8],
        },
    ],
    entries: set::LIST,
    stations: &[
        StepList { name: "Băng vào", var: "Feed", english: "infeed", text: feed_text },
        StepList { name: "Bàn xoay và quấn màng", var: "Wrap", english: "wrapping", text: wrap_text },
        StepList { name: "Băng ra", var: "Out", english: "outfeed", text: out_text },
    ],
    counters: &[
        Counter { name: "Pallet đạt", var: "Good", english: "good pallets" },
        Counter { name: "Pallet không đạt", var: "Bad", english: "bad pallets" },
        Counter { name: "Lần đứt màng", var: "Breaks", english: "film breaks" },
        Counter { name: "Vòng quấn", var: "Turns", english: "turns of this pallet" },
        Counter { name: "Cao tải (mm)", var: "Height", english: "load height (mm)" },
    ],
    errors: &[
        (11, "Tải quá cao, hãy sửa tải ở băng vào"),
        (12, "Tải xếp lệch, hãy sửa tải ở băng vào"),
        (13, "Khe giữa băng vào và bàn xoay bị che khi không nạp pallet"),
        (20, "Quá thời gian khi đưa pallet vào bàn xoay"),
        (21, "Pallet không nằm gọn trên bàn xoay"),
        (22, "Bàn xoay không ở góc nhận pallet"),
        (23, "Quá thời gian khi các trục về vị trí chờ"),
        (30, "Tấm ép không chạm tải"),
        (31, "Mắt thần của tấm ép không thấy tải"),
        (40, "Màng bị đứt, hãy xâu lại màng"),
        (41, "Kẹp không giữ được màng, hãy xâu lại màng"),
        (42, "Cuộn màng sắp hết hoặc đã hết, hãy thay cuộn màng"),
        (43, "Công thức cần nhiều vòng hơn hành trình của bàn xoay"),
        (44, "Mắt thần đỉnh tải báo sai so với tấm ép"),
        (45, "Trục đứng yên quá lâu khi đang quấn"),
        (50, "Kẹp màng không đóng hoặc không mở"),
        (51, "Dây cắt màng không nóng"),
        (52, "Tay cắt hoặc tay gạt không tới vị trí"),
        (60, "Quá thời gian khi đưa pallet ra"),
        (61, "Ba pallet liên tiếp quấn không đạt"),
    ],
    faults: &[
        ("Màng rách giữa chừng", "Màng đứt sau bốn vòng kể từ khi bắt đầu quấn hoặc xâu lại"),
        ("Cuộn màng cạn", "Cuộn màng chỉ còn nhiều nhất 12 m"),
        ("Hỏng báo sắp hết màng", "Cảm biến cuộn màng không báo nữa, nên màng hết khi đang quấn"),
        ("Kẹp không giữ màng", "Màng tuột khỏi kẹp khi bàn xoay kéo"),
        ("Tải quá cao", "Các pallet mới có tải cao 2300 mm"),
        ("Tải xếp lệch", "Các pallet mới có tải lệch 130 mm"),
        ("Hỏng mắt thần đỉnh tải", "Mắt thần trên cụm màng không thấy tải"),
        ("Kẹt mắt thần đỉnh tải", "Mắt thần trên cụm màng luôn báo có tải"),
        ("Hỏng mắt thần bàn xoay", "Không thấy pallet trên bàn xoay"),
        ("Hỏng mắt thần khe", "Hai mắt thần ở khe hai đầu bàn xoay luôn báo bị che"),
        ("Hỏng mắt thần băng vào", "Không thấy pallet ở cuối băng vào"),
        ("Hỏng mắt thần tấm ép", "Tấm ép không biết sắp tới tải"),
        ("Hỏng công tắc tấm ép", "Tấm ép không biết đã chạm tải"),
        ("Mất khí nén", "Kẹp, tay cắt và tay gạt đứng yên"),
        ("Dây cắt không nóng", "Tay cắt không cắt được màng"),
        ("Hết pallet", "Không có pallet mới vào máy"),
    ],
    actions: &[
        ("Thay cuộn màng", "Lắp cuộn màng mới và xâu màng. Chỉ làm được khi bàn xoay đứng yên."),
        ("Xâu lại màng", "Đưa đầu màng vào kẹp, hoặc dán lên tải đang quấn dở. Chỉ làm được khi bàn xoay đứng yên."),
        ("Sửa tải ở băng vào", "Bỏ bớt phần tải quá cao và xếp tải ngay ngắn"),
    ],
    clear: "Lấy hết pallet ra, xâu lại màng và thay cuộn nếu sắp hết",
    rate: "Pallet/phút",
    views: &[
        ("Toàn cảnh", [-52.0, 24.0, 1.0], [-60.0, 0.0, 1560.0]),
        ("Bàn xoay", [-40.0, 20.0, 1.75], [0.0, -350.0, 1330.0]),
        ("Kẹp và cắt", [-24.0, 34.0, 3.0], [0.0, -800.0, 720.0]),
        ("Trên", [-90.0, 90.0, 1.0], [-100.0, 100.0, 1000.0]),
        ("Trước", [-90.0, 3.0, 1.0], [-100.0, 0.0, 1700.0]),
        ("Cạnh", [0.0, 5.0, 1.0], [0.0, 100.0, 1700.0]),
    ],
    size: [6000.0, 4150.0],
    bounds: ([-2900.0, -1800.0, 0.0], [2700.0, 1800.0, 3400.0]),
};

fn feed_text(n: u16) -> &'static str {
    match n {
        0 => "Đưa pallet tới cuối băng",
        10 => "Kiểm tra chiều cao và độ lệch của tải",
        20 => "Pallet sẵn sàng",
        30 => "Chuyển pallet sang bàn xoay",
        _ => "",
    }
}

fn wrap_text(n: u16) -> &'static str {
    match n {
        0 => "Chuẩn bị",
        2 => "Bàn xoay về góc nhận",
        4 => "Tấm ép lên, cụm màng xuống",
        10 => "Chờ pallet",
        20 => "Nhận pallet",
        22 => "Kiểm tra vị trí pallet",
        30 => "Hạ tấm ép",
        32 => "Hạ chậm tới tải",
        34 => "Ép giữ tải",
        40 => "Tính số vòng quấn",
        50 => "Vòng đầu, kẹp giữ màng",
        55 => "Về cao độ quấn lại",
        56 => "Quấn lại một vòng",
        60 => "Quấn chân",
        70 => "Quấn đi lên",
        80 => "Quấn đỉnh",
        90 => "Quấn đi xuống",
        100 => "Vòng cuối, dừng ở góc nhận",
        110 => "Kẹp màng",
        120 => "Cắt màng",
        130 => "Gạt đuôi màng",
        135 => "Thu tay cắt và tay gạt",
        140 => "Nâng tấm ép",
        150 => "Chờ băng ra trống",
        160 => "Đưa pallet ra",
        _ => "",
    }
}

fn out_text(n: u16) -> &'static str {
    match n {
        0 => "Trống",
        10 => "Nhận pallet",
        20 => "Camera kiểm tra màng",
        30 => "Chờ xe nâng lấy pallet",
        _ => "",
    }
}

// The eyes in the gaps and at the end of the outfeed report a free way, so that a
// dead one stops the machine instead of letting it run into a pallet.
signals!(In, 6;
    PalletWait = "Pallet ở cuối băng vào",
    TooHigh = "Tải quá cao",
    Shifted = "Tải xếp lệch",
    GapInFree = "Khe vào thông",
    PalletOn = "Pallet trên bàn xoay",
    GapOutFree = "Khe ra thông",
    OutFree = "Cuối băng ra trống",
    WrapOk = "Camera báo màng đạt",
    TableHome = "Bàn xoay ở góc nhận",
    ClampOpened = "Kẹp màng đã mở",
    ClampShut = "Kẹp màng đã đóng",
    CutOut = "Tay cắt đã vươn",
    CutHome = "Tay cắt đã thu",
    WireHot = "Dây cắt đủ nóng",
    WipeOut = "Tay gạt đã vươn",
    WipeHome = "Tay gạt đã thu",
    LoadTop = "Mắt thần đỉnh thấy tải",
    PressNear = "Tấm ép sắp tới tải",
    PressOn = "Tấm ép chạm tải",
    FilmOk = "Màng căng, không đứt",
    FilmLow = "Cuộn màng sắp hết",
);

signals!(Out, 1;
    InfeedRun = "Băng vào chạy",
    TableRun = "Con lăn bàn xoay chạy",
    OutfeedRun = "Băng ra chạy",
    ClampOpen = "Mở kẹp màng",
    WireHeat = "Đốt nóng dây cắt",
    Cutter = "Vươn tay cắt",
    Wiper = "Vươn tay gạt",
    FilmFeed = "Bộ kéo giãn màng chạy",
);

entries!(set;
    FootWraps = Entry::new("Quấn màng", "Số vòng chân", "foot wraps", " vòng", 3.0, (1.0, 10.0), 0),
    TopWraps = Entry::new("Quấn màng", "Số vòng đỉnh", "top wraps", " vòng", 2.0, (1.0, 10.0), 0),
    Overlap = Entry::new("Quấn màng", "Chồng mép", "overlap (percent)", " %", 50.0, (0.0, 80.0), 0),
    Over = Entry::new("Quấn màng", "Phủ qua đỉnh", "film above the top (mm)", " mm", 50.0, (0.0, 200.0), 0),
    Foot = Entry::new("Quấn màng", "Cao độ chân", "foot position (mm)", " mm", 0.0, (0.0, 100.0), 1).teach(1),
    Rpm = Entry::new("Tốc độ", "Tốc độ quấn", "table speed (rpm)", " vòng/phút", 12.0, (2.0, 20.0), 1),
    TableAcc = Entry::new("Tốc độ", "Gia tốc bàn xoay", "table acceleration (deg/s2)", " °/s²", 60.0, (10.0, 400.0), 0),
    CarriageVel = Entry::new("Tốc độ", "Tốc độ cụm màng", "carriage velocity (mm/s)", " mm/s", 300.0, (50.0, 600.0), 0),
    PressVel = Entry::new("Tốc độ", "Tốc độ tấm ép", "press velocity (mm/s)", " mm/s", 400.0, (100.0, 500.0), 0),
    PressSlow = Entry::new("Tốc độ", "Tốc độ chạm tải", "press touch velocity (mm/s)", " mm/s", 100.0, (20.0, 150.0), 0),
    PressAcc = Entry::new("Tốc độ", "Gia tốc tấm ép", "press acceleration (mm/s2)", " mm/s²", 3000.0, (2500.0, 8000.0), 0),
    Tension = Entry::world("Cụm màng", "Lực căng màng", " N", 120.0, (40.0, 300.0), 0),
    Stretch = Entry::world("Cụm màng", "Kéo giãn trước", " %", 200.0, (0.0, 300.0), 0),
    Roll = Entry::world("Cụm màng", "Cuộn màng mới dài", " m", 1500.0, (100.0, 3000.0), 0),
    Every = Entry::world("Pallet", "Nhịp cấp pallet", " s", 5.0, (0.0, 600.0), 0),
    LoadLow = Entry::world("Pallet", "Tải thấp nhất", " mm", 1100.0, (800.0, 2000.0), 0),
    LoadHigh = Entry::world("Pallet", "Tải cao nhất", " mm", 1700.0, (800.0, 2000.0), 0),
    Take = Entry::world("Pallet", "Xe nâng lấy sau", " s", 8.0, (1.0, 600.0), 0),
    Layers = Entry::world("Kiểm tra màng", "Số lớp tối thiểu", " lớp", 2.0, (1.0, 10.0), 0),
    FootLayers = Entry::world("Kiểm tra màng", "Số lớp chân tối thiểu", " lớp", 3.0, (1.0, 15.0), 0),
);
