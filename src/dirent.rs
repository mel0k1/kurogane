use crate::errno::Errno;
use crate::fs;
use crate::io::{self, Fd};

pub const DT_UNKNOWN: u8 = 0;
pub const DT_FIFO: u8 = 1;
pub const DT_CHR: u8 = 2;
pub const DT_DIR: u8 = 4;
pub const DT_BLK: u8 = 6;
pub const DT_REG: u8 = 8;
pub const DT_LNK: u8 = 10;
pub const DT_SOCK: u8 = 12;

pub const NAME_MAX: usize = 255;

#[derive(Clone, Copy)]
pub struct Dirent {
    pub ino: u64,
    pub off: i64,
    pub dtype: u8,
    pub len: usize,
    pub name: [u8; NAME_MAX + 1],
}

impl Dirent {
    pub fn name(&self) -> &[u8] {
        &self.name[..self.len]
    }
}

pub struct Dir {
    fd: Fd,
    buf: [u8; 4096],
    len: usize,
    pos: usize,
    cookie: i64,
}

pub fn opendir(path: &[u8]) -> Result<Dir, Errno> {
    let mut nul = [0u8; 512];
    let n = path.len().min(511);
    nul[..n].copy_from_slice(&path[..n]);
    let path_nul = &nul[..n + 1];
    let fd = match io::open(path_nul, io::O_RDONLY | io::O_DIRECTORY, 0) {
        Ok(fd) => fd,
        Err(e) => {
            if e.0 == crate::errno::EINVAL.0 {
                let fd = io::open(path_nul, io::O_RDONLY, 0)?;
                match crate::stat::fstat(fd) {
                    Ok(st) => {
                        if st.mode & crate::stat::S_IFMT != crate::stat::S_IFDIR {
                            let _ = io::close(fd);
                            return Err(crate::errno::ENOTDIR);
                        }
                    }
                    Err(_) => {
                        let _ = io::close(fd);
                        return Err(e);
                    }
                }
                fd
            } else {
                return Err(e);
            }
        }
    };
    Ok(Dir {
        fd,
        buf: [0; 4096],
        len: 0,
        pos: 0,
        cookie: 0,
    })
}

pub fn closedir(d: Dir) -> Result<(), Errno> {
    io::close(d.fd)
}

impl Dir {
    fn fill(&mut self) -> Result<bool, Errno> {
        if self.pos < self.len {
            return Ok(true);
        }
        let n = fs::getdents64(self.fd, &mut self.buf)?;
        if n == 0 {
            self.len = 0;
            self.pos = 0;
            return Ok(false);
        }
        self.len = n;
        self.pos = 0;
        Ok(true)
    }

    pub fn readdir(&mut self) -> Result<Option<Dirent>, Errno> {
        if !self.fill()? {
            return Ok(None);
        }
        let rest = &self.buf[self.pos..self.len];
        if rest.len() < 19 {
            return Ok(None);
        }
        let reclen = u16::from_le_bytes([rest[16], rest[17]]) as usize;
        if reclen < 19 || reclen > rest.len() {
            self.pos = self.len;
            return Ok(None);
        }
        let mut ino = [0u8; 8];
        ino.copy_from_slice(&rest[0..8]);
        let mut off = [0u8; 8];
        off.copy_from_slice(&rest[8..16]);
        let dtype = rest[18];
        let name_region = &rest[19..reclen];
        let nlen = name_region
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(name_region.len());
        let mut ent = Dirent {
            ino: u64::from_le_bytes(ino),
            off: i64::from_le_bytes(off),
            dtype,
            len: nlen.min(NAME_MAX),
            name: [0; NAME_MAX + 1],
        };
        ent.name[..ent.len].copy_from_slice(&name_region[..ent.len]);
        self.cookie = ent.off;
        self.pos += reclen;
        Ok(Some(ent))
    }

    pub fn telldir(&self) -> i64 {
        self.cookie
    }

    pub fn seekdir(&mut self, off: i64) -> Result<(), Errno> {
        io::lseek(self.fd, off, io::SEEK_SET)?;
        self.len = 0;
        self.pos = 0;
        self.cookie = off;
        Ok(())
    }

    pub fn rewinddir(&mut self) -> Result<(), Errno> {
        self.seekdir(0)
    }
}
