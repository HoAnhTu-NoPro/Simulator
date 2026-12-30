//! The arm of six joints: its picture in space, and its commands on the right.

use super::group::{GroupView, joint_state};
use super::robot::{Camera, Solid, orbit, view_buttons};
use super::*;
use crate::arm::{Arm, ArmPath, JOINTS, Joints, Limits, Move};
use crate::config::{ARM_CAMERA, ARM_HOME, ArmEntries, ArmForm};
use crate::group::{Button as Cmd, joint_limits};
use crate::path::{PathError, Point};
use egui::Color32 as Color;

/// The motion that the entries describe.
fn shape(e: &ArmEntries) -> Move {
    match e.form {
        ArmForm::Joints => Move::Joints(e.joints),
        ArmForm::Line => Move::Line(e.target),
        ArmForm::Arc | ArmForm::Circle => Move::Through { via: e.via, to: e.target, full: e.form == ArmForm::Circle },
    }
}

fn limits(axes: &[&View], e: &ArmEntries) -> Limits {
    let ends = |a: &View| (-a.offset, a.cfg.stroke_mm - a.offset);
    joint_limits(axes.iter().map(|a| (ends(a), &a.cfg)), [e.joint_vel, e.joint_acc])
}

fn plan(axes: &[&View], e: &ArmEntries) -> Result<ArmPath, PathError> {
    let from = joints(axes, |a| a.target - a.offset);
    ArmPath::new(&e.arm, from, shape(e), e.vel, e.acc, &limits(axes, e))
}

fn joints(axes: &[&View], f: impl Fn(&View) -> f64) -> Joints {
    [0, 1, 2, 3, 4, 5].map(|i| f(axes[i]))
}

/// A number without a sign in front of zero.
fn number(v: f64, digits: usize) -> String {
    let text = format!("{v:.digits$}");
    if text.trim_start_matches(['-', '0', '.']).is_empty() { text.trim_start_matches('-').into() } else { text }
}

const LENGTHS: [&str; 6] = ["Cao vai", "Lệch vai", "Tay trên", "Lệch khuỷu", "Cẳng tay", "Dụng cụ"];

fn lengths(a: &mut Arm) -> [(&mut f64, std::ops::RangeInclusive<f64>); 6] {
    [
        (&mut a.base, 0.0..=5000.0),
        (&mut a.shoulder, 0.0..=2000.0),
        (&mut a.upper, 50.0..=5000.0),
        (&mut a.elbow, 0.0..=2000.0),
        (&mut a.fore, 50.0..=5000.0),
        (&mut a.tool, 0.0..=2000.0),
    ]
}

impl App {
    pub fn arm(&mut self, ui: &mut Ui, v: &[View], g: &GroupView) {
        let c = colors(ui);
        let axes: Vec<&View> = g.axes.iter().map(|&i| &v[i]).collect();
        let busy = g.running || g.plc[1];
        let e = self.work.arm.get_or_insert_default().clone();
        let now = joints(&axes, |a| a.machine - a.offset);
        let links = e.arm.links(&now);
        let soon = e.arm.links(&joints(&axes, |a| a.machine - a.offset + a.vel * 0.001)).tip;
        let speed = crate::path::size(crate::path::sub(soon, links.tip)) * 1000.0;
        self.legend(ui, busy, speed);
        let planned = if busy { self.trace.started.clone() } else { plan(&axes, &e).map(|p| p.outline(&e.arm)).unwrap_or_default() };

        let height = (ui.available_height() - 112.0).max(200.0);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        let view = &mut self.work.arm.get_or_insert_default().camera;
        orbit(ui, &response, view);

        let a = &e.arm;
        let reach = a.shoulder + a.upper + a.elbow.hypot(a.fore) + a.tool;
        let u = (a.upper + a.fore) * 0.055;
        let wide = reach * 0.75;
        let step = robot::step(wide * 2.0);
        let n = (wide / step).floor().max(1.0) as i64;
        let edge = n as f64 * step;
        let side = edge + step * 0.3;
        let camera = Camera::new(*view, rect.shrink2(vec2(24.0, 16.0)), [-side, -side, 0.0], [side, side, (a.base + a.upper + a.elbow) * 1.1]);
        let p = ui.painter().with_clip_rect(rect);
        let line = |from: Point, to: Point, s: Stroke| {
            p.line_segment([camera.at(from), camera.at(to)], s);
        };
        let small = FontId::proportional(12.0);

        // Floor with the scales of X and Y, counted from the foot of the arm.
        let thin = Stroke::new(1.0, c.rail);
        let near = |axis: usize| if camera.toward[axis] < 0.0 { -edge } else { edge };
        for k in -n..=n {
            let x = k as f64 * step;
            let s = if k == 0 { Stroke::new(1.0, c.ink2) } else { thin };
            line([x, -edge, 0.0], [x, edge, 0.0], s);
            line([-edge, x, 0.0], [edge, x, 0.0], s);
            let away = step * 0.25;
            if camera.right[0].abs() > 0.2 && camera.up[2] < 0.999 || camera.toward[2] > 0.99 {
                p.text(camera.at([x, near(1) + away * near(1).signum(), 0.0]), Align2::CENTER_CENTER, number(x, 0), small.clone(), c.ink2);
            }
            if camera.right[1].abs() > 0.2 || camera.toward[2] > 0.99 {
                p.text(camera.at([near(0) + away * near(0).signum(), x, 0.0]), Align2::CENTER_CENTER, number(x, 0), small.clone(), c.ink2);
            }
        }
        for (k, name) in ["X", "Y"].into_iter().enumerate() {
            let mut at = [0.0; 3];
            at[k] = edge + step * 0.6;
            p.text(camera.at(at), Align2::CENTER_CENTER, name, semibold(14.0), c.ink);
        }

        let dark = ui.visuals().dark_mode;
        let steel = Color::from_gray(if dark { 0x86 } else { 0xBC });
        let beam = Color::from_gray(if dark { 0x5E } else { 0x94 });
        let paint = |i: usize| match axes[i].power {
            Power::Fault => CRITICAL,
            _ if axes[i].online => PRIMARY,
            _ => Color::from_gray(0x90),
        };
        let mut solid = Solid::new(&camera);
        let along = |from: Point, to: Point, part: f64| [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * part);
        let off = |at: Point, axis: Point, d: f64| [0, 1, 2].map(|i| at[i] + axis[i] * d);
        // A joint is a drum about its axis, wider than the arm that it moves.
        let up = [0.0, 0.0, 1.0];
        let neck = (a.base - 1.6 * u).max(0.0);
        solid.tube([0.0; 3], [0.0, 0.0, 0.5 * u], 2.8 * u, beam);
        solid.tube([0.0, 0.0, 0.5 * u], [0.0, 0.0, neck * 0.55], 2.0 * u, steel);
        solid.tube([0.0, 0.0, neck * 0.55], [0.0, 0.0, neck * 0.55 + 1.2 * u], 2.3 * u, paint(0));
        solid.tube([0.0, 0.0, neck * 0.55 + 1.2 * u], off([0.0; 3], up, neck), 1.9 * u, steel);
        solid.tube(off([0.0; 3], up, neck), links.shoulder, 1.3 * u, steel);
        solid.tube(off(links.shoulder, links.pitch, -1.7 * u), off(links.shoulder, links.pitch, 1.7 * u), 1.5 * u, paint(1));
        solid.tube(links.shoulder, links.elbow, 0.95 * u, steel);
        solid.tube(off(links.elbow, links.pitch, -1.45 * u), off(links.elbow, links.pitch, 1.45 * u), 1.25 * u, paint(2));
        solid.tube(links.elbow, links.fore, 0.95 * u, steel);
        solid.tube(links.fore, along(links.fore, links.wrist, 0.3), 1.0 * u, steel);
        solid.tube(along(links.fore, links.wrist, 0.3), along(links.fore, links.wrist, 0.42), 1.1 * u, paint(3));
        solid.tube(along(links.fore, links.wrist, 0.42), links.wrist, 0.7 * u, steel);
        solid.tube(off(links.wrist, links.bend, -1.0 * u), off(links.wrist, links.bend, 1.0 * u), 0.85 * u, paint(4));
        let flange = (1.9 * u).min(a.tool * 0.7);
        solid.tube(links.wrist, off(links.wrist, links.tool[2], flange * 0.7), 0.55 * u, steel);
        solid.tube(off(links.wrist, links.tool[2], flange * 0.7), off(links.wrist, links.tool[2], flange), 0.75 * u, paint(5));
        solid.tube(off(links.wrist, links.tool[2], flange), links.tip, 0.22 * u, beam);
        solid.draw(&p);

        let path = |points: &[Point]| points.iter().map(|q| camera.at(*q)).collect::<Vec<_>>();
        p.extend(egui::Shape::dashed_line(&[camera.at(links.tip), camera.at([links.tip[0], links.tip[1], 0.0])], Stroke::new(1.0, c.ink2), 3.0, 3.0));
        p.circle_stroke(camera.at([links.tip[0], links.tip[1], 0.0]), 3.0, Stroke::new(1.0, c.ink2));
        p.extend(egui::Shape::dashed_line(&path(&planned), Stroke::new(2.0, c.target), 6.0, 4.0));
        p.line(path(&self.trace.points), Stroke::new(2.0, c.actual));
        if !busy && !planned.is_empty() && e.form != ArmForm::Joints {
            for (point, show) in [(e.via, e.form != ArmForm::Line), ([e.target[0], e.target[1], e.target[2]], true)] {
                if show {
                    p.circle(camera.at(point), 4.0, c.surface, Stroke::new(1.5, c.target));
                }
            }
        }
        // The tool frame in the usual colours: X red, Y green, Z blue.
        for (k, color) in [Color::from_rgb(0xF0, 0x50, 0x50), Color::from_rgb(0x3C, 0xC8, 0x50), Color::from_rgb(0x50, 0x90, 0xFF)].into_iter().enumerate() {
            line(links.tip, off(links.tip, links.tool[k], 2.2 * u), Stroke::new(2.5, color));
        }
        p.circle(camera.at(links.tip), 4.0, c.ink, Stroke::new(2.0, c.surface));
        view_buttons(ui, rect, view, ARM_CAMERA);

        ui.add_space(4.0);
        let pose = e.arm.pose(&now);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Đầu dụng cụ").color(c.ink2));
            for (k, name) in ["X", "Y", "Z", "A", "B", "C"].into_iter().enumerate() {
                ui.add_space(4.0);
                ui.label(RichText::new(name).color(c.ink2));
                ui.label(RichText::new(number(pose[k], if k < 3 { 1 } else { 2 }) + if k < 3 { " mm" } else { "°" }).font(semibold(14.0)));
            }
        });
        ui.columns(JOINTS, |col| {
            for (ui, a) in col.iter_mut().zip(&axes) {
                joint_card(ui, a);
            }
        });
    }

    pub fn arm_details(&mut self, ui: &mut Ui, v: &[View], g: &GroupView, master: bool) {
        let all: Vec<&View> = g.axes.iter().map(|&i| &v[i]).collect();
        let (manual, usable) = self.group_head(ui, &all, g, "Tay máy 6 trục", "AXISSIM-6R");
        let on = all.iter().all(|a| a.power == Power::Enabled);
        let busy = g.running || g.plc[1];
        let p = self.work.arm.get_or_insert_default();
        let planned = plan(&all, p);
        let tip = p.arm.links(&joints(&all, |a| a.target - a.offset)).tip;
        let there = (0..3).all(|i| (p.target[i] - tip[i]).abs() < 0.01);
        let problem = match &planned {
            // The most common reason for it: the arm has already been there.
            Err(PathError::NoCircle) if there => PathError::TooShort.text(),
            Err(e) => e.text(),
            Ok(_) => "",
        };
        let mut lock = self.bus.lock();
        let bus = &mut *lock;
        let mut failed: Option<String> = None;
        joint_state(ui, &all, g, manual, usable, problem, ("6 khớp", "AXISSIM-6R"));
        group::power_row(ui, &all, g, manual, usable, bus);

        let c = colors(ui);
        let now = joints(&all, |a| a.target - a.offset);
        let ends: Vec<(f64, f64)> = all.iter().map(|a| (-a.offset, a.cfg.stroke_mm - a.offset)).collect();
        let still = all.iter().all(|a| a.vel.abs() < 0.05);
        let old = p.arm;
        ui.add_enabled_ui(usable, |ui| group(ui, |ui| {
            ui.label(RichText::new("Đường chạy").font(semibold(14.0)));
            segments(ui, &mut p.form, &[(ArmForm::Joints, "Khớp"), (ArmForm::Line, "Thẳng"), (ArmForm::Arc, "Cung"), (ArmForm::Circle, "Vòng")]);
            let mm = |x| egui::DragValue::new(x).range(-10_000.0..=10_000.0).speed(1.0).max_decimals(2).suffix(" mm");
            let deg = |x, (lo, hi): (f64, f64)| egui::DragValue::new(x).range(lo..=hi).speed(0.5).max_decimals(2).suffix("°");
            if p.form == ArmForm::Joints {
                let (first, second) = p.joints.split_at_mut(3);
                for (k, half) in [first, second].into_iter().enumerate() {
                    fields(ui, half.iter_mut().enumerate().map(|(i, x)| (format!("Đích {}", all[k * 3 + i].cfg.name), deg(x, ends[k * 3 + i]))).collect());
                }
            } else {
                let names = ["X", "Y", "Z"];
                let circle = p.form == ArmForm::Circle;
                if p.form != ArmForm::Line {
                    let what = if circle { "Điểm 2," } else { "Đi qua" };
                    fields(ui, p.via.iter_mut().zip(names).map(|(x, n)| (format!("{what} {n}"), mm(x))).collect());
                }
                let (place, tilt) = p.target.split_at_mut(3);
                let what = if circle { "Điểm 3," } else { "Đích" };
                fields(ui, place.iter_mut().zip(names).map(|(x, n)| (format!("{what} {n}"), mm(x))).collect());
                if !circle {
                    fields(ui, tilt.iter_mut().zip(["A (quanh Z)", "B (quanh Y)", "C (quanh X)"]).map(|(x, n)| (n.into(), deg(x, (-360.0, 360.0)))).collect());
                }
                fields(ui, vec![
                    ("Tốc độ".into(), egui::DragValue::new(&mut p.vel).range(0.1..=5000.0).speed(1.0).max_decimals(1).suffix(" mm/s")),
                    ("Gia tốc".into(), egui::DragValue::new(&mut p.acc).range(1.0..=50_000.0).speed(10.0).max_decimals(0).suffix(" mm/s²")),
                ]);
            }
            let most = |f: fn(&View) -> f64| all.iter().map(|a| f(a)).fold(f64::MAX, f64::min);
            fields(ui, vec![
                ("Tốc độ khớp tối đa".into(), egui::DragValue::new(&mut p.joint_vel).range(0.1..=most(|a| a.cfg.max_velocity_mm_s)).speed(1.0).max_decimals(1).suffix(" °/s")),
                ("Gia tốc khớp tối đa".into(), egui::DragValue::new(&mut p.joint_acc).range(1.0..=most(|a| a.cfg.max_acceleration_mm_s2) * 0.6).speed(5.0).max_decimals(0).suffix(" °/s²")),
            ]);
            if let Ok(q) = &planned
                && p.form != ArmForm::Joints
                && q.vel < p.vel * 0.99
            {
                ui.label(RichText::new(format!("Khớp không theo kịp, tốc độ sẽ giảm còn {:.0} mm/s", q.vel)).small().color(c.ink2));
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
            let w = share(ui, 2);
            ui.horizontal(|ui| {
                let take = ui.add_enabled(!busy && still, egui::Button::new("Lấy vị trí đang đứng").min_size(vec2(w, ROW)));
                if take.on_hover_text("Ghi vị trí hiện tại vào ô đích").clicked() {
                    let round = |x: f64| (x * 100.0).round() / 100.0;
                    p.joints = now.map(round);
                    p.target = p.arm.pose(&now).map(round);
                }
                if ui.add_enabled(!busy, egui::Button::new("Tư thế gốc").min_size(vec2(w, ROW))).on_hover_text("Đặt đích khớp là tư thế gốc: cẳng tay ngang, dụng cụ hướng xuống").clicked() {
                    p.form = ArmForm::Joints;
                    p.joints = ARM_HOME;
                }
            });
            let start = egui::Button::new(RichText::new("Chạy").font(semibold(15.0)).color(ON_PRIMARY)).fill(PRIMARY);
            ui.add_enabled_ui(on && !busy && planned.is_ok(), |ui| {
                if ui.add_sized([ui.available_width(), 34.0], start).clicked() {
                    if manual {
                        failed = bus.start_arm(&p.arm, shape(p), p.vel, p.acc, [p.joint_vel, p.joint_acc], p.dwell).err().map(|e| e.text().into());
                    } else if let Some(s) = &mut bus.group {
                        s.device.click_button(match p.form {
                            ArmForm::Joints => Cmd::Clockwise,
                            ArmForm::Line => Cmd::Line,
                            ArmForm::Arc => Cmd::Arc,
                            ArmForm::Circle => Cmd::Circle,
                        });
                    }
                    self.trace.points.clear();
                    self.trace.started = planned.as_ref().map(|q| q.outline(&p.arm)).unwrap_or_default();
                }
            });
        }));

        ui.add_enabled_ui(usable, |ui| group(ui, |ui| {
            ui.label(RichText::new("Chạy từng khớp").font(semibold(14.0)));
            ui.add_enabled_ui(on && !busy, |ui| {
                let mut held = None;
                for row in [[0, 1], [2, 3], [4, 5]] {
                    let w = share(ui, 2);
                    ui.horizontal(|ui| {
                        for i in row {
                            ui.allocate_ui_with_layout(vec2(w, ROW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_min_width(w);
                                ui.add_sized([28.0, ROW], egui::Label::new(all[i].cfg.name.as_str()));
                                let b = ((w - 28.0 - 2.0 * ui.spacing().item_spacing.x) / 2.0).floor();
                                for (forward, text) in [(false, "−"), (true, "+")] {
                                    let r = ui.add_sized([b, ROW], egui::Button::new(text).sense(Sense::click_and_drag()));
                                    if r.is_pointer_button_down_on() && ui.input(|n| n.focused) {
                                        held = Some((g.axes[i], forward));
                                    }
                                }
                            });
                        }
                    });
                }
                ui.label(RichText::new("Giữ nút để chạy, thả ra là dừng").small().color(c.ink2));
                match (held, self.jogging) {
                    (Some((i, forward)), None) => {
                        let d = &mut bus.slaves[i].device;
                        if manual {
                            failed = failed.take().or(d.manual_jog(forward, p.joint_vel, p.joint_acc).err());
                        } else {
                            d.hold_button(if forward { Button::JogPos } else { Button::JogNeg }, true);
                        }
                        self.jogging = Some(i);
                        self.work.selected = i;
                    }
                    (None, Some(i)) => {
                        end_jog(&mut bus.slaves[i].device);
                        self.jogging = None;
                    }
                    _ => {}
                }
            });
        }));

        egui::CollapsingHeader::new("Kích thước tay máy, khớp và biến PLC").show_unindented(ui, |ui| {
            group(ui, |ui| {
                ui.add_enabled_ui(!busy && still, |ui| {
                    let mut list: Vec<_> = lengths(&mut p.arm)
                        .into_iter()
                        .zip(LENGTHS)
                        .map(|((x, range), name)| (name.into(), egui::DragValue::new(x).range(range).speed(1.0).max_decimals(1).suffix(" mm")))
                        .collect();
                    let second = list.split_off(3);
                    fields(ui, list);
                    fields(ui, second);
                });
                ui.label(RichText::new("Sửa góc giới hạn và tốc độ khớp").small().color(c.ink2));
                ui.horizontal(|ui| {
                    let w = share(ui, JOINTS);
                    for &i in &g.axes {
                        let r = ui.add_enabled(!master && !busy, egui::Button::new(&v[i].cfg.name).min_size(vec2(w, ROW)));
                        if r.on_disabled_hover_text("Dừng PLC trước khi sửa khớp").clicked() {
                            self.dialog = Some(Dialog::Edit { axis: Some(i), cfg: v[i].cfg.clone(), error: String::new() });
                        }
                    }
                });
                if ui.add_sized([ui.available_width(), ROW], egui::Button::new("Bảng gán biến PLC")).clicked() {
                    self.dialog = Some(Dialog::Variables { group: true });
                }
            });
        });

        if p.arm != old {
            self.trace.clear(); // it was drawn with the old lengths
        }
        if let Some(s) = &mut bus.group {
            let d = &mut s.device;
            d.hold_button(Cmd::Repeat, p.repeat);
            if let Some(r) = &mut d.run {
                r.repeat = p.repeat;
            }
            let mut list = vec![p.vel, p.acc, p.joint_vel, p.joint_acc];
            list.extend(p.joints);
            list.extend(p.target);
            list.extend(p.via);
            list.push(p.dwell);
            list.extend(lengths(&mut p.arm.clone()).map(|(x, _)| *x));
            set_entries(d.od_mut(), &list);
        }
        // The PLC reads the jog speed of a joint from the entries of its own slave.
        for e in &mut self.work.entries {
            (e.vel, e.acc) = (p.joint_vel, p.joint_acc);
        }
        drop(lock);
        if let Some(e) = failed {
            self.say(e);
        }
    }
}

/// Angle of one joint between its limits.
fn joint_card(ui: &mut Ui, v: &View) {
    let c = colors(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 66.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect(rect, 2.0, c.surface, Stroke::new(1.0, c.rail), egui::StrokeKind::Inside);
    let r = rect.shrink2(vec2(9.0, 7.0));
    let (color, state) = state_text(v);
    let name = p.text(r.left_top(), Align2::LEFT_TOP, &v.cfg.name, semibold(13.0), c.ink);
    p.circle_filled(pos2(name.right() + 9.0, name.center().y), 4.0, color);
    p.text(r.right_top(), Align2::RIGHT_TOP, number(v.machine - v.offset, 2) + "°", semibold(14.0), c.ink);
    let bar = Rect::from_min_max(pos2(r.left(), r.top() + 25.0), pos2(r.right(), r.top() + 30.0));
    p.rect_filled(bar, 2.0, c.rail);
    let x = |machine: f64| bar.left() + (machine / v.cfg.stroke_mm).clamp(0.0, 1.0) as f32 * bar.width();
    p.vline(x(v.offset), bar.top() - 2.0..=bar.bottom() + 2.0, Stroke::new(1.0, c.ink2));
    let on = v.neg || v.pos;
    p.rect_filled(Rect::from_center_size(pos2(x(v.machine), bar.center().y), vec2(6.0, 13.0)), 1.0, if on { WARN } else { PRIMARY });
    let small = FontId::proportional(11.0);
    p.text(r.left_bottom(), Align2::LEFT_BOTTOM, number(-v.offset, 0), small.clone(), c.ink2);
    p.text(r.right_bottom(), Align2::RIGHT_BOTTOM, number(v.cfg.stroke_mm - v.offset, 0), small.clone(), c.ink2);
    p.text(r.center_bottom(), Align2::CENTER_BOTTOM, number(v.vel, 1) + " °/s", small, c.ink2);
    response.on_hover_text(state);
}
