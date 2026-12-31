//! The built-in program that runs the machine without a PLC. The CODESYS sample
//! has the same steps.
//!
//! Written so that it translates line by line: step numbers, timers in seconds,
//! and no knowledge of the machine beyond its sensors.

use super::*;

/// Longest wait for a cylinder, for an axis that stands still, or between two
/// signs of a transfer.
const TIMEOUT: f64 = 10.0;
/// A standing axis this close to its goal has arrived.
const IN_POSITION: f64 = 0.5;
const STILL_CYCLES: u32 = 3;
const RELEASE_TIME: f64 = 0.2;
const SETTLE_TIME: f64 = 0.2;

#[derive(Clone, Default)]
pub struct Auto {
    pub status: Status,
    running: bool,
    error: u16,
    /// Started since the last fresh cycle, and: the machine was emptied, so the
    /// next Reset has to begin a fresh cycle.
    begun: bool,
    restart: bool,
    /// Last state of two eyes, for their falling edges.
    press_old: bool,
    row_in_old: bool,
    /// Cycles for which each axis has stood still.
    still: [u32; 3],
    /// Goals of the axes; each is written by one station at a time.
    turn_goal: f64,
    push_goal: f64,
    hoist_goal: f64,
    /// Valves; they keep their state when the program stops.
    clamp: bool,
    pusher: bool,
    squeeze: bool,
    press: bool,
    plate: bool,

    /// A bag is between the end of the press belt and the row belt.
    in_zone: bool,
    turn_step: u16,
    turn_t: f64,

    row_step: u16,
    row_t: f64,
    /// Bags in the row that is being gathered, and which row of which layer it is.
    bags: u32,
    row_no: u32,
    layer_no: u32,
    /// The layer after that one, fixed early because bags for it may be on the way.
    next_layer: u32,
    /// Layers of the pallet for which rows are being gathered.
    row_layers: u32,
    /// How long the row has looked complete.
    full_t: f64,
    /// How long the last bag needed to pass the eye before the row belt.
    pass_t: f64,

    layer_step: u16,
    layer_t: f64,
    /// Rows on the split plate and layers on the pallet.
    rows: u32,
    layers: u32,

    pallet_step: u16,
    pallet_t: f64,
    /// The leaving pallet has reached the outfeed.
    leaving: bool,
    pallets: u32,
    /// Settings of the current pallet; new ones hold from the next pallet on.
    set_layers: u32,
    set_height: f64,
    /// Lowers the hoist further than the settings say when the bags are thicker.
    extra: f64,

    /// Supply of the waiting pallet: 0 idle, 1 release, 2 convey.
    supply_step: u16,
    supply_t: f64,
}

impl Auto {
    pub fn new() -> Auto {
        Auto::default()
    }

    /// One cycle of `dt` seconds. Returns the outputs and where the axes should go;
    /// `None` leaves an axis where it is and stops it.
    pub fn step(&mut self, dt: f64, inp: Bits, axes: [Axis; 3], recipe: &Recipe) -> (Bits, [Option<Goal>; 3]) {
        let on = |i: In| inp.input(i);

        for i in 0..3 {
            self.still[i] = if axes[i].moving { 0 } else { (self.still[i] + 1).min(STILL_CYCLES) };
        }

        // ---- errors and buttons ----
        if on(In::Reset) && on(In::EstopOk) && on(In::MachineOk) {
            self.error = 0;
            if self.restart {
                *self = Auto { still: self.still, pallets: self.pallets, ..Auto::new() };
            }
        }
        if !on(In::MachineOk) {
            self.error = ERR_CRASH;
            self.restart = self.begun;
        } else if self.error == ERR_CRASH && !self.begun {
            self.error = 0; // nothing was started, so nothing has to be reset
        }
        if !on(In::EstopOk) && self.error == 0 {
            self.error = ERR_ESTOP;
        }
        if on(In::Stop) || self.error != 0 {
            self.running = false;
        } else if on(In::Start) && !self.running {
            self.running = true;
            if !self.begun {
                self.begun = true;
                self.row_layers = recipe.layers;
            }
            self.turn_t = 0.0;
            self.row_t = 0.0;
            self.layer_t = 0.0;
            self.pallet_t = 0.0;
            self.supply_t = 0.0;
        }
        if self.running && !(axes[TURN].ready && axes[PUSH].ready && axes[HOIST].ready) {
            self.stop_with(ERR_AXIS);
        }

        // ---- bags that pass the eyes, also in the cycle of a stop ----
        if self.begun {
            if self.press_old && !on(In::BagPress) {
                self.in_zone = true;
            }
            if on(In::BagRowIn) && !self.row_in_old {
                self.pass_t = 0.0;
            }
            if self.row_in_old && !on(In::BagRowIn) {
                self.bags += 1;
                self.in_zone = false;
                if self.turn_step == 50 {
                    self.turn_to(0);
                }
            }
        }
        self.press_old = on(In::BagPress);
        self.row_in_old = on(In::BagRowIn);

        if self.running {
            if on(In::BagRowIn) {
                self.pass_t += dt;
            }
            self.turn_station(dt, inp, axes);
            self.row_station(dt, inp, axes, recipe);
            self.layer_station(dt, inp, axes);
            self.pallet_station(dt, inp, axes, recipe);
            self.supply(dt, inp);
        }

        // ---- outputs ----
        let run = self.running;
        let press_belt = run && !(on(In::BagPress) && self.in_zone);
        let entering = self.pallet_step == 10 && self.arrived(axes, HOIST, 0.0);
        let mut out = Bits::default();
        out.set(Out::BagRequest as u8, press_belt);
        out.set(Out::InfeedBelt as u8, press_belt);
        out.set(Out::PressBelt as u8, press_belt);
        out.set(Out::TurnBelt as u8, run && (self.turn_step == 0 || self.turn_step == 50));
        out.set(Out::RowBelt as u8, run && (self.row_step == 0 || self.row_step == 50));
        out.set(Out::ClampClose as u8, self.clamp);
        out.set(Out::PusherDown as u8, self.pusher);
        out.set(Out::SqueezeClose as u8, self.squeeze);
        out.set(Out::PressDown as u8, self.press);
        out.set(Out::PlateOpen as u8, self.plate);
        out.set(Out::PalletRelease as u8, run && self.supply_step == 1);
        out.set(Out::PalletBelt as u8, run && (self.supply_step == 2 || entering));
        out.set(Out::HoistRollers as u8, run && (self.pallet_step == 60 || entering));
        out.set(Out::Outfeed as u8, run);
        out.set(Out::LampGreen as u8, run);
        out.set(Out::LampRed as u8, self.error != 0);

        let mut goals = [None; 3];
        if run {
            goals[TURN] = Some(Goal { pos: self.turn_goal, vel: recipe.turn_vel, acc: recipe.turn_acc });
            goals[PUSH] = Some(Goal { pos: self.push_goal, vel: recipe.push_vel, acc: recipe.push_acc });
            goals[HOIST] = Some(Goal { pos: self.hoist_goal, vel: recipe.hoist_vel, acc: recipe.hoist_acc });
        }

        self.status = Status {
            running: self.running,
            error: self.error,
            step: [self.turn_step, self.row_step, self.layer_step, self.pallet_step],
            bags: self.bags as u16,
            rows: self.rows as u16,
            layers: self.layers as u16,
            pallets: self.pallets as u16,
        };
        (out, goals)
    }

    // ---- turn station ----

    fn turn_station(&mut self, dt: f64, inp: Bits, axes: [Axis; 3]) {
        let on = |i: In| inp.input(i);
        self.turn_t += dt;
        match self.turn_step {
            0 => {
                self.turn_t = 0.0;
                self.turn_goal = 0.0;
                if on(In::BagRowIn) {
                    // It slipped past the clamp unseen. A bag that needs no turn may go on,
                    // but not before the row belt takes it.
                    if !self.bag_row().1 {
                        self.turn_to(40);
                    }
                    self.stop_with(ERR_TURN);
                } else if on(In::BagTurn) {
                    self.turn_to(if self.bag_row().1 { 10 } else { 40 });
                }
            }
            10 => {
                if axes[TURN].moving {
                    self.turn_t = 0.0;
                }
                if self.arrived(axes, TURN, 0.0) {
                    self.clamp = true;
                }
                if self.clamp && on(In::ClampClosed) {
                    self.turn_goal = 90.0;
                    self.turn_to(20);
                }
            }
            20 => {
                if axes[TURN].moving {
                    self.turn_t = 0.0;
                }
                if self.arrived(axes, TURN, 90.0) {
                    if on(In::BagTurn) {
                        // A turned bag is too short to reach the eye: the clamp missed it.
                        self.stop_with(ERR_TURN);
                    } else {
                        self.clamp = false;
                        self.turn_to(30);
                    }
                }
            }
            30 => {
                if on(In::ClampOpen) {
                    self.turn_goal = 0.0;
                    self.turn_to(40);
                }
            }
            40 => {
                self.turn_t = 0.0;
                let takes = self.row_step == 0 || self.row_step == 50;
                if takes && on(In::PusherUp) && self.bags < self.gathered_row().0 {
                    self.pass_t = 0.0;
                    self.turn_to(50);
                }
            }
            _ => {
                // Ends with the falling edge of BagRowIn, see `step`. The time runs
                // from the last eye that the bag reached.
                if on(In::BagRowIn) && self.pass_t <= dt {
                    self.turn_t = 0.0;
                }
            }
        }
        if self.turn_t > TIMEOUT {
            self.stop_with(ERR_TURN);
        }
    }

    fn turn_to(&mut self, step: u16) {
        self.turn_step = step;
        self.turn_t = 0.0;
    }

    /// Number of bags of the row on the row belt, and whether they are turned.
    fn gathered_row(&self) -> (u32, bool) {
        rows(self.layer_no)[self.row_no as usize]
    }

    /// The same for the row to which the bag at the clamp belongs.
    fn bag_row(&self) -> (u32, bool) {
        if self.bags < self.gathered_row().0 {
            self.gathered_row()
        } else if self.row_no == 0 {
            rows(self.layer_no)[1]
        } else {
            rows(self.next_layer)[0]
        }
    }

    // ---- row station ----

    fn row_station(&mut self, dt: f64, inp: Bits, axes: [Axis; 3], recipe: &Recipe) {
        let on = |i: In| inp.input(i);
        self.row_t += dt;
        match self.row_step {
            0 => {
                self.push_goal = 0.0;
                if self.bags < self.gathered_row().0 {
                    self.row_t = 0.0;
                }
                if self.bags >= self.gathered_row().0 && on(In::BagRowEnd) && on(In::RowFull) {
                    self.full_t += dt;
                } else {
                    self.full_t = 0.0;
                }
                // The last bag still has 50 mm to go. It needed `pass_t` for 400 or
                // 600 mm, so this waits long enough at any belt speed.
                if self.full_t > SETTLE_TIME + self.pass_t / 6.0 {
                    self.full_t = 0.0;
                    self.row_to(10);
                }
            }
            10 => {
                self.row_t = 0.0;
                if self.rows < 2 && self.layer_step == 0 && on(In::PlateClosed) && on(In::SqueezeOpen) && self.arrived(axes, PUSH, 0.0) {
                    self.pusher = true;
                    self.row_to(20);
                }
            }
            20 => {
                if on(In::PusherDown) {
                    let mut depth = row_depth(self.gathered_row().1);
                    if self.row_no == 1 {
                        depth += row_depth(rows(self.layer_no)[0].1);
                    }
                    self.push_goal = PUSH_END + LAYER_Y - depth;
                    self.row_to(30);
                }
            }
            30 => {
                if axes[PUSH].moving {
                    self.row_t = 0.0;
                }
                if self.arrived(axes, PUSH, self.push_goal) {
                    self.pusher = false;
                    self.row_to(40);
                }
            }
            40 => {
                if on(In::PusherUp) {
                    self.push_goal = 0.0;
                    self.rows += 1;
                    self.bags = 0;
                    if self.row_no == 0 {
                        self.row_no = 1;
                        self.next_layer = if self.layer_no + 1 < self.row_layers { self.layer_no + 1 } else { 0 };
                    } else {
                        self.row_no = 0;
                        self.layer_no = self.next_layer;
                        if self.layer_no == 0 {
                            self.row_layers = recipe.layers;
                        }
                    }
                    self.row_to(50);
                }
            }
            _ => {
                if axes[PUSH].moving {
                    self.row_t = 0.0;
                }
                if self.arrived(axes, PUSH, 0.0) {
                    self.row_to(0);
                }
            }
        }
        if self.row_t > TIMEOUT {
            self.stop_with(ERR_ROW);
        }
    }

    fn row_to(&mut self, step: u16) {
        self.row_step = step;
        self.row_t = 0.0;
    }

    // ---- layer station ----

    fn layer_station(&mut self, dt: f64, inp: Bits, axes: [Axis; 3]) {
        let on = |i: In| inp.input(i);
        self.layer_t += dt;
        match self.layer_step {
            0 => {
                self.layer_t = 0.0;
                if self.rows >= 2 {
                    self.squeeze = true;
                    self.layer_to(10);
                }
            }
            10 => {
                if on(In::SqueezeClosed) {
                    self.layer_to(20);
                }
            }
            20 => {
                self.layer_t = 0.0; // the pallet station watches the hoist
                if self.pallet_step == 30 && self.layers < self.set_layers && self.arrived(axes, HOIST, self.receive(self.layers)) {
                    self.plate = true;
                    self.layer_to(30);
                }
            }
            30 => {
                if on(In::PlateOpen) && !on(In::LayerOnPlate) {
                    self.rows = 0;
                    self.layers += 1;
                    self.press = true;
                    self.layer_to(40);
                }
            }
            40 => {
                if on(In::PressDown) {
                    self.press = false;
                    self.layer_to(50);
                }
            }
            50 => {
                if on(In::PressUp) {
                    self.hoist_goal = if self.layers < self.set_layers { self.receive(self.layers) } else { 0.0 };
                    self.layer_to(60);
                }
            }
            60 => {
                if axes[HOIST].moving {
                    self.layer_t = 0.0;
                }
                if self.arrived(axes, HOIST, self.hoist_goal) {
                    if !on(In::StackHigh) {
                        self.plate = false;
                        self.squeeze = false;
                        self.layer_to(70);
                    } else if self.hoist_goal > 0.0 {
                        self.extra += 10.0;
                        self.hoist_goal = self.receive(self.layers);
                    }
                }
            }
            _ => {
                if on(In::PlateClosed) && on(In::SqueezeOpen) {
                    self.layer_to(0);
                }
            }
        }
        if self.layer_t > TIMEOUT {
            self.stop_with(ERR_LAYER);
        }
    }

    fn layer_to(&mut self, step: u16) {
        self.layer_step = step;
        self.layer_t = 0.0;
    }

    /// Hoist position at which the pallet takes the next layer onto `n` others.
    fn receive(&self, n: u32) -> f64 {
        let pos = HOIST_TOP - PALLET_HEIGHT - GAP - n as f64 * self.set_height - self.extra;
        if pos > 0.0 { pos } else { 0.0 }
    }

    // ---- pallet station ----

    fn pallet_station(&mut self, dt: f64, inp: Bits, axes: [Axis; 3], recipe: &Recipe) {
        let on = |i: In| inp.input(i);
        self.pallet_t += dt;
        match self.pallet_step {
            0 => {
                self.pallet_t = 0.0;
                self.hoist_goal = 0.0;
                if on(In::PalletOnHoist) {
                    self.pallet_to(40); // left there by someone else: out with it
                } else if on(In::PalletWaiting) && self.supply_step == 0 {
                    self.pallet_to(10);
                }
            }
            10 => {
                if axes[HOIST].moving {
                    self.pallet_t = 0.0;
                }
                if on(In::PalletOnHoist) {
                    self.layers = 0;
                    self.set_layers = self.row_layers;
                    self.set_height = recipe.bag_height;
                    self.extra = 0.0;
                    self.hoist_goal = self.receive(0);
                    self.pallet_to(20);
                }
            }
            20 => {
                if axes[HOIST].moving {
                    self.pallet_t = 0.0;
                }
                if self.arrived(axes, HOIST, self.hoist_goal) {
                    self.pallet_to(30);
                }
            }
            30 => {
                // The layer station moves the hoist, and has taken it down in the end.
                self.pallet_t = 0.0;
                if self.layers >= self.set_layers && (self.layer_step == 70 || self.layer_step <= 20) {
                    self.pallet_to(40);
                }
            }
            40 => {
                self.hoist_goal = 0.0;
                if axes[HOIST].moving {
                    self.pallet_t = 0.0;
                }
                if self.arrived(axes, HOIST, 0.0) {
                    self.pallet_to(50);
                }
            }
            50 => {
                self.pallet_t = 0.0;
                if on(In::OutfeedFree) {
                    self.leaving = false;
                    self.pallet_to(60);
                }
            }
            _ => {
                if !on(In::OutfeedFree) {
                    self.leaving = true;
                }
                if self.leaving {
                    self.pallet_t = 0.0; // pallets ahead may stand until someone takes them
                    if on(In::OutfeedFree) && !on(In::PalletOnHoist) {
                        self.pallets += 1;
                        self.layers = 0;
                        self.pallet_to(0);
                    }
                }
            }
        }
        if self.pallet_t > TIMEOUT {
            self.stop_with(ERR_PALLET);
        }
    }

    fn pallet_to(&mut self, step: u16) {
        self.pallet_step = step;
        self.pallet_t = 0.0;
    }

    /// Keeps an empty pallet at the waiting position while another one is stacked.
    fn supply(&mut self, dt: f64, inp: Bits) {
        let on = |i: In| inp.input(i);
        self.supply_t += dt;
        match self.supply_step {
            0 => {
                self.supply_t = 0.0;
                if !on(In::PalletWaiting) && on(In::PalletStock) && self.pallet_step != 10 {
                    self.supply_step = 1;
                }
            }
            1 => {
                if self.supply_t > RELEASE_TIME {
                    self.supply_step = 2;
                    self.supply_t = 0.0;
                }
            }
            _ => {
                if on(In::PalletWaiting) {
                    self.supply_step = 0;
                } else if self.supply_t > TIMEOUT {
                    self.supply_step = 0; // the next start releases another one
                    self.stop_with(ERR_PALLET);
                }
            }
        }
    }

    // ---- helpers ----

    fn stop_with(&mut self, error: u16) {
        self.running = false;
        if self.error == 0 {
            self.error = error;
        }
    }

    /// The axis stands at `goal`.
    fn arrived(&self, axes: [Axis; 3], i: usize, goal: f64) -> bool {
        self.still[i] >= STILL_CYCLES && (axes[i].pos - goal).abs() < IN_POSITION
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, Function};
    use crate::device::Device;
    use crate::esc::Bus;

    const DT: f64 = 0.004;

    #[derive(Clone)]
    struct Rig {
        m: Machine,
        a: Auto,
        r: Recipe,
        pos: [f64; 3],
        vel: [f64; 3],
        acc: [f64; 3],
        ready: [bool; 3],
        /// Axes that have power but do not move.
        stuck: [bool; 3],
        /// The cable in front of the last module is cut: the program keeps the last
        /// inputs of the pallet station, and its outputs are off.
        cut: bool,
        seen: Bits,
        out: Bits,
        goals: [Option<Goal>; 3],
        t: f64,
        /// Signals on their way from the sensors and to the valves, for a slow fieldbus.
        wire: Vec<(Bits, Bits)>,
    }

    impl Rig {
        fn new(r: Recipe) -> Rig {
            Rig { m: Machine::new(), a: Auto::new(), r, pos: [0.0; 3], vel: [0.0; 3], acc: [1e3; 3], ready: [true; 3], stuck: [false; 3], cut: false, seen: Bits(0), out: Bits(0), goals: [None; 3], t: 0.0, wire: vec![] }
        }
        fn started(r: Recipe) -> Rig {
            let mut g = Rig::new(r);
            g.press(In::Start);
            g
        }
        fn step(&mut self, button: Option<In>) {
            self.t += DT;
            let mut inp = self.m.inputs();
            if let Some(w) = self.wire.first() {
                (inp, _) = *w;
            }
            if self.cut {
                MODULES[2].inputs.iter().for_each(|i| inp.set(*i as u8, self.seen.input(*i)));
            }
            self.seen = inp;
            if let Some(b) = button {
                inp.set(b as u8, true);
            }
            let axes = std::array::from_fn(|i| Axis { pos: self.pos[i], ready: self.ready[i], moving: self.vel[i].abs() > 0.5 });
            (self.out, self.goals) = self.a.step(DT, inp, axes, &self.r);
            for i in 0..3 {
                let (goal, vmax, acc) = self.goals[i].map_or((None, 0.0, self.acc[i]), |g| (Some(g.pos), g.vel, g.acc));
                self.acc[i] = acc;
                let d = goal.map_or(0.0, |g| g - self.pos[i]);
                let want = d.signum() * vmax.min((1.9 * acc * d.abs()).sqrt()).min(d.abs() / DT);
                self.vel[i] += (want - self.vel[i]).clamp(-acc * DT, acc * DT);
                if self.stuck[i] {
                    self.vel[i] = 0.0;
                }
                self.pos[i] += self.vel[i] * DT;
                if goal.is_some() && d.abs() < 0.05 {
                    self.vel[i] = 0.0;
                }
            }
            let mut act = self.out;
            if self.cut {
                MODULES[2].outputs.iter().for_each(|o| act.set(*o as u8, false));
            }
            if !self.wire.is_empty() {
                act = self.wire.remove(0).1;
                self.wire.push((self.m.inputs(), self.out));
            }
            self.m.step(DT, act, self.pos, &self.r);
        }
        fn run(&mut self, t: f64) {
            (0..(t / DT) as usize).for_each(|_| self.step(None));
        }
        fn press(&mut self, b: In) {
            (0..50).for_each(|_| self.step(Some(b)));
        }
        fn sound(&self) {
            assert_eq!((self.m.crash, self.a.status.error), (None, 0), "at {:.2} s, {:?}", self.t, self.a.status);
        }
        /// Runs until `done`, and checks that nothing goes wrong on the way.
        fn until(&mut self, limit: f64, mut done: impl FnMut(&Rig) -> bool) {
            let end = self.t + limit;
            while !done(self) {
                self.step(None);
                self.sound();
                assert!(self.t < end, "stuck in {:?}", self.a.status);
            }
        }
    }

    fn size(b: &Bag) -> [f64; 2] {
        if b.angle == 90.0 { [BAG_WIDTH, BAG_LENGTH] } else { [BAG_LENGTH, BAG_WIDTH] }
    }

    /// Every layer is full and tidy, lies flat, and bonds with the one below.
    fn check_stack(p: &Pallet, layers: u32, height: f64) {
        assert_eq!((p.layers, p.bags.len()), (layers, 5 * layers as usize));
        for n in 0..layers {
            let z = p.z + PALLET_HEIGHT + n as f64 * height;
            let layer: Vec<_> = p.bags.iter().filter(|b| (b.at[2] - z).abs() < 0.01 && b.height == height).collect();
            assert_eq!(layer.len(), 5, "layer {n}");
            for (i, a) in layer.iter().enumerate() {
                assert!(a.angle == 0.0 || a.angle == 90.0);
                for (k, middle) in [(0, p.x), (1, LAYER_MID_Y)] {
                    let room = [LAYER_X, LAYER_Y][k] / 2.0;
                    assert!((a.at[k] - middle).abs() + size(a)[k] / 2.0 < room + 0.01, "{a:?}");
                }
                let apart = |b: &Bag, k: usize| (a.at[k] - b.at[k]).abs() > (size(a)[k] + size(b)[k]) / 2.0 - 0.01;
                assert!(layer[..i].iter().all(|b| apart(b, 0) || apart(b, 1)));
            }
            let far_row = layer.iter().min_by(|a, b| a.at[1].total_cmp(&b.at[1])).unwrap();
            assert_eq!(far_row.angle == 90.0, rows(n)[0].1, "layer {n}");
        }
    }

    /// The pallet that left the hoist last.
    fn newest(m: &Machine) -> &Pallet {
        m.pallets.iter().filter(|p| p.x > HOIST_X + 700.0).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap()
    }

    fn quick() -> Recipe {
        Recipe { layers: 3, bag_height: 90.0, belt_vel: 1000.0, bag_interval: 0.5, ..Recipe::default() }
    }

    /// Checks each pallet when it stands on the outfeed, and gives the times.
    fn full_run(r: Recipe, pallets: u16) -> Vec<f64> {
        let (layers, height) = (r.layers, r.bag_height);
        let mut g = Rig::started(r);
        let mut times = Vec::new();
        for n in 1..=pallets {
            g.until(600.0, |g| g.a.status.pallets == n);
            check_stack(g.m.pallets.iter().max_by(|a, b| a.x.total_cmp(&b.x)).unwrap(), layers, height);
            times.push(g.t);
        }
        g.until(30.0, |g| g.m.taken == pallets as u32);
        times
    }

    #[test]
    fn two_pallets_with_the_default_recipe() {
        let t = full_run(Recipe::default(), 2);
        println!("pallets done after {t:.1?} s");
        assert!(t[1] - t[0] < 150.0);
    }

    #[test]
    fn other_recipes() {
        full_run(quick(), 3);
        full_run(Recipe { layers: 10, bag_height: 170.0, bag_interval: 1.0, ..quick() }, 1);
        let slow = Recipe { layers: 1, belt_vel: 50.0, turn_vel: 5.0, push_vel: 30.0, hoist_vel: 60.0, ..Recipe::default() };
        full_run(slow, 1);
    }

    #[test]
    fn stop_and_start_at_any_moment() {
        let mut at = Rig::started(Recipe { layers: 2, ..quick() });
        while at.a.status.pallets == 0 {
            at.run(1.111);
            let mut g = at.clone();
            g.press(In::Stop);
            assert!(!g.a.status.running && g.goals == [None; 3]);
            g.run(1.0);
            g.press(In::Start);
            g.until(120.0, |g| g.a.status.pallets == 1);
            check_stack(&g.m.pallets[0], 2, 90.0);
        }
        // And again and again.
        let mut g = Rig::started(quick());
        for n in 0..2000 {
            g.run(0.05 + (n * 37 % 101) as f64 * 0.007);
            g.press(In::Stop);
            g.press(In::Start);
            g.sound();
            if g.a.status.pallets == 2 {
                return;
            }
        }
        panic!("stuck in {:?}", g.a.status);
    }

    #[test]
    fn missing_air_times_out_and_resumes() {
        let mut errors = Vec::new();
        let mut at = Rig::started(Recipe { layers: 1, ..quick() });
        at.run(3.0);
        for _ in 0..22 {
            at.run(1.05);
            let mut g = at.clone();
            g.m.faults.no_air = true;
            g.run(25.0);
            assert_eq!(g.m.crash, None);
            let e = g.a.status.error;
            assert!([ERR_TURN, ERR_ROW, ERR_LAYER].contains(&e), "{e} {:?}", g.a.status);
            assert!(!g.a.status.running && g.out.output(Out::LampRed) && !g.out.output(Out::LampGreen));
            errors.push(e);
            g.m.faults.no_air = false;
            g.press(In::Start);
            assert!(!g.a.status.running, "an error needs a reset first");
            g.press(In::Reset);
            g.press(In::Start);
            g.until(120.0, |g| g.a.status.pallets == 1);
        }
        for e in [ERR_TURN, ERR_ROW, ERR_LAYER] {
            assert!(errors.contains(&e), "{errors:?}");
        }
    }

    #[test]
    fn jam_and_dead_eye_stop_the_turn_station() {
        let mut g = Rig::started(quick());
        g.m.faults.bag_jam = true;
        g.run(40.0);
        assert_eq!((g.a.status.error, g.m.crash), (ERR_TURN, None));
        g.m.faults.bag_jam = false;
        g.press(In::Reset);
        g.press(In::Start);
        g.until(60.0, |g| g.a.status.step[2] > 0);

        let mut g = Rig::started(quick());
        g.m.faults.eye_dead = true;
        g.run(40.0);
        assert_eq!((g.a.status.error, g.m.crash), (ERR_TURN, None));
        g.m.faults.eye_dead = false; // the first bag needs no turn
        g.press(In::Reset);
        g.press(In::Start);
        g.until(120.0, |g| g.a.status.pallets == 1);
    }

    #[test]
    fn emergency_stop_and_axis_fault() {
        for n in 0..12 {
            let mut g = Rig::started(quick());
            g.run(4.0 + 3.1 * n as f64);
            g.m.faults.estop = true;
            g.run(0.1);
            assert_eq!((g.a.status.error, g.a.status.running), (ERR_ESTOP, false));
            g.press(In::Reset);
            g.press(In::Start);
            assert_eq!((g.a.status.error, g.a.status.running), (ERR_ESTOP, false));
            g.m.faults.estop = false;
            g.press(In::Reset);
            g.press(In::Start);
            g.run(1.0);
            g.ready = [false; 3];
            g.run(0.1);
            assert_eq!(g.a.status.error, ERR_AXIS);
            g.ready = [true; 3];
            g.press(In::Reset);
            g.press(In::Start);
            g.until(120.0, |g| g.a.status.pallets == 1);
        }
    }

    /// Each fault comes when a station enters a step for the first time. The machine
    /// stops without a crash, and Reset and Start take it on to sound pallets.
    #[test]
    fn every_fault_at_every_step() {
        type Set = fn(&mut Rig, bool);
        let table: [(&str, Set, f64, &[u16]); 12] = [
            ("emergency stop", |g, on| g.m.faults.estop = on, 1.0, &[ERR_ESTOP]),
            ("no bags", |g, on| g.m.faults.no_bags = on, 1.0, &[]),
            ("bag jam", |g, on| g.m.faults.bag_jam = on, 12.0, &[ERR_TURN]),
            ("no air", |g, on| g.m.faults.no_air = on, 12.0, &[ERR_TURN, ERR_ROW, ERR_LAYER]),
            ("no air for a moment", |g, on| g.m.faults.no_air = on, 0.3, &[]),
            ("turn drive", |g, on| g.ready[TURN] = !on, 1.0, &[ERR_AXIS]),
            ("push drive", |g, on| g.ready[PUSH] = !on, 1.0, &[ERR_AXIS]),
            ("hoist drive", |g, on| g.ready[HOIST] = !on, 1.0, &[ERR_AXIS]),
            ("turn axis stuck", |g, on| g.stuck[TURN] = on, 12.0, &[ERR_TURN]),
            ("push axis stuck", |g, on| g.stuck[PUSH] = on, 12.0, &[ERR_ROW]),
            ("hoist stuck", |g, on| g.stuck[HOIST] = on, 12.0, &[ERR_LAYER, ERR_PALLET]),
            ("cable of the pallet station", |g, on| g.cut = on, 12.0, &[ERR_PALLET]),
        ];
        for (name, set, hold, codes) in table {
            let mut g = Rig::started(Recipe { layers: 2, forklift: false, ..quick() });
            let mut steps = Vec::new();
            let mut errors = Vec::new();
            let mut done = 0;
            while steps.len() < 27 && done < 8 {
                g.step(None);
                assert_eq!(g.m.crash, None, "{name}");
                if g.a.status.error != 0 {
                    // The time was nearly up when the fault went away.
                    assert!(codes.contains(&g.a.status.error), "{name}: {:?}", g.a.status);
                    g.press(In::Reset);
                    g.press(In::Start);
                }
                let step = g.a.status.step;
                let new: Vec<_> = (0..4).map(|i| (i, step[i])).filter(|s| !steps.contains(s)).collect();
                if !new.is_empty() {
                    steps.extend(new);
                    set(&mut g, true);
                    g.run(hold);
                    assert_eq!(g.m.crash, None, "{name} at {step:?}");
                    let e = g.a.status.error;
                    assert_eq!(g.a.status.running, e == 0);
                    if e != 0 {
                        assert!(codes.contains(&e), "{name} at {step:?} gives {e}");
                        assert!(g.goals == [None; 3] && !g.out.output(Out::Outfeed) && g.out.output(Out::LampRed));
                        errors.push(e);
                    }
                    set(&mut g, false);
                    g.run(0.1);
                    if g.a.status.error != 0 {
                        g.press(In::Reset);
                        g.press(In::Start);
                    }
                }
                if g.a.status.pallets > done {
                    done = g.a.status.pallets;
                    check_stack(newest(&g.m), 2, 90.0);
                    g.m.take_pallet();
                }
            }
            println!("{name}: {} steps, errors {errors:?}", steps.len());
            assert!(steps.len() >= 22 && done >= 1, "{name}: {steps:?}");
            assert!(codes.iter().all(|c| errors.contains(c)), "{name}: {errors:?}");
        }
    }

    /// The eye at the clamp fails and is repaired. A bag that needed no turn waits
    /// until the row belt takes it, even if the pusher was down. One that slipped
    /// past unturned keeps the machine from running until it is emptied.
    #[test]
    fn a_dead_eye_at_every_step() {
        let mut at = Rig::started(Recipe { layers: 2, ..quick() });
        let mut steps = Vec::new();
        let mut row = 0;
        let mut good = 0;
        let mut pushing = 0;
        while at.a.status.pallets < 1 {
            at.step(None);
            let step = at.a.status.step;
            let new = (0..4).any(|i| !steps.contains(&(i, step[i])));
            if !new && row == step[1] {
                continue;
            }
            row = step[1];
            steps.extend((0..4).map(|i| (i, step[i])));
            let mut g = at.clone();
            g.m.faults.eye_dead = true;
            while g.a.status.error == 0 {
                g.step(None);
            }
            assert_eq!((g.a.status.error, g.m.crash), (ERR_TURN, None), "at {step:?}");
            let straight = !g.a.bag_row().1;
            pushing += (straight && [20, 30, 40].contains(&g.a.status.step[1])) as u32;
            g.m.faults.eye_dead = false;
            g.press(In::Reset);
            g.press(In::Start);
            if straight {
                good += 1;
            } else {
                for _ in 0..3 {
                    g.run(20.0);
                    assert_eq!((g.a.status.error, g.m.crash), (ERR_TURN, None), "at {step:?}");
                    g.press(In::Reset);
                    g.press(In::Start);
                }
                g.m.clear();
                g.run(0.02);
                g.press(In::Reset);
                g.press(In::Start);
            }
            let done = g.a.status.pallets;
            g.until(200.0, |g| g.a.status.pallets == done + 1);
            check_stack(newest(&g.m), 2, 90.0);
        }
        println!("{good} went on at once, {pushing} of them while the pusher was down");
        assert!(good >= 5 && pushing >= 3);
    }

    /// The ends of all ranges that `Recipe::check` allows.
    #[test]
    fn the_limits_of_the_recipe() {
        let slow = Recipe { belt_vel: 50.0, turn_vel: 5.0, turn_acc: 10.0, push_vel: 10.0, push_acc: 10.0, hoist_vel: 5.0, hoist_acc: 10.0, bag_interval: 60.0, ..Recipe::default() };
        let fast = Recipe { belt_vel: 1000.0, turn_vel: 360.0, turn_acc: 2500.0, push_vel: 2000.0, push_acc: 8000.0, hoist_vel: 800.0, hoist_acc: 1800.0, bag_interval: 0.5, ..Recipe::default() };
        for (r, layers, bag_height) in [(&slow, 1, 60.0), (&slow, 1, 170.0), (&fast, 1, 60.0), (&fast, 10, 60.0), (&fast, 10, 170.0)] {
            let r = Recipe { layers, bag_height, ..r.clone() };
            r.check().unwrap();
            let mut g = Rig::started(r);
            g.until(20_000.0, |g| g.a.status.pallets == 1);
            check_stack(g.m.pallets.iter().max_by(|a, b| a.x.total_cmp(&b.x)).unwrap(), layers, bag_height);
        }
    }

    #[test]
    fn a_crash_leads_to_a_fresh_cycle() {
        for crash in [true, false] {
            for n in 0..12 {
                let mut g = Rig::started(quick());
                g.run(5.0 + 3.3 * n as f64);
                if crash {
                    g.m.crash = Some(Crash::BagAskew);
                    g.run(1.0);
                    g.press(In::Reset);
                    assert_eq!((g.a.status.error, g.a.status.running), (ERR_CRASH, false));
                }
                g.m.clear();
                g.run(0.02);
                assert_eq!(g.a.status.error, ERR_CRASH, "emptying the machine voids the counts");
                g.press(In::Reset);
                assert_eq!((g.a.status.step, g.a.status.bags, g.a.status.rows), ([0; 4], 0, 0));
                g.press(In::Start);
                let done = g.a.status.pallets;
                g.until(120.0, |g| g.a.status.pallets == done + 1);
                check_stack(&g.m.pallets[0], 3, 90.0);
            }
        }
    }

    /// Waiting for bags, for empty pallets, or for the forklift is no error.
    #[test]
    fn patient_steps_never_time_out() {
        let mut g = Rig::started(Recipe { layers: 1, forklift: false, ..quick() });
        g.m.faults.no_bags = true;
        g.run(60.0);
        g.sound();
        g.m.faults.no_bags = false;
        g.m.magazine = 3; // two are out already
        g.run(200.0);
        g.sound();
        assert_eq!((g.a.status.pallets, g.a.status.step[3], g.m.pallets.len()), (2, 60, 4));
        g.m.take_pallet();
        g.until(60.0, |g| g.a.status.pallets == 3);
        g.r.forklift = true;
        g.run(100.0);
        g.sound();
        assert_eq!((g.a.status.pallets, g.a.status.step[3], g.m.magazine), (5, 0, 0));
        g.m.magazine = MAGAZINE;
        g.until(60.0, |g| g.a.status.pallets == 6);
    }

    /// A PLC sees and acts some cycles late.
    #[test]
    fn late_signals_do_no_harm() {
        let mut g = Rig::new(quick());
        g.wire = vec![(g.m.inputs(), Bits(0)); 4];
        g.press(In::Start);
        g.until(200.0, |g| g.a.status.pallets == 2);
        check_stack(&g.m.pallets[0], 3, 90.0);
    }

    /// New settings in the middle of a pallet.
    #[test]
    fn a_changed_recipe_holds_from_the_next_pallet() {
        for (first, then) in [(60.0, 170.0), (90.0, 130.0), (130.0, 90.0)] {
            let mut g = Rig::started(Recipe { bag_height: first, layers: 4, ..quick() });
            g.until(100.0, |g| g.a.status.layers == 2);
            g.r.bag_height = then;
            g.r.layers = 3;
            g.until(200.0, |g| g.a.status.pallets == 1);
            assert_eq!(g.m.pallets[0].layers, 4);
            g.until(200.0, |g| g.a.status.pallets == 3);
            check_stack(g.m.pallets.iter().max_by(|a, b| a.x.total_cmp(&b.x)).unwrap(), 3, then);
        }
    }

    /// Through the bus with the real drives, as the window runs it.
    #[test]
    fn a_pallet_on_the_real_axes() {
        let mut setup = Config::default().pallet;
        let r = Recipe { layers: 3, ..quick() };
        setup.pallet = Some(r.clone());
        let mut b = Bus::open(Function::Pallet, &setup);
        let mut p = b.pallet.take().unwrap();
        let mut t = 0.0;
        let mut n = 0;
        while p.device.status().pallets < 1 {
            t += 0.01;
            n += 1;
            p.device.run(b.slaves.iter_mut().map(|s| &mut s.device).collect(), t);
            b.slaves.iter_mut().for_each(|s| s.device.advance(t));
            match n % 370 {
                50 => p.device.click(In::Start),
                0 => p.device.click(In::Stop),
                _ => {}
            }
            let s = p.device.status();
            assert!(p.device.machine.crash.is_none() && s.error == 0 && t < 180.0, "{t:.2} s: {s:?} {:?}", p.device.machine.crash);
        }
        check_stack(&p.device.machine.pallets[0], 3, 90.0);
    }

    /// Faults of the real drives in every step, cleared with the buttons of the window.
    #[test]
    fn faults_of_the_real_drives() {
        for axis in 0..3 {
            let mut setup = Config::default().pallet;
            setup.pallet = Some(Recipe { layers: 2, ..quick() });
            let mut b = Bus::open(Function::Pallet, &setup);
            let mut p = b.pallet.take().unwrap();
            let mut t = 0.0;
            let mut run = |b: &mut Bus, p: &mut crate::station::Station<Machine>, time: f64| {
                for _ in 0..(time / 0.01).round() as usize {
                    t += 0.01;
                    p.run(b.slaves.iter_mut().map(|s| &mut s.device).collect(), t);
                    b.slaves.iter_mut().for_each(|s| s.device.advance(t));
                }
                assert!(t < 400.0, "stuck in {:?}", p.status());
            };
            let p = &mut p.device;
            run(&mut b, p, 0.1);
            p.click(In::Start);
            let mut steps = Vec::new();
            while steps.len() < 27 && p.status().pallets < 3 {
                run(&mut b, p, 0.01);
                let s = p.status();
                assert_eq!((p.machine.crash, s.error), (None, 0), "{s:?}");
                let new: Vec<_> = (0..4).map(|i| (i, s.step[i])).filter(|s| !steps.contains(s)).collect();
                if new.is_empty() || !s.running {
                    continue;
                }
                steps.extend(new);
                b.slaves[axis].device.set_fault(crate::drive::ERR_USER);
                run(&mut b, p, 1.0);
                assert_eq!((p.status().error, p.status().running, p.machine.crash), (ERR_AXIS, false, None), "{s:?}");
                p.click(In::Reset);
                run(&mut b, p, 0.3);
                p.click(In::Start);
                run(&mut b, p, 0.05);
                assert!(p.status().running, "{s:?}");
            }
            println!("axis {axis}: {} steps", steps.len());
            assert!(steps.len() >= 25);
            while p.status().pallets < 3 {
                run(&mut b, p, 0.1);
                assert_eq!((p.machine.crash, p.status().error), (None, 0));
            }
            check_stack(newest(&p.machine), 2, 90.0);
        }
    }
}
