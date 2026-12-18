use core::arch::asm;

use crate::errno::Errno;

pub type Raw = isize;

pub mod nr {
    pub const READ: usize = 0;
    pub const WRITE: usize = 1;
    pub const OPEN: usize = 2;
    pub const CLOSE: usize = 3;
    pub const STAT: usize = 4;
    pub const FSTAT: usize = 5;
    pub const LSTAT: usize = 6;
    pub const POLL: usize = 7;
    pub const LSEEK: usize = 8;
    pub const MMAP: usize = 9;
    pub const MPROTECT: usize = 10;
    pub const MUNMAP: usize = 11;
    pub const BRK: usize = 12;
    pub const RT_SIGACTION: usize = 13;
    pub const RT_SIGPROCMASK: usize = 14;
    pub const IOCTL: usize = 16;
    pub const PREAD: usize = 17;
    pub const PWRITE: usize = 18;
    pub const READV: usize = 19;
    pub const WRITEV: usize = 20;
    pub const PIPE: usize = 22;
    pub const DUP: usize = 32;
    pub const DUP2: usize = 33;
    pub const NANOSLEEP: usize = 35;
    pub const GETPID: usize = 39;
    pub const SOCKET: usize = 41;
    pub const CONNECT: usize = 42;
    pub const ACCEPT: usize = 43;
    pub const SENDTO: usize = 44;
    pub const RECVFROM: usize = 45;
    pub const SENDMSG: usize = 46;
    pub const RECVMSG: usize = 47;
    pub const SHUTDOWN: usize = 48;
    pub const BIND: usize = 49;
    pub const LISTEN: usize = 50;
    pub const GETSOCKNAME: usize = 51;
    pub const GETPEERNAME: usize = 52;
    pub const SOCKETPAIR: usize = 53;
    pub const SETSOCKOPT: usize = 54;
    pub const GETSOCKOPT: usize = 55;
    pub const FORK: usize = 57;
    pub const EXECVE: usize = 59;
    pub const EXIT: usize = 60;
    pub const WAIT4: usize = 61;
    pub const KILL: usize = 62;
    pub const UNAME: usize = 63;
    pub const FCNTL: usize = 72;
    pub const GETCWD: usize = 79;
    pub const CHDIR: usize = 80;
    pub const FCHDIR: usize = 81;
    pub const RENAME: usize = 82;
    pub const MKDIR: usize = 83;
    pub const RMDIR: usize = 84;
    pub const LINK: usize = 86;
    pub const UNLINK: usize = 87;
    pub const SYMLINK: usize = 88;
    pub const READLINK: usize = 89;
    pub const CHMOD: usize = 90;
    pub const FCHMOD: usize = 91;
    pub const GETUID: usize = 102;
    pub const GETGID: usize = 104;
    pub const GETEUID: usize = 107;
    pub const GETEGID: usize = 108;
    pub const GETPPID: usize = 110;
    pub const SETPGID: usize = 109;
    pub const SETSID: usize = 112;
    pub const GETTIMEOFDAY: usize = 96;
    pub const MSYNC: usize = 26;
    pub const MADVISE: usize = 28;
    pub const PIVOT_ROOT: usize = 155;
    pub const CHROOT: usize = 161;
    pub const SYNC: usize = 162;
    pub const MOUNT: usize = 165;
    pub const UMOUNT2: usize = 166;
    pub const REBOOT: usize = 169;
    pub const SETHOSTNAME: usize = 170;
    pub const STATFS: usize = 137;
    pub const UTIMES: usize = 235;
    pub const OPENAT: usize = 257;
    pub const MKDIRAT: usize = 258;
    pub const NEWFSTATAT: usize = 262;
    pub const UNLINKAT: usize = 263;
    pub const RENAMEAT: usize = 264;
    pub const LINKAT: usize = 265;
    pub const SYMLINKAT: usize = 266;
    pub const READLINKAT: usize = 267;
    pub const FCHMODAT: usize = 268;
    pub const FACCESSAT: usize = 269;
    pub const GETDENTS64: usize = 217;
    pub const CLOCK_GETTIME: usize = 228;
    pub const EXIT_GROUP: usize = 231;
    pub const EPOLL_WAIT: usize = 232;
    pub const TIMERFD_CREATE: usize = 253;
    pub const TIMERFD_SETTIME: usize = 254;
    pub const TIMERFD_GETTIME: usize = 255;
    pub const ACCEPT4: usize = 288;
    pub const EVENTFD2: usize = 290;
    pub const DUP3: usize = 292;
    pub const PIPE2: usize = 293;
    pub const GETRANDOM: usize = 318;
    pub const CLONE: usize = 56;
    pub const CLONE3: usize = 435;
    pub const FUTEX: usize = 202;
    pub const SET_TID_ADDRESS: usize = 218;
    pub const GETTID: usize = 186;
    pub const TGKILL: usize = 131;
    pub const ARCH_PRCTL: usize = 158;
    pub const EPOLL_CREATE1: usize = 213;
    pub const EPOLL_CTL: usize = 281;
    pub const SIGNALFD4: usize = 289;
}

pub const ERRNO_MAX: Raw = -4095;

#[inline]
pub unsafe fn syscall0(n: usize) -> Raw {
    let ret: Raw;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") n as Raw => ret,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack)
        );
    }
    ret
}

#[inline]
pub unsafe fn syscall1(n: usize, a1: usize) -> Raw {
    let ret: Raw;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") n as Raw => ret,
            inlateout("rdi") a1 as Raw => _,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack)
        );
    }
    ret
}

#[inline]
pub unsafe fn syscall2(n: usize, a1: usize, a2: usize) -> Raw {
    let ret: Raw;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") n as Raw => ret,
            inlateout("rdi") a1 as Raw => _,
            inlateout("rsi") a2 as Raw => _,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack)
        );
    }
    ret
}

#[inline]
pub unsafe fn syscall3(n: usize, a1: usize, a2: usize, a3: usize) -> Raw {
    let ret: Raw;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") n as Raw => ret,
            inlateout("rdi") a1 as Raw => _,
            inlateout("rsi") a2 as Raw => _,
            inlateout("rdx") a3 as Raw => _,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack)
        );
    }
    ret
}

#[inline]
pub unsafe fn syscall4(n: usize, a1: usize, a2: usize, a3: usize, a4: usize) -> Raw {
    let ret: Raw;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") n as Raw => ret,
            inlateout("rdi") a1 as Raw => _,
            inlateout("rsi") a2 as Raw => _,
            inlateout("rdx") a3 as Raw => _,
            inlateout("r10") a4 as Raw => _,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack)
        );
    }
    ret
}

#[inline]
pub unsafe fn syscall5(n: usize, a1: usize, a2: usize, a3: usize, a4: usize, a5: usize) -> Raw {
    let ret: Raw;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") n as Raw => ret,
            inlateout("rdi") a1 as Raw => _,
            inlateout("rsi") a2 as Raw => _,
            inlateout("rdx") a3 as Raw => _,
            inlateout("r10") a4 as Raw => _,
            inlateout("r8") a5 as Raw => _,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack)
        );
    }
    ret
}

pub fn cvt(ret: Raw) -> Result<usize, Errno> {
    if (ERRNO_MAX..0).contains(&ret) {
        Err(Errno((-ret) as u32))
    } else {
        Ok(ret as usize)
    }
}

#[inline]
pub unsafe fn syscall6(
    n: usize,
    a1: usize,
    a2: usize,
    a3: usize,
    a4: usize,
    a5: usize,
    a6: usize,
) -> Raw {
    let ret: Raw;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") n as Raw => ret,
            inlateout("rdi") a1 as Raw => _,
            inlateout("rsi") a2 as Raw => _,
            inlateout("rdx") a3 as Raw => _,
            inlateout("r10") a4 as Raw => _,
            inlateout("r8") a5 as Raw => _,
            inlateout("r9") a6 as Raw => _,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack)
        );
    }
    ret
}
