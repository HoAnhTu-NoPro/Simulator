//! The picture and the panel of any machine that `cell::SPECS` describes.

use super::pallet::{Canvas, Rate, Run, Signals, chosen, counter_line, crash_bar, links, move_view, part_names, run_panel, section, signal_list, station_boxes, variable_rows};
use super::robot::Camera;
use super::*;
use crate::cell::{Cell, ERR_CRASH, PANEL_IN, PANEL_OUT, LAMPS, Shown, Spec, Status, kind};
use crate::path::Point;
use crate::station::Source;

/// What the window remembers of the picture between two frames.
struct Picture {
    canvas: Canvas,
    /// Point in the middle of the picture.
    focus: Point,
    names: bool,
    made: Rate,
}

type Shared = Arc<Mutex<Picture>>;

/// What the picture and the panel show of the machine, copied once per frame.
struct State {
    cell: Cell,
    source: Source,
    shown: Shown,
    status: Status,
    /// Operator panel and I/O modules, see `links`.
    links: Vec<(bool, u8)>,
}

impl State {
    fn spec(&self) -> &'static Spec {
        self.cell.spec
    }
}

impl App {
    /// Fills everything below the header.
    pub fn cell(&mut self, ui: &mut Ui, v: &[View]) {
        let state = {
            let bus = self.bus.lock();
            let Some(s) = &bus.cell else { return };
            let d = &s.device;
            let links = links(&bus);
            let shown = Shown {
                axes: std::array::from_fn(|i| v.get(i).map_or(0.0, |a| a.machine - a.offset)),
                inputs: d.inputs(),
                outputs: d.outputs(),
                recipe: d.recipe.clone(),
                dark: ui.visuals().dark_mode,
                modules: links.iter().skip(1).map(|l| (l.0, l.1 == esc::AL_OP)).collect(),
            };
            State { cell: d.machine.copy(), source: d.source(), shown, status: d.status(), links }
        };
        egui::Panel::right("details").resizable(false).exact_size(370.0).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.cell_details(ui, v, &state));
        });
        egui::CentralPanel::default().show(ui, |ui| self.cell_view(ui, &state));
    }

    fn cell_view(&mut self, ui: &mut Ui, s: &State) {
        let c = colors(ui);
        let spec = s.spec();
        let settings = self.work.cell.get_or_insert_default();
        let (_, first, whole) = spec.views[0];
        let view = settings.camera.get_or_insert(first);
        let new = || Arc::new(Mutex::new(Picture { canvas: Canvas::new(), focus: whole, names: false, made: Rate::default() }));
        let shared: Shared = ui.data_mut(|d| d.get_temp_mut_or_insert_with(egui::Id::unique(spec.id), new).clone());
        let picture = &mut *shared.lock();

        let wide = ui.available_width() > 700.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            for (text, camera, focus) in spec.views {
                if ui.button(*text).on_hover_text("Kéo chuột trái để xoay, chuột phải để dời hình, lăn chuột để phóng to").clicked() {
                    (*view, picture.focus) = (*camera, *focus);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.checkbox(&mut picture.names, "Tên bộ phận");
            });
        });

        let rows = spec.stations.len().div_ceil(2);
        let height = (ui.available_height() - 42.0 - 62.0 * rows as f32).max(200.0);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        let [w, h] = spec.size;
        let fit = |zoom: f32| (rect.width() as f64 / w).min(rect.height() as f64 / h) * zoom as f64;
        move_view(ui, &response, view, &mut picture.focus, spec.bounds, fit);
        let camera = Camera::look([view[0], view[1]], rect, picture.focus, fit(view[2]));
        picture.canvas.draw(ui, rect, &camera, s.shown.dark, |scene| s.cell.machine.draw(scene, &s.shown));
        if let Some(texture) = &picture.canvas.texture {
            egui::Image::new((texture.id(), rect.size())).paint_at(ui, rect);
        }
        let p = ui.painter().with_clip_rect(rect);
        p.rect_stroke(rect, 0.0, Stroke::new(1.0, c.rail), egui::StrokeKind::Inside);
        if picture.names {
            part_names(&p, rect, &camera, s.cell.machine.names(&s.shown), &c);
        }
        if let Some(crash) = s.cell.machine.crash()
            && crash_bar(ui, rect, crash, spec.clear, wide)
            && let Some(p) = &mut self.bus.lock().cell
        {
            p.device.machine.clear();
        }

        ui.add_space(2.0);
        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
        let rate = picture.made.count(ui.input(|i| i.time), s.cell.machine.made());
        let mut counters: Vec<_> = spec.counters.iter().zip(&s.status.counters).map(|(c, n)| (c.name, n.to_string())).collect();
        counters.push((spec.rate, rate.map_or("0".into(), |r| format!("{r:.1}"))));
        counter_line(ui, &counters);
        let steps: Vec<_> = spec.stations.iter().zip(&s.status.steps).map(|(l, &n)| (l.name, n != 0, (l.text)(n))).collect();
        station_boxes(ui, &steps, s.status.running, s.source == Source::Manual, 2);
    }

    fn cell_details(&mut self, ui: &mut Ui, v: &[View], s: &State) {
        self.cell_run(ui, v, s);
        let mut titles: Vec<&str> = Vec::new();
        for e in s.spec().entries {
            if !titles.contains(&e.section) {
                titles.push(e.section);
            }
        }
        for t in titles {
            section(ui, t, true, |ui| self.cell_settings(ui, s, t));
        }
        section(ui, "Trục servo", true, |ui| self.axis_section(ui, v, s.source));
        section(ui, "Tín hiệu I/O", false, |ui| self.cell_signals(ui, s));
        section(ui, "Giả lập sự cố", false, |ui| self.cell_faults(ui, v, s));
        if ui.add_sized([ui.available_width(), ROW], egui::Button::new("Bảng gán biến PLC")).clicked() {
            self.dialog = Some(Dialog::Variables { group: true });
        }
    }

    fn cell_run(&mut self, ui: &mut Ui, v: &[View], s: &State) {
        let crashed = s.cell.machine.crash().is_some();
        let (color, text): (_, String) = match s.status.error {
            _ if crashed => (CRITICAL, "Máy bị va chạm. Hãy bấm Dọn máy.".into()),
            _ if s.cell.estop => (CRITICAL, "Đang dừng khẩn cấp".into()),
            ERR_CRASH => (CRITICAL, "Đã dọn máy".into()),
            e if e != 0 => (CRITICAL, format!("Lỗi {e}: {}", s.cell.error_text(e))),
            _ if s.source == Source::Manual => (Color32::GRAY, "Chạy tay từng bộ phận ở phần tín hiệu ra và trục servo".into()),
            _ if s.status.running => (GOOD, "Đang chạy".into()),
            _ if s.source == Source::Plc => (Color32::GRAY, "PLC đang dừng máy".into()),
            _ => (Color32::GRAY, "Đang dừng. Bấm Chạy để bắt đầu.".into()),
        };
        let mut bus = self.bus.lock();
        let Bus { slaves, cell: Some(station), .. } = &mut *bus else { return };
        let station = &mut station.device;
        let run = Run { source: s.source, crashed, estop: s.cell.estop, error: s.status.error, color, text, clear: s.spec().clear };
        let pressed = run_panel(ui, station, slaves, v, run);
        if pressed.estop {
            station.machine.estop ^= true;
        }
        if pressed.clear {
            station.machine.clear();
        }
        if s.spec().actions.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for (k, (text, hint)) in s.spec().actions.iter().enumerate() {
                if ui.button(*text).on_hover_text(*hint).clicked() {
                    station.machine.machine.act(k);
                }
            }
        });
    }

    /// Two settings in each row.
    fn cell_settings(&mut self, ui: &mut Ui, s: &State, title: &str) {
        let spec = s.spec();
        let values = &mut self.work.cell.get_or_insert_default().values;
        let mut list: Vec<_> = spec.entries.iter().filter(|e| e.section == title).map(|e| (e, values.get(e.var).copied().unwrap_or(e.default))).collect();
        for pair in list.chunks_mut(2) {
            let mut row: Vec<(String, egui::DragValue<'_>)> = Vec::new();
            for (e, x) in pair.iter_mut() {
                let (lo, hi) = e.range;
                let speed = ((hi - lo) / 600.0).max(0.2 * 0.1f64.powi(e.digits as i32));
                row.push((e.label.into(), egui::DragValue::new(x).range(lo..=hi).speed(speed).max_decimals(e.digits).suffix(e.unit)));
            }
            fields(ui, row);
        }
        if list.iter().any(|(e, _)| e.teach.is_some()) {
            ui.horizontal_wrapped(|ui| {
                for (e, x) in &mut list {
                    let Some(axis) = e.teach else { continue };
                    let b = egui::Button::new(format!("Lấy {}", e.label));
                    let hint = format!("Ghi vị trí đang đứng của trục {}", spec.axes[axis].name);
                    if ui.add_enabled(s.source == Source::Manual, b).on_hover_text(hint).on_disabled_hover_text("Chọn Tay rồi chạy trục tới điểm cần dạy").clicked() {
                        *x = ((s.shown.axes[axis] * 10.0).round() / 10.0).clamp(e.range.0, e.range.1);
                    }
                }
            });
        }
        for (e, x) in list {
            // Whole numbers have no fraction even while they are dragged.
            let step = 10f64.powi(e.digits as i32);
            let x = (x * step).round() / step;
            if x != values.get(e.var).copied().unwrap_or(e.default) {
                values.insert(e.var.into(), x);
            }
        }
    }

    fn cell_signals(&mut self, ui: &mut Ui, s: &State) {
        let (spec, shown) = (s.spec(), &s.shown);
        let panel = Signals {
            title: ["Tủ điều khiển", spec.slave],
            inputs: (1..).zip(&PANEL_IN).map(|(n, w)| (w.name, shown.inputs.get(n))).collect(),
            outputs: LAMPS.into_iter().zip(&PANEL_OUT).map(|(n, w)| (w.name, shown.outputs.get(n))).collect(),
        };
        let modules = spec.modules.iter().map(|m| Signals {
            title: [m.place, m.name],
            inputs: m.inputs.iter().map(|&n| (spec.input(n).name, shown.inputs.get(n))).collect(),
            outputs: m.outputs.iter().map(|&n| (spec.output(n).name, shown.outputs.get(n))).collect(),
        });
        let k = kind(spec);
        let stations = std::iter::once(panel).chain(modules).collect();
        if let Some((k, n)) = signal_list(ui, stations, &s.links, s.source == Source::Manual, [k.tx[0].3, k.rx[0].3])
            && let Some(p) = &mut self.bus.lock().cell
        {
            let o = if k == 0 { LAMPS[n] } else { spec.modules[k - 1].outputs[n] };
            p.device.switch(o, !shown.outputs.get(o));
        }
    }

    fn cell_faults(&mut self, ui: &mut Ui, v: &[View], s: &State) {
        let mut lock = self.bus.lock();
        let bus = &mut *lock;
        let end = bus.len();
        let Some(station) = &mut bus.cell else { return };
        let faults = station.device.machine.machine.faults();
        ui.horizontal_wrapped(|ui| {
            for (k, (text, hint)) in s.spec().faults.iter().enumerate() {
                let on = *faults >> k & 1 != 0;
                if ui.add(egui::Button::new(*text).selected(on)).on_hover_text(*hint).clicked() {
                    *faults ^= 1 << k;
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
            for (k, m) in s.spec().modules.iter().enumerate() {
                let online = s.links[k + 1].0;
                if ui.add(egui::Button::new(format!("Đứt cáp trước {}", m.name)).selected(!online)).on_hover_text(m.place).clicked() {
                    bus.set_online(if online { v.len() + 1 + k } else { end });
                }
            }
        });
    }
}

/// Heading, slave and rows of the table for the chosen slave.
pub fn variables(ui: &Ui, bus: &Bus) -> Option<(String, String, Vec<Row>)> {
    let device = &bus.cell.as_ref()?.device;
    let spec = device.machine.spec;
    // The table wants texts that live as long as the program; there are few.
    static NAMES: std::sync::OnceLock<Mutex<std::collections::HashSet<&'static str>>> = std::sync::OnceLock::new();
    let keep = |t: String| -> &'static str {
        let mut all = NAMES.get_or_init(Default::default).lock();
        if let Some(old) = all.get(t.as_str()) {
            return old;
        }
        let t: &'static str = t.leak();
        all.insert(t);
        t
    };
    let full = |rest: String| keep(format!("GVL_{}.{rest}", spec.tag));
    let names = spec.panel_variables().into_iter().map(|(name, var)| (name, full(var))).collect();
    let modules = spec.modules.iter().map(|m| {
        let inputs = m.inputs.iter().map(|&n| spec.input(n)).map(|w| (w.name, full(format!("stVao.b{}", w.var)))).collect();
        let outputs = m.outputs.iter().map(|&n| spec.output(n)).map(|w| (w.name, full(format!("stRa.b{}", w.var)))).collect();
        (m.name, m.place, [inputs, outputs])
    });
    let k = kind(spec);
    variable_rows(chosen(ui), bus, device, spec.slave, [k.tx[0].3, k.rx[0].3], names, modules.collect())
}

/// Pictures for the ones who build machines: draws `cell` as the window would.
#[cfg(test)]
pub fn picture(cell: &Cell, shown: &Shown, view: usize, [w, h]: [usize; 2]) -> egui::ColorImage {
    use super::pallet::{raster::Raster, scene};
    let (_, [yaw, pitch, zoom], focus) = cell.spec.views[view];
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(w as f32, h as f32));
    let fit = (w as f64 / cell.spec.size[0]).min(h as f64 / cell.spec.size[1]) * zoom as f64;
    let camera = Camera::look([yaw, pitch], rect, focus, fit);
    let mut s = Scene::new(&camera, [0.0, 0.0], 2.0, Vec::new());
    cell.machine.draw(&mut s, shown);
    Raster::new().draw(&s.sides, [w, h], 2, scene::ground(shown.dark))
}
