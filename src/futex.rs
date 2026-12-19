use crate::errno::Errno;
use crate::sys::{self, nr};
use crate::time::Timespec;
use core::sync::atomic::AtomicU32;

pub const FUTEX_WAIT: i32 = 0;
pub const FUTEX_WAKE: i32 = 1;
pub const FUTEX_FD: i32 = 2;
pub const FUTEX_REQUEUE: i32 = 3;
pub const FUTEX_CMP_REQUEUE: i32 = 4;
pub const FUTEX_WAKE_OP: i32 = 5;
pub const FUTEX_WAIT_BITSET: i32 = 9;
pub const FUTEX_WAKE_BITSET: i32 = 10;
pub const FUTEX_PRIVATE_FLAG: i32 = 128;
pub const FUTEX_CLOCK_REALTIME: i32 = 256;
pub const FUTEX_BITSET_MATCH_ANY: u32 = u32::MAX;

pub fn wait(word: &AtomicU32, expected: u32, timeout: Option<&Timespec>) -> Result<(), Errno> {
    let tp = match timeout {
        Some(t) => t as *const Timespec as usize,
        None => 0,
    };
    let ret = unsafe {
        sys::syscall4(
            nr::FUTEX,
            word.as_ptr() as usize,
            (FUTEX_WAIT | FUTEX_PRIVATE_FLAG) as usize,
            expected as usize,
            tp,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn wait_shared(
    word: &AtomicU32,
    expected: u32,
    timeout: Option<&Timespec>,
) -> Result<(), Errno> {
    let tp = match timeout {
        Some(t) => t as *const Timespec as usize,
        None => 0,
    };
    let ret = unsafe {
        sys::syscall4(
            nr::FUTEX,
            word.as_ptr() as usize,
            FUTEX_WAIT as usize,
            expected as usize,
            tp,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub const WAKE_ALL: u32 = i32::MAX as u32;

pub fn wake(word: &AtomicU32, n: u32) -> Result<usize, Errno> {
    let ret = unsafe {
        sys::syscall3(
            nr::FUTEX,
            word.as_ptr() as usize,
            (FUTEX_WAKE | FUTEX_PRIVATE_FLAG) as usize,
            n.min(WAKE_ALL) as usize,
        )
    };
    sys::cvt(ret)
}

pub fn wait_bitset(
    word: &AtomicU32,
    expected: u32,
    timeout: Option<&Timespec>,
    bitset: u32,
) -> Result<(), Errno> {
    let tp = match timeout {
        Some(t) => t as *const Timespec as usize,
        None => 0,
    };
    let ret = unsafe {
        sys::syscall6(
            nr::FUTEX,
            word.as_ptr() as usize,
            (FUTEX_WAIT_BITSET | FUTEX_PRIVATE_FLAG) as usize,
            expected as usize,
            tp,
            0,
            bitset as usize,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn wake_bitset(word: &AtomicU32, n: u32, bitset: u32) -> Result<usize, Errno> {
    let ret = unsafe {
        sys::syscall6(
            nr::FUTEX,
            word.as_ptr() as usize,
            (FUTEX_WAKE_BITSET | FUTEX_PRIVATE_FLAG) as usize,
            n.min(WAKE_ALL) as usize,
            0,
            0,
            bitset as usize,
        )
    };
    sys::cvt(ret)
}

pub fn requeue(
    word: &AtomicU32,
    nr_wake: u32,
    nr_requeue: u32,
    word2: &AtomicU32,
) -> Result<usize, Errno> {
    let ret = unsafe {
        sys::syscall5(
            nr::FUTEX,
            word.as_ptr() as usize,
            (FUTEX_CMP_REQUEUE | FUTEX_PRIVATE_FLAG) as usize,
            nr_wake.min(WAKE_ALL) as usize,
            nr_requeue.min(WAKE_ALL) as usize,
            word2.as_ptr() as usize,
        )
    };
    sys::cvt(ret)
}
