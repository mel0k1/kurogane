use crate::errno::Errno;
use crate::io::Fd;
use crate::sys::{self, nr};

pub const AF_UNIX: u16 = 1;
pub const AF_INET: u16 = 2;
pub const AF_INET6: u16 = 10;
pub const AF_NETLINK: u16 = 16;

pub const SOCK_STREAM: u32 = 1;
pub const SOCK_DGRAM: u32 = 2;
pub const SOCK_RAW: u32 = 3;
pub const SOCK_SEQPACKET: u32 = 5;
pub const SOCK_NONBLOCK: u32 = 0o4000;
pub const SOCK_CLOEXEC: u32 = 0o2000000;

pub const MSG_OOB: u32 = 1;
pub const MSG_PEEK: u32 = 2;
pub const MSG_DONTROUTE: u32 = 4;
pub const MSG_TRUNC: u32 = 0x20;
pub const MSG_DONTWAIT: u32 = 0x40;
pub const MSG_EOR: u32 = 0x80;
pub const MSG_WAITALL: u32 = 0x100;
pub const MSG_NOSIGNAL: u32 = 0x4000;

pub const SOL_SOCKET: i32 = 1;
pub const SO_REUSEADDR: i32 = 2;
pub const SO_TYPE: i32 = 3;
pub const SO_ERROR: i32 = 4;
pub const SO_BROADCAST: i32 = 6;
pub const SO_SNDBUF: i32 = 7;
pub const SO_RCVBUF: i32 = 8;
pub const SO_KEEPALIVE: i32 = 9;
pub const SO_LINGER: i32 = 13;
pub const SO_PASSCRED: i32 = 16;
pub const SO_PEERCRED: i32 = 17;
pub const SO_RCVTIMEO: i32 = 20;
pub const SO_SNDTIMEO: i32 = 21;
pub const SO_ACCEPTCONN: i32 = 30;
pub const SO_PROTOCOL: i32 = 38;
pub const SO_DOMAIN: i32 = 39;

pub const SHUT_RD: i32 = 0;
pub const SHUT_WR: i32 = 1;
pub const SHUT_RDWR: i32 = 2;

pub const IPPROTO_IP: u32 = 0;
pub const IPPROTO_TCP: u32 = 6;
pub const IPPROTO_UDP: u32 = 17;
pub const IPPROTO_ICMP: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Sockaddr {
    pub family: u16,
    pub data: [u8; 14],
}

impl Sockaddr {
    pub const fn zero() -> Sockaddr {
        Sockaddr {
            family: 0,
            data: [0; 14],
        }
    }

    pub const UNIX_LEN: u32 = 110;
    pub const IN_LEN: u32 = 16;
    pub const IN6_LEN: u32 = 28;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SockaddrIn {
    pub family: u16,
    pub port: u16,
    pub addr: u32,
    pub zero: [u8; 8],
}

impl SockaddrIn {
    pub const fn zeroed() -> SockaddrIn {
        SockaddrIn {
            family: AF_INET,
            port: 0,
            addr: 0,
            zero: [0; 8],
        }
    }

    pub fn new(port_be: u16, addr_be: u32) -> SockaddrIn {
        SockaddrIn {
            family: AF_INET,
            port: port_be,
            addr: addr_be,
            zero: [0; 8],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SockaddrIn6 {
    pub family: u16,
    pub port: u16,
    pub flowinfo: u32,
    pub addr: [u8; 16],
    pub scope: u32,
}

impl SockaddrIn6 {
    pub const fn zeroed() -> SockaddrIn6 {
        SockaddrIn6 {
            family: AF_INET6,
            port: 0,
            flowinfo: 0,
            addr: [0; 16],
            scope: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SockaddrUn {
    pub family: u16,
    pub path: [u8; 108],
}

impl SockaddrUn {
    pub fn new(path: &[u8]) -> SockaddrUn {
        let mut u = SockaddrUn {
            family: AF_UNIX,
            path: [0; 108],
        };
        let l = path.len().min(107);
        u.path[..l].copy_from_slice(&path[..l]);
        u
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Iovec {
    pub base: *mut u8,
    pub len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Msghdr {
    pub name: *mut Sockaddr,
    pub namelen: u32,
    pub pad0: u32,
    pub iov: *mut Iovec,
    pub iovlen: usize,
    pub control: *mut u8,
    pub controllen: usize,
    pub flags: i32,
    pub pad1: u32,
}

impl Msghdr {
    pub const fn zeroed() -> Msghdr {
        Msghdr {
            name: core::ptr::null_mut(),
            namelen: 0,
            pad0: 0,
            iov: core::ptr::null_mut(),
            iovlen: 0,
            control: core::ptr::null_mut(),
            controllen: 0,
            flags: 0,
            pad1: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Cmsghdr {
    pub len: usize,
    pub level: i32,
    pub ty: i32,
}

pub fn socket(domain: u32, ty: u32, proto: u32) -> Result<Fd, Errno> {
    let ret = unsafe { sys::syscall3(nr::SOCKET, domain as usize, ty as usize, proto as usize) };
    sys::cvt(ret).map(|v| Fd(v as i32))
}

pub fn socketpair(domain: u32, ty: u32, proto: u32, fds: &mut [i32; 2]) -> Result<(), Errno> {
    let ret = unsafe {
        sys::syscall4(
            nr::SOCKETPAIR,
            domain as usize,
            ty as usize,
            proto as usize,
            fds.as_mut_ptr() as usize,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn bind(fd: Fd, addr: *const Sockaddr, len: u32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall3(nr::BIND, fd.0 as usize, addr as usize, len as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn listen(fd: Fd, backlog: i32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall2(nr::LISTEN, fd.0 as usize, backlog as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn accept(fd: Fd, addr: *mut Sockaddr, len: *mut u32) -> Result<Fd, Errno> {
    let ret = unsafe { sys::syscall3(nr::ACCEPT, fd.0 as usize, addr as usize, len as usize) };
    sys::cvt(ret).map(|v| Fd(v as i32))
}

pub fn accept4(fd: Fd, addr: *mut Sockaddr, len: *mut u32, flags: u32) -> Result<Fd, Errno> {
    let ret = unsafe {
        sys::syscall4(
            nr::ACCEPT4,
            fd.0 as usize,
            addr as usize,
            len as usize,
            flags as usize,
        )
    };
    sys::cvt(ret).map(|v| Fd(v as i32))
}

pub fn connect(fd: Fd, addr: *const Sockaddr, len: u32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall3(nr::CONNECT, fd.0 as usize, addr as usize, len as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn send(fd: Fd, buf: &[u8], flags: u32) -> Result<usize, Errno> {
    let ret = unsafe {
        sys::syscall6(
            nr::SENDTO,
            fd.0 as usize,
            buf.as_ptr() as usize,
            buf.len(),
            flags as usize,
            0,
            0,
        )
    };
    sys::cvt(ret)
}

pub fn recv(fd: Fd, buf: &mut [u8], flags: u32) -> Result<usize, Errno> {
    let ret = unsafe {
        sys::syscall6(
            nr::RECVFROM,
            fd.0 as usize,
            buf.as_mut_ptr() as usize,
            buf.len(),
            flags as usize,
            0,
            0,
        )
    };
    sys::cvt(ret)
}

pub fn sendto(
    fd: Fd,
    buf: &[u8],
    flags: u32,
    addr: *const Sockaddr,
    len: u32,
) -> Result<usize, Errno> {
    let ret = unsafe {
        sys::syscall6(
            nr::SENDTO,
            fd.0 as usize,
            buf.as_ptr() as usize,
            buf.len(),
            flags as usize,
            addr as usize,
            len as usize,
        )
    };
    sys::cvt(ret)
}

pub fn recvfrom(
    fd: Fd,
    buf: &mut [u8],
    flags: u32,
    from: *mut Sockaddr,
    fromlen: *mut u32,
) -> Result<usize, Errno> {
    let ret = unsafe {
        sys::syscall6(
            nr::RECVFROM,
            fd.0 as usize,
            buf.as_mut_ptr() as usize,
            buf.len(),
            flags as usize,
            from as usize,
            fromlen as usize,
        )
    };
    sys::cvt(ret)
}

pub fn shutdown(fd: Fd, how: i32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall2(nr::SHUTDOWN, fd.0 as usize, how as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn getsockname(fd: Fd, addr: *mut Sockaddr, len: *mut u32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall3(nr::GETSOCKNAME, fd.0 as usize, addr as usize, len as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn getpeername(fd: Fd, addr: *mut Sockaddr, len: *mut u32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall3(nr::GETPEERNAME, fd.0 as usize, addr as usize, len as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn setsockopt(fd: Fd, level: i32, opt: i32, val: *const u8, len: u32) -> Result<(), Errno> {
    let ret = unsafe {
        sys::syscall5(
            nr::SETSOCKOPT,
            fd.0 as usize,
            level as usize,
            opt as usize,
            val as usize,
            len as usize,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn getsockopt(fd: Fd, level: i32, opt: i32, val: *mut u8, len: *mut u32) -> Result<(), Errno> {
    let ret = unsafe {
        sys::syscall5(
            nr::GETSOCKOPT,
            fd.0 as usize,
            level as usize,
            opt as usize,
            val as usize,
            len as usize,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn sendmsg(fd: Fd, hdr: &Msghdr, flags: u32) -> Result<usize, Errno> {
    let ret = unsafe {
        sys::syscall3(
            nr::SENDMSG,
            fd.0 as usize,
            hdr as *const Msghdr as usize,
            flags as usize,
        )
    };
    sys::cvt(ret)
}

pub fn recvmsg(fd: Fd, hdr: &mut Msghdr, flags: u32) -> Result<usize, Errno> {
    let ret = unsafe {
        sys::syscall3(
            nr::RECVMSG,
            fd.0 as usize,
            hdr as *mut Msghdr as usize,
            flags as usize,
        )
    };
    sys::cvt(ret)
}

pub fn htons(v: u16) -> u16 {
    v.to_be()
}

pub fn htonl(v: u32) -> u32 {
    v.to_be()
}

pub fn ntohs(v: u16) -> u16 {
    u16::from_be(v)
}

pub fn ntohl(v: u32) -> u32 {
    u32::from_be(v)
}

pub const fn ipv4(a: u8, b: u8, c: u8, d: u8) -> u32 {
    ((a as u32) << 24) | ((b as u32) << 16) | ((c as u32) << 8) | d as u32
}

pub fn loopback4() -> u32 {
    ipv4(127, 0, 0, 1)
}

pub fn inet_pton4(src: &[u8]) -> Option<u32> {
    let mut out: u32 = 0;
    let mut octets = 0;
    let mut cur: Option<u32> = None;
    for &c in src {
        if c == b'.' {
            let v = cur.take()?;
            if v > 255 || octets >= 3 {
                return None;
            }
            out = (out << 8) | v;
            octets += 1;
        } else if c.is_ascii_digit() {
            let v = cur.unwrap_or(0) * 10 + (c - b'0') as u32;
            if v > 255 {
                return None;
            }
            cur = Some(v);
        } else {
            return None;
        }
    }
    let v = cur?;
    if octets != 3 || v > 255 {
        return None;
    }
    Some((out << 8) | v)
}

pub fn inet_ntop4(v: u32, buf: &mut [u8]) -> Option<usize> {
    let o = [(v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8];
    let mut n = 0;
    for (i, &x) in o.iter().enumerate() {
        let mut d = [0u8; 3];
        let l = dec3(x, &mut d);
        if n + l + if i < 3 { 1 } else { 0 } > buf.len() {
            return None;
        }
        buf[n..n + l].copy_from_slice(&d[..l]);
        n += l;
        if i < 3 {
            buf[n] = b'.';
            n += 1;
        }
    }
    Some(n)
}

fn dec3(mut v: u8, d: &mut [u8; 3]) -> usize {
    if v >= 100 {
        d[0] = b'0' + v / 100;
        d[1] = b'0' + (v / 10) % 10;
        d[2] = b'0' + v % 10;
        3
    } else if v >= 10 {
        v %= 100;
        d[0] = b'0' + v / 10;
        d[1] = b'0' + v % 10;
        2
    } else {
        d[0] = b'0' + v;
        1
    }
}

pub const POLLIN: u16 = 0x1;
pub const POLLOUT: u16 = 0x4;
pub const POLLERR: u16 = 0x8;
pub const POLLHUP: u16 = 0x10;
pub const POLLNVAL: u16 = 0x20;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PollFd {
    pub fd: i32,
    pub events: u16,
    pub revents: u16,
}

pub fn poll(fds: &mut [PollFd], timeout_ms: i32) -> Result<usize, Errno> {
    if fds.is_empty() {
        return Ok(0);
    }
    #[cfg(target_arch = "x86_64")]
    let ret = unsafe {
        sys::syscall3(
            nr::POLL,
            fds.as_mut_ptr() as usize,
            fds.len(),
            timeout_ms as isize as usize,
        )
    };
    #[cfg(target_arch = "aarch64")]
    let ret = unsafe {
        let mut ts = crate::time::Timespec { sec: 0, nsec: 0 };
        let ts_ptr = if timeout_ms < 0 {
            0
        } else {
            ts.sec = (timeout_ms / 1000) as i64;
            ts.nsec = ((timeout_ms % 1000) * 1_000_000) as i64;
            &mut ts as *mut crate::time::Timespec as usize
        };
        sys::syscall5(
            nr::PPOLL,
            fds.as_mut_ptr() as usize,
            fds.len(),
            ts_ptr,
            0,
            0,
        )
    };
    sys::cvt(ret)
}

pub const IP_ADD_MEMBERSHIP: i32 = 35;
pub const IP_DROP_MEMBERSHIP: i32 = 36;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct IpMreq {
    pub mr_multiaddr: u32,
    pub mr_interface: u32,
}

impl SockaddrUn {
    pub fn path(&self) -> &[u8] {
        let n = self.path.iter().position(|&c| c == 0).unwrap_or(108);
        &self.path[..n]
    }

    pub const fn socklen(self, path_len: usize) -> u32 {
        (2 + path_len + 1) as u32
    }
}

pub fn bind_in(fd: Fd, addr: &SockaddrIn) -> Result<(), Errno> {
    bind(
        fd,
        addr as *const SockaddrIn as *const Sockaddr,
        Sockaddr::IN_LEN,
    )
}

pub fn connect_in(fd: Fd, addr: &SockaddrIn) -> Result<(), Errno> {
    connect(
        fd,
        addr as *const SockaddrIn as *const Sockaddr,
        Sockaddr::IN_LEN,
    )
}

pub fn accept_in(fd: Fd) -> Result<(Fd, SockaddrIn), Errno> {
    let mut addr = SockaddrIn::zeroed();
    let mut len: u32 = Sockaddr::IN_LEN;
    let ret = unsafe {
        sys::syscall3(
            nr::ACCEPT,
            fd.0 as usize,
            &mut addr as *mut SockaddrIn as usize,
            &mut len as *mut u32 as usize,
        )
    };
    sys::cvt(ret).map(|v| (Fd(v as i32), addr))
}

pub fn accept4_in(fd: Fd, flags: u32) -> Result<(Fd, SockaddrIn), Errno> {
    let mut addr = SockaddrIn::zeroed();
    let mut len: u32 = Sockaddr::IN_LEN;
    let ret = unsafe {
        sys::syscall4(
            nr::ACCEPT4,
            fd.0 as usize,
            &mut addr as *mut SockaddrIn as usize,
            &mut len as *mut u32 as usize,
            flags as usize,
        )
    };
    sys::cvt(ret).map(|v| (Fd(v as i32), addr))
}

pub fn bind_un(fd: Fd, addr: &SockaddrUn) -> Result<(), Errno> {
    let len = addr.socklen(addr.path().len());
    bind(fd, addr as *const SockaddrUn as *const Sockaddr, len)
}

pub fn connect_un(fd: Fd, addr: &SockaddrUn) -> Result<(), Errno> {
    let len = addr.socklen(addr.path().len());
    connect(fd, addr as *const SockaddrUn as *const Sockaddr, len)
}

pub fn sendto_in(fd: Fd, buf: &[u8], flags: u32, addr: &SockaddrIn) -> Result<usize, Errno> {
    sendto(
        fd,
        buf,
        flags,
        addr as *const SockaddrIn as *const Sockaddr,
        Sockaddr::IN_LEN,
    )
}

pub fn recvfrom_in(fd: Fd, buf: &mut [u8], flags: u32) -> Result<(usize, SockaddrIn), Errno> {
    let mut addr = SockaddrIn::zeroed();
    let mut len: u32 = Sockaddr::IN_LEN;
    let n = recvfrom(
        fd,
        buf,
        flags,
        &mut addr as *mut SockaddrIn as *mut Sockaddr,
        &mut len,
    )?;
    Ok((n, addr))
}

pub fn getsockname_in(fd: Fd) -> Result<SockaddrIn, Errno> {
    let mut addr = SockaddrIn::zeroed();
    let mut len: u32 = Sockaddr::IN_LEN;
    let ret = unsafe {
        sys::syscall3(
            nr::GETSOCKNAME,
            fd.0 as usize,
            &mut addr as *mut SockaddrIn as usize,
            &mut len as *mut u32 as usize,
        )
    };
    sys::cvt(ret).map(|_| addr)
}

pub fn getpeername_in(fd: Fd) -> Result<SockaddrIn, Errno> {
    let mut addr = SockaddrIn::zeroed();
    let mut len: u32 = Sockaddr::IN_LEN;
    let ret = unsafe {
        sys::syscall3(
            nr::GETPEERNAME,
            fd.0 as usize,
            &mut addr as *mut SockaddrIn as usize,
            &mut len as *mut u32 as usize,
        )
    };
    sys::cvt(ret).map(|_| addr)
}

pub fn setsockopt_i32(fd: Fd, level: i32, opt: i32, val: i32) -> Result<(), Errno> {
    setsockopt(fd, level, opt, &val as *const i32 as *const u8, 4)
}

pub fn getsockopt_i32(fd: Fd, level: i32, opt: i32) -> Result<i32, Errno> {
    let mut v: i32 = 0;
    let mut len: u32 = 4;
    getsockopt(fd, level, opt, &mut v as *mut i32 as *mut u8, &mut len)?;
    Ok(v)
}

pub fn so_error(fd: Fd) -> Result<i32, Errno> {
    getsockopt_i32(fd, SOL_SOCKET, SO_ERROR)
}

pub fn so_type(fd: Fd) -> Result<i32, Errno> {
    getsockopt_i32(fd, SOL_SOCKET, SO_TYPE)
}

pub fn so_reuseaddr(fd: Fd, on: bool) -> Result<(), Errno> {
    setsockopt_i32(fd, SOL_SOCKET, SO_REUSEADDR, on as i32)
}

pub fn hex_val(c: u8) -> Option<u16> {
    match c {
        b'0'..=b'9' => Some((c - b'0') as u16),
        b'a'..=b'f' => Some((c - b'a') as u16 + 10),
        b'A'..=b'F' => Some((c - b'A') as u16 + 10),
        _ => None,
    }
}

fn parse_groups6(side: &[u8], allow_v4: bool, g: &mut [u16; 8], cnt: &mut usize) -> Option<bool> {
    let mut rest = side;
    while !rest.is_empty() {
        if *cnt >= 8 {
            return None;
        }
        let e = rest.iter().position(|&c| c == b':').unwrap_or(rest.len());
        let grp = &rest[..e];
        if grp.is_empty() {
            return None;
        }
        if grp.iter().position(|&c| c == b'.').is_some() {
            if !allow_v4 || *cnt > 6 {
                return None;
            }
            let v = inet_pton4(grp)?;
            g[*cnt] = (v >> 16) as u16;
            g[*cnt + 1] = v as u16;
            *cnt += 2;
            return Some(true);
        }
        if grp.len() > 4 {
            return None;
        }
        let mut val: u16 = 0;
        for &c in grp {
            val = (val << 4) | hex_val(c)?;
        }
        g[*cnt] = val;
        *cnt += 1;
        if e == rest.len() {
            break;
        }
        rest = &rest[e + 1..];
    }
    Some(false)
}

pub fn inet_pton6(src: &[u8]) -> Option<[u8; 16]> {
    let s = if src.len() >= 3 && src[0] == b'[' && src[src.len() - 1] == b']' {
        &src[1..src.len() - 1]
    } else {
        src
    };
    let mut dbl: Option<usize> = None;
    let mut i = 0usize;
    while i + 1 < s.len() {
        if s[i] == b':' && s[i + 1] == b':' {
            if dbl.is_some() {
                return None;
            }
            dbl = Some(i);
            i += 1;
        }
        i += 1;
    }
    let (head, tail) = match dbl {
        None => (s, &[][..]),
        Some(p) => (&s[..p], &s[p + 2..]),
    };
    let mut g = [0u16; 8];
    let mut n = 0usize;
    let hv4 = parse_groups6(head, dbl.is_none(), &mut g, &mut n)?;
    if hv4 && dbl.is_some() {
        return None;
    }
    if dbl.is_some() {
        let mut r = [0u16; 8];
        let mut rn = 0usize;
        let _rv4 = parse_groups6(tail, true, &mut r, &mut rn)?;
        if n + rn > 8 {
            return None;
        }
        if n == 0 && rn == 0 && s.len() != 2 {
            return None;
        }
        let base = 8 - rn;
        g[base..base + rn].copy_from_slice(&r[..rn]);
    } else if n != 8 {
        return None;
    }
    let mut out = [0u8; 16];
    for i in 0..8 {
        out[i * 2..i * 2 + 2].copy_from_slice(&g[i].to_be_bytes());
    }
    Some(out)
}

pub fn inet_ntop6(addr: &[u8; 16], buf: &mut [u8]) -> Option<usize> {
    let mut g = [0u16; 8];
    for i in 0..8 {
        g[i] = u16::from_be_bytes([addr[i * 2], addr[i * 2 + 1]]);
    }
    if g[0] == 0 && g[1] == 0 && g[2] == 0 && g[3] == 0 && g[4] == 0 && g[5] == 0xFFFF {
        if buf.len() < 7 {
            return None;
        }
        buf[..7].copy_from_slice(b"::ffff:");
        let v4 = ((g[6] as u32) << 16) | g[7] as u32;
        let l = inet_ntop4(v4, &mut buf[7..])?;
        return Some(7 + l);
    }
    let (mut best_s, mut best_l) = (-1i32, 0i32);
    let (mut cur_s, mut cur_l) = (-1i32, 0i32);
    for i in 0..8i32 {
        if g[i as usize] == 0 {
            if cur_s < 0 {
                cur_s = i;
                cur_l = 1;
            } else {
                cur_l += 1;
            }
            if cur_l > best_l {
                best_s = cur_s;
                best_l = cur_l;
            }
        } else {
            cur_s = -1;
            cur_l = 0;
        }
    }
    let mut n = 0usize;
    let mut k = 0usize;
    let mut after_run = false;
    while k < 8 {
        if best_l >= 2 && k as i32 == best_s {
            if n + 2 > buf.len() {
                return None;
            }
            buf[n] = b':';
            buf[n + 1] = b':';
            n += 2;
            k += best_l as usize;
            after_run = true;
            continue;
        }
        if k > 0 && !after_run {
            if n + 1 > buf.len() {
                return None;
            }
            buf[n] = b':';
            n += 1;
        }
        after_run = false;
        let mut tmp = [0u8; 4];
        let l = crate::fmt::u64_hex(g[k] as u64, &mut tmp).unwrap_or(0);
        if n + l > buf.len() {
            return None;
        }
        buf[n..n + l].copy_from_slice(&tmp[..l]);
        n += l;
        k += 1;
    }
    Some(n)
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Timeval {
    pub sec: i64,
    pub usec: i64,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ucred {
    pub pid: i32,
    pub uid: u32,
    pub gid: u32,
}

pub fn sock_set_rcvtimeo(fd: Fd, tv: &Timeval) -> Result<(), Errno> {
    setsockopt(
        fd,
        SOL_SOCKET,
        SO_RCVTIMEO,
        tv as *const Timeval as *const u8,
        16,
    )
}

pub fn sock_get_rcvtimeo(fd: Fd) -> Result<Timeval, Errno> {
    let mut tv = Timeval { sec: 0, usec: 0 };
    let mut len: u32 = 16;
    getsockopt(
        fd,
        SOL_SOCKET,
        SO_RCVTIMEO,
        &mut tv as *mut Timeval as *mut u8,
        &mut len,
    )?;
    Ok(tv)
}

pub fn sock_set_sndtimeo(fd: Fd, tv: &Timeval) -> Result<(), Errno> {
    setsockopt(
        fd,
        SOL_SOCKET,
        SO_SNDTIMEO,
        tv as *const Timeval as *const u8,
        16,
    )
}

pub fn sock_get_sndtimeo(fd: Fd) -> Result<Timeval, Errno> {
    let mut tv = Timeval { sec: 0, usec: 0 };
    let mut len: u32 = 16;
    getsockopt(
        fd,
        SOL_SOCKET,
        SO_SNDTIMEO,
        &mut tv as *mut Timeval as *mut u8,
        &mut len,
    )?;
    Ok(tv)
}

pub fn sock_get_peercrid(fd: Fd) -> Result<Ucred, Errno> {
    let mut uc = Ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len: u32 = 12;
    getsockopt(
        fd,
        SOL_SOCKET,
        SO_PEERCRED,
        &mut uc as *mut Ucred as *mut u8,
        &mut len,
    )?;
    Ok(uc)
}
