//! The palletizer: its picture in space, and its panel on the right.

pub(super) mod raster;
pub(super) mod scene;

use super::robot::Camera;
use super::*;
use crate::pallet::{
    Bits, Cylinders, Faults, HOIST_X, INPUTS, In, LAYER_MID_Y, MAGAZINE, MODULES, Machine, OUTPUTS, Out, Pallet, STATIONS, Source, Status, error_text, step_text,
};
use crate::path::Point;
use crate::station::{Plant, Station};
use raster::{Raster, Side};
use scene::{BOUNDS, Scene, Shown};
use std::collections::VecDeque;

/// Whether the operator panel and each I/O module are reachable, and their states.
pub fn links(bus: &Bus) -> Vec<(bool, u8)> {
    let first = bus.slaves.len();
    let states = bus.pallet.iter().map(|s| s.state).chain(bus.pick.iter().map(|s| s.state)).chain(bus.cell.iter().map(|s| s.state)).chain(bus.remotes.iter().map(|s| s.state));
    states.enumerate().map(|(k, state)| (bus.online > first + k, state)).collect()
}

/// Middle of the picture for the whole line from the side and straight on, and
/// for the tower.
const WHOLE: Point = [-950.0, -300.0, 1500.0];
const FRONT: Point = [(BOUNDS.0[0] + BOUNDS.1[0]) / 2.0, -300.0, 1500.0];
const TOWER: Point = [450.0, -900.0, 1800.0];
/// Y of the forklift where it waits, and where its forks hold a pallet.
const PARKED: f64 = 700.0;
const LOADED: f64 = LAYER_MID_Y + 540.0;

/// What the window remembers of the picture between two frames; nothing of it
/// goes into the settings.
struct Picture {
    canvas: Canvas,
    /// Everything that the last drawing depended on.
    key: Option<Key>,
    /// Point in the middle of the picture.
    focus: Point,
    names: bool,
    forklift: f64,
    carried: Option<Pallet>,
    /// The pallet at the end of the outfeed and the number taken, as last seen.
    last: (Option<Pallet>, u32),
    fed: Rate,
}

#[derive(PartialEq)]
struct Key {
    bags: Vec<crate::pallet::Bag>,
    pallets: Vec<Pallet>,
    magazine: u32,
    cylinders: Cylinders,
    travel: [f64; 7],
    axes: [f64; 3],
    signals: [Bits; 2],
    view: ([f32; 3], Point, Rect, f32, bool),
    forklift: Option<f64>,
    height: f64,
    modules: [(bool, bool); 3],
}

type Shared = Arc<Mutex<Picture>>;

impl Picture {
    fn new(zoom: f32) -> Picture {
        Picture {
            canvas: Canvas::new(),
            key: None,
            focus: if zoom > 1.8 { TOWER } else { WHOLE },
            names: false,
            forklift: PARKED,
            carried: None,
            last: (None, 0),
            fed: Rate::default(),
        }
    }

    /// Moves the forklift. The machine only knows that the pallet is gone.
    fn drive(&mut self, m: &Machine, on: bool, dt: f64) {
        let waiting = m.pallets.iter().filter(|p| p.x > 4600.0).max_by(|a, b| a.x.total_cmp(&b.x));
        let (pallet, taken) = std::mem::replace(&mut self.last, (waiting.cloned(), m.taken));
        if !on {
            (self.forklift, self.carried) = (PARKED, None);
            return;
        }
        if m.taken > taken && pallet.is_some() {
            (self.forklift, self.carried) = (LOADED, pallet);
        }
        let goal = if self.carried.is_some() { PARKED + 2200.0 } else if waiting.is_some() { LOADED } else { PARKED };
        let way = goal - self.forklift;
        self.forklift += way.clamp(-1400.0 * dt, 1400.0 * dt);
        if way == 0.0 && self.carried.is_some() {
            self.carried = None;
        }
    }
}

/// How many of something had come at some times, to count them per minute.
#[derive(Default)]
pub struct Rate(VecDeque<(f64, u32)>);

impl Rate {
    /// Per minute over the last minute, once there is enough to count.
    pub fn count(&mut self, t: f64, now: u32) -> Option<f64> {
        let list = &mut self.0;
        if list.back().is_none_or(|l| l.1 != now) {
            if list.back().is_some_and(|l| l.1 > now) {
                list.clear();
            }
            list.push_back((t, now));
        }
        while list.front().is_some_and(|f| f.0 < t - 60.0) {
            list.pop_front();
        }
        let (first, last) = (list.front()?, list.back()?);
        // A standing machine shows how the number falls, not its last speed.
        let end = if t - last.0 > 10.0 { t } else { last.0 };
        (last.1 > first.1 + 1).then(|| (last.1 - first.1) as f64 / (end - first.0).max(1.0) * 60.0)
    }
}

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
    pub fn pallet(&mut self, ui: &mut Ui, v: &[View], _master: bool) {
        let state = {
            let bus = self.bus.lock();
            let Some(s) = &bus.pallet else { return };
            let d = &s.device;
            State { machine: d.machine.clone(), source: d.source(), inputs: d.inputs(), outputs: d.outputs(), status: d.status(), links: links(&bus) }
        };
        egui::Panel::right("details").resizable(false).exact_size(370.0).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.pallet_details(ui, v, &state));
        });
        egui::CentralPanel::default().show(ui, |ui| self.pallet_view(ui, &state));
    }

    fn pallet_view(&mut self, ui: &mut Ui, s: &State) {
        let c = colors(ui);
        let recipe = self.work.pallet.get_or_insert_default();
        let zoom = recipe.camera[2];
        let shared: Shared = ui.data_mut(|d| d.get_temp_mut_or_insert_with(egui::Id::unique("palletizer"), || Arc::new(Mutex::new(Picture::new(zoom)))).clone());
        let picture = &mut *shared.lock();

        let wide = ui.available_width() > 700.0;
        let strip = if wide { 104.0 } else { 160.0 };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            for (text, view, focus) in [
                ("Toàn cảnh", crate::pallet::PALLET_CAMERA, WHOLE),
                ("Cụm xếp", [-62.0, 24.0, 2.9], TOWER),
                ("Trên", [-90.0, 90.0, 1.0], FRONT),
                ("Trước", [-90.0, 0.0, 1.0], FRONT),
                ("Cạnh", [0.0, 0.0, 1.9], [0.0, -230.0, 1800.0]),
            ] {
                if ui.button(text).on_hover_text("Kéo chuột trái để xoay, chuột phải để dời hình, lăn chuột để phóng to").clicked() {
                    (recipe.camera, picture.focus) = (view, focus);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.checkbox(&mut picture.names, "Tên bộ phận");
            });
        });

        let height = (ui.available_height() - strip).max(200.0);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        let fit = |zoom: f32| (rect.width() as f64 / 14000.0).min(rect.height() as f64 / 7000.0) * zoom as f64;
        move_view(ui, &response, &mut recipe.camera, &mut picture.focus, BOUNDS, fit);
        let [yaw, pitch, zoom] = recipe.camera;
        let camera = Camera::look([yaw, pitch], rect, picture.focus, fit(zoom));

        let (t, dt) = ui.input(|i| (i.time, i.stable_dt.min(0.1) as f64));
        picture.drive(&s.machine, recipe.forklift, dt);
        let forklift = recipe.forklift.then_some(picture.forklift);
        let shown = Shown {
            machine: s.machine.clone(),
            inputs: s.inputs,
            outputs: s.outputs,
            bag_height: recipe.bag_height,
            forklift,
            carried: picture.carried.clone(),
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
        if let Some(crash) = s.machine.crash {
            if crash_bar(ui, rect, crash.text(), "Lấy hết bao và pallet ra khỏi máy", wide)
                && let Some(p) = &mut self.bus.lock().pallet
            {
                p.device.machine.clear();
            }
        }
        ui.add_space(2.0);
        let rate = picture.fed.count(t, s.machine.fed);
        status_strip(ui, s, recipe.layers, rate, wide);
    }

    fn pallet_details(&mut self, ui: &mut Ui, v: &[View], s: &State) {
        self.run_section(ui, v, s);
        self.recipe_section(ui, s);
        section(ui, "Trục servo", true, |ui| self.axis_section(ui, v, s.source));
        section(ui, "Tín hiệu I/O", false, |ui| self.signal_section(ui, s));
        section(ui, "Giả lập sự cố", false, |ui| self.fault_section(ui, v, s));
        if ui.add_sized([ui.available_width(), ROW], egui::Button::new("Bảng gán biến PLC")).clicked() {
            self.dialog = Some(Dialog::Variables { group: true });
        }
    }

    fn run_section(&mut self, ui: &mut Ui, v: &[View], s: &State) {
        let (color, text): (_, String) = match (s.machine.crash, s.status.error) {
            (Some(_), _) => (CRITICAL, "Máy bị va chạm. Hãy bấm Dọn máy.".into()),
            _ if s.machine.faults.estop => (CRITICAL, "Đang dừng khẩn cấp".into()),
            (None, crate::pallet::ERR_CRASH) => (CRITICAL, "Đã dọn máy".into()),
            (_, e) if e != 0 => (CRITICAL, format!("Lỗi {e}: {}", error_text(e))),
            _ if s.source == Source::Manual => (Color32::GRAY, "Chạy tay từng bộ phận ở phần tín hiệu ra và trục servo".into()),
            _ if s.status.running => (GOOD, "Đang chạy".into()),
            _ if s.source == Source::Plc => (Color32::GRAY, "PLC đang dừng máy".into()),
            _ => (Color32::GRAY, "Đang dừng. Bấm Chạy để bắt đầu.".into()),
        };
        let mut bus = self.bus.lock();
        let Bus { slaves, pallet: Some(station), .. } = &mut *bus else { return };
        let station = &mut station.device;
        let run = Run {
            source: s.source,
            crashed: s.machine.crash.is_some(),
            estop: s.machine.faults.estop,
            error: s.status.error,
            color,
            text,
            clear: "Lấy hết bao và pallet ra khỏi máy, khi xóa lỗi rồi mà máy vẫn báo lỗi lại",
        };
        let pressed = run_panel(ui, station, slaves, v, run);
        if pressed.estop {
            station.machine.faults.estop ^= true;
        }
        if pressed.clear {
            station.machine.clear();
        }
    }

    fn recipe_section(&mut self, ui: &mut Ui, s: &State) {
        let r = self.work.pallet.get_or_insert_default();
        let stacked = s.machine.pallets.iter().any(|p| (p.x - HOIST_X).abs() < 100.0 && !p.bags.is_empty());
        let locked = s.status.running && (stacked || s.status.layers > 0);
        section(ui, "Công thức", true, |ui| {
            let entry = |x, lo: f64, hi: f64, speed: f64, digits: usize, unit: &'static str| egui::DragValue::new(x).range(lo..=hi).speed(speed).max_decimals(digits).suffix(unit);
            let list = ui.add_enabled_ui(!locked, |ui| {
                fields(ui, vec![
                    ("Số lớp".into(), egui::DragValue::new(&mut r.layers).range(1..=10).speed(0.05)),
                    ("Chiều cao bao".into(), entry(&mut r.bag_height, 60.0, 170.0, 0.5, 0, " mm")),
                ]);
            });
            if locked {
                list.response.on_hover_text("Dừng máy trước khi đổi số lớp và chiều cao bao");
            }
            fields(ui, vec![
                ("Nhịp cấp bao".into(), entry(&mut r.bag_interval, 0.5, 60.0, 0.05, 1, " s")),
                ("Tốc độ băng tải".into(), entry(&mut r.belt_vel, 50.0, 1000.0, 2.0, 0, " mm/s")),
            ]);
            for (name, vel, acc, top, unit, per) in [
                ("xoay", &mut r.turn_vel, &mut r.turn_acc, ((5.0, 360.0), (10.0, 2500.0)), " °/s", " °/s²"),
                ("đẩy", &mut r.push_vel, &mut r.push_acc, ((10.0, 2000.0), (10.0, 8000.0)), " mm/s", " mm/s²"),
                ("nâng", &mut r.hoist_vel, &mut r.hoist_acc, ((5.0, 800.0), (10.0, 1800.0)), " mm/s", " mm/s²"),
            ] {
                let ((a, b), (c, d)) = top;
                fields(ui, vec![
                    (format!("Tốc độ {name}"), entry(vel, a, b, 2.0, 0, unit)),
                    (format!("Gia tốc {name}"), entry(acc, c, d, 10.0, 0, per)),
                ]);
            }
        });
        debug_assert!(r.check().is_ok());
    }

    pub(super) fn axis_section(&mut self, ui: &mut Ui, v: &[View], source: Source) {
        let c = colors(ui);
        for (i, a) in v.iter().enumerate() {
            if axis_row(ui, a, i == self.work.selected).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.work.selected = i;
            }
        }
        let i = self.work.selected;
        let Some(a) = v.get(i) else { return };
        let plc = a.al == esc::AL_OP && !a.manual;
        if source == Source::Auto {
            ui.label(RichText::new("Chương trình tự cấp nguồn và chạy cả ba trục. Chọn Tay để tự chạy từng trục.").small().color(c.ink2));
            return;
        }
        if plc && !a.panel {
            ui.label(RichText::new("PLC đang điều khiển trục này.").small().color(c.ink2));
            return;
        }
        let on = a.power == Power::Enabled;
        let (deg, acc_unit) = if a.cfg.rotary { ("°", " °/s²") } else { (" mm", " mm/s²") };
        let vel_unit = if a.cfg.rotary { " °/s" } else { " mm/s" };
        let mut result = Ok(());
        let mut bus = self.bus.lock();
        let power = !v.iter().all(|a| a.power == Power::Enabled);
        let w = share(ui, 3);
        ui.horizontal(|ui| {
            if plc {
                let d = &mut bus.slaves[i].device;
                let b = egui::Button::new(if a.pressed_power { "Tắt nguồn" } else { "Cấp nguồn" }).selected(a.pressed_power);
                if ui.add_sized([w, ROW], b).clicked() {
                    d.hold_button(Button::Power, !a.pressed_power);
                }
            } else {
                let b = if power { egui::Button::new(RichText::new("Cấp nguồn").color(ON_PRIMARY)).fill(PRIMARY) } else { egui::Button::new("Tắt nguồn") };
                if ui.add_sized([w, ROW], b).on_hover_text("Cho cả ba trục").clicked() {
                    for (slave, a) in bus.slaves.iter_mut().zip(v).filter(|(_, a)| a.manual || a.al != esc::AL_OP) {
                        slave.device.set_manual(true);
                        if a.power != Power::Fault {
                            slave.device.manual_power(power);
                        }
                    }
                }
            }
            let d = &mut bus.slaves[i].device;
            let stop = egui::Button::new(RichText::new("Dừng").color(Color32::WHITE)).fill(CRITICAL).min_size(vec2(w, ROW));
            if ui.add_enabled(on, stop).clicked() {
                if plc { d.click_button(Button::Stop) } else { d.manual_stop() }
            }
            if ui.add_enabled(plc || a.power == Power::Fault, egui::Button::new("Xóa lỗi").min_size(vec2(w, ROW))).clicked() {
                if plc { d.click_button(Button::Reset) } else { d.reset_fault() }
            }
        });
        let d = &mut bus.slaves[i].device;
        let e = &mut self.work.entries[i];
        fields(ui, vec![
            ("Tốc độ".into(), egui::DragValue::new(&mut e.vel).range(0.1..=a.cfg.max_velocity_mm_s).speed(1.0).max_decimals(1).suffix(vel_unit)),
            ("Gia tốc".into(), egui::DragValue::new(&mut e.acc).range(1.0..=a.cfg.max_acceleration_mm_s2).speed(10.0).max_decimals(0).suffix(acc_unit)),
        ]);
        ui.add_enabled_ui(on, |ui| {
            let w = share(ui, 2);
            ui.horizontal(|ui| {
                let mut held = None;
                for (forward, text) in [(false, "−  Giữ để lùi"), (true, "+  Giữ để tiến")] {
                    let r = ui.add_sized([w, ROW], egui::Button::new(text).sense(Sense::click_and_drag()));
                    if r.is_pointer_button_down_on() && ui.input(|n| n.focused) {
                        held = Some(forward);
                    }
                }
                match (held, self.jogging) {
                    (Some(forward), None) => {
                        if plc {
                            d.hold_button(if forward { Button::JogPos } else { Button::JogNeg }, true);
                        } else {
                            result = d.manual_jog(forward, e.vel, e.acc);
                        }
                        self.jogging = Some(i);
                    }
                    (None, Some(_)) => {
                        end_jog(d);
                        self.jogging = None;
                    }
                    _ => {}
                }
            });
            ui.horizontal(|ui| {
                let ends = -a.offset..=a.cfg.stroke_mm - a.offset;
                ui.add_sized([w, ROW], egui::DragValue::new(&mut e.target).range(ends).speed(1.0).max_decimals(2).suffix(deg));
                if ui.add_sized([w, ROW], egui::Button::new("Chạy tới vị trí")).clicked() {
                    if plc { d.click_button(Button::Move) } else { result = d.manual_move(e.target, e.vel, e.acc) }
                }
            });
        });
        if !on && !plc {
            ui.label(RichText::new("Cần cấp nguồn trước khi chạy trục").small().color(c.ink2));
        }
        drop(bus);
        if let Err(e) = result {
            self.say(e);
        }
    }

    fn signal_section(&mut self, ui: &mut Ui, s: &State) {
        let panel = (["Tủ điều khiển", "AXISSIM-PAL"], &PANEL_IN[..], &PANEL_OUT[..]);
        let stations = std::iter::once(panel).chain(MODULES.iter().map(|m| ([m.place, m.name], m.inputs, m.outputs)));
        let stations = stations.map(|(title, i, o)| Signals {
            title,
            inputs: i.iter().map(|i| (i.name(), s.inputs.input(*i))).collect(),
            outputs: o.iter().map(|o| (o.name(), s.outputs.output(*o))).collect(),
        });
        let by_hand = s.source == Source::Manual;
        if let Some((k, n)) = signal_list(ui, stations.collect(), &s.links, by_hand, [sii::PALLET_TX, sii::PALLET_RX])
            && let Some(p) = &mut self.bus.lock().pallet
        {
            let o = if k == 0 { PANEL_OUT[n] } else { MODULES[k - 1].outputs[n] };
            p.device.switch(o, !s.outputs.output(o));
        }
    }

    fn fault_section(&mut self, ui: &mut Ui, v: &[View], s: &State) {
        let i = self.work.selected;
        let forklift = &mut self.work.pallet.get_or_insert_default().forklift;
        let mut lock = self.bus.lock();
        let bus = &mut *lock;
        let end = bus.len();
        let Some(station) = &mut bus.pallet else { return };
        let machine = &mut station.device.machine;
        ui.horizontal_wrapped(|ui| {
            let now = s.machine.faults;
            let mut toggle = |text: &str, hint: &str, on: bool, field: fn(&mut Faults) -> &mut bool| {
                if ui.add(egui::Button::new(text).selected(on)).on_hover_text(hint).clicked() {
                    *field(&mut machine.faults) = !on;
                }
            };
            toggle("Hết bao", "Máy đóng bao không cấp bao nữa", now.no_bags, |f| &mut f.no_bags);
            toggle("Kẹt bao", "Bao đứng yên tại kẹp xoay dù băng vẫn chạy", now.bag_jam, |f| &mut f.bag_jam);
            toggle("Mất khí nén", "Mọi xi lanh đứng yên", now.no_air, |f| &mut f.no_air);
            toggle("Hỏng mắt thần", "Mắt thần tại kẹp xoay không thấy bao", now.eye_dead, |f| &mut f.eye_dead);
        });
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
        ui.separator();
        let Some(station) = &mut bus.pallet else { return };
        let machine = &mut station.device.machine;
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(s.machine.magazine < MAGAZINE, egui::Button::new("Nạp đầy kho pallet")).clicked() {
                machine.magazine = MAGAZINE;
            }
            if ui.button("Lấy pallet ra").on_hover_text("Lấy pallet đầy ở cuối băng ra").clicked() {
                machine.take_pallet();
            }
        });
        ui.checkbox(forklift, "Xe nâng tự lấy pallet đầy");
    }
}

impl Picture {
    /// Draws the machine anew if anything changed since the last frame.
    fn render(&mut self, ui: &Ui, rect: Rect, camera: &Camera, view: [f32; 3], shown: &Shown) {
        let points = ui.pixels_per_point();
        let m = &shown.machine;
        let key = Key {
            bags: m.bags.clone(),
            pallets: m.pallets.clone(),
            magazine: m.magazine,
            cylinders: m.cylinders,
            travel: m.travel,
            axes: m.axes,
            signals: [shown.inputs, shown.outputs],
            view: (view, self.focus, rect, points, shown.dark),
            forklift: shown.forklift,
            height: shown.bag_height,
            modules: shown.modules,
        };
        if self.canvas.texture.is_some() && self.key.as_ref() == Some(&key) {
            return;
        }
        self.key = Some(key);
        self.canvas.draw(ui, rect, camera, shown.dark, |scene| scene.build(shown));
    }
}

/// Picture of a machine that is only drawn anew when something changed.
pub struct Canvas {
    raster: Raster,
    sides: Vec<Side>,
    pub texture: Option<egui::TextureHandle>,
    /// Time that one drawing takes, in ms, the number of drawings that it was
    /// taken from, and whether edges are smoothed.
    cost: f32,
    drawn: u32,
    smooth: bool,
    /// What the last picture was made of.
    print: u64,
}

impl Canvas {
    pub fn new() -> Canvas {
        Canvas { raster: Raster::new(), sides: Vec::new(), texture: None, cost: 0.0, drawn: 0, smooth: true, print: 0 }
    }

    pub fn draw(&mut self, ui: &Ui, rect: Rect, camera: &Camera, dark: bool, build: impl FnOnce(&mut Scene)) {
        let points = ui.pixels_per_point();
        let began = Instant::now();
        // Very large windows are drawn coarser, and a slow computer gives up
        // the smooth edges first.
        let pixels = rect.area() * points * points;
        let coarse = (2.2e6 / pixels).sqrt().min(1.0);
        let fine = if self.smooth && pixels < 1.6e6 { 2 } else { 1 };
        let size = [rect.width(), rect.height()].map(|x| ((x * points * coarse).round() as usize).max(1));
        let mut scene = Scene::new(camera, [rect.left(), rect.top()], points * coarse * fine as f32, std::mem::take(&mut self.sides));
        build(&mut scene);
        self.sides = scene.sides;
        let print = raster::print_of(&self.sides, [size[0], size[1], fine, dark as usize]);
        if std::mem::replace(&mut self.print, print) == print && self.texture.is_some() {
            return;
        }
        let image = self.raster.draw(&self.sides, size, fine, scene::ground(dark));
        match &mut self.texture {
            Some(t) => t.set(image, egui::TextureOptions::LINEAR),
            None => self.texture = Some(ui.ctx().load_texture("machine", image, egui::TextureOptions::LINEAR)),
        }
        let took = began.elapsed().as_secs_f32() * 1000.0;
        self.drawn += 1;
        self.cost += (took - self.cost) / self.drawn.min(60) as f32;
        if self.cost > 14.0 && self.drawn > 120 && self.smooth {
            (self.smooth, self.drawn) = (false, 0);
        }
    }
}

/// Turns with the left button, shifts with the right one, zooms at the pointer.
pub fn move_view(ui: &Ui, response: &egui::Response, camera: &mut [f32; 3], focus: &mut Point, bounds: (Point, Point), fit: impl Fn(f32) -> f64) {
    let shift = |focus: &mut Point, camera: &[f32; 3], d: egui::Vec2, by: f64| {
        let c = Camera::look([camera[0], camera[1]], response.rect, *focus, 1.0);
        for i in 0..3 {
            let to = focus[i] + (c.right[i] * d.x as f64 - c.up[i] * d.y as f64) * by;
            focus[i] = to.clamp(bounds.0[i] - 500.0, bounds.1[i] + 500.0);
        }
    };
    let d = response.drag_delta();
    if response.dragged_by(egui::PointerButton::Primary) {
        camera[0] = (camera[0] - d.x * 0.4).rem_euclid(360.0);
        camera[1] = (camera[1] + d.y * 0.4).clamp(0.0, 90.0);
    } else if response.dragged() {
        shift(focus, camera, -d, 1.0 / fit(camera[2]));
    }
    if let Some(at) = response.hover_pos() {
        let wheel = ui.input(|i| i.smooth_scroll_delta().y);
        let old = camera[2];
        camera[2] = (old * (wheel * 0.002).exp()).clamp(0.6, 14.0);
        if camera[2] != old {
            shift(focus, camera, at - response.rect.center(), 1.0 / fit(old) - 1.0 / fit(camera[2]));
        }
    }
}

/// Names beside the parts, moved apart until none covers another.
pub fn part_names(p: &egui::Painter, rect: Rect, camera: &Camera, names: Vec<(Point, &'static str)>, c: &Colors) {
    let mut list: Vec<_> = names.into_iter().map(|(at, text)| (camera.at(at), text)).filter(|(at, _)| rect.shrink(4.0).contains(*at)).collect();
    list.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
    let mut placed: Vec<Rect> = Vec::new();
    for (at, text) in list {
        let text = p.layout_no_wrap(text.into(), semibold(12.0), c.ink);
        let size = text.size() + vec2(10.0, 4.0);
        // Upper parts are named above, lower ones below.
        let ways: [f32; 2] = if at.y < rect.top() + rect.height() * 0.55 { [-1.0, 1.0] } else { [1.0, -1.0] };
        let spots = (1..14).flat_map(|k| ways.map(|w| w * (14.0 + k as f32 * 12.0))).flat_map(|dy| [0.0, 30.0, -30.0].map(|dx| at + vec2(dx, dy)));
        let mut boxes = spots.map(|m| {
            let room = rect.shrink(4.0);
            let x = m.x.clamp(room.left() + size.x / 2.0, (room.right() - size.x / 2.0).max(room.left() + size.x / 2.0));
            Rect::from_center_size(pos2(x, m.y), size)
        });
        let Some(r) = boxes.find(|r| rect.shrink(3.0).contains_rect(*r) && !placed.iter().any(|q| q.expand(3.0).intersects(*r))) else { continue };
        p.line_segment([at, r.center()], Stroke::new(1.0, c.ink));
        p.circle_filled(at, 2.5, c.ink);
        p.rect(r, 2.0, c.surface, Stroke::new(1.0, c.rail), egui::StrokeKind::Inside);
        p.galley(r.min + vec2(5.0, 2.0), text, c.ink);
        placed.push(r);
    }
}

/// Counters, and the step of each station.
fn status_strip(ui: &mut Ui, s: &State, layers: u32, rate: Option<f64>, wide: bool) {
    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
    let t = &s.status;
    let counters = [
        ("Bao trong hàng", t.bags.to_string()),
        ("Lớp", format!("{}/{layers}", t.layers)),
        ("Pallet xong", t.pallets.to_string()),
        ("Bao/phút", rate.map_or("0".into(), |r| format!("{r:.1}"))),
    ];
    counter_line(ui, &counters);
    let by_hand = s.source == Source::Manual;
    let steps: Vec<_> = (0..4).map(|k| (STATIONS[k], t.step[k] != 0, step_text(k, t.step[k]))).collect();
    station_boxes(ui, &steps, t.running, by_hand, if wide { 4 } else { 2 });
}

/// Names with their numbers in one line.
pub fn counter_line(ui: &mut Ui, counters: &[(&str, String)]) {
    let c = colors(ui);
    let w = share(ui, counters.len());
    ui.horizontal(|ui| {
        for (name, value) in counters {
            let (r, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
            let p = ui.painter_at(r);
            let n = p.text(r.left_center() + vec2(2.0, 0.0), Align2::LEFT_CENTER, name, FontId::proportional(12.0), c.ink2);
            p.text(pos2(n.right() + 7.0, r.center().y), Align2::LEFT_CENTER, value, semibold(17.0), c.ink);
        }
    });
}

/// A box for each station with its name, whether it is at work, and its step.
pub fn station_boxes(ui: &mut Ui, steps: &[(&str, bool, &str)], running: bool, by_hand: bool, columns: usize) {
    let c = colors(ui);
    let w = share(ui, columns);
    for row in steps.chunks(columns) {
        ui.horizontal(|ui| {
            for (name, active, text) in row {
                let (r, _) = ui.allocate_exact_size(vec2(w, 56.0), Sense::hover());
                let p = ui.painter_at(r);
                p.rect(r, 2.0, c.surface, Stroke::new(1.0, c.rail), egui::StrokeKind::Inside);
                let inner = r.shrink2(vec2(9.0, 4.0));
                let busy = running && !by_hand;
                p.text(inner.left_top(), Align2::LEFT_TOP, name, FontId::proportional(12.0), c.ink2);
                p.circle_filled(pos2(inner.right() - 4.0, inner.top() + 8.0), 3.5, if busy && *active { GOOD } else { c.rail });
                let text = if by_hand { "Đang chạy tay" } else { text };
                let galley = p.layout(text.into(), FontId::proportional(13.0), if busy { c.ink } else { c.ink2 }, inner.width());
                p.galley(inner.left_top() + vec2(0.0, 16.0), galley, c.ink);
            }
        });
    }
}

/// Red bar over the picture after a crash; true when the machine shall be cleared.
pub fn crash_bar(ui: &mut Ui, rect: Rect, text: &str, hint: &str, wide: bool) -> bool {
    let bar = Rect::from_min_size(rect.min, vec2(rect.width(), 44.0));
    ui.painter().with_clip_rect(rect).rect_filled(bar, 0.0, CRITICAL);
    let mut clear = false;
    ui.new_child(egui::UiBuilder::new().max_rect(bar.shrink2(vec2(12.0, 6.0)))).with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        clear = ui.button("Dọn máy").on_hover_text(hint).clicked();
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let size = if wide { 15.0 } else { 13.0 };
            ui.add(egui::Label::new(RichText::new(text).font(semibold(size)).color(Color32::WHITE)).wrap());
        });
    });
    clear
}

/// What the upper part of the panel shows of a machine.
pub struct Run {
    pub source: Source,
    pub crashed: bool,
    pub estop: bool,
    pub error: u16,
    pub color: Color32,
    pub text: String,
    /// Explains the button that clears the machine.
    pub clear: &'static str,
}

#[derive(Default)]
pub struct Pressed {
    pub estop: bool,
    pub clear: bool,
}

/// Who runs the machine, and its buttons. The caller acts on what was pressed.
pub fn run_panel<P: Plant>(ui: &mut Ui, station: &mut Station<P>, slaves: &mut [esc::Slave<drive::Drive>], v: &[View], s: Run) -> Pressed {
    let c = colors(ui);
    let mut pressed = Pressed::default();
    group(ui, |ui| {
        ui.label(RichText::new("Điều khiển").font(semibold(14.0)));
        if s.source == Source::Plc {
            ui.label("PLC đang điều khiển máy. Các nút dưới đây là tín hiệu vào của PLC.");
        } else {
            let mut auto = s.source == Source::Auto;
            segments(ui, &mut auto, &[(true, "Tự chạy"), (false, "Tay")]);
            if auto != (s.source == Source::Auto) {
                station.set_auto(auto);
                // Axes that no PLC drives are ready for the panel at once.
                for (d, _) in slaves.iter_mut().zip(v).filter(|(_, a)| !auto && a.al != esc::AL_OP) {
                    d.device.manual_stop();
                    d.device.set_manual(true);
                }
            }
        }
        ui.horizontal(|ui| {
            dot(ui, s.color);
            ui.add(egui::Label::new(s.text).wrap());
        });
        ui.add_enabled_ui(s.source != Source::Manual, |ui| {
            let w = share(ui, 3);
            ui.horizontal(|ui| {
                let start = egui::Button::new(RichText::new("Chạy").color(ON_PRIMARY)).fill(PRIMARY);
                let stop = egui::Button::new(RichText::new("Dừng").color(Color32::WHITE)).fill(CRITICAL);
                for (b, i) in [(start, In::Start), (stop, In::Stop), (egui::Button::new("Xóa lỗi"), In::Reset)] {
                    if ui.add_sized([w, 32.0], b).clicked() {
                        station.click(i);
                    }
                }
            });
        });
        let on = s.estop;
        let text = if on { "Nhả dừng khẩn cấp" } else { "Dừng khẩn cấp" };
        let red = if ui.visuals().dark_mode { Color32::from_rgb(0xFF, 0x74, 0x70) } else { CRITICAL };
        let mut b = egui::Button::new(RichText::new(text).font(semibold(14.0)).color(if on { Color32::WHITE } else { red })).stroke(Stroke::new(1.5, CRITICAL));
        if on {
            b = b.fill(CRITICAL);
        }
        pressed.estop = ui.add_sized([ui.available_width(), 32.0], b).clicked();
        if s.source == Source::Auto && s.error != 0 && !s.crashed && !on {
            ui.label(RichText::new("Bấm Xóa lỗi rồi bấm Chạy").small().color(c.ink2));
        }
        // What got lost behind the program's back can only be taken out.
        if !matches!(s.error, 0 | crate::pallet::ERR_CRASH) && !s.crashed && !on {
            let b = egui::Button::new("Dọn máy");
            pressed.clear = ui.add_sized([ui.available_width(), ROW], b).on_hover_text(s.clear).clicked();
        }
    });
    pressed
}

/// The channels of one slave with their states.
pub struct Signals {
    /// Place and name of the slave.
    pub title: [&'static str; 2],
    pub inputs: Vec<(&'static str, bool)>,
    pub outputs: Vec<(&'static str, bool)>,
}

/// Lists the operator panel, whose channels `names` tells, and the modules. Returns
/// the slave and the number of an output that was switched.
pub fn signal_list(ui: &mut Ui, stations: Vec<Signals>, links: &[(bool, u8)], by_hand: bool, names: [&[sii::PdoEntry]; 2]) -> Option<(usize, usize)> {
    let c = colors(ui);
    let mut switched = None;
    ui.spacing_mut().item_spacing.y = 1.0;
    let hint = if by_hand { "Bấm tín hiệu ra (DO) để bật tắt" } else { "Chọn Tay để tự bật tắt tín hiệu ra (DO)" };
    ui.label(RichText::new(hint).small().color(c.ink2));
    for (k, (s, (online, al))) in stations.into_iter().zip(links).enumerate() {
        let [place, slave] = s.title;
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            dot(ui, if !online { CRITICAL } else if *al == esc::AL_OP { GOOD } else { Color32::GRAY });
            ui.label(RichText::new(place).font(semibold(13.0)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let state = if *online { al_text(*al) } else { "mất cáp" };
                ui.label(RichText::new(format!("{slave}, {state}")).small().color(c.ink2));
            });
        });
        let channel = |list: usize, n: usize| if k == 0 { names[list][n].name.to_string() } else { format!("{} {}", ["DI", "DO"][list], n + 1) };
        for (n, (name, on)) in s.inputs.into_iter().enumerate() {
            signal(ui, on, name, &channel(0, n), false);
        }
        for (n, (name, on)) in s.outputs.into_iter().enumerate() {
            if signal(ui, on, name, &channel(1, n), by_hand) {
                switched = Some((k, n));
            }
        }
    }
    switched
}

/// A framed part of the panel that folds up.
pub fn section(ui: &mut Ui, title: &str, open: bool, add: impl FnOnce(&mut Ui)) {
    group(ui, |ui| {
        egui::CollapsingHeader::new(RichText::new(title).font(semibold(14.0))).default_open(open).show_unindented(ui, add);
    });
}

/// One axis in two lines: name and state, position and speed.
fn axis_row(ui: &mut Ui, v: &View, selected: bool) -> egui::Response {
    let c = colors(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::click());
    let p = ui.painter_at(rect);
    let border = if selected { Stroke::new(1.5, c.actual) } else { Stroke::new(1.0, c.rail) };
    p.rect(rect, 2.0, ui.visuals().panel_fill, border, egui::StrokeKind::Inside);
    let r = rect.shrink2(vec2(10.0, 6.0));
    let name = p.text(r.left_top(), Align2::LEFT_TOP, &v.cfg.name, semibold(14.0), c.ink);
    let (color, state) = if v.online { state_text(v) } else { (CRITICAL, "Mất cáp".into()) };
    p.circle_filled(pos2(name.right() + 12.0, name.center().y), 4.0, color);
    p.text(pos2(name.right() + 21.0, name.center().y), Align2::LEFT_CENTER, state, FontId::proportional(12.0), c.ink);
    let (unit, speed) = if v.cfg.rotary { ("°", "°/s") } else { ("mm", "mm/s") };
    let tidy = |x: f64, digits: usize| {
        let text = format!("{x:.digits$}");
        if text.trim_start_matches(['-', '0', '.']).is_empty() { text.trim_start_matches('-').to_string() } else { text }
    };
    for (x, value, unit) in [(0.0, tidy(v.machine - v.offset, 1), unit), (0.36, tidy(v.vel, 0), speed)] {
        let t = p.text(pos2(r.left() + r.width() * x, r.bottom() + 2.0), Align2::LEFT_BOTTOM, value, semibold(14.0), c.ink);
        p.text(pos2(t.right() + 4.0, r.bottom() + 1.0), Align2::LEFT_BOTTOM, unit, FontId::proportional(12.0), c.ink2);
    }
    // Place in the stroke.
    let bar = Rect::from_min_max(pos2(r.left() + r.width() * 0.68, r.bottom() - 9.0), pos2(r.right(), r.bottom() - 5.0));
    p.rect_filled(bar, 2.0, c.rail);
    let x = bar.left() + (v.machine / v.cfg.stroke_mm).clamp(0.0, 1.0) as f32 * bar.width();
    p.rect_filled(Rect::from_center_size(pos2(x, bar.center().y), vec2(6.0, 12.0)), 1.0, if v.neg || v.pos { WARN } else { PRIMARY });
    response
}

/// Lamp, name and channel of one signal; true when it was switched.
fn signal(ui: &mut Ui, on: bool, name: &str, channel: &str, switch: bool) -> bool {
    let c = colors(ui);
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), if switch { 23.0 } else { 19.0 }), if switch { Sense::click() } else { Sense::hover() });
    if !ui.is_rect_visible(r) {
        return false;
    }
    let p = ui.painter_at(r);
    if switch {
        let edge = if response.hovered() { c.ink2 } else { c.rail };
        p.rect(r.shrink2(vec2(0.0, 1.0)), 2.0, ui.visuals().panel_fill, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    }
    let lamp = pos2(r.left() + 11.0, r.center().y);
    if on {
        p.circle_filled(lamp, 5.0, GOOD);
    } else {
        p.circle_stroke(lamp, 4.5, Stroke::new(1.0, c.ink2));
    }
    p.text(pos2(r.left() + 23.0, r.center().y), Align2::LEFT_CENTER, name, FontId::proportional(13.0), if on { c.ink } else { c.ink2 });
    p.text(pos2(r.right() - 6.0, r.center().y), Align2::RIGHT_CENTER, channel, FontId::proportional(11.0), c.ink2);
    if switch { response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() } else { false }
}

/// All signals, settings and reports with the variables of the sample project.
const VARIABLES: [(&str, &str); 60] = [
    ("Nút Chạy", "GVL_Pallet.stVao.bStart"),
    ("Nút Dừng", "GVL_Pallet.stVao.bStop"),
    ("Nút Xóa lỗi", "GVL_Pallet.stVao.bReset"),
    ("Dừng khẩn cấp đã nhả", "GVL_Pallet.stVao.bEstopOk"),
    ("Máy không va chạm", "GVL_Pallet.stVao.bMachineOk"),
    ("Bao cuối băng ép", "GVL_Pallet.stVao.bBagPress"),
    ("Bao tại kẹp xoay", "GVL_Pallet.stVao.bBagTurn"),
    ("Bao vào băng xếp hàng", "GVL_Pallet.stVao.bBagRowIn"),
    ("Bao tại chặn cuối", "GVL_Pallet.stVao.bBagRowEnd"),
    ("Hàng đã đầy", "GVL_Pallet.stVao.bRowFull"),
    ("Kẹp đã mở", "GVL_Pallet.stVao.bClampOpen"),
    ("Kẹp đã đóng", "GVL_Pallet.stVao.bClampClosed"),
    ("Tấm đẩy ở trên", "GVL_Pallet.stVao.bPusherUp"),
    ("Tấm đẩy ở dưới", "GVL_Pallet.stVao.bPusherDown"),
    ("Ép vuông đã mở", "GVL_Pallet.stVao.bSqueezeOpen"),
    ("Ép vuông đã ép", "GVL_Pallet.stVao.bSqueezeClosed"),
    ("Tấm nén ở trên", "GVL_Pallet.stVao.bPressUp"),
    ("Tấm nén ở dưới", "GVL_Pallet.stVao.bPressDown"),
    ("Cửa lớp đã đóng", "GVL_Pallet.stVao.bPlateClosed"),
    ("Cửa lớp đã mở", "GVL_Pallet.stVao.bPlateOpen"),
    ("Kho còn pallet", "GVL_Pallet.stVao.bPalletStock"),
    ("Pallet ở vị trí chờ", "GVL_Pallet.stVao.bPalletWaiting"),
    ("Pallet trên bàn nâng", "GVL_Pallet.stVao.bPalletOnHoist"),
    ("Đầu băng ra trống", "GVL_Pallet.stVao.bOutfeedFree"),
    ("Chồng bao sát cửa lớp", "GVL_Pallet.stVao.bStackHigh"),
    ("Có bao trên cửa lớp", "GVL_Pallet.stVao.bLayerOnPlate"),
    ("Số lớp", "GVL_Pallet.stCongThuc.fLayers"),
    ("Chiều cao bao", "GVL_Pallet.stCongThuc.fBagHeight"),
    ("Tốc độ xoay", "GVL_Pallet.stCongThuc.fTurnVel"),
    ("Gia tốc xoay", "GVL_Pallet.stCongThuc.fTurnAcc"),
    ("Tốc độ đẩy", "GVL_Pallet.stCongThuc.fPushVel"),
    ("Gia tốc đẩy", "GVL_Pallet.stCongThuc.fPushAcc"),
    ("Tốc độ nâng", "GVL_Pallet.stCongThuc.fHoistVel"),
    ("Gia tốc nâng", "GVL_Pallet.stCongThuc.fHoistAcc"),
    ("Xin cấp bao", "GVL_Pallet.stRa.bBagRequest"),
    ("Băng tải nghiêng", "GVL_Pallet.stRa.bInfeedBelt"),
    ("Băng ép bao", "GVL_Pallet.stRa.bPressBelt"),
    ("Băng xoay bao", "GVL_Pallet.stRa.bTurnBelt"),
    ("Băng xếp hàng", "GVL_Pallet.stRa.bRowBelt"),
    ("Đóng kẹp xoay", "GVL_Pallet.stRa.bClampClose"),
    ("Hạ tấm đẩy", "GVL_Pallet.stRa.bPusherDown"),
    ("Ép vuông lớp bao", "GVL_Pallet.stRa.bSqueezeClose"),
    ("Hạ tấm nén", "GVL_Pallet.stRa.bPressDown"),
    ("Mở cửa lớp", "GVL_Pallet.stRa.bPlateOpen"),
    ("Nhả pallet khỏi kho", "GVL_Pallet.stRa.bPalletRelease"),
    ("Băng cấp pallet", "GVL_Pallet.stRa.bPalletBelt"),
    ("Con lăn bàn nâng", "GVL_Pallet.stRa.bHoistRollers"),
    ("Băng ra pallet", "GVL_Pallet.stRa.bOutfeed"),
    ("Đèn xanh", "GVL_Pallet.stRa.bLampGreen"),
    ("Đèn đỏ", "GVL_Pallet.stRa.bLampRed"),
    ("PLC báo: đang chạy", "GVL_Pallet.stTrangThai.nRunning"),
    ("PLC báo: mã lỗi", "GVL_Pallet.stTrangThai.nErrorID"),
    ("Bước trạm xoay", "GVL_Pallet.stTrangThai.nStepTurn"),
    ("Bước trạm xếp hàng", "GVL_Pallet.stTrangThai.nStepRow"),
    ("Bước trạm thả lớp", "GVL_Pallet.stTrangThai.nStepLayer"),
    ("Bước trạm pallet", "GVL_Pallet.stTrangThai.nStepPallet"),
    ("Số bao trong hàng", "GVL_Pallet.stTrangThai.nBags"),
    ("Số hàng trên cửa lớp", "GVL_Pallet.stTrangThai.nRows"),
    ("Số lớp trên pallet", "GVL_Pallet.stTrangThai.nLayers"),
    ("Số pallet xong", "GVL_Pallet.stTrangThai.nPallets"),
];

/// The signals on the operator panel itself.
const PANEL_IN: [In; 5] = [In::Start, In::Stop, In::Reset, In::EstopOk, In::MachineOk];
const PANEL_OUT: [Out; 2] = [Out::LampGreen, Out::LampRed];

/// Where the outputs, and the reports of the PLC, begin in `VARIABLES`.
const FIRST_OUT: usize = INPUTS.len() + 8;
const FIRST_REPORT: usize = FIRST_OUT + OUTPUTS.len();

fn input_variable(i: In) -> (&'static str, &'static str) {
    VARIABLES[i as usize - 1]
}
fn output_variable(o: Out) -> (&'static str, &'static str) {
    VARIABLES[FIRST_OUT + o as usize - 1]
}

/// Which slave the table of variables shows: the panel, then the modules.
pub fn chosen(ui: &Ui) -> usize {
    ui.data(|d| d.get_temp(chosen_id())).unwrap_or(0)
}

fn chosen_id() -> egui::Id {
    egui::Id::unique("machine slave")
}

/// Heading, slave and rows of the table for the chosen slave.
pub fn variables(ui: &Ui, bus: &Bus) -> Option<(String, String, Vec<Row>)> {
    let device = &bus.pallet.as_ref()?.device;
    let names = PANEL_IN.map(input_variable).into_iter().chain(VARIABLES[INPUTS.len()..FIRST_OUT].iter().copied());
    let names = names.chain(PANEL_OUT.map(output_variable)).chain(VARIABLES[FIRST_REPORT..].iter().copied());
    let modules = MODULES.iter().map(|m| {
        let names = [m.inputs.iter().map(|i| input_variable(*i)).collect(), m.outputs.iter().map(|o| output_variable(*o)).collect()];
        (m.name, m.place, names)
    });
    variable_rows(chosen(ui), bus, device, "AXISSIM-PAL", [sii::PALLET_TX, sii::PALLET_RX], names.collect(), modules.collect())
}

type Names = Vec<(&'static str, &'static str)>;

/// The table for slave `k` of a machine: the panel `device` with its entries and
/// their variables, then the modules by name, place, inputs and outputs.
pub fn variable_rows(
    k: usize,
    bus: &Bus,
    device: &dyn Device,
    panel: &str,
    entries: [&'static [sii::PdoEntry]; 2],
    names: Names,
    modules: Vec<(&str, &str, [Names; 2])>,
) -> Option<(String, String, Vec<Row>)> {
    let row = |d: &dyn Device, (e, n): (&'static sii::PdoEntry, _)| (e, n, d.read(e.key()).map_or(0, |b| od::decode(e.index, &b)));
    if k == 0 {
        let used = entries.into_iter().flatten().filter(|e| e.index != 0);
        let list = used.zip(names).map(|r| row(device, r)).collect();
        return Some(("Biến PLC của tủ điều khiển".into(), format!("slave {panel}"), list));
    }
    let d = &bus.remotes.get(k - 1)?.device;
    let (name, place, [inputs, outputs]) = modules.into_iter().nth(k - 1)?;
    let list = sii::IO_TX.iter().zip(inputs).chain(sii::IO_RX.iter().zip(outputs)).map(|r| row(d, r)).collect();
    Some((format!("Biến PLC của {}", place.to_lowercase()), format!("slave {name} (AXISSIM-IO16)"), list))
}

/// Chooses between the slaves of the machine and its axes.
pub fn variable_tabs(ui: &mut Ui, group: &mut bool, setup: &mut Setup, modules: &[&'static str]) {
    let slaves = modules.len() + 1;
    let last = chosen(ui);
    let mut choice = if *group { last } else { slaves + setup.selected };
    let mut list = vec![(0, "Tủ điều khiển")];
    list.extend(modules.iter().enumerate().map(|(k, m)| (k + 1, *m)));
    list.extend(setup.axes.iter().enumerate().map(|(i, a)| (slaves + i, a.name.as_str())));
    segments(ui, &mut choice, &list);
    *group = choice < slaves;
    if *group {
        ui.data_mut(|d| d.insert_temp(chosen_id(), choice));
    } else {
        setup.selected = choice - slaves;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_channel_has_its_variable() {
        for (i, name) in INPUTS {
            assert_eq!(input_variable(i), (name, format!("GVL_Pallet.stVao.b{i:?}").as_str()));
            let places = MODULES.iter().filter(|m| m.inputs.contains(&i)).count() + PANEL_IN.contains(&i) as usize;
            assert_eq!(places, 1, "{i:?} is wired once");
        }
        for (o, name) in OUTPUTS {
            assert_eq!(output_variable(o), (name, format!("GVL_Pallet.stRa.b{o:?}").as_str()));
            let places = MODULES.iter().filter(|m| m.outputs.contains(&o)).count() + PANEL_OUT.contains(&o) as usize;
            assert_eq!(places, 1, "{o:?} is wired once");
        }
        let used = |list: &[sii::PdoEntry]| list.iter().filter(|e| e.index != 0).count();
        assert_eq!(used(sii::PALLET_TX), PANEL_IN.len() + 8);
        assert_eq!(used(sii::PALLET_RX), PANEL_OUT.len() + VARIABLES.len() - FIRST_REPORT);
    }
}
