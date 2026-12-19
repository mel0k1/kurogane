use crate::errno::Errno;
use crate::mem;

pub unsafe fn memcpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    unsafe {
        core::ptr::copy_nonoverlapping(src, dst, n);
        dst
    }
}

pub unsafe fn memmove(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    unsafe {
        core::ptr::copy(src, dst, n);
        dst
    }
}

pub unsafe fn memset(dst: *mut u8, c: u8, n: usize) -> *mut u8 {
    unsafe {
        core::ptr::write_bytes(dst, c, n);
        dst
    }
}

pub unsafe fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    unsafe {
        for i in 0..n {
            let x = *a.add(i);
            let y = *b.add(i);
            if x != y {
                return x as i32 - y as i32;
            }
        }
        0
    }
}

pub unsafe fn memchr(p: *const u8, c: u8, n: usize) -> *mut u8 {
    unsafe {
        for i in 0..n {
            if *p.add(i) == c {
                return p.add(i) as *mut u8;
            }
        }
        core::ptr::null_mut()
    }
}

pub unsafe fn strlen(p: *const u8) -> usize {
    unsafe {
        let mut n = 0usize;
        while *p.add(n) != 0 {
            n += 1;
        }
        n
    }
}

pub unsafe fn strnlen(p: *const u8, max: usize) -> usize {
    unsafe {
        let mut n = 0usize;
        while n < max && *p.add(n) != 0 {
            n += 1;
        }
        n
    }
}

pub unsafe fn strcmp(a: *const u8, b: *const u8) -> i32 {
    unsafe {
        let mut i = 0usize;
        loop {
            let x = *a.add(i);
            let y = *b.add(i);
            if x != y || x == 0 {
                return x as i32 - y as i32;
            }
            i += 1;
        }
    }
}

pub unsafe fn strncmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    unsafe {
        for i in 0..n {
            let x = *a.add(i);
            let y = *b.add(i);
            if x != y {
                return x as i32 - y as i32;
            }
            if x == 0 {
                return 0;
            }
        }
        0
    }
}

pub unsafe fn strcpy(dst: *mut u8, src: *const u8) -> *mut u8 {
    unsafe {
        let mut i = 0usize;
        loop {
            let c = *src.add(i);
            *dst.add(i) = c;
            if c == 0 {
                return dst;
            }
            i += 1;
        }
    }
}

pub unsafe fn strncpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    unsafe {
        let mut i = 0usize;
        while i < n {
            let c = *src.add(i);
            *dst.add(i) = c;
            if c == 0 {
                let mut j = i + 1;
                while j < n {
                    *dst.add(j) = 0;
                    j += 1;
                }
                return dst;
            }
            i += 1;
        }
        dst
    }
}

pub unsafe fn strchr(p: *const u8, c: u8) -> *mut u8 {
    unsafe {
        let mut i = 0usize;
        loop {
            let x = *p.add(i);
            if x == c {
                return p.add(i) as *mut u8;
            }
            if x == 0 {
                return core::ptr::null_mut();
            }
            i += 1;
        }
    }
}

pub unsafe fn strrchr(p: *const u8, c: u8) -> *mut u8 {
    unsafe {
        let mut found = core::ptr::null_mut::<u8>();
        let mut i = 0usize;
        loop {
            let x = *p.add(i);
            if x == c {
                found = p.add(i) as *mut u8;
            }
            if x == 0 {
                return found;
            }
            i += 1;
        }
    }
}

pub unsafe fn strstr(hay: *const u8, needle: *const u8) -> *mut u8 {
    unsafe {
        let nl = strlen(needle);
        if nl == 0 {
            return hay as *mut u8;
        }
        let hl = strlen(hay);
        if nl > hl {
            return core::ptr::null_mut();
        }
        let mut i = 0usize;
        while i + nl <= hl {
            if *hay.add(i) == *needle.add(0) && strncmp(hay.add(i), needle, nl) == 0 {
                return hay.add(i) as *mut u8;
            }
            i += 1;
        }
        core::ptr::null_mut()
    }
}

pub unsafe fn strdup(s: *const u8) -> Result<*mut u8, Errno> {
    unsafe {
        let n = strlen(s);
        let p = mem::malloc(n + 1)?;
        memcpy(p, s, n + 1);
        Ok(p)
    }
}

pub unsafe fn strndup(s: *const u8, max: usize) -> Result<*mut u8, Errno> {
    unsafe {
        let n = strnlen(s, max);
        let p = mem::malloc(n + 1)?;
        memcpy(p, s, n);
        *p.add(n) = 0;
        Ok(p)
    }
}

pub type CmpFn = extern "C" fn(*const u8, *const u8) -> i32;

pub unsafe fn qsort(base: *mut u8, n: usize, width: usize, cmp: CmpFn) {
    unsafe {
        if n < 2 || width == 0 {
            return;
        }
        let item = |i: usize| base.add(i * width);
        let mut parent = n / 2;
        while parent > 0 {
            parent -= 1;
            sift_down(&item, parent, n, width, cmp);
        }
        let mut len = n;
        while len > 1 {
            swap_bytes(item(0), item(len - 1), width);
            len -= 1;
            sift_down(&item, 0, len, width, cmp);
        }
    }
}

unsafe fn swap_bytes(a: *mut u8, b: *mut u8, width: usize) {
    unsafe {
        let mut i = 0usize;
        while i < width {
            let t = *a.add(i);
            *a.add(i) = *b.add(i);
            *b.add(i) = t;
            i += 1;
        }
    }
}

unsafe fn sift_down(
    item: &impl Fn(usize) -> *mut u8,
    mut parent: usize,
    len: usize,
    width: usize,
    cmp: CmpFn,
) {
    unsafe {
        loop {
            let l = 2 * parent + 1;
            if l >= len {
                return;
            }
            let r = l + 1;
            let big = if r < len && cmp(item(r), item(l)) > 0 {
                r
            } else {
                l
            };
            if cmp(item(big), item(parent)) <= 0 {
                return;
            }
            swap_bytes(item(parent), item(big), width);
            parent = big;
        }
    }
}

pub unsafe fn bsearch(
    key: *const u8,
    base: *const u8,
    n: usize,
    width: usize,
    cmp: CmpFn,
) -> *mut u8 {
    unsafe {
        let mut lo = 0usize;
        let mut hi = n;
        while lo < hi {
            let mid = (lo + hi) / 2;
            let p = base.add(mid * width);
            let r = cmp(key, p);
            if r == 0 {
                return p as *mut u8;
            }
            if r < 0 {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        core::ptr::null_mut()
    }
}
