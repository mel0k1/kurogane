use crate::errno::{self, Errno};
use crate::fmt::{FmtArg, vsnprintf};
use crate::fs;
use crate::io::{self, Fd};
use core::sync::atomic::{AtomicU32, Ordering};

pub const SEEK_SET: i32 = 0;
pub const SEEK_CUR: i32 = 1;
pub const SEEK_END: i32 = 2;

const MODE_READ: u8 = 1;
const MODE_WRITE: u8 = 2;
const MODE_APPEND: u8 = 4;
const MODE_RDWR: u8 = 8;

pub const IONBF: i32 = 0;
pub const IOLBF: i32 = 1;
pub const IOFBF: i32 = 2;

const RBUF: usize = 1024;
const WBUF: usize = 4096;

pub struct FILE {
    fd: Fd,
    #[allow(dead_code)]
    mode: u8,
    kind: i32,
    rbuf: [u8; RBUF],
    rpos: usize,
    rlen: usize,
    wbuf: [u8; WBUF],
    wlen: usize,
    pb: i32,
    err: bool,
    eof: bool,
    lock: AtomicU32,
}

unsafe impl Send for FILE {}

impl FILE {
    pub const fn from_fd(fd: i32, mode: u8) -> FILE {
        FILE {
            fd: Fd(fd),
            mode,
            kind: IOFBF,
            rbuf: [0; RBUF],
            rpos: 0,
            rlen: 0,
            wbuf: [0; WBUF],
            wlen: 0,
            pb: -1,
            err: false,
            eof: false,
            lock: AtomicU32::new(0),
        }
    }

    pub fn fd(&self) -> i32 {
        self.fd.0
    }

    fn fill(&mut self) -> bool {
        if self.pb >= 0 {
            return true;
        }
        if self.rpos < self.rlen {
            return true;
        }
        match io::read(self.fd, &mut self.rbuf) {
            Ok(0) => {
                self.eof = true;
                false
            }
            Ok(n) => {
                self.rpos = 0;
                self.rlen = n;
                true
            }
            Err(_) => {
                self.err = true;
                false
            }
        }
    }

    pub fn getc(&mut self) -> i32 {
        if self.pb >= 0 {
            let c = self.pb;
            self.pb = -1;
            return c;
        }
        if !self.fill() {
            return -1;
        }
        let c = self.rbuf[self.rpos];
        self.rpos += 1;
        c as i32
    }

    pub fn ungetc(&mut self, c: u8) -> i32 {
        if self.pb >= 0 {
            return -1;
        }
        self.pb = c as i32;
        self.eof = false;
        0
    }

    pub fn fgets(&mut self, out: &mut [u8]) -> Option<usize> {
        if out.len() < 2 {
            return None;
        }
        let mut n = 0usize;
        while n + 1 < out.len() {
            let c = match self.getc() {
                -1 => break,
                c => c as u8,
            };
            out[n] = c;
            n += 1;
            if c == b'\n' {
                break;
            }
        }
        if n == 0 {
            None
        } else {
            out[n] = 0;
            Some(n)
        }
    }

    pub fn flush(&mut self) -> Result<(), Errno> {
        if self.wlen == 0 {
            return Ok(());
        }
        let n = self.wlen;
        self.wlen = 0;
        io::write_all(self.fd, &self.wbuf[..n])?;
        Ok(())
    }

    pub fn putc(&mut self, c: u8) -> Result<(), Errno> {
        if self.kind == IONBF {
            io::write_all(self.fd, &[c]).map(|_| ())
        } else {
            self.wbuf[self.wlen] = c;
            self.wlen += 1;
            let flush = self.kind == IOLBF && c == b'\n' || self.wlen == WBUF;
            if flush {
                self.flush()?;
            }
            Ok(())
        }
    }

    pub fn fputs(&mut self, s: &[u8]) -> Result<(), Errno> {
        if self.kind == IONBF {
            io::write_all(self.fd, s).map(|_| ())
        } else {
            for &c in s {
                self.putc(c)?;
            }
            Ok(())
        }
    }

    pub fn fread(&mut self, out: &mut [u8]) -> usize {
        if self.flush().is_err() {
            return 0;
        }
        let mut n = 0usize;
        if self.pb >= 0 && !out.is_empty() {
            out[0] = self.pb as u8;
            self.pb = -1;
            n = 1;
        }
        while n < out.len() {
            if self.rpos < self.rlen {
                let take = (self.rlen - self.rpos).min(out.len() - n);
                out[n..n + take].copy_from_slice(&self.rbuf[self.rpos..self.rpos + take]);
                self.rpos += take;
                n += take;
                continue;
            }
            if out.len() - n >= RBUF {
                match io::read(self.fd, &mut out[n..]) {
                    Ok(0) => {
                        self.eof = true;
                        break;
                    }
                    Ok(k) => {
                        n += k;
                        continue;
                    }
                    Err(_) => {
                        self.err = true;
                        break;
                    }
                }
            }
            match io::read(self.fd, &mut self.rbuf) {
                Ok(0) => {
                    self.eof = true;
                    break;
                }
                Ok(k) => {
                    self.rpos = 0;
                    self.rlen = k;
                }
                Err(_) => {
                    self.err = true;
                    break;
                }
            }
        }
        n
    }

    pub fn fwrite(&mut self, data: &[u8]) -> usize {
        if self.kind == IONBF {
            match io::write_all(self.fd, data) {
                Ok(n) => n,
                Err(_) => {
                    self.err = true;
                    0
                }
            }
        } else {
            let mut n = 0usize;
            for &c in data {
                if self.wlen == WBUF && self.flush().is_err() {
                    self.err = true;
                    break;
                }
                self.wbuf[self.wlen] = c;
                self.wlen += 1;
                n += 1;
                if self.kind == IOLBF && c == b'\n' && self.flush().is_err() {
                    self.err = true;
                    break;
                }
            }
            n
        }
    }

    pub fn fseek(&mut self, off: i64, whence: i32) -> i32 {
        if self.flush().is_err() {
            return -1;
        }
        match io::lseek(self.fd, off, whence) {
            Ok(_) => {
                self.rpos = 0;
                self.rlen = 0;
                self.pb = -1;
                self.eof = false;
                0
            }
            Err(e) => {
                errno::set_errno(e);
                -1
            }
        }
    }

    pub fn ftell(&mut self) -> i64 {
        let base = match io::lseek(self.fd, 0, SEEK_CUR) {
            Ok(v) => v,
            Err(e) => {
                errno::set_errno(e);
                return -1;
            }
        };
        base - self.rlen as i64 + self.rpos as i64 + self.wlen as i64
    }

    pub fn rewind(&mut self) {
        self.fseek(0, SEEK_SET);
        self.err = false;
        self.eof = false;
    }

    pub fn feof(&self) -> bool {
        self.eof
    }

    pub fn ferror(&self) -> bool {
        self.err
    }

    pub fn clearerr(&mut self) {
        self.eof = false;
        self.err = false;
    }

    pub fn setvbuf(&mut self, mode: i32) -> i32 {
        if mode != IONBF && mode != IOLBF && mode != IOFBF {
            errno::set_errno(errno::EINVAL);
            return -1;
        }
        self.kind = mode;
        0
    }

    pub fn lock(&self) {
        while self
            .lock
            .compare_exchange(0, 1, Ordering::Acquire, Ordering::Acquire)
            .is_err()
        {}
    }

    pub fn unlock(&self) {
        self.lock.store(0, Ordering::Release);
    }

    pub fn trylock(&self) -> bool {
        self.lock
            .compare_exchange(0, 1, Ordering::Acquire, Ordering::Acquire)
            .is_ok()
    }
}

fn parse_mode(mode: &[u8]) -> Option<(i32, u8)> {
    if mode.is_empty() {
        return None;
    }
    let mut flags: i32;
    let mut m: u8;
    match mode[0] {
        b'r' => {
            m = MODE_READ;
            flags = io::O_RDONLY;
        }
        b'w' => {
            m = MODE_WRITE | MODE_RDWR;
            flags = io::O_WRONLY | io::O_CREAT | io::O_TRUNC;
        }
        b'a' => {
            m = MODE_APPEND | MODE_RDWR;
            flags = io::O_WRONLY | io::O_CREAT | io::O_APPEND;
        }
        _ => return None,
    }
    for &c in &mode[1..] {
        match c {
            b'+' => {
                flags = (flags & !io::O_ACCMODE) | io::O_RDWR;
                m |= MODE_READ | MODE_WRITE | MODE_RDWR;
            }
            b'b' => {}
            _ => {}
        }
    }
    if m & MODE_APPEND != 0 {
        m |= MODE_WRITE;
    }
    Some((flags, m))
}

pub fn fopen(path: &[u8], mode: &[u8]) -> Result<FILE, Errno> {
    let (flags, m) = match parse_mode(mode) {
        Some(v) => v,
        None => return Err(errno::EINVAL),
    };
    let mut open_flags = flags;
    if m & MODE_APPEND != 0 {
        open_flags |= io::O_APPEND;
    }
    let fd = io::open(path, open_flags, 0o644)?;
    Ok(FILE::from_fd(fd.0, m))
}

pub fn fdopen(fd: i32, mode: &[u8]) -> Result<FILE, Errno> {
    let (_, m) = match parse_mode(mode) {
        Some(v) => v,
        None => return Err(errno::EINVAL),
    };
    Ok(FILE::from_fd(fd, m))
}

pub fn fclose(mut f: FILE) -> i32 {
    let _ = f.flush();
    match io::close(f.fd) {
        Ok(_) => 0,
        Err(e) => {
            errno::set_errno(e);
            -1
        }
    }
}

pub fn fflush(f: Option<&mut FILE>) -> i32 {
    match f {
        Some(f) => match f.flush() {
            Ok(_) => 0,
            Err(e) => {
                errno::set_errno(e);
                -1
            }
        },
        None => 0,
    }
}

pub fn flockfile(f: &FILE) {
    f.lock();
}

pub fn funlockfile(f: &FILE) {
    f.unlock();
}

pub fn ftrylockfile(f: &FILE) -> i32 {
    if f.trylock() { 0 } else { -1 }
}

pub fn fprintf(f: &mut FILE, fmt: &[u8], args: &[FmtArg]) -> i32 {
    let mut stack = [0u8; 512];
    let total = vsnprintf(&mut stack, fmt, args);
    if total < stack.len() {
        let end = stack.iter().position(|&c| c == 0).unwrap_or(total);
        f.fwrite(&stack[..end]) as i32
    } else {
        let p = match crate::mem::malloc(total + 1) {
            Ok(p) => p,
            Err(e) => {
                errno::set_errno(e);
                return -1;
            }
        };
        let n = vsnprintf(
            unsafe { core::slice::from_raw_parts_mut(p, total + 1) },
            fmt,
            args,
        );
        let r = f.fwrite(unsafe { core::slice::from_raw_parts(p, n) });
        crate::mem::free(p);
        r as i32
    }
}

pub fn sprintf(buf: &mut [u8], fmt: &[u8], args: &[FmtArg]) -> i32 {
    vsnprintf(buf, fmt, args) as i32
}

pub fn snprintf(buf: &mut [u8], fmt: &[u8], args: &[FmtArg]) -> i32 {
    vsnprintf(buf, fmt, args) as i32
}

pub fn puts(f: &mut FILE, s: &[u8]) -> i32 {
    if f.fputs(s).is_err() || f.putc(b'\n').is_err() {
        return -1;
    }
    0
}

pub enum ScanArg<'a> {
    I(&'a mut i64),
    U(&'a mut u64),
    S(&'a mut [u8]),
    C(&'a mut u8),
}

pub fn fscanf(f: &mut FILE, fmt: &[u8], args: &mut [ScanArg]) -> i32 {
    let mut ai = 0usize;
    let mut matched = 0i32;
    let mut i = 0usize;
    while i < fmt.len() {
        let c = fmt[i];
        if c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' {
            skip_ws_file(f);
            i += 1;
            continue;
        }
        if c != b'%' {
            let g = f.getc();
            if g != c as i32 {
                if g == -1 {
                    f.ungetc(0);
                } else {
                    f.ungetc(g as u8);
                }
                return if matched == 0 { -1 } else { matched };
            }
            i += 1;
            continue;
        }
        i += 1;
        if i >= fmt.len() {
            break;
        }
        if fmt[i] == b'%' {
            if f.getc() != b'%' as i32 {
                return if matched == 0 { -1 } else { matched };
            }
            i += 1;
            continue;
        }
        let conv = fmt[i];
        i += 1;
        if ai >= args.len() {
            break;
        }
        let ok = match conv {
            b'd' | b'i' => scan_int(f).map(|v| {
                if let ScanArg::I(out) = &mut args[ai] {
                    **out = v;
                }
            }),
            b'u' => scan_uint(f, 10).map(|v| {
                if let ScanArg::U(out) = &mut args[ai] {
                    **out = v;
                }
            }),
            b'x' => scan_uint(f, 16).map(|v| {
                if let ScanArg::U(out) = &mut args[ai] {
                    **out = v;
                }
            }),
            b's' => {
                if let ScanArg::S(out) = &mut args[ai] {
                    scan_word(f, out)
                } else {
                    None
                }
            }
            b'c' => match f.getc() {
                -1 => None,
                g => {
                    if let ScanArg::C(out) = &mut args[ai] {
                        **out = g as u8;
                    }
                    Some(())
                }
            },
            _ => Some(()),
        };
        match ok {
            Some(()) => {
                matched += 1;
            }
            None => {
                return if matched == 0 { -1 } else { matched };
            }
        }
        ai += 1;
    }
    matched
}

fn ws(c: i32) -> bool {
    c == b' ' as i32 || c == b'\t' as i32 || c == b'\n' as i32 || c == b'\r' as i32
}

fn skip_ws_file(f: &mut FILE) {
    loop {
        let c = f.getc();
        if c == -1 {
            return;
        }
        if !ws(c) {
            f.ungetc(c as u8);
            return;
        }
    }
}

fn scan_int(f: &mut FILE) -> Option<i64> {
    skip_ws_file(f);
    let mut neg = false;
    let mut first = true;
    let mut v: i64 = 0;
    let mut any = false;
    loop {
        let c = match f.getc() {
            -1 => break,
            c => c as u8,
        };
        if first && (c == b'-' || c == b'+') {
            neg = c == b'-';
            first = false;
            any = true;
            continue;
        }
        first = false;
        if c.is_ascii_digit() {
            v = v.wrapping_mul(10).wrapping_add((c - b'0') as i64);
            any = true;
        } else {
            f.ungetc(c);
            break;
        }
    }
    if !any {
        return None;
    }
    Some(if neg { -v } else { v })
}

fn scan_uint(f: &mut FILE, radix: u32) -> Option<u64> {
    skip_ws_file(f);
    let mut v: u64 = 0;
    let mut any = false;
    let mut just_zero = false;
    loop {
        let c = match f.getc() {
            -1 => break,
            c => c as u8,
        };
        if just_zero && radix == 16 && (c == b'x' || c == b'X') {
            just_zero = false;
            continue;
        }
        let d = match c {
            b'0'..=b'9' => (c - b'0') as u32,
            b'a'..=b'f' => (c - b'a') as u32 + 10,
            b'A'..=b'F' => (c - b'A') as u32 + 10,
            _ => {
                f.ungetc(c);
                break;
            }
        };
        if d >= radix {
            f.ungetc(c);
            break;
        }
        v = v.wrapping_mul(radix as u64).wrapping_add(d as u64);
        any = true;
        just_zero = c == b'0' && v == 0;
    }
    if !any { None } else { Some(v) }
}

fn scan_word(f: &mut FILE, out: &mut [u8]) -> Option<()> {
    skip_ws_file(f);
    let mut n = 0usize;
    loop {
        let c = match f.getc() {
            -1 => break,
            c => c as u8,
        };
        if ws(c as i32) {
            f.ungetc(c);
            break;
        }
        if n + 1 < out.len() {
            out[n] = c;
            n += 1;
        }
    }
    if n == 0 {
        None
    } else {
        out[n] = 0;
        Some(())
    }
}

pub fn sscanf(data: &[u8], fmt: &[u8], args: &mut [ScanArg]) -> i32 {
    let mut pos = 0usize;
    let mut matched = 0i32;
    let mut ai = 0usize;
    let mut i = 0usize;
    while i < fmt.len() {
        let c = fmt[i];
        if c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' {
            while pos < data.len() && ws(data[pos] as i32) {
                pos += 1;
            }
            i += 1;
            continue;
        }
        if c != b'%' {
            while pos < data.len() && ws(data[pos] as i32) {
                pos += 1;
            }
            if pos < data.len() && data[pos] == c {
                pos += 1;
            }
            i += 1;
            continue;
        }
        i += 1;
        if i >= fmt.len() {
            break;
        }
        if fmt[i] == b'%' {
            i += 1;
            continue;
        }
        let conv = fmt[i];
        i += 1;
        if ai >= args.len() {
            break;
        }
        while pos < data.len() && ws(data[pos] as i32) {
            pos += 1;
        }
        let ok = match conv {
            b'd' | b'i' => {
                let s = take_token(data, &mut pos, &token_num);
                s.and_then(|s| crate::fmt::parse_i64(s.as_ref())).map(|v| {
                    if let ScanArg::I(out) = &mut args[ai] {
                        **out = v;
                    }
                })
            }
            b'u' => {
                let s = take_token(data, &mut pos, &token_num);
                s.and_then(|s| crate::fmt::parse_u64(s.as_ref())).map(|v| {
                    if let ScanArg::U(out) = &mut args[ai] {
                        **out = v;
                    }
                })
            }
            b'x' => {
                let s = take_token(data, &mut pos, &token_num);
                s.and_then(|s| crate::fmt::parse_hex(s.as_ref())).map(|v| {
                    if let ScanArg::U(out) = &mut args[ai] {
                        **out = v;
                    }
                })
            }
            b's' => {
                if let ScanArg::S(out) = &mut args[ai] {
                    let mut n = 0usize;
                    while pos < data.len() && !ws(data[pos] as i32) {
                        if n + 1 < out.len() {
                            out[n] = data[pos];
                            n += 1;
                        }
                        pos += 1;
                    }
                    if n == 0 {
                        None
                    } else {
                        out[n] = 0;
                        Some(())
                    }
                } else {
                    None
                }
            }
            b'c' => {
                if pos < data.len() {
                    if let ScanArg::C(out) = &mut args[ai] {
                        **out = data[pos];
                    }
                    pos += 1;
                    Some(())
                } else {
                    None
                }
            }
            _ => Some(()),
        };
        match ok {
            Some(_) => matched += 1,
            None => return if matched == 0 { -1 } else { matched },
        }
        ai += 1;
    }
    matched
}

fn token_num(b: u8) -> bool {
    b.is_ascii_digit()
        || b == b'-'
        || b == b'+'
        || b == b'x'
        || (b'a'..=b'f').contains(&b)
        || (b'A'..=b'F').contains(&b)
}

fn take_token(data: &[u8], pos: &mut usize, pred: &dyn Fn(u8) -> bool) -> Option<Vec8> {
    let mut v = Vec8::new();
    while *pos < data.len() && pred(data[*pos]) {
        v.push(data[*pos]);
        *pos += 1;
    }
    if v.len == 0 { None } else { Some(v) }
}

struct Vec8 {
    bytes: [u8; 32],
    len: usize,
}

impl Vec8 {
    fn new() -> Vec8 {
        Vec8 {
            bytes: [0; 32],
            len: 0,
        }
    }

    fn push(&mut self, c: u8) {
        if self.len < 32 {
            self.bytes[self.len] = c;
            self.len += 1;
        }
    }
}

impl AsRef<[u8]> for Vec8 {
    fn as_ref(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

pub static STDIN_HOLDER: Holder = Holder::new(0, MODE_READ);
pub static STDOUT_HOLDER: Holder = Holder::new(1, MODE_WRITE | MODE_RDWR);
pub static STDERR_HOLDER: Holder = Holder::new(2, MODE_WRITE | MODE_RDWR);

pub struct Holder {
    cell: core::cell::UnsafeCell<FILE>,
}

unsafe impl Send for Holder {}
unsafe impl Sync for Holder {}

impl Holder {
    const fn new(fd: i32, mode: u8) -> Holder {
        Holder {
            cell: core::cell::UnsafeCell::new(FILE::from_fd(fd, mode)),
        }
    }

    #[allow(clippy::mut_from_ref)]
    pub fn get(&self) -> &mut FILE {
        unsafe { &mut *self.cell.get() }
    }
}

pub fn stdin() -> &'static mut FILE {
    STDIN_HOLDER.get()
}

pub fn stdout() -> &'static mut FILE {
    STDOUT_HOLDER.get()
}

pub fn stderr() -> &'static mut FILE {
    unsafe { &mut *STDERR_HOLDER.cell.get() }
}

pub fn remove(path: &[u8]) -> i32 {
    match fs::unlink(path) {
        Ok(_) => 0,
        Err(e) => {
            errno::set_errno(e);
            -1
        }
    }
}
