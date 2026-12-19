use crate::errno::{self, Errno};
use crate::io::{self, Fd};
use crate::net::{self, PollFd, Sockaddr};

pub const NETLINK_ROUTE: i32 = 0;

pub const NLMSG_ERROR: u16 = 2;
pub const NLMSG_DONE: u16 = 3;
pub const NLM_F_REQUEST: u16 = 0x01;
pub const NLM_F_DUMP: u16 = 0x0300;

pub const RTM_NEWLINK: u16 = 16;
pub const RTM_GETLINK: u16 = 18;

pub const IFLA_IFNAME: u16 = 3;
pub const IFLA_ADDRESS: u16 = 1;

pub const AF_UNSPEC: u8 = 0;

pub const NL_HDR_LEN: usize = 16;
pub const IFINFO_LEN: usize = 16;
pub const LINK_NAME_MAX: usize = 16;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SockaddrNl {
    pub family: u16,
    pub pad: u16,
    pub pid: u32,
    pub groups: u32,
}

impl SockaddrNl {
    pub const fn kernel() -> SockaddrNl {
        SockaddrNl {
            family: 16,
            pad: 0,
            pid: 0,
            groups: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RtGenMsg {
    pub family: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Link {
    pub index: i32,
    pub name_len: usize,
    pub name: [u8; LINK_NAME_MAX],
}

fn nl_align(v: usize) -> usize {
    (v + 3) & !3
}

pub fn list_links_from_bytes(data: &[u8], out: &mut [Link]) -> usize {
    parse_links(data.len(), data, out).unwrap_or(0)
}

fn parse_links(got: usize, buf: &[u8], out: &mut [Link]) -> Result<usize, Errno> {
    let mut count = 0usize;
    let mut off = 0usize;
    while off + NL_HDR_LEN <= got {
        let h = &buf[off..];
        let len = u32::from_le_bytes([h[0], h[1], h[2], h[3]]) as usize;
        if len < NL_HDR_LEN || off + len > got {
            break;
        }
        let ty = u16::from_le_bytes([h[4], h[5]]);
        if ty == NLMSG_DONE {
            break;
        }
        if ty == NLMSG_ERROR {
            let code = i32::from_le_bytes([h[16], h[17], h[18], h[19]]);
            if code != 0 {
                return Err(Errno((-code) as u32));
            }
        }
        if ty == RTM_NEWLINK && len >= NL_HDR_LEN + IFINFO_LEN {
            let idx = i32::from_le_bytes([h[20], h[21], h[22], h[23]]);
            let mut alen = len - NL_HDR_LEN - IFINFO_LEN;
            let mut aoff = off + NL_HDR_LEN + IFINFO_LEN;
            while alen >= 4 && aoff + 4 <= off + len {
                let al = u16::from_le_bytes([buf[aoff], buf[aoff + 1]]) as usize;
                let at = u16::from_le_bytes([buf[aoff + 2], buf[aoff + 3]]);
                if al < 4 || aoff + al > off + len {
                    break;
                }
                if at == IFLA_IFNAME && al > 4 && count < out.len() {
                    let raw = &buf[aoff + 4..aoff + al];
                    let nl = raw
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(raw.len())
                        .min(LINK_NAME_MAX);
                    out[count].index = idx;
                    out[count].name_len = nl;
                    out[count].name[..nl].copy_from_slice(&raw[..nl]);
                    count += 1;
                }
                let al4 = nl_align(al);
                aoff += al4;
                alen = alen.saturating_sub(al4);
            }
        }
        off += nl_align(len);
    }
    Ok(count)
}

fn fetch_links(out: &mut [Link]) -> Result<usize, Errno> {
    let s = net::socket(16, net::SOCK_RAW | net::SOCK_CLOEXEC, NETLINK_ROUTE as u32)?;
    let r = fetch_links_on(s, out);
    let _ = io::close(s);
    r
}

fn fetch_links_on(s: Fd, out: &mut [Link]) -> Result<usize, Errno> {
    let sa = SockaddrNl::kernel();
    let sap = &sa as *const SockaddrNl as *const Sockaddr;
    let mut req = [0u8; NL_HDR_LEN + 4];
    req[0..4].copy_from_slice(&((NL_HDR_LEN + 4) as u32).to_le_bytes());
    req[4..6].copy_from_slice(&RTM_GETLINK.to_le_bytes());
    req[6..8].copy_from_slice(&(NLM_F_REQUEST | NLM_F_DUMP).to_le_bytes());
    req[8..12].copy_from_slice(&1u32.to_le_bytes());
    req[16] = AF_UNSPEC;
    net::sendto(s, &req, 0, sap, 12)?;
    let mut total = 0usize;
    let mut buf = [0u8; 16384];
    for _ in 0..32 {
        let mut pfd = [PollFd {
            fd: s.0,
            events: net::POLLIN,
            revents: 0,
        }];
        match net::poll(&mut pfd, 2000) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => return Err(e),
        }
        let got = io::retry_eintr(|| net::recv(s, &mut buf[total..], 0))?;
        if got == 0 {
            break;
        }
        let end = total + got;
        if end > buf.len() {
            break;
        }
        total = end;
        let mut done = false;
        let mut off = 0usize;
        while off + NL_HDR_LEN <= total {
            let len =
                u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]) as usize;
            if len < NL_HDR_LEN || off + len > total {
                break;
            }
            let ty = u16::from_le_bytes([buf[off + 4], buf[off + 5]]);
            if ty == NLMSG_DONE {
                done = true;
                break;
            }
            off += nl_align(len);
        }
        if done {
            break;
        }
    }
    parse_links(total, &buf, out)
}

pub fn if_nametoindex(name: &[u8]) -> Result<i32, Errno> {
    if name.is_empty() || name.len() >= LINK_NAME_MAX || name.contains(&0) {
        return Err(errno::EINVAL);
    }
    let mut links = [Link {
        index: 0,
        name_len: 0,
        name: [0; LINK_NAME_MAX],
    }; 32];
    let n = fetch_links(&mut links)?;
    for l in &links[..n] {
        if l.name_len == name.len() && &l.name[..l.name_len] == name {
            return Ok(l.index);
        }
    }
    Err(errno::ENODEV)
}

pub fn if_indextoname(index: i32, buf: &mut [u8]) -> Result<usize, Errno> {
    if index <= 0 {
        return Err(errno::EINVAL);
    }
    let mut links = [Link {
        index: 0,
        name_len: 0,
        name: [0; LINK_NAME_MAX],
    }; 32];
    let n = fetch_links(&mut links)?;
    for l in &links[..n] {
        if l.index == index {
            if l.name_len + 1 > buf.len() {
                return Err(errno::EINVAL);
            }
            buf[..l.name_len].copy_from_slice(&l.name[..l.name_len]);
            return Ok(l.name_len);
        }
    }
    Err(errno::ENODEV)
}

pub fn list_links(out: &mut [Link]) -> usize {
    fetch_links(out).unwrap_or(0)
}
