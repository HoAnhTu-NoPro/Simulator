//! EtherCAT slave controllers in a chain, as seen from one network port.

use crate::arm::{Arm, Move};
use crate::cell::{self, Cell};
use crate::config::{AxisConfig, Function, Setup};
use crate::device::Device;
use crate::drive::Drive;
use crate::group::Group;
use crate::od::*;
use crate::pallet;
use crate::pick;
use crate::path::{PathError, Shape};
use crate::remote::Remote;
use crate::sii;
use crate::station::{Bits, Plant, Station};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

pub const ETHER_TYPE: u16 = 0x88A4;
/// Simulated propagation delay between neighbours.
const HOP_NS: u64 = 600;
/// Length of the recorded motion, and the time between its samples.
pub const HISTORY_S: f64 = 10.0;
const SAMPLE_S: f64 = 0.01;

pub mod cmd {
    pub const APRD: u8 = 1;
    pub const APWR: u8 = 2;
    pub const APRW: u8 = 3;
    pub const FPRD: u8 = 4;
    pub const FPWR: u8 = 5;
    pub const FPRW: u8 = 6;
    pub const BRD: u8 = 7;
    pub const BWR: u8 = 8;
    pub const BRW: u8 = 9;
    pub const LRD: u8 = 10;
    pub const LWR: u8 = 11;
    pub const LRW: u8 = 12;
    pub const ARMW: u8 = 13;
    pub const FRMW: u8 = 14;
}

pub const AL_INIT: u8 = 1;
pub const AL_PREOP: u8 = 2;
const AL_BOOT: u8 = 3;
pub const AL_SAFEOP: u8 = 4;
pub const AL_OP: u8 = 8;

pub fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}
fn put(b: &mut [u8], i: usize, v: &[u8]) {
    b[i..i + v.len()].copy_from_slice(v);
}

/// One recorded instant of an axis: time, then drive positions, velocity and
/// following error in mm.
#[derive(Clone, Copy)]
pub struct Sample {
    pub t: f64,
    pub pos: f64,
    pub target: f64,
    pub vel: f64,
    pub err: f64,
}

pub struct Bus {
    pub slaves: Vec<Slave<Drive>>,
    /// The interpolation panel, always the last slave of the chain.
    pub group: Option<Slave<Group>>,
    /// The operator panel of the palletizer, in the same place of the chain.
    pub pallet: Option<Slave<Station<pallet::Machine>>>,
    /// The same for the pick and place machine.
    pub pick: Option<Slave<Station<pick::Machine>>>,
    /// The same for a machine of `cell::SPECS`.
    pub cell: Option<Slave<Station<Cell>>>,
    /// The I/O modules of either machine, behind its panel.
    pub remotes: Vec<Slave<Remote>>,
    /// Slaves that can be reached before the simulated cable break.
    pub online: usize,
    start: Instant,
    pub frames: u64,
    pub last_frame: Option<Instant>,
    /// A PLC has at least one slave in OP.
    plc: bool,
    /// Our own answers that no slave touched.
    sent: HashMap<Vec<u8>, Instant>,
    next_sample: f64,
}

impl Bus {
    pub fn new(axes: &[AxisConfig], group: Option<&[usize]>) -> Bus {
        let mut b = Bus {
            slaves: axes.iter().map(|a| Slave::new(Drive::new(a))).collect(),
            group: group.map(|g| Slave::new(Group::new(g))),
            pallet: None,
            pick: None,
            cell: None,
            remotes: Vec::new(),
            online: axes.len() + group.is_some() as usize,
            start: Instant::now(),
            frames: 0,
            last_frame: None,
            plc: false,
            sent: HashMap::new(),
            next_sample: 0.0,
        };
        b.rechain();
        b
    }

    /// All slaves of one function.
    pub fn open(f: Function, s: &Setup) -> Bus {
        let mut b = Bus::new(&s.axes, f.group(s).as_deref());
        match f {
            Function::Pallet => {
                b.pallet = Some(Slave::new(Station::new(pallet::Machine::new(), s.pallet.clone().unwrap_or_default())));
                b.remotes = pallet::MODULES.iter().map(|m| Slave::new(Remote::new(m))).collect();
            }
            Function::Pick => {
                b.pick = Some(Slave::new(Station::new(pick::Machine::new(), s.pick.clone().unwrap_or_default())));
                b.remotes = pick::MODULES.iter().map(|m| Slave::new(Remote::new(m))).collect();
            }
            _ => {
                let Some(spec) = cell::spec(f) else { return b };
                let recipe = s.cell.clone().unwrap_or_default().recipe(spec);
                b.cell = Some(Slave::new(Station::new(Cell::new(spec), recipe)));
                b.remotes = spec.modules.iter().map(|m| Slave::new(Remote::new(m))).collect();
            }
        }
        b.online = b.len();
        b.rechain();
        b
    }

    pub fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    /// True while a master is sending frames.
    pub fn master(&self) -> bool {
        self.last_frame.is_some_and(|t| t.elapsed() < Duration::from_millis(500))
    }

    pub fn forget_frames(&mut self) {
        self.frames = 0;
        self.last_frame = None;
    }

    /// Number of slaves in the chain.
    pub fn len(&self) -> usize {
        self.slaves.len() + self.group.is_some() as usize + self.pallet.is_some() as usize + self.pick.is_some() as usize + self.cell.is_some() as usize + self.remotes.len()
    }

    pub fn add_axis(&mut self, a: &AxisConfig) {
        if self.online >= self.slaves.len() {
            self.online += 1;
        }
        self.slaves.push(Slave::new(Drive::new(a)));
        self.rechain();
    }

    pub fn remove_axis(&mut self, i: usize) {
        self.stop_path();
        self.slaves.remove(i);
        if i < self.online {
            self.online -= 1;
        }
        self.rechain();
    }

    pub fn replace_axis(&mut self, i: usize, a: &AxisConfig) {
        self.slaves[i] = Slave::new(Drive::new(a));
        self.rechain();
    }

    /// Changes which axes the interpolation panel moves.
    pub fn set_group(&mut self, axes: &[usize]) {
        if let Some(p) = &mut self.group {
            p.device.axes = axes.to_vec();
        }
    }

    /// The interpolation panel with its drives, in the order of its axes.
    fn group_parts(&mut self) -> Option<(&mut Group, Vec<&mut Drive>)> {
        let g = &mut self.group.as_mut()?.device;
        let mut all: Vec<_> = self.slaves.iter_mut().map(|s| Some(&mut s.device)).collect();
        let drives = g.axes.iter().map(|&i| all.get_mut(i)?.take()).collect::<Option<_>>()?;
        Some((g, drives))
    }

    /// Moves the group from here, without a PLC.
    pub fn start_path(&mut self, shape: Shape, vel: f64, acc: f64, dwell: f64) -> Result<(), PathError> {
        let (p, drives) = self.group_parts().ok_or(PathError::BadPair)?;
        p.start(drives, shape, vel, acc, dwell)
    }

    /// The same for the joints of an arm; `joint` is their velocity and acceleration.
    pub fn start_arm(&mut self, arm: &Arm, shape: Move, vel: f64, acc: f64, joint: [f64; 2], dwell: f64) -> Result<(), PathError> {
        let (p, drives) = self.group_parts().ok_or(PathError::BadPair)?;
        p.start_arm(drives, arm, shape, vel, acc, joint, dwell)
    }

    pub fn stop_path(&mut self) {
        if let Some(r) = self.group.as_mut().and_then(|p| p.device.run.as_mut()) {
            r.stopping = true;
        }
    }

    /// Breaks the cable in front of slave `n`; the number of slaves mends it.
    pub fn set_online(&mut self, n: usize) {
        self.online = n.min(self.len());
        self.rechain();
    }

    /// Updates everything that depends on the order of the slaves.
    fn rechain(&mut self) {
        let online = self.online;
        let n = self.slaves.len();
        self.slaves.iter_mut().enumerate().for_each(|(i, s)| s.link(i, online));
        if let Some(p) = &mut self.group {
            p.link(n, online);
        }
        if let Some(p) = &mut self.pallet {
            p.link(n, online);
        }
        if let Some(p) = &mut self.pick {
            p.link(n, online);
        }
        if let Some(p) = &mut self.cell {
            p.link(n, online);
        }
        self.remotes.iter_mut().enumerate().for_each(|(i, s)| s.link(n + 1 + i, online));
    }

    /// Advances drives and watchdogs between frames.
    pub fn tick(&mut self) {
        self.advance(self.now());
    }

    fn advance(&mut self, t: f64) {
        let sample = t >= self.next_sample;
        if sample {
            self.next_sample = (self.next_sample + SAMPLE_S).max(t - SAMPLE_S);
        }
        // The slaves reach OP one after the other. In a machine of several axes the
        // ones that still wait must not go on without the others.
        let drives = self.slaves.iter().map(|s| s.state);
        let others = self.group.iter().map(|s| s.state).chain(self.pallet.iter().map(|s| s.state)).chain(self.pick.iter().map(|s| s.state)).chain(self.cell.iter().map(|s| s.state)).chain(self.remotes.iter().map(|s| s.state));
        let plc = drives.chain(others).any(|s| s == AL_OP);
        if plc && !self.plc && (self.group.is_some() || self.pallet.is_some() || self.pick.is_some() || self.cell.is_some()) {
            self.slaves.iter_mut().for_each(|s| s.device.manual_stop());
        }
        self.plc = plc;
        if let Some((p, drives)) = self.group_parts() {
            p.advance_run(drives, t);
        }
        if let Some(p) = &mut self.group {
            p.check_watchdog(t);
            p.device.advance(t);
        }
        if let Some(p) = &mut self.pallet {
            run_machine(p, &mut self.remotes, &mut self.slaves, plc, t);
        }
        if let Some(p) = &mut self.pick {
            run_machine(p, &mut self.remotes, &mut self.slaves, plc, t);
        }
        if let Some(p) = &mut self.cell {
            run_machine(p, &mut self.remotes, &mut self.slaves, plc, t);
        }
        for s in &mut self.slaves {
            s.check_watchdog(t);
            s.device.advance(t);
            if sample {
                let d = &s.device;
                let (pos, target) = (d.pos - d.offset, d.reference - d.offset);
                s.history.push_back(Sample { t, pos, target, vel: d.vel, err: target - pos });
                while s.history.front().is_some_and(|p| p.t < t - HISTORY_S) {
                    s.history.pop_front();
                }
            }
        }
    }

    /// Processes one Ethernet frame in place, as the slave chain would.
    /// Returns false when the frame must not be answered.
    pub fn handle_frame(&mut self, f: &mut [u8]) -> bool {
        if f.len() < 28 || f[12..14] != ETHER_TYPE.to_be_bytes() {
            return false;
        }
        let head = u16_at(f, 14);
        let end = 16 + (head & 0x7FF) as usize;
        if head >> 12 != 1 || end > f.len() {
            return false;
        }
        // Check the structure first. A master always sends working counter 0,
        // so any other value marks a frame that has been answered already.
        let mut p = 16;
        loop {
            if p + 12 > end {
                return false;
            }
            let l = u16_at(f, p + 6);
            let n = (l & 0x7FF) as usize;
            if p + 12 + n > end || u16_at(f, p + 10 + n) != 0 {
                return false;
            }
            p += 12 + n;
            if l & 0x8000 == 0 {
                break;
            }
        }
        let wall = Instant::now();
        if self.sent.remove(&*f).is_some_and(|t| wall - t < Duration::from_millis(100)) {
            return false;
        }
        if self.online == 0 {
            return false;
        }
        self.frames += 1;
        self.last_frame = Some(wall);
        let t = self.now();

        let mut touched = false;
        let mut p = 16;
        loop {
            let l = u16_at(f, p + 6);
            let n = (l & 0x7FF) as usize;
            let (h, rest) = f[p..p + 12 + n].split_at_mut(10);
            let (data, counter) = rest.split_at_mut(n);
            let wkc = self.datagram(h, data, t);
            put(counter, 0, &wkc.to_le_bytes());
            touched |= wkc != 0;
            p += 12 + n;
            if l & 0x8000 == 0 {
                break;
            }
        }
        f[6] |= 0x02; // the first slave marks the source address
        if !touched {
            if self.sent.len() > 256 {
                self.sent.clear();
            }
            self.sent.insert(f.to_vec(), wall);
        }
        true
    }

    fn datagram(&mut self, h: &mut [u8], data: &mut [u8], t: f64) -> u16 {
        let axes = self.online.min(self.slaves.len());
        let mut wkc = self.slaves[..axes].iter_mut().map(|s| s.datagram(h, data, t)).sum();
        if let Some(p) = self.group.as_mut().filter(|_| self.online > axes) {
            wkc += p.datagram(h, data, t);
        }
        if let Some(p) = self.pallet.as_mut().filter(|_| self.online > axes) {
            wkc += p.datagram(h, data, t);
        }
        if let Some(p) = self.pick.as_mut().filter(|_| self.online > axes) {
            wkc += p.datagram(h, data, t);
        }
        if let Some(p) = self.cell.as_mut().filter(|_| self.online > axes) {
            wkc += p.datagram(h, data, t);
        }
        let reached = self.online.saturating_sub(self.slaves.len() + 1).min(self.remotes.len());
        wkc += self.remotes[..reached].iter_mut().map(|s| s.datagram(h, data, t)).sum::<u16>();
        wkc
    }
}

/// Runs a machine up to the time `t`, with its signals going over the modules.
fn run_machine<P: Plant>(p: &mut Slave<Station<P>>, remotes: &mut [Slave<Remote>], axes: &mut [Slave<Drive>], plc: bool, t: f64) {
    p.check_watchdog(t);
    let mut out = Bits::default();
    for r in remotes.iter_mut() {
        r.check_watchdog(t);
        r.device.drive(&mut out);
    }
    p.device.remote = out;
    p.device.hold(plc);
    p.device.run(axes.iter_mut().map(|s| &mut s.device).collect(), t);
    let inputs = p.device.inputs();
    remotes.iter_mut().for_each(|r| r.device.sense(inputs));
}

#[derive(Clone, Copy)]
struct SyncManager {
    start: usize,
    len: usize,
    ctrl: u8,
    active: bool,
}

impl SyncManager {
    fn hits(&self, a: usize, n: usize) -> bool {
        self.active && a < self.start + self.len && a + n > self.start
    }
    fn completed_by(&self, a: usize, n: usize) -> bool {
        a < self.start + self.len && a + n >= self.start + self.len
    }
}

/// Mailbox full flags of sync managers 0 and 1.
const SM0_STATUS: usize = 0x805;
const SM1_STATUS: usize = 0x80D;
const FULL: u8 = 0x08;

pub struct Slave<D> {
    pos: usize,
    /// Position of the last reachable slave.
    last: usize,
    mem: Vec<u8>,
    sii: Vec<u8>,
    pub device: D,
    pub state: u8,
    pub al_error: bool,
    mbx_queue: VecDeque<Vec<u8>>,
    mbx_last: Vec<u8>,
    mbx_count: u8,
    rx: Vec<PdoItem>,
    tx: Vec<PdoItem>,
    last_out: f64,
    out_valid: bool,
    /// Smoothed time between output frames, in seconds.
    pub out_period: f64,
    pub history: VecDeque<Sample>,
}

impl<D: Device> Slave<D> {
    fn new(device: D) -> Slave<D> {
        let mut mem = vec![0u8; 0x10000];
        mem[0x00] = 0x11; // ESC type
        mem[0x02] = 0x02;
        mem[0x04] = 8; // FMMUs
        mem[0x05] = 8; // sync managers
        mem[0x06] = 8; // RAM in KiB
        mem[0x07] = 0x0F; // ports 0 and 1 MII
        mem[0x140] = 0x05;
        for (at, v) in [(0x08, 0x01CCu16), (0x400, 0x09C2), (0x410, 1000), (0x420, 1000), (0x440, 1), (0x502, 0x0040)] {
            put(&mut mem, at, &v.to_le_bytes());
        }
        let mut s = Slave {
            pos: 0,
            last: 0,
            mem,
            sii: sii::image(device.kind(), 1),
            device,
            state: AL_INIT,
            al_error: false,
            mbx_queue: VecDeque::new(),
            mbx_last: Vec::new(),
            mbx_count: 0,
            rx: Vec::new(),
            tx: Vec::new(),
            last_out: 0.0,
            out_valid: false,
            out_period: 0.0,
            history: VecDeque::new(),
        };
        s.publish_state(0);
        s
    }

    /// Takes the place `i` in a chain of `online` slaves.
    fn link(&mut self, i: usize, online: usize) {
        self.pos = i;
        self.last = online.saturating_sub(1);
        put(&mut self.sii, 0x1C, &(i as u32 + 1).to_le_bytes());
        self.device.od_mut().set(key(0x1018, 4), i as i64 + 1);
        // PDI ok, port 0 linked, ports 2 and 3 closed.
        let mut dl = 0x0001u16 | 1 << 4 | 1 << 9 | 1 << 12 | 1 << 14;
        dl |= if i + 1 < online { 1 << 5 | 1 << 11 } else { 1 << 10 };
        put(&mut self.mem, 0x110, &dl.to_le_bytes());
    }

    /// Processes one datagram on its way through the chain and returns what
    /// this slave adds to the working counter.
    fn datagram(&mut self, h: &mut [u8], data: &mut [u8], t: f64) -> u16 {
        let c = h[0];
        if (cmd::LRD..=cmd::LRW).contains(&c) {
            return self.logical(c, u32_at(h, 2), data, t);
        }
        let ado = u16_at(h, 4) as usize;
        let adp = u16_at(h, 2);
        let auto = adp == 0;
        let fixed = self.addressed(adp);
        let (rd, wr) = match c {
            cmd::APRD => (auto, false),
            cmd::APWR => (false, auto),
            cmd::APRW => (auto, auto),
            cmd::FPRD => (fixed, false),
            cmd::FPWR => (false, fixed),
            cmd::FPRW => (fixed, fixed),
            cmd::BRD => (true, false),
            cmd::BWR => (false, true),
            cmd::BRW => (true, true),
            cmd::ARMW => (auto, !auto),
            cmd::FRMW => (fixed, !fixed),
            _ => (false, false),
        };
        if matches!(c, cmd::APRD | cmd::APWR | cmd::APRW | cmd::BRD | cmd::BWR | cmd::BRW | cmd::ARMW) {
            put(h, 2, &adp.wrapping_add(1).to_le_bytes());
        }
        if !rd && !wr {
            return 0;
        }
        let mut wkc = 0;
        let incoming = data.to_vec();
        if rd {
            let mut buf = vec![0; data.len()];
            if self.read(ado, &mut buf, t) {
                wkc += 1;
                let or = matches!(c, cmd::BRD | cmd::BRW);
                for (d, b) in data.iter_mut().zip(buf) {
                    *d = if or { *d | b } else { b };
                }
            }
        }
        if wr && self.write(ado, &incoming, t) {
            wkc += if rd { 2 } else { 1 };
        }
        wkc
    }

    /// True when the PLC project carries the panel channels.
    pub fn has_panel(&self) -> bool {
        self.state == AL_OP && self.tx.iter().any(|i| i.key == Some(key(0x2000, 1)))
    }

    pub fn al_code(&self) -> u16 {
        u16_at(&self.mem, 0x134)
    }

    fn addressed(&self, a: u16) -> bool {
        let alias = u16_at(&self.mem, 0x12);
        a == u16_at(&self.mem, 0x10) || self.mem[0x103] & 1 != 0 && alias != 0 && a == alias
    }

    fn sm(&self, i: usize) -> SyncManager {
        let r = &self.mem[0x800 + 8 * i..];
        let len = u16_at(r, 2) as usize;
        let start = u16_at(r, 0) as usize;
        SyncManager { start, len, ctrl: r[4], active: r[6] & 1 != 0 && len > 0 && start + len <= 0x10000 }
    }

    fn exchanging(&self) -> bool {
        matches!(self.state, AL_SAFEOP | AL_OP)
    }

    fn read(&mut self, a: usize, buf: &mut [u8], t: f64) -> bool {
        let n = buf.len();
        if a + n > self.mem.len() {
            return false;
        }
        if a >= 0x1000 {
            if self.sm(0).hits(a, n) {
                return false;
            }
            let m = self.sm(1);
            if m.hits(a, n) {
                if self.mem[SM1_STATUS] & FULL == 0 {
                    return false;
                }
                buf.copy_from_slice(&self.mem[a..a + n]);
                if m.completed_by(a, n) {
                    self.mem[SM1_STATUS] &= !FULL;
                    self.pump_mailbox();
                }
                return true;
            }
            let m = self.sm(3);
            if m.hits(a, n) {
                if !self.exchanging() {
                    return false;
                }
                self.device.advance(t);
                self.device.pack(&self.tx, &mut self.mem[m.start..m.start + m.len]);
            }
        } else if a < 0x918 && a + n > 0x910 {
            let offset = u64::from_le_bytes(self.mem[0x920..0x928].try_into().unwrap_or_default());
            let sys = self.local_ns(t).wrapping_add(offset);
            put(&mut self.mem, 0x910, &sys.to_le_bytes());
        }
        buf.copy_from_slice(&self.mem[a..a + n]);
        true
    }

    fn local_ns(&self, t: f64) -> u64 {
        (t * 1e9) as u64 + self.pos as u64 * HOP_NS
    }

    fn write(&mut self, a: usize, data: &[u8], t: f64) -> bool {
        let n = data.len();
        if a + n > self.mem.len() {
            return false;
        }
        if a >= 0x1000 {
            if self.sm(1).hits(a, n) || self.sm(3).hits(a, n) {
                return false;
            }
            let m = self.sm(0);
            if m.hits(a, n) {
                if self.state == AL_INIT {
                    return false;
                }
                put(&mut self.mem, a, data);
                if m.completed_by(a, n) {
                    let msg = self.mem[m.start..m.start + m.len].to_vec();
                    self.mailbox(&msg, t);
                }
                return true;
            }
            let m = self.sm(2);
            if m.hits(a, n) && !self.exchanging() {
                return false;
            }
            put(&mut self.mem, a, data);
            if m.hits(a, n) && m.completed_by(a, n) {
                self.outputs(m, t);
            }
            return true;
        }

        for (i, v) in data.iter().enumerate() {
            let r = a + i;
            let read_only = matches!(r, 0x00..=0x0F | 0x12..=0x13 | 0x110..=0x111 | 0x130..=0x135 | 0x900..=0x91F | 0x928..=0x92F)
                || (0x800..0x840).contains(&r) && r & 7 == 5;
            if !read_only && r < 0x1000 {
                self.mem[r] = *v;
            }
        }
        let hit = |lo: usize, hi: usize| a < hi && a + n > lo;
        if hit(0x120, 0x121) {
            self.al_control(u16_at(&self.mem, 0x120), t);
        }
        if hit(0x502, 0x504) {
            self.eeprom();
        }
        if hit(0x800, 0x808) && self.mem[0x806] & 1 == 0 {
            self.mem[SM0_STATUS] &= !FULL;
        }
        if hit(0x808, 0x810) {
            if self.mem[0x80E] & 1 == 0 {
                self.mem[SM1_STATUS] &= !FULL;
                self.mbx_queue.clear();
            }
            if (self.mem[0x80E] ^ self.mem[0x80F]) & 0x02 != 0 {
                self.mem[0x80F] ^= 0x02; // repeat request
                let last = std::mem::take(&mut self.mbx_last);
                if !last.is_empty() {
                    self.post_mailbox(last);
                }
            }
        }
        if hit(0x900, 0x904) {
            let p0 = self.local_ns(t);
            let p1 = (t * 1e9) as u64 + (2 * self.last).saturating_sub(self.pos) as u64 * HOP_NS;
            put(&mut self.mem, 0x900, &(p0 as u32).to_le_bytes());
            put(&mut self.mem, 0x904, &(p1 as u32).to_le_bytes());
            put(&mut self.mem, 0x918, &p0.to_le_bytes());
        }
        true
    }

    fn logical(&mut self, c: u8, log: u32, data: &mut [u8], t: f64) -> u16 {
        let incoming = data.to_vec();
        let (mut did_read, mut did_write) = (false, false);
        for i in 0..8 {
            let r: [u8; 13] = self.mem[0x600 + 16 * i..][..13].try_into().unwrap_or_default();
            let (first, n) = (u32_at(&r, 0) as i64, u16_at(&r, 4) as i64);
            let can_read = r[11] & 1 != 0 && c != cmd::LWR;
            let can_write = r[11] & 2 != 0 && c != cmd::LRD;
            if r[12] & 1 == 0 || n == 0 || !can_read && !can_write {
                continue;
            }
            // Overlap of the mapped window with this datagram, in bytes.
            let lo = first.max(log as i64);
            let hi = (first + n).min(log as i64 + data.len() as i64);
            if lo >= hi {
                continue;
            }
            let (bit0, bit1, pbit) = ((r[6] & 7) as usize, (r[7] & 7) as usize, (r[10] & 7) as usize);
            let phys = u16_at(&r, 8) as usize;
            let at = (lo - log as i64) as usize;
            let cnt = (hi - lo) as usize;
            if bit0 == 0 && bit1 == 7 && pbit == 0 {
                let phys = phys + (lo - first) as usize;
                did_write |= can_write && self.write(phys, &incoming[at..at + cnt], t);
                if can_read {
                    let mut buf = vec![0; cnt];
                    if self.read(phys, &mut buf, t) {
                        put(data, at, &buf);
                        did_read = true;
                    }
                }
                continue;
            }
            // Bit mapping is handled for windows that lie fully inside the datagram.
            let bits = (cnt - 1) * 8 + bit1 + 1;
            if cnt as i64 != n || bits <= bit0 {
                continue;
            }
            let bits = bits - bit0;
            let mut buf = vec![0; (pbit + bits).div_ceil(8)];
            if can_read && self.read(phys, &mut buf, t) {
                for k in 0..bits {
                    set_bit(&mut data[at..], bit0 + k, get_bit(&buf, pbit + k));
                }
                did_read = true;
            }
            if can_write && phys + buf.len() <= self.mem.len() {
                let n = buf.len();
                buf.copy_from_slice(&self.mem[phys..phys + n]);
                for k in 0..bits {
                    set_bit(&mut buf, pbit + k, get_bit(&incoming[at..], bit0 + k));
                }
                did_write |= self.write(phys, &buf, t);
            }
        }
        let write_count = if c == cmd::LRW { 2 } else { 1 };
        did_read as u16 + if did_write { write_count } else { 0 }
    }

    fn eeprom(&mut self) {
        let c = u16_at(&self.mem, 0x502);
        let at = (u32_at(&self.mem, 0x504) as usize).saturating_mul(2);
        match c & 0x0700 {
            0x0100 => {
                for i in 0..8 {
                    self.mem[0x508 + i] = self.sii.get(at.saturating_add(i)).copied().unwrap_or(0xFF);
                }
            }
            0x0200 if at + 1 < self.sii.len() => {
                let w = [self.mem[0x508], self.mem[0x509]];
                put(&mut self.sii, at, &w); // kept until the program ends
            }
            _ => {}
        }
        put(&mut self.mem, 0x502, &(c & 1 | 0x0040).to_le_bytes()); // idle, no error
    }

    // ---- state machine ----

    fn publish_state(&mut self, code: u16) {
        let v = self.state as u16 | (self.al_error as u16) << 4;
        put(&mut self.mem, 0x130, &v.to_le_bytes());
        put(&mut self.mem, 0x134, &code.to_le_bytes());
    }

    fn al_control(&mut self, c: u16, t: f64) {
        if let Err(code) = self.change_state(c, t) {
            self.al_error = true;
            self.publish_state(code);
        }
    }

    fn change_state(&mut self, c: u16, t: f64) -> Result<(), u16> {
        let req = c as u8 & 0x0F;
        if self.al_error {
            if c & 0x10 == 0 && req != AL_INIT {
                return Ok(()); // waits for the error acknowledge
            }
            self.al_error = false;
        }
        let rank = |s: u8| -> Result<u8, u16> { match s {
            AL_INIT => Ok(0),
            AL_PREOP => Ok(1),
            AL_SAFEOP => Ok(2),
            AL_OP => Ok(3),
            AL_BOOT => Err(0x0013),
            _ => Err(0x0012),
        } };
        let old = self.state;
        if rank(req)? > rank(old)? + 1 {
            return Err(0x0011);
        }
        if old == AL_INIT && req == AL_PREOP {
            for (m, start) in [(self.sm(0), sii::MBX_OUT), (self.sm(1), sii::MBX_IN)] {
                if !m.active || m.start != start || m.len > sii::MBX_SIZE {
                    return Err(0x0016);
                }
            }
            self.mbx_queue.clear();
            self.mbx_last.clear();
            self.mem[SM0_STATUS] &= !FULL;
            self.mem[SM1_STATUS] &= !FULL;
        }
        if old == AL_PREOP && req == AL_SAFEOP {
            // A project made for the first ESI has only the drive's own PDOs.
            let fit = |assign: u16, m: SyncManager, code: u16| {
                let len = if m.active { m.len } else { 0 };
                (1..=2).rev().map(|n| self.device.od().mapping(assign, n)).find(|l| byte_len(l) == len).ok_or(code)
            };
            let rx = fit(0x1C12, self.sm(2), 0x001D)?;
            let tx = fit(0x1C13, self.sm(3), 0x001E)?;
            self.rx = rx;
            self.tx = tx;
            self.out_period = 0.0;
        }
        self.state = req;
        if req == AL_OP && old != AL_OP {
            self.out_valid = false;
            self.last_out = t;
            self.device.enter_op();
        }
        if old == AL_OP && req != AL_OP {
            self.device.leave_op();
        }
        if req == AL_INIT {
            self.mbx_queue.clear();
        }
        self.publish_state(0);
        Ok(())
    }

    fn outputs(&mut self, m: SyncManager, t: f64) {
        if self.state != AL_OP {
            return;
        }
        let dt = t - self.last_out;
        self.last_out = t;
        if self.out_valid && dt < 0.2 {
            if self.out_period == 0.0 {
                self.out_period = dt;
            } else {
                self.out_period += (dt - self.out_period) * 0.02;
            }
        }
        self.out_valid = true;
        self.device.advance(t);
        self.device.unpack(&self.rx, &self.mem[m.start..m.start + m.len]);
        self.device.new_outputs(t, self.out_period);
    }

    fn check_watchdog(&mut self, t: f64) {
        let m = self.sm(2);
        if self.state != AL_OP || !m.active || m.ctrl & 0x40 == 0 {
            return;
        }
        let unit = (u16_at(&self.mem, 0x400) as f64 + 2.0) * 40e-9;
        let limit = unit * u16_at(&self.mem, 0x420) as f64;
        if limit > 0.0 && t - self.last_out > limit {
            self.state = AL_SAFEOP;
            self.al_error = true;
            self.publish_state(0x001B);
            self.device.comm_lost();
        }
    }

    // ---- mailbox with CANopen over EtherCAT ----

    fn mailbox(&mut self, msg: &[u8], t: f64) {
        if msg.len() < 6 {
            return;
        }
        let n = u16_at(msg, 0) as usize;
        let error = |code: u8| vec![1, 0, code, 0];
        let Some(body) = msg.get(6..6 + n) else { return self.reply(0, error(8)) };
        if msg[5] & 0x0F != 3 || n < 2 {
            return self.reply(0, error(2)); // unsupported protocol
        }
        match u16_at(body, 0) >> 12 {
            2 if n >= 10 => self.sdo(&body[2..], t),
            2 => self.reply(0, error(8)),
            8 => {
                // SDO information is not offered.
                let mut out = vec![0x00, 0x80, 7, 0, 0, 0];
                out.extend(ABORT_UNSUPPORTED.to_le_bytes());
                self.reply(3, out);
            }
            _ => self.reply(0, error(4)),
        }
    }

    fn reply(&mut self, typ: u8, body: Vec<u8>) {
        self.mbx_count = self.mbx_count % 7 + 1;
        let mut m = (body.len() as u16).to_le_bytes().to_vec();
        m.extend([0, 0, 0, typ | self.mbx_count << 4]);
        m.extend(body);
        self.mbx_queue.push_back(m);
        self.pump_mailbox();
    }

    fn pump_mailbox(&mut self) {
        if self.mem[SM1_STATUS] & FULL == 0
            && let Some(m) = self.mbx_queue.pop_front()
        {
            self.post_mailbox(m);
        }
    }

    fn post_mailbox(&mut self, m: Vec<u8>) {
        let sm = self.sm(1);
        if !sm.active || m.len() > sm.len {
            return;
        }
        self.mem[sm.start..sm.start + sm.len].fill(0);
        put(&mut self.mem, sm.start, &m);
        self.mbx_last = m;
        self.mem[SM1_STATUS] |= FULL;
    }

    fn sdo(&mut self, q: &[u8], t: f64) {
        if q[0] >> 5 == 4 {
            return; // abort from the master
        }
        let body = match self.transfer(q, t) {
            Ok(b) => [vec![0x00, 0x30], b].concat(),
            Err(code) => [vec![0x00, 0x20, 0x80, q[1], q[2], q[3]], code.to_le_bytes().to_vec()].concat(),
        };
        self.reply(3, body);
    }

    fn transfer(&mut self, q: &[u8], t: f64) -> Result<Vec<u8>, u32> {
        let k = key(u16_at(q, 1), q[3]);
        let ccs = q[0] >> 5;
        if ccs != 1 && ccs != 2 {
            return Err(ABORT_COMMAND);
        }
        if q[0] & 0x10 != 0 {
            return Err(ABORT_UNSUPPORTED); // complete access is not announced
        }
        let head = |first: u8| vec![first, q[1], q[2], q[3]];
        if ccs == 2 {
            self.device.advance(t);
            let mut b = self.device.read(k)?;
            if b.len() <= 4 {
                let first = 0x43 | ((4 - b.len()) as u8) << 2;
                b.resize(4, 0);
                return Ok([head(first), b].concat());
            }
            return Ok([head(0x41), (b.len() as u32).to_le_bytes().to_vec(), b].concat());
        }
        let data = if q[0] & 2 != 0 {
            // Expedited; without a size the object length counts.
            let n = if q[0] & 1 != 0 { 4 - (q[0] >> 2 & 3) as usize } else { self.device.od().get(k).map_or(4, |o| (o.bits as usize).div_ceil(8)) };
            &q[4..4 + n.min(4)]
        } else {
            q.get(8..8usize.saturating_add(u32_at(q, 4) as usize)).ok_or(ABORT_LENGTH)?
        };
        self.device.write(k, data, self.state == AL_PREOP)?;
        Ok([head(0x60), vec![0; 4]].concat())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::drive::{MODE_CSP, Power};
    use crate::pallet::{In, Out, Source};

    fn frame(c: u8, adp: u16) -> Vec<u8> {
        let mut f = vec![0; 60];
        put(&mut f, 12, &ETHER_TYPE.to_be_bytes());
        put(&mut f, 14, &(1u16 << 12 | 14).to_le_bytes());
        f[16] = c;
        put(&mut f, 18, &adp.to_le_bytes());
        put(&mut f, 22, &2u16.to_le_bytes());
        f
    }
    fn bus(n: usize) -> Bus {
        Bus::new(&vec![AxisConfig::default(); n], None)
    }
    fn count(b: &mut Bus) -> u16 {
        let mut f = frame(cmd::BRD, 0);
        if b.handle_frame(&mut f) { u16_at(&f, 28) } else { 0 }
    }

    /// On one shared adapter the program hears its own answers.
    #[test]
    fn own_answers_are_ignored() {
        let mut b = bus(3);
        let mut f = frame(cmd::BRD, 0);
        assert!(b.handle_frame(&mut f));
        assert_eq!(u16_at(&f, 28), 3);
        assert!(!b.handle_frame(&mut f));
        let mut f = frame(cmd::FPRD, 0x7777); // no slave has this address
        assert!(b.handle_frame(&mut f));
        assert_eq!(u16_at(&f, 28), 0);
        assert!(!b.handle_frame(&mut f));
    }

    #[test]
    fn broken_frames_are_rejected() {
        let mut b = bus(1);
        let mut f = frame(cmd::BRD, 0);
        put(&mut f, 22, &0x7FFu16.to_le_bytes());
        assert!(!b.handle_frame(&mut f));
        for n in 0..40 {
            b.handle_frame(&mut frame(cmd::BRD, 0)[..n]);
        }
    }

    /// Projects made with the first ESI map only the drive's own PDOs.
    #[test]
    fn both_generations_of_projects_reach_op() {
        for (out, inp, panel, code) in [(20u16, 64u16, true, 0), (16, 30, false, 0), (17, 30, false, 0x1D)] {
            let mut b = bus(1);
            let s = &mut b.slaves[0];
            for (i, (start, len)) in [(0x1000u16, 128), (0x1080, 128), (0x1100, out), (0x1400, inp)].into_iter().enumerate() {
                let mut r = [start.to_le_bytes(), len.to_le_bytes()].concat();
                r.extend([0x20, 0, 1, 0]);
                s.write(0x800 + 8 * i, &r, 0.0);
            }
            for state in [AL_PREOP, AL_SAFEOP, AL_OP] {
                s.write(0x120, &[state, 0], 0.0);
            }
            assert_eq!((s.al_code(), s.has_panel()), (code, panel), "{out} and {inp} bytes");
            assert_eq!(s.state == AL_OP, code == 0);
        }
    }

    #[test]
    fn axes_can_be_added_removed_and_cut_off() {
        let mut b = bus(1);
        b.add_axis(&AxisConfig::default());
        b.add_axis(&AxisConfig::default());
        assert_eq!(count(&mut b), 3);
        b.slaves[2].device.pos = 77.0;
        b.remove_axis(1);
        assert_eq!(count(&mut b), 2);
        assert_eq!(b.slaves[1].device.pos, 77.0, "the other axes keep their position");
        assert_eq!(b.slaves[1].device.read(0x101804), Ok(vec![2, 0, 0, 0]));
        b.set_online(1);
        assert_eq!(count(&mut b), 1);
        b.set_online(0);
        assert_eq!(count(&mut b), 0);
        b.set_online(2);
        b.remove_axis(0);
        b.remove_axis(0);
        assert_eq!(count(&mut b), 0);
    }

    /// Runs the group without a PLC and returns every point it passed.
    fn run_group(b: &mut Bus, t: &mut f64, seconds: f64) -> Vec<[f64; 3]> {
        let mut seen = Vec::new();
        let end = *t + seconds;
        while *t < end {
            *t += 0.002;
            b.advance(*t);
            seen.push([0, 1, 2].map(|i| b.slaves.get(i).map_or(0.0, |s| s.device.pos)));
        }
        seen
    }

    #[test]
    fn two_axes_follow_a_circle_together() {
        let mut b = Bus::new(&vec![AxisConfig::default(); 2], Some(&[0, 1]));
        assert_eq!(count(&mut b), 3);
        let mut t = 0.0;
        for s in &mut b.slaves {
            s.device.set_manual(true);
            s.device.manual_power(true);
        }
        run_group(&mut b, &mut t, 0.1);
        let line = Shape::Line { to: [300.0, 200.0, 0.0] };
        b.start_path(line, 200.0, 1000.0, 0.0).unwrap();
        assert_eq!(b.start_path(line, 200.0, 1000.0, 0.0), Err(PathError::NotReady));
        for p in run_group(&mut b, &mut t, 3.0) {
            assert!((p[1] - p[0] * 2.0 / 3.0).abs() < 0.02, "off the line: {p:?}");
        }
        assert_eq!(b.start_path(Shape::Circle { center: [100.0, 200.0], clockwise: true }, 1.0, 1.0, 0.0), Err(PathError::OutsideStroke));
        b.start_path(Shape::Circle { center: [300.0, 300.0], clockwise: true }, 200.0, 1000.0, 0.0).unwrap();
        let trace = run_group(&mut b, &mut t, 5.0);
        let radius = trace.iter().map(|p| (p[0] - 300.0).hypot(p[1] - 300.0));
        let (lo, hi) = radius.fold((f64::MAX, f64::MIN), |(l, h), r| (l.min(r), h.max(r)));
        assert!(lo > 99.8 && hi < 100.05, "radius {lo} to {hi}");
        assert!(trace.iter().any(|p| p[1] > 399.8), "the far side was not reached");
        let p = b.group.as_ref().unwrap();
        assert!(p.device.run.is_none() && p.device.outcome == Some(Ok(())));
    }

    #[test]
    fn a_pair_stops_on_its_path_and_when_one_axis_fails() {
        let mut b = Bus::new(&vec![AxisConfig::default(); 2], Some(&[0, 1]));
        let mut t = 0.0;
        for s in &mut b.slaves {
            s.device.set_manual(true);
            s.device.manual_power(true);
        }
        run_group(&mut b, &mut t, 0.1);
        for fault in [false, true] {
            let to = if fault { [0.0; 3] } else { [900.0, 900.0, 0.0] };
            b.start_path(Shape::Line { to }, 200.0, 1000.0, 0.0).unwrap();
            run_group(&mut b, &mut t, 0.6);
            if fault { b.slaves[1].device.set_fault(1) } else { b.stop_path() }
            run_group(&mut b, &mut t, 0.5);
            let [x, y] = [0, 1].map(|i| &b.slaves[i].device);
            assert!(x.vel.abs() < 0.01 && y.vel.abs() < 0.01 && x.pos > 1.0 && x.pos < 890.0, "{fault}: {} {} at {}", x.vel, y.vel, x.pos);
            assert!(fault || (x.pos - y.pos).abs() < 0.01, "left the path while stopping");
            assert_eq!(b.group.as_ref().unwrap().device.outcome, fault.then_some(Err(PathError::Aborted)));
        }
    }

    #[test]
    fn the_pair_moves_with_the_chain() {
        let mut b = Bus::new(&vec![AxisConfig::default(); 3], Some(&[1, 2]));
        b.add_axis(&AxisConfig::default());
        assert_eq!(count(&mut b), 5);
        b.remove_axis(0);
        b.set_group(&[0, 1]);
        b.set_online(1);
        assert_eq!(count(&mut b), 1);
        b.set_online(b.len());
        assert_eq!(count(&mut b), 4);
    }

    #[test]
    fn a_robot_follows_an_arc_in_space() {
        let mut b = Bus::new(&vec![AxisConfig::default(); 3], Some(&[0, 1, 2]));
        assert_eq!(count(&mut b), 4);
        let mut t = 0.0;
        for s in &mut b.slaves {
            s.device.set_manual(true);
            s.device.manual_power(true);
        }
        run_group(&mut b, &mut t, 0.1);
        let (via, to) = ([150.0, 200.0, 150.0], [400.0, 300.0, 200.0]);
        b.start_path(Shape::Through { via, to, full: false }, 200.0, 1000.0, 0.0).unwrap();
        let trace = run_group(&mut b, &mut t, 6.0);
        let gap = |p: &[f64; 3], q: [f64; 3]| (p[0] - q[0]).hypot(p[1] - q[1]).hypot(p[2] - q[2]);
        assert!(trace.iter().any(|p| gap(p, via) < 0.3), "missed the middle point");
        assert!(gap(trace.last().unwrap(), to) < 0.01);
        assert_eq!(b.group.as_ref().unwrap().device.outcome, Some(Ok(())));
    }

    #[test]
    fn an_arm_moves_its_joints_and_its_tool() {
        use crate::config::{ARM_HOME, Config, Function};
        let cfg = Config::default();
        let setup = cfg.setup(Function::Arm);
        let mut b = Bus::new(&setup.axes, Function::Arm.group(setup).as_deref());
        assert_eq!(count(&mut b), 7);
        let arm = Arm::default();
        let mut t = 0.0;
        for s in &mut b.slaves {
            s.device.set_manual(true);
            s.device.manual_power(true);
        }
        let tip = |b: &Bus| arm.pose(&[0, 1, 2, 3, 4, 5].map(|i| b.slaves[i].device.pos - b.slaves[i].device.offset));
        run_group(&mut b, &mut t, 0.1);
        let home = arm.pose(&ARM_HOME);
        assert!((0..3).all(|i| (tip(&b)[i] - home[i]).abs() < 0.01));
        let to = [30.0, 20.0, 10.0, 0.0, 60.0, 0.0];
        b.start_arm(&arm, Move::Joints(to), 1.0, 1.0, [60.0, 300.0], 0.0).unwrap();
        run_group(&mut b, &mut t, 2.0);
        for (s, q) in b.slaves.iter().zip(to) {
            assert!((s.device.pos - s.device.offset - q).abs() < 0.01);
        }
        let from = tip(&b);
        let mut goal = from;
        goal[1] -= 300.0;
        b.start_arm(&arm, Move::Line(goal), 200.0, 1000.0, [60.0, 300.0], 0.0).unwrap();
        while b.group.as_ref().unwrap().device.run.is_some() {
            t += 0.002;
            b.advance(t);
            let p = tip(&b);
            assert!((p[0] - from[0]).hypot(p[2] - from[2]) < 0.1, "off the line: {p:?}");
        }
        run_group(&mut b, &mut t, 0.3);
        assert!((tip(&b)[1] - goal[1]).abs() < 0.01);
        assert_eq!(b.group.as_ref().unwrap().device.outcome, Some(Ok(())));
    }

    fn to_op<D: Device>(s: &mut Slave<D>, t: f64) {
        bring_up(s, 0x24, t);
    }

    /// Like a master that starts its network: from INIT to OP with an error
    /// acknowledge. `ctrl` 0x64 is the ESI's setting, with the watchdog.
    pub fn bring_up<D: Device>(s: &mut Slave<D>, ctrl: u8, t: f64) {
        s.write(0x120, &[AL_INIT | 0x10, 0], t);
        let size = |l: &[sii::Pdo]| (l.iter().flat_map(|p| p.3).map(|e| e.bits as usize).sum::<usize>() / 8) as u16;
        let kind = s.device.kind();
        for (i, (start, len)) in [(0x1000u16, 128), (0x1080, 128), (0x1100, size(kind.rx)), (0x1400, size(kind.tx))].into_iter().enumerate() {
            let mut r = [start.to_le_bytes(), len.to_le_bytes()].concat();
            r.extend([[0x26, 0x22, ctrl, 0x20][i], 0, 1, 0]);
            s.write(0x800 + 8 * i, &r, t);
        }
        for state in [AL_PREOP, AL_SAFEOP, AL_OP] {
            s.write(0x120, &[state, 0], t);
        }
        assert_eq!((s.state, s.al_code()), (AL_OP, 0), "{}", kind.name);
    }

    /// The signals of the palletizer travel over the module of their station only.
    #[test]
    fn remote_modules_carry_the_signals_of_their_station() {
        use crate::pallet::{In, Out, Source};
        let mut b = Bus::open(Function::Pallet, &crate::config::Config::default().pallet);
        assert_eq!(count(&mut b), 7);
        let mut t = 0.1;
        b.advance(t);
        b.slaves.iter_mut().for_each(|s| to_op(s, t));
        to_op(b.pallet.as_mut().unwrap(), t);
        b.remotes.iter_mut().for_each(|s| to_op(s, t));
        // A full image of what the modules get and give, bit n for channel n + 1.
        let mut cycle = |b: &mut Bus, outputs: [u16; 3]| {
            for _ in 0..200 {
                t += 0.004;
                for (s, out) in b.remotes.iter_mut().zip(outputs) {
                    s.write(0x1100, &out.to_le_bytes(), t);
                }
                b.pallet.as_mut().unwrap().write(0x1100, &[0; 22], t);
                b.advance(t);
            }
            [0, 1, 2].map(|k| b.remotes[k].device.read(0x200001 + 2).unwrap()[0]) // DI 3 of each
        };
        cycle(&mut b, [0; 3]);
        let s = &b.pallet.as_ref().unwrap().device;
        assert_eq!(s.source(), Source::Plc);
        assert!(s.inputs().input(In::ClampOpen) && !s.outputs().output(Out::ClampClose));
        // DO 5 of the first module closes the clamp, DO 1 of the second runs the row belt.
        let di3 = cycle(&mut b, [1 << 4, 1, 0]);
        let s = &b.pallet.as_ref().unwrap().device;
        assert!(s.outputs().output(Out::ClampClose) && s.outputs().output(Out::RowBelt));
        assert!(s.inputs().input(In::ClampClosed) && !s.inputs().input(In::ClampOpen));
        assert_eq!(di3, [0, 0, 0], "clamp no longer open, row not full, no pallet on the hoist");
        assert_eq!(b.remotes[0].device.read(0x200004).unwrap(), [1]);
        // A broken cable behind the panel cuts the modules but not the panel.
        b.set_online(4);
        assert_eq!(count(&mut b), 4);
        b.set_online(5);
        assert_eq!(count(&mut b), 5);
    }

    /// A master brings the drives to OP a moment before the panel. The built-in
    /// program must not take them back in between.
    #[test]
    fn drives_stay_with_the_plc_while_the_network_starts() {
        use crate::pallet::Source;
        let mut b = Bus::open(Function::Pallet, &crate::config::Config::default().pallet);
        assert_eq!(count(&mut b), 7);
        let mut t = 0.0;
        let mut wait = |b: &mut Bus| {
            for _ in 0..25 {
                t += 0.004;
                b.advance(t);
            }
            t
        };
        wait(&mut b);
        assert!(b.slaves.iter().all(|s| s.device.is_manual()), "the program runs without a PLC");
        for i in 0..3 {
            let t = wait(&mut b);
            to_op(&mut b.slaves[i], t);
            wait(&mut b);
            assert!(!b.slaves[i].device.is_manual(), "drive {i} was taken back");
        }
        let t = wait(&mut b);
        to_op(b.pallet.as_mut().unwrap(), t);
        wait(&mut b);
        assert!(b.slaves.iter().all(|s| !s.device.is_manual()));
        // The other way round: the panel leaves first, and the machine stays at rest.
        b.pallet.as_mut().unwrap().write(0x120, &[AL_SAFEOP, 0], t);
        wait(&mut b);
        assert!(b.slaves.iter().all(|s| !s.device.is_manual()));
        b.slaves.iter_mut().for_each(|s| {
            s.write(0x120, &[AL_SAFEOP, 0], t);
        });
        wait(&mut b);
        assert!(b.pallet.as_ref().unwrap().device.source() == Source::Manual);
    }

    // ---- the hand-over between the PLC, the window and the built-in program ----

    /// A slave of any kind, as a master sees it.
    pub trait Node {
        fn start(&mut self, t: f64);
        fn put(&mut self, a: usize, data: &[u8], t: f64);
        fn al(&self) -> u8;
        fn pressed(&self) -> i64;
        fn outputs_size(&self) -> usize;
    }
    impl<D: Device> Node for Slave<D> {
        fn start(&mut self, t: f64) {
            bring_up(self, 0x64, t);
        }
        fn put(&mut self, a: usize, data: &[u8], t: f64) {
            self.write(a, data, t);
        }
        fn al(&self) -> u8 {
            self.state
        }
        /// The commands of the window as the PLC reads them.
        fn pressed(&self) -> i64 {
            let most = if ["AXISSIM-PAL", "AXISSIM-PNP"].contains(&self.device.kind().name) || cell::SPECS.iter().any(|s| s.slave == self.device.kind().name) { 3 } else { 8 };
            (1..=most).map(|i| self.device.live(key(0x2000, i)).unwrap_or(0)).sum()
        }
        fn outputs_size(&self) -> usize {
            byte_len(&self.rx)
        }
    }

    /// The slave at place `i` of the chain.
    pub fn node(b: &mut Bus, i: usize) -> &mut dyn Node {
        let n = b.slaves.len();
        if i < n {
            return &mut b.slaves[i];
        }
        if i == n && b.cell.is_some() {
            return b.cell.as_mut().unwrap();
        }
        match (&mut b.group, &mut b.pallet, &mut b.pick) {
            (Some(g), ..) if i == n => g,
            (_, Some(p), _) if i == n => p,
            (.., Some(p)) if i == n => p,
            _ => &mut b.remotes[i - n - 1],
        }
    }

    /// A master with a program that powers every drive and moves it slowly.
    pub struct Plc {
        pub t: f64,
        target: Vec<i32>,
        /// Travel per cycle in mm, while the program moves the axes.
        step: f64,
        back: bool,
    }

    impl Plc {
        pub fn new() -> Plc {
            Plc { t: 0.0, target: vec![0; 16], step: 0.0, back: false }
        }

        /// Lets time pass without any frame.
        pub fn silence(&mut self, b: &mut Bus, seconds: f64) {
            for _ in 0..(seconds / 0.004) as usize {
                self.t += 0.004;
                b.advance(self.t);
                rules(b);
            }
        }

        /// Runs the program; the cable decides which slaves get their outputs.
        pub fn run(&mut self, b: &mut Bus, seconds: f64) {
            for _ in 0..(seconds / 0.004) as usize {
                self.t += 0.004;
                for i in (0..b.online).filter(|i| *i >= b.slaves.len()).collect::<Vec<_>>() {
                    let size = node(b, i).outputs_size();
                    node(b, i).put(0x1100, &vec![0; size], self.t);
                }
                let (online, step) = (b.online, self.step);
                for (s, target) in b.slaves.iter_mut().zip(&mut self.target).take(online) {
                    let cw: u16 = match s.device.power {
                        Power::Fault => 0x80 * ((self.t * 50.0) as u16 % 2),
                        Power::Off => 6,
                        Power::Ready => 7,
                        _ => 15,
                    };
                    if s.device.power == Power::Enabled && s.state == AL_OP {
                        *target += (s.device.cfg.counts_per_mm * step) as i32;
                    } else {
                        *target = i32::from_le_bytes(s.device.read(0x606400).unwrap().try_into().unwrap());
                    }
                    let mut out = [0; 20];
                    put(&mut out, 0, &cw.to_le_bytes());
                    out[2] = MODE_CSP as u8;
                    put(&mut out, 4, &target.to_le_bytes());
                    s.write(0x1100, &out, self.t);
                }
                b.advance(self.t);
                rules(b);
            }
        }
    }

    /// What must hold at any moment.
    fn rules(b: &Bus) {
        for (i, s) in b.slaves.iter().enumerate() {
            assert!(s.state != AL_OP || !s.device.is_manual(), "drive {i} is in OP, but the PLC does not have it");
        }
        if let Some((panel, source)) = machine(b) {
            let any = panel == AL_OP || b.slaves.iter().any(|s| s.state == AL_OP) || b.remotes.iter().any(|s| s.state == AL_OP);
            assert!(!any || source == Source::Plc);
        }
    }

    /// State of the operator panel, and who runs the machine behind it.
    fn machine(b: &Bus) -> Option<(u8, Source)> {
        b.pallet.as_ref().map(|p| (p.state, p.device.source())).or(b.pick.as_ref().map(|p| (p.state, p.device.source()))).or(b.cell.as_ref().map(|p| (p.state, p.device.source())))
    }

    /// Without a PLC, no machine starts by itself.
    fn left_alone(b: &Bus) -> bool {
        machine(b).is_none_or(|m| m.1 == Source::Manual)
    }

    const FUNCTIONS: [Function; 11] = Function::ALL;

    fn open(f: Function) -> Bus {
        let mut setup = crate::config::Config::default().setup(f).clone();
        while f == Function::Single && setup.axes.len() < 3 {
            setup.push(AxisConfig::default());
        }
        for a in setup.axes.iter_mut().filter(|a| !a.rotary && !f.is_machine()) {
            a.start_position_mm = 100.0;
        }
        Bus::open(f, &setup)
    }

    /// Something that moves without a PLC: the built-in program of the
    /// palletizer, a path of the group, or every axis on its own.
    fn move_by_hand(b: &mut Bus, plc: &mut Plc) {
        if let Some(p) = &mut b.pick {
            p.device.set_auto(true);
            plc.silence(b, 0.1);
            b.pick.as_mut().unwrap().device.click(In::Reset);
            plc.silence(b, 0.3);
            b.pick.as_mut().unwrap().device.click(In::Start);
            for _ in 0..600 {
                plc.silence(b, 0.1);
                if b.slaves.iter().any(|s| s.device.vel.abs() > 20.0) {
                    return;
                }
            }
            panic!("the built-in program does not move the head");
        }
        if let Some(p) = &mut b.cell {
            p.device.set_auto(true);
            plc.silence(b, 0.1);
            b.cell.as_mut().unwrap().device.click(In::Reset);
            plc.silence(b, 0.3);
            b.cell.as_mut().unwrap().device.click(In::Start);
            for _ in 0..600 {
                plc.silence(b, 0.1);
                if b.slaves.iter().any(|s| s.device.vel.abs() > 20.0) {
                    return;
                }
            }
            panic!("the built-in program does not move any axis");
        }
        if let Some(p) = &mut b.pallet {
            p.device.set_auto(true);
            plc.silence(b, 0.1);
            b.pallet.as_mut().unwrap().device.click(In::Reset);
            plc.silence(b, 0.3);
            b.pallet.as_mut().unwrap().device.click(In::Start);
            for _ in 0..600 {
                plc.silence(b, 0.1);
                if b.slaves[2].device.vel.abs() > 20.0 {
                    return;
                }
            }
            panic!("the built-in program does not move the hoist");
        }
        for s in &mut b.slaves {
            s.device.set_manual(true);
            s.device.reset_fault();
            s.device.manual_power(true);
        }
        plc.silence(b, 0.1);
        let set = |b: &Bus| b.slaves.iter().map(|s| s.device.setpoint() + 60.0 * if s.device.pos > 300.0 { -1.0 } else { 1.0 }).collect::<Vec<_>>();
        match b.slaves.len() {
            _ if b.group.is_none() => b.slaves.iter_mut().for_each(|s| s.device.manual_shuttle(0.0, 500.0, 0.0, 50.0, 500.0).unwrap()),
            6 => {
                let to = [30.0, 20.0, 10.0, 0.0, 60.0, 0.0];
                b.start_arm(&Arm::default(), Move::Joints(to), 1.0, 1.0, [5.0, 300.0], 0.0).unwrap();
            }
            n => {
                let to = set(b);
                b.start_path(Shape::Line { to: [to[0], to[1], if n > 2 { to[2] } else { 0.0 }] }, 20.0, 500.0, 0.0).unwrap();
            }
        }
        plc.silence(b, 0.5);
        assert!(b.slaves.iter().any(|s| s.device.vel.abs() > 1.0), "nothing moves");
    }

    fn at_rest(b: &Bus, what: &str) {
        for (i, s) in b.slaves.iter().enumerate() {
            assert!(s.device.vel.abs() < 0.01, "{what}: axis {i} moves at {}", s.device.vel);
        }
    }

    /// Slaves reach OP in many orders, with and without a pause.
    fn orders(n: usize) -> Vec<Vec<usize>> {
        let all: Vec<usize> = (0..n).collect();
        let mut l = vec![all.clone(), all.iter().rev().copied().collect()];
        for i in 1..n {
            let mut turned = all.clone();
            turned.rotate_left(i);
            l.push(turned);
            let mut first = vec![i];
            first.extend(all.iter().filter(|k| **k != i));
            l.push(first);
        }
        l
    }

    /// The PLC must be able to power and move all axes.
    fn under_control(b: &mut Bus, plc: &mut Plc, what: &str) {
        plc.run(b, 1.0);
        plc.step = if plc.back { -0.02 } else { 0.02 };
        let before: Vec<f64> = b.slaves.iter().map(|s| s.device.pos).collect();
        plc.run(b, 0.5);
        let way = plc.step * 125.0;
        (plc.step, plc.back) = (0.0, !plc.back);
        for (i, s) in b.slaves.iter().enumerate() {
            assert_eq!((s.state, s.device.power), (AL_OP, Power::Enabled), "{what}: drive {i}");
            assert!((s.device.pos - before[i] - way).abs() < 0.2, "{what}: axis {i} went {}", s.device.pos - before[i]);
        }
    }

    #[test]
    fn the_plc_gets_every_slave_in_any_order() {
        for f in FUNCTIONS {
            for order in orders(open(f).len()) {
                for gap in if order[0] == 0 { [0.0, 3.0] } else { [0.0, 0.1] } {
                    let what = format!("{f:?} {order:?} {gap} s");
                    let (mut b, mut plc) = (open(f), Plc::new());
                    // Cold start with the program at rest, or in motion, and a warm reset twice.
                    for round in 0..4 {
                        if round % 2 == 1 {
                            move_by_hand(&mut b, &mut plc);
                        }
                        for &i in &order {
                            node(&mut b, i).start(plc.t);
                            plc.run(&mut b, gap);
                        }
                        under_control(&mut b, &mut plc, &format!("{what}, start {round}"));
                        let to = [AL_SAFEOP, AL_PREOP, AL_INIT, AL_SAFEOP][round];
                        for &i in &order {
                            node(&mut b, i).put(0x120, &[to, 0], plc.t);
                            plc.run(&mut b, gap);
                        }
                        plc.silence(&mut b, 0.5);
                        at_rest(&b, &what);
                        assert!(left_alone(&b), "{what}");
                        let there: Vec<f64> = b.slaves.iter().map(|s| s.device.pos).collect();
                        plc.silence(&mut b, 1.0);
                        for (s, p) in b.slaves.iter().zip(there) {
                            assert!(s.device.pos == p && s.device.power == Power::Off && !s.device.is_manual(), "{what}: moved after the PLC left");
                        }
                    }
                }
            }
        }
    }

    /// All 5040 orders of the palletizer's slaves, each after the built-in
    /// program has taken the drives again; `rules` checks every cycle.
    #[test]
    fn the_program_never_takes_a_drive_back_in_any_order_at_all() {
        let (mut b, mut plc) = (open(Function::Pallet), Plc::new());
        let mut order = [0, 1, 2, 3, 4, 5, 6];
        let (mut c, mut k, mut seen) = ([0; 7], 0, 0);
        loop {
            b.pallet.as_mut().unwrap().device.set_auto(true);
            plc.silence(&mut b, 0.012);
            assert!(b.slaves.iter().all(|s| s.device.is_manual() && s.device.power == Power::Enabled));
            for up in [true, false] {
                for i in order {
                    if up { node(&mut b, i).start(plc.t) } else { node(&mut b, i).put(0x120, &[AL_PREOP, 0], plc.t) }
                    plc.run(&mut b, 0.008);
                }
            }
            assert!(b.slaves.iter().all(|s| s.device.power == Power::Off) && b.pallet.as_ref().unwrap().device.source() == Source::Manual, "{order:?}");
            seen += 1;
            // The next permutation, after Heap.
            while k < 7 && c[k] >= k {
                c[k] = 0;
                k += 1;
            }
            if k == 7 {
                break;
            }
            order.swap(if k % 2 == 0 { 0 } else { c[k] }, k);
            c[k] += 1;
            k = 0;
        }
        assert_eq!(seen, 5040);
    }

    #[test]
    fn a_lost_master_or_a_cut_cable_leaves_the_machine_at_rest() {
        for f in FUNCTIONS {
            let n = open(f).len();
            // Cut in front of each slave; at `n` the cable is whole and the master stops.
            for cut in 0..=n {
                let what = format!("{f:?} cut at {cut}");
                let (mut b, mut plc) = (open(f), Plc::new());
                for round in 0..3 {
                    if round == 1 {
                        move_by_hand(&mut b, &mut plc);
                    }
                    for i in 0..n {
                        node(&mut b, i).start(plc.t);
                    }
                    under_control(&mut b, &mut plc, &what);
                    b.set_online(cut);
                    if cut == n { plc.silence(&mut b, 1.0) } else { plc.run(&mut b, 1.0) }
                    for i in 0..n {
                        let alive = i < cut && cut < n;
                        assert_eq!(node(&mut b, i).al(), if alive { AL_OP } else { AL_SAFEOP }, "{what}: slave {i}");
                        if let Some(s) = b.slaves.get(i) {
                            let want = if alive { (Power::Enabled, 0) } else { (Power::Fault, crate::drive::ERR_COMM) };
                            assert_eq!((s.device.power, s.device.fault), want, "{what}: drive {i}");
                            assert!(alive || s.device.vel == 0.0);
                        }
                    }
                    if let Some(p) = &b.pallet {
                        assert!(cut > 3 || !p.device.outputs().output(Out::LampGreen));
                    }
                    b.set_online(n);
                    plc.silence(&mut b, 1.0);
                    at_rest(&b, &what);
                    assert!(left_alone(&b), "{what}");
                }
            }
        }
    }

    /// The axes that the PLC does not have yet must not go on without their
    /// program, and without a Stop button in the window.
    #[test]
    fn the_whole_machine_stops_when_the_plc_takes_the_first_slave() {
        for f in FUNCTIONS.into_iter().skip(1) {
            for first in 0..open(f).len() {
                let (mut b, mut plc) = (open(f), Plc::new());
                move_by_hand(&mut b, &mut plc);
                node(&mut b, first).start(plc.t);
                plc.silence(&mut b, 0.09); // shorter than the watchdog
                plc.run(&mut b, 0.7);
                let others: Vec<_> = b.slaves.iter().filter(|s| s.state != AL_OP).collect();
                assert!(others.iter().all(|s| s.device.vel.abs() < 0.01), "{f:?}: slave {first} is in OP, and the others move on");
            }
            if f.is_machine() {
                continue;
            }
            // The same for a search of the home switch on every axis.
            let (mut b, mut plc) = (open(f), Plc::new());
            for s in &mut b.slaves {
                s.device.set_manual(true);
                s.device.manual_power(true);
                s.device.manual_home(17, 20.0, 500.0).unwrap();
            }
            plc.silence(&mut b, 0.5);
            node(&mut b, 0).start(plc.t);
            plc.run(&mut b, 0.5);
            assert!(b.slaves.iter().skip(1).all(|s| !s.device.is_homing() && s.device.vel.abs() < 0.01), "{f:?}: homing goes on");
        }
    }

    /// The window decides on a picture that is up to a frame old, so the click
    /// can come after the PLC has taken the drive.
    #[test]
    fn the_window_cannot_take_a_drive_that_is_in_op() {
        for f in FUNCTIONS {
            let (mut b, mut plc) = (open(f), Plc::new());
            for i in 0..b.len() {
                node(&mut b, i).start(plc.t);
            }
            for s in &mut b.slaves {
                s.device.set_manual(true);
                s.device.manual_power(true);
                assert!(!s.device.is_manual() && s.device.power == Power::Off, "{f:?}");
                assert!(s.device.manual_move(10.0, 10.0, 10.0).is_err() && s.device.manual_jog(true, 10.0, 10.0).is_err());
            }
            assert!(b.start_path(Shape::Line { to: [10.0; 3] }, 10.0, 10.0, 0.0).is_err());
            under_control(&mut b, &mut plc, &format!("{f:?}"));
            // It gets the drive as soon as the PLC has gone, in both ways.
            for lost in [false, true] {
                for i in 0..b.len() {
                    node(&mut b, i).start(plc.t);
                }
                if lost {
                    plc.silence(&mut b, 0.5);
                } else {
                    b.slaves.iter_mut().for_each(|s| s.put(0x120, &[AL_SAFEOP, 0], plc.t));
                }
                for s in &mut b.slaves {
                    s.device.set_manual(true);
                    s.device.reset_fault();
                    s.device.manual_power(true);
                    assert!(s.device.is_manual() && s.device.power == Power::Enabled, "{f:?}, lost: {lost}");
                }
            }
        }
    }

    /// Buttons pressed before the PLC has the slave belong to the past.
    #[test]
    fn old_button_presses_do_not_reach_the_plc() {
        use crate::drive::Button;
        use crate::group::Button as Cmd;
        for f in FUNCTIONS {
            for manual in [false, true] {
                let (mut b, plc) = (open(f), Plc::new());
                if machine(&b).is_none() {
                    b.slaves.iter_mut().for_each(|s| s.device.set_manual(manual));
                }
                for s in &mut b.slaves {
                    s.device.hold_button(Button::Power, true);
                    s.device.hold_button(Button::JogPos, true);
                    s.device.click_button(Button::Move);
                }
                if let Some(g) = &mut b.group {
                    g.device.click_button(Cmd::Line);
                }
                if let Some(p) = &mut b.pallet {
                    p.device.click(In::Start);
                }
                if let Some(p) = &mut b.pick {
                    p.device.click(In::Start);
                }
                if let Some(p) = &mut b.cell {
                    p.device.click(In::Start);
                }
                for i in 0..b.len() {
                    if b.slaves.get(i).is_some() || i == b.slaves.len() {
                        node(&mut b, i).start(plc.t);
                        assert_eq!(node(&mut b, i).pressed(), 0, "{f:?}, manual {manual}: slave {i}");
                    }
                }
            }
        }
    }

    /// The panel can reach OP before its drives, so the run ends after it.
    #[test]
    fn a_run_that_the_plc_ended_is_no_error_afterwards() {
        for f in [Function::Pair, Function::Robot, Function::Arm] {
            for order in orders(open(f).len()) {
                let (mut b, mut plc) = (open(f), Plc::new());
                move_by_hand(&mut b, &mut plc);
                for &i in &order {
                    node(&mut b, i).start(plc.t);
                }
                plc.run(&mut b, 0.5);
                for &i in &order {
                    node(&mut b, i).put(0x120, &[AL_SAFEOP, 0], plc.t);
                }
                plc.silence(&mut b, 0.1);
                let g = &b.group.as_ref().unwrap().device;
                assert!(g.run.is_none() && g.outcome.is_none(), "{f:?} {order:?}: {:?}", g.outcome);
            }
        }
    }
}
