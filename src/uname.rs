use crate::errno::Errno;
use crate::sys::{self, nr};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct UtsBuf {
    pub sysname: [u8; 65],
    pub nodename: [u8; 65],
    pub release: [u8; 65],
    pub version: [u8; 65],
    pub machine: [u8; 65],
    pub domainname: [u8; 65],
}

impl UtsBuf {
    pub const fn zeroed() -> UtsBuf {
        UtsBuf {
            sysname: [0; 65],
            nodename: [0; 65],
            release: [0; 65],
            version: [0; 65],
            machine: [0; 65],
            domainname: [0; 65],
        }
    }

    pub fn trim_field<'a>(&self, f: &'a [u8; 65]) -> &'a [u8] {
        let n = f.iter().position(|&c| c == 0).unwrap_or(65);
        &f[..n]
    }

    pub fn sysname(&self) -> &[u8] {
        self.trim_field(&self.sysname)
    }

    pub fn nodename(&self) -> &[u8] {
        self.trim_field(&self.nodename)
    }

    pub fn release(&self) -> &[u8] {
        self.trim_field(&self.release)
    }

    pub fn version(&self) -> &[u8] {
        self.trim_field(&self.version)
    }

    pub fn machine(&self) -> &[u8] {
        self.trim_field(&self.machine)
    }
}

pub fn uname() -> Result<UtsBuf, Errno> {
    let mut b = UtsBuf::zeroed();
    let ret = unsafe { sys::syscall1(nr::UNAME, &mut b as *mut UtsBuf as usize) };
    sys::cvt(ret).map(|_| b)
}
