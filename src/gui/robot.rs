//! The robot of three linear axes, drawn in space: X carries Y, Y carries Z.

use super::group::{GroupView, short};
use super::*;
use crate::config::{CAMERA, Form};
use crate::path::{Point, cross, size, sub};
use egui::{Color32 as Color, Painter, Pos2};

/// Looks at the robot from far away, so that parallel lines stay parallel.
pub struct Camera {
    pub right: Point,
    pub up: Point,
    /// Towards the eye.
    pub toward: Point,
    pub(super) scale: f64,
    origin: Pos2,
}

fn dot3(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Camera {
    /// Fits the box from `lo` to `hi` into `rect`.
    pub fn new([yaw, pitch, zoom]: [f32; 3], rect: Rect, lo: Point, hi: Point) -> Camera {
        let (sa, ca) = (yaw as f64).to_radians().sin_cos();
        let (sp, cp) = (pitch as f64).to_radians().sin_cos();
        let mut c = Camera { right: [-sa, ca, 0.0], up: [-sp * ca, -sp * sa, cp], toward: [cp * ca, cp * sa, sp], scale: 1.0, origin: Pos2::ZERO };
        let reach = |axis: Point| {
            let sides = [0, 1, 2].map(|i| (axis[i] * lo[i], axis[i] * hi[i]));
            (sides.iter().map(|s| s.0.min(s.1)).sum::<f64>(), sides.iter().map(|s| s.0.max(s.1)).sum::<f64>())
        };
        let ((x0, x1), (y0, y1)) = (reach(c.right), reach(c.up));
        c.scale = (rect.width() as f64 / (x1 - x0)).min(rect.height() as f64 / (y1 - y0)) * zoom as f64;
        c.origin = rect.center() - vec2(((x0 + x1) / 2.0 * c.scale) as f32, (-(y0 + y1) / 2.0 * c.scale) as f32);
        c
    }

    /// Looks at the point `focus` in the middle of `rect`, `scale` points per mm.
    pub fn look([yaw, pitch]: [f32; 2], rect: Rect, focus: Point, scale: f64) -> Camera {
        let mut c = Camera::new([yaw, pitch, 1.0], rect, focus.map(|x| x - 1.0), focus.map(|x| x + 1.0));
        c.scale = scale;
        c.origin = rect.center() - (c.at(focus) - c.origin);
        c
    }

    pub fn at(&self, p: Point) -> Pos2 {
        self.origin + vec2((dot3(p, self.right) * self.scale) as f32, (-dot3(p, self.up) * self.scale) as f32)
    }
}

/// Visible sides of the parts, drawn from the farthest to the nearest.
pub struct Solid<'a> {
    camera: &'a Camera,
    faces: Vec<(f64, [Pos2; 4], Color)>,
}

impl<'a> Solid<'a> {
    pub fn new(camera: &'a Camera) -> Solid<'a> {
        Solid { camera, faces: Vec::new() }
    }

    /// One flat side with its outward direction.
    fn face(&mut self, ring: [Point; 4], normal: Point, color: Color) {
        if dot3(normal, self.camera.toward) <= 0.0 {
            return;
        }
        // Light from above and from the left of the eye.
        let eye = [0, 1, 2].map(|i| 0.55 * self.camera.toward[i] - 0.45 * self.camera.right[i] + 0.6 * [0.0, 0.0, 1.0][i]);
        let light = (0.42 + 0.58 * dot3(normal, eye).max(0.0)).min(1.0) as f32;
        let shade = Color::from_rgb((color.r() as f32 * light) as u8, (color.g() as f32 * light) as u8, (color.b() as f32 * light) as u8);
        let depth = ring.iter().map(|p| dot3(*p, self.camera.toward)).sum::<f64>() / 4.0;
        self.faces.push((depth, ring.map(|p| self.camera.at(p)), shade));
    }

    /// A closed cylinder between two points.
    pub fn tube(&mut self, from: Point, to: Point, radius: f64, color: Color) {
        const SIDES: usize = 32;
        let d = sub(to, from);
        let length = size(d);
        if length < 1e-6 {
            return;
        }
        let axis = d.map(|x| x / length);
        let helper = if axis[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let u = cross(axis, helper);
        let u = u.map(|x| x / size(u));
        let w = cross(axis, u);
        let out = |k: f64| {
            let (s, c) = (k * std::f64::consts::TAU / SIDES as f64).sin_cos();
            [0, 1, 2].map(|i| u[i] * c + w[i] * s)
        };
        let rim = |t: f64, k: f64| {
            let o = out(k);
            [0, 1, 2].map(|i| from[i] + d[i] * t + o[i] * radius)
        };
        let n = (length / radius).ceil() as usize;
        for k in 0..SIDES {
            let (a, b) = (k as f64, k as f64 + 1.0);
            for j in 0..n {
                let (s, t) = (j as f64 / n as f64, (j + 1) as f64 / n as f64);
                self.face([rim(s, a), rim(s, b), rim(t, b), rim(t, a)], out(a + 0.5), color);
            }
            self.face([from, rim(0.0, a), rim(0.0, b), from], axis.map(|x| -x), color);
            self.face([to, rim(1.0, a), rim(1.0, b), to], axis, color);
        }
    }

    /// A box between two corners. Long ones are cut into pieces of about
    /// `piece`, because the order of drawing goes by the middle of each side.
    fn part(&mut self, lo: Point, hi: Point, piece: f64, color: Color) {
        let n = [0, 1, 2].map(|i| ((hi[i] - lo[i]) / piece).ceil().max(1.0) as usize);
        for axis in 0..3 {
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            let front = self.camera.toward[axis] > 0.0;
            if self.camera.toward[axis].abs() < 1e-6 {
                continue;
            }
            // Light from above and from the front left.
            let light = [if front { 0.62 } else { 0.72 }, if front { 0.6 } else { 0.84 }, if front { 1.0 } else { 0.45 }][axis];
            let shade = Color::from_rgb((color.r() as f32 * light) as u8, (color.g() as f32 * light) as u8, (color.b() as f32 * light) as u8);
            for i in 0..n[a] {
                for j in 0..n[b] {
                    let corner = |u: usize, v: usize| {
                        let mut p = [0.0; 3];
                        p[axis] = if front { hi[axis] } else { lo[axis] };
                        p[a] = lo[a] + (hi[a] - lo[a]) * (i + u) as f64 / n[a] as f64;
                        p[b] = lo[b] + (hi[b] - lo[b]) * (j + v) as f64 / n[b] as f64;
                        p
                    };
                    let ring = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
                    let depth = ring.iter().map(|p| dot3(*p, self.camera.toward)).sum::<f64>() / 4.0;
                    self.faces.push((depth, ring.map(|p| self.camera.at(p)), shade));
                }
            }
        }
    }

    pub fn draw(mut self, p: &Painter) {
        self.faces.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, ring, color) in self.faces {
            // A side seen almost edge-on is thinner than a pixel. The joints of a
            // polygon outline would shoot out of it, so each edge is drawn alone.
            let mut mesh = egui::Mesh::default();
            ring.iter().for_each(|q| mesh.colored_vertex(*q, color));
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            p.add(mesh);
            for k in 0..4 {
                p.line_segment([ring[k], ring[(k + 1) % 4]], Stroke::new(1.0, color));
            }
        }
    }
}

/// A round step that divides `length` into about five parts.
pub fn step(length: f64) -> f64 {
    let raw = length / 5.0;
    let ten = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * ten).find(|s| *s >= raw * 0.99).unwrap_or(raw)
}

/// Dragging turns the picture, the wheel zooms it.
pub fn orbit(ui: &Ui, response: &egui::Response, camera: &mut [f32; 3]) {
    if response.dragged() {
        let d = response.drag_delta();
        camera[0] = (camera[0] - d.x * 0.5).rem_euclid(360.0);
        camera[1] = (camera[1] + d.y * 0.5).clamp(0.0, 90.0);
    }
    if response.hovered() {
        let turn = ui.input(|i| i.smooth_scroll_delta().y);
        camera[2] = (camera[2] * (turn * 0.002).exp()).clamp(0.5, 5.0);
    }
}

/// The usual directions of view, in the corner of the picture.
pub fn view_buttons(ui: &mut Ui, rect: Rect, camera: &mut [f32; 3], oblique: [f32; 3]) {
    let views = [("3D", oblique), ("Trên", [-90.0, 90.0, 1.0]), ("Trước", [-90.0, 0.0, 1.0]), ("Cạnh", [0.0, 0.0, 1.0])];
    let bar = Rect::from_min_size(rect.left_top() + vec2(2.0, 4.0), vec2(260.0, 28.0));
    ui.new_child(egui::UiBuilder::new().max_rect(bar)).horizontal(|ui| {
        for (text, view) in views {
            if ui.button(text).on_hover_text("Kéo chuột để xoay, lăn chuột để phóng to").clicked() {
                *camera = view;
            }
        }
    });
}

impl App {
    pub fn robot(&mut self, ui: &mut Ui, v: &[View], g: &GroupView) {
        let c = colors(ui);
        let axes = [0, 1, 2].map(|i| &v[g.axes[i]]);
        let busy = g.running || g.plc[1];
        self.legend(ui, busy, axes[0].vel.hypot(axes[1].vel).hypot(axes[2].vel));
        let planned = self.planned(axes.map(|a| a.target - a.offset), busy);
        let e = self.work.path.get_or_insert_default();

        let height = (ui.available_height() - 140.0).max(200.0);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        orbit(ui, &response, &mut e.camera);

        // The picture stands on the lowest point that the tool reaches.
        let stroke = axes.map(|a| a.cfg.stroke_mm);
        let down = e.z_down;
        let place = |machine: Point| [machine[0], machine[1], if down { stroke[2] - machine[2] } else { machine[2] }];
        let from_zero = |p: Point| place([0, 1, 2].map(|i| p[i] + axes[i].offset));
        let tip = place(axes.map(|a| a.machine));
        let [sx, sy, sz] = stroke;
        let span = sx.max(sy).max(sz);
        let u = span * 0.02;
        let margin = 4.0 * u;
        let bridge = sz + 5.0 * u;
        let lo = [-margin - 3.0 * u, -margin - 2.0 * u, -HARD_STOP - 2.0 * u];
        let hi = [sx + margin, sy + margin + 2.0 * u, bridge + sz * 0.6 + 4.0 * u];
        let camera = Camera::new(e.camera, rect.shrink2(vec2(46.0, 26.0)), lo, hi);
        let p = ui.painter().with_clip_rect(rect);
        let line = |a: Point, b: Point, s: Stroke| {
            p.line_segment([camera.at(a), camera.at(b)], s);
        };
        let small = FontId::proportional(12.0);

        // Floor of the work space with its scales, counted from the zeros.
        let thin = Stroke::new(1.0, c.rail);
        let frame = Stroke::new(1.0, c.ink2);
        let ticks = |i: usize| {
            let s = step(stroke[i]);
            let (first, last) = (-axes[i].offset, stroke[i] - axes[i].offset);
            let (from, to) = ((first / s - 1e-6).ceil() as i64, (last / s + 1e-6).floor() as i64);
            (from..=to).map(move |n| (n as f64 * s, n as f64 * s - first))
        };
        let flat = camera.toward[2] < 0.05; // from the side the floor is a line
        let near_x = if camera.toward[1] < 0.0 { 0.0 } else { sy };
        let near_y = if camera.toward[0] < 0.0 { 0.0 } else { sx };
        // Written last, so that no rail covers them.
        let mut marks = Vec::new();
        let mut heights = Vec::new();
        let mut mark = |at: Point, away: Point, text: String| {
            let (a, b) = (camera.at(at), camera.at([0, 1, 2].map(|i| at[i] + away[i])));
            marks.push((a + (b - a).normalized() * 20.0, text));
        };
        for (value, x) in ticks(0) {
            line([x, 0.0, 0.0], [x, sy, 0.0], thin);
            if camera.right[0].abs() > 0.2 {
                mark([x, if near_x > 0.0 { sy + margin + u } else { -margin - u }, -2.0 * u], [0.0, if near_x > 0.0 { 1.0 } else { -1.0 }, if flat { -1.0 } else { 0.0 }], format!("{value}"));
            }
        }
        for (value, y) in ticks(1) {
            line([0.0, y, 0.0], [sx, y, 0.0], thin);
            if camera.right[1].abs() > 0.2 {
                mark([near_y, y, 0.0], [if near_y > 0.0 { 1.0 } else { -1.0 }, 0.0, if flat { -1.0 } else { 0.0 }], format!("{value}"));
            }
        }
        // The edge that lies on the far left carries the scale of Z.
        let corners = [[0.0, 0.0], [sx, 0.0], [sx, sy], [0.0, sy]];
        let left = corners.into_iter().min_by(|a, b| camera.at([a[0], a[1], 0.0]).x.total_cmp(&camera.at([b[0], b[1], 0.0]).x)).unwrap_or([0.0; 2]);
        if camera.up[2] > 0.2 {
            for (value, z) in ticks(2) {
                let z = if down { sz - z } else { z };
                if z < sz * 0.02 {
                    continue; // the scales of X and Y meet there
                }
                let at = camera.at([left[0], left[1], z]);
                heights.push((at, format!("{value}")));
            }
        }
        for i in 0..4 {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            line([a[0], a[1], 0.0], [b[0], b[1], 0.0], frame);
            line([a[0], a[1], sz], [b[0], b[1], sz], thin);
            line([a[0], a[1], 0.0], [a[0], a[1], sz], if a == left { frame } else { thin });
        }

        let dark = ui.visuals().dark_mode;
        let steel = if dark { Color::from_gray(0x78) } else { Color::from_gray(0xB4) };
        let beam = if dark { Color::from_gray(0x5A) } else { Color::from_gray(0x90) };
        let car = |a: &View| match a.power {
            Power::Fault => CRITICAL,
            _ if a.online => PRIMARY,
            _ => Color::from_gray(0x90),
        };
        // The tool hangs in front of the bridge.
        let [x, y, z] = tip;
        let bx = x - 3.0 * u;
        let mut solid = Solid::new(&camera);
        for side in [-margin, sy + margin] {
            solid.part([-margin - 3.0 * u, side - u, -2.0 * u], [sx + margin, side + u, -0.6 * u], 2.0 * u, steel);
            solid.part([bx - 2.5 * u, side - 1.4 * u, -0.6 * u], [bx + 2.5 * u, side + 1.4 * u, 1.2 * u], 2.0 * u, car(axes[0]));
            solid.part([bx - u, side - 0.8 * u, 1.2 * u], [bx + u, side + 0.8 * u, bridge - u], 2.0 * u, beam);
        }
        solid.part([bx - u, -margin - u, bridge - u], [bx + u, sy + margin + u, bridge + u], 2.0 * u, steel);
        solid.part([bx + u, y - 2.0 * u, bridge - 1.8 * u], [bx + 2.2 * u, y + 2.0 * u, bridge + 1.8 * u], 2.0 * u, car(axes[1]));
        solid.part([x - 0.8 * u, y - 0.8 * u, z + 3.0 * u], [x + 0.8 * u, y + 0.8 * u, z + bridge + 2.0 * u], 2.0 * u, steel);
        solid.part([x - 1.2 * u, y - 1.2 * u, z + 1.6 * u], [x + 1.2 * u, y + 1.2 * u, z + 3.0 * u], 2.0 * u, car(axes[2]));
        solid.part([x - 0.35 * u, y - 0.35 * u, z], [x + 0.35 * u, y + 0.35 * u, z + 1.6 * u], 2.0 * u, beam);
        solid.draw(&p);

        for (at, text) in marks {
            p.text(at, Align2::CENTER_CENTER, text, small.clone(), c.ink2);
        }

        for (at, text) in heights {
            p.hline(at.x - 4.0..=at.x, at.y, frame);
            p.text(at - vec2(7.0, 0.0), Align2::RIGHT_CENTER, text, small.clone(), c.ink2);
        }

        // Where the tool stands above the floor.
        let foot = camera.at([x, y, 0.0]);
        p.extend(egui::Shape::dashed_line(&[camera.at(tip), foot], Stroke::new(1.0, c.ink2), 3.0, 3.0));
        p.circle_stroke(foot, 3.0, frame);

        let path = |points: &[Point]| points.iter().map(|q| camera.at(from_zero(*q))).collect::<Vec<_>>();
        p.extend(egui::Shape::dashed_line(&path(&planned), Stroke::new(2.0, c.target), 6.0, 4.0));
        p.line(path(&self.trace.points), Stroke::new(2.0, c.actual));
        if !busy && !planned.is_empty() {
            for (point, show) in [(e.via, e.form != Form::Line), (e.target, true)] {
                if show {
                    p.circle(camera.at(from_zero(point)), 4.0, c.surface, Stroke::new(1.5, c.target));
                }
            }
        }
        p.circle(camera.at(tip), 4.5, c.ink, Stroke::new(2.0, c.surface));

        let name = |i: usize, at: Point, shift: egui::Vec2| {
            p.text(camera.at(at) + shift, Align2::CENTER_CENTER, short(&axes[i].cfg.name), semibold(14.0), c.ink);
        };
        name(0, [bx - 2.5 * u, -margin, 0.3 * u], vec2(-14.0, 0.0));
        name(1, [bx + 2.2 * u, y, bridge + 1.8 * u], vec2(-16.0, -8.0));
        name(2, [x, y, z + 2.3 * u], vec2((2.0 * u * camera.scale) as f32 + 10.0, 0.0));

        view_buttons(ui, rect, &mut e.camera, CAMERA);

        ui.add_space(4.0);
        ui.columns(3, |col| {
            for (ui, a) in col.iter_mut().zip(axes) {
                axis_card(ui, a, false);
            }
        });
    }
}
