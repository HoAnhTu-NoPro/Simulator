use super::Adapter;
use crate::esc::ETHER_TYPE;
use std::ffi::CString;
use std::io::{Error, ErrorKind};
use std::mem::{size_of, zeroed};

pub fn prepare_process() {}

pub fn adapters() -> Result<Vec<Adapter>, String> {
    let dir = std::fs::read_dir("/sys/class/net").map_err(|e| e.to_string())?;
    let mut l: Vec<_> = dir.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n != "lo").collect();
    l.sort();
    Ok(l.into_iter().map(|n| Adapter { id: n.clone(), name: n }).collect())
}

pub struct Port(libc::c_int);

fn last() -> String {
    Error::last_os_error().to_string()
}

impl Port {
    pub fn open(id: &str) -> Result<Port, String> {
        let name = CString::new(id).map_err(|e| e.to_string())?;
        let proto = ETHER_TYPE.to_be();
        // SAFETY: plain socket calls; every pointer refers to a live local.
        unsafe {
            let index = libc::if_nametoindex(name.as_ptr());
            if index == 0 {
                return Err(last());
            }
            let fd = libc::socket(libc::AF_PACKET, libc::SOCK_RAW, proto as libc::c_int);
            if fd < 0 {
                return Err(last());
            }
            let port = Port(fd);
            let mut a: libc::sockaddr_ll = zeroed();
            a.sll_family = libc::AF_PACKET as u16;
            a.sll_protocol = proto;
            a.sll_ifindex = index as i32;
            if libc::bind(fd, (&raw const a).cast(), size_of::<libc::sockaddr_ll>() as u32) != 0 {
                return Err(last());
            }
            let tv = libc::timeval { tv_sec: 0, tv_usec: 50_000 };
            if libc::setsockopt(fd, libc::SOL_SOCKET, libc::SO_RCVTIMEO, (&raw const tv).cast(), size_of::<libc::timeval>() as u32) != 0 {
                return Err(last());
            }
            Ok(port)
        }
    }

    /// Returns `None` when nothing arrived within a short time.
    pub fn read(&mut self) -> Result<Option<Vec<u8>>, String> {
        let mut b = vec![0u8; 1600];
        // SAFETY: the buffer and the address outlive the call and their sizes are passed.
        let (n, a) = unsafe {
            let mut a: libc::sockaddr_ll = zeroed();
            let mut l = size_of::<libc::sockaddr_ll>() as u32;
            (libc::recvfrom(self.0, b.as_mut_ptr().cast(), b.len(), 0, (&raw mut a).cast(), &mut l), a)
        };
        if n < 0 {
            let e = Error::last_os_error();
            return if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) { Ok(None) } else { Err(e.to_string()) };
        }
        b.truncate(n as usize);
        Ok((a.sll_pkttype != libc::PACKET_OUTGOING).then_some(b))
    }

    pub fn write(&mut self, b: &[u8]) -> Result<(), String> {
        // SAFETY: the pointer and length describe `b`.
        let n = unsafe { libc::write(self.0, b.as_ptr().cast(), b.len()) };
        if n < 0 { Err(last()) } else { Ok(()) }
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        // SAFETY: the descriptor is owned by this port.
        unsafe { libc::close(self.0) };
    }
}
