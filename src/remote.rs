//! A module with 16 inputs and 16 outputs, a slave of its own at a remote station.

use crate::device::{Device, common_objects};
use crate::od::*;
use crate::sii;
use crate::station::{Bits, Module, Signal};

pub struct Remote {
    od: Od,
    /// Numbers of the signals of the machine behind each channel.
    wired: [Vec<u8>; 2],
    op: bool,
    inputs: Bits,
}

impl Remote {
    pub fn new<I: Signal, O: Signal>(m: &Module<I, O>) -> Remote {
        let wired = [m.inputs.iter().map(|i| i.number()).collect(), m.outputs.iter().map(|o| o.number()).collect()];
        Remote { od: common_objects(&sii::IO, 0), wired, op: false, inputs: Bits::default() }
    }

    /// Takes the signals of this station out of all inputs of the machine.
    pub fn sense(&mut self, all: Bits) {
        for (n, i) in (1..).zip(&self.wired[0]) {
            self.inputs.set(n, all.get(*i));
        }
    }

    /// Adds the outputs of this module to those of the machine. Without a PLC they are off.
    pub fn drive(&self, all: &mut Bits) {
        for (n, o) in (1..).zip(&self.wired[1]) {
            all.set(*o, self.op && self.od.val(0x2010, n) != 0);
        }
    }

    fn reset(&mut self, op: bool) {
        self.op = op;
        for e in sii::IO_RX {
            self.od.set(e.key(), 0);
        }
    }
}

impl Device for Remote {
    fn kind(&self) -> &'static sii::Kind {
        &sii::IO
    }
    fn od(&self) -> &Od {
        &self.od
    }
    fn od_mut(&mut self) -> &mut Od {
        &mut self.od
    }
    fn live(&self, k: u32) -> Option<i64> {
        (0x200001..=0x200010).contains(&k).then(|| self.inputs.get(k as u8) as i64)
    }
    fn advance(&mut self, _t: f64) {}
    fn enter_op(&mut self) {
        self.reset(true);
    }
    fn leave_op(&mut self) {
        self.reset(false);
    }
    fn comm_lost(&mut self) {
        self.reset(false);
    }
}
