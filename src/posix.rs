use crate::errno;
use crate::fs;
use crate::io::{self, Fd};
use crate::process;
use crate::sys::{self, nr};

pub const SEEK_SET: i32 = 0;
pub const SEEK_CUR: i32 = 1;
pub const SEEK_END: i32 = 2;

pub const SC_CLK_TCK: i32 = 1;
pub const SC_NPROCESSORS_CONF: i32 = 2;
pub const SC_NPROCESSORS_ONLN: i32 = 3;
pub const SC_OPEN_MAX: i32 = 4;
pub const SC_PAGESIZE: i32 = 5;
pub const SC_LINE_MAX: i32 = 6;
pub const SC_NGROUPS_MAX: i32 = 7;

fn fail(e: errno::Errno) -> i32 {
    errno::set_errno(e);
    -1
}

pub fn open(path: &[u8], flags: i32, mode: u32) -> i32 {
    match io::open(path, flags, mode) {
        Ok(fd) => fd.0,
        Err(e) => fail(e),
    }
}

pub fn read(fd: i32, buf: &mut [u8]) -> isize {
    match io::read(Fd(fd), buf) {
        Ok(n) => n as isize,
        Err(e) => fail(e) as isize,
    }
}

pub fn write(fd: i32, buf: &[u8]) -> isize {
    match io::write(Fd(fd), buf) {
        Ok(n) => n as isize,
        Err(e) => fail(e) as isize,
    }
}

pub fn close(fd: i32) -> i32 {
    match io::close(Fd(fd)) {
        Ok(_) => 0,
        Err(e) => fail(e),
    }
}

pub fn lseek(fd: i32, off: i64, whence: i32) -> i64 {
    match io::lseek(Fd(fd), off, whence) {
        Ok(n) => n,
        Err(e) => fail(e) as i64,
    }
}

pub fn unlink(path: &[u8]) -> i32 {
    match fs::unlink(path) {
        Ok(_) => 0,
        Err(e) => fail(e),
    }
}

pub fn mkdir(path: &[u8], mode: u32) -> i32 {
    match fs::mkdir(path, mode) {
        Ok(_) => 0,
        Err(e) => fail(e),
    }
}

pub fn rmdir(path: &[u8]) -> i32 {
    match fs::rmdir(path) {
        Ok(_) => 0,
        Err(e) => fail(e),
    }
}

pub fn rename(old: &[u8], new: &[u8]) -> i32 {
    match fs::rename(old, new) {
        Ok(_) => 0,
        Err(e) => fail(e),
    }
}

pub fn dup(fd: i32) -> i32 {
    match io::dup(Fd(fd)) {
        Ok(n) => n.0,
        Err(e) => fail(e),
    }
}

pub fn dup2(old: i32, new: i32) -> i32 {
    match io::dup2(Fd(old), Fd(new)) {
        Ok(n) => n.0,
        Err(e) => fail(e),
    }
}

pub fn waitpid(pid: i32, status: Option<&mut i32>, options: i32) -> i32 {
    match process::wait4(pid, options) {
        Ok((wpid, st)) => {
            if let Some(out) = status {
                *out = st;
            }
            wpid
        }
        Err(e) => fail(e),
    }
}

pub fn getpid() -> i32 {
    process::getpid() as i32
}

pub fn getuid() -> i32 {
    process::getuid() as i32
}

pub fn geteuid() -> i32 {
    process::geteuid() as i32
}

pub fn getgid() -> i32 {
    process::getgid() as i32
}

pub fn getegid() -> i32 {
    process::getegid() as i32
}

fn sched_getaffinity(mask: &mut [u64]) -> Result<usize, errno::Errno> {
    let ret = unsafe {
        sys::syscall3(
            nr::SCHED_GETAFFINITY,
            0,
            mask.len() * 8,
            mask.as_mut_ptr() as usize,
        )
    };
    sys::cvt(ret)
}

fn prlimit_nofile() -> Result<u64, errno::Errno> {
    let mut lim = [0u64; 2];
    let ret = unsafe { sys::syscall4(nr::PRLIMIT64, 0, 7, 0, lim.as_mut_ptr() as usize) };
    sys::cvt(ret).map(|_| lim[0])
}

pub fn sysconf(name: i32) -> i64 {
    match name {
        SC_PAGESIZE => 4096,
        SC_CLK_TCK => 100,
        SC_LINE_MAX => 2048,
        SC_NGROUPS_MAX => 65536,
        SC_NPROCESSORS_CONF | SC_NPROCESSORS_ONLN => {
            let mut mask = [0u64; 16];
            match sched_getaffinity(&mut mask) {
                Ok(n) => {
                    let bits = n * 8;
                    let mut count = 0u64;
                    for (i, word) in mask.iter().enumerate() {
                        if i * 64 >= bits {
                            break;
                        }
                        count += word.count_ones() as u64;
                    }
                    if count == 0 { 1 } else { count as i64 }
                }
                Err(e) => fail(e) as i64,
            }
        }
        SC_OPEN_MAX => match prlimit_nofile() {
            Ok(v) => v as i64,
            Err(_) => 1024,
        },
        _ => fail(errno::EINVAL) as i64,
    }
}
