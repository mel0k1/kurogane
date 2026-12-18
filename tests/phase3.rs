use kurogane::bufio::{BufReader, LineWriter};
use kurogane::dns::{self, Cached, Resp, TYPE_A};
use kurogane::fmt;
use kurogane::io;
use kurogane::net;
use kurogane::path;
use kurogane::process::{self, Spawn};
use kurogane::thread::Thread;

#[test]
fn fmt_dec_hex_parse() {
    let mut b = [0u8; 32];
    assert_eq!(fmt::u64_dec(0, &mut b), Some(1));
    assert_eq!(&b[..1], b"0");
    assert_eq!(fmt::u64_dec(12345, &mut b), Some(5));
    assert_eq!(&b[..5], b"12345");
    assert_eq!(fmt::u64_dec(u64::MAX, &mut b), Some(20));
    assert_eq!(&b[..20], b"18446744073709551615");
    let mut tiny = [0u8; 2];
    assert_eq!(fmt::u64_dec(12345, &mut tiny), None);
    assert_eq!(fmt::u64_hex(0xFEED, &mut b), Some(4));
    assert_eq!(&b[..4], b"feed");
    assert_eq!(fmt::u64_hex(0, &mut b), Some(1));
    assert_eq!(fmt::i64_dec(-42, &mut b), Some(3));
    assert_eq!(&b[..3], b"-42");
    assert_eq!(fmt::i64_dec(i64::MIN, &mut b), Some(20));
    assert_eq!(&b[..20], b"-9223372036854775808");
    assert_eq!(fmt::parse_u64(b"42"), Some(42));
    assert_eq!(fmt::parse_u64(b"0"), Some(0));
    assert_eq!(fmt::parse_u64(b""), None);
    assert_eq!(fmt::parse_u64(b"12a"), None);
    assert_eq!(fmt::parse_u64(b"18446744073709551616"), None);
    assert_eq!(fmt::parse_u64(b"18446744073709551615"), Some(u64::MAX));
    assert_eq!(fmt::parse_i64(b"-7"), Some(-7));
    assert_eq!(fmt::parse_i64(b"-9223372036854775808"), Some(i64::MIN));
    assert_eq!(fmt::parse_i64(b"9223372036854775807"), Some(i64::MAX));
    assert_eq!(fmt::parse_i64(b"9223372036854775808"), None);
    assert_eq!(fmt::parse_hex(b"0xff"), Some(255));
    assert_eq!(fmt::parse_hex(b"FF"), Some(255));
    assert_eq!(fmt::parse_hex(b"0x"), None);
    assert_eq!(fmt::parse_u64_radix(b"101", 2), Some(5));
    assert_eq!(fmt::parse_u64_radix(b"z", 36), Some(35));
    assert_eq!(fmt::parse_u64_radix(b"2", 2), None);
    assert_eq!(fmt::trim_ascii(b"  hi\r\n"), b"hi");
}

#[test]
fn bufio_reader_and_writer() {
    let (r, w) = io::pipe2(io::O_CLOEXEC).unwrap();
    io::write_all(w, b"alpha\nbeta gamma\n\ndelta epsilon zeta").unwrap();
    io::close(w).unwrap();
    let mut br: BufReader<8> = BufReader::new(r);
    let mut line = [0u8; 64];
    let n = br.read_line(&mut line).unwrap();
    assert_eq!(&line[..n], b"alpha\n");
    let n = br.read_line(&mut line).unwrap();
    assert_eq!(&line[..n], b"beta gamma\n");
    let n = br.read_line(&mut line).unwrap();
    assert_eq!(&line[..n], b"\n");
    let mut rest = [0u8; 64];
    let mut rn = 0;
    loop {
        let n = br.read(&mut rest[rn..]).unwrap();
        if n == 0 {
            break;
        }
        rn += n;
    }
    assert_eq!(&rest[..rn], b"delta epsilon zeta");
    io::close(r).unwrap();

    let (r2, w2) = io::pipe2(io::O_CLOEXEC).unwrap();
    let mut lw: LineWriter<16> = LineWriter::new(w2);
    lw.write(b"one").unwrap();
    lw.write(b" two\nthree\n").unwrap();
    lw.write_line(b"four").unwrap();
    lw.flush().unwrap();
    io::close(w2).unwrap();
    let mut all = [0u8; 64];
    let n = io::read_exact(r2, &mut all).unwrap();
    assert_eq!(n, 19);
    assert_eq!(&all[..19], b"one two\nthree\nfour\n");
    io::close(r2).unwrap();
}

#[test]
fn bufio_read_until_discard() {
    let (r, w) = io::pipe2(io::O_CLOEXEC).unwrap();
    io::write_all(w, b"aaa|bbb|ccc|").unwrap();
    io::close(w).unwrap();
    let mut br: BufReader<4> = BufReader::new(r);
    let mut out = [0u8; 32];
    let n = br.read_until(b'|', &mut out).unwrap();
    assert_eq!(&out[..n], b"aaa|");
    let n = br.read_until(b'|', &mut out).unwrap();
    assert_eq!(&out[..n], b"bbb|");
    let n = br.read_until(b'|', &mut out).unwrap();
    assert_eq!(&out[..n], b"ccc|");
    let n = br.read_until(b'|', &mut out).unwrap();
    assert_eq!(n, 0);
    io::close(r).unwrap();

    let (r, w) = io::pipe2(io::O_CLOEXEC).unwrap();
    io::write_all(w, b"x1\nx22222\nx3\n").unwrap();
    io::close(w).unwrap();
    let mut br: BufReader<4> = BufReader::new(r);
    let n = br.discard_line().unwrap();
    assert_eq!(n, 3);
    let n = br.discard_line().unwrap();
    assert_eq!(n, 7);
    let mut out = [0u8; 8];
    let n = br.read_line(&mut out).unwrap();
    assert_eq!(&out[..n], b"x3\n");
    io::close(r).unwrap();
}

#[test]
fn path_components_join_normalize() {
    assert_eq!(path::basename(b"/a/b/c.txt"), b"c.txt");
    assert_eq!(path::basename(b"/a/b/"), b"b");
    assert_eq!(path::basename(b"/"), b"/");
    assert_eq!(path::basename(b"file"), b"file");
    assert_eq!(path::dirname(b"/a/b/c"), b"/a/b");
    assert_eq!(path::dirname(b"/a"), b"/");
    assert_eq!(path::dirname(b"c"), b".");
    assert_eq!(path::dirname(b"/"), b"/");
    let mut buf = [0u8; 128];
    let n = path::join(&mut buf, b"/var/log", b"app.log").unwrap();
    assert_eq!(&buf[..n], b"/var/log/app.log");
    let n = path::join(&mut buf, b"/var/log", b"/abs").unwrap();
    assert_eq!(&buf[..n], b"/abs");
    let n = path::join(&mut buf, b"", b"rel").unwrap();
    assert_eq!(&buf[..n], b"./rel");
    let n = path::normalize(&mut buf, b"/a/b/../c/./d").unwrap();
    assert_eq!(&buf[..n], b"/a/c/d");
    let n = path::normalize(&mut buf, b"a/../..").unwrap();
    assert_eq!(&buf[..n], b"..");
    let n = path::normalize(&mut buf, b"/..").unwrap();
    assert_eq!(&buf[..n], b"/");
    let n = path::normalize(&mut buf, b"").unwrap();
    assert_eq!(&buf[..n], b".");
    let n = path::normalize(&mut buf, b"a//b///c").unwrap();
    assert_eq!(&buf[..n], b"a/b/c");
    let mut got: Vec<&[u8]> = Vec::new();
    for c in path::components(b"/x/y/z") {
        got.push(c);
    }
    assert_eq!(got, vec![b"x" as &[u8], b"y", b"z"]);
}

#[test]
fn path_realpath_symlinks() {
    let mut buf = [0u8; 512];
    let n = path::realpath(&mut buf, b"/proc/self/exe").unwrap();
    let s = core::str::from_utf8(&buf[..n]).unwrap_or("");
    assert!(s.contains("threads") || s.contains("phase3") || s.contains("kurogane"));
    let n = path::realpath(&mut buf, b"/").unwrap();
    assert_eq!(&buf[..n], b"/");
    let n = path::realpath(&mut buf, b"/proc/self/root/proc/version").unwrap();
    assert_eq!(&buf[..n], b"/proc/version");
    let n = path::realpath(&mut buf, b"/nonexistent-dir-xyz/file").unwrap_err();
    assert_eq!(n.0, 2);
    let n = path::realpath(&mut buf, b"/etc/../etc/hostname").unwrap();
    assert_eq!(&buf[..n], b"/etc/hostname");
}

#[test]
fn path_realpath_relative_link() {
    let dir = b"/tmp/kurogane-phase3\0";
    kurogane::fs::mkdir(dir, 0o755).ok();
    kurogane::fs::mkdir(b"/tmp/kurogane-phase3/real\0", 0o755).ok();
    kurogane::fs::symlink(b"real/inside.txt\0", b"/tmp/kurogane-phase3/link\0").ok();
    let fd = io::open(
        b"/tmp/kurogane-phase3/real/inside.txt\0",
        io::O_CREAT | io::O_WRONLY,
        0o644,
    )
    .unwrap();
    io::write_all(fd, b"hi").unwrap();
    io::close(fd).unwrap();
    let mut out = [0u8; 128];
    let n = path::realpath(&mut out, b"/tmp/kurogane-phase3/link").unwrap();
    assert_eq!(&out[..n], b"/tmp/kurogane-phase3/real/inside.txt");
}

#[test]
fn inet6_pton_ntop() {
    assert_eq!(net::inet_pton6(b"::1").unwrap(), {
        let mut a = [0u8; 16];
        a[15] = 1;
        a
    });
    assert_eq!(net::inet_pton6(b"::").unwrap(), [0u8; 16]);
    assert_eq!(
        net::inet_pton6(b"2001:db8::1").unwrap(),
        [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]
    );
    assert_eq!(
        net::inet_pton6(b"1:2:3:4:5:6:7:8").unwrap(),
        [0, 1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0, 7, 0, 8]
    );
    let v4map = net::inet_pton6(b"::ffff:192.168.1.1").unwrap();
    assert_eq!(v4map[..10], [0u8; 10]);
    assert_eq!(v4map[10], 0xff);
    assert_eq!(v4map[11], 0xff);
    assert_eq!(v4map[12..], [192, 168, 1, 1]);
    let dual = net::inet_pton6(b"64:ff9b::192.0.2.33").unwrap();
    assert_eq!(dual[0..2], [0x00, 0x64, 0x0f, 0xf9][..2]);
    assert_eq!(dual[0], 0x00);
    assert_eq!(dual[1], 0x64);
    assert_eq!(dual[12..], [192, 0, 2, 33]);
    assert!(net::inet_pton6(b"1::2::3").is_none());
    assert!(net::inet_pton6(b":1").is_none());
    assert!(net::inet_pton6(b"1:").is_none());
    assert!(net::inet_pton6(b"1:2:3").is_none());
    assert!(net::inet_pton6(b"12345::").is_none());
    assert!(net::inet_pton6(b"fe80::1%eth0").is_none());
    assert!(net::inet_pton6(b"gg::1").is_none());
    let mut b = [0u8; 64];
    let mut lo = [0u8; 16];
    lo[15] = 1;
    let n = net::inet_ntop6(&lo, &mut b).unwrap();
    assert_eq!(&b[..n], b"::1");
    let zeros = [0u8; 16];
    let n = net::inet_ntop6(&zeros, &mut b).unwrap();
    assert_eq!(&b[..n], b"::");
    let a = net::inet_pton6(b"2001:db8::1").unwrap();
    let n = net::inet_ntop6(&a, &mut b).unwrap();
    assert_eq!(&b[..n], b"2001:db8::1");
    let full = net::inet_pton6(b"1:2:3:4:5:6:7:8").unwrap();
    let n = net::inet_ntop6(&full, &mut b).unwrap();
    assert_eq!(&b[..n], b"1:2:3:4:5:6:7:8");
    let n = net::inet_ntop6(&v4map, &mut b).unwrap();
    assert_eq!(&b[..n], b"::ffff:192.168.1.1");
    let mid = net::inet_pton6(b"2001:db8:0:0:1::1").unwrap();
    let n = net::inet_ntop6(&mid, &mut b).unwrap();
    assert_eq!(&b[..n], b"2001:db8::1:0:0:1");
    let fe80 = net::inet_pton6(b"fe80::1").unwrap();
    let n = net::inet_ntop6(&fe80, &mut b).unwrap();
    assert_eq!(&b[..n], b"fe80::1");
}

fn fake_tcp_dns_answer(query: &[u8]) -> Vec<u8> {
    let mut resp = Vec::new();
    resp.extend_from_slice(&query[0..2]);
    resp.push(0x81);
    resp.push(0x80);
    resp.extend_from_slice(&0u16.to_be_bytes());
    resp.extend_from_slice(&1u16.to_be_bytes());
    resp.extend_from_slice(&0u16.to_be_bytes());
    resp.extend_from_slice(&0u16.to_be_bytes());
    let mut qpos = 12;
    loop {
        if qpos >= query.len() {
            return resp;
        }
        let l = query[qpos] as usize;
        if l == 0 {
            qpos += 1 + 4;
            break;
        }
        qpos += 1 + l;
    }
    resp.extend_from_slice(&query[12..qpos]);
    resp.push(0xc0);
    resp.push(0x0c);
    resp.extend_from_slice(&1u16.to_be_bytes());
    resp.extend_from_slice(&1u16.to_be_bytes());
    resp.extend_from_slice(&60u32.to_be_bytes());
    resp.extend_from_slice(&4u16.to_be_bytes());
    resp.extend_from_slice(&[203, 0, 113, 7]);
    resp
}

#[test]
fn dns_query_tcp_fake_server() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let h = std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut hdr = [0u8; 2];
        std::io::Read::read_exact(&mut s, &mut hdr).unwrap();
        let qlen = u16::from_be_bytes(hdr) as usize;
        let mut q = vec![0u8; qlen];
        std::io::Read::read_exact(&mut s, &mut q).unwrap();
        let ans = fake_tcp_dns_answer(&q);
        let mut out = Vec::new();
        out.extend_from_slice(&(ans.len() as u16).to_be_bytes());
        out.extend_from_slice(&ans);
        std::io::Write::write_all(&mut s, &out).unwrap();
    });
    let ns = net::loopback4();
    let r = dns::query_tcp(b"tcp-test.example", TYPE_A, 0x4242, ns, port);
    h.join().unwrap();
    match r {
        Resp::Pos(a, ttl) => {
            assert_eq!(a[0], 203);
            assert_eq!(a[1], 0);
            assert_eq!(a[2], 113);
            assert_eq!(a[3], 7);
            assert_eq!(ttl, 60);
        }
        _ => panic!("expected positive answer"),
    }
}

#[test]
fn dns_tc_fallback_to_tcp() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let udp = std::net::UdpSocket::bind(("127.0.0.1", port)).unwrap();
    let h = std::thread::spawn(move || {
        let mut buf = [0u8; 512];
        let (_, src) = udp.recv_from(&mut buf).unwrap();
        let mut tc = Vec::new();
        tc.extend_from_slice(&buf[0..2]);
        tc.push(0x82);
        tc.push(0x00);
        tc.extend_from_slice(&buf[4..12]);
        let n = udp.send_to(&tc, src).unwrap();
        let (mut s, _) = listener.accept().unwrap();
        let mut hdr = [0u8; 2];
        std::io::Read::read_exact(&mut s, &mut hdr).unwrap();
        let qlen = u16::from_be_bytes(hdr) as usize;
        let mut q = vec![0u8; qlen];
        std::io::Read::read_exact(&mut s, &mut q).unwrap();
        let ans = fake_tcp_dns_answer(&q);
        let mut out = Vec::new();
        out.extend_from_slice(&(ans.len() as u16).to_be_bytes());
        out.extend_from_slice(&ans);
        std::io::Write::write_all(&mut s, &out).unwrap();
        let _ = n;
    });
    let ns = net::loopback4();
    let r = dns::query_rr(b"tc-fallback.example", TYPE_A, ns, port);
    h.join().unwrap();
    match r {
        Resp::Pos(a, _) => assert_eq!(a[0], 203),
        _ => panic!("expected fallback to succeed"),
    }
}

#[test]
fn dns_build_query_edns0() {
    let mut q = [0u8; 512];
    let (total, qend) = dns::build_query(b"a.example", TYPE_A, 0x1234, &mut q).unwrap();
    assert_eq!(&q[0..2], &0x1234u16.to_be_bytes());
    assert_eq!(&q[4..6], &1u16.to_be_bytes());
    assert_eq!(q[12], 1);
    assert_eq!(&q[13..14], b"a");
    assert_eq!(q[14], 7);
    assert_eq!(q[qend - 1 - 4], 0);
    let opt = qend;
    assert_eq!(q[opt], 0);
    assert_eq!(&q[opt + 1..opt + 3], &41u16.to_be_bytes());
    assert_eq!(&q[opt + 3..opt + 5], &1232u16.to_be_bytes());
    assert_eq!(total, opt + 11);
    assert!(dns::build_query(b"", TYPE_A, 1, &mut q).is_none());
    let long = [b'a'; 254];
    assert!(dns::build_query(&long, TYPE_A, 1, &mut q).is_none());
}

#[test]
fn dns_cache_put_lookup_expire() {
    dns::cache_clear();
    let r = Resp::Pos(
        {
            let mut a = [0u8; 16];
            a[0] = 1;
            a[1] = 2;
            a[2] = 3;
            a[3] = 4;
            a
        },
        300,
    );
    dns::cache_put(b"cache.example", TYPE_A, &r);
    match dns::cache_lookup(b"cache.example", TYPE_A) {
        Some(Cached::V4(ip, left)) => {
            assert_eq!(ip, net::ipv4(1, 2, 3, 4));
            assert!(left > 250_000 && left <= 300_000);
        }
        _ => panic!("cache hit expected"),
    }
    let neg = Resp::Neg(3, 10);
    dns::cache_put(b"neg.example", TYPE_A, &neg);
    match dns::cache_lookup(b"neg.example", TYPE_A) {
        Some(Cached::Neg(3, _)) => {}
        _ => panic!("negative cache hit expected"),
    }
    match dns::cache_lookup(b"neg.example", 28) {
        None => {}
        _ => panic!("wrong qtype must miss"),
    }
    let zero = Resp::Pos([0u8; 16], 0);
    dns::cache_put(b"exp.example", TYPE_A, &zero);
    match dns::cache_lookup(b"exp.example", TYPE_A) {
        None => {}
        _ => panic!("zero ttl must expire"),
    }
    dns::cache_clear();
    match dns::cache_lookup(b"cache.example", TYPE_A) {
        None => {}
        _ => panic!("cleared cache must miss"),
    }
    let _ = std::process::id();
}

#[test]
fn spawn_sh_exit_code() {
    let mut scratch = [0u8; 1024];
    let spec = Spawn {
        path: b"/bin/sh",
        args: &[b"-c", b"exit 7"],
        envs: &[b"PATH=/usr/bin:/bin"],
    };
    let (pid, status) = process::spawn_wait(&spec, &mut scratch).unwrap();
    assert!(pid > 0);
    assert!(process::wifexited(status));
    assert_eq!(process::wexitstatus(status), 7);
}

#[test]
fn spawn_many_args_and_env() {
    let mut scratch = [0u8; 4096];
    let envs: Vec<&[u8]> = (0..10)
        .map(|i| {
            let s: &'static str = Box::leak(format!("V{}={}", i, i).into_boxed_str());
            s.as_bytes()
        })
        .collect();
    let spec = Spawn {
        path: b"/bin/sh",
        args: &[b"-c", b"exit 0"],
        envs: &envs,
    };
    let (_, status) = process::spawn_wait(&spec, &mut scratch).unwrap();
    assert_eq!(process::wexitstatus(status), 0);
    let bad = Spawn {
        path: b"/bin/sh",
        args: &[b"-c", b"exit 3"],
        envs: &[],
    };
    let mut small = [0u8; 8];
    match process::spawn(&bad, &mut small) {
        Err(e) => assert_eq!(e.0, 22),
        Ok(_) => panic!("scratch too small must fail"),
    }
}

#[test]
fn spawn_exec_fail_127() {
    let mut scratch = [0u8; 512];
    let spec = Spawn {
        path: b"/nonexistent-binary-xyz",
        args: &[],
        envs: &[],
    };
    let (_, status) = process::spawn_wait(&spec, &mut scratch).unwrap();
    assert!(process::wifexited(status));
    assert_eq!(process::wexitstatus(status), 127);
}

#[test]
#[ignore = "sandbox syscall layers break raw clone3 teardown (C probe crashes too); verify on bare metal with --ignored"]
fn thread_spawn3_join() {
    extern "C" fn worker(arg: usize) -> u32 {
        let v = unsafe { &*(arg as *const core::sync::atomic::AtomicU32) };
        v.fetch_add(1, core::sync::atomic::Ordering::SeqCst);
        0xAB
    }
    static V: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
    let mut ts: Vec<Thread> = Vec::new();
    for _ in 0..3 {
        ts.push(Thread::spawn3(worker, &V as *const _ as usize).unwrap());
    }
    for t in ts {
        assert_eq!(t.join().unwrap(), 0xAB);
    }
    assert_eq!(V.load(core::sync::atomic::Ordering::SeqCst), 3);
    let t = Thread::spawn3(worker, &V as *const _ as usize).unwrap();
    assert!(t.tid() >= 0);
    t.join().unwrap();
}
