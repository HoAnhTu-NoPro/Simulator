//! What every simulated slave has in common above its EtherCAT controller.

use crate::od::*;
use crate::sii::{self, Kind};

/// Entries that one mapping object can hold.
const MAP_SIZE: usize = 40;
/// How long a click is held for the PLC, in seconds. Many PLC cycles fit in it.
const PULSE: f64 = 0.2;

pub trait Device {
    fn kind(&self) -> &'static Kind;
    fn od(&self) -> &Od;
    fn od_mut(&mut self) -> &mut Od;
    /// Current value of an object whose stored value is not enough.
    fn live(&self, _k: u32) -> Option<i64> {
        None
    }
    /// Accepts or refuses a value before it is stored.
    fn check(&self, _index: u16, _v: i64) -> Result<(), u32> {
        Ok(())
    }
    /// Called after an SDO changed an object.
    fn written(&mut self, _index: u16) {}
    fn advance(&mut self, t: f64);
    /// Called after every accepted output frame.
    fn new_outputs(&mut self, _t: f64, _period: f64) {}
    /// The master took the slave into OP.
    fn enter_op(&mut self);
    /// The orderly end: the master took the slave out of OP.
    fn leave_op(&mut self);
    /// The process data stopped without notice.
    fn comm_lost(&mut self);

    /// Bytes of an object, or an SDO abort code.
    fn read(&self, k: u32) -> Result<Vec<u8>, u32> {
        match k {
            0x100800 => return Ok(self.kind().name.into()),
            0x100900 => return Ok("1.0".into()),
            0x100A00 => return Ok(env!("CARGO_PKG_VERSION").into()),
            _ => {}
        }
        let o = self.od().find(k)?;
        let v = self.live(k).unwrap_or(o.val);
        Ok(v.to_le_bytes()[..(o.bits as usize).div_ceil(8)].to_vec())
    }

    fn write(&mut self, k: u32, data: &[u8], preop: bool) -> Result<(), u32> {
        if matches!(k, 0x100800 | 0x100900 | 0x100A00) {
            return Err(ABORT_READ_ONLY);
        }
        let (index, sub) = ((k >> 8) as u16, k as u8);
        let o = self.od().find(k)?;
        if !o.rw {
            return Err(ABORT_READ_ONLY);
        }
        if data.len() != (o.bits as usize).div_ceil(8) {
            return Err(ABORT_LENGTH);
        }
        let v = decode(index, data);
        let map = matches!(index, 0x1600 | 0x1601 | 0x1A00 | 0x1A01);
        match index {
            0x1C12 | 0x1C13 if !preop => return Err(ABORT_STATE),
            _ if map && !preop => return Err(ABORT_STATE),
            _ if map && sub == 0 && v > MAP_SIZE as i64 => return Err(ABORT_RANGE),
            _ if map && sub > 0 => {
                if self.od().val(index, 0) != 0 {
                    return Err(ABORT_STATE);
                }
                let padding = v >> 16 == 0;
                let fits = self.od().get((v >> 8) as u32).is_some_and(|m| m.bits as i64 == v & 0xFF && (m.rw || index >= 0x1A00));
                if !padding && !fits {
                    return Err(ABORT_NO_MAP);
                }
            }
            0x1C12 if sub == 0 && v > self.kind().rx.len() as i64 => return Err(ABORT_RANGE),
            0x1C13 if sub == 0 && v > self.kind().tx.len() as i64 => return Err(ABORT_RANGE),
            0x1C12 if sub > 0 && v != 0x1600 + sub as i64 - 1 => return Err(ABORT_RANGE),
            0x1C13 if sub > 0 && v != 0x1A00 + sub as i64 - 1 => return Err(ABORT_RANGE),
            _ => self.check(index, v)?,
        }
        self.od_mut().set(k, v);
        self.written(index);
        Ok(())
    }

    fn pack(&self, items: &[PdoItem], out: &mut [u8]) {
        out.fill(0);
        let mut p = 0;
        for it in items {
            let n = it.bits as usize;
            if p + n > out.len() * 8 {
                return;
            }
            if let Some(Ok(b)) = it.key.map(|k| self.read(k))
                && b.len() * 8 >= n
            {
                copy_bits(&b, 0, out, p, n);
            }
            p += n;
        }
    }

    fn unpack(&mut self, items: &[PdoItem], data: &[u8]) {
        let mut p = 0;
        for it in items {
            let n = it.bits as usize;
            if p + n > data.len() * 8 {
                return;
            }
            if let Some(k) = it.key {
                let mut b = [0u8; 8];
                copy_bits(data, p, &mut b, 0, n);
                self.od_mut().set(k, decode((k >> 8) as u16, &b[..n.div_ceil(8)]));
            }
            p += n;
        }
    }
}

/// The objects that describe the slave itself and its process data.
pub fn common_objects(kind: &Kind, device_type: i64) -> Od {
    let mut o = Od::default();
    for (i, s, bits, v) in [
        (0x1000, 0, 32, device_type),
        (0x1001, 0, 8, 0),
        (0x1018, 0, 8, 4),
        (0x1018, 1, 32, sii::VENDOR_ID as i64),
        (0x1018, 2, 32, kind.product as i64),
        (0x1018, 3, 32, kind.revision as i64),
        (0x1018, 4, 32, 1),
        (0x1C00, 0, 8, 4),
        (0x1C00, 1, 8, 1),
        (0x1C00, 2, 8, 2),
        (0x1C00, 3, 8, 3),
        (0x1C00, 4, 8, 4),
    ] {
        o.add(i, s, bits, false, v);
    }
    for i in [0x1C32, 0x1C33] {
        o.add(i, 0, 8, false, 6);
        o.add(i, 1, 16, true, 1);
        o.add(i, 2, 32, true, 0);
        o.add(i, 3, 32, true, 0);
        o.add(i, 4, 16, false, 7);
        o.add(i, 5, 32, false, 250_000);
        o.add(i, 6, 32, false, 0);
    }
    for (assign, list) in [(0x1C12, kind.rx), (0x1C13, kind.tx)] {
        o.add(assign, 0, 8, true, list.len() as i64);
        for (n, (pdo, _, _, entries)) in list.iter().enumerate() {
            o.add(assign, n as u8 + 1, 16, true, *pdo as i64);
            o.add(*pdo, 0, 8, true, entries.len() as i64);
            for i in 0..MAP_SIZE {
                o.add(*pdo, i as u8 + 1, 32, true, entries.get(i).map_or(0, |e| e.code() as i64));
            }
            // The window's own channels, with their highest subindex.
            for e in entries.iter().filter(|e| (0x2000..0x6000).contains(&e.index)) {
                o.add(e.index, e.sub, e.bits, assign == 0x1C12, 0);
                if e.sub > 0 {
                    o.add(e.index, 0, 8, false, e.sub as i64);
                }
            }
        }
    }
    o
}

/// Buttons of the window as the PLC sees them in 0x2000.
#[derive(Default)]
pub struct Buttons {
    held: [bool; 8],
    /// Until when a click counts as held.
    pulse: [f64; 8],
}

impl Buttons {
    pub fn get(&self, sub: u8, t: f64) -> bool {
        let i = sub as usize - 1;
        self.held[i] || t < self.pulse[i]
    }
    pub fn hold(&mut self, sub: u8, on: bool) {
        self.held[sub as usize - 1] = on;
    }
    pub fn click(&mut self, sub: u8, t: f64) {
        self.pulse[sub as usize - 1] = t + PULSE;
    }
}

/// Publishes the entries of the window, in the order of 0x2001.
pub fn set_entries(od: &mut Od, values: &[f64]) {
    for (i, &v) in values.iter().enumerate() {
        od.set(key(0x2001, i as u8 + 1), (v as f32).to_bits() as i64);
    }
}
