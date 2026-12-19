use crate::errno::Errno;
use crate::io::Fd;
use crate::sys::{self, nr};

pub const EPOLL_CTL_ADD: i32 = 1;
pub const EPOLL_CTL_DEL: i32 = 2;
pub const EPOLL_CTL_MOD: i32 = 3;

pub const EPOLL_CLOEXEC: i32 = 0o2000000;

pub const EPOLLIN: u32 = 0x001;
pub const EPOLLPRI: u32 = 0x002;
pub const EPOLLOUT: u32 = 0x004;
pub const EPOLLERR: u32 = 0x008;
pub const EPOLLHUP: u32 = 0x010;
pub const EPOLLRDNORM: u32 = 0x040;
pub const EPOLLRDBAND: u32 = 0x080;
pub const EPOLLWRNORM: u32 = 0x100;
pub const EPOLLWRBAND: u32 = 0x200;
pub const EPOLLMSG: u32 = 0x400;
pub const EPOLLRDHUP: u32 = 0x2000;
pub const EPOLLEXCLUSIVE: u32 = 0x10000000;
pub const EPOLLWAKEUP: u32 = 0x20000000;
pub const EPOLLONESHOT: u32 = 0x40000000;
pub const EPOLLET: u32 = 0x80000000;

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct Event {
    pub events: u32,
    pub data: u64,
}

impl Event {
    pub const fn new(events: u32, data: u64) -> Event {
        Event { events, data }
    }
}

pub fn create1(flags: i32) -> Result<Fd, Errno> {
    let ret = unsafe { sys::syscall1(nr::EPOLL_CREATE1, flags as usize) };
    sys::cvt(ret).map(|v| Fd(v as i32))
}

pub fn ctl(epfd: Fd, op: i32, fd: Fd, event: Option<&Event>) -> Result<(), Errno> {
    let evp = match event {
        Some(e) => e as *const Event as usize,
        None => 0,
    };
    let ret = unsafe {
        sys::syscall4(
            nr::EPOLL_CTL,
            epfd.0 as usize,
            op as usize,
            fd.0 as usize,
            evp,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn wait(epfd: Fd, events: &mut [Event], timeout_ms: i32) -> Result<usize, Errno> {
    if events.is_empty() {
        return Ok(0);
    }
    #[cfg(target_arch = "x86_64")]
    let ret = unsafe {
        sys::syscall4(
            nr::EPOLL_WAIT,
            epfd.0 as usize,
            events.as_mut_ptr() as usize,
            events.len(),
            timeout_ms as isize as usize,
        )
    };
    #[cfg(target_arch = "aarch64")]
    let ret = unsafe {
        sys::syscall6(
            nr::EPOLL_PWAIT,
            epfd.0 as usize,
            events.as_mut_ptr() as usize,
            events.len(),
            timeout_ms as isize as usize,
            0,
            0,
        )
    };
    sys::cvt(ret)
}
