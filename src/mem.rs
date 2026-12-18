use crate::errno::Errno;
use crate::sys::{self, nr};

pub const PROT_NONE: u32 = 0;
pub const PROT_READ: u32 = 1;
pub const PROT_WRITE: u32 = 2;
pub const PROT_EXEC: u32 = 4;

pub const MAP_SHARED: u32 = 0x01;
pub const MAP_PRIVATE: u32 = 0x02;
pub const MAP_FIXED: u32 = 0x10;
pub const MAP_ANONYMOUS: u32 = 0x20;
pub const MAP_32BIT: u32 = 0x40;
pub const MAP_GROWSDOWN: u32 = 0x0100;
pub const MAP_DENYWRITE: u32 = 0x0800;
pub const MAP_EXECUTABLE: u32 = 0x1000;
pub const MAP_LOCKED: u32 = 0x2000;
pub const MAP_NORESERVE: u32 = 0x4000;
pub const MAP_POPULATE: u32 = 0x8000;
pub const MAP_NONBLOCK: u32 = 0x10000;
pub const MAP_STACK: u32 = 0x20000;
pub const MAP_HUGETLB: u32 = 0x40000;
pub const MAP_FIXED_NOREPLACE: u32 = 0x100000;

pub const MS_SYNC: u32 = 4;
pub const MS_ASYNC: u32 = 1;
pub const MS_INVALIDATE: u32 = 2;

pub const MADV_NORMAL: u32 = 0;
pub const MADV_RANDOM: u32 = 1;
pub const MADV_SEQUENTIAL: u32 = 2;
pub const MADV_WILLNEED: u32 = 3;
pub const MADV_DONTNEED: u32 = 4;
pub const MADV_FREE: u32 = 8;
pub const MADV_REMOVE: u32 = 9;
pub const MADV_DONTFORK: u32 = 10;
pub const MADV_DOFORK: u32 = 11;

pub fn mmap(
    addr: usize,
    len: usize,
    prot: u32,
    flags: u32,
    fd: i32,
    offset: i64,
) -> Result<*mut u8, Errno> {
    let ret = unsafe {
        sys::syscall6(
            nr::MMAP,
            addr,
            len,
            prot as usize,
            flags as usize,
            fd as usize,
            offset as usize,
        )
    };
    sys::cvt(ret).map(|v| v as *mut u8)
}

pub fn munmap(ptr: *mut u8, len: usize) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall2(nr::MUNMAP, ptr as usize, len) };
    sys::cvt(ret).map(|_| ())
}

pub fn mprotect(ptr: *mut u8, len: usize, prot: u32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall3(nr::MPROTECT, ptr as usize, len, prot as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn madvise(ptr: *mut u8, len: usize, advice: u32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall3(nr::MADVISE, ptr as usize, len, advice as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn msync(ptr: *mut u8, len: usize, flags: u32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall3(nr::MSYNC, ptr as usize, len, flags as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn brk(addr: usize) -> Result<*mut u8, Errno> {
    let ret = unsafe { sys::syscall1(nr::BRK, addr) } as usize;
    if addr != 0 && ret < addr {
        return Err(crate::errno::ENOMEM);
    }
    Ok(ret as *mut u8)
}

pub fn anon_mmap(len: usize, prot: u32) -> Result<*mut u8, Errno> {
    mmap(0, len, prot, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0)
}

pub fn anon_mmap_flags(len: usize, prot: u32, extra_flags: u32) -> Result<*mut u8, Errno> {
    mmap(
        0,
        len,
        prot,
        MAP_PRIVATE | MAP_ANONYMOUS | extra_flags,
        -1,
        0,
    )
}

pub fn map_file(len: usize, prot: u32, fd: crate::io::Fd, offset: i64) -> Result<*mut u8, Errno> {
    mmap(0, len, prot, MAP_SHARED, fd.0, offset)
}
