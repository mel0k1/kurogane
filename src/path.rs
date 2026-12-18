use crate::errno::{self, Errno};
use crate::fs;
use crate::stat;

pub const PATH_MAX: usize = 4096;
pub const SYMLINK_MAX: usize = 40;

pub fn is_abs(p: &[u8]) -> bool {
    p.first() == Some(&b'/')
}

pub fn basename(p: &[u8]) -> &[u8] {
    let mut end = p.len();
    while end > 1 && p[end - 1] == b'/' {
        end -= 1;
    }
    if end == 1 && p[0] == b'/' {
        return &p[..1];
    }
    let start = match p[..end].iter().rposition(|&c| c == b'/') {
        Some(i) => i + 1,
        None => 0,
    };
    &p[start..end]
}

pub fn dirname(p: &[u8]) -> &[u8] {
    let mut end = p.len();
    while end > 1 && p[end - 1] == b'/' {
        end -= 1;
    }
    match p[..end].iter().rposition(|&c| c == b'/') {
        Some(0) => &p[..1],
        Some(i) => {
            let mut e = i;
            while e > 1 && p[e - 1] == b'/' {
                e -= 1;
            }
            &p[..e]
        }
        None => b".",
    }
}

pub struct Components<'a> {
    p: &'a [u8],
    pos: usize,
    done: bool,
}

pub fn components(p: &[u8]) -> Components<'_> {
    Components {
        p,
        pos: if is_abs(p) { 1 } else { 0 },
        done: false,
    }
}

impl<'a> Iterator for Components<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        if self.done {
            return None;
        }
        while self.pos < self.p.len() && self.p[self.pos] == b'/' {
            self.pos += 1;
        }
        if self.pos >= self.p.len() {
            self.done = true;
            return None;
        }
        let start = self.pos;
        while self.pos < self.p.len() && self.p[self.pos] != b'/' {
            self.pos += 1;
        }
        Some(&self.p[start..self.pos])
    }
}

pub fn join(out: &mut [u8], base: &[u8], rel: &[u8]) -> Option<usize> {
    if is_abs(rel) {
        if rel.len() > out.len() {
            return None;
        }
        out[..rel.len()].copy_from_slice(rel);
        return Some(rel.len());
    }
    let mut n;
    if base.is_empty() {
        if out.is_empty() {
            return None;
        }
        out[0] = b'.';
        n = 1;
    } else {
        if base.len() > out.len() {
            return None;
        }
        out[..base.len()].copy_from_slice(base);
        n = base.len();
    }
    if n > 0 && out[n - 1] != b'/' {
        if n + 1 > out.len() {
            return None;
        }
        out[n] = b'/';
        n += 1;
    }
    if n + rel.len() > out.len() {
        return None;
    }
    out[n..n + rel.len()].copy_from_slice(rel);
    Some(n + rel.len())
}

fn pop_comp(buf: &[u8], mut m: usize, abs: bool) -> usize {
    while m > 1 && buf[m - 1] == b'/' {
        m -= 1;
    }
    match buf[..m].iter().rposition(|&c| c == b'/') {
        Some(i) => i.max(if abs { 1 } else { 0 }),
        None => {
            if abs {
                1
            } else {
                0
            }
        }
    }
}

pub fn normalize(out: &mut [u8], p: &[u8]) -> Option<usize> {
    let abs = is_abs(p);
    let mut n = 0;
    if abs {
        if out.is_empty() {
            return None;
        }
        out[0] = b'/';
        n = 1;
    }
    for c in components(p) {
        if c == b"." {
            continue;
        }
        if c == b".." {
            if n > 1 || (n > 0 && !abs) {
                n = pop_comp(out, n, abs);
            } else if !abs && n == 0 {
                if n + 2 > out.len() {
                    return None;
                }
                out[n..n + 2].copy_from_slice(b"..");
                n += 2;
            }
            continue;
        }
        if n == 0 && !abs {
            if c.len() > out.len() {
                return None;
            }
            out[..c.len()].copy_from_slice(c);
            n = c.len();
            continue;
        }
        let sep = n > 1 || (n == 1 && !abs);
        if n + sep as usize + c.len() > out.len() {
            return None;
        }
        if sep {
            out[n] = b'/';
            n += 1;
        }
        out[n..n + c.len()].copy_from_slice(c);
        n += c.len();
    }
    if n == 0 {
        if out.is_empty() {
            return None;
        }
        out[0] = b'.';
        n = 1;
    }
    Some(n)
}

fn append_comp(buf: &mut [u8], n: &mut usize, c: &[u8]) -> Option<()> {
    let sep = *n > 1 || (*n == 1 && buf[0] != b'/');
    if *n + sep as usize + c.len() > buf.len() {
        return None;
    }
    if sep {
        buf[*n] = b'/';
        *n += 1;
    }
    buf[*n..*n + c.len()].copy_from_slice(c);
    *n += c.len();
    Some(())
}

pub fn realpath(out: &mut [u8], path: &[u8]) -> Result<usize, Errno> {
    if path.is_empty() || path.len() >= PATH_MAX {
        return Err(errno::EINVAL);
    }
    let mut queue = [0u8; PATH_MAX];
    let mut qt = path.len();
    let mut qh = 0usize;
    let mut n;
    let mut hops = 0usize;
    if is_abs(path) {
        if out.is_empty() {
            return Err(errno::EINVAL);
        }
        out[0] = b'/';
        n = 1;
        queue[..qt].copy_from_slice(path);
    } else {
        n = crate::fs::getcwd(out)?;
        if n == 0 || n >= PATH_MAX || out.is_empty() {
            return Err(errno::EINVAL);
        }
        if n > 1 && out[n - 1] != b'/' {
            if n + 1 >= PATH_MAX {
                return Err(errno::EINVAL);
            }
            out[n] = b'/';
            n += 1;
        }
        let joined = n + path.len();
        if joined >= PATH_MAX {
            return Err(errno::EINVAL);
        }
        out[n..joined].copy_from_slice(path);
        let mut base = [0u8; PATH_MAX];
        base[..joined].copy_from_slice(&out[..joined]);
        let cn = normalize(out, &base[..joined]).ok_or(errno::EINVAL)?;
        if cn >= PATH_MAX {
            return Err(errno::EINVAL);
        }
        queue[..cn].copy_from_slice(&out[..cn]);
        qt = cn;
        n = cn;
        qh = 0;
    }
    loop {
        let mut s = qh;
        while s < qt && queue[s] == b'/' {
            s += 1;
        }
        let e = match queue[s..qt].iter().position(|&c| c == b'/') {
            Some(i) => s + i,
            None => qt,
        };
        let comp_len = e - s;
        let drained = e == qt;
        qh = e;
        if comp_len == 0 || &queue[s..e] == b"." {
            if drained {
                break;
            }
            continue;
        }
        if &queue[s..e] == b".." {
            let abs_now = n > 0 && out[0] == b'/';
            if n > 1 || (n > 0 && !abs_now) {
                n = pop_comp(out, n, abs_now);
            } else if n == 0 {
                if n + 2 > out.len() {
                    return Err(errno::EINVAL);
                }
                out[..2].copy_from_slice(b"..");
                n = 2;
            }
            if drained {
                break;
            }
            continue;
        }
        let mut comp = [0u8; 255];
        if comp_len > 255 {
            return Err(errno::EINVAL);
        }
        comp[..comp_len].copy_from_slice(&queue[s..e]);
        let comp = &comp[..comp_len];
        let mut cand = [0u8; PATH_MAX];
        cand[..n].copy_from_slice(&out[..n]);
        let mut cn = n;
        append_comp(&mut cand, &mut cn, comp).ok_or(errno::EINVAL)?;
        let mut link = [0u8; PATH_MAX];
        match fs::readlink(&cand[..cn + 1], &mut link) {
            Ok(k) => {
                hops += 1;
                if hops > SYMLINK_MAX {
                    return Err(errno::ELOOP);
                }
                let target = &link[..k];
                let mut newq = [0u8; PATH_MAX];
                let mut qn;
                if is_abs(target) {
                    if k >= PATH_MAX {
                        return Err(errno::EINVAL);
                    }
                    newq[..k].copy_from_slice(target);
                    qn = k;
                    n = 1;
                } else {
                    if k >= PATH_MAX {
                        return Err(errno::EINVAL);
                    }
                    newq[..k].copy_from_slice(target);
                    qn = k;
                }
                let tlen = qt - qh;
                if tlen > 0 {
                    if qn > 0 && newq[qn - 1] != b'/' {
                        if qn + 1 >= PATH_MAX {
                            return Err(errno::EINVAL);
                        }
                        newq[qn] = b'/';
                        qn += 1;
                    }
                    if qn + tlen >= PATH_MAX {
                        return Err(errno::EINVAL);
                    }
                    newq[qn..qn + tlen].copy_from_slice(&queue[qh..qt]);
                    qn += tlen;
                }
                queue[..qn].copy_from_slice(&newq[..qn]);
                qt = qn;
                qh = 0;
                continue;
            }
            Err(e) if e == errno::EINVAL => {
                append_comp(out, &mut n, comp).ok_or(errno::EINVAL)?;
            }
            Err(e) => return Err(e),
        }
        if drained {
            break;
        }
    }
    if n == 0 {
        if out.is_empty() {
            return Err(errno::EINVAL);
        }
        out[0] = b'.';
        n = 1;
    }
    let mut check = [0u8; PATH_MAX + 1];
    check[..n].copy_from_slice(&out[..n]);
    stat::stat(&check[..n + 1])?;
    Ok(n)
}
