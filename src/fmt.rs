pub fn u64_dec(v: u64, out: &mut [u8]) -> Option<usize> {
    if out.is_empty() {
        return None;
    }
    let mut tmp = [0u8; 20];
    let mut n = 0;
    let mut x = v;
    loop {
        tmp[n] = b'0' + (x % 10) as u8;
        n += 1;
        x /= 10;
        if x == 0 {
            break;
        }
    }
    if n > out.len() {
        return None;
    }
    for i in 0..n {
        out[i] = tmp[n - 1 - i];
    }
    Some(n)
}

pub fn u64_hex(v: u64, out: &mut [u8]) -> Option<usize> {
    if out.is_empty() {
        return None;
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut tmp = [0u8; 16];
    let mut n = 0;
    let mut x = v;
    loop {
        tmp[n] = HEX[(x & 0xF) as usize];
        n += 1;
        x >>= 4;
        if x == 0 {
            break;
        }
    }
    if n > out.len() {
        return None;
    }
    for i in 0..n {
        out[i] = tmp[n - 1 - i];
    }
    Some(n)
}

pub fn i64_dec(v: i64, out: &mut [u8]) -> Option<usize> {
    if v < 0 {
        if out.is_empty() {
            return None;
        }
        out[0] = b'-';
        let n = u64_dec(v.unsigned_abs(), &mut out[1..])?;
        Some(n + 1)
    } else {
        u64_dec(v as u64, out)
    }
}

fn digit_val(c: u8, radix: u32) -> Option<u32> {
    let v = match c {
        b'0'..=b'9' => (c - b'0') as u32,
        b'a'..=b'z' => (c - b'a') as u32 + 10,
        b'A'..=b'Z' => (c - b'A') as u32 + 10,
        _ => return None,
    };
    if v >= radix {
        return None;
    }
    Some(v)
}

pub fn parse_u64_radix(s: &[u8], radix: u32) -> Option<u64> {
    if s.is_empty() || !(2..=36).contains(&radix) {
        return None;
    }
    let mut acc: u64 = 0;
    let mut any = false;
    for &c in s {
        let d = digit_val(c, radix)?;
        acc = acc.checked_mul(radix as u64)?.checked_add(d as u64)?;
        any = true;
    }
    if any { Some(acc) } else { None }
}

pub fn parse_u64(s: &[u8]) -> Option<u64> {
    parse_u64_radix(s, 10)
}

pub fn parse_i64(s: &[u8]) -> Option<i64> {
    if let Some(rest) = s.strip_prefix(b"-") {
        let v = parse_u64_radix(rest, 10)?;
        if v > i64::MIN.unsigned_abs() {
            return None;
        }
        Some((v as i64).wrapping_neg())
    } else {
        let v = parse_u64(s)?;
        if v > i64::MAX as u64 {
            return None;
        }
        Some(v as i64)
    }
}

pub fn parse_hex(s: &[u8]) -> Option<u64> {
    let s = if s.len() >= 2 && (s[0] == b'0') && (s[1] == b'x' || s[1] == b'X') {
        &s[2..]
    } else {
        s
    };
    if s.is_empty() {
        return None;
    }
    parse_u64_radix(s, 16)
}

pub fn trim_ascii(s: &[u8]) -> &[u8] {
    let mut a = 0;
    let mut b = s.len();
    while a < b && (s[a] == b' ' || s[a] == b'\t' || s[a] == b'\r' || s[a] == b'\n') {
        a += 1;
    }
    while b > a && (s[b - 1] == b' ' || s[b - 1] == b'\t' || s[b - 1] == b'\r' || s[b - 1] == b'\n')
    {
        b -= 1;
    }
    &s[a..b]
}

pub fn u64_oct(v: u64, out: &mut [u8]) -> Option<usize> {
    if v == 0 {
        if out.is_empty() {
            return None;
        }
        out[0] = b'0';
        return Some(1);
    }
    let mut tmp = [0u8; 22];
    let mut n = 0;
    let mut v = v;
    while v != 0 {
        tmp[n] = b'0' + (v % 8) as u8;
        v /= 8;
        n += 1;
    }
    if out.len() < n {
        return None;
    }
    for i in 0..n {
        out[i] = tmp[n - 1 - i];
    }
    Some(n)
}

pub enum FmtArg<'a> {
    I(i64),
    U(u64),
    P(usize),
    S(&'a [u8]),
    F(f64),
}

impl FmtArg<'_> {
    fn as_i(&self) -> i64 {
        match self {
            FmtArg::I(v) => *v,
            FmtArg::U(v) => *v as i64,
            FmtArg::P(v) => *v as i64,
            FmtArg::F(v) => *v as i64,
            FmtArg::S(_) => 0,
        }
    }

    fn as_u(&self) -> u64 {
        match self {
            FmtArg::U(v) => *v,
            FmtArg::I(v) => *v as u64,
            FmtArg::P(v) => *v as u64,
            FmtArg::F(v) => *v as u64,
            FmtArg::S(_) => 0,
        }
    }
}

struct OutBuf<'a> {
    buf: &'a mut [u8],
    pos: usize,
    total: usize,
}

impl OutBuf<'_> {
    fn room(&self) -> bool {
        self.pos + 1 < self.buf.len()
    }

    fn byte(&mut self, c: u8) {
        if self.room() {
            self.buf[self.pos] = c;
            self.pos += 1;
        }
        self.total += 1;
    }

    fn slice(&mut self, s: &[u8]) {
        for &c in s {
            self.byte(c);
        }
    }

    fn finish(&mut self) -> usize {
        if !self.buf.is_empty() {
            self.buf[self.pos.min(self.buf.len() - 1)] = 0;
        }
        self.total
    }
}

pub fn f64_fixed(v: f64, prec: usize, out: &mut [u8]) -> Option<usize> {
    if v.is_nan() {
        if out.len() < 3 {
            return None;
        }
        out[..3].copy_from_slice(b"nan");
        return Some(3);
    }
    let neg = v < 0.0 || (v == 0.0 && f64::from_bits(v.to_bits()) == f64::NEG_INFINITY);
    if v.is_infinite() {
        let s: &[u8] = if neg { b"-inf" } else { b"inf" };
        if out.len() < s.len() {
            return None;
        }
        out[..s.len()].copy_from_slice(s);
        return Some(s.len());
    }
    let a = if neg { -v } else { v };
    let prec = prec.min(17);
    let mut tmp = [0u8; 64];
    let mut n = 0usize;
    if neg {
        tmp[n] = b'-';
        n += 1;
    }
    if a < 1e19 {
        let ip = a as u64;
        let mut dec = [0u8; 20];
        let mut dn = 0;
        let mut ip = ip;
        loop {
            dec[dn] = b'0' + (ip % 10) as u8;
            dn += 1;
            ip /= 10;
            if ip == 0 {
                break;
            }
        }
        for i in 0..dn {
            tmp[n] = dec[dn - 1 - i];
            n += 1;
        }
    } else {
        let mut digs = [0u8; 64];
        let mut dn = 0usize;
        let mut a = a;
        while a >= 1.0 && dn < digs.len() {
            let d = (a % 10.0) as u32;
            digs[dn] = b'0' + d as u8;
            dn += 1;
            a = (a - d as f64) / 10.0;
        }
        for i in 0..dn {
            tmp[n] = digs[dn - 1 - i];
            n += 1;
        }
    }
    if prec > 0 {
        tmp[n] = b'.';
        n += 1;
        let mut f = a - (a as u64) as f64;
        if a >= 1e19 {
            f = 0.0;
        }
        for _ in 0..prec {
            f *= 10.0;
            let d = if f >= 9.5 { 9 } else { f as u32 };
            tmp[n] = b'0' + d as u8;
            n += 1;
            f -= d as f64;
        }
    }
    if out.len() < n {
        return None;
    }
    out[..n].copy_from_slice(&tmp[..n]);
    Some(n)
}

fn pad(out: &mut OutBuf, c: u8, n: usize) {
    for _ in 0..n {
        out.byte(c);
    }
}

fn emit_num(
    out: &mut OutBuf,
    sign: Option<u8>,
    digits: &[u8],
    width: usize,
    prec: usize,
    zero_flag: bool,
    left: bool,
) {
    let mut buf = [0u8; 48];
    let mut n = 0usize;
    if let Some(s) = sign {
        buf[n] = s;
        n += 1;
    }
    let sig_zero = digits[0] == b'0' && digits.len() == 1 && prec == 0;
    let zeros = if sig_zero {
        0
    } else if digits.len() < prec {
        prec - digits.len()
    } else {
        0
    };
    for _ in 0..zeros.min(48 - n) {
        buf[n] = b'0';
        n += 1;
    }
    for &d in digits {
        if n < 48 {
            buf[n] = d;
            n += 1;
        }
    }
    let s = &buf[..n];
    if s.len() < width && !left && zero_flag {
        if n > 0 && (buf[0] == b'-' || buf[0] == b'+') {
            out.byte(buf[0]);
            pad(out, b'0', width - s.len());
            out.slice(&buf[1..n]);
        } else {
            pad(out, b'0', width - s.len());
            out.slice(s);
        }
        return;
    }
    if s.len() < width && !left {
        pad(out, b' ', width - s.len());
    }
    out.slice(s);
    if s.len() < width && left {
        pad(out, b' ', width - s.len());
    }
}

pub fn vsnprintf(out: &mut [u8], fmt: &[u8], args: &[FmtArg]) -> usize {
    let mut o = OutBuf {
        buf: out,
        pos: 0,
        total: 0,
    };
    let mut ai = 0usize;
    let mut i = 0usize;
    while i < fmt.len() {
        let c = fmt[i];
        if c != b'%' {
            o.byte(c);
            i += 1;
            continue;
        }
        i += 1;
        if i >= fmt.len() {
            break;
        }
        if fmt[i] == b'%' {
            o.byte(b'%');
            i += 1;
            continue;
        }
        let mut left = false;
        let mut zero_flag = false;
        let mut plus = false;
        loop {
            if i < fmt.len() && fmt[i] == b'-' {
                left = true;
                i += 1;
            } else if i < fmt.len() && fmt[i] == b'0' {
                zero_flag = true;
                i += 1;
            } else if i < fmt.len() && fmt[i] == b'+' {
                plus = true;
                i += 1;
            } else {
                break;
            }
        }
        let mut width = 0usize;
        if i < fmt.len() && fmt[i] == b'*' {
            width = args.get(ai).map(|a| a.as_i()).unwrap_or(0).max(0) as usize;
            ai += 1;
            i += 1;
        } else {
            while i < fmt.len() && fmt[i].is_ascii_digit() {
                width = width * 10 + (fmt[i] - b'0') as usize;
                i += 1;
            }
        }
        let mut prec: Option<usize> = None;
        if i < fmt.len() && fmt[i] == b'.' {
            i += 1;
            if i < fmt.len() && fmt[i] == b'*' {
                prec = Some(args.get(ai).map(|a| a.as_i()).unwrap_or(0).max(0) as usize);
                ai += 1;
                i += 1;
            } else {
                let mut p = 0usize;
                while i < fmt.len() && fmt[i].is_ascii_digit() {
                    p = p * 10 + (fmt[i] - b'0') as usize;
                    i += 1;
                }
                prec = Some(p);
            }
        }
        while i < fmt.len() && matches!(fmt[i], b'l' | b'h' | b'z' | b'j' | b't' | b'q') {
            i += 1;
        }
        if i >= fmt.len() {
            break;
        }
        let conv = fmt[i];
        i += 1;
        match conv {
            b'd' | b'i' => {
                let v = args.get(ai).map(|a| a.as_i()).unwrap_or(0);
                ai += 1;
                let neg = v < 0;
                let mag = if neg {
                    (v as i128).unsigned_abs() as u64
                } else {
                    v as u64
                };
                let mut d = [0u8; 20];
                let dn = u64_dec_body(mag, &mut d);
                let sign = if neg {
                    Some(b'-')
                } else if plus {
                    Some(b'+')
                } else {
                    None
                };
                emit_num(
                    &mut o,
                    sign,
                    &d[..dn],
                    width,
                    prec.unwrap_or(0),
                    zero_flag,
                    left,
                );
            }
            b'u' => {
                let v = args.get(ai).map(|a| a.as_u()).unwrap_or(0);
                ai += 1;
                let mut d = [0u8; 20];
                let dn = u64_dec_body(v, &mut d);
                emit_num(
                    &mut o,
                    None,
                    &d[..dn],
                    width,
                    prec.unwrap_or(0),
                    zero_flag,
                    left,
                );
            }
            b'x' | b'X' => {
                let v = args.get(ai).map(|a| a.as_u()).unwrap_or(0);
                ai += 1;
                let mut d = [0u8; 16];
                let dn = u64_hex_body(v, &mut d, conv == b'X');
                emit_num(
                    &mut o,
                    None,
                    &d[..dn],
                    width,
                    prec.unwrap_or(0),
                    zero_flag,
                    left,
                );
            }
            b'o' => {
                let v = args.get(ai).map(|a| a.as_u()).unwrap_or(0);
                ai += 1;
                let mut d = [0u8; 22];
                let dn = u64_oct(v, &mut d).unwrap_or(0);
                emit_num(
                    &mut o,
                    None,
                    &d[..dn],
                    width,
                    prec.unwrap_or(0),
                    zero_flag,
                    left,
                );
            }
            b'p' => {
                let v = args.get(ai).map(|a| a.as_u()).unwrap_or(0);
                ai += 1;
                let mut d = [0u8; 18];
                let dn = u64_hex_body(v, &mut d, false);
                if v == 0 {
                    o.slice(b"(nil)");
                } else {
                    o.slice(b"0x");
                    o.slice(&d[..dn]);
                    let used = o.total;
                    if used < width {
                        pad(&mut o, b' ', width - used);
                    }
                }
            }
            b's' => {
                let s: &[u8] = match args.get(ai) {
                    Some(FmtArg::S(s)) => s,
                    _ => b"(null)",
                };
                ai += 1;
                let s = match prec {
                    Some(p) if s.len() > p => &s[..p],
                    _ => s,
                };
                if s.len() < width && !left {
                    pad(&mut o, b' ', width - s.len());
                }
                o.slice(s);
                if s.len() < width && left {
                    pad(&mut o, b' ', width - s.len());
                }
            }
            b'c' => {
                let v = args.get(ai).map(|a| a.as_i()).unwrap_or(0) as u32;
                ai += 1;
                if v < 128 {
                    let b = [v as u8];
                    if (b[0] as usize) < width && !left {
                        pad(&mut o, b' ', width - 1);
                    }
                    o.byte(b[0]);
                    if 1usize < width && left {
                        pad(&mut o, b' ', width - 1);
                    }
                }
            }
            b'f' => {
                let v = args
                    .get(ai)
                    .map(|a| match a {
                        FmtArg::F(f) => *f,
                        FmtArg::I(x) => *x as f64,
                        FmtArg::U(x) => *x as f64,
                        _ => 0.0,
                    })
                    .unwrap_or(0.0);
                ai += 1;
                emit_float(
                    &mut o,
                    v,
                    &FloatSpec {
                        prec: prec.unwrap_or(6),
                        strip: false,
                        width,
                        left,
                        zero_flag,
                        plus,
                    },
                );
            }
            b'g' => {
                let v = args
                    .get(ai)
                    .map(|a| match a {
                        FmtArg::F(f) => *f,
                        FmtArg::I(x) => *x as f64,
                        FmtArg::U(x) => *x as f64,
                        _ => 0.0,
                    })
                    .unwrap_or(0.0);
                ai += 1;
                let p = prec.unwrap_or(6);
                emit_float(
                    &mut o,
                    v,
                    &FloatSpec {
                        prec: p,
                        strip: true,
                        width,
                        left,
                        zero_flag,
                        plus,
                    },
                );
            }
            _ => {
                o.byte(b'%');
                o.byte(conv);
            }
        }
    }
    o.finish()
}

fn u64_dec_body(v: u64, d: &mut [u8]) -> usize {
    if v == 0 {
        d[0] = b'0';
        return 1;
    }
    let mut n = 0;
    let mut v = v;
    while v != 0 {
        d[n] = b'0' + (v % 10) as u8;
        v /= 10;
        n += 1;
    }
    for i in 0..n / 2 {
        d.swap(i, n - 1 - i);
    }
    n
}

fn u64_hex_body(v: u64, d: &mut [u8], upper: bool) -> usize {
    if v == 0 {
        d[0] = b'0';
        return 1;
    }
    const LOW: &[u8] = b"0123456789abcdef";
    const UP: &[u8] = b"0123456789ABCDEF";
    let mut n = 0;
    let mut v = v;
    while v != 0 {
        let q = (v % 16) as usize;
        d[n] = if upper { UP[q] } else { LOW[q] };
        v /= 16;
        n += 1;
    }
    for i in 0..n / 2 {
        d.swap(i, n - 1 - i);
    }
    n
}

struct FloatSpec {
    prec: usize,
    strip: bool,
    width: usize,
    left: bool,
    zero_flag: bool,
    plus: bool,
}

fn emit_float(o: &mut OutBuf, v: f64, spec: &FloatSpec) {
    let prec = spec.prec;
    let strip = spec.strip;
    let width = spec.width;
    let left = spec.left;
    let zero_flag = spec.zero_flag;
    let plus = spec.plus;
    let mut tmp = [0u8; 96];
    let mut n = match f64_fixed(v, prec, &mut tmp) {
        Some(k) => k,
        None => {
            pad(o, b'?', width.max(1));
            return;
        }
    };
    let is_word = tmp[1..n].starts_with(b"nan") || tmp[1..n].starts_with(b"inf");
    if plus && tmp[0] != b'-' && !is_word {
        for i in (0..n).rev() {
            tmp[i + 1] = tmp[i];
        }
        tmp[0] = b'+';
        n += 1;
    }
    let mut s: &[u8] = &tmp[..n];
    if strip {
        s = strip_zeros(s);
    }
    if s.len() < width && !left && zero_flag && (s[0] == b'-' || s[0] == b'+') {
        o.byte(s[0]);
        pad(o, b'0', width - s.len());
        o.slice(&s[1..]);
        return;
    }
    if s.len() < width && !left {
        pad(o, b' ', width - s.len());
    }
    o.slice(s);
    if s.len() < width && left {
        pad(o, b' ', width - s.len());
    }
}

fn strip_zeros(s: &[u8]) -> &[u8] {
    if !s.contains(&b'.') {
        return s;
    }
    let mut end = s.len();
    while end > 0 && s[end - 1] == b'0' {
        end -= 1;
    }
    if end > 0 && s[end - 1] == b'.' {
        end -= 1;
    }
    &s[..end]
}
