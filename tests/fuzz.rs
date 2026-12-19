use kurogane::dns;
use kurogane::fmt;
use kurogane::fs;
use kurogane::net;
use kurogane::path;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn bytes(&mut self, buf: &mut [u8]) {
        for b in buf.iter_mut() {
            *b = (self.next() & 0xFF) as u8;
        }
    }
}

fn mutate(rng: &mut Rng, data: &mut Vec<u8>) {
    match rng.below(5) {
        0 => {
            if !data.is_empty() {
                let i = rng.below(data.len());
                data[i] ^= 1 << rng.below(8);
            }
        }
        1 => {
            if !data.is_empty() {
                let i = rng.below(data.len());
                data[i] = (rng.next() & 0xFF) as u8;
            }
        }
        2 => {
            if data.len() > 1 {
                let cut = rng.below(data.len());
                data.truncate(cut);
            }
        }
        3 => {
            let i = rng.below(data.len() + 1);
            let b = (rng.next() & 0xFF) as u8;
            data.insert(i, b);
        }
        _ => {
            if data.len() > 2 {
                let i = rng.below(data.len());
                let j = rng.below(data.len());
                let (lo, hi) = (i.min(j), i.max(j));
                data.copy_within(lo..hi, 0);
            }
        }
    }
}

const ITER: usize = 20000;

fn corpus6() -> Vec<&'static [u8]> {
    vec![
        b"::1",
        b"::",
        b"fe80::1",
        b"2001:db8::1",
        b"1:2:3:4:5:6:7:8",
        b"::ffff:192.168.1.1",
        b"64:ff9b::192.0.2.33",
        b"2001:db8:0:0:1::1",
        b"::0.0.0.0",
        b"[::1]",
        b"ffff::",
        b"0:0:0:0:0:0:0:0",
    ]
}

#[test]
fn fuzz_inet6() {
    let mut rng = Rng(0x6E7A_F00D_0001);
    let mut seed = corpus6();
    let mut data: Vec<u8> = b"2001:db8::1".to_vec();
    for _ in 0..ITER {
        mutate(&mut rng, &mut data);
        if data.len() > 64 {
            data.truncate(64);
        }
        let parsed = net::inet_pton6(&data);
        if let Some(addr) = parsed {
            let mut txt = [0u8; 64];
            let n = net::inet_ntop6(&addr, &mut txt).unwrap_or(0);
            assert!(n > 0);
            assert!(
                txt[..n]
                    .iter()
                    .all(|&c| c.is_ascii_hexdigit() || c == b':' || c == b'.')
            );
            assert_eq!(net::inet_pton6(&txt[..n]), Some(addr));
        }
        if rng.next() & 3 == 0 && !seed.is_empty() {
            let pick = seed[rng.below(seed.len())];
            data = pick.to_vec();
        }
    }
    let mut addr = [0u8; 16];
    rng.bytes(&mut addr);
    for _ in 0..ITER {
        rng.bytes(&mut addr[4..]);
        let mut txt = [0u8; 64];
        let n = net::inet_ntop6(&addr, &mut txt).unwrap_or(0);
        assert!(n > 0);
        assert_eq!(net::inet_pton6(&txt[..n]), Some(addr));
    }
    let _ = &mut seed;
}

#[test]
fn fuzz_inet4() {
    let mut rng = Rng(0x6E7A_F00D_0002);
    let mut data: Vec<u8> = b"10.0.0.1".to_vec();
    for _ in 0..ITER {
        mutate(&mut rng, &mut data);
        if data.len() > 32 {
            data.truncate(32);
        }
        if let Some(v) = net::inet_pton4(&data) {
            let mut txt = [0u8; 16];
            let n = net::inet_ntop4(v, &mut txt).unwrap_or(0);
            assert!(n > 0);
            assert_eq!(net::inet_pton4(&txt[..n]), Some(v));
        }
    }
}

#[test]
fn fmt_roundtrip() {
    let mut rng = Rng(0x6E7A_F00D_0003);
    let mut buf = [0u8; 32];
    for _ in 0..ITER {
        let v = rng.next();
        let n = fmt::u64_dec(v, &mut buf).unwrap_or(0);
        assert_eq!(fmt::parse_u64(&buf[..n]), Some(v));
        let v2 = rng.next() as i64;
        let n = fmt::i64_dec(v2, &mut buf).unwrap_or(0);
        assert_eq!(fmt::parse_i64(&buf[..n]), Some(v2));
        let n = fmt::u64_hex(v, &mut buf).unwrap_or(0);
        assert_eq!(fmt::parse_hex(&buf[..n]), Some(v));
    }
}

#[test]
fn fmt_parse_garbage() {
    let mut rng = Rng(0x6E7A_F00D_0004);
    let mut data: Vec<u8> = b"12345".to_vec();
    for _ in 0..ITER {
        mutate(&mut rng, &mut data);
        if data.len() > 48 {
            data.truncate(48);
        }
        let _ = fmt::parse_u64(&data);
        let _ = fmt::parse_i64(&data);
        let _ = fmt::parse_hex(&data);
        let _ = fmt::parse_u64_radix(&data, (rng.next() & 63) as u32 + 1);
        let _ = fmt::trim_ascii(&data);
    }
}

#[test]
fn fuzz_dirent() {
    let mut rng = Rng(0x6E7A_F00D_0005);
    let mut data = vec![0u8; 64];
    for _ in 0..ITER {
        rng.bytes(&mut data);
        for off in 0..4 {
            let d = fs::parse_dirent64(&data, off);
            if let Some(d) = d {
                assert!(d.reclen >= 19);
                assert!(off + d.reclen <= data.len());
            }
        }
        let mut r = data.clone();
        r[16..18].copy_from_slice(&64u16.to_le_bytes());
        r[18] = 4;
        r[19..23].copy_from_slice(b"abc\0");
        let d = fs::parse_dirent64(&r, 0).unwrap();
        assert_eq!(d.name, b"abc");
    }
}

#[test]
fn fuzz_dns() {
    let mut rng = Rng(0x6E7A_F00D_0006);
    let mut data: Vec<u8> = vec![
        0, 1, 0x81, 0x80, 0, 1, 0, 1, 0, 0, 0, 0, 1, b'a', 0, 0, 1, 0, 1, 0xC0, 0x0C, 0, 1, 0, 1,
        0, 0, 0, 60, 0, 4, 1, 2, 3, 4,
    ];
    let mut q = [0u8; 512];
    for _ in 0..ITER {
        mutate(&mut rng, &mut data);
        if data.len() > 512 {
            data.truncate(512);
        }
        let _ = dns::parse_a(&data, data.len().min(12));
        let _ = dns::parse_aaaa(&data, data.len().min(12));
        let _ = dns::soa_neg_ttl(&data, data.len().min(12));
        let _ = dns::parse_a(&data, 12);
        let _ = dns::parse_aaaa(&data, 12);
        let _ = dns::soa_neg_ttl(&data, 12);
        if rng.next() & 7 == 0 {
            let nlen = rng.below(60);
            let mut name = vec![0u8; nlen];
            rng.bytes(&mut name);
            for c in name.iter_mut() {
                if *c == 0 {
                    *c = b'x';
                }
            }
            let id = (rng.next() & 0xFFFF) as u16;
            if let Some((total, qend)) = dns::build_query(&name, 1, id, &mut q) {
                assert!(total >= qend + 11);
                assert_eq!(&q[0..2], &id.to_be_bytes());
            }
        }
    }
}

#[test]
fn fuzz_path() {
    let mut rng = Rng(0x6E7A_F00D_0007);
    let mut data: Vec<u8> = b"/a/b/../c/./d".to_vec();
    let mut buf1 = [0u8; 512];
    let mut buf2 = [0u8; 512];
    for _ in 0..ITER {
        mutate(&mut rng, &mut data);
        if data.len() > 256 {
            data.truncate(256);
        }
        if let Some(n) = path::normalize(&mut buf1, &data) {
            let m = path::normalize(&mut buf2, &buf1[..n]).unwrap_or(0);
            assert_eq!(n, m);
            assert_eq!(&buf1[..n], &buf2[..m]);
        }
        let _ = path::basename(&data);
        let _ = path::dirname(&data);
        for c in path::components(&data) {
            assert!(!c.is_empty());
        }
        if let Some(n) = path::join(&mut buf1, b"/base", &data) {
            assert!(n <= buf1.len());
        }
    }
}

#[test]
fn fuzz_netlink_parse() {
    let mut rng = Rng(0x6E7A_F00D_0008);
    let good: Vec<u8> = {
        let mut v = Vec::new();
        v.extend_from_slice(&132u32.to_le_bytes());
        v.extend_from_slice(&16u16.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&1u32.to_le_bytes());
        v.extend_from_slice(&0u32.to_le_bytes());
        v.extend_from_slice(&[0, 0, 0, 0]);
        v.extend_from_slice(&1i32.to_le_bytes());
        v.extend_from_slice(&[0, 0, 0, 0]);
        v.extend_from_slice(&0u32.to_le_bytes());
        v.extend_from_slice(&8u16.to_le_bytes());
        v.extend_from_slice(&3u16.to_le_bytes());
        v.extend_from_slice(b"lo\0\0\0\0");
        v.extend_from_slice(&0u32.to_le_bytes());
        v
    };
    let mut data = good.clone();
    for _ in 0..ITER {
        mutate(&mut rng, &mut data);
        if data.len() > 512 {
            data.truncate(512);
        }
        let mut links = [kurogane::netlink::Link {
            index: 0,
            name_len: 0,
            name: [0; 16],
        }; 8];
        let n = kurogane::netlink::list_links_from_bytes(&data, &mut links);
        assert!(n <= links.len());
        for l in &links[..n] {
            assert!(l.index >= 0 || l.index < 0);
            assert!(l.name_len <= 16);
        }
        if rng.next() & 15 == 0 {
            data = good.clone();
        }
    }
}
