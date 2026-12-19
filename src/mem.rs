use crate::errno::Errno;
use crate::sys::{self, nr};

pub const PROT_NONE: u32 = 0;
pub const PROT_READ: u32 = 1;
pub const PROT_WRITE: u32 = 2;
pub const PROT_EXEC: u32 = 4;

pub const MAP_SHARED: u32 = 0x01;
pub const MAP_PRIVATE: u32 = 0x02;
pub const MAP_FIXED: u32 = 0x10;
pub const MAP_ANONYMOUS: u32 = 0x20;
pub const MAP_32BIT: u32 = 0x40;
pub const MAP_GROWSDOWN: u32 = 0x0100;
pub const MAP_DENYWRITE: u32 = 0x0800;
pub const MAP_EXECUTABLE: u32 = 0x1000;
pub const MAP_LOCKED: u32 = 0x2000;
pub const MAP_NORESERVE: u32 = 0x4000;
pub const MAP_POPULATE: u32 = 0x8000;
pub const MAP_NONBLOCK: u32 = 0x10000;
pub const MAP_STACK: u32 = 0x20000;
pub const MAP_HUGETLB: u32 = 0x40000;
pub const MAP_FIXED_NOREPLACE: u32 = 0x100000;

pub const MS_SYNC: u32 = 4;
pub const MS_ASYNC: u32 = 1;
pub const MS_INVALIDATE: u32 = 2;

pub const MADV_NORMAL: u32 = 0;
pub const MADV_RANDOM: u32 = 1;
pub const MADV_SEQUENTIAL: u32 = 2;
pub const MADV_WILLNEED: u32 = 3;
pub const MADV_DONTNEED: u32 = 4;
pub const MADV_FREE: u32 = 8;
pub const MADV_REMOVE: u32 = 9;
pub const MADV_DONTFORK: u32 = 10;
pub const MADV_DOFORK: u32 = 11;

pub fn mmap(
    addr: usize,
    len: usize,
    prot: u32,
    flags: u32,
    fd: i32,
    offset: i64,
) -> Result<*mut u8, Errno> {
    let ret = unsafe {
        sys::syscall6(
            nr::MMAP,
            addr,
            len,
            prot as usize,
            flags as usize,
            fd as usize,
            offset as usize,
        )
    };
    sys::cvt(ret).map(|v| v as *mut u8)
}

pub fn munmap(ptr: *mut u8, len: usize) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall2(nr::MUNMAP, ptr as usize, len) };
    sys::cvt(ret).map(|_| ())
}

pub fn mprotect(ptr: *mut u8, len: usize, prot: u32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall3(nr::MPROTECT, ptr as usize, len, prot as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn madvise(ptr: *mut u8, len: usize, advice: u32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall3(nr::MADVISE, ptr as usize, len, advice as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn msync(ptr: *mut u8, len: usize, flags: u32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall3(nr::MSYNC, ptr as usize, len, flags as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn brk(addr: usize) -> Result<*mut u8, Errno> {
    let ret = unsafe { sys::syscall1(nr::BRK, addr) } as usize;
    if addr != 0 && ret < addr {
        return Err(crate::errno::ENOMEM);
    }
    Ok(ret as *mut u8)
}

pub fn anon_mmap(len: usize, prot: u32) -> Result<*mut u8, Errno> {
    mmap(0, len, prot, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0)
}

pub fn anon_mmap_flags(len: usize, prot: u32, extra_flags: u32) -> Result<*mut u8, Errno> {
    mmap(
        0,
        len,
        prot,
        MAP_PRIVATE | MAP_ANONYMOUS | extra_flags,
        -1,
        0,
    )
}

pub fn map_file(len: usize, prot: u32, fd: crate::io::Fd, offset: i64) -> Result<*mut u8, Errno> {
    mmap(0, len, prot, MAP_SHARED, fd.0, offset)
}

pub const MALLOC_ALIGN: usize = 16;
pub const MALLOC_MAX: usize = 1 << 30;
const SEG_CHUNK: usize = 1 << 20;
const LARGE_ALLOC: usize = 1 << 16;
const HDR: usize = 48;
const HDR_MAGIC: usize = 0x4B55_5247;
const SIZE_USED: usize = 1;
const SIZE_LARGE: usize = 2;
const PAGE: usize = 4096;

struct FreeList {
    head: *mut u8,
}

unsafe impl Send for FreeList {}

#[repr(C)]
struct Hdr {
    magic: usize,
    size: usize,
    next: *mut u8,
    seg: *mut u8,
    seglen: usize,
}

static HEAP: crate::sync::Mutex<FreeList> = crate::sync::Mutex::new(FreeList {
    head: core::ptr::null_mut(),
});

fn round_up(v: usize, a: usize) -> usize {
    (v + a - 1) & !(a - 1)
}

fn round_page(v: usize) -> usize {
    round_up(v, PAGE)
}

unsafe fn freelist_unlink(g: &mut FreeList, target: *mut u8) {
    unsafe {
        let mut cur = g.head;
        let mut prev: *mut u8 = core::ptr::null_mut();
        while !cur.is_null() {
            if cur == target {
                let next = (*(cur as *mut Hdr)).next;
                if prev.is_null() {
                    g.head = next;
                } else {
                    (*(prev as *mut Hdr)).next = next;
                }
                return;
            }
            prev = cur;
            cur = (*(cur as *mut Hdr)).next;
        }
    }
}

unsafe fn prev_phys(h: *mut Hdr) -> *mut Hdr {
    unsafe {
        let seg = (*h).seg;
        let end = h as usize;
        let mut cur = seg as usize;
        while cur < end {
            let ch = cur as *mut Hdr;
            let next = cur + HDR + ((*ch).size & !3);
            if next == end {
                return ch;
            }
            if next <= cur {
                break;
            }
            cur = next;
        }
        core::ptr::null_mut()
    }
}

unsafe fn try_merge_next(g: &mut FreeList, h: *mut Hdr, payload: usize) -> usize {
    unsafe {
        let seg = (*h).seg;
        let segend = seg as usize + (*h).seglen;
        let next = (h as usize + HDR + payload) as *mut Hdr;
        if next as usize + HDR > segend {
            return payload;
        }
        if (*next).magic != HDR_MAGIC || ((*next).size & SIZE_USED) != 0 {
            return payload;
        }
        freelist_unlink(g, next as *mut u8);
        payload + HDR + ((*next).size & !3)
    }
}

unsafe fn seg_alloc(seglen: usize) -> Result<*mut Hdr, Errno> {
    unsafe {
        let seg = anon_mmap(seglen, PROT_READ | PROT_WRITE)?;
        let h = seg as *mut Hdr;
        (*h) = Hdr {
            magic: HDR_MAGIC,
            size: seglen - HDR,
            next: core::ptr::null_mut(),
            seg,
            seglen,
        };
        Ok(h)
    }
}

unsafe fn large_alloc(need: usize) -> Result<*mut u8, Errno> {
    unsafe {
        let seglen = round_page(need + HDR);
        let h = seg_alloc(seglen)?;
        (*h).size = need | SIZE_USED | SIZE_LARGE;
        Ok((h as usize + HDR) as *mut u8)
    }
}

pub fn malloc(sz: usize) -> Result<*mut u8, Errno> {
    if sz == 0 {
        return Ok(core::ptr::null_mut());
    }
    if sz > MALLOC_MAX {
        return Err(crate::errno::ENOMEM);
    }
    let need = round_up(sz, MALLOC_ALIGN);
    if need >= LARGE_ALLOC {
        return unsafe { large_alloc(need) };
    }
    let mut g = HEAP.lock();
    unsafe {
        let mut cur = g.head;
        while !cur.is_null() {
            let h = cur as *mut Hdr;
            let bsz = (*h).size & !3;
            if bsz >= need {
                freelist_unlink(&mut g, cur);
                if bsz - need >= HDR + MALLOC_ALIGN {
                    let split_at = (h as usize + HDR + need) as *mut Hdr;
                    (*split_at) = Hdr {
                        magic: HDR_MAGIC,
                        size: bsz - need - HDR,
                        next: g.head,
                        seg: (*h).seg,
                        seglen: (*h).seglen,
                    };
                    g.head = split_at as *mut u8;
                    (*h).size = need | SIZE_USED;
                } else {
                    (*h).size |= SIZE_USED;
                }
                return Ok(cur.add(HDR));
            }
            cur = (*h).next;
        }
        let seglen = round_page(need + HDR).max(SEG_CHUNK);
        let h = seg_alloc(seglen)?;
        if seglen - HDR - need >= HDR + MALLOC_ALIGN {
            let split_at = (h as usize + HDR + need) as *mut Hdr;
            (*split_at) = Hdr {
                magic: HDR_MAGIC,
                size: seglen - HDR - need - HDR,
                next: core::ptr::null_mut(),
                seg: (*h).seg,
                seglen: (*h).seglen,
            };
            g.head = split_at as *mut u8;
            (*h).size = need | SIZE_USED;
        } else {
            (*h).size |= SIZE_USED;
        }
        Ok((h as usize + HDR) as *mut u8)
    }
}

pub fn free(p: *mut u8) {
    if p.is_null() {
        return;
    }
    unsafe {
        let nh = (p as usize - HDR) as *mut Hdr;
        if (*nh).magic == HDR_MAGIC {
            if ((*nh).size & SIZE_LARGE) != 0 {
                let _ = munmap((*nh).seg, (*nh).seglen);
                return;
            }
            let mut g = HEAP.lock();
            let payload = (*nh).size & !3;
            let merged = try_merge_next(&mut g, nh, payload);
            (*nh).size = merged;
            let prev = prev_phys(nh);
            if !prev.is_null() && ((*prev).size & SIZE_USED) == 0 && ((*prev).size & !3) != 0 {
                freelist_unlink(&mut g, nh as *mut u8);
                (*prev).size = ((*prev).size & !3) + HDR + merged;
            } else {
                (*nh).next = g.head;
                g.head = nh as *mut u8;
            }
            return;
        }
        let cand = core::ptr::read_unaligned((p as usize - 8) as *const usize);
        if cand & (PAGE - 1) == 0 {
            let ah = cand as *mut Hdr;
            if (*ah).magic == HDR_MAGIC
                && (*ah).seg as usize == cand
                && ((*ah).size & SIZE_LARGE) != 0
            {
                let _ = munmap(cand as *mut u8, (*ah).seglen);
            }
        }
    }
}

pub fn malloc_usable_size(p: *mut u8) -> usize {
    if p.is_null() {
        return 0;
    }
    unsafe {
        let nh = (p as usize - HDR) as *mut Hdr;
        if (*nh).magic == HDR_MAGIC {
            return (*nh).size & !3;
        }
        let cand = core::ptr::read_unaligned((p as usize - 8) as *const usize);
        if cand & (PAGE - 1) == 0 {
            let ah = cand as *mut Hdr;
            if (*ah).magic == HDR_MAGIC
                && (*ah).seg as usize == cand
                && ((*ah).size & SIZE_LARGE) != 0
            {
                return (*ah).size & !3;
            }
        }
        0
    }
}

pub fn realloc(p: *mut u8, sz: usize) -> Result<*mut u8, Errno> {
    if p.is_null() {
        return malloc(sz);
    }
    if sz == 0 {
        free(p);
        return Ok(core::ptr::null_mut());
    }
    if sz > MALLOC_MAX {
        return Err(crate::errno::ENOMEM);
    }
    let old = malloc_usable_size(p);
    if old >= sz {
        return Ok(p);
    }
    let np = malloc(sz)?;
    unsafe {
        core::ptr::copy_nonoverlapping(p as *const u8, np, old.min(sz));
    }
    free(p);
    Ok(np)
}

pub fn calloc(n: usize, sz: usize) -> Result<*mut u8, Errno> {
    let total = match n.checked_mul(sz) {
        Some(v) => v,
        None => return Err(crate::errno::ENOMEM),
    };
    let p = malloc(total)?;
    if !p.is_null() {
        unsafe { core::ptr::write_bytes(p, 0, total) };
    }
    Ok(p)
}

pub fn aligned_alloc(align: usize, sz: usize) -> Result<*mut u8, Errno> {
    if align == 0 || (align & (align - 1)) != 0 || sz == 0 || sz > MALLOC_MAX {
        return Err(crate::errno::EINVAL);
    }
    if align <= MALLOC_ALIGN {
        return malloc(sz);
    }
    unsafe {
        let seglen = round_page(sz + align + HDR + 16);
        let seg = anon_mmap(seglen, PROT_READ | PROT_WRITE)?;
        let h = seg as *mut Hdr;
        let payload = seglen - HDR;
        (*h) = Hdr {
            magic: HDR_MAGIC,
            size: payload | SIZE_USED | SIZE_LARGE,
            next: core::ptr::null_mut(),
            seg,
            seglen,
        };
        let a = round_up(seg as usize + HDR, align);
        let p = a as *mut u8;
        core::ptr::write_unaligned((a - 8) as *mut usize, seg as usize);
        Ok(p)
    }
}
