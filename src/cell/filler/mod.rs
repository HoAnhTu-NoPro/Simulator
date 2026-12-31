//! EXAMPLE machine: boxes come on a belt to a stop, and axis 1 pushes them off.
//! To be replaced; it shows what a machine brings along.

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
    about: "Ví dụ.",
    tag: "Filler",
    slave: "AXISSIM-FIL",
    english: "filling and capping machine",
    product: 0x0004_020A,
    machine: || Box::new(machine::Line::new()),
    program: || Box::new(auto::Auto::default()),
    axes: [
        AxisSpec { name: "Đẩy", var: "Day", rotary: false, stroke: 500.0, zero: 0.0, start: 0.0, vel: 1500.0, acc: 10000.0, mass: 10.0 },
        AxisSpec { name: "Hai", var: "Hai", rotary: false, stroke: 500.0, zero: 0.0, start: 0.0, vel: 1500.0, acc: 10000.0, mass: 10.0 },
        AxisSpec { name: "Ba", var: "Ba", rotary: false, stroke: 500.0, zero: 0.0, start: 0.0, vel: 1500.0, acc: 10000.0, mass: 10.0 },
    ],
    inputs: In::WIRES,
    outputs: Out::WIRES,
    modules: &[Module { name: "IO_Bang", place: "Trạm băng tải", inputs: &[In::BoxAtStop as u8, In::BoxOff as u8], outputs: &[Out::Belt as u8] }],
    entries: set::LIST,
    stations: &[
        StepList { name: "Tay đẩy", var: "Push", english: "push", text: |n| ["Chờ thùng", "Đẩy thùng ra", "Rút về"].get(n as usize / 10).unwrap_or(&"") },
        StepList { name: "Băng tải", var: "Belt", english: "belt", text: |n| if n == 0 { "Dừng" } else { "Chạy" } },
    ],
    counters: &[
        Counter { name: "Đã đẩy", var: "Pushed", english: "pushed" },
        Counter { name: "Lần chờ", var: "Waits", english: "waits" },
    ],
    errors: &[(10, "Quá thời gian khi đẩy thùng")],
    faults: &[("Hỏng mắt thần", "Mắt thần tại chặn không thấy thùng")],
    actions: &[],
    clear: "Lấy hết thùng ra khỏi máy",
    rate: "Thùng/phút",
    views: &[("Toàn cảnh", [-60.0, 30.0, 1.0], [-300.0, 0.0, 700.0]), ("Trên", [-90.0, 90.0, 1.0], [-300.0, 0.0, 700.0])],
    size: [2600.0, 2000.0],
    bounds: ([-1500.0, -800.0, 0.0], [900.0, 800.0, 1500.0]),
};

signals!(In, 6;
    BoxAtStop = "Thùng tại chặn",
    BoxOff = "Thùng đã ra",
);

signals!(Out, 1;
    Belt = "Băng tải",
);

entries!(set;
    PushVel = Entry::new("Tốc độ", "Tốc độ đẩy", "push velocity (mm/s)", " mm/s", 500.0, (10.0, 1500.0), 0),
    PushAcc = Entry::new("Tốc độ", "Gia tốc đẩy", "push acceleration (mm/s2)", " mm/s²", 3000.0, (50.0, 10000.0), 0),
    PushTo = Entry::new("Vị trí", "Điểm đẩy tới", "push position (mm)", " mm", 400.0, (300.0, 500.0), 1).teach(0),
    Every = Entry::world("Vị trí", "Nhịp cấp thùng", " s", 2.0, (0.5, 60.0), 1),
);
