use core::sync::atomic::{AtomicBool, Ordering};
use kurogane::env::Args;
use kurogane::errno::{EEXIST, EINTR, EINVAL, Errno};
use kurogane::fs::{self, AT_FDCWD};
use kurogane::io::{self, Fd};
use kurogane::mem;
use kurogane::net::{self, SockaddrIn, SockaddrUn};
use kurogane::process;
use kurogane::rand;
use kurogane::signal::{self, SigAction, SigSet};
use kurogane::time::{self, Timespec};
use kurogane::uname;
use std::time::Instant;

fn join(dir: &[u8; 48], suffix: &[u8]) -> [u8; 48] {
    let mut p = *dir;
    let mut i = 0;
    while p[i] != 0 {
        i += 1;
    }
    let mut j = 0;
    while suffix[j] != 0 {
        p[i + j] = suffix[j];
        j += 1;
    }
    p[i + j] = 0;
    p
}

static TMP_SEQ: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

fn tmpdir() -> [u8; 48] {
    let pid = process::getpid();
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut name = [0u8; 48];
    name[..8].copy_from_slice(b"/tmp/kg-");
    let mut i = 8;
    let mut v = pid;
    if v == 0 {
        name[i] = b'0';
        i += 1;
    }
    while v > 0 {
        name[i] = b'0' + (v % 10) as u8;
        v /= 10;
        i += 1;
    }
    name[i] = b'-';
    i += 1;
    let mut v = seq;
    if v == 0 {
        name[i] = b'0';
        i += 1;
    }
    while v > 0 {
        name[i] = b'0' + (v % 10) as u8;
        v /= 10;
        i += 1;
    }
    name[i] = 0;
    let _ = fs::mkdir(&name, 0o755);
    name
}

#[test]
fn errno_names_and_display() {
    assert_eq!(Errno(2).name(), "ENOENT");
    assert_eq!(Errno(4).name(), "EINTR");
    assert_eq!(Errno(133).name(), "EHWPOISON");
    assert_eq!(Errno(999).name(), "EUNKNOWN");
    assert_eq!(format!("{}", EINTR), "EINTR");
    assert!(EINTR.is_retryable());
    assert!(!EINVAL.is_retryable());
}

#[test]
fn io_open_write_read_lseek() {
    let dir = tmpdir();
    let path = join(&dir, b"/file\0");
    let fd = io::open(&path, io::O_WRONLY | io::O_CREAT | io::O_TRUNC, 0o644).unwrap();
    let n = io::write_all(fd, b"hello kurogane").unwrap();
    assert_eq!(n, 14);
    let fl = io::fcntl(fd, io::F_GETFL).unwrap();
    assert_eq!(fl & 0o3, io::O_WRONLY);
    io::close(fd).unwrap();

    let fd = io::open(&path, io::O_RDONLY, 0).unwrap();
    let mut buf = [0u8; 16];
    let n = io::read_exact(fd, &mut buf).unwrap();
    assert_eq!(n, 14);
    assert_eq!(&buf[..5], b"hello");
    let pos = io::lseek(fd, 6, io::SEEK_SET).unwrap();
    assert_eq!(pos, 6);
    let mut rest = [0u8; 8];
    let n = io::read(fd, &mut rest).unwrap();
    assert_eq!(n, 8);
    assert_eq!(&rest, b"kurogane");
    let pos = io::lseek(fd, 0, io::SEEK_END).unwrap();
    assert_eq!(pos, 14);
    io::close(fd).unwrap();

    let fd2 = io::open(&path, io::O_WRONLY | io::O_CREAT | io::O_EXCL, 0o644);
    assert_eq!(fd2.unwrap_err(), EEXIST);
    fs::unlink(&path).unwrap();
    fs::rmdir(&dir).unwrap();
}

#[test]
fn io_pipe_dup_readv_writev() {
    let (r, w) = io::pipe().unwrap();
    let n = io::writev(w, &[&b"foo"[..], &b"bar"[..]]).unwrap();
    assert_eq!(n, 6);
    let mut a = [0u8; 3];
    let mut b = [0u8; 3];
    let n = io::readv(r, &mut [&mut a, &mut b]).unwrap();
    assert_eq!(n, 6);
    assert_eq!(&a, b"foo");
    assert_eq!(&b, b"bar");

    let d = io::dup(w).unwrap();
    io::write_all(d, b"xy").unwrap();
    let mut c = [0u8; 2];
    io::read_exact(r, &mut c).unwrap();
    assert_eq!(&c, b"xy");
    io::close(d).unwrap();
    io::close(r).unwrap();
    io::close(w).unwrap();
}

#[test]
fn io_pipe2_cloexec_fcntl() {
    let (r, w) = io::pipe2(io::O_CLOEXEC).unwrap();
    let fl = io::fcntl(r, io::F_GETFL).unwrap();
    assert_eq!(fl & io::O_NONBLOCK, 0);
    io::fcntl_arg(r, io::F_SETFL, fl | io::O_NONBLOCK).unwrap();
    let fl = io::fcntl(r, io::F_GETFL).unwrap();
    assert_eq!(fl & io::O_NONBLOCK, io::O_NONBLOCK);
    io::fcntl_arg(r, io::F_SETFL, fl & !io::O_NONBLOCK).unwrap();
    let fl = io::fcntl(r, io::F_GETFL).unwrap();
    assert_eq!(fl & io::O_NONBLOCK, 0);
    io::write_all(w, b"q").unwrap();
    let mut b = [0u8; 1];
    assert_eq!(io::read(r, &mut b).unwrap(), 1);
    io::close(r).unwrap();
    io::close(w).unwrap();
}

#[test]
fn io_pread_pwrite() {
    let dir = tmpdir();
    let path = join(&dir, b"/pw\0");
    let fd = io::open(&path, io::O_RDWR | io::O_CREAT, 0o644).unwrap();
    io::pwrite(fd, b"abcdef", 0).unwrap();
    io::pwrite(fd, b"XY", 2).unwrap();
    let mut buf = [0u8; 6];
    let n = io::pread(fd, &mut buf, 0).unwrap();
    assert_eq!(n, 6);
    assert_eq!(&buf, b"abXYef");
    io::close(fd).unwrap();
    fs::unlink(&path).unwrap();
    fs::rmdir(&dir).unwrap();
}

#[test]
fn fs_at_family() {
    let dir = tmpdir();
    let mut i = 0;
    while dir[i] != 0 {
        i += 1;
    }
    let dfd = io::open(&dir, io::O_RDONLY | io::O_DIRECTORY, 0).unwrap();
    fs::openat(dfd, b"a\0", io::O_WRONLY | io::O_CREAT, 0o644).unwrap();
    fs::mkdirat(dfd, b"sub\0", 0o755).unwrap();
    fs::renameat(dfd, b"a\0", dfd, b"b\0").unwrap();
    assert!(fs::faccessat(dfd, b"b\0", 4, 0).is_ok());
    fs::symlinkat(b"b\0", dfd, b"l\0").unwrap();
    let mut buf = [0u8; 32];
    let n = fs::readlinkat(dfd, b"l\0", &mut buf).unwrap();
    assert_eq!(&buf[..n], b"b");
    let st = fs::openat(dfd, b"l\0", io::O_RDONLY | io::O_NOFOLLOW, 0);
    assert_eq!(st.unwrap_err(), kurogane::errno::ELOOP);
    fs::unlinkat(dfd, b"l\0", 0).unwrap();
    fs::unlinkat(dfd, b"b\0", 0).unwrap();
    fs::unlinkat(dfd, b"sub\0", fs::AT_REMOVEDIR).unwrap();
    io::close(dfd).unwrap();
    let dfd = io::open(&dir, io::O_RDONLY | io::O_DIRECTORY, 0).unwrap();
    let mut dents = [0u8; 1024];
    let n = io::getdents64(dfd, &mut dents).unwrap();
    assert_eq!(io::Dirents::new(&dents[..n]).count(), 2);
    io::close(dfd).unwrap();
    fs::unlinkat(Fd(AT_FDCWD), &dir, fs::AT_REMOVEDIR).unwrap();
}

#[test]
fn fs_stat_helpers() {
    let dir = tmpdir();
    let path = join(&dir, b"/st\0");
    io::open(&path, io::O_WRONLY | io::O_CREAT, 0o600).unwrap();
    let st = kurogane::stat::stat(&path).unwrap();
    assert!(st.is_reg());
    assert_eq!(st.mode_bits(), 0o600);
    assert_eq!(st.size, 0);
    let stl = kurogane::stat::lstat(&dir).unwrap();
    assert!(stl.is_dir());
    fs::unlink(&path).unwrap();
    fs::rmdir(&dir).unwrap();
}

#[test]
fn time_clocks_and_sleep() {
    let t0 = time::clock_gettime(time::CLOCK_MONOTONIC).unwrap();
    let start = Instant::now();
    time::sleep(&Timespec::from_millis(35)).unwrap();
    let elapsed = start.elapsed();
    assert!(elapsed.as_millis() >= 30, "slept too little: {:?}", elapsed);
    let t1 = time::clock_gettime(time::CLOCK_MONOTONIC).unwrap();
    assert!(t1.as_nanos() > t0.as_nanos());
    let rt = time::clock_gettime(time::CLOCK_REALTIME).unwrap();
    assert!(rt.sec > 1_600_000_000);
    let tv = time::gettimeofday().unwrap();
    assert!(tv.sec > 1_600_000_000);
    assert_eq!(rt.sec / 1000, tv.sec / 1000);
    let cpu = time::clock_gettime(time::CLOCK_PROCESS_CPUTIME_ID).unwrap();
    let _ = cpu;
}

#[test]
fn mem_anon_mmap_roundtrip() {
    let len = 3 * 4096;
    let p = mem::anon_mmap(len, mem::PROT_READ | mem::PROT_WRITE).unwrap();
    assert!(!p.is_null());
    unsafe {
        for i in 0..len {
            p.add(i).write_volatile((i % 251) as u8);
        }
        assert_eq!(p.add(4096).read_volatile(), (4096 % 251) as u8);
    }
    mem::madvise(p, len, mem::MADV_WILLNEED).unwrap();
    mem::munmap(p, len).unwrap();
}

#[test]
fn mem_mprotect_brk() {
    let len = 4096;
    let p = mem::anon_mmap(len, mem::PROT_READ | mem::PROT_WRITE).unwrap();
    mem::mprotect(p, len, mem::PROT_READ).unwrap();
    mem::mprotect(p, len, mem::PROT_READ | mem::PROT_WRITE).unwrap();
    unsafe { p.write_volatile(42) };
    assert_eq!(unsafe { p.read_volatile() }, 42);
    mem::munmap(p, len).unwrap();
    let cur = mem::brk(0).unwrap() as usize;
    let next = mem::brk(cur + 4096).unwrap() as usize;
    assert!(next >= cur + 4096);
    mem::brk(cur).unwrap();
}

#[test]
fn rand_getrandom() {
    let mut a = [0u8; 32];
    let mut b = [0u8; 32];
    rand::fill(&mut a).unwrap();
    rand::fill(&mut b).unwrap();
    assert_ne!(a, b);
    let n = rand::getrandom(&mut a[..4], rand::GRND_NONBLOCK).unwrap();
    assert_eq!(n, 4);
    assert_ne!(&a[..4], &[0, 0, 0, 0]);
}

#[test]
fn uname_fields() {
    let u = uname::uname().unwrap();
    assert_eq!(u.sysname(), b"Linux");
    assert!(u.machine() == b"x86_64" || u.machine() == b"amd64");
    assert!(!u.release().is_empty());
}

#[test]
fn process_ids() {
    assert_eq!(process::getpid(), std::process::id());
    let uid = process::getuid();
    let euid = process::geteuid();
    let _ = (uid, euid);
    assert!(process::getgid() == process::getegid());
}

#[test]
fn process_fork_exec_wait() {
    unsafe {
        let pid = process::fork().unwrap();
        if pid == 0 {
            process::exit(42);
        }
        let (wpid, status) = process::wait4(pid as i32, 0).unwrap();
        assert_eq!(wpid as u32, pid);
        assert!(process::wifexited(status));
        assert!(!process::wifsignaled(status));
        assert_eq!(process::wexitstatus(status), 42);

        let pid = process::fork().unwrap();
        if pid == 0 {
            let prog = b"/bin/true\0";
            let argv: [*const u8; 2] = [prog.as_ptr(), core::ptr::null()];
            let envp: [*const u8; 1] = [core::ptr::null()];
            let r = process::execve(prog, &argv, &envp);
            process::exit(if r.is_err() { 99 } else { 0 });
        }
        let (_, status) = process::wait4(pid as i32, 0).unwrap();
        assert!(process::wifexited(status));
        assert_eq!(process::wexitstatus(status), 0);
    }
}

#[test]
fn process_fork_signaled() {
    unsafe {
        let pid = process::fork().unwrap();
        if pid == 0 {
            signal::sigaction(signal::SIGTERM, &SigAction::dfl(), None).ok();
            process::kill(process::getpid() as i32, signal::SIGTERM).ok();
            loop {
                time::sleep(&Timespec::from_millis(1000)).ok();
            }
        }
        let (_, status) = process::wait4(pid as i32, 0).unwrap();
        assert!(process::wifsignaled(status));
        assert_eq!(process::wtermsig(status), signal::SIGTERM);
    }
}

static USR1_SEEN: AtomicBool = AtomicBool::new(false);

extern "C" fn on_usr1(_: i32) {
    USR1_SEEN.store(true, Ordering::SeqCst);
}

#[test]
fn signal_action_and_mask() {
    unsafe {
        let act = SigAction::new(on_usr1, signal::SA_RESTART);
        signal::sigaction(signal::SIGUSR1, &act, None).unwrap();
        let mut set = SigSet::empty();
        set.add(signal::SIGUSR1);
        set.add(signal::SIGUSR2);
        assert!(set.contains(signal::SIGUSR1));
        assert!(!set.contains(signal::SIGINT));
        assert_eq!(set.bits(), (1 << 9) | (1 << 11));
        let mut old = SigSet::empty();
        signal::sigprocmask_set(signal::SIG_BLOCK, Some(&set), Some(&mut old)).unwrap();
        assert!(!old.contains(signal::SIGUSR1));
        signal::kill(process::getpid() as i32, signal::SIGUSR1).unwrap();
        assert!(!USR1_SEEN.load(Ordering::SeqCst));
        let mut un = SigSet::empty();
        un.add(signal::SIGUSR1);
        signal::sigprocmask_set(signal::SIG_UNBLOCK, Some(&un), None).unwrap();
        for _ in 0..200 {
            if USR1_SEEN.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(USR1_SEEN.load(Ordering::SeqCst));
    }
}

#[test]
fn net_unix_socketpair() {
    let mut fds = [0i32; 2];
    net::socketpair(net::AF_UNIX as u32, net::SOCK_STREAM, 0, &mut fds).unwrap();
    let a = Fd(fds[0]);
    let b = Fd(fds[1]);
    assert_eq!(net::so_type(a).unwrap(), net::SOCK_STREAM as i32);
    io::write_all(a, b"ping").unwrap();
    let mut buf = [0u8; 4];
    io::read_exact(b, &mut buf).unwrap();
    assert_eq!(&buf, b"ping");
    io::close(a).unwrap();
    io::close(b).unwrap();
}

#[test]
fn net_tcp_loopback_typed() {
    let s = net::socket(net::AF_INET as u32, net::SOCK_STREAM, 0).unwrap();
    net::so_reuseaddr(s, true).unwrap();
    let any = SockaddrIn::new(0, 0);
    net::bind_in(s, &any).unwrap();
    let bound = net::getsockname_in(s).unwrap();
    assert_ne!(bound.port, 0);
    net::listen(s, 8).unwrap();

    let c = net::socket(net::AF_INET as u32, net::SOCK_STREAM, 0).unwrap();
    let loopback = SockaddrIn::new(bound.port, net::loopback4().to_be());
    net::connect_in(c, &loopback).unwrap();
    assert_eq!(net::so_error(c).unwrap(), 0);

    let (conn, peer) = net::accept_in(s).unwrap();
    let paddr = net::getpeername_in(conn).unwrap();
    assert_eq!(paddr.addr, net::loopback4().to_be());
    let _ = peer;

    io::write_all(c, b"client->server").unwrap();
    let mut buf = [0u8; 14];
    io::read_exact(conn, &mut buf).unwrap();
    assert_eq!(&buf, b"client->server");
    io::write_all(conn, b"ack").unwrap();
    let mut rb = [0u8; 3];
    io::read_exact(c, &mut rb).unwrap();
    assert_eq!(&rb, b"ack");

    net::shutdown(c, net::SHUT_RDWR).unwrap();
    io::close(c).unwrap();
    io::close(conn).unwrap();
    io::close(s).unwrap();
}

#[test]
fn net_udp_roundtrip() {
    let s = net::socket(net::AF_INET as u32, net::SOCK_DGRAM, 0).unwrap();
    let any = SockaddrIn::new(0, 0);
    net::bind_in(s, &any).unwrap();
    let bound = net::getsockname_in(s).unwrap();
    let d = net::socket(net::AF_INET as u32, net::SOCK_DGRAM, 0).unwrap();
    let dst = SockaddrIn::new(bound.port, net::loopback4().to_be());
    let n = net::sendto_in(d, b"dgram", 0, &dst).unwrap();
    assert_eq!(n, 5);
    let mut buf = [0u8; 8];
    let (n, from) = net::recvfrom_in(s, &mut buf, 0).unwrap();
    assert_eq!(n, 5);
    assert_eq!(&buf[..n], b"dgram");
    assert_eq!(from.addr, net::loopback4().to_be());
    io::close(s).unwrap();
    io::close(d).unwrap();
}

#[test]
fn net_poll_timeout_and_parse() {
    let tmp = io::open(b"/dev/null\0", io::O_RDONLY, 0).unwrap();
    io::close(tmp).unwrap();
    let mut pfd = [net::PollFd {
        fd: tmp.0,
        events: net::POLLIN,
        revents: 0,
    }];
    let n = net::poll(&mut pfd, 10).unwrap();
    assert_eq!(n, 1);
    assert_eq!(pfd[0].revents & net::POLLNVAL, net::POLLNVAL);
    let mut pfd = [net::PollFd {
        fd: -1,
        events: net::POLLIN,
        revents: 0,
    }];
    let n = net::poll(&mut pfd, 10).unwrap();
    assert_eq!(n, 0);
    assert_eq!(pfd[0].revents, 0);
    assert_eq!(net::inet_pton4(b"1.2.3.4"), Some(net::ipv4(1, 2, 3, 4)));
    assert_eq!(net::inet_pton4(b"255.255.255.255"), Some(0xffffffff));
    assert_eq!(net::inet_pton4(b"256.1.1.1"), None);
    assert_eq!(net::inet_pton4(b"1.2.3"), None);
    let mut buf = [0u8; 16];
    let n = net::inet_ntop4(net::ipv4(192, 168, 1, 100), &mut buf).unwrap();
    assert_eq!(&buf[..n], b"192.168.1.100");
    assert_eq!(net::htons(0x1234), 0x3412);
}

#[test]
fn net_unix_bind_connect() {
    let dir = tmpdir();
    let sockpath = join(&dir, b".sk\0");
    let s = net::socket(net::AF_UNIX as u32, net::SOCK_STREAM, 0).unwrap();
    let un = SockaddrUn::new(&sockpath[..sockpath.iter().position(|&c| c == 0).unwrap()]);
    net::bind_un(s, &un).unwrap();
    net::listen(s, 4).unwrap();
    let c = net::socket(net::AF_UNIX as u32, net::SOCK_STREAM, 0).unwrap();
    net::connect_un(c, &un).unwrap();
    let (conn, _) = net::accept_in(s).unwrap();
    io::write_all(c, b"unix").unwrap();
    let mut buf = [0u8; 4];
    io::read_exact(conn, &mut buf).unwrap();
    assert_eq!(&buf, b"unix");
    io::close(c).unwrap();
    io::close(conn).unwrap();
    io::close(s).unwrap();
    fs::unlink(&sockpath).unwrap();
    fs::rmdir(&dir).unwrap();
}

#[test]
fn dns_parse_and_nameservers() {
    let mut nss = [0u32; 4];
    let n = kurogane::dns::nameserver4(&mut nss);
    let _ = n;
    assert_eq!(kurogane::dns::NEG_TTL_DEFAULT, 60);
    assert_eq!(kurogane::dns::TYPE_A, 1);
}

#[test]
fn env_args_parse() {
    let mut sp = [0usize; 8];
    let a0 = b"prog\0";
    let a1 = b"--flag\0";
    let e0 = b"K=V\0";
    sp[0] = 2;
    sp[1] = a0.as_ptr() as usize;
    sp[2] = a1.as_ptr() as usize;
    sp[3] = 0;
    sp[4] = e0.as_ptr() as usize;
    sp[5] = 0;
    let args = unsafe { Args::from_sp(sp.as_ptr() as usize) };
    assert_eq!(args.argc(), 2);
    let collected: Vec<&[u8]> = args.args().collect();
    assert_eq!(collected.len(), 2);
    assert_eq!(collected[0], b"prog");
    assert_eq!(collected[1], b"--flag");
    let envs: Vec<&[u8]> = args.envs().collect();
    assert_eq!(envs, vec![&b"K=V"[..]]);
    unsafe {
        assert_eq!(args.getenv(b"K"), Some(&b"V"[..]));
        assert_eq!(args.getenv(b"NOPE"), None);
        assert_eq!(args.arg(0), Some(&b"prog"[..]));
        assert_eq!(args.arg(9), None);
    }
}

#[test]
fn termios_isatty_stdout_pipe() {
    let (r, w) = io::pipe().unwrap();
    assert!(!kurogane::termios::isatty(r));
    io::close(r).unwrap();
    io::close(w).unwrap();
}

#[test]
fn fs_statfs_root() {
    let sf = fs::statfs(b"/\0").unwrap();
    assert!(sf.f_bsize > 0);
    assert!(sf.f_blocks > 0);
}
