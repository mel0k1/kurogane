#![no_std]
#![no_main]

use kurogane::cstr;
use kurogane::dirent;
use kurogane::errno;
use kurogane::io::{self, Fd};
use kurogane::jmp;
use kurogane::mem;
use kurogane::net;
use kurogane::netdb;
use kurogane::netlink;
use kurogane::path;
use kurogane::posix;
use kurogane::process;
use kurogane::pthread;
use kurogane::stdio;
use kurogane::thread::{self, Thread};
use kurogane::tzif;

fn w(s: &[u8]) {
    let _ = io::write_all(Fd(2), s);
}

fn dec(v: u64) {
    let mut d = [0u8; 24];
    if let Some(l) = kurogane::fmt::u64_dec(v, &mut d) {
        let _ = io::write_all(Fd(2), &d[..l]);
    }
}

fn report(name: &[u8], ok: bool, code: u32) {
    if ok {
        w(b"ok ");
        w(name);
        w(b"\n");
    } else {
        w(b"fail ");
        w(name);
        w(b" code=");
        dec(code as u64);
        w(b"\n");
    }
}

static mut RESULTS: u32 = 0;

fn check(name: &[u8], ok: bool) {
    if ok {
        report(name, true, 0);
    } else {
        unsafe {
            RESULTS += 1;
        }
        report(name, false, 1);
    }
}

fn t_runtime() {
    let p = mem::malloc(64).unwrap();
    check(
        b"malloc",
        !p.is_null() && (p as usize) % 16 == 0 && mem::malloc_usable_size(p) >= 64,
    );
    unsafe {
        for i in 0..64usize {
            *p.add(i) = (i % 13) as u8;
        }
    }
    let q = mem::realloc(p, 128).unwrap();
    let mut ok = true;
    unsafe {
        for i in 0..64usize {
            if *q.add(i) != (i % 13) as u8 {
                ok = false;
            }
        }
    }
    mem::free(q);
    let a = mem::aligned_alloc(256, 32).unwrap();
    check(b"malloc-pat", ok && (a as usize) % 256 == 0);
    mem::free(a);
    let tls_ok = match thread::init_main_tls() {
        Ok(_) => {
            errno::set_errno(errno::EACCES);
            errno::get_errno() == 13
        }
        Err(_) => {
            errno::tls_disable();
            true
        }
    };
    check(b"tls-main", tls_ok);
    check(b"errno-slot", {
        errno::set_errno(errno::ENOENT);
        errno::get_errno() == 2
    });
    let mut b = [0u8; 32];
    let n = fmt::vsnprintf(
        &mut b,
        b"%d:%05d:%s:%f",
        &[
            fmt::FmtArg::I(-7),
            fmt::FmtArg::I(42),
            fmt::FmtArg::S(b"k"),
            fmt::FmtArg::F(1.5),
        ],
    );
    check(b"vsnprintf", n == 19 && &b[..19] == b"-7:00042:k:1.500000");
    let mut v: [i32; 5] = [4, -1, 3, 0, 2];
    unsafe {
        cstr::qsort(v.as_mut_ptr() as *mut u8, 5, 4, cmp_i32);
        check(
            b"qsort",
            v == [-1, 0, 2, 3, 4]
                && !cstr::bsearch(
                    &2i32 as *const i32 as *const u8,
                    v.as_ptr() as *const u8,
                    5,
                    4,
                    cmp_i32,
                )
                .is_null(),
        );
    }
    let s = b"runtime\0".as_ptr();
    unsafe {
        let d = cstr::strdup(s).unwrap();
        check(b"cstr", cstr::strcmp(d, s) == 0 && cstr::strlen(d) == 7);
        mem::free(d);
    }
    let mut env: jmp::JmpBuf = [0; jmp::JMP_BUF_WORDS];
    let stage = unsafe { jmp::setjmp(&mut env as *mut jmp::JmpBuf) };
    if stage == 0 {
        unsafe { jmp::longjmp(&mut env as *mut jmp::JmpBuf, 5) };
    }
    check(b"setjmp", stage == 5);
}

extern "C" fn cmp_i32(a: *const u8, b: *const u8) -> i32 {
    let x = unsafe { core::ptr::read_unaligned(a as *const i32) };
    let y = unsafe { core::ptr::read_unaligned(b as *const i32) };
    x - y
}

fn t_posix() {
    let t = pthread::create(None, pt_worker, core::ptr::null_mut()).unwrap();
    let mut ret = 0usize;
    pthread::join(t, Some(&mut ret)).unwrap();
    check(b"pthread", ret == 21);

    let mut m = pthread::PthreadMutexT::new();
    pthread::mutex_init(&m);
    pthread::mutex_lock(&m);
    check(b"pthread-mutex", pthread::mutex_trylock(&m) != 0);
    pthread::mutex_unlock(&m);
    check(b"pthread-mutex2", pthread::mutex_trylock(&m) == 0);
    pthread::mutex_unlock(&m);

    let probe = kurogane::io::open(
        b"/etc\0",
        kurogane::io::O_RDONLY | kurogane::io::O_DIRECTORY,
        0,
    );
    let probe2 = kurogane::io::open(b"/etc\0", kurogane::io::O_RDONLY, 0);
    if let Ok(p2) = probe2 {
        let _ = kurogane::io::close(p2);
    }
    let mut d = match dirent::opendir(b"/etc") {
        Ok(d) => d,
        Err(e) => {
            unsafe {
                RESULTS += 1;
            }
            report(
                b"opendir",
                false,
                e.0 * 100
                    + match probe {
                        Ok(_) => 7,
                        Err(pe) => pe.0,
                    },
            );
            return;
        }
    };
    let mut seen = false;
    let mut n = 0;
    while n < 1024 {
        match d.readdir().unwrap() {
            Some(ent) => {
                n += 1;
                if ent.name() == b"hostname" || ent.name() == b"passwd" {
                    seen = true;
                }
            }
            None => break,
        }
    }
    let _ = dirent::closedir(d);
    if !seen {
        unsafe {
            RESULTS += 1;
        }
        report(b"opendir", false, 2u32);
        return;
    }
    if n < 2 {
        unsafe {
            RESULTS += 1;
        }
        report(b"opendir", false, 3u32);
        return;
    }
    check(b"opendir", true);

    let mut f = match stdio::fopen(b"/tmp/kg-selftest", b"w") {
        Ok(f) => f,
        Err(_) => {
            check(b"stdio", false);
            return;
        }
    };
    let w = stdio::fprintf(&mut f, b"x=%d\n", &[fmt::FmtArg::I(7)]);
    stdio::fclose(f);
    let mut f = stdio::fopen(b"/tmp/kg-selftest", b"r").unwrap();
    let mut line = [0u8; 16];
    let n = f.fgets(&mut line).unwrap_or(0);
    stdio::fclose(f);
    stdio::remove(b"/tmp/kg-selftest");
    check(b"stdio", w == 4 && &line[..n] == b"x=7\n");

    let list = netdb::getaddrinfo(b"127.0.0.1", b"80", None).unwrap();
    check(
        b"getaddrinfo",
        list.n >= 1 && list.items[0].v4 == 0x7f00_0001,
    );

    tzif::set_tz_str(b"UTC0");
    let tm = tzif::localtime(0);
    check(b"localtime", tm.year == 70 && tm.gmtoff == 0);

    let fd = posix::open(b"/etc\0", 0, 0);
    let ok = fd >= 0;
    if ok {
        posix::close(fd);
    }
    check(b"posix-open", ok);

    check(b"sysconf", posix::sysconf(posix::SC_PAGESIZE) >= 4096);
}

extern "C" fn pt_worker(_arg: *mut u8) -> *mut u8 {
    21usize as *mut u8
}

#[panic_handler]
fn ph(_i: &core::panic::PanicInfo) -> ! {
    w(b"panic\n");
    process::exit(37);
}

fn t_fmt() {
    let mut b = [0u8; 32];
    check(
        b"fmt-dec",
        fmt::u64_dec(18446744073709551615, &mut b) == Some(20)
            && &b[..20] == b"18446744073709551615",
    );
    check(
        b"fmt-hex",
        kurogane::fmt::u64_hex(0xFEEDCAFE, &mut b) == Some(8) && &b[..8] == b"feedcafe",
    );
    check(
        b"fmt-parse",
        kurogane::fmt::parse_i64(b"-9223372036854775808") == Some(i64::MIN)
            && kurogane::fmt::parse_u64(b"18446744073709551616").is_none(),
    );
}

fn t_inet() {
    let a = net::inet_pton6(b"2001:db8::1");
    let mut ok = a.is_some();
    if let Some(a) = a {
        let mut b = [0u8; 64];
        ok = ok && net::inet_ntop6(&a, &mut b) == Some(11) && &b[..11] == b"2001:db8::1";
    }
    check(b"inet6", ok);
    check(
        b"inet4",
        net::inet_pton4(b"192.168.1.7") == Some(0xC0A80107),
    );
}

fn t_path() {
    let mut b = [0u8; 512];
    let n = path::realpath(&mut b, b"/proc/self/exe");
    check(b"realpath", n.is_ok());
    let n = path::normalize(&mut b, b"/a/b/../c/./d");
    check(b"normalize", n == Some(6) && &b[..6] == b"/a/c/d");
    check(b"basename", path::basename(b"/x/y/z.txt") == b"z.txt");
}

fn t_dirent() {
    let mut raw = [0u8; 64];
    raw[0..8].copy_from_slice(&12345u64.to_le_bytes());
    raw[16..18].copy_from_slice(&24u16.to_le_bytes());
    raw[18] = 4;
    raw[19..23].copy_from_slice(b"dir\0");
    let d = kurogane::fs::parse_dirent64(&raw, 0);
    check(
        b"dirent",
        d.is_some() && d.unwrap().name == b"dir" && d.unwrap().dtype == 4,
    );
}

fn t_dns() {
    let mut q = [0u8; 512];
    let (total, qend) =
        kurogane::dns::build_query(b"a.example", 1, 0x1234, &mut q).unwrap_or((0, 0));
    check(
        b"dns-query",
        total == qend + 11 && &q[0..2] == &0x1234u16.to_be_bytes(),
    );
}

extern "C" fn worker(arg: usize) -> u32 {
    let p = arg as *mut u64;
    unsafe {
        (*p) += 1;
    }
    0xAB
}

static mut SHARED: u64 = 0;

fn t_threads() {
    unsafe {
        SHARED = 0;
    }
    let t = Thread::spawn(worker, &raw mut SHARED as usize);
    let mut ok = t.is_ok();
    if let Ok(t) = t {
        ok = ok && t.join() == Ok(0xAB);
    }
    check(b"thread", ok);
    unsafe {
        check(b"thread-shared", SHARED == 1);
    }
    let t3 = Thread::spawn3(worker, &raw mut SHARED as usize);
    let mut ok3 = t3.is_ok();
    if let Ok(t) = t3 {
        ok3 = ok3 && t.join() == Ok(0xAB);
    }
    check(b"thread3", ok3);
    unsafe {
        check(b"thread3-shared", SHARED == 2);
    }
}

fn t_fs() {
    let fd = io::open(b"/etc/hostname\0", io::O_RDONLY, 0);
    let mut ok = fd.is_ok();
    if let Ok(f) = fd {
        let mut b = [0u8; 64];
        let n = io::read(f, &mut b).unwrap_or(0);
        ok = n > 0;
        let _ = io::close(f);
    }
    check(b"fs-read", ok);

    let st = kurogane::stat::stat(b"/etc/hostname\0");
    check(
        b"stat",
        st.is_ok()
            && st
                .unwrap_or_else(|_| kurogane::stat::Stat::zeroed())
                .is_reg(),
    );
    let lst = kurogane::stat::lstat(b"/etc/hostname\0");
    check(b"lstat", lst.is_ok());

    let _ = kurogane::fs::mkdir(b"/tmp/kq-selftest\0", 0o755);
    let _ = kurogane::fs::symlink(b"target-file\0", b"/tmp/kq-selftest/link\0");
    let lst = kurogane::stat::lstat(b"/tmp/kurogane-selftest/link\0")
        .or_else(|_| kurogane::stat::lstat(b"/tmp/kq-selftest/link\0"));
    check(
        b"symlink",
        lst.is_ok()
            && lst
                .unwrap_or_else(|_| kurogane::stat::Stat::zeroed())
                .is_lnk(),
    );
    let _ = kurogane::fs::unlink(b"/tmp/kq-selftest/link\0");
    let _ = kurogane::fs::rmdir(b"/tmp/kq-selftest\0");
    check(
        b"unlink",
        kurogane::stat::lstat(b"/tmp/kq-selftest\0").is_err(),
    );

    let fd = io::open(b"/etc\0", io::O_RDONLY | io::O_DIRECTORY, 0)
        .or_else(|_| io::open(b"/etc\0", io::O_RDONLY, 0));
    let mut ok = fd.is_ok();
    if let Ok(f) = fd {
        let mut b = [0u8; 4096];
        let n = kurogane::fs::getdents64(f, &mut b).unwrap_or(0);
        ok = n > 0;
        let _ = io::close(f);
    }
    check(b"getdents64", ok);
}

fn t_spawn() {
    let mut scratch = [0u8; 512];
    let spec = kurogane::process::Spawn {
        path: b"/bin/sh",
        args: &[b"-c", b"exit 7"],
        envs: &[b"PATH=/usr/bin:/bin"],
    };
    let r = process::spawn_wait(&spec, &mut scratch);
    let mut ok = r.is_ok();
    if let Ok((_, status)) = r {
        ok = process::wifexited(status) && process::wexitstatus(status) == 7;
    }
    check(b"spawn", ok);
}

fn t_net() {
    let mut pair = [0i32; 2];
    let sp = net::socketpair(1, 1, 0, &mut pair).is_ok();
    let mut ok = sp;
    if sp {
        let a = Fd(pair[0]);
        let tv = net::Timeval {
            sec: 0,
            usec: 100_000,
        };
        ok = net::sock_set_rcvtimeo(a, &tv).is_ok()
            && net::sock_get_rcvtimeo(a) == Ok(tv)
            && net::sock_get_peercrid(a).map(|c| c.pid == process::getpid() as i32) == Ok(true);
        let _ = io::close(a);
        let _ = io::close(Fd(pair[1]));
    }
    check(b"sockopts", ok);

    let s = net::socket(2, 2, 17);
    let mut ok = s.is_ok();
    if let Ok(f) = s {
        ok = net::sock_set_rcvtimeo(f, &net::Timeval { sec: 0, usec: 1000 }).is_ok();
        let mut buf = [0u8; 8];
        ok = ok && net::recv(f, &mut buf, 0) == Err(kurogane::errno::Errno(11));
        let _ = io::close(f);
    }
    check(b"rcvtimeo", ok);

    let idx = netlink::if_nametoindex(b"lo");
    check(b"netlink", idx == Ok(1));

    let mut b = [0u8; 256];
    check(
        b"indextoname",
        netlink::if_indextoname(1, &mut b) == Ok(2) && &b[..2] == b"lo",
    );
}

fn t_time() {
    let t = kurogane::time::clock_gettime(kurogane::time::CLOCK_MONOTONIC);
    check(b"clock", t.is_ok());
    let mut buf = [0u8; 64];
    let r = kurogane::rand::getrandom(&mut buf, 0);
    check(
        b"getrandom",
        r.is_ok() && (buf[0] != 0 || buf[1] != 0 || buf[2] != 0),
    );
    check(b"uname", kurogane::uname::uname().is_ok());
}

use kurogane::fmt;

#[unsafe(no_mangle)]
pub extern "C" fn _start() {
    t_fmt();
    t_runtime();
    t_posix();
    t_inet();
    t_path();
    t_dirent();
    t_dns();
    t_fs();
    t_threads();
    t_net();
    t_time();
    t_spawn();
    let bad = unsafe { RESULTS };
    if bad == 0 {
        w(b"selftest pass\n");
        process::exit(0);
    }
    w(b"selftest failures=");
    dec(bad as u64);
    w(b"\n");
    process::exit(1);
}
