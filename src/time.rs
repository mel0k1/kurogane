use crate::errno::Errno;
use crate::sys::{self, nr};

pub const CLOCK_REALTIME: i32 = 0;
pub const CLOCK_MONOTONIC: i32 = 1;
pub const CLOCK_PROCESS_CPUTIME_ID: i32 = 2;
pub const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
pub const CLOCK_MONOTONIC_RAW: i32 = 4;
pub const CLOCK_REALTIME_COARSE: i32 = 5;
pub const CLOCK_MONOTONIC_COARSE: i32 = 6;
pub const CLOCK_BOOTTIME: i32 = 7;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Timespec {
    pub sec: i64,
    pub nsec: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Timeval {
    pub sec: i64,
    pub usec: i64,
}

impl Timespec {
    pub const ZERO: Timespec = Timespec { sec: 0, nsec: 0 };

    pub const fn from_millis(ms: u64) -> Timespec {
        Timespec {
            sec: (ms / 1000) as i64,
            nsec: ((ms % 1000) * 1_000_000) as i64,
        }
    }

    pub const fn from_nanos(ns: u64) -> Timespec {
        Timespec {
            sec: (ns / 1_000_000_000) as i64,
            nsec: (ns % 1_000_000_000) as i64,
        }
    }

    pub const fn as_nanos(self) -> u128 {
        (self.sec as u128) * 1_000_000_000 + (self.nsec as u128)
    }

    pub const fn is_zero(self) -> bool {
        self.sec == 0 && self.nsec == 0
    }
}

pub fn nanosleep(dur: &Timespec) -> Result<Timespec, Errno> {
    let mut rem = Timespec::ZERO;
    let ret = unsafe {
        sys::syscall2(
            nr::NANOSLEEP,
            dur as *const Timespec as usize,
            &mut rem as *mut Timespec as usize,
        )
    };
    sys::cvt(ret).map(|_| rem)
}

pub fn sleep(dur: &Timespec) -> Result<(), Errno> {
    let mut left = *dur;
    loop {
        if left.is_zero() {
            return Ok(());
        }
        let mut rem = Timespec::ZERO;
        let ret = unsafe {
            sys::syscall2(
                nr::NANOSLEEP,
                &left as *const Timespec as usize,
                &mut rem as *mut Timespec as usize,
            )
        };
        match sys::cvt(ret) {
            Ok(_) => return Ok(()),
            Err(e) if e.0 == 4 => {
                if !rem.is_zero() {
                    left = rem;
                }
                continue;
            }
            Err(e) => return Err(e),
        }
    }
}

pub fn sleep_ms(ms: u64) -> Result<(), Errno> {
    sleep(&Timespec::from_millis(ms))
}

pub fn clock_gettime(clk: i32) -> Result<Timespec, Errno> {
    let mut ts = Timespec::ZERO;
    let ret = unsafe {
        sys::syscall2(
            nr::CLOCK_GETTIME,
            clk as usize,
            &mut ts as *mut Timespec as usize,
        )
    };
    sys::cvt(ret).map(|_| ts)
}

pub fn gettimeofday() -> Result<Timeval, Errno> {
    let mut tv = Timeval { sec: 0, usec: 0 };
    let ret = unsafe { sys::syscall2(nr::GETTIMEOFDAY, &mut tv as *mut Timeval as usize, 0) };
    sys::cvt(ret).map(|_| tv)
}

pub fn now_secs() -> i64 {
    match clock_gettime(CLOCK_REALTIME) {
        Ok(ts) => ts.sec,
        Err(_) => 0,
    }
}
