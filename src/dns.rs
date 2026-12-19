use crate::io::{self, Fd};
use crate::net::{self, PollFd, Sockaddr, SockaddrIn};
use crate::sync::Mutex;
use crate::time;

const DNS_PORT: u16 = 53;
const QUERY_TIMEOUT_MS: i32 = 2000;
const TCP_TIMEOUT_MS: i32 = 3000;
const EDNS0_UDP_SIZE: u16 = 1232;
const DNS_MAX_TCP: usize = 2048;

pub const TYPE_A: u16 = 1;
pub const TYPE_AAAA: u16 = 28;
pub const TYPE_OPT: u16 = 41;

pub const NEG_TTL_DEFAULT: u32 = 60;
pub const TTL_MAX_SEC: u32 = 604800;

pub enum Resp {
    Pos([u8; 16], u32),
    Neg(u8, u32),
    NoResp,
}

pub enum Cached {
    V4(u32, u32),
    V6([u8; 16], u32),
    Neg(u8, u32),
}

fn trim(s: &[u8]) -> &[u8] {
    let mut a = 0;
    let mut b = s.len();
    while a < b && (s[a] == b' ' || s[a] == b'\t' || s[a] == b'\r') {
        a += 1;
    }
    while b > a && (s[b - 1] == b' ' || s[b - 1] == b'\t' || s[b - 1] == b'\r') {
        b -= 1;
    }
    &s[a..b]
}

fn scan_nameservers(buf: &[u8], out: &mut [u32]) -> usize {
    let mut i = 0;
    while i < buf.len() {
        let e = match buf[i..].iter().position(|&c| c == b'\n') {
            Some(p) => i + p,
            None => buf.len(),
        };
        let line = &buf[i..e];
        i = if e < buf.len() { e + 1 } else { buf.len() };
        if !line.starts_with(b"nameserver ") && !line.starts_with(b"nameserver\t") {
            continue;
        }
        let v = trim(&line[10..]);
        if v.is_empty() {
            continue;
        }
        if let Some(ip) = net::inet_pton4(v)
            && out.iter().position(|&x| x == ip).is_none()
            && let Some(slot) = out.iter_mut().find(|x| **x == 0)
        {
            *slot = ip;
        }
    }
    out.iter().position(|&x| x == 0).unwrap_or(out.len())
}

fn read_nameservers(path: &[u8], out: &mut [u32]) -> usize {
    let fd = match io::open(path, io::O_RDONLY, 0) {
        Ok(f) => f,
        Err(_) => return 0,
    };
    let mut buf = [0u8; 2048];
    let mut tot = 0;
    loop {
        if tot >= buf.len() {
            break;
        }
        match io::read(fd, &mut buf[tot..]) {
            Ok(0) => break,
            Ok(n) => tot += n,
            Err(e) if e.0 == 4 => continue,
            Err(_) => break,
        }
    }
    let _ = io::close(fd);
    scan_nameservers(&buf[..tot], out)
}

pub fn nameserver4(out: &mut [u32]) -> usize {
    let n = read_nameservers(b"/etc/resolv.conf\0", out);
    if n < out.len() {
        read_nameservers(b"/proc/net/pnp\0", &mut out[n..]) + n
    } else {
        n
    }
}

pub fn pnp_nameserver4(out: &mut [u32]) -> usize {
    read_nameservers(b"/proc/net/pnp\0", out)
}

fn query_id() -> u16 {
    let mut b = [0u8; 2];
    let _ = crate::rand::getrandom(&mut b, 0);
    u16::from_be_bytes(b)
}

pub fn now_ms() -> u64 {
    match time::clock_gettime(time::CLOCK_MONOTONIC) {
        Ok(t) => t.sec as u64 * 1000 + t.nsec as u64 / 1_000_000,
        Err(_) => 0,
    }
}

pub fn build_query(
    name: &[u8],
    qtype: u16,
    id: u16,
    buf: &mut [u8; 512],
) -> Option<(usize, usize)> {
    if name.is_empty() || name.len() > 253 {
        return None;
    }
    buf[0..2].copy_from_slice(&id.to_be_bytes());
    buf[2] = 0x01;
    buf[3] = 0x00;
    buf[4] = 0;
    buf[5] = 1;
    buf[6..12].fill(0);
    let mut n = 12usize;
    let mut start = 0usize;
    for i in 0..=name.len() {
        if i == name.len() || name[i] == b'.' {
            let lbl = &name[start..i];
            start = i + 1;
            if lbl.is_empty() {
                continue;
            }
            if lbl.len() > 63 || n + 1 + lbl.len() + 4 > buf.len() {
                return None;
            }
            buf[n] = lbl.len() as u8;
            n += 1;
            buf[n..n + lbl.len()].copy_from_slice(lbl);
            n += lbl.len();
        }
    }
    if n + 5 > buf.len() {
        return None;
    }
    buf[n] = 0;
    n += 1;
    buf[n..n + 2].copy_from_slice(&qtype.to_be_bytes());
    n += 2;
    buf[n..n + 2].copy_from_slice(&1u16.to_be_bytes());
    n += 2;
    let qend = n;
    if n + 11 > buf.len() {
        return None;
    }
    buf[n] = 0;
    n += 1;
    buf[n..n + 2].copy_from_slice(&TYPE_OPT.to_be_bytes());
    n += 2;
    buf[n..n + 2].copy_from_slice(&EDNS0_UDP_SIZE.to_be_bytes());
    n += 2;
    buf[n..n + 4].copy_from_slice(&0u32.to_be_bytes());
    n += 4;
    buf[n..n + 2].copy_from_slice(&0u16.to_be_bytes());
    n += 2;
    Some((n, qend))
}

fn skip_name(buf: &[u8], mut i: usize) -> Option<usize> {
    let mut hops = 0;
    loop {
        if i >= buf.len() || hops > 32 {
            return None;
        }
        let b = buf[i];
        if b & 0xC0 == 0xC0 {
            return Some(i + 2);
        }
        if b == 0 {
            return Some(i + 1);
        }
        i += 1 + b as usize;
        hops += 1;
    }
}

fn parse_addr(buf: &[u8], qlen: usize, qtype: u16) -> Option<([u8; 16], u32)> {
    if qlen < 12 || qlen > buf.len() || buf[3] & 0x0F != 0 {
        return None;
    }
    let want = match qtype {
        TYPE_A => 4,
        TYPE_AAAA => 16,
        _ => return None,
    };
    let ancount = u16::from_be_bytes([buf[6], buf[7]]) as usize;
    let mut i = qlen;
    for _ in 0..ancount {
        i = skip_name(buf, i)?;
        if i + 10 > buf.len() {
            return None;
        }
        let ty = u16::from_be_bytes([buf[i], buf[i + 1]]);
        let ttl = u32::from_be_bytes([buf[i + 4], buf[i + 5], buf[i + 6], buf[i + 7]]);
        let rdlen = u16::from_be_bytes([buf[i + 8], buf[i + 9]]) as usize;
        let rdata = i + 10;
        if ty == qtype && rdlen == want && rdata + want <= buf.len() {
            let mut a = [0u8; 16];
            a[..want].copy_from_slice(&buf[rdata..rdata + want]);
            return Some((a, ttl));
        }
        i = rdata + rdlen;
    }
    None
}

pub fn parse_a(buf: &[u8], qlen: usize) -> Option<(u32, u32)> {
    parse_addr(buf, qlen, TYPE_A).map(|(a, ttl)| (net::ipv4(a[0], a[1], a[2], a[3]), ttl))
}

pub fn parse_aaaa(buf: &[u8], qlen: usize) -> Option<([u8; 16], u32)> {
    parse_addr(buf, qlen, TYPE_AAAA)
}

fn skip_rrs(buf: &[u8], mut i: usize, count: usize) -> Option<usize> {
    for _ in 0..count {
        i = skip_name(buf, i)?;
        if i + 10 > buf.len() {
            return None;
        }
        let rdlen = u16::from_be_bytes([buf[i + 8], buf[i + 9]]) as usize;
        i += 10 + rdlen;
        if i > buf.len() {
            return None;
        }
    }
    Some(i)
}

pub fn soa_neg_ttl(buf: &[u8], qlen: usize) -> Option<u32> {
    if qlen < 12 || qlen > buf.len() {
        return None;
    }
    let an = u16::from_be_bytes([buf[6], buf[7]]) as usize;
    let ns = u16::from_be_bytes([buf[8], buf[9]]) as usize;
    let mut i = skip_rrs(buf, qlen, an)?;
    for _ in 0..ns {
        i = skip_name(buf, i)?;
        if i + 10 > buf.len() {
            return None;
        }
        let ty = u16::from_be_bytes([buf[i], buf[i + 1]]);
        let rdlen = u16::from_be_bytes([buf[i + 8], buf[i + 9]]) as usize;
        let rdata = i + 10;
        if ty == 6 && rdlen >= 20 && rdata + rdlen <= buf.len() {
            let p = skip_name(buf, rdata)?;
            let p = skip_name(buf, p)?;
            if p + 20 <= rdata + rdlen {
                return Some(u32::from_be_bytes([
                    buf[p + 16],
                    buf[p + 17],
                    buf[p + 18],
                    buf[p + 19],
                ]));
            }
            return None;
        }
        i = rdata + rdlen;
    }
    None
}

fn classify(buf: &[u8], qend: usize, n: usize, qtype: u16) -> Resp {
    if n < 12 || qend < 12 || qend > n {
        return Resp::NoResp;
    }
    let rcode = buf[3] & 0x0F;
    let ancount = u16::from_be_bytes([buf[6], buf[7]]) as usize;
    if rcode == 3 {
        let ttl = soa_neg_ttl(buf, qend).unwrap_or(NEG_TTL_DEFAULT);
        return Resp::Neg(3, ttl);
    }
    if rcode != 0 {
        return Resp::NoResp;
    }
    if ancount > 0
        && let Some(v) = parse_addr(buf, qend, qtype)
    {
        return Resp::Pos(v.0, v.1);
    }
    let ttl = soa_neg_ttl(buf, qend).unwrap_or(NEG_TTL_DEFAULT);
    Resp::Neg(0, ttl)
}

pub fn query_rr(name: &[u8], qtype: u16, ns: u32, port: u16) -> Resp {
    let s = match net::socket(net::AF_INET as u32, net::SOCK_DGRAM, 0) {
        Ok(f) => f,
        Err(_) => return Resp::NoResp,
    };
    let r = query_udp_on(s, name, qtype, ns, port);
    let _ = io::close(s);
    r
}

fn query_udp_on(s: Fd, name: &[u8], qtype: u16, ns: u32, port: u16) -> Resp {
    let sa = SockaddrIn::new(0, 0);
    let p = &sa as *const SockaddrIn as *const Sockaddr;
    if net::bind(s, p, Sockaddr::IN_LEN).is_err() {
        return Resp::NoResp;
    }
    let id = query_id();
    let mut q = [0u8; 512];
    let (qlen, qend) = match build_query(name, qtype, id, &mut q) {
        Some(v) => v,
        None => return Resp::NoResp,
    };
    let dst = SockaddrIn::new(net::htons(port), ns.to_be());
    let dp = &dst as *const SockaddrIn as *const Sockaddr;
    if net::sendto(s, &q[..qlen], 0, dp, Sockaddr::IN_LEN).is_err() {
        return Resp::NoResp;
    }
    let mut pfd = [PollFd {
        fd: s.0,
        events: net::POLLIN,
        revents: 0,
    }];
    let r = match net::poll(&mut pfd, QUERY_TIMEOUT_MS) {
        Ok(v) => v,
        Err(_) => return Resp::NoResp,
    };
    if r == 0 {
        return Resp::NoResp;
    }
    let mut buf = [0u8; 512];
    let mut from = Sockaddr::zero();
    let mut fromlen: u32 = Sockaddr::IN_LEN;
    let n = match net::recvfrom(s, &mut buf, 0, &mut from, &mut fromlen) {
        Ok(v) if v <= 512 => v,
        _ => return Resp::NoResp,
    };
    if n >= 2 && buf[2] & 0x02 != 0 {
        return query_tcp(name, qtype, id, ns, port);
    }
    if n >= 2 && buf[0..2] != id.to_be_bytes() {
        return Resp::NoResp;
    }
    classify(&buf, qend, n, qtype)
}

fn tcp_read_exact(s: Fd, buf: &mut [u8]) -> Result<(), ()> {
    let mut tot = 0;
    while tot < buf.len() {
        let mut pfd = [PollFd {
            fd: s.0,
            events: net::POLLIN,
            revents: 0,
        }];
        match net::poll(&mut pfd, TCP_TIMEOUT_MS) {
            Ok(0) | Err(_) => return Err(()),
            Ok(_) => {}
        }
        match io::read(s, &mut buf[tot..]) {
            Ok(0) => return Err(()),
            Ok(k) => tot += k,
            Err(e) if e.0 == 4 => continue,
            Err(_) => return Err(()),
        }
    }
    Ok(())
}

pub fn query_tcp(name: &[u8], qtype: u16, id: u16, ns: u32, port: u16) -> Resp {
    let s = match net::socket(net::AF_INET as u32, net::SOCK_STREAM, 0) {
        Ok(f) => f,
        Err(_) => return Resp::NoResp,
    };
    let r = query_tcp_on(s, name, qtype, id, ns, port);
    let _ = io::close(s);
    r
}

fn query_tcp_on(s: Fd, name: &[u8], qtype: u16, id: u16, ns: u32, port: u16) -> Resp {
    let dst = SockaddrIn::new(net::htons(port), ns.to_be());
    if net::connect_in(s, &dst).is_err() {
        return Resp::NoResp;
    }
    let mut q = [0u8; 512];
    let (qlen, qend) = match build_query(name, qtype, id, &mut q) {
        Some(v) => v,
        None => return Resp::NoResp,
    };
    if qlen > DNS_MAX_TCP || qlen + 2 > 516 {
        return Resp::NoResp;
    }
    let mut frame = [0u8; 514];
    frame[0..2].copy_from_slice(&(qlen as u16).to_be_bytes());
    frame[2..2 + qlen].copy_from_slice(&q[..qlen]);
    if io::write_all(s, &frame[..2 + qlen]).is_err() {
        return Resp::NoResp;
    }
    let mut hdr = [0u8; 2];
    if tcp_read_exact(s, &mut hdr).is_err() {
        return Resp::NoResp;
    }
    let rlen = u16::from_be_bytes(hdr) as usize;
    if rlen == 0 || rlen > DNS_MAX_TCP {
        return Resp::NoResp;
    }
    let mut buf = [0u8; DNS_MAX_TCP];
    if tcp_read_exact(s, &mut buf[..rlen]).is_err() {
        return Resp::NoResp;
    }
    if buf[0..2] != id.to_be_bytes() {
        return Resp::NoResp;
    }
    classify(&buf, qend, rlen, qtype)
}

const CACHE_SLOTS: usize = 16;
const CACHE_NAME_MAX: usize = 100;

#[derive(Clone, Copy)]
struct CacheEntry {
    used: u8,
    qtype: u16,
    name_len: usize,
    name: [u8; CACHE_NAME_MAX],
    ip: [u8; 16],
    rcode: u8,
    expire_ms: u64,
}

impl CacheEntry {
    const fn empty() -> CacheEntry {
        CacheEntry {
            used: 0,
            qtype: 0,
            name_len: 0,
            name: [0; CACHE_NAME_MAX],
            ip: [0; 16],
            rcode: 0,
            expire_ms: 0,
        }
    }
}

pub struct Cache {
    slots: [CacheEntry; CACHE_SLOTS],
}

pub static CACHE: Mutex<Cache> = Mutex::new(Cache {
    slots: [CacheEntry::empty(); CACHE_SLOTS],
});

fn key_eq(name: &[u8], qtype: u16, e: &CacheEntry) -> bool {
    e.used == 1 && e.qtype == qtype && e.name_len == name.len() && &e.name[..e.name_len] == name
}

pub fn cache_lookup(name: &[u8], qtype: u16) -> Option<Cached> {
    if name.len() > CACHE_NAME_MAX {
        return None;
    }
    let now = now_ms();
    let mut c = CACHE.lock();
    let mut hit = None;
    for e in c.slots.iter_mut() {
        if key_eq(name, qtype, e) {
            if now >= e.expire_ms {
                e.used = 0;
                return None;
            }
            let left = (e.expire_ms - now) as u32;
            hit = if e.rcode != 0 {
                Some(Cached::Neg(e.rcode, left))
            } else if e.qtype == TYPE_A {
                let v = net::ipv4(e.ip[0], e.ip[1], e.ip[2], e.ip[3]);
                Some(Cached::V4(v, left))
            } else if e.qtype == TYPE_AAAA {
                let mut a = [0u8; 16];
                a.copy_from_slice(&e.ip);
                Some(Cached::V6(a, left))
            } else {
                None
            };
            break;
        }
    }
    hit
}

pub fn cache_put(name: &[u8], qtype: u16, r: &Resp) {
    let (ip, rcode, ttl) = match r {
        Resp::Pos(a, ttl) => (*a, 0u8, *ttl),
        Resp::Neg(rc, ttl) => ([0u8; 16], *rc, *ttl),
        Resp::NoResp => return,
    };
    if name.len() > CACHE_NAME_MAX {
        return;
    }
    let now = now_ms();
    let expire = now + (ttl.min(TTL_MAX_SEC)) as u64 * 1000;
    let mut c = CACHE.lock();
    let mut slot: Option<&mut CacheEntry> = None;
    for e in c.slots.iter_mut() {
        if key_eq(name, qtype, e) {
            slot = Some(e);
            break;
        }
        if e.used == 0 {
            slot = Some(e);
        }
    }
    let e = match slot {
        Some(e) => e,
        None => {
            let mut oldest = 0usize;
            for i in 1..c.slots.len() {
                if c.slots[i].expire_ms < c.slots[oldest].expire_ms {
                    oldest = i;
                }
            }
            &mut c.slots[oldest]
        }
    };
    e.used = 1;
    e.qtype = qtype;
    e.name_len = name.len();
    e.name[..name.len()].copy_from_slice(name);
    e.ip = ip;
    e.rcode = rcode;
    e.expire_ms = expire;
}

pub fn cache_clear() {
    let mut c = CACHE.lock();
    for e in c.slots.iter_mut() {
        e.used = 0;
        e.expire_ms = 0;
    }
}

pub fn query4_ttl(name: &[u8], ns: u32, port: u16) -> Option<(u32, u32)> {
    match query_rr(name, TYPE_A, ns, port) {
        Resp::Pos(a, ttl) => Some((net::ipv4(a[0], a[1], a[2], a[3]), ttl)),
        _ => None,
    }
}

pub fn query6_ttl(name: &[u8], ns: u32, port: u16) -> Option<([u8; 16], u32)> {
    match query_rr(name, TYPE_AAAA, ns, port) {
        Resp::Pos(a, ttl) => Some((a, ttl)),
        _ => None,
    }
}

pub fn query4(name: &[u8], ns: u32, port: u16) -> Option<u32> {
    query4_ttl(name, ns, port).map(|(ip, _)| ip)
}

pub fn resolve4(name: &[u8]) -> Option<u32> {
    if let Some(a) = net::inet_pton4(name) {
        return Some(a);
    }
    match cache_lookup(name, TYPE_A) {
        Some(Cached::V4(ip, _)) => return Some(ip),
        Some(Cached::Neg(..)) => return None,
        _ => {}
    }
    let mut nss = [0u32; 4];
    let n = nameserver4(&mut nss);
    for &ns in &nss[..n] {
        let r = query_rr(name, TYPE_A, ns, DNS_PORT);
        match &r {
            Resp::Pos(..) | Resp::Neg(..) => {
                cache_put(name, TYPE_A, &r);
                if let Resp::Pos(a, _) = r {
                    return Some(net::ipv4(a[0], a[1], a[2], a[3]));
                }
                return None;
            }
            Resp::NoResp => continue,
        }
    }
    None
}
