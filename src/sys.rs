use core::arch::asm;

use crate::errno::Errno;

pub type Raw = isize;

#[cfg(target_arch = "x86_64")]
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
    pub const SCHED_GETAFFINITY: usize = 204;
    pub const PRLIMIT64: usize = 302;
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

#[cfg(target_arch = "aarch64")]
pub mod nr {
    pub const READ: usize = 63;
    pub const WRITE: usize = 64;
    pub const OPEN: usize = 56;
    pub const CLOSE: usize = 57;
    pub const STAT: usize = 79;
    pub const FSTAT: usize = 80;
    pub const LSTAT: usize = 79;
    pub const POLL: usize = 73;
    pub const PPOLL: usize = 73;
    pub const LSEEK: usize = 62;
    pub const MMAP: usize = 222;
    pub const MPROTECT: usize = 226;
    pub const MUNMAP: usize = 215;
    pub const BRK: usize = 214;
    pub const MSYNC: usize = 227;
    pub const MADVISE: usize = 233;
    pub const RT_SIGACTION: usize = 134;
    pub const RT_SIGPROCMASK: usize = 135;
    pub const RT_SIGRETURN: usize = 139;
    pub const SIGALTSTACK: usize = 132;
    pub const IOCTL: usize = 29;
    pub const PREAD: usize = 67;
    pub const PWRITE: usize = 68;
    pub const READV: usize = 65;
    pub const WRITEV: usize = 66;
    pub const PIPE: usize = 59;
    pub const PIPE2: usize = 59;
    pub const DUP: usize = 23;
    pub const DUP2: usize = 24;
    pub const DUP3: usize = 24;
    pub const FCNTL: usize = 25;
    pub const NANOSLEEP: usize = 101;
    pub const GETPID: usize = 172;
    pub const GETPPID: usize = 173;
    pub const GETUID: usize = 174;
    pub const GETEUID: usize = 175;
    pub const GETGID: usize = 176;
    pub const GETEGID: usize = 177;
    pub const GETTID: usize = 178;
    pub const SOCKET: usize = 198;
    pub const SOCKETPAIR: usize = 199;
    pub const BIND: usize = 200;
    pub const LISTEN: usize = 201;
    pub const ACCEPT: usize = 202;
    pub const CONNECT: usize = 203;
    pub const SENDTO: usize = 206;
    pub const RECVFROM: usize = 207;
    pub const SENDMSG: usize = 211;
    pub const RECVMSG: usize = 212;
    pub const SHUTDOWN: usize = 210;
    pub const GETSOCKNAME: usize = 204;
    pub const GETPEERNAME: usize = 205;
    pub const SETSOCKOPT: usize = 208;
    pub const GETSOCKOPT: usize = 209;
    pub const ACCEPT4: usize = 242;
    pub const FORK: usize = 220;
    pub const CLONE: usize = 220;
    pub const CLONE3: usize = 435;
    pub const EXECVE: usize = 221;
    pub const EXIT: usize = 93;
    pub const EXIT_GROUP: usize = 94;
    pub const WAIT4: usize = 260;
    pub const KILL: usize = 129;
    pub const TGKILL: usize = 131;
    pub const UNAME: usize = 160;
    pub const SETHOSTNAME: usize = 161;
    pub const GETCWD: usize = 17;
    pub const CHDIR: usize = 49;
    pub const FCHDIR: usize = 50;
    pub const MKDIR: usize = 34;
    pub const MKDIRAT: usize = 34;
    pub const UNLINK: usize = 35;
    pub const UNLINKAT: usize = 35;
    pub const RMDIR: usize = 35;
    pub const SYMLINK: usize = 36;
    pub const SYMLINKAT: usize = 36;
    pub const LINK: usize = 37;
    pub const LINKAT: usize = 37;
    pub const RENAME: usize = 38;
    pub const RENAMEAT: usize = 38;
    pub const CHMOD: usize = 53;
    pub const FCHMODAT: usize = 53;
    pub const FCHMOD: usize = 52;
    pub const READLINK: usize = 78;
    pub const READLINKAT: usize = 78;
    pub const NEWFSTATAT: usize = 79;
    pub const STATX: usize = 291;
    pub const OPENAT: usize = 56;
    pub const GETTIMEOFDAY: usize = 169;
    pub const GETDENTS64: usize = 61;
    pub const SCHED_GETAFFINITY: usize = 123;
    pub const PRLIMIT64: usize = 261;
    pub const FACCESSAT: usize = 48;
    pub const PIVOT_ROOT: usize = 41;
    pub const CHROOT: usize = 51;
    pub const MOUNT: usize = 40;
    pub const UMOUNT2: usize = 39;
    pub const SYNC: usize = 81;
    pub const STATFS: usize = 43;
    pub const REBOOT: usize = 142;
    pub const SETPGID: usize = 154;
    pub const SETSID: usize = 157;
    pub const SET_TID_ADDRESS: usize = 96;
    pub const FUTEX: usize = 98;
    pub const CLOCK_GETTIME: usize = 113;
    pub const CLOCK_GETRES: usize = 114;
    pub const CLOCK_NANOSLEEP: usize = 115;
    pub const EPOLL_CREATE1: usize = 20;
    pub const EPOLL_CTL: usize = 21;
    pub const EPOLL_PWAIT: usize = 22;
    pub const EVENTFD2: usize = 19;
    pub const SIGNALFD4: usize = 74;
    pub const TIMERFD_CREATE: usize = 85;
    pub const TIMERFD_SETTIME: usize = 86;
    pub const TIMERFD_GETTIME: usize = 87;
    pub const GETRANDOM: usize = 278;
}

pub const ERRNO_MAX: Raw = -4095;

#[inline]
#[cfg(target_arch = "x86_64")]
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
#[cfg(target_arch = "x86_64")]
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
#[cfg(target_arch = "x86_64")]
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
#[cfg(target_arch = "x86_64")]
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
#[cfg(target_arch = "x86_64")]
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
#[cfg(target_arch = "x86_64")]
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
#[cfg(target_arch = "aarch64")]
#[inline]
pub unsafe fn syscall0(n: usize) -> Raw {
    let ret: Raw;
    unsafe {
        asm!(
            "svc #0",
            inlateout("x0") 0usize => ret,
            in("x8") n,
            out("x1") _,
            out("x2") _,
            out("x3") _,
            out("x4") _,
            out("x5") _,
            out("x6") _,
            out("x7") _,
            options(nostack)
        );
    }
    ret
}

#[cfg(target_arch = "aarch64")]
#[inline]
pub unsafe fn syscall1(n: usize, a1: usize) -> Raw {
    let ret: Raw;
    unsafe {
        asm!(
            "svc #0",
            inlateout("x0") a1 => ret,
            in("x8") n,
            out("x1") _,
            out("x2") _,
            out("x3") _,
            out("x4") _,
            out("x5") _,
            out("x6") _,
            out("x7") _,
            options(nostack)
        );
    }
    ret
}

#[cfg(target_arch = "aarch64")]
#[inline]
pub unsafe fn syscall2(n: usize, a1: usize, a2: usize) -> Raw {
    let ret: Raw;
    unsafe {
        asm!(
            "svc #0",
            inlateout("x0") a1 => ret,
            inlateout("x1") a2 => _,
            in("x8") n,
            out("x2") _,
            out("x3") _,
            out("x4") _,
            out("x5") _,
            out("x6") _,
            out("x7") _,
            options(nostack)
        );
    }
    ret
}

#[cfg(target_arch = "aarch64")]
#[inline]
pub unsafe fn syscall3(n: usize, a1: usize, a2: usize, a3: usize) -> Raw {
    let ret: Raw;
    unsafe {
        asm!(
            "svc #0",
            inlateout("x0") a1 => ret,
            inlateout("x1") a2 => _,
            inlateout("x2") a3 => _,
            in("x8") n,
            out("x3") _,
            out("x4") _,
            out("x5") _,
            out("x6") _,
            out("x7") _,
            options(nostack)
        );
    }
    ret
}

#[cfg(target_arch = "aarch64")]
#[inline]
pub unsafe fn syscall4(n: usize, a1: usize, a2: usize, a3: usize, a4: usize) -> Raw {
    let ret: Raw;
    unsafe {
        asm!(
            "svc #0",
            inlateout("x0") a1 => ret,
            inlateout("x1") a2 => _,
            inlateout("x2") a3 => _,
            inlateout("x3") a4 => _,
            in("x8") n,
            out("x4") _,
            out("x5") _,
            out("x6") _,
            out("x7") _,
            options(nostack)
        );
    }
    ret
}

#[cfg(target_arch = "aarch64")]
#[inline]
pub unsafe fn syscall5(n: usize, a1: usize, a2: usize, a3: usize, a4: usize, a5: usize) -> Raw {
    let ret: Raw;
    unsafe {
        asm!(
            "svc #0",
            inlateout("x0") a1 => ret,
            inlateout("x1") a2 => _,
            inlateout("x2") a3 => _,
            inlateout("x3") a4 => _,
            inlateout("x4") a5 => _,
            in("x8") n,
            out("x5") _,
            out("x6") _,
            out("x7") _,
            options(nostack)
        );
    }
    ret
}

#[cfg(target_arch = "aarch64")]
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
            "svc #0",
            inlateout("x0") a1 => ret,
            inlateout("x1") a2 => _,
            inlateout("x2") a3 => _,
            inlateout("x3") a4 => _,
            inlateout("x4") a5 => _,
            inlateout("x5") a6 => _,
            in("x8") n,
            out("x6") _,
            out("x7") _,
            options(nostack)
        );
    }
    ret
}

#[cfg(target_arch = "x86_64")]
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
