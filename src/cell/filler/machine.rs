//! Boxes, belt, stop and sensors.

use super::*;

const BELT_VEL: f64 = 300.0;
const SIZE: f64 = 200.0;
const TOP: f64 = 700.0;

/// Fields are read by the scene.
#[derive(Clone)]
pub struct Line {
    /// Middles of the boxes along X; the stop holds one at 0.
    pub boxes: Vec<f64>,
    pub pushed: Vec<f64>,
    pub travel: f64,
    wait: f64,
    done: u32,
    crash: Option<&'static str>,
    faults: u32,
    off: bool,
}

impl Line {
    pub fn new() -> Line {
        Line { boxes: Vec::new(), pushed: Vec::new(), travel: 0.0, wait: 0.0, done: 0, crash: None, faults: 0, off: false }
    }
}

impl Machine for Line {
    fn copy(&self) -> Box<dyn Machine> {
        Box::new(self.clone())
    }

    fn step(&mut self, dt: f64, out: Bits, axes: [f64; 3], r: &[f64]) {
        self.wait += dt;
        if self.wait >= r[set::Every] && self.boxes.last().is_none_or(|x| *x > -900.0 + SIZE) {
            self.wait = 0.0;
            self.boxes.push(-900.0);
        }
        let push = axes[0];
        let run = if out.output(Out::Belt) { BELT_VEL * dt } else { 0.0 };
        self.travel += run;
        let mut end = 0.0;
        for x in &mut self.boxes {
            if push > 5.0 && *x + run > -SIZE && *x < -20.0 {
                self.crash = Some("Thùng kế tiếp đâm vào tay đẩy");
            }
            *x = (*x + run).min(end);
            end = *x - SIZE - 10.0;
        }
        if push > 250.0 && self.boxes.first().is_some_and(|x| *x == 0.0) {
            self.boxes.remove(0);
            self.done += 1;
            self.pushed.push(0.0);
        }
        self.off = push > 250.0;
        self.pushed.iter_mut().for_each(|t| *t += dt);
        self.pushed.retain(|t| *t < 1.5);
    }

    fn sensors(&self) -> Bits {
        let mut b = Bits::default();
        let eye = self.boxes.first().is_some_and(|x| *x > -10.0) && self.faults & 1 == 0;
        b.set(In::BoxAtStop as u8, eye);
        b.set(In::BoxOff as u8, self.off);
        b
    }

    fn crash(&self) -> Option<&'static str> {
        self.crash
    }
    fn clear(&mut self) {
        *self = Line { faults: self.faults, done: self.done, ..Line::new() };
    }
    fn faults(&mut self) -> &mut u32 {
        &mut self.faults
    }
    fn made(&self) -> u32 {
        self.done
    }
    fn draw(&self, c: &mut Scene, s: &Shown) {
        scene::draw(self, c, s, [SIZE, TOP]);
    }
    fn names(&self, s: &Shown) -> Vec<(Point, &'static str)> {
        scene::names(s)
    }
}
