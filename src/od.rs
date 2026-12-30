//! Object dictionary storage and PDO packing.

use std::collections::HashMap;

pub const ABORT_COMMAND: u32 = 0x0504_0001;
pub const ABORT_UNSUPPORTED: u32 = 0x0601_0000;
pub const ABORT_READ_ONLY: u32 = 0x0601_0002;
pub const ABORT_NO_OBJECT: u32 = 0x0602_0000;
pub const ABORT_NO_MAP: u32 = 0x0604_0041;
pub const ABORT_LENGTH: u32 = 0x0607_0010;
pub const ABORT_NO_SUB: u32 = 0x0609_0011;
pub const ABORT_RANGE: u32 = 0x0609_0030;
pub const ABORT_STATE: u32 = 0x0800_0022;

/// Index and subindex in one number, as in a PDO mapping entry without its length.
pub const fn key(index: u16, sub: u8) -> u32 {
    (index as u32) << 8 | sub as u32
}

#[derive(Clone, Copy)]
pub struct Obj {
    pub bits: u8,
    pub rw: bool,
    pub val: i64,
}

#[derive(Default)]
pub struct Od(HashMap<u32, Obj>);

/// One mapped object, or padding when `key` is `None`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PdoItem {
    pub key: Option<u32>,
    pub bits: u8,
}

fn is_signed(index: u16) -> bool {
    matches!(
        index,
        0x605A | 0x6060 | 0x6061 | 0x6062 | 0x6063 | 0x6064 | 0x606B | 0x606C | 0x6071 | 0x6074 | 0x6077 | 0x607A
            | 0x607C | 0x607D | 0x6098 | 0x60B0 | 0x60B1 | 0x60B2 | 0x60BA..=0x60BD | 0x60C2 | 0x60F4 | 0x60FF
    )
}

pub fn decode(index: u16, b: &[u8]) -> i64 {
    let mut v = 0u64;
    for (i, x) in b.iter().take(8).enumerate() {
        v |= (*x as u64) << (8 * i);
    }
    if is_signed(index) && !b.is_empty() && b.len() < 8 {
        let sh = 64 - 8 * b.len();
        return ((v << sh) as i64) >> sh;
    }
    v as i64
}

pub fn get_bit(b: &[u8], i: usize) -> bool {
    b[i >> 3] >> (i & 7) & 1 != 0
}

pub fn set_bit(b: &mut [u8], i: usize, v: bool) {
    let m = 1 << (i & 7);
    if v { b[i >> 3] |= m } else { b[i >> 3] &= !m }
}

/// Copies `n` bits; whole bytes take the short way.
pub fn copy_bits(from: &[u8], from_bit: usize, to: &mut [u8], to_bit: usize, n: usize) {
    if from_bit % 8 == 0 && to_bit % 8 == 0 && n % 8 == 0 {
        to[to_bit / 8..][..n / 8].copy_from_slice(&from[from_bit / 8..][..n / 8]);
        return;
    }
    for i in 0..n {
        set_bit(to, to_bit + i, get_bit(from, from_bit + i));
    }
}

/// Length of a list of mapped objects in whole bytes.
pub fn byte_len(items: &[PdoItem]) -> usize {
    items.iter().map(|i| i.bits as usize).sum::<usize>().div_ceil(8)
}

impl Od {
    pub fn add(&mut self, index: u16, sub: u8, bits: u8, rw: bool, val: i64) {
        self.0.insert(key(index, sub), Obj { bits, rw, val });
    }

    pub fn get(&self, k: u32) -> Option<Obj> {
        self.0.get(&k).copied()
    }

    /// The object, or the SDO abort code that says what is missing.
    pub fn find(&self, k: u32) -> Result<Obj, u32> {
        self.get(k).ok_or(if self.has_index((k >> 8) as u16) { ABORT_NO_SUB } else { ABORT_NO_OBJECT })
    }

    /// Stored value of an object that is known to exist.
    pub fn val(&self, index: u16, sub: u8) -> i64 {
        self.0[&key(index, sub)].val
    }

    pub fn set(&mut self, k: u32, v: i64) {
        if let Some(o) = self.0.get_mut(&k) {
            o.val = v;
        }
    }

    fn has_index(&self, index: u16) -> bool {
        self.0.contains_key(&key(index, 0)) || self.0.contains_key(&key(index, 1))
    }

    /// Resolves the PDOs assigned in 0x1C12 or 0x1C13, at most `max` of them.
    pub fn mapping(&self, assign: u16, max: u8) -> Vec<PdoItem> {
        let mut items = Vec::new();
        for i in 1..=(self.val(assign, 0) as u8).min(max) {
            let pdo = self.val(assign, i) as u16;
            let Some(count) = self.get(key(pdo, 0)) else { continue };
            for j in 1..=count.val as u8 {
                let v = self.val(pdo, j) as u32;
                let k = v >> 8;
                items.push(PdoItem { key: self.0.contains_key(&k).then_some(k), bits: v as u8 });
            }
        }
        items
    }
}
