use crate::errno::Errno;
use crate::sys::{self, nr};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fd(pub i32);

pub const STDIN: Fd = Fd(0);
pub const STDOUT: Fd = Fd(1);
pub const STDERR: Fd = Fd(2);

pub const O_RDONLY: i32 = 0o0;
pub const O_WRONLY: i32 = 0o1;
pub const O_RDWR: i32 = 0o2;
pub const O_ACCMODE: i32 = 0o3;
pub const O_CREAT: i32 = 0o100;
pub const O_EXCL: i32 = 0o200;
pub const O_NOCTTY: i32 = 0o400;
pub const O_TRUNC: i32 = 0o1000;
pub const O_APPEND: i32 = 0o2000;
pub const O_NONBLOCK: i32 = 0o4000;
pub const O_DSYNC: i32 = 0o10000;
pub const O_CLOEXEC: i32 = 0o2000000;
pub const O_DIRECTORY: i32 = 0o200000;
pub const O_NOFOLLOW: i32 = 0o400000;
pub const O_NOATIME: i32 = 0o1000000;
pub const O_PATH: i32 = 0o10000000;
pub const O_SYNC: i32 = 0o4010000;

pub const SEEK_SET: i32 = 0;
pub const SEEK_CUR: i32 = 1;
pub const SEEK_END: i32 = 2;

pub const F_GETFD: i32 = 0;
pub const F_SETFD: i32 = 1;
pub const F_GETFL: i32 = 3;
pub const F_SETFL: i32 = 4;

pub const FD_CLOEXEC: i32 = 1;

pub const IOV_MAX: usize = 1024;

pub fn write(fd: Fd, buf: &[u8]) -> Result<usize, Errno> {
    if buf.is_empty() {
        return Ok(0);
    }
    let ret = unsafe { sys::syscall3(nr::WRITE, fd.0 as usize, buf.as_ptr() as usize, buf.len()) };
    sys::cvt(ret)
}

pub fn read(fd: Fd, buf: &mut [u8]) -> Result<usize, Errno> {
    if buf.is_empty() {
        return Ok(0);
    }
    let ret = unsafe {
        sys::syscall3(
            nr::READ,
            fd.0 as usize,
            buf.as_mut_ptr() as usize,
            buf.len(),
        )
    };
    sys::cvt(ret)
}

pub fn write_all(fd: Fd, mut buf: &[u8]) -> Result<usize, Errno> {
    let mut tot = 0;
    while !buf.is_empty() {
        let n = retry_eintr(|| write(fd, buf))?;
        if n == 0 {
            return Err(crate::errno::EIO);
        }
        tot += n;
        buf = &buf[n..];
    }
    Ok(tot)
}

pub fn read_exact(fd: Fd, buf: &mut [u8]) -> Result<usize, Errno> {
    let mut tot = 0;
    while tot < buf.len() {
        let n = retry_eintr(|| read(fd, &mut buf[tot..]))?;
        if n == 0 {
            break;
        }
        tot += n;
    }
    Ok(tot)
}

pub fn retry_eintr<T, F>(mut f: F) -> Result<T, Errno>
where
    F: FnMut() -> Result<T, Errno>,
{
    loop {
        match f() {
            Ok(v) => return Ok(v),
            Err(e) if e.0 == 4 => continue,
            Err(e) => return Err(e),
        }
    }
}

pub fn lseek(fd: Fd, off: i64, whence: i32) -> Result<i64, Errno> {
    let ret = unsafe { sys::syscall3(nr::LSEEK, fd.0 as usize, off as usize, whence as usize) };
    sys::cvt(ret).map(|v| v as i64)
}

pub fn open(path: &[u8], flags: i32, mode: u32) -> Result<Fd, Errno> {
    #[cfg(target_arch = "x86_64")]
    let ret = unsafe {
        sys::syscall3(
            nr::OPEN,
            path.as_ptr() as usize,
            flags as usize,
            mode as usize,
        )
    };
    #[cfg(target_arch = "aarch64")]
    let ret = unsafe {
        sys::syscall4(
            nr::OPEN,
            (-100i64) as usize,
            path.as_ptr() as usize,
            flags as usize,
            mode as usize,
        )
    };
    sys::cvt(ret).map(|v| Fd(v as i32))
}

pub fn close(fd: Fd) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall1(nr::CLOSE, fd.0 as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn dup(fd: Fd) -> Result<Fd, Errno> {
    let ret = unsafe { sys::syscall1(nr::DUP, fd.0 as usize) };
    sys::cvt(ret).map(|v| Fd(v as i32))
}

pub fn dup2(old: Fd, new: Fd) -> Result<Fd, Errno> {
    #[cfg(target_arch = "x86_64")]
    let ret = unsafe { sys::syscall2(nr::DUP2, old.0 as usize, new.0 as usize) };
    #[cfg(target_arch = "aarch64")]
    let ret = unsafe { sys::syscall3(nr::DUP3, old.0 as usize, new.0 as usize, 0) };
    sys::cvt(ret).map(|v| Fd(v as i32))
}

pub fn dup3(old: Fd, new: Fd, flags: i32) -> Result<Fd, Errno> {
    let ret = unsafe { sys::syscall3(nr::DUP3, old.0 as usize, new.0 as usize, flags as usize) };
    sys::cvt(ret).map(|v| Fd(v as i32))
}

pub fn pipe() -> Result<(Fd, Fd), Errno> {
    let mut fds = [0i32; 2];
    let ret = unsafe { sys::syscall1(nr::PIPE, fds.as_mut_ptr() as usize) };
    sys::cvt(ret).map(|_| (Fd(fds[0]), Fd(fds[1])))
}

pub fn pipe2(flags: i32) -> Result<(Fd, Fd), Errno> {
    let mut fds = [0i32; 2];
    let ret = unsafe { sys::syscall2(nr::PIPE2, fds.as_mut_ptr() as usize, flags as usize) };
    sys::cvt(ret).map(|_| (Fd(fds[0]), Fd(fds[1])))
}

pub fn pread(fd: Fd, buf: &mut [u8], off: i64) -> Result<usize, Errno> {
    if buf.is_empty() {
        return Ok(0);
    }
    let ret = unsafe {
        sys::syscall4(
            nr::PREAD,
            fd.0 as usize,
            buf.as_mut_ptr() as usize,
            buf.len(),
            off as usize,
        )
    };
    sys::cvt(ret)
}

pub fn pwrite(fd: Fd, buf: &[u8], off: i64) -> Result<usize, Errno> {
    if buf.is_empty() {
        return Ok(0);
    }
    let ret = unsafe {
        sys::syscall4(
            nr::PWRITE,
            fd.0 as usize,
            buf.as_ptr() as usize,
            buf.len(),
            off as usize,
        )
    };
    sys::cvt(ret)
}

pub fn readv(fd: Fd, bufs: &mut [&mut [u8]]) -> Result<usize, Errno> {
    if bufs.is_empty() {
        return Ok(0);
    }
    let mut iov = [crate::net::Iovec {
        base: core::ptr::null_mut(),
        len: 0,
    }; 1024];
    if bufs.len() > iov.len() {
        return Err(crate::errno::EINVAL);
    }
    for (i, b) in bufs.iter_mut().enumerate() {
        iov[i] = crate::net::Iovec {
            base: b.as_mut_ptr(),
            len: b.len(),
        };
    }
    let ret = unsafe {
        sys::syscall3(
            nr::READV,
            fd.0 as usize,
            iov.as_mut_ptr() as usize,
            bufs.len(),
        )
    };
    sys::cvt(ret)
}

pub fn writev(fd: Fd, bufs: &[&[u8]]) -> Result<usize, Errno> {
    if bufs.is_empty() {
        return Ok(0);
    }
    let mut iov = [crate::net::Iovec {
        base: core::ptr::null_mut(),
        len: 0,
    }; 1024];
    if bufs.len() > iov.len() {
        return Err(crate::errno::EINVAL);
    }
    for (i, b) in bufs.iter().enumerate() {
        iov[i] = crate::net::Iovec {
            base: b.as_ptr() as *mut u8,
            len: b.len(),
        };
    }
    let ret = unsafe {
        sys::syscall3(
            nr::WRITEV,
            fd.0 as usize,
            iov.as_mut_ptr() as usize,
            bufs.len(),
        )
    };
    sys::cvt(ret)
}

pub fn fcntl(fd: Fd, cmd: i32) -> Result<i32, Errno> {
    let ret = unsafe { sys::syscall2(nr::FCNTL, fd.0 as usize, cmd as usize) };
    sys::cvt(ret).map(|v| v as i32)
}

pub fn fcntl_arg(fd: Fd, cmd: i32, arg: i32) -> Result<i32, Errno> {
    let ret = unsafe { sys::syscall3(nr::FCNTL, fd.0 as usize, cmd as usize, arg as usize) };
    sys::cvt(ret).map(|v| v as i32)
}

pub fn set_cloexec(fd: Fd) -> Result<(), Errno> {
    let fl = fcntl(fd, F_GETFD)?;
    fcntl_arg(fd, F_SETFD, fl | FD_CLOEXEC).map(|_| ())
}

pub fn getdents64(fd: Fd, buf: &mut [u8]) -> Result<usize, Errno> {
    if buf.is_empty() {
        return Ok(0);
    }
    let ret = unsafe {
        sys::syscall3(
            nr::GETDENTS64,
            fd.0 as usize,
            buf.as_mut_ptr() as usize,
            buf.len(),
        )
    };
    sys::cvt(ret)
}

pub struct Dirent<'a> {
    pub ino: u64,
    pub type_: u8,
    pub name: &'a [u8],
}

pub struct Dirents<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Dirents<'a> {
    pub fn new(buf: &'a [u8]) -> Dirents<'a> {
        Dirents { buf, pos: 0 }
    }
}

impl<'a> Iterator for Dirents<'a> {
    type Item = Dirent<'a>;

    fn next(&mut self) -> Option<Dirent<'a>> {
        let rest = &self.buf[self.pos..];
        if rest.len() < 19 {
            return None;
        }
        let reclen = u16::from_ne_bytes([rest[16], rest[17]]) as usize;
        if reclen < 19 || reclen > rest.len() {
            return None;
        }
        let rec = &rest[..reclen];
        let mut ino_b = [0u8; 8];
        ino_b.copy_from_slice(&rec[0..8]);
        let raw = &rec[19..];
        let nl = raw.iter().position(|&c| c == 0).unwrap_or(0);
        let name = if nl > 0 { &raw[..nl] } else { &raw[..0] };
        self.pos += reclen;
        Some(Dirent {
            ino: u64::from_ne_bytes(ino_b),
            type_: rec[18],
            name,
        })
    }
}
