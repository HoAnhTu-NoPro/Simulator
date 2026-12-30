//! Bindings to the Npcap (or WinPcap) library, loaded at run time so that the
//! program still starts, and explains itself, when Npcap is missing.

use super::Adapter;
use libloading::os::windows::{LOAD_WITH_ALTERED_SEARCH_PATH, Library, Symbol};
use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_void};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

type Handle = *mut c_void;

#[repr(C)]
struct Interface {
    next: *const Interface,
    name: *const c_char,
    description: *const c_char,
    addresses: *const c_void,
    flags: c_uint,
}

#[repr(C)]
struct Header {
    sec: i32,
    usec: i32,
    caplen: u32,
    len: u32,
}

#[repr(C)]
struct Program {
    len: c_uint,
    code: *mut c_void,
}

struct Pcap {
    findalldevs: Symbol<unsafe extern "C" fn(*mut *const Interface, *mut c_char) -> c_int>,
    freealldevs: Symbol<unsafe extern "C" fn(*const Interface)>,
    create: Symbol<unsafe extern "C" fn(*const c_char, *mut c_char) -> Handle>,
    set_snaplen: Symbol<unsafe extern "C" fn(Handle, c_int) -> c_int>,
    set_promisc: Symbol<unsafe extern "C" fn(Handle, c_int) -> c_int>,
    set_timeout: Symbol<unsafe extern "C" fn(Handle, c_int) -> c_int>,
    set_immediate: Symbol<unsafe extern "C" fn(Handle, c_int) -> c_int>,
    set_buffer: Symbol<unsafe extern "C" fn(Handle, c_int) -> c_int>,
    activate: Symbol<unsafe extern "C" fn(Handle) -> c_int>,
    geterr: Symbol<unsafe extern "C" fn(Handle) -> *const c_char>,
    compile: Symbol<unsafe extern "C" fn(Handle, *mut Program, *const c_char, c_int, c_uint) -> c_int>,
    setfilter: Symbol<unsafe extern "C" fn(Handle, *mut Program) -> c_int>,
    freecode: Symbol<unsafe extern "C" fn(*mut Program)>,
    next_ex: Symbol<unsafe extern "C" fn(Handle, *mut *const Header, *mut *const u8) -> c_int>,
    sendpacket: Symbol<unsafe extern "C" fn(Handle, *const u8, c_int) -> c_int>,
    close: Symbol<unsafe extern "C" fn(Handle)>,
    _library: Library,
}

fn load() -> Result<Pcap, String> {
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32");
    let npcap = system.join("Npcap").join("wpcap.dll");
    let path = if npcap.exists() { npcap } else { system.join("wpcap.dll") };
    // SAFETY: wpcap.dll comes from the system folder, and the signatures below
    // follow pcap.h. The flag makes Packet.dll load from the same folder.
    unsafe {
        let lib = Library::load_with_flags(&path, LOAD_WITH_ALTERED_SEARCH_PATH)
            .map_err(|_| "Không tìm thấy Npcap, hãy cài từ https://npcap.com".to_string())?;
        macro_rules! get {
            ($name:literal) => {
                lib.get($name).map_err(|_| "Bản Npcap này quá cũ, hãy cài bản mới".to_string())?
            };
        }
        Ok(Pcap {
            findalldevs: get!(b"pcap_findalldevs"),
            freealldevs: get!(b"pcap_freealldevs"),
            create: get!(b"pcap_create"),
            set_snaplen: get!(b"pcap_set_snaplen"),
            set_promisc: get!(b"pcap_set_promisc"),
            set_timeout: get!(b"pcap_set_timeout"),
            set_immediate: get!(b"pcap_set_immediate_mode"),
            set_buffer: get!(b"pcap_set_buffer_size"),
            activate: get!(b"pcap_activate"),
            geterr: get!(b"pcap_geterr"),
            compile: get!(b"pcap_compile"),
            setfilter: get!(b"pcap_setfilter"),
            freecode: get!(b"pcap_freecode"),
            next_ex: get!(b"pcap_next_ex"),
            sendpacket: get!(b"pcap_sendpacket"),
            close: get!(b"pcap_close"),
            _library: lib,
        })
    }
}

fn pcap() -> Result<&'static Pcap, String> {
    static PCAP: OnceLock<Result<Pcap, String>> = OnceLock::new();
    PCAP.get_or_init(load).as_ref().map_err(Clone::clone)
}

/// SAFETY: `p` must be null or a C string.
unsafe fn text(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

pub fn adapters() -> Result<Vec<Adapter>, String> {
    let p = pcap()?;
    let mut err = [0 as c_char; 256];
    let mut list: *const Interface = null();
    // SAFETY: the list is only used until freealldevs.
    unsafe {
        if (p.findalldevs)(&mut list, err.as_mut_ptr()) != 0 {
            return Err(text(err.as_ptr()));
        }
        let mut out = Vec::new();
        let mut i = list;
        while !i.is_null() {
            // Bit 0 is the IP loopback, which has no Ethernet header.
            if (*i).flags & 1 == 0 {
                out.push(Adapter { id: text((*i).name), name: text((*i).description) });
            }
            i = (*i).next;
        }
        (p.freealldevs)(list);
        Ok(out)
    }
}

pub struct Port {
    p: &'static Pcap,
    h: Handle,
}

impl Port {
    pub fn open(id: &str) -> Result<Port, String> {
        let p = pcap()?;
        let name = CString::new(id).map_err(|e| e.to_string())?;
        let mut err = [0 as c_char; 256];
        // SAFETY: the handle is checked and owned by `port`, which closes it.
        unsafe {
            let h = (p.create)(name.as_ptr(), err.as_mut_ptr());
            if h.is_null() {
                return Err(text(err.as_ptr()));
            }
            let port = Port { p, h };
            (p.set_snaplen)(h, 2048);
            (p.set_promisc)(h, 1);
            (p.set_timeout)(h, 50);
            (p.set_immediate)(h, 1);
            (p.set_buffer)(h, 1 << 20);
            if (p.activate)(h) < 0 {
                return Err(format!("Không mở được card mạng: {}", port.error()));
            }
            let mut prog = Program { len: 0, code: null_mut() };
            if (p.compile)(h, &mut prog, c"ether proto 0x88a4".as_ptr(), 1, u32::MAX) < 0 {
                return Err(port.error());
            }
            let r = (p.setfilter)(h, &mut prog);
            (p.freecode)(&mut prog);
            if r < 0 { Err(port.error()) } else { Ok(port) }
        }
    }

    fn error(&self) -> String {
        // SAFETY: the handle is open.
        unsafe { text((self.p.geterr)(self.h)) }
    }

    /// Returns `None` when nothing arrived within a short time.
    pub fn read(&mut self) -> Result<Option<Vec<u8>>, String> {
        let mut head: *const Header = null();
        let mut data: *const u8 = null();
        // SAFETY: on result 1 both pointers are valid until the next call.
        unsafe {
            match (self.p.next_ex)(self.h, &mut head, &mut data) {
                1 => Ok(Some(std::slice::from_raw_parts(data, (*head).caplen as usize).to_vec())),
                0 => Ok(None),
                _ => Err(self.error()),
            }
        }
    }

    pub fn write(&mut self, b: &[u8]) -> Result<(), String> {
        // SAFETY: the pointer and length describe `b`.
        let r = unsafe { (self.p.sendpacket)(self.h, b.as_ptr(), b.len() as c_int) };
        if r != 0 { Err(self.error()) } else { Ok(()) }
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        // SAFETY: the handle is owned by this port.
        unsafe { (self.p.close)(self.h) };
    }
}

#[link(name = "winmm")]
unsafe extern "system" {
    fn timeBeginPeriod(ms: u32) -> u32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> Handle;
    fn SetPriorityClass(process: Handle, class: u32) -> i32;
    fn AttachConsole(process: u32) -> i32;
}

/// Asks for short timer periods and a higher priority, because a late answer
/// looks like a lost frame to the master. Text output goes to the console that
/// started the program, if there is one.
pub fn prepare_process() {
    const HIGH_PRIORITY_CLASS: u32 = 0x80;
    // SAFETY: calls without pointers to our memory.
    unsafe {
        AttachConsole(u32::MAX);
        timeBeginPeriod(1);
        SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS);
    }
}
