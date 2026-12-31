//! Fills bottles and caps them. A piston pump on axis 1 meters four bottles at a
//! time, the bridge on axis 2 lifts the nozzles with the liquid, and the head on
//! axis 3 tightens the caps one by one. A scale and an eye judge every bottle.

mod auto;
mod machine;
mod scene;
#[cfg(test)]
mod tests;

use super::*;

pub static SPEC: Spec = Spec {
    function: Function::Filler,
    id: "filler",
    title: "Chiết rót đóng nắp",
    about: "Bơm pít tông rót bốn chai mỗi mẻ, vòi dâng theo mức nước, siết nắp, cân và loại chai lỗi.",
    tag: "Filler",
    slave: "AXISSIM-FIL",
    english: "filling and capping machine",
    product: 0x0004_020A,
    machine: || Box::new(machine::Line::new()),
    program: || Box::new(auto::Auto::default()),
    axes: [
        // Position of the pistons: 0 is empty.
        AxisSpec { name: "Bơm", var: "Bom", rotary: false, stroke: 300.0, zero: 0.0, start: 0.0, vel: 250.0, acc: 5000.0, mass: 25.0 },
        // Both count downwards from the top.
        AxisSpec { name: "Vòi rót", var: "VoiRot", rotary: false, stroke: 300.0, zero: 0.0, start: 0.0, vel: 1000.0, acc: 10000.0, mass: 12.0 },
        AxisSpec { name: "Đầu siết", var: "DauSiet", rotary: false, stroke: 300.0, zero: 0.0, start: 0.0, vel: 1000.0, acc: 10000.0, mass: 8.0 },
    ],
    inputs: In::WIRES,
    outputs: Out::WIRES,
    modules: &[
        Module {
            name: "IO_Rot",
            place: "Trạm rót",
            inputs: &[In::InLow as u8, In::InNeck as u8, In::Neck1 as u8, In::Neck2 as u8, In::Neck3 as u8, In::Neck4 as u8, In::GateInShut as u8, In::GateOutShut as u8],
            outputs: &[Out::FillBelt as u8, Out::GateIn as u8, Out::GateOut as u8],
        },
        Module {
            name: "IO_Bom",
            place: "Bơm và thùng chứa",
            inputs: &[In::SuctionOpen as u8, In::SuctionShut as u8, In::OutletOpen as u8, In::OutletShut as u8, In::TankLow as u8, In::TankHigh as u8, In::PressureHigh as u8],
            outputs: &[Out::Suction as u8, Out::Outlet as u8, Out::TankFill as u8],
        },
        Module {
            name: "IO_Nap",
            place: "Trạm đóng nắp",
            inputs: &[In::Queue as u8, In::CapReady as u8, In::CapBottle as u8, In::CapInShut as u8, In::CapOutShut as u8, In::ClampShut as u8, In::TorqueOk as u8],
            outputs: &[Out::LineBelt as u8, Out::CapIn as u8, Out::CapOut as u8, Out::Clamp as u8, Out::Spin as u8],
        },
        Module {
            name: "IO_Kiem",
            place: "Trạm kiểm tra",
            inputs: &[In::CheckBottle as u8, In::WeightOk as u8, In::CapOk as u8, In::PusherBack as u8, In::PusherOut as u8],
            outputs: &[Out::CheckOut as u8, Out::Pusher as u8],
        },
    ],
    entries: set::LIST,
    stations: &[
        StepList { name: "Trạm rót", var: "Fill", english: "filling", text: fill_text },
        StepList { name: "Bơm", var: "Pump", english: "pump", text: pump_text },
        StepList { name: "Trạm đóng nắp", var: "Cap", english: "capping", text: cap_text },
        StepList { name: "Trạm kiểm tra", var: "Check", english: "check", text: check_text },
    ],
    counters: &[
        Counter { name: "Đã rót", var: "Filled", english: "filled" },
        Counter { name: "Đã siết nắp", var: "Capped", english: "capped" },
        Counter { name: "Chai đạt", var: "Good", english: "good" },
        Counter { name: "Loại do cân", var: "BadWeight", english: "wrong weight" },
        Counter { name: "Loại do nắp", var: "BadCap", english: "bad cap" },
    ],
    errors: &[
        (10, "Thể tích rót lớn hơn sức chứa của chai. Giảm thể tích hoặc dùng chai cao hơn."),
        (11, "Có chai đổ ở cửa vào trạm rót. Bấm Nhặt chai đổ rồi chạy lại."),
        (12, "Chai đã xếp hàng mà không thấy đủ 4 chai dưới vòi. Kiểm tra mắt thần và chai đổ."),
        (13, "Mất chai dưới vòi khi vòi đang hạ. Mẻ này bị bỏ."),
        (14, "Áp suất bơm cao: có vòi rót bị tắc. Thông vòi rồi chạy lại."),
        (15, "Quá thời gian ở trạm rót"),
        (16, "Quá thời gian ở bơm: van hoặc pít tông không tới vị trí"),
        (17, "Thùng chứa cạn mà nước cấp không vào"),
        (18, "Chiều cao chai đã đổi khi trong máy còn chai cũ. Hãy dọn máy."),
        (20, "Hết nắp trong máng"),
        (21, "Quá thời gian ở trạm đóng nắp"),
        (22, "Ba chai liên tiếp không siết đủ lực"),
        (30, "Chai rời trạm đóng nắp mà không tới trạm kiểm tra"),
        (31, "Quá thời gian ở trạm kiểm tra"),
        (32, "Năm chai liên tiếp bị loại do cân. Kiểm tra công thức và vòi rót."),
    ],
    faults: &[
        ("Hết chai", "Không còn chai mới tới"),
        ("Tắc vòi 3", "Vòi 3 chỉ còn chảy một phần tư, chai dưới nó thiếu nước"),
        ("Hết nắp", "Phễu không cấp thêm nắp vào máng"),
        ("Trượt ren nắp", "Siết mãi không đủ lực"),
        ("Mất nước cấp", "Van cấp mở nhưng thùng chứa không đầy lên"),
        ("Mất khí nén", "Các van, chặn, kẹp và tay gạt đứng yên"),
        ("Hỏng mắt vòi 1", "Mắt thần không thấy chai dưới vòi 1"),
        ("Hỏng mắt trạm kiểm", "Mắt thần không thấy chai trên cân"),
    ],
    actions: &[
        ("Chai kế tiếp bị đổ", "Chai mới sẽ nằm ngang trên băng"),
        ("Nhặt chai đổ", "Lấy các chai nằm ngang ra khỏi băng"),
        ("Lấy mất chai dưới vòi 2", "Như khi có người rút chai ra"),
    ],
    clear: "Lấy hết chai ra khỏi máy và sửa chỗ hỏng",
    rate: "Chai/phút",
    views: &[
        ("Toàn cảnh", [-68.0, 24.0, 1.06], [230.0, 100.0, 1080.0]),
        ("Trạm rót", [-72.0, 18.0, 2.2], [-420.0, 150.0, 1260.0]),
        ("Đóng nắp", [-65.0, 20.0, 2.2], [860.0, 0.0, 1060.0]),
        ("Trước", [-90.0, 6.0, 1.12], [190.0, 0.0, 1170.0]),
        ("Trên", [-90.0, 89.0, 1.2], [190.0, 0.0, 900.0]),
    ],
    size: [3800.0, 3000.0],
    bounds: ([-1500.0, -700.0, 0.0], [1900.0, 900.0, 2300.0]),
};

fn fill_text(n: u16) -> &'static str {
    match n {
        0 => "Nâng vòi lên",
        10 => "Chờ đủ 4 chai",
        20 => "Đóng chặn vào",
        30 => "Dừng băng rót",
        40 => "Hạ vòi xuống đáy chai",
        50 => "Chờ bơm, mở van rót",
        60 => "Rót và dâng vòi",
        70 => "Đóng van rót",
        80 => "Nâng vòi khỏi chai",
        90 => "Chờ chỗ ở băng sau",
        100 => "Thả chai ra",
        110 => "Đóng chặn ra",
        _ => "",
    }
}

fn pump_text(n: u16) -> &'static str {
    match n {
        0 => "Mở van về thùng",
        5 => "Trả nước thừa về thùng",
        10 => "Mở van hút",
        20 => "Hút",
        30 => "Đóng van hút",
        40 => "Đã hút, chờ rót",
        50 => "Đẩy nước ra vòi",
        60 => "Chờ đóng van rót",
        _ => "",
    }
}

fn cap_text(n: u16) -> &'static str {
    match n {
        0 => "Nâng đầu siết",
        10 => "Chờ chai và nắp",
        20 => "Đóng chặn, kẹp chai",
        30 => "Hạ đầu siết",
        40 => "Siết nắp",
        50 => "Nâng lên, nhả kẹp",
        60 => "Chờ trạm kiểm tra trống",
        70 => "Thả chai",
        80 => "Đóng chặn ra",
        _ => "",
    }
}

fn check_text(n: u16) -> &'static str {
    match n {
        0 => "Rút tay gạt",
        10 => "Chờ chai",
        20 => "Cân và soi nắp",
        30 => "Thả chai đạt",
        40 => "Đóng chặn",
        45 => "Dừng băng để gạt",
        50 => "Gạt chai lỗi",
        _ => "",
    }
}

signals!(In, 6;
    InLow = "Có thân chai ở cửa vào",
    InNeck = "Có cổ chai ở cửa vào",
    Neck1 = "Chai dưới vòi 1",
    Neck2 = "Chai dưới vòi 2",
    Neck3 = "Chai dưới vòi 3",
    Neck4 = "Chai dưới vòi 4",
    GateInShut = "Chặn vào đã đóng",
    GateOutShut = "Chặn ra đã đóng",
    SuctionOpen = "Van hút đã mở",
    SuctionShut = "Van hút đã đóng",
    OutletOpen = "Van rót đã mở",
    OutletShut = "Van rót đã đóng",
    TankLow = "Thùng trên mức thấp",
    TankHigh = "Thùng đầy",
    PressureHigh = "Áp suất bơm cao",
    Queue = "Hàng chờ đóng nắp đầy",
    CapReady = "Có nắp ở miệng máng",
    CapBottle = "Chai dưới đầu siết",
    CapInShut = "Chặn trước đã đóng",
    CapOutShut = "Chặn sau đã đóng",
    ClampShut = "Kẹp chai đã đóng",
    TorqueOk = "Đủ lực siết",
    CheckBottle = "Chai trên cân",
    WeightOk = "Khối lượng đạt",
    CapOk = "Nắp đạt",
    PusherBack = "Tay gạt đã rút",
    PusherOut = "Tay gạt đã ra hết",
);

signals!(Out, 1;
    FillBelt = "Băng rót",
    GateIn = "Mở chặn vào",
    GateOut = "Mở chặn ra",
    Suction = "Mở van hút",
    Outlet = "Mở van rót",
    TankFill = "Mở van cấp nước",
    LineBelt = "Băng đóng nắp",
    CapIn = "Mở chặn trước",
    CapOut = "Mở chặn sau",
    Clamp = "Kẹp chai",
    Spin = "Động cơ siết",
    CheckOut = "Mở chặn trạm kiểm",
    Pusher = "Tay gạt chai lỗi",
);

entries!(set;
    Volume = Entry::new("Sản phẩm", "Thể tích rót", "fill volume (ml)", " ml", 500.0, (50.0, 800.0), 0),
    BottleH = Entry::new("Sản phẩm", "Chiều cao chai", "bottle height (mm)", " mm", 190.0, (150.0, 250.0), 0),
    Trim = Entry::new("Sản phẩm", "Hiệu chỉnh bơm", "pump trim (%)", " %", 100.0, (95.0, 105.0), 1),
    DipGap = Entry::new("Sản phẩm", "Khe vòi với đáy chai", "nozzle gap (mm)", " mm", 12.0, (5.0, 60.0), 0),
    FillFlow = Entry::new("Tốc độ", "Lưu lượng rót mỗi vòi", "fill flow (ml/s)", " ml/s", 200.0, (20.0, 400.0), 0),
    SuckFlow = Entry::new("Tốc độ", "Lưu lượng hút mỗi pít tông", "suction flow (ml/s)", " ml/s", 300.0, (50.0, 600.0), 0),
    PumpAcc = Entry::new("Tốc độ", "Gia tốc bơm", "pump acceleration (mm/s2)", " mm/s²", 800.0, (100.0, 4000.0), 0),
    NozzleVel = Entry::new("Tốc độ", "Tốc độ vòi rót", "nozzle velocity (mm/s)", " mm/s", 600.0, (20.0, 1000.0), 0),
    NozzleAcc = Entry::new("Tốc độ", "Gia tốc vòi rót", "nozzle acceleration (mm/s2)", " mm/s²", 4000.0, (100.0, 9000.0), 0),
    HeadVel = Entry::new("Tốc độ", "Tốc độ đầu siết", "head velocity (mm/s)", " mm/s", 700.0, (20.0, 1000.0), 0),
    HeadAcc = Entry::new("Tốc độ", "Gia tốc đầu siết", "head acceleration (mm/s2)", " mm/s²", 8000.0, (100.0, 9000.0), 0),
    BeltVel = Entry::new("Tốc độ", "Tốc độ băng rót", "filling belt velocity (mm/s)", " mm/s", 250.0, (80.0, 400.0), 0),
    LineVel = Entry::new("Tốc độ", "Tốc độ băng đóng nắp", "capping belt velocity (mm/s)", " mm/s", 350.0, (80.0, 400.0), 0),
    Every = Entry::world("Nguồn chai và cân", "Nhịp cấp chai", " s", 1.0, (0.5, 60.0), 1),
    Tol = Entry::world("Nguồn chai và cân", "Dung sai của cân", " %", 2.0, (0.5, 10.0), 1),
    BadCaps = Entry::world("Nguồn chai và cân", "Tỉ lệ nắp hỏng ren", " %", 3.0, (0.0, 100.0), 0),
);
