//! The window: all axes on the left, the selected axis on the right, and its
//! recorded motion below. The interpolation of two axes has a view of its own.
//! Only one of the two functions runs at a time, with its own settings.

mod arm;
mod cell;
mod group;
mod pallet;
mod pick;
mod robot;

#[cfg(test)]
pub use cell::picture;
#[allow(unused_imports)]
pub use pallet::scene::{BLACK, BLUE, DARK, GREY, IO_HIGH, ORANGE, STEEL, Scene, YELLOW, rgb};

use crate::config::{self, AxisConfig, AxisEntries, Config, Function, HARD_STOP, MAX_AXES, OVERTRAVEL, Setup};
use crate::device::{Device, set_entries};
use crate::drive::{self, Button, Power};
use crate::esc::{self, Bus, HISTORY_S, Sample};
use crate::link::{self, Adapter, Engine};
use crate::od;
use crate::sii;
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use egui_plot::{HoverPosition, Line, Plot, PlotPoints};
use parking_lot::Mutex;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

struct Colors {
    ink: Color32,
    ink2: Color32,
    surface: Color32,
    rail: Color32,
    actual: Color32,
    target: Color32,
}

const GOOD: Color32 = Color32::from_rgb(0x0A, 0xAC, 0x23);
const WARN: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x00);
const CRITICAL: Color32 = Color32::from_rgb(0xDC, 0x3C, 0x3D);
/// Safety yellow, always with black on it.
const PRIMARY: Color32 = Color32::from_rgb(0xFF, 0xC2, 0x0E);
const ON_PRIMARY: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);

fn colors(ui: &Ui) -> Colors {
    let c = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let pick = |light, dark| if ui.visuals().dark_mode { c(dark) } else { c(light) };
    Colors {
        ink: pick(0x191919, 0xEFEFEF),
        ink2: pick(0x666666, 0x9C9C9C),
        surface: pick(0xFFFFFF, 0x1E1E1E),
        rail: pick(0xDCDCDC, 0x404040),
        actual: pick(0xB07A00, 0xFFC20E),
        target: pick(0x3A3A3A, 0xB8BCC0),
    }
}

fn semibold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("semibold".into()))
}

/// What the window shows of one axis, copied out of the bus once per frame.
struct View {
    cfg: AxisConfig,
    online: bool,
    al: u8,
    al_code: u16,
    period: f64,
    power: Power,
    fault: u16,
    mode: i8,
    cw: u16,
    sw: u16,
    machine: f64,
    target: f64,
    offset: f64,
    vel: f64,
    err: f64,
    torque: f64,
    neg: bool,
    pos: bool,
    home: bool,
    referenced: bool,
    home_failed: bool,
    homing: bool,
    shuttle: bool,
    manual: bool,
    /// The PLC project carries the panel channels.
    panel: bool,
    pressed_power: bool,
    /// Powered, busy, done, homed, error, as the PLC program reports them.
    plc: [bool; 5],
    plc_error: i64,
    jam: bool,
    force_neg: bool,
    force_pos: bool,
    probe: bool,
}

fn views(bus: &Bus) -> Vec<View> {
    let of = |(i, s): (usize, &esc::Slave<drive::Drive>)| {
        let d = &s.device;
        View {
            cfg: d.cfg.clone(),
            online: i < bus.online,
            al: s.state,
            al_code: s.al_code(),
            period: s.out_period * 1000.0,
            power: d.power,
            fault: d.fault,
            mode: d.mode,
            cw: d.controlword(),
            sw: d.status(),
            machine: d.pos,
            target: d.reference,
            offset: d.offset,
            vel: d.vel,
            err: d.reference - d.pos,
            torque: d.torque / 10.0,
            neg: d.neg_limit(),
            pos: d.pos_limit(),
            home: d.home_switch(),
            referenced: d.referenced,
            home_failed: d.homing_failed(),
            homing: d.is_homing(),
            shuttle: d.is_shuttling(),
            manual: d.is_manual(),
            panel: s.has_panel(),
            pressed_power: d.is_pressed(Button::Power),
            plc: [1, 2, 3, 4, 5].map(|i| d.od.val(0x2010, i) != 0),
            plc_error: d.od.val(0x2011, 0),
            jam: d.jam,
            force_neg: d.force_neg,
            force_pos: d.force_pos,
            probe: d.probe,
        }
    };
    bus.slaves.iter().enumerate().map(of).collect()
}

fn state_text(v: &View) -> (Color32, String) {
    match v.power {
        Power::Fault => {
            let why = match v.fault {
                drive::ERR_FOLLOWING => "sai lệch bám quá lớn",
                drive::ERR_COMM => "mất truyền thông",
                drive::ERR_END_STOP => "đâm vào chặn cuối",
                drive::ERR_USER => "lỗi giả lập",
                _ => "",
            };
            (CRITICAL, format!("Lỗi 0x{:04X}: {why}", v.fault))
        }
        Power::Enabled if v.homing => (GOOD, "Đang về home".into()),
        Power::Enabled if v.shuttle => (GOOD, "Đang chạy lặp".into()),
        Power::Enabled => (GOOD, "Đã cấp nguồn".into()),
        Power::QuickStop => (WARN, "Dừng nhanh".into()),
        Power::SwitchedOn => (Color32::GRAY, "Đã đóng nguồn".into()),
        Power::Ready => (Color32::GRAY, "Sẵn sàng".into()),
        Power::Off => (Color32::GRAY, "Đang tắt".into()),
    }
}

fn al_text(al: u8) -> &'static str {
    match al {
        esc::AL_INIT => "Init",
        esc::AL_PREOP => "Pre-Op",
        esc::AL_SAFEOP => "Safe-Op",
        esc::AL_OP => "OP",
        _ => "?",
    }
}

fn mode_text(m: i8) -> &'static str {
    match m {
        drive::MODE_PP => "PP",
        drive::MODE_PV => "PV",
        drive::MODE_HOMING => "Homing",
        drive::MODE_CSP => "CSP",
        drive::MODE_CSV => "CSV",
        drive::MODE_CST => "CST",
        _ => "chưa chọn",
    }
}

const HOME_METHODS: [(i64, &str); 4] =
    [(35, "Lấy vị trí hiện tại"), (17, "Tìm công tắc LS−"), (18, "Tìm công tắc LS+"), (24, "Tìm cảm biến home")];

enum Dialog {
    Link { adapters: Result<Vec<Adapter>, String>, choice: String },
    Edit { axis: Option<usize>, cfg: AxisConfig, error: String },
    Remove(usize),
    Variables { group: bool },
}

struct App {
    cfg: Config,
    /// The settings as they are in the file.
    saved: Config,
    saved_at: Instant,
    path: PathBuf,
    /// The open function; its settings are in `work` until they are saved.
    function: Option<Function>,
    work: Setup,
    bus: Arc<Mutex<Bus>>,
    engine: Option<Engine>,
    trace: group::Trace,
    /// Axis that moves while a jog button is held.
    jogging: Option<usize>,
    dialog: Option<Dialog>,
    notice: Option<(String, Instant)>,
    testing: Option<Receiver<String>>,
    /// Fails when another window is open; that one keeps the settings.
    lock: Result<Option<std::fs::File>, ()>,
}

fn title(f: Function) -> &'static str {
    match f {
        Function::Single => "Trục riêng lẻ",
        Function::Pair => "Nội suy 2 trục",
        Function::Robot => "Robot 3 trục X-Y-Z",
        Function::Arm => "Tay máy 6 trục",
        Function::Pallet => "Palletizer xếp bao",
        Function::Pick => "Pick and place xếp khay",
        _ => crate::cell::spec(f).map_or("", |s| s.title),
    }
}

pub fn run(cfg: Config, path: PathBuf, function: Option<Function>, problem: Option<String>) -> Result<(), String> {
    let viewport = egui::ViewportBuilder::default()
        .with_title("AxisSim")
        .with_inner_size(cfg.window)
        .with_maximized(cfg.maximized)
        .with_min_inner_size([900.0, 620.0]);
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let create = move |cc: &eframe::CreationContext<'_>| {
        style(&cc.egui_ctx);
        cc.egui_ctx.set_theme(if cfg.light { egui::Theme::Light } else { egui::Theme::Dark });
        let mut app = App {
            saved: cfg.clone(),
            saved_at: Instant::now(),
            lock: config::lock(&path),
            path,
            function: None,
            work: cfg.single.clone(),
            bus: Arc::new(Mutex::new(Bus::new(&[], None))),
            engine: None,
            trace: group::Trace::default(),
            jogging: None,
            dialog: None,
            notice: problem.map(|p| (p, Instant::now())),
            testing: None,
            cfg,
        };
        if let Some(f) = function.filter(|_| app.lock.is_ok()) {
            app.open(f, &cc.egui_ctx);
        }
        Ok(Box::new(app) as Box<dyn eframe::App>)
    };
    eframe::run_native("AxisSim", options, Box::new(create)).map_err(|e| format!("Không mở được cửa sổ: {e}"))
}

fn style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut add = |name: &str, data: &'static [u8], family: egui::FontFamily| {
        fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_static(data)));
        let mut list = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
        list.retain(|n| n != "regular");
        list.insert(0, name.into());
        fonts.families.insert(family, list);
    };
    add("regular", include_bytes!("../assets/NotoSans-Regular.ttf"), egui::FontFamily::Proportional);
    add("semibold", include_bytes!("../assets/NotoSans-SemiBold.ttf"), egui::FontFamily::Name("semibold".into()));
    ctx.set_fonts(fonts);
    ctx.all_styles_mut(|s| {
        use egui::TextStyle::*;
        s.text_styles.insert(Body, FontId::proportional(14.0));
        s.text_styles.insert(Button, FontId::proportional(14.0));
        s.text_styles.insert(Small, FontId::proportional(12.0));
        s.text_styles.insert(Heading, semibold(16.0));
        s.spacing.item_spacing = vec2(8.0, 7.0);
        s.spacing.button_padding = vec2(10.0, 4.0);
        s.spacing.interact_size.y = 26.0;
        let v = &mut s.visuals;
        let (page, surface, ink) = match v.dark_mode {
            true => (Color32::from_gray(0x10), Color32::from_gray(0x1E), Color32::from_gray(0xEF)),
            false => (Color32::from_gray(0xF6), Color32::WHITE, Color32::from_gray(0x19)),
        };
        v.panel_fill = page;
        v.window_fill = surface;
        v.extreme_bg_color = page;
        let w = &mut v.widgets;
        for w in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            w.fg_stroke.color = ink;
            w.corner_radius = egui::CornerRadius::same(2);
        }
        v.selection.bg_fill = PRIMARY;
        v.selection.stroke = Stroke::new(1.0, ON_PRIMARY);
    });
}

impl App {
    fn say(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
    }

    /// Starts one function with its own axes and slaves.
    fn open(&mut self, f: Function, ctx: &egui::Context) {
        self.work = self.cfg.setup(f).clone();
        self.cfg.last = f;
        self.function = Some(f);
        self.trace = group::Trace::default();
        self.bus = Arc::new(Mutex::new(Bus::open(f, &self.work)));
        self.engine = Some(Engine::start(self.bus.clone(), self.cfg.adapter.clone()));
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("AxisSim - {}", title(f))));
    }

    /// Back to the choice of functions; nothing answers the PLC there.
    fn close(&mut self, ctx: &egui::Context) {
        self.save();
        self.engine = None;
        self.function = None;
        self.jogging = None;
        self.bus = Arc::new(Mutex::new(Bus::new(&[], None)));
        ctx.send_viewport_cmd(egui::ViewportCommand::Title("AxisSim".into()));
    }

    /// Writes the settings when they differ from the file.
    fn save(&mut self) {
        self.saved_at = Instant::now();
        if let Some(f) = self.function {
            *self.cfg.setup_mut(f) = self.work.clone();
        }
        // A second window must not overwrite what the first one keeps.
        if self.lock.is_err() || self.cfg == self.saved {
            return;
        }
        self.saved = self.cfg.clone();
        if let Err(e) = self.cfg.save(&self.path) {
            self.say(e);
        }
    }

    fn remember_window(&mut self, ctx: &egui::Context) {
        ctx.input(|n| {
            let v = n.viewport();
            self.cfg.maximized = v.maximized.unwrap_or(false);
            if let Some(r) = v.inner_rect.filter(|_| !self.cfg.maximized && v.minimized != Some(true)) {
                self.cfg.window = [r.width().round(), r.height().round()];
            }
        });
        self.cfg.light = !ctx.global_style().visuals.dark_mode;
    }

    fn chooser(&mut self, ui: &mut Ui) {
        ui.add_space(28.0);
        ui.label(RichText::new("Chọn chức năng").font(semibold(22.0)));
        ui.label("Mỗi lần chỉ chạy một chức năng. Mỗi chức năng có trục và cài đặt riêng, được tự lưu.");
        ui.add_space(12.0);
        let free = self.lock.is_ok();
        if !free {
            ui.colored_label(CRITICAL, "AxisSim đang mở ở một cửa sổ khác. Hãy đóng cửa sổ đó rồi mở lại.");
        }
        let c = colors(ui);
        let mut chosen = None;
        let list = [
            (Function::Single, "Mỗi trục chạy riêng: Jog, chạy tới vị trí, chạy lặp, về home."),
            (Function::Pair, "Hai trục chạy cùng nhau theo đường thẳng, cung tròn hoặc vòng tròn."),
            (Function::Robot, "Ba trục mang một đầu công tác, chạy đường thẳng, cung tròn, vòng tròn trong không gian."),
            (Function::Arm, "Sáu khớp xoay: chạy từng khớp, chạy khớp tới góc đặt, đưa dụng cụ theo đường thẳng, cung, vòng tròn."),
            (Function::Pallet, "Dây chuyền xếp bao lên pallet: băng tải, kẹp xoay, tay đẩy, cửa lớp, bàn nâng, kho pallet."),
            (Function::Pick, "Đầu hút chân không trên gantry X-Y-Z gắp phôi từ băng tải, xếp vào khay và loại phôi lỗi."),
        ];
        for (f, text) in list.into_iter().chain(crate::cell::SPECS.map(|s| (s.function, s.about))) {
            let names: Vec<&str> = self.cfg.setup(f).axes.iter().map(|a| a.name.as_str()).collect();
            let mut slaves = names.join(", ");
            match f {
                Function::Single => {}
                Function::Pair => slaves += ", AXISSIM-2D",
                Function::Robot => slaves += ", AXISSIM-3D",
                Function::Arm => slaves += ", AXISSIM-6R",
                Function::Pallet => slaves += ", AXISSIM-PAL, 3 module AXISSIM-IO16",
                Function::Pick => slaves += ", AXISSIM-PNP, 2 module AXISSIM-IO16",
                _ => slaves += &crate::cell::spec(f).map_or(String::new(), |s| format!(", {}, {} module AXISSIM-IO16", s.slave, s.modules.len())),
            }
            let slaves = if slaves.is_empty() { "chưa có trục".into() } else { slaves };
            egui::Frame::new().fill(c.surface).stroke(Stroke::new(1.0, c.rail)).corner_radius(2.0).inner_margin(16.0).show(ui, |ui| {
                ui.set_width(ui.available_width().min(760.0));
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width() - 110.0);
                        let last = if f == self.cfg.last { "  (dùng lần trước)" } else { "" };
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(title(f)).font(semibold(17.0)));
                            ui.label(RichText::new(last).color(c.ink2));
                        });
                        ui.label(text);
                        ui.label(RichText::new(format!("Thứ tự slave trong CODESYS: {slaves}")).color(c.ink2));
                    });
                    let open = egui::Button::new(RichText::new("Mở").color(ON_PRIMARY)).fill(PRIMARY).min_size(vec2(90.0, 32.0));
                    if ui.add_enabled(free, open).clicked() {
                        chosen = Some(f);
                    }
                });
            });
            ui.add_space(6.0);
        }
        if let Some(f) = chosen {
            self.open(f, ui.ctx());
            self.save();
        }
    }

    fn header(&mut self, ui: &mut Ui, v: &[View], g: Option<&group::GroupView>, master: bool, frames: u64) {
        let error = self.engine.as_ref().and_then(Engine::error);
        let extra = pallet::links(&self.bus.lock());
        let states = v.iter().map(|a| (a.online, a.al)).chain(g.map(|g| (g.online, g.al))).chain(extra);
        let all = states.clone().count();
        let op = states.filter(|s| *s == (true, esc::AL_OP)).count();
        let (color, text) = if let Some(e) = error {
            (CRITICAL, format!("Lỗi card mạng: {e}"))
        } else if self.function.is_none() {
            let card = if self.cfg.adapter.is_empty() { "Chưa chọn card mạng" } else { "Đã chọn card mạng" };
            (Color32::GRAY, format!("{card}. Chưa mở chức năng nào."))
        } else if self.cfg.adapter.is_empty() {
            (Color32::GRAY, "Chưa nối PLC. Bấm Kết nối để chọn card mạng, hoặc chạy tay từng trục.".into())
        } else if !master && frames == 0 {
            (WARN, "Đang chờ PLC. Hãy chạy EtherCAT master trong CODESYS.".into())
        } else if !master {
            (WARN, "PLC đã ngừng gửi. Đang chờ kết nối lại.".into())
        } else {
            let period = v.iter().find(|a| a.al == esc::AL_OP).map_or(String::new(), |a| format!(", chu kỳ khoảng {:.1} ms", a.period));
            (if op == all { GOOD } else { WARN }, format!("Đã nối PLC, {op}/{all} slave ở OP{period}"))
        };
        ui.horizontal(|ui| {
            egui::Frame::new().fill(PRIMARY).corner_radius(2.0).inner_margin(egui::Margin::symmetric(8, 1)).show(ui, |ui| {
                ui.label(RichText::new("AxisSim").font(semibold(17.0)).color(ON_PRIMARY));
            });
            ui.add_space(8.0);
            dot(ui, color);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let dark = ui.visuals().dark_mode;
                if ui.button(if dark { "Nền sáng" } else { "Nền tối" }).clicked() {
                    ui.ctx().set_theme(if dark { egui::Theme::Light } else { egui::Theme::Dark });
                }
                if ui.button("Kết nối").clicked() {
                    self.dialog = Some(Dialog::Link { adapters: link::adapters(), choice: self.cfg.adapter.clone() });
                }
                if self.function.is_none() {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(text).truncate()));
                    return;
                }
                let back = ui.add_enabled(!master && self.testing.is_none(), egui::Button::new("Đổi chức năng"));
                if back.on_disabled_hover_text("Dừng PLC trước khi đổi chức năng").clicked() {
                    self.close(ui.ctx());
                    return;
                }
                let ready = !self.cfg.adapter.is_empty() && !master && self.testing.is_none() && !v.is_empty();
                let test = ui.add_enabled(ready, egui::Button::new("Thử liên kết"));
                if test.on_disabled_hover_text("Cần chọn card mạng và PLC đang không chạy").clicked() {
                    self.start_test(ui.ctx());
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(text).truncate()));
            });
        });
    }

    fn start_test(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let (adapter, bus, ctx) = (self.cfg.adapter.clone(), self.bus.clone(), ctx.clone());
        std::thread::spawn(move || {
            let text = match link::test_link(&adapter, 300) {
                Ok(r) => format!(
                    "{}/{} frame được trả lời, thấy {} slave. Trễ trung bình {:.2} ms, lớn nhất {:.2} ms.",
                    r.good, r.sent, r.slaves, r.avg_ms, r.max_ms
                ),
                Err(e) => format!("Thử liên kết thất bại: {e}"),
            };
            // Test frames must not look like a PLC that was here and left.
            bus.lock().forget_frames();
            let _ = tx.send(text);
            ctx.request_repaint();
        });
        self.testing = Some(rx);
    }

    fn add_button(&mut self, ui: &mut Ui, master: bool) {
        let add = ui.add_enabled(!master && self.work.axes.len() < MAX_AXES, egui::Button::new("+ Thêm trục"));
        if add.on_disabled_hover_text(if master { "Dừng PLC trước khi thêm hoặc xóa trục" } else { "Đã đủ 16 trục" }).clicked() {
            let cfg = AxisConfig { name: self.work.free_name(), ..Default::default() };
            self.dialog = Some(Dialog::Edit { axis: None, cfg, error: String::new() });
        }
    }

    fn axis_list(&mut self, ui: &mut Ui, v: &[View], master: bool) {
        ui.horizontal(|ui| {
            ui.heading(format!("Các trục ({})", v.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.add_button(ui, master);
            });
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if v.is_empty() {
                ui.add_space(24.0);
                ui.label("Chưa có trục nào. Bấm Thêm trục để bắt đầu.");
            }
            for (i, a) in v.iter().enumerate() {
                if axis_card(ui, a, i == self.work.selected).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.work.selected = i;
                }
            }
        });
    }

    fn details(&mut self, ui: &mut Ui, v: &View, master: bool) {
        let i = self.work.selected;
        ui.horizontal(|ui| {
            ui.heading(format!("Trục {}", v.cfg.name.trim_start_matches("Trục ")));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let hint = "Dừng PLC trước khi sửa hoặc xóa trục";
                if ui.add_enabled(!master, egui::Button::new("Xóa")).on_disabled_hover_text(hint).clicked() {
                    self.dialog = Some(Dialog::Remove(i));
                }
                if ui.add_enabled(!master, egui::Button::new("Sửa")).on_disabled_hover_text(hint).clicked() {
                    self.dialog = Some(Dialog::Edit { axis: Some(i), cfg: v.cfg.clone(), error: String::new() });
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label("Điều khiển bởi");
            if ui.selectable_label(!v.manual, "PLC").clicked() {
                self.bus.lock().slaves[i].device.set_manual(false);
            }
            let free = v.manual || v.al != esc::AL_OP;
            let r = ui.add_enabled(free, egui::Button::selectable(v.manual, "Chạy tay"));
            if r.on_disabled_hover_text("PLC đang điều khiển trục này. Dừng PLC để chạy tay.").clicked() {
                self.bus.lock().slaves[i].device.set_manual(true);
            }
        });
        ui.separator();
        if !v.manual {
            let c = colors(ui);
            let code = if v.al_code != 0 { format!(" (mã lỗi 0x{:04X})", v.al_code) } else { String::new() };
            let link = if v.online { al_text(v.al).to_string() + &code } else { "mất cáp".into() };
            ui.label(RichText::new(format!("EtherCAT {link}, chế độ {}", mode_text(v.mode))).color(c.ink2));
            ui.label(RichText::new(format!("Controlword 0x{:04X}, Statusword 0x{:04X}", v.cw, v.sw)).color(c.ink2));
            if v.panel {
                ui.label("Các nút dưới đây gửi lệnh tới biến PLC.");
            } else if v.al == esc::AL_OP {
                ui.label("Project CODESYS này chưa có kênh lệnh cho các nút. Hãy cài file ESI mới rồi cập nhật thiết bị.");
            } else {
                ui.label("Các nút sẽ gửi lệnh tới biến PLC khi trục lên OP.");
            }
            ui.add_enabled_ui(v.panel, |ui| self.controls(ui, v));
        } else {
            self.controls(ui, v);
        }
        if ui.button("Bảng gán biến PLC").clicked() {
            self.dialog = Some(Dialog::Variables { group: false });
        }
        ui.separator();
        ui.label(RichText::new("Giả lập sự cố").font(semibold(14.0)));
        ui.horizontal_wrapped(|ui| {
            let mut bus = self.bus.lock();
            let d = &mut bus.slaves[i].device;
            if ui.button("Lỗi drive").clicked() {
                d.set_fault(drive::ERR_USER);
            }
            for (text, on, field) in [
                ("Kẹt cơ khí", v.jam, &mut d.jam),
                ("LS−", v.force_neg, &mut d.force_neg),
                ("LS+", v.force_pos, &mut d.force_pos),
                ("Touch probe", v.probe, &mut d.probe),
            ] {
                if ui.add(egui::Button::new(text).selected(on)).clicked() {
                    *field = !on;
                }
            }
            if ui.add(egui::Button::new("Đứt cáp trước trục này").selected(!v.online)).clicked() {
                let n = if v.online { i } else { bus.len() };
                bus.set_online(n);
            }
        });
    }

    /// The same controls move the axis directly, or press the panel buttons
    /// that the PLC program reads.
    fn controls(&mut self, ui: &mut Ui, v: &View) {
        let i = self.work.selected;
        let on = v.power == Power::Enabled;
        let p = &mut self.work.entries[i];
        let mut result = Ok(());
        let mut bus = self.bus.lock();
        let d = &mut bus.slaves[i].device;

        ui.horizontal(|ui| {
            let lit = if v.manual { on } else { v.pressed_power };
            if (v.power == Power::Fault || !v.manual) && ui.button("Xóa lỗi").clicked() {
                if v.manual { d.reset_fault() } else { d.click_button(Button::Reset) }
            }
            if (v.power != Power::Fault || !v.manual) && ui.add(egui::Button::new(if lit { "Tắt nguồn" } else { "Cấp nguồn" }).selected(lit)).clicked() {
                if v.manual { d.manual_power(!on) } else { d.hold_button(Button::Power, !lit) }
            }
            let stop = egui::Button::new(RichText::new("Dừng").color(Color32::WHITE)).fill(CRITICAL);
            if ui.add_enabled(on, stop).clicked() {
                if v.manual { d.manual_stop() } else { d.click_button(Button::Stop) }
            }
        });
        let ends = (-v.offset, v.cfg.stroke_mm - v.offset);
        fn place(x: &mut f64, (lo, hi): (f64, f64)) -> egui::DragValue<'_> {
            egui::DragValue::new(x).range(lo..=hi).speed(1.0).max_decimals(3).suffix(" mm")
        }
        egui::Grid::new("speed").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
            ui.label("Tốc độ");
            ui.add(egui::DragValue::new(&mut p.vel).range(0.1..=v.cfg.max_velocity_mm_s).speed(1.0).max_decimals(1).suffix(" mm/s"));
            ui.end_row();
            ui.label("Gia tốc");
            ui.add(egui::DragValue::new(&mut p.acc).range(1.0..=v.cfg.max_acceleration_mm_s2).speed(10.0).max_decimals(0).suffix(" mm/s²"));
            ui.end_row();
        });

        ui.add_enabled_ui(on, |ui| {
            ui.horizontal(|ui| {
                ui.label("Jog");
                let minus = ui.add(egui::Button::new("−  Giữ để lùi").sense(Sense::click_and_drag()));
                let plus = ui.add(egui::Button::new("+  Giữ để tiến").sense(Sense::click_and_drag()));
                let held = [(&minus, false), (&plus, true)].into_iter().find(|(r, _)| r.is_pointer_button_down_on() && ui.input(|n| n.focused));
                match (held, self.jogging) {
                    (Some((_, forward)), None) => {
                        if v.manual {
                            result = d.manual_jog(forward, p.vel, p.acc);
                        } else {
                            d.hold_button(if forward { Button::JogPos } else { Button::JogNeg }, true);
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
                ui.label("Tới vị trí");
                ui.add(place(&mut p.target, ends));
                if ui.button("Chạy").clicked() {
                    if v.manual { result = d.manual_move(p.target, p.vel, p.acc) } else { d.click_button(Button::Move) }
                }
            });
            ui.horizontal(|ui| {
                ui.label("Lặp giữa");
                ui.add(place(&mut p.a, ends));
                ui.label("và");
                ui.add(place(&mut p.b, ends));
            });
            ui.horizontal(|ui| {
                ui.label("nghỉ");
                ui.add(egui::DragValue::new(&mut p.dwell).range(0.0..=60.0).speed(0.1).max_decimals(1).suffix(" s"));
                if ui.button("Chạy lặp").clicked() {
                    if v.manual { result = d.manual_shuttle(p.a, p.b, p.dwell, p.vel, p.acc) } else { d.click_button(Button::Shuttle) }
                }
            });
            ui.horizontal(|ui| {
                ui.label("Home");
                let name = HOME_METHODS.iter().find(|m| m.0 == p.method).map_or("", |m| m.1);
                egui::ComboBox::from_id_salt("home").width(170.0).selected_text(name).show_ui(ui, |ui| {
                    for (m, text) in HOME_METHODS {
                        ui.selectable_value(&mut p.method, m, text);
                    }
                });
                if ui.button("Về home").clicked() {
                    if v.manual {
                        result = d.manual_home(p.method, p.vel, p.acc);
                    } else {
                        // The method is a drive parameter, not a PLC variable.
                        d.set_home_method(p.method);
                        d.click_button(Button::Home);
                    }
                }
            });
        });
        if v.panel {
            let [_, busy, done, homed, error] = v.plc;
            let (color, text) = match (error, busy, done) {
                (true, ..) => (CRITICAL, format!("PLC báo lỗi, mã {}", v.plc_error)),
                (_, true, _) => (GOOD, "PLC đang chạy lệnh".into()),
                (_, _, true) => (GOOD, "PLC đã chạy xong".into()),
                _ => (Color32::GRAY, "PLC đang chờ lệnh".into()),
            };
            ui.horizontal(|ui| {
                dot(ui, color);
                ui.label(text + if homed { ", đã về home" } else { "" });
            });
        }
        let note = if v.home_failed {
            "Không tìm thấy cảm biến home"
        } else if v.referenced {
            "Đã về home"
        } else {
            "Chưa về home"
        };
        ui.label(RichText::new(note).color(colors(ui).ink2));
        drop(bus);
        if let Err(e) = result {
            self.say(e);
        }
    }

    fn charts(&self, ui: &mut Ui, v: &View) {
        let c = colors(ui);
        let (now, h): (f64, Vec<Sample>) = {
            let bus = self.bus.lock();
            (bus.now(), bus.slaves[self.work.selected].history.iter().copied().collect())
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Đồ thị trục {}", v.cfg.name.trim_start_matches("Trục "))).font(semibold(14.0)));
            ui.add_space(12.0);
            for (color, text) in [(c.actual, "Thực tế"), (c.target, "Lệnh")] {
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 14.0), Sense::hover());
                ui.painter().hline(r.x_range(), r.center().y, Stroke::new(2.0, color));
                ui.label(RichText::new(text).color(c.ink2));
            }
            ui.add_space(12.0);
            ui.label(RichText::new(format!("{HISTORY_S:.0} giây gần nhất")).color(c.ink2));
        });
        let line = |name: &str, color, f: fn(&Sample) -> f64| {
            Line::new(name, PlotPoints::from_iter(h.iter().map(|s| [s.t - now, f(s)]))).color(color).width(2.0)
        };
        let gap = ui.spacing().item_spacing.x;
        let size = vec2((ui.available_width() - 2.0 * gap) / 3.0, ui.available_height() - 26.0);
        let charts = [
            ("Vị trí (mm)", 1.0, vec![line("Lệnh", c.target, |s| s.target), line("Thực tế", c.actual, |s| s.pos)]),
            ("Vận tốc (mm/s)", 10.0, vec![line("Vận tốc", c.actual, |s| s.vel)]),
            ("Sai lệch bám (mm)", 0.02, vec![line("Sai lệch bám", c.actual, |s| s.err)]),
        ];
        ui.horizontal_top(|ui| {
            for (title, span, lines) in charts {
                ui.vertical(|ui| {
                    ui.set_width(size.x);
                    ui.label(RichText::new(title).small().color(c.ink2));
                    // A flat signal must not be blown up to its rounding noise.
                    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
                    for s in &h {
                        let values = match title.chars().next() {
                            Some('S') => [s.err, s.err],
                            _ if span == 10.0 => [s.vel, s.vel],
                            _ => [s.pos, s.target],
                        };
                        lo = lo.min(values[0]).min(values[1]);
                        hi = hi.max(values[0]).max(values[1]);
                    }
                    if h.is_empty() {
                        (lo, hi) = (0.0, 0.0);
                    }
                    let grow = ((span - (hi - lo)) / 2.0).max((hi - lo) * 0.06);
                    Plot::new(title)
                        .height(size.y)
                        .width(size.x)
                        .allow_drag(false)
                        .allow_zoom(false)
                        .allow_scroll(false)
                        .allow_boxed_zoom(false)
                        .allow_axis_zoom_drag(false)
                        .allow_double_click_reset(false)
                        .show_background(false)
                        .grid_color(c.rail)
                        .y_axis_min_width(44.0)
                        .link_cursor(egui::Id::unique("time"), [true, false])
                        .x_axis_formatter(|m, _| format!("{:.0}s", m.value))
                        .label_formatter(|p| match p {
                            HoverPosition::NearDataPoint { plot_name, position, .. } => {
                                Some(format!("{plot_name}: {:.3}\n{:.2} s", position.y, position.x))
                            }
                            HoverPosition::Elsewhere { .. } => None,
                        })
                        .show(ui, |p| {
                            p.set_plot_bounds_x(-HISTORY_S..=0.0);
                            p.set_plot_bounds_y(lo - grow..=hi + grow);
                            for l in lines {
                                p.line(l);
                            }
                        });
                });
            }
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.dialog.take() else { return };
        // The PLC can come while the dialog is open.
        let master = self.bus.lock().master();
        let mut close = false;
        let mut next = None;
        let modal = egui::Modal::new(egui::Id::unique("dialog")).frame(egui::Frame::popup(&ctx.global_style()).inner_margin(18.0)).show(ctx, |ui| match &mut dialog {
            Dialog::Link { adapters, choice } => {
                ui.set_width(520.0);
                ui.heading("Kết nối với CODESYS");
                match adapters {
                    Err(e) => {
                        ui.colored_label(CRITICAL, e.as_str());
                    }
                    Ok(l) => {
                        let name = |id: &str| match l.iter().find(|a| a.id == id) {
                            Some(a) if a.name.is_empty() => a.id.clone(),
                            Some(a) => a.name.clone(),
                            None if id.is_empty() => "Không nối PLC".into(),
                            None => format!("{id} (không thấy)"),
                        };
                        egui::ComboBox::from_label("Card mạng").width(400.0).selected_text(name(choice)).show_ui(ui, |ui| {
                            ui.selectable_value(choice, String::new(), name(""));
                            for a in l.iter() {
                                ui.selectable_value(choice, a.id.clone(), name(&a.id));
                            }
                        });
                    }
                }
                ui.label("Cùng một máy: chọn Microsoft KM-TEST Loopback Adapter. Không chọn card đang nối mạng văn phòng.");
                ui.label("Mỗi trục là một slave EtherCAT, nên số trục và thứ tự phải giống trong project CODESYS.");
                ui.horizontal(|ui| {
                    if ui.button("Lưu file ESI cho CODESYS").clicked() {
                        let path = config::beside_exe("AxisSim.xml");
                        self.notice = Some((
                            match std::fs::write(&path, sii::esi()) {
                                Ok(()) => format!("Đã lưu {}", path.display()),
                                Err(e) => format!("Không ghi được {}: {e}", path.display()),
                            },
                            Instant::now(),
                        ));
                    }
                });
                ui.separator();
                if buttons(ui, "Dùng card này", &mut close) {
                    self.cfg.adapter = choice.clone();
                    self.save();
                    self.engine = None; // closes the old adapter first
                    self.bus.lock().forget_frames();
                    if self.function.is_some() {
                        self.engine = Some(Engine::start(self.bus.clone(), self.cfg.adapter.clone()));
                    }
                    close = true;
                }
            }
            Dialog::Edit { axis, cfg, error } => {
                ui.set_width(400.0);
                ui.heading(if axis.is_some() { "Sửa trục" } else { "Thêm trục" });
                if cfg.rotary {
                    joint_form(ui, cfg);
                } else {
                    egui::Grid::new("axis").num_columns(2).spacing([24.0, 7.0]).show(ui, |ui| {
                        ui.label("Tên");
                        ui.text_edit_singleline(&mut cfg.name);
                        ui.end_row();
                        for (label, v, unit, speed) in [
                            ("Hành trình", &mut cfg.stroke_mm, " mm", 1.0),
                            ("Độ phân giải", &mut cfg.counts_per_mm, " xung/mm", 10.0),
                            ("Tốc độ tối đa", &mut cfg.max_velocity_mm_s, " mm/s", 5.0),
                            ("Gia tốc tối đa", &mut cfg.max_acceleration_mm_s2, " mm/s²", 50.0),
                            ("Khối lượng", &mut cfg.mass_kg, " kg", 0.1),
                            ("Cảm biến home", &mut cfg.home_switch_mm, " mm", 1.0),
                            ("Vị trí ban đầu", &mut cfg.start_position_mm, " mm", 1.0),
                        ] {
                            ui.label(label);
                            ui.add(egui::DragValue::new(v).speed(speed).max_decimals(3).suffix(unit));
                            ui.end_row();
                        }
                    });
                }
                if let Some(i) = axis {
                    ui.label("Lưu sẽ đưa trục này về vị trí ban đầu.");
                    // The interpolation view has no other place for it, and needs two axes.
                    if self.function == Some(Function::Pair) && self.work.axes.len() > 2 && ui.button("Xóa trục này").clicked() {
                        next = Some(Dialog::Remove(*i));
                    }
                }
                ui.colored_label(CRITICAL, error.as_str());
                if buttons(ui, if axis.is_some() { "Lưu" } else { "Thêm" }, &mut close) {
                    cfg.name = cfg.name.trim().into();
                    let twin = self.work.axes.iter().enumerate().any(|(i, a)| a.name == cfg.name && Some(i) != *axis);
                    match cfg.check() {
                        _ if master => *error = "Dừng PLC trước khi thêm hoặc sửa trục".into(),
                        Ok(()) if twin => *error = format!("Đã có trục tên {}", cfg.name),
                        Ok(()) => {
                            self.apply(*axis, cfg);
                            close = true;
                        }
                        Err(e) => *error = e,
                    }
                }
            }
            Dialog::Variables { group } => {
                if self.function == Some(Function::Pallet) {
                    let modules = crate::pallet::MODULES.each_ref().map(|m| m.name);
                    pallet::variable_tabs(ui, group, &mut self.work, &modules);
                } else if self.function == Some(Function::Pick) {
                    let modules = crate::pick::MODULES.each_ref().map(|m| m.name);
                    pallet::variable_tabs(ui, group, &mut self.work, &modules);
                } else if let Some(s) = self.function.and_then(crate::cell::spec) {
                    let modules: Vec<_> = s.modules.iter().map(|m| m.name).collect();
                    pallet::variable_tabs(ui, group, &mut self.work, &modules);
                }
                let bus = self.bus.lock();
                let table = |ui: &mut Ui, title: String, slave: &str, rows: Vec<Row>| {
                    ui.heading(title);
                    ui.label(format!("Trong CODESYS, mở {slave}, vào EtherCAT I/O Mapping và gán biến cho từng kênh."));
                    ui.set_width(770.0);
                    let height = ui.ctx().content_rect().height() - 220.0;
                    egui::ScrollArea::vertical().max_height(height).show(ui, |ui| variable_table(ui, rows));
                };
                if !*group {
                    let d = &bus.slaves[self.work.selected].device;
                    let title = format!("Biến PLC của trục {}", d.cfg.name.trim_start_matches("Trục "));
                    table(ui, title, "slave của trục này", rows(d, sii::PANEL_TX, sii::PANEL_RX, &VARIABLES).collect());
                } else if let Some(s) = &bus.group {
                    let (title, slave) = match self.function {
                        Some(Function::Robot) => ("Biến PLC của robot", "slave AXISSIM-3D"),
                        Some(Function::Arm) => ("Biến PLC của tay máy", "slave AXISSIM-6R"),
                        _ => ("Biến PLC của nhóm nội suy", "slave AXISSIM-2D"),
                    };
                    table(ui, title.into(), slave, group::variable_rows(&s.device));
                } else if let Some((title, slave, rows)) = pallet::variables(ui, &bus).or_else(|| pick::variables(ui, &bus)).or_else(|| cell::variables(ui, &bus)) {
                    table(ui, title, &slave, rows);
                }
                close |= ui.button("Đóng").clicked();
            }
            Dialog::Remove(i) => {
                ui.set_width(340.0);
                ui.heading("Xóa trục");
                ui.label(format!("Xóa trục {} và cài đặt của nó?", self.work.axes[*i].name));
                if buttons(ui, "Xóa", &mut close) {
                    if master {
                        self.say("Dừng PLC trước khi thêm hoặc xóa trục");
                    } else {
                        self.remove(*i);
                        close = true;
                    }
                }
            }
        });
        if next.is_some() {
            self.dialog = next;
        } else if !close && !modal.should_close() {
            self.dialog = Some(dialog);
        }
    }

    fn apply(&mut self, axis: Option<usize>, cfg: &AxisConfig) {
        let mut bus = self.bus.lock();
        match axis {
            Some(i) => {
                bus.replace_axis(i, cfg);
                self.work.axes[i] = cfg.clone();
                self.work.entries[i] = AxisEntries::new(cfg);
            }
            None => {
                bus.add_axis(cfg);
                self.work.push(cfg.clone());
                self.work.selected = self.work.axes.len() - 1;
            }
        }
        drop(bus);
        self.save();
    }

    fn remove(&mut self, i: usize) {
        self.work.remove(i);
        {
            let mut bus = self.bus.lock();
            bus.remove_axis(i);
            if let Some(p) = self.work.pair {
                bus.set_group(&p);
            }
        }
        self.trace.clear();
        self.jogging = None;
        self.save();
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.save();
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let (v, g, master, frames) = {
            let mut bus = self.bus.lock();
            self.trace.record(&bus, self.work.arm.as_ref().map(|a| &a.arm));
            // The PLC reads the entries of every axis, not only of the selected one.
            for (s, p) in bus.slaves.iter_mut().zip(&self.work.entries) {
                let (lo, hi) = s.device.stroke();
                set_entries(s.device.od_mut(), &[p.vel, p.acc, p.target, p.a, p.b, p.dwell, lo + 0.0, hi]);
            }
            if let (Some(s), Some(r)) = (&mut bus.pallet, &self.work.pallet) {
                s.device.set_recipe(r);
            }
            if let (Some(s), Some(r)) = (&mut bus.pick, &self.work.pick) {
                s.device.set_recipe(r);
            }
            if let (Some(s), Some(r)) = (&mut bus.cell, &self.work.cell) {
                let recipe = r.recipe(s.device.machine.spec);
                s.device.set_recipe(&recipe);
            }
            (views(&bus), group::view(&bus), bus.master(), bus.frames)
        };
        if let Some(text) = self.testing.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.testing = None;
            self.say(text);
        }
        // A jog must end even when its button is no longer on the screen.
        if let Some(i) = self.jogging
            && (i != self.work.selected || !self.function.is_some_and(|f| f.is_machine() || matches!(f, Function::Single | Function::Arm)) || !ctx.input(|n| n.pointer.primary_down() && n.focused) || !v[i].manual && !v[i].panel)
        {
            end_jog(&mut self.bus.lock().slaves[i].device);
            self.jogging = None;
        }

        egui::Panel::top("header").show(ui, |ui| {
            ui.add_space(4.0);
            self.header(ui, &v, g.as_ref(), master, frames);
            hazard(ui);
        });
        if let Some((text, since)) = &self.notice {
            let mut hide = since.elapsed() > Duration::from_secs(12);
            egui::Panel::top("notice").show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        hide |= ui.button("Đóng").clicked();
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true), |ui| ui.label(text));
                    });
                });
            });
            if hide {
                self.notice = None;
            }
        }
        if self.function.is_none() {
            egui::CentralPanel::default().show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.chooser(ui));
            });
        } else if let Some(g) = &g {
            egui::Panel::right("details").resizable(false).exact_size(370.0).show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.function {
                    Some(Function::Arm) => self.arm_details(ui, &v, g, master),
                    _ => self.group_details(ui, &v, g, master),
                });
            });
            egui::CentralPanel::default().show(ui, |ui| match self.function {
                Some(Function::Robot) => self.robot(ui, &v, g),
                Some(Function::Arm) => self.arm(ui, &v, g),
                _ => self.plane(ui, &v, g),
            });
        } else if self.function == Some(Function::Pallet) {
            self.pallet(ui, &v, master);
        } else if self.function == Some(Function::Pick) {
            self.pick(ui, &v);
        } else if self.function.is_some_and(Function::is_machine) {
            self.cell(ui, &v);
        } else {
            if let Some(a) = v.get(self.work.selected) {
                egui::Panel::bottom("charts").resizable(false).exact_size(250.0).show(ui, |ui| self.charts(ui, a));
                egui::Panel::right("details").resizable(false).exact_size(370.0).show(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.details(ui, a, master));
                });
            }
            egui::CentralPanel::default().show(ui, |ui| self.axis_list(ui, &v, master));
        }
        self.dialogs(&ctx);
        self.remember_window(&ctx);
        if self.saved_at.elapsed() > Duration::from_secs(1) {
            self.save();
        }
        ctx.request_repaint_after(Duration::from_millis(16));
    }
}

/// The parameters of a joint, with its limits as angles.
fn joint_form(ui: &mut Ui, cfg: &mut AxisConfig) {
    let mut lo = -cfg.zero_mm;
    let mut hi = cfg.stroke_mm + lo;
    let mut start = cfg.start_position_mm + lo;
    egui::Grid::new("joint").num_columns(2).spacing([24.0, 7.0]).show(ui, |ui| {
        ui.label("Tên");
        ui.text_edit_singleline(&mut cfg.name);
        ui.end_row();
        for (label, v, unit, speed) in [
            ("Góc nhỏ nhất", &mut lo, "°", 1.0),
            ("Góc lớn nhất", &mut hi, "°", 1.0),
            ("Góc ban đầu", &mut start, "°", 1.0),
            ("Độ phân giải", &mut cfg.counts_per_mm, " xung/độ", 10.0),
            ("Tốc độ tối đa", &mut cfg.max_velocity_mm_s, " °/s", 1.0),
            ("Gia tốc tối đa", &mut cfg.max_acceleration_mm_s2, " °/s²", 10.0),
        ] {
            ui.label(label);
            ui.add(egui::DragValue::new(v).speed(speed).max_decimals(3).suffix(unit));
            ui.end_row();
        }
    });
    cfg.zero_mm = 0.0 - lo;
    cfg.stroke_mm = hi - lo;
    cfg.start_position_mm = start - lo;
}

fn end_jog(d: &mut drive::Drive) {
    d.manual_stop();
    d.hold_button(Button::JogNeg, false);
    d.hold_button(Button::JogPos, false);
}

/// Every panel channel with the variable that the sample project maps to it.
const VARIABLES: [(&str, &str); 22] = [
    ("Cấp nguồn", "stLenh.bPower"),
    ("Dừng", "stLenh.bStop"),
    ("Jog lùi", "stLenh.bJogNeg"),
    ("Jog tiến", "stLenh.bJogPos"),
    ("Chạy tới vị trí", "stLenh.bMove"),
    ("Chạy lặp", "stLenh.bShuttle"),
    ("Về home", "stLenh.bHome"),
    ("Xóa lỗi", "stLenh.bReset"),
    ("Tốc độ", "stLenh.fVelocity"),
    ("Gia tốc", "stLenh.fAcceleration"),
    ("Vị trí tới", "stLenh.fTarget"),
    ("Điểm A", "stLenh.fPointA"),
    ("Điểm B", "stLenh.fPointB"),
    ("Thời gian nghỉ", "stLenh.fDwell"),
    ("Giới hạn dưới", "stLenh.fLowerLimit"),
    ("Giới hạn trên", "stLenh.fUpperLimit"),
    ("PLC báo: có nguồn", "stTrangThai.bPowered"),
    ("PLC báo: đang chạy", "stTrangThai.bBusy"),
    ("PLC báo: xong", "stTrangThai.bDone"),
    ("PLC báo: đã về home", "stTrangThai.bHomed"),
    ("PLC báo: lỗi", "stTrangThai.bError"),
    ("PLC báo: mã lỗi", "stTrangThai.nErrorID"),
];

/// One channel: its PDO entry, the button and the sample variable, the value.
type Row = (&'static sii::PdoEntry, (&'static str, &'static str), i64);

fn rows<D: Device>(
    d: &D,
    tx: &'static [sii::PdoEntry],
    rx: &'static [sii::PdoEntry],
    names: &'static [(&'static str, &'static str)],
) -> impl Iterator<Item = Row> {
    let entries = tx.iter().chain(rx).filter(|e| e.index != 0);
    entries.zip(names).map(|(e, n)| (e, *n, d.read(e.key()).map_or(0, |b| od::decode(e.index, &b))))
}

fn variable_table(ui: &mut Ui, rows: Vec<Row>) {
    let c = colors(ui);
    egui::Grid::new("variables").num_columns(5).striped(true).spacing([18.0, 3.0]).min_col_width(60.0).show(ui, |ui| {
        for h in ["Nút", "Kênh trong EtherCAT I/O Mapping", "Kiểu", "Biến mẫu", "Giá trị"] {
            ui.label(RichText::new(h).color(c.ink2));
        }
        ui.end_row();
        for (e, (button, variable), raw) in rows {
            let value = match e.type_name() {
                "BOOL" => if raw != 0 { "TRUE" } else { "FALSE" }.into(),
                "REAL" => format!("{:.3}", f32::from_bits(raw as u32)),
                _ => raw.to_string(),
            };
            ui.label(button);
            ui.label(e.name);
            ui.label(e.type_name());
            ui.label(variable);
            ui.label(value);
            ui.end_row();
        }
    });
}

/// A framed group of controls over the whole width.
fn group(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let c = colors(ui);
    egui::Frame::new().fill(c.surface).stroke(Stroke::new(1.0, c.rail)).corner_radius(2.0).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
}

/// Width of each of `n` controls that share the row evenly.
fn share(ui: &Ui, n: usize) -> f32 {
    ((ui.available_width() - ui.spacing().item_spacing.x * (n - 1) as f32) / n as f32).floor()
}

const ROW: f32 = 28.0;

/// One choice out of a few, as buttons of equal width. Outlined in yellow, not
/// filled, so that a filled button always means an action.
fn segments<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) {
    let c = colors(ui);
    let w = share(ui, options.len());
    ui.horizontal(|ui| {
        for &(v, text) in options {
            let on = *value == v;
            let mut b = egui::Button::new(RichText::new(text).color(if on { c.actual } else { c.ink2 }));
            if on {
                b = b.stroke(Stroke::new(1.5, c.actual));
            }
            if ui.add_sized([w, ROW], b).clicked() {
                *value = v;
            }
        }
    });
}

/// Number entries side by side, each under its label.
fn fields(ui: &mut Ui, list: Vec<(String, egui::DragValue<'_>)>) {
    let c = colors(ui);
    let w = share(ui, list.len());
    ui.horizontal(|ui| {
        for (label, entry) in list {
            ui.vertical(|ui| {
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(RichText::new(label).small().color(c.ink2));
                ui.add_sized([w, ROW], entry);
            });
        }
    });
}

/// The strip of slanted yellow and black bars under the header.
fn hazard(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    let p = ui.painter().with_clip_rect(r);
    p.rect_filled(r, 0.0, ON_PRIMARY);
    let mut x = r.left() - r.height();
    while x < r.right() {
        let bar = vec![pos2(x + 6.0, r.top()), pos2(x + 16.0, r.top()), pos2(x + 10.0, r.bottom()), pos2(x, r.bottom())];
        p.add(egui::Shape::convex_polygon(bar, PRIMARY, Stroke::NONE));
        x += 20.0;
    }
}

fn dot(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 5.0, color);
}

/// Cancel and confirm; returns true when confirmed.
fn buttons(ui: &mut Ui, confirm: &str, close: &mut bool) -> bool {
    let row = vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let primary = egui::Button::new(RichText::new(confirm).color(ON_PRIMARY)).fill(PRIMARY);
        let ok = ui.add(primary).clicked();
        *close |= ui.button("Hủy").clicked();
        ok
    })
    .inner
}

fn axis_card(ui: &mut Ui, v: &View, selected: bool) -> egui::Response {
    let c = colors(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 128.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let p = ui.painter_at(rect);
    let border = if selected { Stroke::new(1.5, c.actual) } else { Stroke::new(1.0, c.rail) };
    p.rect(rect, 2.0, c.surface, border, egui::StrokeKind::Inside);
    let r = rect.shrink2(vec2(14.0, 10.0));
    let small = FontId::proportional(12.0);

    let name = p.text(r.left_top(), Align2::LEFT_TOP, &v.cfg.name, semibold(15.0), c.ink);
    let (color, state) = state_text(v);
    p.circle_filled(pos2(name.right() + 18.0, name.center().y), 5.0, color);
    p.text(pos2(name.right() + 29.0, name.center().y), Align2::LEFT_CENTER, state, FontId::proportional(13.0), c.ink);
    let source = if v.manual {
        "Chạy tay".into()
    } else if !v.online {
        "PLC, mất cáp".into()
    } else {
        format!("PLC, {}", al_text(v.al))
    };
    p.text(r.right_top(), Align2::RIGHT_TOP, source, FontId::proportional(13.0), c.ink2);

    // The rail runs from one mechanical stop to the other.
    let rail = Rect::from_min_max(pos2(r.left() + 24.0, r.top() + 42.0), pos2(r.right() - 24.0, r.top() + 49.0));
    let full = v.cfg.stroke_mm + 2.0 * HARD_STOP;
    let x = |mm: f64| rail.left() + ((mm + HARD_STOP) / full).clamp(0.0, 1.0) as f32 * rail.width();
    p.rect_filled(rail.expand2(vec2(16.0, 0.0)), 3.0, c.rail);
    for side in [rail.left() - 21.0, rail.right() + 21.0] {
        p.rect_filled(Rect::from_center_size(pos2(side, rail.center().y), vec2(5.0, 24.0)), 2.0, c.ink2);
    }
    let mark = |mm: f64, text: &str, on: bool, align: Align2| {
        p.vline(x(mm), rail.bottom()..=rail.bottom() + 5.0, Stroke::new(1.5, if on { WARN } else { c.ink2 }));
        let font = if on { semibold(12.0) } else { small.clone() };
        p.text(pos2(x(mm), rail.bottom() + 6.0), align, text, font, if on { c.ink } else { c.ink2 });
    };
    mark(-OVERTRAVEL, "LS−", v.neg, Align2::RIGHT_TOP);
    mark(v.cfg.stroke_mm + OVERTRAVEL, "LS+", v.pos, Align2::LEFT_TOP);
    mark(v.cfg.home_switch_mm, "Home", v.home, Align2::CENTER_TOP);
    let car = Rect::from_center_size(pos2(x(v.machine), rail.top() - 5.0), vec2(30.0, 20.0));
    p.rect_filled(car, 3.0, if v.online { PRIMARY } else { c.ink2 });
    p.vline(car.center().x, car.bottom()..=rail.bottom(), Stroke::new(2.0, c.ink));
    if v.power == Power::Enabled {
        p.vline(x(v.target), car.top() - 5.0..=rail.bottom() + 3.0, Stroke::new(2.0, c.target));
    }

    // Two cards side by side leave less room for the numbers.
    let narrow = r.width() < 480.0;
    let size = if narrow { 14.0 } else { 17.0 };
    let at: &[f32] = match r.width() {
        w if w < 340.0 => &[0.0, 0.5], // room for position and velocity only
        _ if narrow => &[0.0, 0.25, 0.49, 0.79],
        _ => &[0.0, 0.25, 0.5, 0.75],
    };
    for (x, (value, unit)) in at.iter().zip([
        (format!("{:.3}", v.machine - v.offset), "mm"),
        (format!("{:.1}", v.vel), "mm/s"),
        (format!("{:.3}", v.err), "mm lệch"),
        (format!("{:.1}", v.torque), "% lực"),
    ]) {
        let value = if value.trim_start_matches(['-', '0', '.']).is_empty() { value.trim_start_matches('-').into() } else { value };
        let t = p.text(pos2(r.left() + r.width() * x, r.bottom()), Align2::LEFT_BOTTOM, value, semibold(size), c.ink);
        p.text(pos2(t.right() + 5.0, r.bottom() - 2.0), Align2::LEFT_BOTTOM, unit, small.clone(), c.ink2);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::esc::tests::{Plc, node};

    /// The real window without a screen: `frame` draws it, `click` uses the mouse.
    struct Window {
        app: App,
        ctx: egui::Context,
        plc: Plc,
        time: f64,
        texts: Vec<(String, Rect)>,
    }

    impl Window {
        fn open(f: Function) -> Window {
            let mut cfg = Config::default();
            while f == Function::Single && cfg.single.axes.len() < 2 {
                cfg.single.push(AxisConfig { name: cfg.single.free_name(), ..Default::default() });
            }
            for setup in [&mut cfg.single, &mut cfg.interpolation, &mut cfg.robot] {
                setup.axes.iter_mut().for_each(|a| a.start_position_mm = 100.0);
            }
            let ctx = egui::Context::default();
            style(&ctx);
            let work = cfg.setup(f).clone();
            let app = App {
                saved: cfg.clone(),
                saved_at: Instant::now(),
                lock: Err(()), // never writes the settings
                path: PathBuf::new(),
                function: Some(f),
                bus: Arc::new(Mutex::new(Bus::open(f, &work))),
                work,
                engine: None,
                trace: group::Trace::default(),
                jogging: None,
                dialog: None,
                notice: None,
                testing: None,
                cfg,
            };
            let mut w = Window { app, ctx, plc: Plc::new(), time: 0.0, texts: Vec::new() };
            w.frame(vec![]);
            w.frame(vec![]);
            w
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            fn texts(s: &egui::Shape, clip: Rect, out: &mut Vec<(String, Rect)>) {
                match s {
                    egui::Shape::Vec(l) => l.iter().for_each(|s| texts(s, clip, out)),
                    egui::Shape::Text(t) if clip.contains(t.visual_bounding_rect().center()) => out.push((t.galley.text().into(), t.visual_bounding_rect())),
                    _ => {}
                }
            }
            self.time += 0.02;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1100.0, 2000.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let app = &mut self.app;
            let mut frame = eframe::Frame::_new_kittest();
            let out = self.ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
            self.texts.clear();
            out.shapes.iter().for_each(|s| texts(&s.shape, s.clip_rect, &mut self.texts));
            out.drop_without_applying_deltas();
        }

        fn click(&mut self, at: egui::Pos2) {
            let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            self.frame(vec![egui::Event::PointerMoved(at)]);
            self.frame(vec![button(true)]);
            self.frame(vec![button(false)]);
            self.frame(vec![]);
        }

        fn press(&mut self, text: &str) {
            let Some((_, r)) = self.texts.iter().rev().find(|t| t.0 == text) else { panic!("no {text}: {:?}", self.texts) };
            self.click(r.center());
        }

        /// The network with a running program, for the first `n` slaves.
        fn plc_runs(&mut self, n: usize) {
            let mut b = self.app.bus.lock();
            for i in 0..n {
                node(&mut b, i).start(self.plc.t);
            }
            self.plc.run(&mut b, 0.5);
            b.last_frame = Some(Instant::now() + Duration::from_secs(3600));
        }
    }

    const FUNCTIONS: [Function; 11] = Function::ALL;

    /// Presses everything on the right side of the window except the simulated faults.
    #[test]
    fn no_button_moves_or_powers_a_drive_that_is_in_op() {
        for f in FUNCTIONS {
            for part in [false, true] {
                let mut w = Window::open(f);
                let all = w.app.bus.lock().len();
                let op = if part { 1 } else { all };
                w.plc_runs(op);
                w.frame(vec![]);
                let state = |w: &Window| w.app.bus.lock().slaves.iter().take(op).map(|s| (s.state, s.device.is_manual(), s.device.power, s.device.pos)).collect::<Vec<_>>();
                let before = state(&w);
                assert!(before.iter().all(|s| (s.0, s.1, s.2) == (esc::AL_OP, false, Power::Enabled)));
                let mut pressed = Vec::new();
                for round in 0..4 {
                    let list: Vec<_> = w.texts.iter().filter(|t| t.1.left() > 1100.0 - 370.0).cloned().collect();
                    for (text, r) in list {
                        let fault = ["Lỗi drive", "Đứt cáp", "Kẹt", "LS", "Touch"].iter().any(|x| text.starts_with(x));
                        // What has moved since the list was made gets its turn in the next round.
                        if fault || round > 0 && pressed.contains(&text) || !w.texts.iter().any(|t| t.0 == text && t.1 == r) {
                            continue;
                        }
                        let shown = w.texts.len();
                        w.click(r.center());
                        if w.app.dialog.is_none() && w.texts.len() + 3 < shown {
                            // That folded a section up; its buttons are wanted as well.
                            w.click(r.center());
                        }
                        w.app.dialog = None;
                        {
                            let mut b = w.app.bus.lock();
                            w.plc.run(&mut b, 0.05);
                        }
                        assert_eq!(state(&w), before, "{f:?}, only one in OP: {part}: {text}");
                        pressed.push(text);
                    }
                    w.frame(vec![]);
                }
                let wanted = if f.is_machine() { 40 } else { 12 };
                assert!(pressed.len() > wanted, "{f:?}: {pressed:?}");
            }
        }
    }

    #[test]
    fn the_window_gets_the_drives_when_the_plc_has_gone() {
        for f in FUNCTIONS {
            let mut w = Window::open(f);
            let all = w.app.bus.lock().len();
            w.plc_runs(all);
            w.plc.silence(&mut w.app.bus.lock(), 0.5);
            w.app.bus.lock().last_frame = None;
            w.frame(vec![]);
            w.frame(vec![]);
            if !f.is_machine() {
                w.press("Chạy tay");
            }
            w.press("Xóa lỗi");
            if f.is_machine() {
                // Each axis is reset and powered on its own there.
                w.app.bus.lock().slaves.iter_mut().for_each(|s| s.device.reset_fault());
            }
            w.press("Cấp nguồn");
            let b = w.app.bus.lock();
            let n = b.group.as_ref().map_or(if f == Function::Single { 1 } else { 3 }, |g| g.device.axes.len());
            assert!(b.slaves.iter().take(n).all(|s| s.device.is_manual() && s.device.power == Power::Enabled), "{f:?}: {:?}", b.slaves.iter().map(|s| (s.state, s.device.is_manual(), s.device.power)).collect::<Vec<_>>());
        }
    }

    /// The buttons that open these dialogs are locked while a PLC runs, but the
    /// PLC can come while one is open.
    #[test]
    fn an_open_dialog_does_not_take_a_slave_from_the_plc() {
        for f in [Function::Single, Function::Pair, Function::Robot, Function::Arm] {
            for (dialog, confirm) in [
                (Dialog::Edit { axis: Some(0), cfg: Config::default().setup(f).axes[0].clone(), error: String::new() }, "Lưu"),
                (Dialog::Edit { axis: None, cfg: AxisConfig { name: "mới".into(), ..Default::default() }, error: String::new() }, "Thêm"),
                (Dialog::Remove(0), "Xóa"),
            ] {
                if matches!(f, Function::Robot | Function::Arm) && confirm != "Lưu" {
                    continue;
                }
                let mut w = Window::open(f);
                let all = w.app.bus.lock().len();
                w.app.dialog = Some(dialog);
                w.plc_runs(all);
                w.frame(vec![]);
                w.frame(vec![]);
                w.press(confirm);
                {
                    let b = w.app.bus.lock();
                    assert_eq!(b.len(), all, "{f:?} {confirm}");
                    assert!(b.slaves.iter().all(|s| s.state == esc::AL_OP), "{f:?} {confirm}");
                }
                // The entries are kept, and count once the PLC has stopped.
                w.app.bus.lock().last_frame = None;
                assert!(w.app.dialog.is_some(), "{f:?} {confirm}");
                w.frame(vec![]);
                w.press(confirm);
                assert!(w.app.dialog.is_none(), "{f:?} {confirm}");
            }
        }
    }

    /// A jog that began by hand ends when the PLC comes. The PLC must not get it
    /// just because the mouse button is still down when the drive has power again.
    #[test]
    fn a_jog_held_through_the_hand_over_does_not_reach_the_plc() {
        for (f, text) in [(Function::Single, "+  Giữ để tiến"), (Function::Arm, "+"), (Function::Pallet, "+  Giữ để tiến"), (Function::Pick, "+  Giữ để tiến"), (Function::Sorter, "+  Giữ để tiến")] {
            for start_in_op in [false, true] {
                let mut w = Window::open(f);
                let all = w.app.bus.lock().len();
                if start_in_op {
                    w.plc_runs(all);
                } else {
                    w.app.bus.lock().pallet.iter_mut().for_each(|s| s.device.set_auto(false));
                    w.app.bus.lock().pick.iter_mut().for_each(|s| s.device.set_auto(false));
                    w.app.bus.lock().cell.iter_mut().for_each(|s| s.device.set_auto(false));
                    w.app.bus.lock().slaves.iter_mut().for_each(|s| {
                        s.device.set_manual(true);
                        s.device.manual_power(true);
                    });
                }
                w.frame(vec![]);
                w.frame(vec![]);
                let find = |w: &Window| w.texts.iter().find(|t| t.0 == text).unwrap().1.center();
                let at = find(&w);
                let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
                let seen = |w: &Window| w.app.bus.lock().slaves[0].device.is_pressed(Button::JogPos);
                w.frame(vec![egui::Event::PointerMoved(at)]);
                w.frame(vec![button(at, true)]);
                w.frame(vec![]);
                assert_eq!(w.app.jogging, Some(0), "{f:?}");
                assert_eq!(seen(&w), start_in_op, "{f:?}");
                // Cold start, or a warm reset of the PLC that already has the jog.
                w.plc.silence(&mut w.app.bus.lock(), 0.5);
                w.frame(vec![]);
                for i in 0..all {
                    node(&mut w.app.bus.lock(), i).start(w.plc.t);
                }
                w.frame(vec![]);
                w.plc.run(&mut w.app.bus.lock(), 0.5);
                for _ in 0..5 {
                    w.frame(vec![]);
                    assert!(!seen(&w), "{f:?}, first press in OP: {start_in_op}");
                }
                w.frame(vec![button(at, false)]);
                let at = find(&w); // the view of the PLC has other lines above it
                w.frame(vec![egui::Event::PointerMoved(at)]);
                w.frame(vec![button(at, true)]);
                w.frame(vec![]);
                assert!(seen(&w), "{f:?}: a new press counts");
                w.frame(vec![button(at, false)]);
                assert!(!seen(&w), "{f:?}");
            }
        }
    }
}
