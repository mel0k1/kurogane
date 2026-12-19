use crate::errno::Errno;
use crate::io::{self, Fd};
use crate::signal::SigSet;
use crate::sys::{self, nr};

pub const SFD_CLOEXEC: i32 = 0o2000000;
pub const SFD_NONBLOCK: i32 = 0o4000;

pub const SIGINFO_SIZE: usize = 128;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SigInfo {
    pub signo: u32,
    pub errno_: u32,
    pub code: u32,
    pub pid: u32,
    pub uid: u32,
    pub rest: [u8; 108],
}

impl Default for SigInfo {
    fn default() -> SigInfo {
        SigInfo {
            signo: 0,
            errno_: 0,
            code: 0,
            pid: 0,
            uid: 0,
            rest: [0; 108],
        }
    }
}

pub fn create(mask: &SigSet, flags: i32) -> Result<Fd, Errno> {
    create_over(-1, mask, flags)
}

pub fn create_over(fd: i32, mask: &SigSet, flags: i32) -> Result<Fd, Errno> {
    let ret = unsafe {
        sys::syscall4(
            nr::SIGNALFD4,
            fd as usize,
            mask as *const SigSet as usize,
            8,
            flags as usize,
        )
    };
    sys::cvt(ret).map(|v| Fd(v as i32))
}

pub fn read(fd: Fd) -> Result<SigInfo, Errno> {
    let mut info = SigInfo::default();
    let buf = unsafe {
        core::slice::from_raw_parts_mut(&mut info as *mut SigInfo as *mut u8, SIGINFO_SIZE)
    };
    let n = io::read(fd, buf)?;
    if n < SIGINFO_SIZE {
        return Err(crate::errno::EAGAIN);
    }
    Ok(info)
}
