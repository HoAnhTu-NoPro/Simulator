//! The views in which axes move together: the path and its commands on the
//! right for both, and the plane of two axes. `robot` draws the three axes,
//! `arm` the one with six joints.

use super::*;
use crate::arm::Arm;
use crate::config::{Form, PathEntries};
use crate::device::set_entries;
use crate::group::{Button as Cmd, Group};
use crate::path::{Path, PathError, Point, Shape};
use egui_plot::{AxisHints, PlotPoint, PlotTransform};

/// What the window shows of the group, copied out of the bus once per frame.
pub struct GroupView {
    pub axes: Vec<usize>,
    pub al: u8,
    pub online: bool,
    al_code: u16,
    pub running: bool,
    outcome: Option<Result<(), PathError>>,
    /// Ready, busy, done, error, as the PLC program reports them.
    pub plc: [bool; 4],
    plc_error: i64,
}

pub fn view(bus: &Bus) -> Option<GroupView> {
    let s = bus.group.as_ref()?;
    let p = &s.device;
    Some(GroupView {
        axes: p.axes.clone(),
        al: s.state,
        online: bus.online == bus.len(),
        al_code: s.al_code(),
        running: p.run.is_some(),
        outcome: p.outcome,
        plc: [1, 2, 3, 4].map(|i| p.od().val(0x2010, i) != 0),
        plc_error: p.od().val(0x2011, 0),
    })
}

/// The path that the entries describe for two axes, or for the robot.
pub fn shape(e: &PathEntries, robot: bool) -> Shape {
    let to = if robot { e.target } else { [e.target[0], e.target[1], 0.0] };
    match e.form {
        Form::Line => Shape::Line { to },
        Form::Arc | Form::Circle if robot => Shape::Through { via: e.via, to, full: e.form == Form::Circle },
        Form::Arc => Shape::Arc { to, radius: e.radius, clockwise: e.clockwise, large: e.large },
        Form::Circle => Shape::Circle { center: e.center, clockwise: e.clockwise },
    }
}

/// What the picture shows of the last motion.
#[derive(Default)]
pub struct Trace {
    pub points: Vec<Point>,
    /// Time of the last sample in the trace.
    seen: f64,
    offset: Vec<f64>,
    /// The path that was started last.
    pub started: Vec<Point>,
}

impl Trace {
    pub fn clear(&mut self) {
        self.points.clear();
        self.started.clear();
    }

    /// Adds what the axes recorded since the last call.
    pub fn record(&mut self, bus: &Bus, arm: Option<&Arm>) {
        const MOST: usize = 20_000;
        let Some(g) = &bus.group else { return };
        let axes: Vec<_> = g.device.axes.iter().map(|&i| &bus.slaves[i]).collect();
        let offset: Vec<f64> = axes.iter().map(|a| a.device.offset).collect();
        let first = &axes[0].history;
        if self.offset.is_empty() {
            self.offset = offset;
        } else if offset != self.offset {
            self.offset = offset; // homing moved the zero, so the old points are void
            self.clear();
            self.seen = first.back().map_or(self.seen, |s| s.t);
        }
        // All histories get their samples at the same instants, counted from
        // the zero of each axis. A replaced axis starts with an empty one.
        let n = first.iter().rev().take_while(|s| s.t > self.seen).count();
        let n = axes.iter().map(|a| a.history.len()).fold(n, usize::min);
        for back in (1..=n).rev() {
            let at = |i: usize| axes.get(i).map_or(0.0, |a| a.history[a.history.len() - back].pos);
            let q = arm.map_or_else(|| [0, 1, 2].map(at), |arm| arm.links(&[0, 1, 2, 3, 4, 5].map(at)).tip);
            if self.points.last().is_none_or(|l| (l[0] - q[0]).hypot(l[1] - q[1]).hypot(l[2] - q[2]) > 0.02) {
                self.points.push(q);
            }
        }
        self.seen = first.back().map_or(self.seen, |s| s.t);
        if self.points.len() > MOST {
            self.points.drain(..MOST / 10);
        }
    }
}

pub fn short(name: &str) -> &str {
    name.trim_start_matches("Trục ")
}

fn place(x: &mut f64, (lo, hi): (f64, f64)) -> egui::DragValue<'_> {
    egui::DragValue::new(x).range(lo..=hi).speed(1.0).max_decimals(3).suffix(" mm")
}

/// Draws both axes as a machine seen from above: the first axis is the fixed
/// rail at the bottom, and its carriage carries the rail of the second.
fn machine(p: &egui::Painter, c: &Colors, t: &PlotTransform, axes: [&View; 2], at: [f64; 2], base: f64) {
    let px = |x: f64, y: f64| t.position_from_point(&PlotPoint::new(x, y));
    let small = FontId::proportional(12.0);
    let car = |v: &View| match v.power {
        Power::Fault => CRITICAL,
        _ if v.online => PRIMARY,
        _ => c.ink2,
    };
    for (k, v) in axes.into_iter().enumerate() {
        // `along` runs in mm from the zero of this axis, `side` in pixels across the rail.
        let spot = |along: f64, side: f32| match k {
            0 => px(along, base) + vec2(0.0, side),
            _ => px(at[0], along) + vec2(side, 0.0),
        };
        let bar = |from: f64, to: f64, half: f32| Rect::from_two_pos(spot(from, -half), spot(to, half));
        let end = v.cfg.stroke_mm - v.offset;
        let (lo, hi) = (-HARD_STOP - v.offset, end + HARD_STOP);
        let foot = if k == 0 { lo } else { base };
        p.rect(bar(foot, hi, 5.0), 2.0, c.rail, Stroke::new(1.0, c.ink2), egui::StrokeKind::Inside);
        for stop in [lo, hi] {
            p.line_segment([spot(stop, -10.0), spot(stop, 10.0)], Stroke::new(4.0, c.ink2));
        }
        for (mm, on) in [(-OVERTRAVEL - v.offset, v.neg), (v.cfg.home_switch_mm - v.offset, v.home), (end + OVERTRAVEL, v.pos)] {
            p.circle(spot(mm, 11.0), 3.5, if on { WARN } else { c.surface }, Stroke::new(1.5, if on { WARN } else { c.ink2 }));
        }
        let home = spot(v.cfg.home_switch_mm - v.offset, 18.0);
        let align = if k == 0 { Align2::CENTER_TOP } else { Align2::LEFT_CENTER };
        p.text(home, align, "Home", small.clone(), c.ink2);
    }
    // The carriages come last, so that the second rail sits under the first carriage.
    let [a, b] = axes;
    let border = Stroke::new(1.0, c.ink);
    let (first, second) = (px(at[0], base), px(at[0], at[1]));
    p.rect(Rect::from_center_size(first, vec2(40.0, 26.0)), 4.0, car(a), border, egui::StrokeKind::Inside);
    p.text(first, Align2::CENTER_CENTER, short(&a.cfg.name), semibold(13.0), ON_PRIMARY);
    p.rect(Rect::from_center_size(second, vec2(30.0, 30.0)), 4.0, car(b), border, egui::StrokeKind::Inside);
    p.text(second - vec2(20.0, 0.0), Align2::RIGHT_CENTER, short(&b.cfg.name), semibold(13.0), c.ink);
}

/// One line about the group: what it does, or what it is waiting for. `names`
/// are the words for the axes and the name of the panel slave.
pub fn joint_state(ui: &mut Ui, all: &[&View], g: &GroupView, manual: bool, usable: bool, problem: &str, (trio, slave): (&str, &str)) {
    let on = all.iter().all(|a| a.power == Power::Enabled);
    let homing = all.iter().any(|a| a.homing);
    let [ready, plc_busy, done, error] = g.plc;
    let (color, text) = if manual {
        match g.outcome {
            _ if g.running => (GOOD, "Đang chạy".into()),
            _ if homing => (GOOD, "Đang về home".into()),
            _ if all.iter().any(|a| a.home_failed) => (CRITICAL, "Không tìm thấy cảm biến home".into()),
            Some(Err(e)) => (CRITICAL, e.text().into()),
            _ if !on => (Color32::GRAY, format!("Hãy cấp nguồn cho {trio}")),
            _ if !problem.is_empty() => (WARN, problem.into()),
            Some(Ok(())) => (GOOD, "Đã chạy xong".into()),
            None => (Color32::GRAY, "Sẵn sàng".into()),
        }
    } else if !usable {
        (Color32::GRAY, format!("Chờ slave {} và {trio} lên OP", slave))
    } else {
        match PathError::ALL.into_iter().find(|e| *e as i64 == g.plc_error) {
            Some(e) if error => (CRITICAL, format!("PLC báo lỗi {}: {}", g.plc_error, e.text())),
            _ if error => (CRITICAL, format!("PLC báo lỗi, mã {}", g.plc_error)),
            _ if plc_busy => (GOOD, "PLC đang chạy nội suy".into()),
            _ if on && !problem.is_empty() => (WARN, problem.into()),
            _ if done => (GOOD, "PLC đã chạy xong".into()),
            _ if ready => (Color32::GRAY, "PLC đang chờ lệnh".into()),
            _ => (Color32::GRAY, format!("PLC chưa sẵn sàng. Hãy cấp nguồn cho {trio}.")),
        }
    };
    group(ui, |ui| {
        ui.horizontal(|ui| {
            dot(ui, color);
            ui.add(egui::Label::new(text).wrap());
        });
    });
}

/// Power, reset and stop for all axes of the group.
pub fn power_row(ui: &mut Ui, all: &[&View], g: &GroupView, manual: bool, usable: bool, bus: &mut Bus) {
    let on = all.iter().all(|a| a.power == Power::Enabled);
    let busy = g.running || g.plc[1];
    ui.add_enabled_ui(usable, |ui| {
        let w = share(ui, 3);
        ui.horizontal(|ui| {
            let fault = all.iter().any(|a| a.power == Power::Fault);
            let lit = if manual { on } else { all.iter().all(|a| a.pressed_power) };
            let power = if lit { egui::Button::new("Tắt nguồn") } else { egui::Button::new(RichText::new("Cấp nguồn").color(ON_PRIMARY)).fill(PRIMARY) };
            if ui.add_sized([w, ROW], power).clicked() {
                for &i in &g.axes {
                    let d = &mut bus.slaves[i].device;
                    if manual { d.manual_power(!lit) } else { d.hold_button(Button::Power, !lit) }
                }
            }
            ui.add_enabled_ui(fault || !manual, |ui| {
                if ui.add_sized([w, ROW], egui::Button::new("Xóa lỗi")).clicked() {
                    for &i in &g.axes {
                        let d = &mut bus.slaves[i].device;
                        if manual { d.reset_fault() } else { d.click_button(Button::Reset) }
                    }
                    if let Some(s) = &mut bus.group {
                        s.device.click_button(Cmd::Reset);
                        s.device.outcome = None;
                    }
                }
            });
            ui.add_enabled_ui(on, |ui| {
                let stop = egui::Button::new(RichText::new("Dừng").color(Color32::WHITE)).fill(CRITICAL);
                if ui.add_sized([w, ROW], stop).clicked() {
                    bus.stop_path();
                    for &i in g.axes.iter().filter(|_| !busy) {
                        let d = &mut bus.slaves[i].device;
                        if manual { d.manual_stop() } else { d.click_button(Button::Stop) }
                    }
                    if let Some(s) = &mut bus.group {
                        s.device.click_button(Cmd::Stop);
                    }
                }
            });
        });
    });
}

impl App {
    /// The row above the picture of the axes.
    pub fn legend(&mut self, ui: &mut Ui, busy: bool, speed: f64) {
        let c = colors(ui);
        ui.horizontal(|ui| {
            for (color, text) in [(c.actual, "Vết chạy thật"), (c.target, if busy { "Đường đang chạy" } else { "Đường sẽ chạy" })] {
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 14.0), Sense::hover());
                ui.painter().hline(r.x_range(), r.center().y, Stroke::new(2.0, color));
                ui.label(RichText::new(text).color(c.ink2));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Xóa vết").clicked() {
                    self.trace.points.clear();
                }
                ui.add_space(10.0);
                ui.label(RichText::new("mm/s trên đường chạy").color(c.ink2));
                ui.label(RichText::new(format!("{speed:.1}")).font(semibold(17.0)));
            });
        });
    }

    /// The path that runs, or else the one that the entries would start.
    pub fn planned(&mut self, from: Point, busy: bool) -> Vec<Point> {
        if busy {
            return self.trace.started.clone();
        }
        let shape = shape(self.work.path.get_or_insert_default(), self.function == Some(Function::Robot));
        Path::new(from, shape).map(|p| p.outline()).unwrap_or_default()
    }

    pub fn plane(&mut self, ui: &mut Ui, v: &[View], g: &GroupView) {
        let c = colors(ui);
        let [a, b] = [g.axes[0], g.axes[1]].map(|i| &v[i]);
        let limits = [a, b].map(|x| (-x.offset, x.cfg.stroke_mm - x.offset));
        let at = [a.machine - a.offset, b.machine - b.offset];
        let from = [a.target - a.offset, b.target - b.offset, 0.0];
        let busy = g.running || g.plc[1];
        self.legend(ui, busy, a.vel.hypot(b.vel));
        let planned = self.planned(from, busy);
        let [(x0, x1), (y0, y1)] = limits;
        let frame = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]];
        // The margin at the bottom is the place of the horizontal rail.
        let span = (x1 - x0).max(y1 - y0);
        let pad = span * 0.05;
        let base = y0 - HARD_STOP - span * 0.05;
        let shown = Plot::new("plane")
            .data_aspect(1.0)
            .height((ui.available_height() - 140.0).max(200.0))
            .allow_drag(false)
            .allow_zoom(false)
            .allow_scroll(false)
            .allow_boxed_zoom(false)
            .allow_axis_zoom_drag(false)
            .allow_double_click_reset(false)
            .show_background(false)
            .grid_color(c.rail)
            .custom_x_axes(vec![AxisHints::new_x().label(format!("{} (mm)", short(&a.cfg.name))).label_spacing(30.0..=60.0)])
            .y_axis_label(format!("{} (mm)", short(&b.cfg.name)))
            .label_formatter(|p| {
                let q = match p {
                    HoverPosition::NearDataPoint { position, .. } | HoverPosition::Elsewhere { position } => position,
                };
                Some(format!("{:.1}; {:.1} mm", q.x, q.y))
            })
            .show(ui, |p| {
                p.set_plot_bounds_x(x0 - pad * 1.4..=x1 + pad);
                p.set_plot_bounds_y(base - span * 0.075..=y1 + pad);
                p.line(Line::new("Hành trình", frame).color(c.ink2).width(1.0));
            });
        let painter = ui.painter().with_clip_rect(shown.response.rect);
        machine(&painter, &c, &shown.transform, [a, b], at, base);
        let px = |q: &Point| shown.transform.position_from_point(&PlotPoint::new(q[0], q[1]));
        painter.extend(egui::Shape::dashed_line(&planned.iter().map(px).collect::<Vec<_>>(), Stroke::new(2.0, c.target), 6.0, 4.0));
        painter.line(self.trace.points.iter().map(px).collect(), Stroke::new(2.0, c.actual));
        painter.circle(px(&[at[0], at[1], 0.0]), 5.0, c.ink, Stroke::new(2.0, c.surface));

        ui.add_space(4.0);
        ui.columns(2, |col| {
            axis_card(&mut col[0], a, false);
            axis_card(&mut col[1], b, false);
        });
    }

    /// Title, state of the panel slave, and who is in charge. Returns whether
    /// that is this window, and whether the commands below have a receiver.
    pub fn group_head(&mut self, ui: &mut Ui, all: &[&View], g: &GroupView, title: &str, slave: &str) -> (bool, bool) {
        let c = colors(ui);
        let manual = all.iter().all(|a| a.manual);
        ui.horizontal(|ui| {
            ui.set_min_height(ROW);
            ui.heading(title);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !manual {
                    let code = if g.al_code != 0 { format!(" (0x{:04X})", g.al_code) } else { String::new() };
                    let link = if g.online { al_text(g.al).to_string() + &code } else { "mất cáp".into() };
                    ui.label(RichText::new(format!("{slave}: {link}")).color(c.ink2));
                }
            });
        });
        let free = manual || all.iter().all(|a| a.al != esc::AL_OP);
        let mut to = manual;
        let r = ui.add_enabled_ui(free, |ui| segments(ui, &mut to, &[(false, "PLC điều khiển"), (true, "Chạy tay")]));
        r.response.on_disabled_hover_text("PLC đang điều khiển các trục này. Dừng PLC để chạy tay.");
        if to != manual {
            let mut bus = self.bus.lock();
            g.axes.iter().for_each(|&i| bus.slaves[i].device.set_manual(to));
        }
        // The PLC gets the commands once the panel and its drives are in OP.
        (manual, manual || g.al == esc::AL_OP && all.iter().all(|a| a.panel))
    }

    pub fn group_details(&mut self, ui: &mut Ui, v: &[View], g: &GroupView, master: bool) {
        let c = colors(ui);
        let robot = self.function == Some(Function::Robot);
        let all: Vec<&View> = g.axes.iter().map(|&i| &v[i]).collect();
        let names: Vec<&str> = all.iter().map(|a| short(&a.cfg.name)).collect();
        let busy = g.running || g.plc[1];
        let title = if robot { format!("Robot {}", names.join("-")) } else { format!("Nội suy {}", names.join(" và ")) };
        let (manual, usable) = self.group_head(ui, &all, g, &title, if robot { "AXISSIM-3D" } else { "AXISSIM-2D" });
        self.group_controls(ui, &all, g, manual, usable);

        let axes = [g.axes[0], g.axes[1]];
        let mut chosen = axes;
        egui::CollapsingHeader::new("Cài đặt trục và biến PLC").show_unindented(ui, |ui| {
            group(ui, |ui| {
                let w = share(ui, 2);
                if robot {
                    ui.label(RichText::new("Chiều dương của trục Z").small().color(c.ink2));
                    let p = self.work.path.get_or_insert_default();
                    segments(ui, &mut p.z_down, &[(true, "Hướng xuống"), (false, "Hướng lên")]);
                }
                ui.add_enabled_ui(!busy && !robot, |ui| {
                    if robot {
                        return;
                    }
                    ui.horizontal(|ui| {
                        for (k, label) in ["Trục ngang", "Trục đứng"].into_iter().enumerate() {
                            ui.vertical(|ui| {
                                ui.set_width(w);
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.label(RichText::new(label).small().color(c.ink2));
                                egui::ComboBox::from_id_salt(label).width(w).selected_text(short(&v[axes[k]].cfg.name)).show_ui(ui, |ui| {
                                    for (i, a) in v.iter().enumerate() {
                                        ui.selectable_value(&mut chosen[k], i, short(&a.cfg.name));
                                    }
                                });
                            });
                        }
                    });
                });
                ui.label(RichText::new("Sửa thông số trục").small().color(c.ink2));
                ui.horizontal_wrapped(|ui| {
                    for (i, a) in v.iter().enumerate() {
                        let r = ui.add_enabled(!master, egui::Button::new(short(&a.cfg.name)).min_size(vec2(40.0, ROW)));
                        if r.on_disabled_hover_text("Dừng PLC trước khi sửa trục").clicked() {
                            self.dialog = Some(Dialog::Edit { axis: Some(i), cfg: a.cfg.clone(), error: String::new() });
                        }
                    }
                    if !robot {
                        self.add_button(ui, master);
                    }
                });
                if ui.add_sized([ui.available_width(), ROW], egui::Button::new("Bảng gán biến PLC")).clicked() {
                    self.dialog = Some(Dialog::Variables { group: true });
                }
            });
        });
        if chosen != axes {
            if chosen[0] == chosen[1] {
                chosen = [axes[1], axes[0]]; // picking the other axis swaps them
            }
            self.work.pair = Some(chosen);
            self.bus.lock().set_group(&chosen);
            self.trace.clear();
            self.save();
        }
    }

    fn group_controls(&mut self, ui: &mut Ui, all: &[&View], g: &GroupView, manual: bool, usable: bool) {
        let p = self.work.path.get_or_insert_default();
        let trace = &mut self.trace;
        let robot = all.len() == 3;
        let limits: Vec<(f64, f64)> = all.iter().map(|a| (-a.offset, a.cfg.stroke_mm - a.offset)).collect();
        let names: Vec<&str> = all.iter().map(|a| short(&a.cfg.name)).collect();
        let from = [0, 1, 2].map(|i| all.get(i).map_or(0.0, |a| a.target - a.offset));
        let on = all.iter().all(|a| a.power == Power::Enabled);
        let busy = g.running || g.plc[1];
        let mut failed: Option<String> = None;
        let mut lock = self.bus.lock();
        let bus = &mut *lock;

        let homing = all.iter().any(|a| a.homing);
        let make = |p: &PathEntries| Path::new(from, shape(p, robot)).and_then(|q| if q.inside(&limits) { Ok(q) } else { Err(PathError::OutsideStroke) });
        let problem = match make(p) {
            // The most common reason for it: the robot has already been there.
            Err(PathError::NoCircle) if from == p.target => PathError::TooShort.text(),
            Err(e) => e.text(),
            Ok(_) => "",
        };
        let slave = if robot { "AXISSIM-3D" } else { "AXISSIM-2D" };
        joint_state(ui, all, g, manual, usable, problem, (if robot { "ba trục" } else { "hai trục" }, slave));
        power_row(ui, all, g, manual, usable, bus);

        let c = colors(ui);
        let most = |f: fn(&View) -> f64| all.iter().map(|a| f(a)).fold(f64::MAX, f64::min);
        ui.add_enabled_ui(usable, |ui| group(ui, |ui| {
            ui.label(RichText::new("Đường chạy").font(semibold(14.0)));
            segments(ui, &mut p.form, &[(Form::Line, "Thẳng"), (Form::Arc, "Cung tròn"), (Form::Circle, "Vòng tròn")]);
            if robot {
                let row = |ui: &mut Ui, what: &str, point: &mut Point| {
                    fields(ui, point.iter_mut().enumerate().map(|(i, x)| (format!("{what} {}", names[i]), place(x, limits[i]))).collect());
                };
                if p.form != Form::Line {
                    row(ui, if p.form == Form::Arc { "Đi qua" } else { "Điểm 2," }, &mut p.via);
                }
                row(ui, if p.form == Form::Circle { "Điểm 3," } else { "Đích" }, &mut p.target);
            } else {
                let kind = if p.form == Form::Circle { "Tâm" } else { "Đích" };
                let (x, y) = if p.form == Form::Circle {
                    let [x, y] = &mut p.center;
                    (x, y)
                } else {
                    let [x, y, _] = &mut p.target;
                    (x, y)
                };
                let mut row = vec![(format!("{kind} {}", names[0]), place(x, limits[0])), (format!("{kind} {}", names[1]), place(y, limits[1]))];
                if p.form == Form::Arc {
                    row.push(("Bán kính".into(), place(&mut p.radius, (0.1, 100_000.0))));
                }
                fields(ui, row);
                if p.form != Form::Line {
                    segments(ui, &mut p.clockwise, &[(false, "Ngược kim đồng hồ"), (true, "Cùng chiều")]);
                }
            }
            fields(ui, vec![
                ("Tốc độ".into(), egui::DragValue::new(&mut p.vel).range(0.1..=most(|a| a.cfg.max_velocity_mm_s)).speed(1.0).max_decimals(1).suffix(" mm/s")),
                ("Gia tốc".into(), egui::DragValue::new(&mut p.acc).range(1.0..=most(|a| a.cfg.max_acceleration_mm_s2) * 0.6).speed(10.0).max_decimals(0).suffix(" mm/s²")),
            ]);
            if p.form == Form::Arc && !robot {
                ui.checkbox(&mut p.large, "Lấy cung dài");
            }
            ui.horizontal(|ui| {
                ui.set_min_height(ROW);
                ui.checkbox(&mut p.repeat, "Chạy lặp lại");
                if p.repeat {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(egui::DragValue::new(&mut p.dwell).range(0.0..=60.0).speed(0.1).max_decimals(1).suffix(" s"));
                        ui.label(RichText::new("Nghỉ giữa hai lần").color(c.ink2));
                    });
                }
            });

            let plan = make(p);
            let start = egui::Button::new(RichText::new("Chạy").font(semibold(15.0)).color(ON_PRIMARY)).fill(PRIMARY);
            ui.add_enabled_ui(on && !busy && !homing && plan.is_ok(), |ui| {
                if ui.add_sized([ui.available_width(), 34.0], start).clicked() {
                    if manual {
                        failed = bus.start_path(shape(p, robot), p.vel, p.acc, p.dwell).err().map(|e| e.text().into());
                    } else if let Some(s) = &mut bus.group {
                        s.device.click_button(match p.form {
                            Form::Line => Cmd::Line,
                            Form::Arc => Cmd::Arc,
                            Form::Circle => Cmd::Circle,
                        });
                    }
                    trace.points.clear();
                    trace.started = plan.map(|q| q.outline()).unwrap_or_default();
                }
            });
        }));

        ui.add_enabled_ui(usable, |ui| group(ui, |ui| {
            ui.label(RichText::new("Về home").font(semibold(14.0)));
            ui.horizontal(|ui| {
                let name = HOME_METHODS.iter().find(|m| m.0 == p.home_method).map_or("", |m| m.1);
                let button = 100.0;
                let w = ui.available_width() - button - ui.spacing().item_spacing.x;
                egui::ComboBox::from_id_salt("home").width(w).selected_text(name).show_ui(ui, |ui| {
                    for (m, text) in HOME_METHODS {
                        ui.selectable_value(&mut p.home_method, m, text);
                    }
                });
                ui.add_enabled_ui(on && !busy && !homing, |ui| {
                    if ui.add_sized([button, ROW], egui::Button::new("Về home")).clicked() {
                        for &i in &g.axes {
                            let d = &mut bus.slaves[i].device;
                            if manual {
                                failed = failed.take().or(d.manual_home(p.home_method, p.vel, p.acc).err());
                            } else {
                                d.set_home_method(p.home_method);
                                d.click_button(Button::Home);
                            }
                        }
                    }
                });
            });
        }));

        if let Some(s) = &mut bus.group {
            let d = &mut s.device;
            for (b, on) in [(Cmd::Clockwise, p.clockwise), (Cmd::LargeArc, p.large), (Cmd::Repeat, p.repeat)] {
                d.hold_button(b, on);
            }
            if let Some(r) = &mut d.run {
                r.repeat = p.repeat;
            }
            let ([x, y, z], [i, j, k]) = (p.target, p.via);
            if robot {
                set_entries(d.od_mut(), &[p.vel, p.acc, x, y, z, i, j, k, p.dwell]);
            } else {
                set_entries(d.od_mut(), &[p.vel, p.acc, x, y, p.radius, p.center[0], p.center[1], p.dwell]);
            }
        }

        drop(lock);
        if let Some(e) = failed {
            self.say(e);
        }
    }
}

/// Every channel of the pair with the variable that the sample project maps to it.
const VARIABLES: [(&str, &str); 23] = [
    ("Chạy đường thẳng", "stLenhNoiSuy.bLine"),
    ("Chạy cung tròn", "stLenhNoiSuy.bArc"),
    ("Chạy vòng tròn", "stLenhNoiSuy.bCircle"),
    ("Dừng", "stLenhNoiSuy.bStop"),
    ("Xóa lỗi", "stLenhNoiSuy.bReset"),
    ("Cùng chiều kim đồng hồ", "stLenhNoiSuy.bClockwise"),
    ("Lấy cung dài", "stLenhNoiSuy.bLargeArc"),
    ("Lặp lại", "stLenhNoiSuy.bRepeat"),
    ("Số của trục ngang", "stLenhNoiSuy.nAxis1"),
    ("Số của trục đứng", "stLenhNoiSuy.nAxis2"),
    ("Tốc độ", "stLenhNoiSuy.fVelocity"),
    ("Gia tốc", "stLenhNoiSuy.fAcceleration"),
    ("Đích, trục ngang", "stLenhNoiSuy.fTarget1"),
    ("Đích, trục đứng", "stLenhNoiSuy.fTarget2"),
    ("Bán kính", "stLenhNoiSuy.fRadius"),
    ("Tâm, trục ngang", "stLenhNoiSuy.fCenter1"),
    ("Tâm, trục đứng", "stLenhNoiSuy.fCenter2"),
    ("Thời gian nghỉ", "stLenhNoiSuy.fDwell"),
    ("PLC báo: sẵn sàng", "stTrangThaiNoiSuy.bReady"),
    ("PLC báo: đang chạy", "stTrangThaiNoiSuy.bBusy"),
    ("PLC báo: xong", "stTrangThaiNoiSuy.bDone"),
    ("PLC báo: lỗi", "stTrangThaiNoiSuy.bError"),
    ("PLC báo: mã lỗi", "stTrangThaiNoiSuy.nErrorID"),
];

/// The same for the robot.
const ROBOT_VARIABLES: [(&str, &str); 20] = [
    ("Chạy đường thẳng", "stLenhRobot.bLine"),
    ("Chạy cung tròn", "stLenhRobot.bArc"),
    ("Chạy vòng tròn", "stLenhRobot.bCircle"),
    ("Dừng", "stLenhRobot.bStop"),
    ("Xóa lỗi", "stLenhRobot.bReset"),
    ("Lặp lại", "stLenhRobot.bRepeat"),
    ("Tốc độ", "stLenhRobot.fVelocity"),
    ("Gia tốc", "stLenhRobot.fAcceleration"),
    ("Đích X, hoặc điểm 3 của vòng tròn", "stLenhRobot.fTargetX"),
    ("Đích Y", "stLenhRobot.fTargetY"),
    ("Đích Z", "stLenhRobot.fTargetZ"),
    ("Điểm đi qua X, hoặc điểm 2", "stLenhRobot.fViaX"),
    ("Điểm đi qua Y", "stLenhRobot.fViaY"),
    ("Điểm đi qua Z", "stLenhRobot.fViaZ"),
    ("Thời gian nghỉ", "stLenhRobot.fDwell"),
    ("PLC báo: sẵn sàng", "stTrangThaiRobot.bReady"),
    ("PLC báo: đang chạy", "stTrangThaiRobot.bBusy"),
    ("PLC báo: xong", "stTrangThaiRobot.bDone"),
    ("PLC báo: lỗi", "stTrangThaiRobot.bError"),
    ("PLC báo: mã lỗi", "stTrangThaiRobot.nErrorID"),
];

/// The same for the arm.
const ARM_VARIABLES: [(&str, &str); 38] = [
    ("Chạy đường thẳng", "stLenhTayMay.bLine"),
    ("Chạy cung tròn", "stLenhTayMay.bArc"),
    ("Chạy vòng tròn", "stLenhTayMay.bCircle"),
    ("Dừng", "stLenhTayMay.bStop"),
    ("Xóa lỗi", "stLenhTayMay.bReset"),
    ("Chạy khớp", "stLenhTayMay.bJoint"),
    ("Lặp lại", "stLenhTayMay.bRepeat"),
    ("Tốc độ đầu dụng cụ", "stLenhTayMay.fVelocity"),
    ("Gia tốc đầu dụng cụ", "stLenhTayMay.fAcceleration"),
    ("Tốc độ khớp tối đa", "stLenhTayMay.fJointVelocity"),
    ("Gia tốc khớp tối đa", "stLenhTayMay.fJointAcceleration"),
    ("Đích J1", "stLenhTayMay.fTargetJ1"),
    ("Đích J2", "stLenhTayMay.fTargetJ2"),
    ("Đích J3", "stLenhTayMay.fTargetJ3"),
    ("Đích J4", "stLenhTayMay.fTargetJ4"),
    ("Đích J5", "stLenhTayMay.fTargetJ5"),
    ("Đích J6", "stLenhTayMay.fTargetJ6"),
    ("Đích X, hoặc điểm 3 của vòng tròn", "stLenhTayMay.fTargetX"),
    ("Đích Y", "stLenhTayMay.fTargetY"),
    ("Đích Z", "stLenhTayMay.fTargetZ"),
    ("Hướng A, quanh Z", "stLenhTayMay.fTargetA"),
    ("Hướng B, quanh Y", "stLenhTayMay.fTargetB"),
    ("Hướng C, quanh X", "stLenhTayMay.fTargetC"),
    ("Điểm đi qua X, hoặc điểm 2", "stLenhTayMay.fViaX"),
    ("Điểm đi qua Y", "stLenhTayMay.fViaY"),
    ("Điểm đi qua Z", "stLenhTayMay.fViaZ"),
    ("Thời gian nghỉ", "stLenhTayMay.fDwell"),
    ("Chiều cao vai", "stLenhTayMay.fBase"),
    ("Độ lệch vai", "stLenhTayMay.fShoulder"),
    ("Tay trên", "stLenhTayMay.fUpperArm"),
    ("Độ lệch khuỷu", "stLenhTayMay.fElbow"),
    ("Cẳng tay", "stLenhTayMay.fForearm"),
    ("Dụng cụ", "stLenhTayMay.fTool"),
    ("PLC báo: sẵn sàng", "stTrangThaiTayMay.bReady"),
    ("PLC báo: đang chạy", "stTrangThaiTayMay.bBusy"),
    ("PLC báo: xong", "stTrangThaiTayMay.bDone"),
    ("PLC báo: lỗi", "stTrangThaiTayMay.bError"),
    ("PLC báo: mã lỗi", "stTrangThaiTayMay.nErrorID"),
];

pub fn variable_rows(g: &Group) -> Vec<Row> {
    if g.axes.len() == crate::arm::JOINTS {
        rows(g, sii::ARM_TX, sii::GROUP_RX, &ARM_VARIABLES).collect()
    } else if g.axes.len() == 3 {
        rows(g, sii::ROBOT_TX, sii::GROUP_RX, &ROBOT_VARIABLES).collect()
    } else {
        rows(g, sii::PAIR_TX, sii::GROUP_RX, &VARIABLES).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_stays_on_the_axes_after_homing() {
        let mut bus = Bus::new(&[AxisConfig::default(), AxisConfig::default()], Some(&[0, 1]));
        let mut trace = Trace::default();
        let mut sample = |bus: &mut Bus, t: f64, pos: f64| {
            for s in &mut bus.slaves {
                s.history.push_back(Sample { t, pos, target: pos, vel: 0.0, err: 0.0 });
            }
            trace.record(bus, None);
            trace.points.clone()
        };
        assert_eq!(sample(&mut bus, 1.0, 95.0), [[95.0, 95.0, 0.0]]);
        bus.slaves.iter_mut().for_each(|s| s.device.offset = 95.0);
        assert!(sample(&mut bus, 2.0, 0.0).is_empty(), "the zero moved, so the old points are gone");
        assert_eq!(sample(&mut bus, 3.0, 50.0), [[50.0, 50.0, 0.0]]);
    }
}
