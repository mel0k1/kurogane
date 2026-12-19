use crate::errno::Errno;
use crate::io::{self, Fd};
use crate::sys::{self, nr};

pub const AT_FDCWD: i32 = -100;
pub const AT_SYMLINK_NOFOLLOW: usize = 0x100;
pub const AT_REMOVEDIR: usize = 0x200;
pub const AT_EACCESS: usize = 0x200;
pub const AT_SYMLINK_FOLLOW: usize = 0x400;
pub const AT_EMPTY_PATH: usize = 0x1000;

pub fn mount(
    src: &[u8],
    target: &[u8],
    fstype: &[u8],
    flags: u64,
    data: &[u8],
) -> Result<(), Errno> {
    let srcp = if src.is_empty() {
        0
    } else {
        src.as_ptr() as usize
    };
    let datap = if data.is_empty() {
        0
    } else {
        data.as_ptr() as usize
    };
    let ret = unsafe {
        sys::syscall5(
            nr::MOUNT,
            srcp,
            target.as_ptr() as usize,
            fstype.as_ptr() as usize,
            flags as usize,
            datap,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn umount2(target: &[u8], flags: i32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall2(nr::UMOUNT2, target.as_ptr() as usize, flags as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn chdir(path: &[u8]) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall1(nr::CHDIR, path.as_ptr() as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn fchdir(fd: Fd) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall1(nr::FCHDIR, fd.0 as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn getcwd(buf: &mut [u8]) -> Result<usize, Errno> {
    let ret = unsafe { sys::syscall2(nr::GETCWD, buf.as_mut_ptr() as usize, buf.len()) };
    sys::cvt(ret)
}

pub fn mkdir(path: &[u8], mode: u32) -> Result<(), Errno> {
    #[cfg(target_arch = "x86_64")]
    let ret = unsafe { sys::syscall2(nr::MKDIR, path.as_ptr() as usize, mode as usize) };
    #[cfg(target_arch = "aarch64")]
    let ret = unsafe {
        sys::syscall3(
            nr::MKDIRAT,
            (-100i64) as usize,
            path.as_ptr() as usize,
            mode as usize,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn pivot_root(new_root: &[u8], put_old: &[u8]) -> Result<(), Errno> {
    let ret = unsafe {
        sys::syscall2(
            nr::PIVOT_ROOT,
            new_root.as_ptr() as usize,
            put_old.as_ptr() as usize,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn chroot(path: &[u8]) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall1(nr::CHROOT, path.as_ptr() as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn rename(old: &[u8], new: &[u8]) -> Result<(), Errno> {
    #[cfg(target_arch = "x86_64")]
    let ret = unsafe { sys::syscall2(nr::RENAME, old.as_ptr() as usize, new.as_ptr() as usize) };
    #[cfg(target_arch = "aarch64")]
    let ret = unsafe {
        sys::syscall4(
            nr::RENAMEAT,
            (-100i64) as usize,
            old.as_ptr() as usize,
            (-100i64) as usize,
            new.as_ptr() as usize,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn unlink(path: &[u8]) -> Result<(), Errno> {
    #[cfg(target_arch = "aarch64")]
    return unlinkat(Fd(-100), path, 0);
    #[cfg(target_arch = "x86_64")]
    let ret = unsafe { sys::syscall1(nr::UNLINK, path.as_ptr() as usize) };
    #[cfg(target_arch = "x86_64")]
    sys::cvt(ret).map(|_| ())
}

pub fn rmdir(path: &[u8]) -> Result<(), Errno> {
    let ret = unsafe {
        sys::syscall3(
            nr::UNLINKAT,
            AT_FDCWD as usize,
            path.as_ptr() as usize,
            AT_REMOVEDIR,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn sync() -> Result<(), Errno> {
    let ret = unsafe { sys::syscall0(nr::SYNC) };
    sys::cvt(ret).map(|_| ())
}

pub fn link(old: &[u8], new: &[u8]) -> Result<(), Errno> {
    #[cfg(target_arch = "x86_64")]
    let ret = unsafe { sys::syscall2(nr::LINK, old.as_ptr() as usize, new.as_ptr() as usize) };
    #[cfg(target_arch = "aarch64")]
    let ret = unsafe {
        sys::syscall5(
            nr::LINKAT,
            (-100i64) as usize,
            old.as_ptr() as usize,
            (-100i64) as usize,
            new.as_ptr() as usize,
            0,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn symlink(target: &[u8], linkpath: &[u8]) -> Result<(), Errno> {
    #[cfg(target_arch = "x86_64")]
    let ret = unsafe {
        sys::syscall2(
            nr::SYMLINK,
            target.as_ptr() as usize,
            linkpath.as_ptr() as usize,
        )
    };
    #[cfg(target_arch = "aarch64")]
    let ret = unsafe {
        sys::syscall3(
            nr::SYMLINKAT,
            target.as_ptr() as usize,
            (-100i64) as usize,
            linkpath.as_ptr() as usize,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn readlink(path: &[u8], buf: &mut [u8]) -> Result<usize, Errno> {
    #[cfg(target_arch = "x86_64")]
    let ret = unsafe {
        sys::syscall3(
            nr::READLINK,
            path.as_ptr() as usize,
            buf.as_mut_ptr() as usize,
            buf.len(),
        )
    };
    #[cfg(target_arch = "aarch64")]
    let ret = unsafe {
        sys::syscall4(
            nr::READLINKAT,
            (-100i64) as usize,
            path.as_ptr() as usize,
            buf.as_mut_ptr() as usize,
            buf.len(),
        )
    };
    sys::cvt(ret)
}

pub fn chmod(path: &[u8], mode: u32) -> Result<(), Errno> {
    #[cfg(target_arch = "x86_64")]
    let ret = unsafe { sys::syscall2(nr::CHMOD, path.as_ptr() as usize, mode as usize) };
    #[cfg(target_arch = "aarch64")]
    let ret = unsafe {
        sys::syscall4(
            nr::FCHMODAT,
            (-100i64) as usize,
            path.as_ptr() as usize,
            mode as usize,
            0,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn fchmod(fd: Fd, mode: u32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall2(nr::FCHMOD, fd.0 as usize, mode as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn openat(dirfd: Fd, path: &[u8], flags: i32, mode: u32) -> Result<Fd, Errno> {
    let ret = unsafe {
        sys::syscall4(
            nr::OPENAT,
            dirfd.0 as usize,
            path.as_ptr() as usize,
            flags as usize,
            mode as usize,
        )
    };
    sys::cvt(ret).map(|v| Fd(v as i32))
}

pub fn mkdirat(dirfd: Fd, path: &[u8], mode: u32) -> Result<(), Errno> {
    let ret = unsafe {
        sys::syscall3(
            nr::MKDIRAT,
            dirfd.0 as usize,
            path.as_ptr() as usize,
            mode as usize,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn unlinkat(dirfd: Fd, path: &[u8], flags: usize) -> Result<(), Errno> {
    let ret = unsafe {
        sys::syscall3(
            nr::UNLINKAT,
            dirfd.0 as usize,
            path.as_ptr() as usize,
            flags,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn renameat(olddirfd: Fd, old: &[u8], newdirfd: Fd, new: &[u8]) -> Result<(), Errno> {
    let ret = unsafe {
        sys::syscall4(
            nr::RENAMEAT,
            olddirfd.0 as usize,
            old.as_ptr() as usize,
            newdirfd.0 as usize,
            new.as_ptr() as usize,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn linkat(
    olddirfd: Fd,
    old: &[u8],
    newdirfd: Fd,
    new: &[u8],
    flags: usize,
) -> Result<(), Errno> {
    let ret = unsafe {
        sys::syscall5(
            nr::LINKAT,
            olddirfd.0 as usize,
            old.as_ptr() as usize,
            newdirfd.0 as usize,
            new.as_ptr() as usize,
            flags,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn symlinkat(target: &[u8], newdirfd: Fd, linkpath: &[u8]) -> Result<(), Errno> {
    let ret = unsafe {
        sys::syscall3(
            nr::SYMLINKAT,
            target.as_ptr() as usize,
            newdirfd.0 as usize,
            linkpath.as_ptr() as usize,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn readlinkat(dirfd: Fd, path: &[u8], buf: &mut [u8]) -> Result<usize, Errno> {
    let ret = unsafe {
        sys::syscall4(
            nr::READLINKAT,
            dirfd.0 as usize,
            path.as_ptr() as usize,
            buf.as_mut_ptr() as usize,
            buf.len(),
        )
    };
    sys::cvt(ret)
}

pub fn fchmodat(dirfd: Fd, path: &[u8], mode: u32, flags: usize) -> Result<(), Errno> {
    let ret = unsafe {
        sys::syscall4(
            nr::FCHMODAT,
            dirfd.0 as usize,
            path.as_ptr() as usize,
            mode as usize,
            flags,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn faccessat(dirfd: Fd, path: &[u8], mode: u32, flags: usize) -> Result<(), Errno> {
    let ret = unsafe {
        sys::syscall4(
            nr::FACCESSAT,
            dirfd.0 as usize,
            path.as_ptr() as usize,
            mode as usize,
            flags,
        )
    };
    sys::cvt(ret).map(|_| ())
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StatFs {
    pub f_type: i64,
    pub f_bsize: i64,
    pub f_blocks: u64,
    pub f_bfree: u64,
    pub f_bavail: u64,
    pub f_files: u64,
    pub f_ffree: u64,
    pub f_fsid: [u32; 2],
    pub f_namelen: i64,
    pub f_frsize: i64,
    pub f_flags: i64,
    pub f_spare: [i64; 4],
}

pub fn statfs(path: &[u8]) -> Result<StatFs, Errno> {
    let mut sf = StatFs {
        f_type: 0,
        f_bsize: 0,
        f_blocks: 0,
        f_bfree: 0,
        f_bavail: 0,
        f_files: 0,
        f_ffree: 0,
        f_fsid: [0; 2],
        f_namelen: 0,
        f_frsize: 0,
        f_flags: 0,
        f_spare: [0; 4],
    };
    let ret = unsafe {
        sys::syscall2(
            nr::STATFS,
            path.as_ptr() as usize,
            &mut sf as *mut StatFs as usize,
        )
    };
    sys::cvt(ret)?;
    Ok(sf)
}

pub const DT_UNKNOWN: u8 = 0;
pub const DT_FIFO: u8 = 1;
pub const DT_CHR: u8 = 2;
pub const DT_DIR: u8 = 4;
pub const DT_BLK: u8 = 6;
pub const DT_REG: u8 = 8;
pub const DT_LNK: u8 = 10;
pub const DT_SOCK: u8 = 12;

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dirent<'a> {
    pub ino: u64,
    pub dtype: u8,
    pub name: &'a [u8],
    pub reclen: usize,
}

pub fn parse_dirent64(buf: &[u8], off: usize) -> Option<Dirent<'_>> {
    if off + 19 > buf.len() {
        return None;
    }
    let ino = u64::from_le_bytes(buf[off..off + 8].try_into().ok()?);
    let reclen = u16::from_le_bytes(buf[off + 16..off + 18].try_into().ok()?) as usize;
    if reclen < 19 || off + reclen > buf.len() {
        return None;
    }
    let dtype = buf[off + 18];
    let rest = &buf[off + 19..off + reclen];
    let nlen = rest.iter().position(|&c| c == 0)?;
    Some(Dirent {
        ino,
        dtype,
        name: &rest[..nlen],
        reclen,
    })
}

pub fn walk_dir<const D: usize, F>(
    root: &[u8],
    work: &mut [u8],
    max_depth: usize,
    f: &mut F,
) -> Result<(), Errno>
where
    F: FnMut(&[u8], u8, usize) -> bool,
{
    if root.is_empty() || root.len() + 1 >= work.len() || D < 64 {
        return Err(crate::errno::EINVAL);
    }
    work[..root.len()].copy_from_slice(root);
    walk_rec::<D, F>(work, root.len(), 0, max_depth, f)
}

fn walk_rec<const D: usize, F>(
    work: &mut [u8],
    n: usize,
    depth: usize,
    max_depth: usize,
    f: &mut F,
) -> Result<(), Errno>
where
    F: FnMut(&[u8], u8, usize) -> bool,
{
    if depth >= max_depth {
        return Ok(());
    }
    let mut dents = [0u8; D];
    if n + 1 >= work.len() {
        return Err(crate::errno::EINVAL);
    }
    work[n] = 0;
    let fd = match io::open(&work[..n + 1], io::O_RDONLY | io::O_DIRECTORY, 0) {
        Ok(f) => f,
        Err(e) if e == crate::errno::EINVAL => io::open(&work[..n + 1], io::O_RDONLY, 0)?,
        Err(e) => return Err(e),
    };
    let mut err = Ok(());
    loop {
        let got = match io::retry_eintr(|| getdents64(fd, &mut dents)) {
            Ok(g) => g,
            Err(e) => {
                err = Err(e);
                break;
            }
        };
        if got == 0 {
            break;
        }
        let mut off = 0usize;
        while off < got {
            let d = match parse_dirent64(&dents, off) {
                Some(d) => d,
                None => break,
            };
            off += d.reclen;
            if d.name == b"." || d.name == b".." {
                continue;
            }
            let sep = n > 1 || (n >= 1 && work[0] != b'/');
            let nn = n + sep as usize + d.name.len();
            if nn + 1 >= work.len() {
                err = Err(crate::errno::EINVAL);
                break;
            }
            if sep {
                work[n] = b'/';
            }
            work[n + sep as usize..nn].copy_from_slice(d.name);
            work[nn] = 0;
            let mut dtype = d.dtype;
            if dtype == DT_UNKNOWN {
                let st = match crate::stat::lstat(&work[..nn + 1]) {
                    Ok(st) => st,
                    Err(e) => {
                        err = Err(e);
                        break;
                    }
                };
                dtype = match st.mode & 0o170000 {
                    0o040000 => DT_DIR,
                    0o120000 => DT_LNK,
                    0o100000 => DT_REG,
                    0o020000 => DT_CHR,
                    0o060000 => DT_BLK,
                    0o010000 => DT_FIFO,
                    0o140000 => DT_SOCK,
                    _ => DT_UNKNOWN,
                };
            }
            let descend = f(&work[..nn], dtype, depth + 1);
            if descend
                && dtype == DT_DIR
                && let Err(e) = walk_rec::<D, F>(work, nn, depth + 1, max_depth, f)
            {
                err = Err(e);
                break;
            }
        }
    }
    let _ = io::close(fd);
    err
}
