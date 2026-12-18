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
