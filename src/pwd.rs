use crate::errno;
use crate::errno::Errno;
use crate::io;

pub const PWD_NAME_MAX: usize = 32;
pub const PWD_FIELD_MAX: usize = 64;
pub const PWD_PATH_MAX: usize = 128;
pub const GR_MEMBERS_MAX: usize = 16;

pub struct Passwd {
    pub name: [u8; PWD_NAME_MAX],
    pub name_len: usize,
    pub uid: u32,
    pub gid: u32,
    pub gecos: [u8; PWD_FIELD_MAX],
    pub gecos_len: usize,
    pub home: [u8; PWD_PATH_MAX],
    pub home_len: usize,
    pub shell: [u8; PWD_PATH_MAX],
    pub shell_len: usize,
}

impl Passwd {
    const fn empty() -> Passwd {
        Passwd {
            name: [0; PWD_NAME_MAX],
            name_len: 0,
            uid: 0,
            gid: 0,
            gecos: [0; PWD_FIELD_MAX],
            gecos_len: 0,
            home: [0; PWD_PATH_MAX],
            home_len: 0,
            shell: [0; PWD_PATH_MAX],
            shell_len: 0,
        }
    }

    pub fn name(&self) -> &[u8] {
        &self.name[..self.name_len]
    }

    pub fn home(&self) -> &[u8] {
        &self.home[..self.home_len]
    }

    pub fn shell(&self) -> &[u8] {
        &self.shell[..self.shell_len]
    }
}

pub struct Group {
    pub name: [u8; PWD_NAME_MAX],
    pub name_len: usize,
    pub gid: u32,
    pub members: [[u8; PWD_NAME_MAX]; GR_MEMBERS_MAX],
    pub member_lens: [usize; GR_MEMBERS_MAX],
    pub nmembers: usize,
}

impl Group {
    const fn empty() -> Group {
        Group {
            name: [0; PWD_NAME_MAX],
            name_len: 0,
            gid: 0,
            members: [[0; PWD_NAME_MAX]; GR_MEMBERS_MAX],
            member_lens: [0; GR_MEMBERS_MAX],
            nmembers: 0,
        }
    }

    pub fn name(&self) -> &[u8] {
        &self.name[..self.name_len]
    }
}

fn read_file(path: &[u8], buf: &mut [u8]) -> Result<usize, Errno> {
    let fd = io::open(path, io::O_RDONLY, 0)?;
    let mut n = 0usize;
    loop {
        match io::read(fd, &mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => {
                n += k;
                if n == buf.len() {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let _ = io::close(fd);
    Ok(n)
}

fn next_line(data: &[u8], mut i: usize) -> usize {
    while i < data.len() && data[i] != b'\n' {
        i += 1;
    }
    i + 1
}

fn split7(line: &[u8]) -> Option<[&[u8]; 7]> {
    let mut f = [0usize; 8];
    let mut n = 0usize;
    let mut start = 0usize;
    for (i, &c) in line.iter().enumerate() {
        if c == b':' {
            if n >= 7 {
                return None;
            }
            f[n] = start;
            n += 1;
            start = i + 1;
        }
        if c == b'\n' || c == 0 {
            break;
        }
    }
    if n != 6 {
        return None;
    }
    f[n] = start;
    n += 1;
    let mut out: [&[u8]; 7] = [&[]; 7];
    for i in 0..n {
        let mut end = if i + 1 < n { f[i + 1] - 1 } else { line.len() };
        if i + 1 == n {
            while end > f[i] && (line[end - 1] == b'\n' || line[end - 1] == b'\r') {
                end -= 1;
            }
        }
        out[i] = &line[f[i]..end];
    }
    Some(out)
}

fn copy_field(dst: &mut [u8], src: &[u8]) -> usize {
    let n = src.len().min(dst.len());
    dst[..n].copy_from_slice(&src[..n]);
    n
}

fn parse_uid(b: &[u8]) -> Option<u32> {
    let mut v: u32 = 0;
    if b.is_empty() {
        return None;
    }
    for &c in b {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (c - b'0') as u32;
    }
    Some(v)
}

pub fn getpwuid(uid: u32) -> Result<Passwd, Errno> {
    getpwuid_at(b"/etc/passwd", uid)
}

pub fn getpwuid_at(path: &[u8], uid: u32) -> Result<Passwd, Errno> {
    let mut buf = [0u8; 16384];
    let n = read_file(path, &mut buf)?;
    let data = &buf[..n];
    let mut i = 0usize;
    while i < n {
        let line_end = next_line(data, i).min(n);
        let line = &data[i..line_end];
        if let Some(parts) = split7(line)
            && let Some(u) = parse_uid(parts[2])
            && u == uid
        {
            let mut p = Passwd::empty();
            p.name_len = copy_field(&mut p.name, parts[0]);
            p.uid = u;
            p.gid = parse_uid(parts[3]).unwrap_or(0);
            p.gecos_len = copy_field(&mut p.gecos, parts[4]);
            p.home_len = copy_field(&mut p.home, parts[5]);
            p.shell_len = copy_field(&mut p.shell, parts[6]);
            return Ok(p);
        }
        i = line_end;
    }
    Err(errno::ENOENT)
}

pub fn getpwnam(name: &[u8]) -> Result<Passwd, Errno> {
    getpwnam_at(b"/etc/passwd", name)
}

pub fn getpwnam_at(path: &[u8], name: &[u8]) -> Result<Passwd, Errno> {
    let mut buf = [0u8; 16384];
    let n = read_file(path, &mut buf)?;
    let data = &buf[..n];
    let mut i = 0usize;
    while i < n {
        let line_end = next_line(data, i).min(n);
        let line = &data[i..line_end];
        if let Some(parts) = split7(line)
            && parts[0] == name
        {
            let mut p = Passwd::empty();
            p.name_len = copy_field(&mut p.name, parts[0]);
            p.uid = parse_uid(parts[2]).unwrap_or(0);
            p.gid = parse_uid(parts[3]).unwrap_or(0);
            p.gecos_len = copy_field(&mut p.gecos, parts[4]);
            p.home_len = copy_field(&mut p.home, parts[5]);
            p.shell_len = copy_field(&mut p.shell, parts[6]);
            return Ok(p);
        }
        i = line_end;
    }
    Err(errno::ENOENT)
}

pub fn getgrgid(gid: u32) -> Result<Group, Errno> {
    getgrgid_at(b"/etc/group", gid)
}

pub fn getgrgid_at(path: &[u8], gid: u32) -> Result<Group, Errno> {
    let mut buf = [0u8; 16384];
    let n = read_file(path, &mut buf)?;
    let data = &buf[..n];
    let mut i = 0usize;
    while i < n {
        let line_end = next_line(data, i).min(n);
        let line = &data[i..line_end];
        if let Some(g) = parse_group_line(line)
            && g.1 == gid
        {
            return Ok(build_group(line, g.0, g.1));
        }
        i = line_end;
    }
    Err(errno::ENOENT)
}

pub fn getgrnam(name: &[u8]) -> Result<Group, Errno> {
    getgrnam_at(b"/etc/group", name)
}

pub fn getgrnam_at(path: &[u8], name: &[u8]) -> Result<Group, Errno> {
    let mut buf = [0u8; 16384];
    let n = read_file(path, &mut buf)?;
    let data = &buf[..n];
    let mut i = 0usize;
    while i < n {
        let line_end = next_line(data, i).min(n);
        let line = &data[i..line_end];
        if let Some(g) = parse_group_line(line)
            && g.0 == name
        {
            return Ok(build_group(line, g.0, g.1));
        }
        i = line_end;
    }
    Err(errno::ENOENT)
}

fn parse_group_line(line: &[u8]) -> Option<(&[u8], u32)> {
    let name_end = line.iter().position(|&c| c == b':')?;
    let name = &line[..name_end];
    let rest = &line[name_end + 1..];
    let gid_start = rest.iter().position(|&c| c == b':')? + 1;
    let gid_end = rest[gid_start..]
        .iter()
        .position(|&c| c == b':')
        .map(|k| gid_start + k)
        .unwrap_or(rest.len());
    let gid = parse_uid(&rest[gid_start..gid_end])?;
    Some((name, gid))
}

fn build_group(line: &[u8], name: &[u8], gid: u32) -> Group {
    let mut g = Group::empty();
    g.name_len = copy_field(&mut g.name, name);
    g.gid = gid;
    if let Some(mem_pos) = line.split(|&c| c == b':').nth(3) {
        let end = mem_pos
            .iter()
            .position(|&c| c == b'\n')
            .unwrap_or(mem_pos.len());
        let mem = &mem_pos[..end];
        let mut cur = 0usize;
        for chunk in mem.split(|&c| c == b',') {
            if chunk.is_empty() || g.nmembers >= GR_MEMBERS_MAX {
                continue;
            }
            let clen = chunk.len().min(PWD_NAME_MAX);
            g.members[cur][..clen].copy_from_slice(&chunk[..clen]);
            g.member_lens[cur] = clen;
            cur += 1;
            g.nmembers = cur;
        }
    }
    g
}
