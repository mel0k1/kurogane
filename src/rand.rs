use crate::errno::Errno;
use crate::sys::{self, nr};

pub const GRND_NONBLOCK: u32 = 1;
pub const GRND_RANDOM: u32 = 2;

pub fn getrandom(buf: &mut [u8], flags: u32) -> Result<usize, Errno> {
    if buf.is_empty() {
        return Ok(0);
    }
    let ret = unsafe {
        sys::syscall3(
            nr::GETRANDOM,
            buf.as_mut_ptr() as usize,
            buf.len(),
            flags as usize,
        )
    };
    sys::cvt(ret)
}

pub fn fill(buf: &mut [u8]) -> Result<(), Errno> {
    let mut done = 0;
    while done < buf.len() {
        let n = crate::io::retry_eintr(|| getrandom(&mut buf[done..], GRND_NONBLOCK))?;
        done += n;
    }
    Ok(())
}
