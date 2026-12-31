//! What the tests of the machines share: the machine with its program and the
//! simulated drives. The CODESYS block runs along and is compared in every cycle.

use super::*;
use crate::drive::Drive;
use crate::station::Station;

pub struct Rig {
    pub s: Station<Cell>,
    pub d: Vec<Drive>,
    pub t: f64,
}

impl Rig {
    pub fn new(spec: &'static Spec) -> Rig {
        Rig::with(spec, &[])
    }

    /// Commands reach the machine `lag` cycles of 4 ms late. With a real PLC on the
    /// network it is 3 to 6.
    pub fn late(spec: &'static Spec, values: &[(&str, f64)], lag: usize) -> Rig {
        let mut g = Rig::with(spec, values);
        g.s.machine.lag = lag;
        let recipe = g.s.recipe.clone();
        g.s = Station::new(g.s.machine, recipe);
        g
    }

    /// With other settings, by variable name.
    pub fn with(spec: &'static Spec, values: &[(&str, f64)]) -> Rig {
        let mut e = Settings::default();
        for (name, v) in values {
            assert!(spec.entries.iter().any(|e| e.var == *name), "no setting {name}");
            e.values.insert(name.to_string(), *v);
        }
        e.check(spec).unwrap();
        let mut cell = Cell::new(spec);
        cell.twin = true;
        Rig { s: Station::new(cell, e.recipe(spec)), d: spec.axis_configs().iter().map(Drive::new).collect(), t: 0.0 }
    }

    /// Changes a setting while the machine runs.
    #[allow(dead_code)]
    pub fn set(&mut self, name: &str, v: f64) {
        let k = self.s.machine.spec.entries.iter().position(|e| e.var == name).unwrap_or_else(|| panic!("no setting {name}"));
        let mut r = self.s.recipe.clone();
        r[k] = v as f32 as f64;
        self.s.set_recipe(&r);
    }

    pub fn run(&mut self, seconds: f64) {
        let end = self.t + seconds;
        while self.t < end {
            self.t += 0.004;
            self.s.run(self.d.iter_mut().collect(), self.t);
        }
    }

    /// Presses START, STOP or RESET.
    pub fn press(&mut self, button: u8) {
        self.s.click(button);
        self.run(0.25);
    }
    pub fn start(&mut self) {
        self.run(0.1);
        self.press(START);
    }

    pub fn status(&self) -> Status {
        self.s.status()
    }
    pub fn faults(&mut self) -> &mut u32 {
        self.s.machine.machine.faults()
    }
    pub fn crash(&self) -> Option<&'static str> {
        self.s.machine.machine.crash()
    }

    /// Runs until `done`, which must come within `limit` seconds without any error.
    #[track_caller]
    pub fn until(&mut self, limit: f64, done: impl Fn(&Rig) -> bool) {
        let end = self.t + limit;
        while !done(self) {
            self.run(0.004);
            self.sound();
            assert!(self.t < end, "stuck at {:.1} s in {}", self.t, self.where_it_is());
        }
    }

    #[track_caller]
    pub fn sound(&self) {
        assert!(self.crash().is_none() && self.status().error == 0, "at {:.2} s: {:?}, {}", self.t, self.crash(), self.where_it_is());
    }

    /// Steps in words, for messages.
    pub fn where_it_is(&self) -> String {
        let (s, spec) = (self.status(), self.s.machine.spec);
        let steps: Vec<_> = spec.stations.iter().zip(&s.steps).map(|(l, n)| format!("{} {n} ({})", l.name, (l.text)(*n))).collect();
        let axes: Vec<_> = self.d.iter().map(|d| format!("{:.1}", d.pos - d.offset)).collect();
        format!("error {}, {}, counters {:?}, axes {}", s.error, steps.join(", "), s.counters, axes.join(" "))
    }

    /// Clears the machine, resets and starts it again.
    pub fn recover(&mut self) {
        self.s.machine.estop = false;
        self.s.machine.clear();
        self.run(0.2);
        self.press(RESET);
        self.press(START);
        self.run(1.0);
    }

    /// Writes `target/shots/<name>.ppm` with the picture of view `k`.
    pub fn shot(&self, name: &str, k: usize, dark: bool) {
        let cell = &self.s.machine;
        let shown = Shown {
            axes: std::array::from_fn(|i| self.d[i].pos - self.d[i].offset),
            inputs: self.s.inputs(),
            outputs: self.s.outputs(),
            recipe: self.s.recipe.clone(),
            dark,
            modules: vec![(true, true); cell.spec.modules.len()],
        };
        let size = [1200, 800];
        let image = crate::gui::picture(cell, &shown, k, size);
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/shots");
        std::fs::create_dir_all(&folder).unwrap();
        let mut data = format!("P6 {} {} 255\n", size[0], size[1]).into_bytes();
        data.extend(image.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b()]));
        std::fs::write(folder.join(format!("{name}.ppm")), data).unwrap();
    }
}

/// Pictures of one machine: `SHOT="sorter 40 0 1" cargo test shots -- --ignored`
/// starts it, waits 40 s and draws the views 0 and 1.
#[test]
#[ignore]
fn shots() {
    let what = std::env::var("SHOT").expect("SHOT=\"id seconds view...\"");
    let mut words = what.split_whitespace();
    let id = words.next().unwrap();
    let spec = SPECS.into_iter().find(|s| s.id == id).unwrap();
    let mut g = Rig::new(spec);
    g.start();
    g.run(words.next().unwrap().parse().unwrap());
    println!("{:?} {}", g.crash(), g.where_it_is());
    for k in words {
        g.shot(&format!("{id}-{k}"), k.parse().unwrap(), false);
    }
}
