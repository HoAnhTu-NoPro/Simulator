//! Raw Ethernet access and the thread that answers the master.

#[cfg(unix)]
mod linux;
#[cfg(windows)]
mod windows;
#[cfg(unix)]
use linux as sys;
#[cfg(windows)]
use windows as sys;

use crate::esc::{Bus, ETHER_TYPE, cmd, u16_at};
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Adapter {
    pub id: String,
    pub name: String,
}

pub use sys::{adapters, prepare_process};

/// Advances the axes and serves one adapter until it is dropped.
pub struct Engine {
    stop: Arc<AtomicBool>,
    error: Arc<Mutex<Option<String>>>,
    threads: Vec<JoinHandle<()>>,
}

impl Engine {
    pub fn start(bus: Arc<Mutex<Bus>>, adapter: String) -> Engine {
        let stop = Arc::new(AtomicBool::new(false));
        let error = Arc::new(Mutex::new(None));
        let mut threads = Vec::new();
        let (b, s) = (bus.clone(), stop.clone());
        threads.push(thread::spawn(move || {
            while !s.load(Relaxed) {
                b.lock().tick();
                thread::sleep(Duration::from_millis(2));
            }
        }));
        if !adapter.is_empty() {
            let (s, e) = (stop.clone(), error.clone());
            threads.push(thread::spawn(move || {
                while !s.load(Relaxed) {
                    if let Err(text) = serve(&bus, &adapter, &s, &e) {
                        *e.lock() = Some(text);
                        for _ in 0..20 {
                            if !s.load(Relaxed) {
                                thread::sleep(Duration::from_millis(100));
                            }
                        }
                    }
                }
            }));
        }
        Engine { stop, error, threads }
    }

    pub fn error(&self) -> Option<String> {
        self.error.lock().clone()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

fn serve(bus: &Mutex<Bus>, adapter: &str, stop: &AtomicBool, error: &Mutex<Option<String>>) -> Result<(), String> {
    let mut port = sys::Port::open(adapter)?;
    *error.lock() = None;
    while !stop.load(Relaxed) {
        if let Some(mut f) = port.read()? {
            let answer = bus.lock().handle_frame(&mut f);
            if answer {
                port.write(&f)?;
            }
        }
    }
    Ok(())
}

#[derive(Default, Clone, Debug)]
pub struct LinkTest {
    pub sent: usize,
    pub good: usize,
    pub slaves: u16,
    pub avg_ms: f64,
    pub max_ms: f64,
}

/// Plays the master on a second handle of the same adapter. It shows whether
/// another program on this computer can reach the simulated drives.
pub fn test_link(adapter: &str, count: usize) -> Result<LinkTest, String> {
    let mut port = sys::Port::open(adapter)?;
    let mut f = vec![0u8; 60];
    f[..6].fill(0xFF);
    f[6..12].copy_from_slice(&[0x00, 0x1B, 0x21, 0xA5, 0x15, 0x01]);
    f[12..14].copy_from_slice(&ETHER_TYPE.to_be_bytes());
    f[14..16].copy_from_slice(&(1u16 << 12 | 14).to_le_bytes());
    f[16] = cmd::BRD;
    f[22] = 2;
    let mut r = LinkTest::default();
    for i in 0..count {
        f[17] = i as u8;
        r.sent += 1;
        let t0 = Instant::now();
        port.write(&f)?;
        while t0.elapsed() < Duration::from_millis(100) {
            let Some(q) = port.read()? else { continue };
            if q.len() >= 30 && q[12..14] == f[12..14] && q[16] == cmd::BRD && q[17] == i as u8 && u16_at(&q, 28) > 0 {
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                r.good += 1;
                r.slaves = u16_at(&q, 28);
                r.avg_ms += ms;
                r.max_ms = r.max_ms.max(ms);
                break;
            }
        }
        if i == 9 && r.good == 0 {
            return Err("Gửi được frame nhưng không nhận được trả lời trên card mạng này".into());
        }
        thread::sleep(Duration::from_millis(2));
    }
    r.avg_ms /= r.good.max(1) as f64;
    Ok(r)
}
