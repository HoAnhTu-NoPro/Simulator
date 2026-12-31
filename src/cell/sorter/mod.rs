//! Wheel sorter: parcels come one by one with a gap, a scanner reads where they
//! belong, and three beds of steered wheels send them into six chutes. What was
//! not read, does not fit or is not known runs on to the end of the line.

mod auto;
mod machine;
mod scene;
#[cfg(test)]
mod tests;

use super::*;

pub static SPEC: Spec = Spec {
    function: Function::Sorter,
    id: "sorter",
    title: "Wheel sorter phân loại",
    about: "Quét mã vạch và chia kiện vào 6 máng bằng ba bàn bánh xe xoay.",
    tag: "Sorter",
    slave: "AXISSIM-WSR",
    english: "wheel sorter",
    product: 0x0004_0208,
    machine: || Box::new(machine::Line::new()),
    program: || Box::new(auto::Auto::default()),
    axes: [wheels("Xoay 1", "Xoay1"), wheels("Xoay 2", "Xoay2"), wheels("Xoay 3", "Xoay3")],
    inputs: In::WIRES,
    outputs: Out::WIRES,
    modules: &[
        Module {
            name: "IO_Nap",
            place: "Băng tách và máy quét",
            inputs: &[In::EyeMeter as u8, In::EyeScan as u8, In::Pulse as u8, In::ReadDone as u8, In::NoRead as u8, In::Address1 as u8, In::Address2 as u8, In::Address4 as u8],
            outputs: &[Out::FeedBelt as u8, Out::MeterBelt as u8, Out::MainBelt as u8, Out::Scan as u8],
        },
        Module {
            name: "IO_Tram1",
            place: "Trạm rẽ 1",
            inputs: &[In::EyeBed1 as u8, In::InLeft1 as u8, In::InRight1 as u8, In::FullLeft1 as u8, In::FullRight1 as u8],
            outputs: &[Out::Wheels1 as u8, Out::LampLeft1 as u8, Out::LampRight1 as u8],
        },
        Module {
            name: "IO_Tram2",
            place: "Trạm rẽ 2",
            inputs: &[In::EyeBed2 as u8, In::InLeft2 as u8, In::InRight2 as u8, In::FullLeft2 as u8, In::FullRight2 as u8],
            outputs: &[Out::Wheels2 as u8, Out::LampLeft2 as u8, Out::LampRight2 as u8],
        },
        Module {
            name: "IO_Tram3",
            place: "Trạm rẽ 3 và cuối băng",
            inputs: &[In::EyeBed3 as u8, In::InLeft3 as u8, In::InRight3 as u8, In::FullLeft3 as u8, In::FullRight3 as u8, In::EyeEnd as u8, In::FullEnd as u8],
            outputs: &[Out::Wheels3 as u8, Out::LampLeft3 as u8, Out::LampRight3 as u8, Out::LampEnd as u8],
        },
    ],
    entries: set::LIST,
    stations: &[
        StepList { name: "Cấp kiện", var: "Infeed", english: "infeed", text: infeed_text },
        StepList { name: "Trạm rẽ 1", var: "Bed1", english: "bed 1", text: bed_text },
        StepList { name: "Trạm rẽ 2", var: "Bed2", english: "bed 2", text: bed_text },
        StepList { name: "Trạm rẽ 3", var: "Bed3", english: "bed 3", text: bed_text },
    ],
    counters: &[
        Counter { name: "Đúng máng", var: "Sorted", english: "sorted" },
        Counter { name: "Sai máng", var: "Missorted", english: "missorted" },
        Counter { name: "Không đọc được", var: "Unread", english: "not read" },
        Counter { name: "Không rẽ được", var: "Refused", english: "refused" },
        Counter { name: "Mất dấu", var: "Lost", english: "lost" },
        Counter { name: "Kiện lạ", var: "Unknown", english: "unknown" },
    ],
    errors: &[
        (10, "Khoảng cách kiện quá ngắn: bánh xe không kịp xoay giữa hai kiện. Tăng khoảng cách hoặc giảm tốc độ băng."),
        (11, "Mất xung đo băng, không theo dõi được kiện"),
        (12, "Quá nhiều kiện trên băng"),
        (20, "Kiện không rời băng tách"),
        (21, "Mắt thần băng tách báo sai: kiện đi qua mà không được thả"),
        (22, "Kiện không tới mắt thần máy quét"),
        (23, "Kẹt kiện ở mắt thần máy quét"),
        (24, "Máy quét không trả lời ba kiện liên tiếp"),
        (31, "Mắt thần trước trạm 1 hỏng: trạm sau thấy kiện mà nó không thấy"),
        (32, "Mắt thần trước trạm 2 hỏng: trạm sau thấy kiện mà nó không thấy"),
        (33, "Mắt thần trước trạm 3 hỏng: cuối băng thấy kiện mà nó không thấy"),
        (34, "Mắt thần cuối băng không thấy ba kiện liên tiếp"),
        (41, "Kẹt kiện ở mắt thần trước trạm 1"),
        (42, "Kẹt kiện ở mắt thần trước trạm 2"),
        (43, "Kẹt kiện ở mắt thần trước trạm 3"),
        (44, "Kẹt kiện ở mắt thần cuối băng"),
        (51, "Bánh xe trạm 1 không tới góc đặt"),
        (52, "Bánh xe trạm 2 không tới góc đặt"),
        (53, "Bánh xe trạm 3 không tới góc đặt"),
        (61, "Kiện rẽ ở trạm 1 không tới máng: kẹt ở cửa máng, bị lấy đi, hoặc hỏng mắt thần máng"),
        (62, "Kiện rẽ ở trạm 2 không tới máng: kẹt ở cửa máng, bị lấy đi, hoặc hỏng mắt thần máng"),
        (63, "Kiện rẽ ở trạm 3 không tới máng: kẹt ở cửa máng, bị lấy đi, hoặc hỏng mắt thần máng"),
        (64, "Cuối băng đầy, không ai lấy kiện"),
        (71, "Mắt thần báo đầy của trạm 1 không thấy kiện đã vào máng, hoặc mắt thần cửa máng bị che"),
        (72, "Mắt thần báo đầy của trạm 2 không thấy kiện đã vào máng, hoặc mắt thần cửa máng bị che"),
        (73, "Mắt thần báo đầy của trạm 3 không thấy kiện đã vào máng, hoặc mắt thần cửa máng bị che"),
        (74, "Mắt thần báo đầy ở cuối băng không thấy kiện đã đi qua"),
    ],
    faults: &[
        ("Mã vạch mờ", "Máy quét báo không đọc được mọi kiện"),
        ("Hỏng máy quét", "Máy quét không trả lời"),
        ("Không lấy hàng máng trái 1", "Máng trái 1 đầy dần, kiện của nó phải đi tới cuối băng"),
        ("Hỏng mắt thần trạm 2", "Mắt thần trước trạm 2 không thấy kiện"),
        ("Hỏng mắt thần máng trái 1", "Mắt thần ở cửa máng trái 1 không thấy kiện vào"),
        ("Hỏng mắt thần băng tách", "Kiện không được tách khoảng cách nữa"),
        ("Mất xung đo băng", "Bộ đếm xung của băng chính đứng yên"),
        ("Kẹt kiện trước trạm 2", "Một kiện mắc lại dưới mắt thần trước trạm 2"),
        ("Hết kiện", "Không còn kiện nào tới băng cấp"),
    ],
    actions: &[
        ("Lấy bớt một kiện", "Nhấc một kiện ra khỏi băng chính, chương trình phải nhận ra"),
        ("Đặt thêm một kiện", "Đặt một kiện chưa quét vào sau máy quét"),
    ],
    clear: "Lấy hết kiện ra khỏi băng và máng",
    rate: "Kiện/phút",
    views: &[
        ("Toàn cảnh", [-64.0, 38.0, 1.0], [900.0, 0.0, 450.0]),
        ("Trạm rẽ", [-66.0, 44.0, 2.7], [1500.0, 0.0, 700.0]),
        ("Máy quét", [-55.0, 28.0, 2.4], [-2700.0, 0.0, 800.0]),
        ("Trên", [-90.0, 90.0, 1.0], [900.0, 0.0, 500.0]),
        ("Trước", [-90.0, 10.0, 1.0], [900.0, 0.0, 700.0]),
    ],
    size: [11900.0, 6600.0],
    bounds: ([-4900.0, -2600.0, 0.0], [6300.0, 2600.0, 2000.0]),
};

/// A bed of wheels: 0 is straight on, more than 0 steers to the left.
const fn wheels(name: &'static str, var: &'static str) -> AxisSpec {
    AxisSpec { name, var, rotary: true, stroke: 100.0, zero: 50.0, start: 50.0, vel: 1200.0, acc: 30000.0, mass: 20.0 }
}

fn infeed_text(n: u16) -> &'static str {
    match n {
        0 => "Chờ kiện tới cuối băng tách",
        10 => "Giữ kiện, chờ đủ khoảng cách",
        20 => "Thả kiện vào băng chính",
        30 => "Băng chính tạm dừng",
        _ => "",
    }
}

fn bed_text(n: u16) -> &'static str {
    match n {
        0 => "Bánh thẳng, bàn trống",
        10 => "Đang xoay bánh",
        20 => "Bánh rẽ trái, chờ kiện",
        30 => "Bánh rẽ phải, chờ kiện",
        40 => "Kiện đi thẳng qua",
        50 => "Đưa kiện vào máng trái",
        60 => "Đưa kiện vào máng phải",
        _ => "",
    }
}

signals!(In, 6;
    EyeMeter = "Kiện ở cuối băng tách",
    EyeScan = "Kiện vào máy quét",
    Pulse = "Xung đo băng, 50 mm mỗi cạnh",
    ReadDone = "Đã đọc mã",
    NoRead = "Không đọc được mã",
    Address1 = "Địa chỉ, bit 1",
    Address2 = "Địa chỉ, bit 2",
    Address4 = "Địa chỉ, bit 4",
    EyeBed1 = "Kiện trước trạm 1",
    EyeBed2 = "Kiện trước trạm 2",
    EyeBed3 = "Kiện trước trạm 3",
    InLeft1 = "Kiện vào máng trái 1",
    InRight1 = "Kiện vào máng phải 1",
    InLeft2 = "Kiện vào máng trái 2",
    InRight2 = "Kiện vào máng phải 2",
    InLeft3 = "Kiện vào máng trái 3",
    InRight3 = "Kiện vào máng phải 3",
    FullLeft1 = "Máng trái 1 đầy",
    FullRight1 = "Máng phải 1 đầy",
    FullLeft2 = "Máng trái 2 đầy",
    FullRight2 = "Máng phải 2 đầy",
    FullLeft3 = "Máng trái 3 đầy",
    FullRight3 = "Máng phải 3 đầy",
    FullEnd = "Máng cuối băng đầy",
    EyeEnd = "Kiện tới cuối băng",
);

signals!(Out, 1;
    FeedBelt = "Băng cấp",
    MeterBelt = "Băng tách",
    MainBelt = "Băng chính",
    Scan = "Cho phép quét",
    Wheels1 = "Bánh xe trạm 1 quay",
    Wheels2 = "Bánh xe trạm 2 quay",
    Wheels3 = "Bánh xe trạm 3 quay",
    LampLeft1 = "Đèn máng trái 1 đầy",
    LampRight1 = "Đèn máng phải 1 đầy",
    LampLeft2 = "Đèn máng trái 2 đầy",
    LampRight2 = "Đèn máng phải 2 đầy",
    LampLeft3 = "Đèn máng trái 3 đầy",
    LampRight3 = "Đèn máng phải 3 đầy",
    LampEnd = "Đèn cuối băng đầy",
);

entries!(set;
    BeltVel = Entry::new("Tốc độ và khoảng cách", "Tốc độ băng", "belt velocity (mm/s)", " mm/s", 1400.0, (300.0, 1800.0), 0),
    Gap = Entry::new("Tốc độ và khoảng cách", "Khoảng cách kiện", "parcel gap (mm)", " mm", 1250.0, (800.0, 4000.0), 0),
    SteerVel = Entry::new("Bánh xe xoay", "Tốc độ xoay", "steering velocity (deg/s)", " độ/s", 900.0, (100.0, 1200.0), 0),
    SteerAcc = Entry::new("Bánh xe xoay", "Gia tốc xoay", "steering acceleration (deg/s2)", " độ/s²", 20000.0, (500.0, 30000.0), 0),
    Angle = Entry::new("Bánh xe xoay", "Góc rẽ", "steering angle (deg)", " độ", 45.0, (40.0, 48.0), 1),
    Every = Entry::world("Kiện hàng", "Nhịp kiện tới", " s", 1.0, (0.3, 60.0), 1),
    Longest = Entry::world("Kiện hàng", "Kiện dài nhất", " mm", 500.0, (200.0, 600.0), 0),
    Unreadable = Entry::world("Kiện hàng", "Mã không đọc được", " %", 4.0, (0.0, 100.0), 0),
    Take = Entry::world("Kiện hàng", "Nhịp lấy hàng ở máng", " s", 1.2, (0.5, 60.0), 1),
);
