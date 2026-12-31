//! The pick and place machine: its picture in space, and its panel on the right.

mod scene;

use super::pallet::{
    Canvas, Rate, Run, Signals, chosen, counter_line, crash_bar, links, move_view, part_names, run_panel, section, signal_list, station_boxes, variable_rows,
};
use super::robot::Camera;
use super::*;
use crate::path::Point;
use crate::pick::*;
use crate::station::Source;
use scene::{BOUNDS, Shown};

/// Middle of the picture for the whole machine, and for the gantry.
const WHOLE: Point = [-185.0, -250.0, 950.0];
const HEAD: Point = [60.0, -330.0, 1050.0];

/// What the window remembers of the picture between two frames.
struct Picture {
    canvas: Canvas,
    /// Everything that the last drawing depended on.
    key: Option<Key>,
    /// Point in the middle of the picture.
    focus: Point,
    names: bool,
    placed: Rate,
}

#[derive(PartialEq)]
struct Key {
    parts: Vec<Part>,
    trays: Vec<Tray>,
    loose: [Option<Part>; 2],
    numbers: [f64; 7],
    binned: u32,
    signals: [Bits; 2],
    view: ([f32; 3], Point, Rect, f32, bool),
    modules: [(bool, bool); 2],
}

type Shared = Arc<Mutex<Picture>>;

/// What the picture and the panel show of the machine, copied once per frame.
struct State {
    machine: Machine,
    source: Source,
    inputs: Bits,
    outputs: Bits,
    status: Status,
    /// Operator panel and I/O modules, see `links`.
    links: Vec<(bool, u8)>,
}

impl App {
    /// Fills everything below the header.
    pub fn pick(&mut self, ui: &mut Ui, v: &[View]) {
        let state = {
            let bus = self.bus.lock();
            let Some(s) = &bus.pick else { return };
            let d = &s.device;
            State { machine: d.machine.clone(), source: d.source(), inputs: d.inputs(), outputs: d.outputs(), status: d.status(), links: links(&bus) }
        };
        egui::Panel::right("details").resizable(false).exact_size(370.0).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.pick_details(ui, v, &state));
        });
        egui::CentralPanel::default().show(ui, |ui| self.pick_view(ui, &state));
    }

    fn pick_view(&mut self, ui: &mut Ui, s: &State) {
        let c = colors(ui);
        let recipe = self.work.pick.get_or_insert_default();
        let shared: Shared = ui
            .data_mut(|d| {
                let new = || Arc::new(Mutex::new(Picture { canvas: Canvas::new(), key: None, focus: WHOLE, names: false, placed: Rate::default() }));
                d.get_temp_mut_or_insert_with(egui::Id::unique("pick and place"), new).clone()
            });
        let picture = &mut *shared.lock();

        let wide = ui.available_width() > 700.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            for (text, view, focus) in [
                ("Toàn cảnh", PICK_CAMERA, WHOLE),
                ("Cụm gắp", [-62.0, 30.0, 2.2], HEAD),
                ("Trên", [-90.0, 90.0, 1.0], WHOLE),
                ("Trước", [-90.0, 0.0, 1.0], WHOLE),
                ("Cạnh", [0.0, 0.0, 1.0], WHOLE),
            ] {
                if ui.button(text).on_hover_text("Kéo chuột trái để xoay, chuột phải để dời hình, lăn chuột để phóng to").clicked() {
                    (recipe.camera, picture.focus) = (view, focus);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.checkbox(&mut picture.names, "Tên bộ phận");
            });
        });

        let height = (ui.available_height() - 104.0).max(200.0);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        let fit = |zoom: f32| (rect.width() as f64 / 3700.0).min(rect.height() as f64 / 2850.0) * zoom as f64;
        move_view(ui, &response, &mut recipe.camera, &mut picture.focus, BOUNDS, fit);
        let [yaw, pitch, zoom] = recipe.camera;
        let camera = Camera::look([yaw, pitch], rect, picture.focus, fit(zoom));
        let shown = Shown {
            machine: s.machine.clone(),
            inputs: s.inputs,
            outputs: s.outputs,
            dark: ui.visuals().dark_mode,
            modules: std::array::from_fn(|k| s.links.get(k + 1).map_or((false, false), |l| (l.0, l.1 == esc::AL_OP))),
        };
        picture.render(ui, rect, &camera, recipe.camera, &shown);
        if let Some(texture) = &picture.canvas.texture {
            egui::Image::new((texture.id(), rect.size())).paint_at(ui, rect);
        }
        let p = ui.painter().with_clip_rect(rect);
        p.rect_stroke(rect, 0.0, Stroke::new(1.0, c.rail), egui::StrokeKind::Inside);
        if picture.names {
            part_names(&p, rect, &camera, scene::names(&shown), &c);
        }
        if let Some(crash) = s.machine.crash
            && crash_bar(ui, rect, crash.text(), "Lấy hết phôi và khay ra khỏi máy", wide)
            && let Some(p) = &mut self.bus.lock().pick
        {
            p.device.machine.clear();
        }

        ui.add_space(2.0);
        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
        let t = &s.status;
        let rate = picture.placed.count(ui.input(|i| i.time), s.machine.placed);
        let counters = [
            ("Trong khay", t.placed.to_string()),
            ("Phôi tốt", t.good.to_string()),
            ("Phôi lỗi", t.rejected.to_string()),
            ("Khay xong", t.trays.to_string()),
            ("Phôi/phút", rate.map_or("0".into(), |r| format!("{r:.1}"))),
        ];
        counter_line(ui, &counters);
        let steps: Vec<_> = (0..2).map(|k| (STATIONS[k], k == 0 || t.step[k] != 0, step_text(k, t.step[k]))).collect();
        station_boxes(ui, &steps, t.running, s.source == Source::Manual, 2);
    }

    fn pick_details(&mut self, ui: &mut Ui, v: &[View], s: &State) {
        self.pick_run(ui, v, s);
        section(ui, "Điểm gắp và điểm đặt", true, |ui| self.point_section(ui, s));
        section(ui, "Tốc độ và nhịp", true, |ui| self.speed_section(ui));
        section(ui, "Trục servo", true, |ui| self.axis_section(ui, v, s.source));
        section(ui, "Tín hiệu I/O", false, |ui| self.pick_signals(ui, s));
        section(ui, "Giả lập sự cố", false, |ui| self.pick_faults(ui, v, s));
        if ui.add_sized([ui.available_width(), ROW], egui::Button::new("Bảng gán biến PLC")).clicked() {
            self.dialog = Some(Dialog::Variables { group: true });
        }
    }

    fn pick_run(&mut self, ui: &mut Ui, v: &[View], s: &State) {
        let (color, text): (_, String) = match (s.machine.crash, s.status.error) {
            (Some(_), _) => (CRITICAL, "Máy bị va chạm. Hãy bấm Dọn máy.".into()),
            _ if s.machine.faults.estop => (CRITICAL, "Đang dừng khẩn cấp".into()),
            (None, ERR_CRASH) => (CRITICAL, "Đã dọn máy".into()),
            (_, e) if e != 0 => (CRITICAL, format!("Lỗi {e}: {}", error_text(e))),
            _ if s.source == Source::Manual => (Color32::GRAY, "Chạy tay từng bộ phận ở phần tín hiệu ra và trục servo".into()),
            _ if s.status.running => (GOOD, "Đang chạy".into()),
            _ if s.source == Source::Plc => (Color32::GRAY, "PLC đang dừng máy".into()),
            _ => (Color32::GRAY, "Đang dừng. Bấm Chạy để bắt đầu.".into()),
        };
        let mut bus = self.bus.lock();
        let Bus { slaves, pick: Some(station), .. } = &mut *bus else { return };
        let station = &mut station.device;
        let run = Run {
            source: s.source,
            crashed: s.machine.crash.is_some(),
            estop: s.machine.faults.estop,
            error: s.status.error,
            color,
            text,
            clear: "Lấy hết phôi và khay ra khỏi máy, khi xóa lỗi rồi mà máy vẫn báo lỗi lại",
        };
        let pressed = run_panel(ui, station, slaves, v, run);
        if pressed.estop {
            station.machine.faults.estop ^= true;
        }
        if pressed.clear {
            station.machine.clear();
        }
    }

    /// The taught points. Each can be taken from where the head stands.
    fn point_section(&mut self, ui: &mut Ui, s: &State) {
        let c = colors(ui);
        let r = self.work.pick.get_or_insert_default();
        let mm = |x, top: f64| egui::DragValue::new(x).range(0.0..=top).speed(0.5).max_decimals(1).suffix(" mm");
        let here = s.machine.axes.map(|a| (a * 10.0).round() / 10.0);
        let now = [here[0].clamp(0.0, STROKE[X]), here[1].clamp(0.0, STROKE[Y]), here[2].clamp(0.0, STROKE[Z])];
        // Only a head that is moved by hand stands where it was taught to.
        let teach = |ui: &mut Ui, name: &str, hint: &str| {
            let mut hit = false;
            ui.horizontal(|ui| {
                ui.label(RichText::new(name).font(semibold(13.0)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let b = egui::Button::new("Lấy vị trí hiện tại");
                    hit = ui.add_enabled(s.source == Source::Manual, b).on_hover_text(hint).on_disabled_hover_text("Chọn Tay rồi chạy đầu hút tới điểm cần dạy").clicked();
                });
            });
            hit
        };
        if teach(ui, "Điểm gắp", "Đầu hút đang chạm mặt trên của phôi") {
            r.pick = now;
        }
        let [x, y, z] = &mut r.pick;
        fields(ui, vec![("X".into(), mm(x, STROKE[X])), ("Y".into(), mm(y, STROKE[Y])), ("Z".into(), mm(z, STROKE[Z]))]);
        if teach(ui, "Ô khay đầu tiên", "Đầu hút đang giữ phôi trên đáy ô đầu tiên") {
            r.place = now;
        }
        let [x, y, z] = &mut r.place;
        fields(ui, vec![("X".into(), mm(x, STROKE[X])), ("Y".into(), mm(y, STROKE[Y])), ("Z".into(), mm(z, STROKE[Z]))]);
        if teach(ui, "Thùng phôi lỗi", "Phôi được thả từ độ cao an toàn") {
            r.reject = [now[0], now[1]];
        }
        let [x, y] = &mut r.reject;
        fields(ui, vec![("X".into(), mm(x, STROKE[X])), ("Y".into(), mm(y, STROKE[Y])), ("Z an toàn".into(), mm(&mut r.safe_z, SAFE_Z.1))]);
        ui.separator();
        let count = |x, top: u32| egui::DragValue::new(x).range(1..=top).speed(0.05);
        let pitch = |x| egui::DragValue::new(x).range(PART..=200.0).speed(0.5).max_decimals(1).suffix(" mm");
        let [px, py] = &mut r.pitch;
        fields(ui, vec![
            ("Số cột".into(), count(&mut r.columns, CELLS[0])),
            ("Số hàng".into(), count(&mut r.rows, CELLS[1])),
        ]);
        fields(ui, vec![
            ("Bước cột".into(), pitch(px)),
            ("Bước hàng".into(), pitch(py)),
        ]);
        ui.label(RichText::new("Số cột và số hàng mới có hiệu lực từ khay kế tiếp").small().color(c.ink2));
        debug_assert!(r.check().is_ok());
    }

    fn speed_section(&mut self, ui: &mut Ui) {
        let r = self.work.pick.get_or_insert_default();
        let entry = |x, (lo, hi): (f64, f64), speed: f64, digits: usize, unit: &'static str| egui::DragValue::new(x).range(lo..=hi).speed(speed).max_decimals(digits).suffix(unit);
        fields(ui, vec![
            ("Tốc độ X, Y".into(), entry(&mut r.xy_vel, VEL_XY, 5.0, 0, " mm/s")),
            ("Gia tốc X, Y".into(), entry(&mut r.xy_acc, ACC_XY, 20.0, 0, " mm/s²")),
        ]);
        fields(ui, vec![
            ("Tốc độ Z".into(), entry(&mut r.z_vel, VEL_Z, 5.0, 0, " mm/s")),
            ("Gia tốc Z".into(), entry(&mut r.z_acc, ACC_Z, 20.0, 0, " mm/s²")),
        ]);
        fields(ui, vec![
            ("Thời gian hút".into(), entry(&mut r.vacuum_time, (0.0, 5.0), 0.01, 2, " s")),
            ("Nhịp cấp phôi".into(), entry(&mut r.part_interval, (0.3, 60.0), 0.05, 1, " s")),
        ]);
        fields(ui, vec![
            ("Tốc độ băng cấp phôi".into(), entry(&mut r.belt_vel, (50.0, 600.0), 2.0, 0, " mm/s")),
            ("Tỉ lệ phôi lỗi".into(), entry(&mut r.bad_rate, (0.0, 100.0), 0.5, 0, " %")),
        ]);
    }

    fn pick_signals(&mut self, ui: &mut Ui, s: &State) {
        let panel = (["Tủ điều khiển", "AXISSIM-PNP"], &PANEL_IN[..], &PANEL_OUT[..]);
        let stations = std::iter::once(panel).chain(MODULES.iter().map(|m| ([m.place, m.name], m.inputs, m.outputs)));
        let stations = stations.map(|(title, i, o)| Signals {
            title,
            inputs: i.iter().map(|i| (i.name(), s.inputs.input(*i))).collect(),
            outputs: o.iter().map(|o| (o.name(), s.outputs.output(*o))).collect(),
        });
        let by_hand = s.source == Source::Manual;
        if let Some((k, n)) = signal_list(ui, stations.collect(), &s.links, by_hand, [sii::PICK_TX, sii::PICK_RX])
            && let Some(p) = &mut self.bus.lock().pick
        {
            let o = if k == 0 { PANEL_OUT[n] } else { MODULES[k - 1].outputs[n] };
            p.device.switch(o, !s.outputs.output(o));
        }
    }

    fn pick_faults(&mut self, ui: &mut Ui, v: &[View], s: &State) {
        let mut lock = self.bus.lock();
        let bus = &mut *lock;
        let end = bus.len();
        let Some(station) = &mut bus.pick else { return };
        let faults = &mut station.device.machine.faults;
        ui.horizontal_wrapped(|ui| {
            for (text, hint, on) in [
                ("Hết phôi", "Máng không cấp phôi nữa", &mut faults.no_parts),
                ("Hết khay", "Kho không cấp khay nữa", &mut faults.no_trays),
                ("Mất khí nén", "Mọi xi lanh đứng yên và mất chân không", &mut faults.no_air),
                ("Hở chân không", "Giác hút bị rách nên không giữ được phôi", &mut faults.leak),
                ("Hỏng mắt thần", "Mắt thần tại điểm gắp không thấy phôi", &mut faults.eye_dead),
            ] {
                if ui.add(egui::Button::new(text).selected(*on)).on_hover_text(hint).clicked() {
                    *on = !*on;
                }
            }
        });
        let i = self.work.selected;
        if let Some(a) = v.get(i) {
            ui.horizontal_wrapped(|ui| {
                if ui.button(format!("Lỗi drive trục {}", a.cfg.name)).clicked() {
                    bus.slaves[i].device.set_fault(drive::ERR_USER);
                }
                if ui.add(egui::Button::new(format!("Đứt cáp trước trục {}", a.cfg.name)).selected(!a.online)).clicked() {
                    bus.set_online(if a.online { i } else { end });
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            for (k, m) in MODULES.iter().enumerate() {
                let online = s.links[k + 1].0;
                if ui.add(egui::Button::new(format!("Đứt cáp trước {}", m.name)).selected(!online)).on_hover_text(m.place).clicked() {
                    bus.set_online(if online { v.len() + 1 + k } else { end });
                }
            }
        });
    }
}

impl Picture {
    /// Draws the machine anew if anything changed since the last frame.
    fn render(&mut self, ui: &Ui, rect: Rect, camera: &Camera, view: [f32; 3], shown: &Shown) {
        let m = &shown.machine;
        let [x, y, z] = m.axes;
        let key = Key {
            parts: m.parts.clone(),
            trays: m.trays.clone(),
            loose: [m.held, m.dropped],
            numbers: [x, y, z, m.stopper, m.clamp, m.travel[0], m.travel[1]],
            binned: m.binned.min(8),
            signals: [shown.inputs, shown.outputs],
            view: (view, self.focus, rect, ui.pixels_per_point(), shown.dark),
            modules: shown.modules,
        };
        if self.canvas.texture.is_some() && self.key.as_ref() == Some(&key) {
            return;
        }
        self.key = Some(key);
        self.canvas.draw(ui, rect, camera, shown.dark, |c| scene::build(c, shown));
    }
}

/// All signals, settings and reports with the variables of the sample project.
const VARIABLES: [(&str, &str); 47] = [
    ("Nút Chạy", "GVL_Pick.stVao.bStart"),
    ("Nút Dừng", "GVL_Pick.stVao.bStop"),
    ("Nút Xóa lỗi", "GVL_Pick.stVao.bReset"),
    ("Dừng khẩn cấp đã nhả", "GVL_Pick.stVao.bEstopOk"),
    ("Máy không va chạm", "GVL_Pick.stVao.bMachineOk"),
    ("Phôi tại điểm gắp", "GVL_Pick.stVao.bPartAtPick"),
    ("Phôi lỗi", "GVL_Pick.stVao.bPartBad"),
    ("Đã hút được phôi", "GVL_Pick.stVao.bVacuumOk"),
    ("Khay tại điểm đặt", "GVL_Pick.stVao.bTrayAtPlace"),
    ("Khay đang ra", "GVL_Pick.stVao.bTrayOut"),
    ("Chặn khay ở trên", "GVL_Pick.stVao.bStopperUp"),
    ("Chặn khay ở dưới", "GVL_Pick.stVao.bStopperDown"),
    ("Kẹp khay đã mở", "GVL_Pick.stVao.bClampOpen"),
    ("Kẹp khay đã kẹp", "GVL_Pick.stVao.bClampClosed"),
    ("Số cột", "GVL_Pick.stCongThuc.fColumns"),
    ("Số hàng", "GVL_Pick.stCongThuc.fRows"),
    ("Bước cột", "GVL_Pick.stCongThuc.fPitchX"),
    ("Bước hàng", "GVL_Pick.stCongThuc.fPitchY"),
    ("Điểm gắp X", "GVL_Pick.stCongThuc.fPickX"),
    ("Điểm gắp Y", "GVL_Pick.stCongThuc.fPickY"),
    ("Điểm gắp Z", "GVL_Pick.stCongThuc.fPickZ"),
    ("Ô khay đầu X", "GVL_Pick.stCongThuc.fPlaceX"),
    ("Ô khay đầu Y", "GVL_Pick.stCongThuc.fPlaceY"),
    ("Ô khay đầu Z", "GVL_Pick.stCongThuc.fPlaceZ"),
    ("Thùng phôi lỗi X", "GVL_Pick.stCongThuc.fRejectX"),
    ("Thùng phôi lỗi Y", "GVL_Pick.stCongThuc.fRejectY"),
    ("Z an toàn", "GVL_Pick.stCongThuc.fSafeZ"),
    ("Thời gian hút", "GVL_Pick.stCongThuc.fVacuumTime"),
    ("Tốc độ X, Y", "GVL_Pick.stCongThuc.fXyVel"),
    ("Gia tốc X, Y", "GVL_Pick.stCongThuc.fXyAcc"),
    ("Tốc độ Z", "GVL_Pick.stCongThuc.fZVel"),
    ("Gia tốc Z", "GVL_Pick.stCongThuc.fZAcc"),
    ("Băng cấp phôi", "GVL_Pick.stRa.bInfeedBelt"),
    ("Hút chân không", "GVL_Pick.stRa.bVacuum"),
    ("Băng khay", "GVL_Pick.stRa.bTrayBelt"),
    ("Hạ chặn khay", "GVL_Pick.stRa.bStopperDown"),
    ("Kẹp khay", "GVL_Pick.stRa.bClampClose"),
    ("Đèn xanh", "GVL_Pick.stRa.bLampGreen"),
    ("Đèn đỏ", "GVL_Pick.stRa.bLampRed"),
    ("PLC báo: đang chạy", "GVL_Pick.stTrangThai.nRunning"),
    ("PLC báo: mã lỗi", "GVL_Pick.stTrangThai.nErrorID"),
    ("Bước đầu gắp", "GVL_Pick.stTrangThai.nStepHead"),
    ("Bước trạm khay", "GVL_Pick.stTrangThai.nStepTray"),
    ("Số phôi trong khay", "GVL_Pick.stTrangThai.nPlaced"),
    ("Số phôi tốt", "GVL_Pick.stTrangThai.nGood"),
    ("Số phôi lỗi", "GVL_Pick.stTrangThai.nRejected"),
    ("Số khay xong", "GVL_Pick.stTrangThai.nTrays"),
];

/// The signals on the operator panel itself.
const PANEL_IN: [In; 5] = [In::Start, In::Stop, In::Reset, In::EstopOk, In::MachineOk];
const PANEL_OUT: [Out; 2] = [Out::LampGreen, Out::LampRed];

/// Where the outputs, and the reports of the PLC, begin in `VARIABLES`.
const FIRST_OUT: usize = INPUTS.len() + 18;
const FIRST_REPORT: usize = FIRST_OUT + OUTPUTS.len();

fn input_variable(i: In) -> (&'static str, &'static str) {
    VARIABLES[i as usize - 1]
}
fn output_variable(o: Out) -> (&'static str, &'static str) {
    VARIABLES[FIRST_OUT + o as usize - 1]
}

/// Heading, slave and rows of the table for the chosen slave.
pub fn variables(ui: &Ui, bus: &Bus) -> Option<(String, String, Vec<Row>)> {
    let device = &bus.pick.as_ref()?.device;
    let names = PANEL_IN.map(input_variable).into_iter().chain(VARIABLES[INPUTS.len()..FIRST_OUT].iter().copied());
    let names = names.chain(PANEL_OUT.map(output_variable)).chain(VARIABLES[FIRST_REPORT..].iter().copied());
    let modules = MODULES.iter().map(|m| {
        let names = [m.inputs.iter().map(|i| input_variable(*i)).collect(), m.outputs.iter().map(|o| output_variable(*o)).collect()];
        (m.name, m.place, names)
    });
    variable_rows(chosen(ui), bus, device, "AXISSIM-PNP", [sii::PICK_TX, sii::PICK_RX], names.collect(), modules.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_channel_has_its_variable() {
        for (i, name) in INPUTS {
            assert_eq!(input_variable(i), (name, format!("GVL_Pick.stVao.b{i:?}").as_str()));
            let places = MODULES.iter().filter(|m| m.inputs.contains(&i)).count() + PANEL_IN.contains(&i) as usize;
            assert_eq!(places, 1, "{i:?} is wired once");
        }
        for (o, name) in OUTPUTS {
            assert_eq!(output_variable(o), (name, format!("GVL_Pick.stRa.b{o:?}").as_str()));
            let places = MODULES.iter().filter(|m| m.outputs.contains(&o)).count() + PANEL_OUT.contains(&o) as usize;
            assert_eq!(places, 1, "{o:?} is wired once");
        }
        let used = |list: &[sii::PdoEntry]| list.iter().filter(|e| e.index != 0).count();
        assert_eq!(used(sii::PICK_TX), PANEL_IN.len() + 18);
        assert_eq!(used(sii::PICK_RX), PANEL_OUT.len() + VARIABLES.len() - FIRST_REPORT);
    }
}
