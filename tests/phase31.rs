use kurogane::fs::{self, DT_DIR, DT_LNK, DT_REG, Dirent};
use kurogane::io::{self, Fd};
use kurogane::net;
use kurogane::netlink::{self, Link};
use kurogane::process;

fn pplus(base: &[u8], rest: &[u8]) -> Vec<u8> {
    let mut v = base.to_vec();
    if !v.ends_with(b"/") {
        v.push(b'/');
    }
    v.extend_from_slice(rest);
    v.push(0);
    v
}

#[test]
fn getdents64_parse_walk() {
    let fd = io::open(b"/etc\0", io::O_RDONLY | io::O_DIRECTORY, 0).unwrap();
    let mut buf = [0u8; 4096];
    let mut names: Vec<(u64, u8, Vec<u8>)> = Vec::new();
    loop {
        let got = io::retry_eintr(|| fs::getdents64(fd, &mut buf)).unwrap();
        if got == 0 {
            break;
        }
        let mut off = 0usize;
        while off < got {
            let d: Dirent = fs::parse_dirent64(&buf, off).unwrap();
            off += d.reclen;
            names.push((d.ino, d.dtype, d.name.to_vec()));
        }
    }
    io::close(fd).unwrap();
    assert!(!names.is_empty());
    assert!(names.iter().any(|(_, _, n)| n == b"hostname"));
    assert!(names.iter().all(|(ino, _, _)| *ino > 0));
    assert!(names.iter().any(|(_, t, _)| *t == DT_REG || *t == 0));
    assert!(
        names
            .iter()
            .any(|(_, _, n)| n == b"." && n == b".." || *n == b".")
    );
}

#[test]
fn walk_dir_tree() {
    let root = b"/tmp/kurogane-walk";
    let _ = fs::unlink(&pplus(root, b"top.txt"));
    let _ = fs::unlink(&pplus(root, b"sub/nested.txt"));
    let _ = fs::rmdir(&pplus(root, b"sub/deep"));
    let _ = fs::rmdir(&pplus(root, b"sub"));
    let _ = fs::rmdir(&pplus(root, b"skip"));
    let _ = fs::unlink(&pplus(root, b"skipfile"));
    fs::mkdir(b"/tmp/kurogane-walk\0", 0o755).ok();
    fs::mkdir(&pplus(root, b"sub"), 0o755).ok();
    fs::mkdir(&pplus(root, b"sub/deep"), 0o755).ok();
    fs::mkdir(&pplus(root, b"skip"), 0o755).ok();
    let f1 = io::open(&pplus(root, b"top.txt"), io::O_CREAT | io::O_WRONLY, 0o644).unwrap();
    io::write_all(f1, b"1").unwrap();
    io::close(f1).unwrap();
    let f2 = io::open(
        &pplus(root, b"sub/nested.txt"),
        io::O_CREAT | io::O_WRONLY,
        0o644,
    )
    .unwrap();
    io::write_all(f2, b"2").unwrap();
    io::close(f2).unwrap();
    let f3 = io::open(&pplus(root, b"skipfile"), io::O_CREAT | io::O_WRONLY, 0o644).unwrap();
    io::close(f3).unwrap();
    fs::symlink(b"top.txt\0", &pplus(root, b"top-link\0")).ok();

    let mut found: Vec<(Vec<u8>, u8, usize)> = Vec::new();
    let mut work = [0u8; 4096];
    let root_v = root.to_vec();
    let mut dironly = |p: &[u8], t: u8, depth: usize| -> bool {
        found.push((p.to_vec(), t, depth));
        t == DT_DIR && !p.ends_with(b"skip")
    };
    fs::walk_dir::<4096, _>(&root_v, &mut work, 16, &mut dironly).unwrap();

    if !found
        .iter()
        .any(|(p, t, d)| p.ends_with(b"top.txt") && *t == DT_REG && *d == 1)
    {
        for (p, t, d) in &found {
            eprintln!(
                "found: {:?} type={} depth={}",
                String::from_utf8_lossy(p),
                t,
                d
            );
        }
        panic!("top.txt missing");
    }
    assert!(
        found
            .iter()
            .any(|(p, t, d)| p.ends_with(b"sub") && *t == DT_DIR && *d == 1)
    );
    assert!(
        found
            .iter()
            .any(|(p, t, d)| p.ends_with(b"nested.txt") && *t == DT_REG && *d == 2)
    );
    assert!(
        found
            .iter()
            .any(|(p, t, d)| p.ends_with(b"deep") && *t == DT_DIR && *d == 2)
    );
    assert!(
        found
            .iter()
            .any(|(p, t, _)| p.ends_with(b"top-link") && *t == DT_LNK)
    );
    assert!(!found.iter().any(|(p, _t, _d)| p.ends_with(b"skip/x")));
    assert!(
        !found
            .iter()
            .any(|(p, _t, _d)| p.windows(6).any(|w| w == b"/skip/"))
    );
    let _ = fs::rmdir(&pplus(root, b"sub/deep"));
    let _ = fs::rmdir(&pplus(root, b"sub"));
    let _ = fs::rmdir(&pplus(root, b"skip"));
}

#[test]
fn walk_dir_depth_limit_and_unknown() {
    let root = b"/tmp/kurogane-walk2";
    let _ = fs::rmdir(&pplus(root, b"a/b/c"));
    let _ = fs::rmdir(&pplus(root, b"a/b"));
    let _ = fs::rmdir(&pplus(root, b"a"));
    fs::mkdir(b"/tmp/kurogane-walk2\0", 0o755).ok();
    fs::mkdir(&pplus(root, b"a"), 0o755).ok();
    fs::mkdir(&pplus(root, b"a/b"), 0o755).ok();
    fs::mkdir(&pplus(root, b"a/b/c"), 0o755).ok();
    let mut work = [0u8; 4096];
    let root_v = root.to_vec();
    let (c1, d1) = {
        let mut count = 0usize;
        let mut deepest = 0usize;
        let mut cb = |_p: &[u8], _t: u8, depth: usize| -> bool {
            count += 1;
            deepest = deepest.max(depth);
            true
        };
        fs::walk_dir::<512, _>(&root_v, &mut work, 1, &mut cb).unwrap();
        (count, deepest)
    };
    assert_eq!(c1, 1);
    assert_eq!(d1, 1);
    let (c2, d2) = {
        let mut count = 0usize;
        let mut deepest = 0usize;
        let mut cb = |_p: &[u8], _t: u8, depth: usize| -> bool {
            count += 1;
            deepest = deepest.max(depth);
            true
        };
        fs::walk_dir::<512, _>(&root_v, &mut work, 16, &mut cb).unwrap();
        (count, deepest)
    };
    assert_eq!(c2, 3);
    assert_eq!(d2, 3);
    let mut small_work = [0u8; 8];
    let root_v2 = root.to_vec();
    {
        let mut cb = |_p: &[u8], _t: u8, depth: usize| -> bool {
            let _ = depth;
            true
        };
        match fs::walk_dir::<512, _>(&root_v2, &mut small_work, 16, &mut cb) {
            Err(e) => assert_eq!(e.0, 22),
            Ok(_) => panic!("small work buffer must fail"),
        }
    }
    let _ = fs::rmdir(&pplus(root, b"a/b/c"));
    let _ = fs::rmdir(&pplus(root, b"a/b"));
    let _ = fs::rmdir(&pplus(root, b"a"));
    let _ = fs::rmdir(&pplus(root, b"a/b/c"));
}

#[test]
fn netlink_ifnames() {
    let lo_idx = netlink::if_nametoindex(b"lo").unwrap();
    assert_eq!(lo_idx, 1);
    let mut name = [0u8; 32];
    let n = netlink::if_indextoname(1, &mut name).unwrap();
    assert_eq!(&name[..n], b"lo");
    match netlink::if_nametoindex(b"no-such-if-xyz") {
        Err(e) => assert_eq!(e.0, 19),
        Ok(_) => panic!("unknown interface must be ENODEV"),
    }
    match netlink::if_nametoindex(b"") {
        Err(e) => assert_eq!(e.0, 22),
        Ok(_) => panic!("empty name must be EINVAL"),
    }
    let mut links = [Link {
        index: 0,
        name_len: 0,
        name: [0; 16],
    }; 16];
    let cnt = netlink::list_links(&mut links);
    assert!(cnt >= 1);
    assert!(links[..cnt].iter().any(|l| l.index == 1 && l.name_len == 2));
    let mut tiny = [0u8; 2];
    match netlink::if_indextoname(1, &mut tiny) {
        Err(e) => assert_eq!(e.0, 22),
        Ok(_) => panic!("small buffer must be EINVAL"),
    }
}

#[test]
fn sockopts_typed_roundtrip() {
    let mut pair = [0i32; 2];
    net::socketpair(net::AF_UNIX as u32, net::SOCK_STREAM, 0, &mut pair).unwrap();
    let a = Fd(pair[0]);
    let b = Fd(pair[1]);
    let tv = net::Timeval {
        sec: 0,
        usec: 150_000,
    };
    net::sock_set_rcvtimeo(a, &tv).unwrap();
    let got = net::sock_get_rcvtimeo(a).unwrap();
    assert_eq!(got.sec, 0);
    assert_eq!(got.usec, 150_000);
    net::sock_set_sndtimeo(b, &net::Timeval { sec: 3, usec: 0 }).unwrap();
    assert_eq!(
        net::sock_get_sndtimeo(b).unwrap(),
        net::Timeval { sec: 3, usec: 0 }
    );
    let uc = net::sock_get_peercrid(a).unwrap();
    assert_eq!(uc.pid, process::getpid() as i32);
    let uc2 = net::sock_get_peercrid(b).unwrap();
    assert_eq!(uc2, uc);
    let ret = net::recv(a, &mut [0u8; 4], 0);
    match ret {
        Err(e) => assert_eq!(e.0, 11),
        Ok(_) => panic!("recv with empty peer and timeout must EAGAIN"),
    }
    io::write_all(b, b"ping").unwrap();
    let mut rbuf = [0u8; 8];
    let n = net::recv(a, &mut rbuf, 0).unwrap();
    assert_eq!(&rbuf[..n], b"ping");
    io::close(a).unwrap();
    io::close(b).unwrap();
    let fake = io::open(b"/etc/hostname\0", io::O_RDONLY, 0).unwrap();
    match net::sock_get_peercrid(fake) {
        Err(e) => assert_eq!(e.0, 88),
        Ok(_) => panic!("peercrid on regular file must ENOPROTOOPT"),
    }
    io::close(fake).unwrap();
}
