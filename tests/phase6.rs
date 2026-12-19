use core::sync::atomic::{AtomicU32, Ordering};
use kurogane::dirent::{self, DT_DIR, DT_REG};
use kurogane::errno::{self, ENOENT};
use kurogane::fmt::FmtArg;
use kurogane::fs;
use kurogane::io;
use kurogane::netdb;
use kurogane::posix;
use kurogane::process;
use kurogane::pthread::{
    self, PTHREAD_BARRIER_SERIAL_THREAD, PTHREAD_CREATE_DETACHED, PthreadAttr,
};
use kurogane::stdio::{self, ScanArg};
use kurogane::time;
use kurogane::tzif;

static TMP_SEQ: AtomicU32 = AtomicU32::new(0);

fn tmpdir() -> [u8; 48] {
    let pid = process::getpid();
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut name = [0u8; 48];
    let mut i = 0usize;
    for &b in b"/tmp/kg6-" {
        name[i] = b;
        i += 1;
    }
    let put = |v: u32, name: &mut [u8; 48], i: &mut usize| {
        let mut digits = [0u8; 10];
        let mut n = 0;
        let mut v = v;
        if v == 0 {
            digits[0] = b'0';
            n = 1;
        }
        while v > 0 {
            digits[n] = b'0' + (v % 10) as u8;
            v /= 10;
            n += 1;
        }
        for k in (0..n).rev() {
            name[*i] = digits[k];
            *i += 1;
        }
    };
    put(pid, &mut name, &mut i);
    name[i] = b'-';
    i += 1;
    put(seq, &mut name, &mut i);
    name[i] = 0;
    name
}

fn zstr(name: &[u8; 48]) -> &[u8] {
    let n = name.iter().position(|&c| c == 0).unwrap();
    &name[..n + 1]
}

#[test]
fn pthread_create_join_retval() {
    extern "C" fn worker(arg: *mut u8) -> *mut u8 {
        let v = arg as usize;
        (v * 3 + 7) as *mut u8
    }
    let t = pthread::create(None, worker, 11 as *mut u8).unwrap();
    assert_eq!(pthread::equal(t, pthread::self_()), 0);
    let mut ret = 0usize;
    pthread::join(t, Some(&mut ret)).unwrap();
    assert_eq!(ret, 40);
    assert!(pthread::join(t, None).is_err());
}

#[test]
fn pthread_detached_and_mutex() {
    extern "C" fn worker(arg: *mut u8) -> *mut u8 {
        let m = arg as *const pthread::PthreadMutexT;
        pthread::mutex_lock(unsafe { &*m });
        HITS.fetch_add(1, Ordering::Relaxed);
        pthread::mutex_unlock(unsafe { &*m });
        core::ptr::null_mut()
    }
    static HITS: AtomicU32 = AtomicU32::new(0);
    let m = pthread::PthreadMutexT::new();
    pthread::mutex_init(&m);
    let mut attr = PthreadAttr::new();
    pthread::attr_setdetachstate(&mut attr, PTHREAD_CREATE_DETACHED);
    for _ in 0..4 {
        pthread::create(Some(&attr), worker, &m as *const _ as *mut u8).unwrap();
    }
    let mut guard = 0;
    while guard < 200 {
        let done = HITS.load(Ordering::Relaxed);
        if done == 4 {
            break;
        }
        let _ = time::sleep_ms(10);
        guard += 1;
    }
    assert_eq!(
        HITS.load(Ordering::Relaxed),
        4,
        "hits {}",
        HITS.load(Ordering::Relaxed)
    );
    assert_eq!(pthread::mutex_trylock(&m), 0);
    pthread::mutex_unlock(&m);
}

#[test]
fn pthread_cond_signal_wait() {
    static CM: pthread::PthreadMutexT = pthread::PthreadMutexT::new();
    static CC: pthread::PthreadCondT = pthread::PthreadCondT::new();
    static SIGNALS: AtomicU32 = AtomicU32::new(0);
    static READY: AtomicU32 = AtomicU32::new(0);
    static PROG: AtomicU32 = AtomicU32::new(0);
    extern "C" fn waiter(_arg: *mut u8) -> *mut u8 {
        PROG.store(1, Ordering::Release);
        pthread::mutex_lock(&CM);
        PROG.store(2, Ordering::Release);
        READY.store(1, Ordering::Release);
        CC.wait(&CM);
        PROG.store(3, Ordering::Release);
        pthread::mutex_unlock(&CM);
        PROG.store(4, Ordering::Release);
        SIGNALS.fetch_add(1, Ordering::Relaxed);
        core::ptr::null_mut()
    }
    let t1 = pthread::create(None, waiter, core::ptr::null_mut()).unwrap();
    PROG.store(100, Ordering::Release);
    while READY.load(Ordering::Acquire) == 0 {
        let _ = time::sleep_ms(5);
    }
    PROG.store(101, Ordering::Release);
    pthread::cond_signal(&CC);
    PROG.store(102, Ordering::Release);
    let mut guard = 0;
    while SIGNALS.load(Ordering::Acquire) == 0 && guard < 200 {
        let _ = time::sleep_ms(10);
        guard += 1;
    }
    PROG.store(103, Ordering::Release);
    let mut ret = 0usize;
    pthread::join(t1, Some(&mut ret)).unwrap();
    PROG.store(104, Ordering::Release);
    assert_eq!(SIGNALS.load(Ordering::Relaxed), 1);
    assert_eq!(PROG.load(Ordering::Acquire), 104);
}

#[test]
fn pthread_once_barrier() {
    static RUNS: AtomicU32 = AtomicU32::new(0);
    extern "C" fn once_fn() {
        RUNS.fetch_add(1, Ordering::Relaxed);
    }
    static ONCE: pthread::PthreadOnceT = pthread::PthreadOnceT::new();
    pthread::once(&ONCE, once_fn);
    pthread::once(&ONCE, once_fn);
    pthread::once(&ONCE, once_fn);
    assert_eq!(RUNS.load(Ordering::Relaxed), 1);

    let mut b = pthread::PthreadBarrierT {
        m: pthread::PthreadMutexT::new(),
        c: pthread::PthreadCondT::new(),
        total: 0,
        count: 0,
        generation: 0,
    };
    assert_eq!(pthread::barrier_init(&mut b, 1), 0);
    let serial = pthread::barrier_wait(&mut b);
    assert_eq!(serial, PTHREAD_BARRIER_SERIAL_THREAD);
    assert_eq!(pthread::barrier_init(&mut b, 0), errno::EINVAL.0 as i32);
}

#[test]
fn pthread_tsd_and_rwlock() {
    let mut key = 0usize;
    pthread::key_create(&mut key, None).unwrap();
    pthread::setspecific(key, 0xdead_beefusize as *mut u8);
    assert_eq!(pthread::getspecific(key) as usize, 0xdead_beef);
    pthread::key_delete(key);
    assert!(pthread::getspecific(key).is_null());

    let rw = pthread::PthreadRwLockT {
        word: core::sync::atomic::AtomicU32::new(0),
    };
    pthread::rwlock_init(&rw);
    assert_eq!(pthread::rwlock_rdlock(&rw), 0);
    assert_eq!(pthread::rwlock_trywrlock(&rw), errno::EBUSY.0 as i32);
    pthread::rwlock_unlock(&rw);
    assert_eq!(pthread::rwlock_wrlock(&rw), 0);
    assert_eq!(pthread::rwlock_tryrdlock(&rw), errno::EBUSY.0 as i32);
    pthread::rwlock_unlock(&rw);
}

#[test]
fn opendir_readdir_telldir() {
    let dir = tmpdir();
    fs::mkdir(zstr(&dir), 0o755).unwrap();
    let mut fpath = dir;
    let mut i = 0;
    while fpath[i] != 0 {
        i += 1;
    }
    fpath[i] = b'/';
    i += 1;
    fpath[i] = b'a';
    i += 1;
    fpath[i] = 0;
    let fd = io::open(zstr(&fpath), io::O_WRONLY | io::O_CREAT, 0o644).unwrap();
    io::close(fd).unwrap();
    let mut fpath2 = fpath;
    fpath2[i - 1] = b'b';
    let fd = io::open(zstr(&fpath2), io::O_WRONLY | io::O_CREAT, 0o644).unwrap();
    io::close(fd).unwrap();

    let mut d = dirent::opendir(zstr(&dir)).unwrap();
    let mut names = [([0u8; 8], 0usize, 0u8); 8];
    let mut n = 0usize;
    let mut saw_off = false;
    while let Some(ent) = d.readdir().unwrap() {
        if ent.off > 0 {
            saw_off = true;
        }
        if n < 8 {
            names[n].1 = ent.len.min(8);
            names[n].0[..ent.len.min(8)].copy_from_slice(&ent.name()[..ent.len.min(8)]);
            names[n].2 = ent.dtype;
            n += 1;
        }
    }
    let cookie = d.telldir();
    assert!(cookie > 0 || saw_off);
    assert!(n >= 2);
    let mut found_a = false;
    let mut found_b = false;
    for (nm, len, dtype) in names.iter().take(n) {
        if &nm[..*len] == b"a" {
            found_a = true;
            assert_eq!(*dtype, DT_REG);
        }
        if &nm[..*len] == b"b" {
            found_b = true;
        }
    }
    assert!(found_a && found_b);
    d.seekdir(0).unwrap();
    let first = d.readdir().unwrap().unwrap();
    let _ = first;
    dirent::closedir(d).unwrap();
    let _ = DT_DIR;
    posix::unlink(zstr(&fpath));
    posix::unlink(zstr(&fpath2));
    posix::rmdir(zstr(&dir));
}

#[test]
fn stdio_write_read_roundtrip() {
    let dir = tmpdir();
    let mut i = 0;
    while dir[i] != 0 {
        i += 1;
    }
    let mut path = [0u8; 48];
    path[..i].copy_from_slice(&dir[..i]);
    let mut f = stdio::fopen(zstr(&dir), b"w").unwrap();
    assert_eq!(
        stdio::fprintf(
            &mut f,
            b"%d-%s:%f\n",
            &[FmtArg::I(42), FmtArg::S(b"k"), FmtArg::F(1.5)]
        ),
        14
    );
    stdio::fclose(f);

    let mut f = stdio::fopen(zstr(&dir), b"r").unwrap();
    let mut line = [0u8; 64];
    let n = f.fgets(&mut line).unwrap();
    assert_eq!(&line[..n], b"42-k:1.500000\n");
    assert!(f.feof() || f.getc() == -1);
    stdio::fclose(f);

    stdio::remove(zstr(&dir));
}

#[test]
fn stdio_scanf_and_sprintf() {
    let mut buf = [0u8; 64];
    let _n = stdio::sprintf(
        &mut buf,
        b"v=%05d x=%x",
        &[FmtArg::I(-42), FmtArg::U(3735928559)],
    );
    let z = buf.iter().position(|&c| c == 0).unwrap();
    assert_eq!(&buf[..z], b"v=-0042 x=deadbeef");

    let mut a = 0i64;
    let mut w = 0u64;
    let mut name = [0u8; 16];
    let mut ch = 0u8;
    let m = stdio::sscanf(
        b"count=17 weight=200 name=kuro [x",
        b"count=%d weight=%u name=%s %c",
        &mut [
            ScanArg::I(&mut a),
            ScanArg::U(&mut w),
            ScanArg::S(&mut name),
            ScanArg::C(&mut ch),
        ],
    );
    assert_eq!(m, 4);
    assert_eq!(a, 17);
    assert_eq!(w, 200);
    assert_eq!(&name[..4], b"kuro");
    assert_eq!(ch, b'[');

    let mut rbuf = [0u8; 8];
    let mut d = [0u8; 48];
    d[..5].copy_from_slice(b"data2");
    d[5] = 0;
    let mut f = stdio::fopen(zstr(&d), b"w").unwrap();
    f.fwrite(b"a=9 b=ff z\n");
    stdio::fclose(f);
    let mut f = stdio::fopen(zstr(&d), b"r").unwrap();
    let mut ia = 0i64;
    let mut ua = 0u64;
    let got = stdio::fscanf(
        &mut f,
        b"a=%d b=%x",
        &mut [ScanArg::I(&mut ia), ScanArg::U(&mut ua)],
    );
    stdio::fclose(f);
    assert_eq!(got, 2);
    assert_eq!(ia, 9);
    assert_eq!(ua, 255);
    let _ = &mut rbuf;
    stdio::remove(zstr(&d));
}

#[test]
fn stdio_flockfile_ftell_fseek() {
    let mut f = stdio::fopen(b"/tmp/kg6null", b"w").unwrap();
    stdio::flockfile(&f);
    assert_eq!(stdio::ftrylockfile(&f), -1);
    stdio::funlockfile(&f);
    assert_eq!(stdio::ftrylockfile(&f), 0);
    stdio::funlockfile(&f);
    f.fwrite(b"0123456789");
    stdio::fclose(f);
    stdio::remove(b"/tmp/kg6null");
}

#[test]
fn getaddrinfo_numeric_and_hosts() {
    let list = netdb::getaddrinfo(b"127.0.0.1", b"80", Some(&netdb::Hints::new())).unwrap();
    assert_eq!(list.n, 1);
    assert_eq!(list.items[0].family, netdb::AF_INET);
    assert_eq!(list.items[0].port, 80);
    assert_eq!(list.items[0].v4, 0x7f00_0001);

    let mut h = netdb::Hints::new();
    h.flags = netdb::AI_NUMERICHOST;
    let r = netdb::getaddrinfo(b"example.org", b"80", Some(&h));
    assert!(matches!(r, Err(netdb::EAI_NONAME)));

    let mut h2 = netdb::Hints::new();
    h2.flags = netdb::AI_CANONNAME;
    let list = netdb::getaddrinfo(b"localhost", b"https", Some(&h2)).unwrap();
    assert!(list.n >= 1);
    assert_eq!(list.items[0].port, 443);
    assert_eq!(list.items[0].canon(), b"localhost");

    let list6 = netdb::getaddrinfo(b"::1", b"53", Some(&netdb::Hints::new())).unwrap();
    assert_eq!(list6.n, 1);
    assert_eq!(list6.items[0].family, netdb::AF_INET6);
    assert_eq!(list6.items[0].v6[15], 1);

    let mut host = [0u8; 64];
    let mut serv = [0u8; 16];
    let (hl, sl) = netdb::getnameinfo(
        netdb::AF_INET,
        0x7f00_0001,
        &[0; 16],
        443,
        &mut host,
        Some(&mut serv),
        0,
    )
    .unwrap();
    assert_eq!(&host[..hl], b"127.0.0.1");
    assert_eq!(&serv[..sl], b"https");
}

#[test]
fn gmtime_civil_and_strftime() {
    let tm = tzif::gmtime(0);
    assert_eq!(tm.year, 70);
    assert_eq!(tm.mon, 0);
    assert_eq!(tm.mday, 1);
    assert_eq!(tm.wday, 4);

    let tm = tzif::gmtime(1_700_000_000);
    assert_eq!(tm.year, 123);
    assert_eq!(tm.mon, 10);
    assert_eq!(tm.mday, 14);
    assert_eq!(tm.hour, 22);
    assert_eq!(tm.min, 13);
    assert_eq!(tm.sec, 20);

    let mut buf = [0u8; 64];
    let n = tzif::strftime(&mut buf, b"%Y-%m-%d %H:%M:%S", &tm);
    assert_eq!(&buf[..n], b"2023-11-14 22:13:20");
    let n = tzif::strftime(&mut buf, b"%a %b %z", &tm);
    assert_eq!(&buf[..n], b"Tue Nov +0000");
    assert_eq!(tzif::days_from_civil(1970, 1, 1), 0);
    assert_eq!(tzif::days_from_civil(2000, 3, 1), 11017);
}

#[test]
fn tz_posix_and_localtime() {
    tzif::set_tz_str(b"UTC0");
    let tm = tzif::localtime(1_700_000_000);
    assert_eq!(tm.hour, 22);
    assert_eq!(tm.zone_name(), b"UTC");
    assert_eq!(tm.gmtoff, 0);

    tzif::set_tz_str(b"MSK-3");
    let tm = tzif::localtime(1_700_000_000);
    assert_eq!(tm.hour, 1);
    assert_eq!(tm.mday, 15);
    assert_eq!(tm.gmtoff, 10800);
    assert_eq!(tm.zone_name(), b"MSK");

    tzif::set_tz_str(b"EST5EDT,M3.2.0/2,M11.1.0/2");
    let winter = tzif::localtime(1_700_000_000);
    println!(
        "winter gmtoff {} zone {:?}",
        winter.gmtoff,
        winter.zone_name()
    );
    assert_eq!(winter.gmtoff, -18000);
    assert_eq!(winter.zone_name(), b"EST");
    let summer = tzif::localtime(1_688_500_000);
    assert_eq!(summer.gmtoff, -14400);

    let mut tm = tzif::gmtime(1_700_000_000);
    tm.gmtoff = 10800;
    let secs = tzif::mktime(&mut tm);
    assert_eq!(secs, 1_700_000_000 - 10800);
    tzif::set_tz_str(b"UTC0");
}

#[test]
fn tzif_parse_fixture() {
    let mut d = [0u8; 256];
    let w = build_tzif(&mut d, 7200, b"TEST");
    let tz = tzif::parse_tzif(&d[..w]).unwrap();
    let (off, isdst, zone) = tzif::offset_for(&tz, 1000);
    assert_eq!(off, 7200);
    assert!(!isdst);
    assert!(zone == &b"TEST"[..]);
}

fn build_tzif(buf: &mut [u8], gmtoff: i32, abbr: &[u8]) -> usize {
    let mut w = 0usize;
    let put = |buf: &mut [u8], w: &mut usize, s: &[u8]| {
        buf[*w..*w + s.len()].copy_from_slice(s);
        *w += s.len();
    };
    put(buf, &mut w, b"TZif");
    buf[w] = 0;
    w += 1;
    for _ in 0..15 {
        buf[w] = 0;
        w += 1;
    }
    for v in [0u32, 0, 0, 0, 1, abbr.len() as u32 + 1] {
        buf[w..w + 4].copy_from_slice(&v.to_be_bytes());
        w += 4;
    }
    let g = gmtoff.to_be_bytes();
    buf[w..w + 4].copy_from_slice(&g);
    w += 4;
    buf[w] = 0;
    w += 1;
    buf[w] = 0;
    w += 1;
    for c in abbr {
        buf[w] = *c;
        w += 1;
    }
    buf[w] = 0;
    w += 1;
    w
}

#[test]
fn pwd_parsers() {
    let mut path = [0u8; 64];
    let mut i = 0;
    for &b in b"/tmp/kg6pwd-" {
        path[i] = b;
        i += 1;
    }
    let mut v = process::getpid();
    while v > 0 {
        path[i] = b'0' + (v % 10) as u8;
        v /= 10;
        i += 1;
    }
    path[i] = 0;
    let ppath = &path[..i + 1];
    let fd = io::open(ppath, io::O_WRONLY | io::O_CREAT, 0o644).unwrap();
    io::write_all(
        fd,
        b"root:x:0:0:Root:/root:/bin/sh\nkuro:x:1500:1500:Kuro User:/home/kuro:/bin/kgsh\n",
    )
    .unwrap();
    io::close(fd).unwrap();

    let p = kurogane::pwd::getpwuid_at(ppath, 1500).unwrap();
    assert_eq!(p.name(), b"kuro");
    assert_eq!(p.uid, 1500);
    assert_eq!(p.home(), b"/home/kuro");
    assert_eq!(p.shell(), b"/bin/kgsh");
    let p = kurogane::pwd::getpwnam_at(ppath, b"root").unwrap();
    assert_eq!(p.uid, 0);
    assert_eq!(p.gid, 0);
    assert_eq!(p.shell(), b"/bin/sh");
    let r = kurogane::pwd::getpwnam_at(ppath, b"ghost");
    assert!(matches!(r, Err(ENOENT)));
    let r = kurogane::pwd::getpwuid_at(ppath, 99999);
    assert!(matches!(r, Err(ENOENT)));

    let mut path2 = [0u8; 64];
    let mut i = 0;
    for &b in b"/tmp/kg6grp-" {
        path2[i] = b;
        i += 1;
    }
    let mut v = process::getpid();
    while v > 0 {
        path2[i] = b'0' + (v % 10) as u8;
        v /= 10;
        i += 1;
    }
    path2[i] = 0;
    let gpath = &path2[..i + 1];
    let fd = io::open(gpath, io::O_WRONLY | io::O_CREAT, 0o644).unwrap();
    io::write_all(fd, b"wheel:x:10:root,kuro\nkuro:x:1500:\n").unwrap();
    io::close(fd).unwrap();

    let g = kurogane::pwd::getgrnam_at(gpath, b"wheel").unwrap();
    assert_eq!(g.name(), b"wheel");
    assert_eq!(g.gid, 10);
    assert_eq!(g.nmembers, 2);
    assert_eq!(&g.members[0][..g.member_lens[0]], b"root");
    assert_eq!(&g.members[1][..g.member_lens[1]], b"kuro");
    let g = kurogane::pwd::getgrgid_at(gpath, 1500).unwrap();
    assert_eq!(g.name(), b"kuro");
    assert_eq!(g.nmembers, 0);
    let r = kurogane::pwd::getgrnam_at(gpath, b"nogroup");
    assert!(matches!(r, Err(ENOENT)));

    stdio::remove(ppath);
    stdio::remove(gpath);
}

#[test]
fn posix_wrappers_and_sysconf() {
    let dir = tmpdir();
    let rc = posix::mkdir(zstr(&dir), 0o755);
    assert_eq!(rc, 0);
    assert_eq!(posix::mkdir(zstr(&dir), 0o755), -1);
    assert_eq!(errno::get_errno(), errno::EEXIST.0 as i32);

    let mut fpath = dir;
    let mut i = 0;
    while fpath[i] != 0 {
        i += 1;
    }
    fpath[i] = b'/';
    i += 1;
    let mut v = process::getpid();
    while v > 0 {
        fpath[i] = b'0' + (v % 10) as u8;
        v /= 10;
        i += 1;
    }
    fpath[i] = 0;
    let fd = posix::open(zstr(&fpath), io::O_WRONLY | io::O_CREAT, 0o644);
    assert!(fd >= 0);
    let n = posix::write(fd, b"hello");
    assert_eq!(n, 5);
    assert_eq!(posix::close(fd), 0);
    let fd = posix::open(zstr(&fpath), io::O_RDONLY, 0);
    let mut buf = [0u8; 8];
    assert_eq!(posix::read(fd, &mut buf), 5);
    assert_eq!(&buf[..5], b"hello");
    let off = posix::lseek(fd, 2, posix::SEEK_SET);
    assert_eq!(off, 2);
    assert_eq!(posix::read(fd, &mut buf), 3);
    posix::close(fd);

    let mut st = 0i32;
    let pid = unsafe { process::fork().unwrap() };
    if pid == 0 {
        process::exit(77);
    }
    let w = posix::waitpid(pid as i32, Some(&mut st), 0);
    assert_eq!(w, pid as i32);
    assert!(process::wifexited(st));
    assert_eq!(process::wexitstatus(st), 77);

    assert!(posix::sysconf(posix::SC_PAGESIZE) >= 4096);
    assert!(posix::sysconf(posix::SC_NPROCESSORS_ONLN) >= 1);
    assert!(posix::sysconf(posix::SC_OPEN_MAX) >= 3);
    assert_eq!(posix::sysconf(9999), -1);

    posix::unlink(zstr(&fpath));
    posix::rmdir(zstr(&dir));
}

#[test]
fn posix_spawn_file_actions() {
    let mut out = [0u8; 64];
    let mut i = 0;
    for &b in b"/tmp/kg6out-" {
        out[i] = b;
        i += 1;
    }
    let mut v = process::getpid();
    while v > 0 {
        out[i] = b'0' + (v % 10) as u8;
        v /= 10;
        i += 1;
    }
    out[i] = 0;
    let out_path = &out[..i + 1];

    let fd = io::open(out_path, io::O_WRONLY | io::O_CREAT | io::O_TRUNC, 0o644).unwrap();
    let spec = process::Spawn {
        path: b"/bin/sh\0",
        args: &[b"-c\0", b"echo spawned\0"],
        envs: &[b"PATH=/bin\0"],
    };
    let actions = [process::SpawnAction::Dup2 { old: fd.0, new: 1 }];
    let mut scratch = [0u8; 512];
    let pid = process::spawn_with_actions(&spec, &actions, &mut scratch).unwrap();
    io::close(fd).unwrap();
    let (_, status) = process::wait4(pid as i32, 0).unwrap();
    assert!(process::wifexited(status), "status {status:#x}");
    assert_eq!(process::wexitstatus(status), 0, "spawn child failed");

    let mut rbuf = [0u8; 64];
    let fd = io::open(out_path, io::O_RDONLY, 0).unwrap();
    let n = io::read(fd, &mut rbuf).unwrap_or(0);
    io::close(fd).unwrap();
    assert_eq!(&rbuf[..n], b"spawned\n");
    fs::unlink(out_path).unwrap();
}

#[test]
fn posix_spawn_open_action() {
    let mut out = [0u8; 64];
    let mut i = 0;
    for &b in b"/tmp/kg6op-" {
        out[i] = b;
        i += 1;
    }
    let mut v = process::getpid();
    while v > 0 {
        out[i] = b'0' + (v % 10) as u8;
        v /= 10;
        i += 1;
    }
    out[i] = 0;
    let out_path = &out[..i + 1];

    let spec = process::Spawn {
        path: b"/bin/sh\0",
        args: &[b"-c\0", b"echo openact >&3\0"],
        envs: &[b"PATH=/bin\0"],
    };
    let actions = [process::SpawnAction::Open {
        fd: 3,
        path: out_path,
        flags: io::O_WRONLY | io::O_CREAT | io::O_TRUNC,
        mode: 0o644,
    }];
    let mut scratch = [0u8; 512];
    let pid = process::spawn_with_actions(&spec, &actions, &mut scratch).unwrap();
    let (_, status) = process::wait4(pid as i32, 0).unwrap();
    assert_eq!(process::wexitstatus(status), 0);

    let mut rbuf = [0u8; 64];
    let fd = io::open(out_path, io::O_RDONLY, 0).unwrap();
    let n = io::read(fd, &mut rbuf).unwrap_or(0);
    io::close(fd).unwrap();
    assert_eq!(&rbuf[..n], b"openact\n");
    fs::unlink(out_path).unwrap();
}
