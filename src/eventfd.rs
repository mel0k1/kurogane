use crate::errno::Errno;
use crate::io::{self, Fd};
use crate::sys::{self, nr};

pub const EFD_SEMAPHORE: i32 = 1;
pub const EFD_CLOEXEC: i32 = 0o2000000;
pub const EFD_NONBLOCK: i32 = 0o4000;

pub fn create(init: u32, flags: i32) -> Result<Fd, Errno> {
    let ret = unsafe { sys::syscall2(nr::EVENTFD2, init as usize, flags as usize) };
    sys::cvt(ret).map(|v| Fd(v as i32))
}

pub fn read(fd: Fd) -> Result<u64, Errno> {
    let mut buf = [0u8; 8];
    let n = io::read_exact(fd, &mut buf)?;
    if n < 8 {
        return Err(crate::errno::EINVAL);
    }
    Ok(u64::from_ne_bytes(buf))
}

pub fn write(fd: Fd, val: u64) -> Result<(), Errno> {
    let buf = val.to_ne_bytes();
    io::write_all(fd, &buf).map(|_| ())
}
