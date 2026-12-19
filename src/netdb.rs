use crate::dns;
use crate::fmt;
use crate::net;
use core::sync::atomic::{AtomicU32, Ordering};

pub const EAI_NONAME: i32 = -2;
pub const EAI_SERVICE: i32 = -8;
pub const EAI_FAIL: i32 = -4;
pub const EAI_FAMILY: i32 = -5;
pub const EAI_MEMORY: i32 = -10;
pub const EAI_BADFLAGS: i32 = -1;

pub const AI_PASSIVE: i32 = 0x1;
pub const AI_CANONNAME: i32 = 0x2;
pub const AI_NUMERICHOST: i32 = 0x4;
pub const AI_NUMERICSERV: i32 = 0x8;
pub const AI_ADDRCONFIG: i32 = 0x20;

pub const AF_UNSPEC: i32 = 0;
pub const AF_INET: i32 = 2;
pub const AF_INET6: i32 = 10;
pub const AF_UNIX: i32 = 1;

pub const SOCK_STREAM: i32 = 1;
pub const SOCK_DGRAM: i32 = 2;

pub const IPPROTO_TCP: i32 = 6;
pub const IPPROTO_UDP: i32 = 17;

pub const NI_NUMERICHOST: i32 = 1;
pub const NI_NUMERICSERV: i32 = 2;

pub const MAX_ADDRS: usize = 8;
pub const CANON_MAX: usize = 64;

#[derive(Clone, Copy)]
pub struct Addrinfo {
    pub flags: i32,
    pub family: i32,
    pub socktype: i32,
    pub protocol: i32,
    pub port: u16,
    pub v4: u32,
    pub v6: [u8; 16],
    pub canon_len: usize,
    pub canon: [u8; CANON_MAX],
}

impl Addrinfo {
    pub fn canon(&self) -> &[u8] {
        &self.canon[..self.canon_len]
    }
}

#[derive(Clone, Copy)]
pub struct Hints {
    pub family: i32,
    pub socktype: i32,
    pub protocol: i32,
    pub flags: i32,
}

impl Default for Hints {
    fn default() -> Hints {
        Hints::new()
    }
}

impl Hints {
    pub const fn new() -> Hints {
        Hints {
            family: AF_UNSPEC,
            socktype: 0,
            protocol: 0,
            flags: 0,
        }
    }
}

pub struct AddrList {
    pub n: usize,
    pub items: [Addrinfo; MAX_ADDRS],
}

impl AddrList {
    pub fn iter(&self) -> impl Iterator<Item = &Addrinfo> {
        self.items[..self.n].iter()
    }
}

pub fn getaddrinfo(node: &[u8], service: &[u8], hints: Option<&Hints>) -> Result<AddrList, i32> {
    let h = hints.copied().unwrap_or(Hints::new());
    if h.family != AF_UNSPEC && h.family != AF_INET && h.family != AF_INET6 {
        return Err(EAI_FAMILY);
    }
    if (h.flags & !(AI_PASSIVE | AI_CANONNAME | AI_NUMERICHOST | AI_NUMERICSERV | AI_ADDRCONFIG))
        != 0
    {
        return Err(EAI_BADFLAGS);
    }
    let port = service_port(service, h.flags & AI_NUMERICSERV != 0)?;
    let mut out = AddrList {
        n: 0,
        items: [EMPTY_AI; MAX_ADDRS],
    };
    let passive = h.flags & AI_PASSIVE != 0;
    let node_empty = node.is_empty() || (node.len() == 1 && node[0] == b'*');
    if node_empty {
        let make = |out: &mut AddrList, family: i32| {
            let mut ai = EMPTY_AI;
            ai.family = family;
            ai.port = port;
            ai.socktype = h.socktype;
            ai.protocol = h.protocol;
            ai.flags = h.flags;
            if family == AF_INET {
                ai.v4 = if passive {
                    0
                } else {
                    u32::from_be_bytes([127, 0, 0, 1])
                };
            }
            out.items[out.n] = ai;
            out.n += 1;
        };
        if h.family == AF_UNSPEC || h.family == AF_INET {
            make(&mut out, AF_INET);
        }
        if h.family == AF_UNSPEC || h.family == AF_INET6 {
            make(&mut out, AF_INET6);
        }
        return Ok(out);
    }
    if let Some(v) = net::inet_pton4(node) {
        if h.family == AF_UNSPEC || h.family == AF_INET {
            let mut ai = EMPTY_AI;
            ai.family = AF_INET;
            ai.port = port;
            ai.socktype = h.socktype;
            ai.protocol = h.protocol;
            ai.flags = h.flags | AI_NUMERICHOST;
            ai.v4 = v;
            out.items[out.n] = ai;
            out.n += 1;
        }
        return Ok(out);
    }
    if let Some(v) = net::inet_pton6(node) {
        if h.family == AF_UNSPEC || h.family == AF_INET6 {
            let mut ai = EMPTY_AI;
            ai.family = AF_INET6;
            ai.port = port;
            ai.socktype = h.socktype;
            ai.protocol = h.protocol;
            ai.flags = h.flags | AI_NUMERICHOST;
            ai.v6 = v;
            out.items[out.n] = ai;
            out.n += 1;
        }
        return Ok(out);
    }
    if h.flags & AI_NUMERICHOST != 0 {
        return Err(EAI_NONAME);
    }
    if h.family == AF_INET || h.family == AF_UNSPEC {
        let hit = hosts_lookup4(node);
        let resolved = match hit {
            Some((name, v)) => Some((name, v)),
            None => dns::resolve4(node).map(|v| (node, v)),
        };
        if let Some((name, v)) = resolved {
            let mut ai = EMPTY_AI;
            ai.family = AF_INET;
            ai.port = port;
            ai.socktype = h.socktype;
            ai.protocol = h.protocol;
            ai.flags = h.flags;
            ai.v4 = v;
            if h.flags & AI_CANONNAME != 0 {
                set_canon(&mut ai, name);
            }
            out.items[out.n] = ai;
            out.n += 1;
        }
    }
    if out.n == 0 {
        return Err(EAI_NONAME);
    }
    Ok(out)
}

const EMPTY_AI: Addrinfo = Addrinfo {
    flags: 0,
    family: 0,
    socktype: 0,
    protocol: 0,
    port: 0,
    v4: 0,
    v6: [0; 16],
    canon_len: 0,
    canon: [0; CANON_MAX],
};

fn set_canon(ai: &mut Addrinfo, name: &[u8]) {
    let n = name.len().min(CANON_MAX);
    ai.canon_len = n;
    ai.canon[..n].copy_from_slice(&name[..n]);
}

fn hosts_lookup4(name: &[u8]) -> Option<(&'static [u8], u32)> {
    static NAMES: [(&[u8], &[u8], u32); 2] = [
        (b"localhost", b"127.0.0.1", 0x7f00_0001),
        (b"localhost.localdomain", b"127.0.0.1", 0x7f00_0001),
    ];
    for (n, _ip, v) in NAMES.iter() {
        if n == &name {
            return Some((n, *v));
        }
    }
    None
}

pub fn service_port(service: &[u8], numeric_only: bool) -> Result<u16, i32> {
    if service.is_empty() {
        return Ok(0);
    }
    if let Some(v) = fmt::parse_u64(service) {
        if v > 65535 {
            return Err(EAI_SERVICE);
        }
        return Ok(v as u16);
    }
    if numeric_only {
        return Err(EAI_SERVICE);
    }
    if service.eq_ignore_ascii_case(b"http") {
        return Ok(80);
    }
    if service.eq_ignore_ascii_case(b"https") {
        return Ok(443);
    }
    if service.eq_ignore_ascii_case(b"ssh") {
        return Ok(22);
    }
    if service.eq_ignore_ascii_case(b"domain") {
        return Ok(53);
    }
    Err(EAI_SERVICE)
}

pub fn getnameinfo(
    family: i32,
    v4: u32,
    v6: &[u8; 16],
    port: u16,
    host: &mut [u8],
    serv: Option<&mut [u8]>,
    flags: i32,
) -> Result<(usize, usize), i32> {
    let hl = match family {
        AF_INET => net::inet_ntop4(v4, host)
            .ok_or(EAI_FAIL)?
            .min(host.len().saturating_sub(1)),
        AF_INET6 => net::inet_ntop6(v6, host)
            .ok_or(EAI_FAIL)?
            .min(host.len().saturating_sub(1)),
        _ => return Err(EAI_FAMILY),
    };
    host[hl] = 0;
    let mut sl = 0usize;
    if let Some(s) = serv {
        if flags & NI_NUMERICSERV == 0 && port_name(port).is_some() {
            let name = port_name(port).unwrap();
            sl = name.len().min(s.len() - 1);
            s[..sl].copy_from_slice(&name[..sl]);
            s[sl] = 0;
            return Ok((hl, sl));
        }
        let mut tmp = [0u8; 8];
        let n = fmt::u64_dec(port as u64, &mut tmp).unwrap_or(0);
        sl = n.min(s.len() - 1);
        s[..sl].copy_from_slice(&tmp[..sl]);
        s[sl] = 0;
    }
    Ok((hl, sl))
}

fn port_name(port: u16) -> Option<&'static [u8]> {
    match port {
        80 => Some(b"http"),
        443 => Some(b"https"),
        22 => Some(b"ssh"),
        53 => Some(b"domain"),
        _ => None,
    }
}

pub static RESOLVED_COUNT: AtomicU32 = AtomicU32::new(0);

pub fn record_lookup() {
    RESOLVED_COUNT.fetch_add(1, Ordering::Relaxed);
}
