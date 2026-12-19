use kurogane::dns::{self, TYPE_A};
use kurogane::fmt;
use kurogane::fs;
use kurogane::net;
use kurogane::netlink::Link;
use kurogane::path;

#[test]
fn pure_fmt() {
    let mut b = [0u8; 32];
    assert_eq!(fmt::u64_dec(u64::MAX, &mut b), Some(20));
    assert_eq!(&b[..20], b"18446744073709551615");
    assert_eq!(fmt::i64_dec(i64::MIN, &mut b), Some(20));
    assert_eq!(fmt::u64_dec(1, &mut [0u8; 1][..]), Some(1));
    let mut tiny = [0u8; 2];
    assert_eq!(fmt::u64_dec(123, &mut tiny), None);
    assert_eq!(fmt::parse_u64_radix(b"z", 36), Some(35));
    assert_eq!(fmt::parse_u64_radix(b"18446744073709551616", 10), None);
    assert_eq!(fmt::parse_hex(b"0X10"), Some(16));
    assert_eq!(fmt::trim_ascii(b"\t x \r\n"), b"x");
}

#[test]
fn pure_path() {
    let mut buf = [0u8; 128];
    let n = path::normalize(&mut buf, b"/a/b/../c/./d").unwrap();
    assert_eq!(&buf[..n], b"/a/c/d");
    let n = path::normalize(&mut buf, b"a/../..").unwrap();
    assert_eq!(&buf[..n], b"..");
    let n = path::normalize(&mut buf, b"/..").unwrap();
    assert_eq!(&buf[..n], b"/");
    let n = path::normalize(&mut buf, b"//x///y/").unwrap();
    assert_eq!(&buf[..n], b"/x/y");
    let n = path::normalize(&mut buf, b"").unwrap();
    assert_eq!(&buf[..n], b".");
    assert_eq!(path::basename(b"/"), b"/");
    assert_eq!(path::basename(b"a/b/"), b"b");
    assert_eq!(path::dirname(b"/a"), b"/");
    let n = path::join(&mut buf, b"/var/log", b"x.log").unwrap();
    assert_eq!(&buf[..n], b"/var/log/x.log");
    let n = path::join(&mut buf, b"/var/log", b"/abs").unwrap();
    assert_eq!(&buf[..n], b"/abs");
    let mut got: Vec<&[u8]> = Vec::new();
    for c in path::components(b"/x/y/z") {
        got.push(c);
    }
    assert_eq!(got, vec![b"x" as &[u8], b"y", b"z"]);
}

#[test]
fn pure_inet6() {
    let mapped = net::inet_pton6(b"::ffff:10.0.0.1").unwrap();
    assert_eq!(mapped[10], 0xFF);
    assert_eq!(mapped[11], 0xFF);
    assert_eq!(mapped[12], 10);
    let mut txt = [0u8; 64];
    let n = net::inet_ntop6(&mapped, &mut txt).unwrap();
    assert_eq!(&txt[..n], b"::ffff:10.0.0.1");
    let a = net::inet_pton6(b"2001:db8::1").unwrap();
    let n = net::inet_ntop6(&a, &mut txt).unwrap();
    assert_eq!(&txt[..n], b"2001:db8::1");
    assert!(net::inet_pton6(b"1::2::3").is_none());
    assert!(net::inet_pton6(b"gg::1").is_none());
    assert!(net::inet_pton6(b"12345::").is_none());
    assert_eq!(net::inet_pton4(b"255.255.255.255"), Some(u32::MAX));
    assert!(net::inet_pton4(b"256.1.1.1").is_none());
    let mut t4 = [0u8; 16];
    let n = net::inet_ntop4(net::ipv4(1, 2, 3, 4), &mut t4).unwrap();
    assert_eq!(&t4[..n], b"1.2.3.4");
}

#[test]
fn pure_dns_query() {
    let mut q = [0u8; 512];
    let (total, qend) = dns::build_query(b"a.example", TYPE_A, 0x1234, &mut q).unwrap();
    assert_eq!(total, qend + 11);
    assert_eq!(&q[0..2], &0x1234u16.to_be_bytes());
    assert_eq!(q[12], 1);
    assert_eq!(q[qend - 5], 0);
    let opt = qend;
    assert_eq!(&q[opt + 1..opt + 3], &41u16.to_be_bytes());
    assert_eq!(&q[opt + 3..opt + 5], &1232u16.to_be_bytes());
    assert!(dns::build_query(b"", TYPE_A, 1, &mut q).is_none());
    let long = [b'a'; 254];
    assert!(dns::build_query(&long, TYPE_A, 1, &mut q).is_none());
}

#[test]
fn pure_dns_parse() {
    let mut resp = Vec::new();
    resp.extend_from_slice(&0x4242u16.to_be_bytes());
    resp.push(0x81);
    resp.push(0x80);
    resp.extend_from_slice(&1u16.to_be_bytes());
    resp.extend_from_slice(&1u16.to_be_bytes());
    resp.extend_from_slice(&0u16.to_be_bytes());
    resp.extend_from_slice(&0u16.to_be_bytes());
    resp.extend_from_slice(&[1, b'a', 7, b'e', b'x', b'a', b'm', b'p', b'l', b'e', 0]);
    resp.extend_from_slice(&1u16.to_be_bytes());
    resp.extend_from_slice(&1u16.to_be_bytes());
    resp.extend_from_slice(&[0xC0, 0x0C]);
    resp.extend_from_slice(&1u16.to_be_bytes());
    resp.extend_from_slice(&1u16.to_be_bytes());
    resp.extend_from_slice(&60u32.to_be_bytes());
    resp.extend_from_slice(&4u16.to_be_bytes());
    resp.extend_from_slice(&[203, 0, 113, 7]);
    let qend = 12 + 11 + 4;
    let (ip, ttl) = dns::parse_a(&resp, qend).unwrap();
    assert_eq!(ip, net::ipv4(203, 0, 113, 7));
    assert_eq!(ttl, 60);
    assert!(dns::parse_aaaa(&resp, qend).is_none());
    let rcode3 = {
        let mut r = resp.clone();
        r[3] = 0x83;
        r
    };
    assert!(dns::parse_a(&rcode3, qend).is_none());
    let truncated = &resp[..qend + 12];
    assert!(dns::parse_a(truncated, qend).is_none());
}

#[test]
fn pure_dirent() {
    let mut raw = [0u8; 64];
    raw[0..8].copy_from_slice(&999u64.to_le_bytes());
    raw[16..18].copy_from_slice(&24u16.to_le_bytes());
    raw[18] = 10;
    raw[19..23].copy_from_slice(b"lnk\0");
    let d = fs::parse_dirent64(&raw, 0).unwrap();
    assert_eq!(d.name, b"lnk");
    assert_eq!(d.dtype, 10);
    assert_eq!(d.ino, 999);
    assert!(fs::parse_dirent64(&raw, 48).is_none());
    let mut bad = raw;
    bad[16..18].copy_from_slice(&0u16.to_le_bytes());
    assert!(fs::parse_dirent64(&bad, 0).is_none());
}

#[test]
fn pure_netlink_parse() {
    let mut v = Vec::new();
    v.extend_from_slice(&40u32.to_le_bytes());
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
    let mut links = [Link {
        index: 0,
        name_len: 0,
        name: [0; 16],
    }; 4];
    let n = kurogane::netlink::list_links_from_bytes(&v, &mut links);
    assert_eq!(n, 1);
    assert_eq!(links[0].index, 1);
    assert_eq!(links[0].name_len, 2);
    let mut bad = v.clone();
    bad[0..4].copy_from_slice(&0u32.to_le_bytes());
    assert_eq!(
        kurogane::netlink::list_links_from_bytes(&bad, &mut links),
        0
    );
}
