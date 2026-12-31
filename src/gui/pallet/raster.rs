//! Draws flat sides with a depth for every pixel. The parts of the palletizer
//! reach through each other, so sorting whole sides cannot put them in order.

use eframe::egui::{Color32, ColorImage};

#[derive(Clone, Copy)]
pub struct Vertex {
    /// Place in the picture in pixels, and distance towards the eye in mm.
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub light: f32,
    /// Place on the printed bag, 0 to 1.
    pub u: f32,
    pub v: f32,
}

#[derive(Clone, Copy)]
pub enum Paint {
    /// One colour with the light already in it.
    Flat(Color32),
    /// One colour with the light of each corner.
    Smooth(Color32),
    /// The print of a bag.
    Bag,
}

/// A flat side with three or four corners; three repeat the last one.
#[derive(Clone, Copy)]
pub struct Side {
    pub at: [Vertex; 4],
    pub paint: Paint,
}

pub const PRINT: (usize, usize) = (96, 64);

pub fn shade(c: Color32, light: f32) -> Color32 {
    let k = |x: u8| (x as f32 * light).min(255.0) as u8;
    Color32::from_rgb(k(c.r()), k(c.g()), k(c.b()))
}

/// A number that differs when a picture differs.
pub fn print_of(sides: &[Side], more: [usize; 4]) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    let mut add = |v: u64| h = (h ^ v).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(23);
    more.into_iter().for_each(|v| add(v as u64));
    for s in sides {
        for v in &s.at {
            add((v.x.to_bits() as u64) << 32 | v.y.to_bits() as u64);
            add((v.z.to_bits() as u64) << 32 | (v.light + v.u + v.v).to_bits() as u64);
        }
        add(match s.paint {
            Paint::Flat(c) => pack(c) as u64,
            Paint::Smooth(c) => 1 << 32 | pack(c) as u64,
            Paint::Bag => 2 << 32,
        });
    }
    h
}

/// White sack with a blue label and two blue bands.
fn print() -> Vec<Color32> {
    let (w, h) = PRINT;
    let white = Color32::from_rgb(0xFA, 0xFB, 0xFC);
    let blue = Color32::from_rgb(0x1F, 0x5F, 0xBF);
    let sky = Color32::from_rgb(0x6F, 0xA8, 0xE6);
    let pixel = |i: usize| {
        let (u, v) = (((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32);
        let band = [0.09, 0.91].iter().any(|b| (u - b).abs() < 0.022);
        let label = (0.25..0.75).contains(&u) && (0.2..0.8).contains(&v);
        let round = ((u - 0.39) * 1.5).hypot(v - 0.5);
        let text = u > 0.52 && u < 0.71 && [0.36, 0.5, 0.64].iter().any(|t| (v - t).abs() < 0.035);
        match () {
            _ if label && (round < 0.17 && round > 0.08 || text) => white,
            _ if label && round <= 0.08 => sky,
            _ if label || band => blue,
            _ => white,
        }
    };
    (0..w * h).map(pixel).collect()
}

pub struct Raster {
    /// Red, green, blue and alpha as one number, which is faster to choose and mix.
    color: Vec<u32>,
    depth: Vec<f32>,
    print: Vec<Color32>,
}

/// One horizontal strip of the picture, filled by one thread.
struct Strip<'a> {
    width: usize,
    top: usize,
    color: &'a mut [u32],
    depth: &'a mut [f32],
    print: &'a [Color32],
}

impl Raster {
    pub fn new() -> Raster {
        Raster { color: Vec::new(), depth: Vec::new(), print: print() }
    }

    /// Draws at `fine` times the size of the result, 1 or 2, for smooth edges.
    pub fn draw(&mut self, sides: &[Side], [w, h]: [usize; 2], fine: usize, back: Color32) -> ColorImage {
        let (fw, fh) = (w * fine, h * fine);
        self.color.resize(fw * fh, 0);
        self.depth.resize(fw * fh, 0.0);
        let mut out = vec![back; w * h];
        // Each thread gets strips from all over the picture, as parts of it are empty.
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
        // They are low, so that one fits into the fast memory of its core.
        const ROWS: usize = 24;
        let mut lists: Vec<Vec<&Side>> = (0..h.div_ceil(ROWS)).map(|_| Vec::new()).collect();
        for t in sides {
            let ys = t.at.map(|v| v.y / (ROWS * fine) as f32);
            let (first, last) = (ys.into_iter().fold(f32::MAX, f32::min), ys.into_iter().fold(f32::MIN, f32::max));
            if last >= 0.0 && (first as usize) < lists.len() {
                let last = (last as usize).min(lists.len() - 1);
                lists[first.max(0.0) as usize..=last].iter_mut().for_each(|l| l.push(t));
            }
        }
        let print = &self.print[..];
        let strips = self.color.chunks_mut(ROWS * fine * fw).zip(self.depth.chunks_mut(ROWS * fine * fw)).zip(out.chunks_mut(ROWS * w)).zip(&lists);
        let mut shares: Vec<Vec<_>> = (0..threads).map(|_| Vec::new()).collect();
        for (i, (((color, depth), small), list)) in strips.enumerate() {
            shares[i % threads].push((Strip { width: fw, top: i * ROWS * fine, color, depth, print }, small, list));
        }
        let work = |share: Vec<(Strip, &mut [Color32], &Vec<&Side>)>| {
            for (mut strip, small, list) in share {
                strip.color.fill(pack(back));
                strip.depth.fill(f32::NEG_INFINITY);
                list.iter().for_each(|t| strip.fill(t));
                if fine == 2 {
                    shrink(strip.color, fw, small);
                } else {
                    small.iter_mut().zip(strip.color).for_each(|(out, c)| *out = unpack(*c));
                }
            }
        };
        std::thread::scope(|s| {
            let own = shares.pop();
            for share in shares {
                s.spawn(|| work(share));
            }
            own.into_iter().for_each(work);
        });
        ColorImage::new([w, h], out)
    }
}

fn pack(c: Color32) -> u32 {
    u32::from_le_bytes(c.to_array())
}

fn unpack(c: u32) -> Color32 {
    let [r, g, b, a] = c.to_le_bytes();
    Color32::from_rgba_premultiplied(r, g, b, a)
}

/// Averages blocks of two by two pixels.
fn shrink(from: &[u32], width: usize, to: &mut [Color32]) {
    // Half of the sum of each of the four bytes.
    let mean = |a: u32, b: u32| (a & b) + (((a ^ b) & 0xFEFE_FEFE) >> 1);
    for (two, line) in from.chunks_exact(2 * width).zip(to.chunks_exact_mut(width / 2)) {
        let (a, b) = two.split_at(width);
        for ((a, b), out) in a.as_chunks::<2>().0.iter().zip(b.as_chunks::<2>().0).zip(line) {
            *out = unpack(mean(mean(a[0], b[1]), mean(a[1], b[0])));
        }
    }
}

impl Strip<'_> {
    fn fill(&mut self, t: &Side) {
        let height = self.depth.len() / self.width;
        let range = |f: fn(&Vertex) -> f32| (t.at.iter().map(f).fold(f32::MAX, f32::min), t.at.iter().map(f).fold(f32::MIN, f32::max));
        let (first, last) = range(|v| v.y);
        // A pixel belongs to the side when its middle does.
        let y0 = ((first - 0.5).ceil() as i64).max(self.top as i64);
        let y1 = ((last - 0.5).ceil() as i64).min((self.top + height) as i64);
        if y0 >= y1 {
            return;
        }
        // The larger half of the side tells how its values grow.
        let half = |[a, b, c]: [Vertex; 3]| (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
        let [p, q, r, s] = t.at;
        let (one, two) = ([p, q, r], [p, r, s]);
        let [a, b, c] = if half(one).abs() >= half(two).abs() { one } else { two };
        let area = half([a, b, c]);
        if area.abs() < 1e-4 {
            return;
        }
        // Growth of a value over one pixel to the right and one down.
        let slope = |f: fn(&Vertex) -> f32| {
            let (p, q) = (f(&b) - f(&a), f(&c) - f(&a));
            let right = (p * (c.y - a.y) - q * (b.y - a.y)) / area;
            let down = (q * (b.x - a.x) - p * (c.x - a.x)) / area;
            let start = f(&a);
            (right, move |x: f32, y: f32| start + right * (x - a.x) + down * (y - a.y))
        };
        let (_, z_at) = slope(|v| v.z);
        let (zlo, zhi) = range(|v| v.z);
        let ((dl, l_at), (du, u_at), (dv, v_at)) = (slope(|v| v.light), slope(|v| v.u), slope(|v| v.v));
        // The same way round for both sides of an edge, so that no gap opens.
        let edges = [(p, q), (q, r), (r, s), (s, p)].map(|(p, q)| {
            let (p, q) = if (p.y, p.x) <= (q.y, q.x) { (p, q) } else { (q, p) };
            (p, q.y, (q.x - p.x) / (q.y - p.y))
        });
        for row in y0..y1 {
            let y = row as f32 + 0.5;
            let (mut left, mut right) = (f32::MAX, f32::MIN);
            for (p, end, lean) in edges {
                if p.y <= y && y < end {
                    let x = p.x + (y - p.y) * lean;
                    left = left.min(x);
                    right = right.max(x);
                }
            }
            let x0 = ((left - 0.5).ceil().max(0.0)) as usize;
            let x1 = ((right - 0.5).ceil().clamp(0.0, self.width as f32)) as usize;
            if x0 >= x1 {
                continue;
            }
            let line = (row as usize - self.top) * self.width;
            let depth = &mut self.depth[line + x0..line + x1];
            let color = &mut self.color[line + x0..line + x1];
            let x = x0 as f32 + 0.5;
            // The row lies inside the side, so its ends must do so too; thin
            // slivers would reach far out by rounding.
            let z = z_at(x, y).clamp(zlo, zhi);
            let end = z_at(x1 as f32 - 0.5, y).clamp(zlo, zhi);
            let dz = (end - z) / (x1 - x0 - 1).max(1) as f32;
            let near = |i: i32| z + dz * i as f32;
            match t.paint {
                Paint::Flat(paint) => {
                    let paint = pack(paint);
                    // Eight pixels at once, without a branch.
                    let steps: [f32; 8] = std::array::from_fn(|k| dz * k as f32);
                    let mut start = z;
                    for (d, out) in depth.chunks_mut(8).zip(color.chunks_mut(8)) {
                        if let (Ok(d), Ok(out)) = (<&mut [f32; 8]>::try_from(&mut *d), <&mut [u32; 8]>::try_from(&mut *out)) {
                            for k in 0..8 {
                                let z = start + steps[k];
                                let front = ((z >= d[k]) as u32).wrapping_neg();
                                d[k] = f32::from_bits(z.to_bits() & front | d[k].to_bits() & !front);
                                out[k] = paint & front | out[k] & !front;
                            }
                        } else {
                            for ((d, out), step) in d.iter_mut().zip(out).zip(steps) {
                                let z = start + step;
                                let front = z >= *d;
                                *d = if front { z } else { *d };
                                *out = if front { paint } else { *out };
                            }
                        }
                        start += dz * 8.0;
                    }
                }
                Paint::Smooth(paint) => {
                    let l = l_at(x, y);
                    for (i, (d, out)) in (0i32..).zip(depth.iter_mut().zip(color)) {
                        let z = near(i);
                        if z >= *d {
                            (*d, *out) = (z, pack(shade(paint, l + dl * i as f32)));
                        }
                    }
                }
                Paint::Bag => {
                    let (l, u, v) = (l_at(x, y), u_at(x, y), v_at(x, y));
                    let (w, h) = PRINT;
                    for (i, (d, out)) in (0i32..).zip(depth.iter_mut().zip(color)) {
                        let z = near(i);
                        if z >= *d {
                            let k = i as f32;
                            let column = (((u + du * k) * w as f32) as usize).min(w - 1);
                            let line = (((v + dv * k) * h as f32) as usize).min(h - 1);
                            (*d, *out) = (z, pack(shade(self.print[line * w + column], l + dl * k)));
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(z: f32, tilt: f32, color: Color32) -> [Side; 1] {
        let v = |x: f32, y: f32| Vertex { x, y, z: z + tilt * x, light: 1.0, u: 0.0, v: 0.0 };
        let p = [v(0.0, 0.0), v(8.0, 0.0), v(8.0, 8.0), v(0.0, 8.0)];
        [Side { at: p, paint: Paint::Flat(color) }]
    }

    #[test]
    fn nearest_part_wins_in_any_order() {
        let (red, blue) = (Color32::RED, Color32::BLUE);
        // Two sides that cross in the middle of the picture.
        let (a, b) = (square(4.0, 0.0, red), square(0.0, 1.0, blue));
        for fine in [1, 2] {
            for list in [[a, b].concat(), [b, a].concat()] {
                let scale = |t: &Side| Side { at: t.at.map(|v| Vertex { x: v.x * fine as f32, y: v.y * fine as f32, ..v }), ..*t };
                let list: Vec<_> = list.iter().map(scale).collect();
                let image = Raster::new().draw(&list, [8, 8], fine, Color32::BLACK);
                for (i, c) in image.pixels().iter().enumerate() {
                    assert_eq!(*c, if i % 8 < 4 { red } else { blue }, "pixel {i}, {fine}");
                }
            }
        }
    }
}
