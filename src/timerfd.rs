use crate::errno::Errno;
use crate::io::Fd;
use crate::sys::{self, nr};
use crate::time::Timespec;

pub const TFD_CLOEXEC: i32 = 0o2000000;
pub const TFD_NONBLOCK: i32 = 0o4000;
pub const TFD_TIMER_ABSTIME: i32 = 1;
pub const TFD_TIMER_CANCEL_ON_SET: i32 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Itimerspec {
    pub interval: Timespec,
    pub value: Timespec,
}

impl Itimerspec {
    pub const fn once_after(dur: Timespec) -> Itimerspec {
        Itimerspec {
            interval: Timespec { sec: 0, nsec: 0 },
            value: dur,
        }
    }

    pub const fn periodic(interval: Timespec, first: Timespec) -> Itimerspec {
        Itimerspec {
            interval,
            value: first,
        }
    }
}

pub fn create(clock: i32, flags: i32) -> Result<Fd, Errno> {
    let ret = unsafe { sys::syscall2(nr::TIMERFD_CREATE, clock as usize, flags as usize) };
    sys::cvt(ret).map(|v| Fd(v as i32))
}

pub fn settime(
    fd: Fd,
    flags: i32,
    new: &Itimerspec,
    old: Option<&mut Itimerspec>,
) -> Result<(), Errno> {
    let oldp = match old {
        Some(o) => o as *mut Itimerspec as usize,
        None => 0,
    };
    let ret = unsafe {
        sys::syscall4(
            nr::TIMERFD_SETTIME,
            fd.0 as usize,
            flags as usize,
            new as *const Itimerspec as usize,
            oldp,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn gettime(fd: Fd) -> Result<Itimerspec, Errno> {
    let mut it = Itimerspec {
        interval: Timespec { sec: 0, nsec: 0 },
        value: Timespec { sec: 0, nsec: 0 },
    };
    let ret = unsafe {
        sys::syscall2(
            nr::TIMERFD_GETTIME,
            fd.0 as usize,
            &mut it as *mut Itimerspec as usize,
        )
    };
    sys::cvt(ret).map(|_| it)
}
