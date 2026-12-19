use crate::io;
use core::sync::atomic::{AtomicBool, Ordering};

pub const TM_ZONE_MAX: usize = 32;

#[derive(Clone, Copy, PartialEq)]
pub struct Tm {
    pub sec: i64,
    pub min: i64,
    pub hour: i64,
    pub mday: i64,
    pub mon: i64,
    pub year: i64,
    pub wday: i64,
    pub yday: i64,
    pub isdst: bool,
    pub gmtoff: i64,
    pub zone: [u8; TM_ZONE_MAX],
    pub zone_len: usize,
}

impl Default for Tm {
    fn default() -> Tm {
        Tm::new()
    }
}

impl Tm {
    pub const fn new() -> Tm {
        Tm {
            sec: 0,
            min: 0,
            hour: 0,
            mday: 1,
            mon: 0,
            year: 70,
            wday: 4,
            yday: 0,
            isdst: false,
            gmtoff: 0,
            zone: [0; TM_ZONE_MAX],
            zone_len: 0,
        }
    }

    pub fn zone_name(&self) -> &[u8] {
        &self.zone[..self.zone_len]
    }
}

const DAYS_IN_MONTH: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
const WEEK_DAYS: [&[u8]; 7] = [
    b"Sunday",
    b"Monday",
    b"Tuesday",
    b"Wednesday",
    b"Thursday",
    b"Friday",
    b"Saturday",
];
const MONTHS: [&[u8]; 12] = [
    b"January",
    b"February",
    b"March",
    b"April",
    b"May",
    b"June",
    b"July",
    b"August",
    b"September",
    b"October",
    b"November",
    b"December",
];

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn gmtime(secs: i64) -> Tm {
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    let mut tm = Tm::new();
    tm.year = y - 1900;
    tm.mon = m - 1;
    tm.mday = d;
    tm.hour = rem / 3600;
    tm.min = (rem % 3600) / 60;
    tm.sec = rem % 60;
    tm.wday = (days + 4).rem_euclid(7);
    let jan1 = days_from_civil(y, 1, 1);
    tm.yday = days - jan1;
    tm.zone_len = copy_zone(&mut tm.zone, b"UTC");
    tm
}

fn copy_zone(dst: &mut [u8; TM_ZONE_MAX], src: &[u8]) -> usize {
    let n = src.len().min(TM_ZONE_MAX);
    dst[..n].copy_from_slice(&src[..n]);
    n
}

#[derive(Clone, Copy)]
struct TtInfo {
    gmtoff: i32,
    isdst: bool,
    abbr: [u8; TM_ZONE_MAX],
    abbr_len: usize,
}

#[derive(Clone, Copy)]
struct Rule {
    m: i64,
    w: i64,
    d: i64,
    time: i64,
}

pub struct TzData {
    transitions: [i64; 96],
    ttindexes: [u8; 96],
    ntrans: usize,
    ttis: [TtInfo; 8],
    ntt: usize,
    default_idx: usize,
    has_dst: bool,
    dst_start: Rule,
    dst_end: Rule,
}

impl TzData {
    fn new() -> TzData {
        TzData {
            transitions: [0; 96],
            ttindexes: [0; 96],
            ntrans: 0,
            ttis: [TtInfo::empty(); 8],
            ntt: 0,
            default_idx: 0,
            has_dst: false,
            dst_start: Rule {
                m: 3,
                w: 2,
                d: 0,
                time: 7200,
            },
            dst_end: Rule {
                m: 11,
                w: 1,
                d: 0,
                time: 7200,
            },
        }
    }

    fn pick(&self, secs: i64) -> usize {
        if self.has_dst && self.ntt >= 2 {
            let std_off = self.ttis[self.default_idx].gmtoff as i64;
            let dst_off = self.ttis[1].gmtoff as i64;
            let y = civil_from_days(secs.div_euclid(86400)).0;
            let start_utc = rule_epoch(y, self.dst_start) - std_off;
            let end_utc = rule_epoch(y, self.dst_end) - dst_off;
            if start_utc <= end_utc {
                if secs >= start_utc && secs < end_utc {
                    return 1;
                }
            } else if secs >= start_utc || secs < end_utc {
                return 1;
            }
            return self.default_idx;
        }
        let mut idx = self.default_idx;
        for i in 0..self.ntrans {
            if secs >= self.transitions[i] {
                idx = self.ttindexes[i] as usize;
            } else {
                break;
            }
        }
        idx.min(self.ntt.saturating_sub(1))
    }
}

impl TtInfo {
    const fn empty() -> TtInfo {
        TtInfo {
            gmtoff: 0,
            isdst: false,
            abbr: [0; TM_ZONE_MAX],
            abbr_len: 0,
        }
    }
}

pub fn parse_tzif(data: &[u8]) -> Option<TzData> {
    if data.len() < 44 || &data[0..4] != b"TZif" {
        return None;
    }
    let ver = data[4];
    if ver == 2 || ver == 3 || ver == 4 {
        return parse_tzif_block(data, true);
    }
    parse_tzif_block(data, false)
}

fn parse_tzif_block(data: &[u8], v2: bool) -> Option<TzData> {
    let mut pos = 20usize;
    let read_u32 =
        |p: usize| -> u32 { u32::from_be_bytes([data[p], data[p + 1], data[p + 2], data[p + 3]]) };
    let read_u64 = |p: usize| -> u64 {
        u64::from_be_bytes([
            data[p],
            data[p + 1],
            data[p + 2],
            data[p + 3],
            data[p + 4],
            data[p + 5],
            data[p + 6],
            data[p + 7],
        ])
    };
    let _ = read_u32(pos) as usize;
    let _ = read_u32(pos + 4) as usize;
    let _ = read_u32(pos + 8) as usize;
    let timecnt = read_u32(pos + 12) as usize;
    let typecnt = read_u32(pos + 16) as usize;
    let charcnt = read_u32(pos + 20) as usize;
    pos += 24;
    if typecnt == 0 || typecnt > 255 {
        return None;
    }
    let mut tz = TzData::new();
    tz.ntt = typecnt;
    let tsize = if v2 { 8 } else { 4 };
    for _ in 0..timecnt {
        if pos + tsize + 1 > data.len() {
            return None;
        }
        let at = if v2 {
            read_u64(pos) as i64
        } else {
            read_u32(pos) as i32 as i64
        };
        let idx = data[pos + tsize] as usize;
        pos += tsize + 1;
        if tz.ntrans < 96 && idx < typecnt {
            tz.transitions[tz.ntrans] = at;
            tz.ttindexes[tz.ntrans] = idx as u8;
            tz.ntrans += 1;
        }
    }
    let mut abbrinds = [0usize; 8];
    for i in 0..typecnt {
        if pos + 6 > data.len() {
            return None;
        }
        let gmtoff = i32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
        let isdst = data[pos + 4] != 0;
        let abbrind = data[pos + 5] as usize;
        pos += 6;
        let mut ti = TtInfo::empty();
        ti.gmtoff = gmtoff;
        ti.isdst = isdst;
        tz.ttis[i] = ti;
        abbrinds[i] = abbrind;
    }
    let abbr_region0 = pos;
    for i in 0..typecnt {
        let abbrind = abbrinds[i];
        if abbrind < charcnt && abbr_region0 + abbrind < data.len() {
            let mut n = 0usize;
            while abbrind + n < charcnt && n < TM_ZONE_MAX {
                let c = data[abbr_region0 + abbrind + n];
                if c == 0 {
                    break;
                }
                tz.ttis[i].abbr[n] = c;
                n += 1;
            }
            tz.ttis[i].abbr_len = n;
        }
    }
    let mut best: Option<usize> = None;
    for (i, ti) in tz.ttis.iter().enumerate().take(typecnt) {
        if ti.gmtoff == 0 && !ti.isdst {
            best = Some(i);
            break;
        }
    }
    tz.default_idx = best.unwrap_or(0);
    Some(tz)
}

pub fn offset_for(tz: &TzData, secs: i64) -> (i64, bool, Vec8Zone) {
    let idx = tz.pick(secs);
    let ti = tz.ttis[idx];
    let mut z = Vec8Zone::new();
    z.len = ti.abbr_len;
    z.bytes[..z.len].copy_from_slice(&ti.abbr[..z.len]);
    (ti.gmtoff as i64, ti.isdst, z)
}

pub struct Vec8Zone {
    pub bytes: [u8; TM_ZONE_MAX],
    pub len: usize,
}

impl Vec8Zone {
    fn new() -> Vec8Zone {
        Vec8Zone {
            bytes: [0; TM_ZONE_MAX],
            len: 0,
        }
    }
}

impl PartialEq<&[u8]> for Vec8Zone {
    fn eq(&self, other: &&[u8]) -> bool {
        self.bytes[..self.len] == **other
    }
}

struct TzRule {
    name: [u8; TM_ZONE_MAX],
    name_len: usize,
}

fn parse_posix_tz(tz: &[u8]) -> Option<TzData> {
    let mut tzd = TzData::new();
    let mut i = 0usize;
    let std = parse_tz_name(tz, &mut i)?;
    let off = parse_tz_offset(tz, &mut i)?;
    tzd.ntt = 1;
    tzd.ttis[0] = tt_from(std, off, false);
    tzd.default_idx = 0;
    if i < tz.len() && tz[i] != 0 {
        let dst = parse_tz_name(tz, &mut i)?;
        let doff = if i < tz.len() && (tz[i] == b',' || tz[i] == 0) {
            off + 3600
        } else {
            parse_tz_offset(tz, &mut i)?
        };
        tzd.ntt = 2;
        tzd.ttis[1] = tt_from(dst, doff, true);
        tzd.default_idx = 0;
        if i < tz.len() && tz[i] == b',' {
            i += 1;
            let (ms, ws, ds, ts) = parse_rule_mwd(tz, &mut i)?;
            tzd.dst_start = Rule {
                m: ms,
                w: ws,
                d: ds,
                time: ts,
            };
            if i < tz.len() && tz[i] == b',' {
                i += 1;
            }
            let (me, we, de, te) = parse_rule_mwd(tz, &mut i)?;
            tzd.dst_end = Rule {
                m: me,
                w: we,
                d: de,
                time: te,
            };
            tzd.has_dst = true;
        }
    }
    Some(tzd)
}

fn rule_epoch(y: i64, r: Rule) -> i64 {
    mwd_day(y, r.m, r.w, r.d) * 86400 + r.time
}

fn tt_from(name: TzRule, off: i64, isdst: bool) -> TtInfo {
    let mut ti = TtInfo::empty();
    ti.gmtoff = off as i32;
    ti.isdst = isdst;
    ti.abbr_len = copy_zone(&mut ti.abbr, &name.name[..name.name_len]);
    ti
}

fn parse_tz_name(tz: &[u8], i: &mut usize) -> Option<TzRule> {
    let start = *i;
    if *i < tz.len() && tz[*i] == b'<' {
        *i += 1;
        let s = *i;
        while *i < tz.len() && tz[*i] != b'>' {
            *i += 1;
        }
        if *i >= tz.len() {
            return None;
        }
        let r = TzRule {
            name: {
                let mut a = [0; TM_ZONE_MAX];
                let n = (*i - s).min(TM_ZONE_MAX);
                a[..n].copy_from_slice(&tz[s..s + n]);
                a
            },
            name_len: (*i - s).min(TM_ZONE_MAX),
        };
        *i += 1;
        return Some(r);
    }
    while *i < tz.len() && (tz[*i] as char).is_ascii_alphabetic() && *i - start < 8 {
        *i += 1;
    }
    if *i == start {
        return None;
    }
    Some(TzRule {
        name: {
            let mut a = [0; TM_ZONE_MAX];
            let n = (*i - start).min(TM_ZONE_MAX);
            a[..n].copy_from_slice(&tz[start..start + n]);
            a
        },
        name_len: (*i - start).min(TM_ZONE_MAX),
    })
}

fn parse_tz_offset(tz: &[u8], i: &mut usize) -> Option<i64> {
    let mut neg = false;
    if *i < tz.len() && (tz[*i] == b'-' || tz[*i] == b'+') {
        neg = tz[*i] == b'-';
        *i += 1;
    }
    let mut h = 0i64;
    let mut m = 0i64;
    let mut s = 0i64;
    let mut n = 0;
    while *i < tz.len() && tz[*i].is_ascii_digit() && n < 3 {
        h = h * 10 + (tz[*i] - b'0') as i64;
        *i += 1;
        n += 1;
    }
    if *i < tz.len() && tz[*i] == b':' {
        *i += 1;
        while *i < tz.len() && tz[*i].is_ascii_digit() {
            m = m * 10 + (tz[*i] - b'0') as i64;
            *i += 1;
        }
        if *i < tz.len() && tz[*i] == b':' {
            *i += 1;
            while *i < tz.len() && tz[*i].is_ascii_digit() {
                s = s * 10 + (tz[*i] - b'0') as i64;
                *i += 1;
            }
        }
    }
    if h > 24 {
        return None;
    }
    let v = h * 3600 + m * 60 + s;
    Some(if neg { v } else { -v })
}

fn parse_rule_mwd(tz: &[u8], i: &mut usize) -> Option<(i64, i64, i64, i64)> {
    if *i >= tz.len() {
        return None;
    }
    if tz[*i] == b'J' {
        *i += 1;
    }
    let mut m = 1i64;
    let mut w = 1i64;
    let d = if *i < tz.len() && tz[*i] == b'M' {
        *i += 1;
        m = parse_num(tz, i)?;
        if *i >= tz.len() || tz[*i] != b'.' {
            return None;
        }
        *i += 1;
        w = parse_num(tz, i)?;
        if *i >= tz.len() || tz[*i] != b'.' {
            return None;
        }
        *i += 1;
        parse_num(tz, i)?
    } else {
        parse_num(tz, i)?
    };
    let mut time = 7200i64;
    if *i < tz.len() && tz[*i] == b'/' {
        *i += 1;
        time = -parse_tz_offset(tz, i)?;
    }
    Some((m, w, d, time))
}

fn mwd_day(year: i64, m: i64, w: i64, d: i64) -> i64 {
    let first = days_from_civil(year, m, 1);
    let first_w = (first + 4).rem_euclid(7);
    let mut day = first + ((d - first_w).rem_euclid(7)) + (w - 1) * 7;
    let dim = days_in_month(year, m);
    let last = first + dim - 1;
    if day > last {
        day -= 7;
    }
    day
}

fn days_in_month(y: i64, m: i64) -> i64 {
    if m == 2 && is_leap(y) {
        29
    } else {
        DAYS_IN_MONTH[(m - 1) as usize]
    }
}

fn parse_num(tz: &[u8], i: &mut usize) -> Option<i64> {
    let mut v = 0i64;
    let mut any = false;
    while *i < tz.len() && tz[*i].is_ascii_digit() {
        v = v * 10 + (tz[*i] - b'0') as i64;
        *i += 1;
        any = true;
    }
    if any { Some(v) } else { None }
}

static TZ_DATA: crate::sync::Mutex<Option<TzData>> = crate::sync::Mutex::new(None);
static TZ_LOADED: AtomicBool = AtomicBool::new(false);
static TZ_OVERRIDE: crate::sync::Mutex<TzOverride> = crate::sync::Mutex::new(TzOverride::new());

struct TzOverride {
    bytes: [u8; 128],
    len: usize,
}

impl TzOverride {
    const fn new() -> TzOverride {
        TzOverride {
            bytes: [0; 128],
            len: 0,
        }
    }
}

pub fn set_tz_str(s: &[u8]) {
    let mut g = TZ_OVERRIDE.lock();
    let n = s.len().min(128);
    g.bytes[..n].copy_from_slice(&s[..n]);
    g.len = n;
    *TZ_DATA.lock() = None;
    TZ_LOADED.store(false, Ordering::Release);
}

fn tz_override() -> Option<Vec8Tz> {
    let g = TZ_OVERRIDE.lock();
    if g.len == 0 {
        return None;
    }
    let mut v = Vec8Tz::new();
    v.bytes[..g.len].copy_from_slice(&g.bytes[..g.len]);
    v.len = g.len;
    Some(v)
}

struct Vec8Tz {
    bytes: [u8; 128],
    len: usize,
}

impl Vec8Tz {
    fn new() -> Vec8Tz {
        Vec8Tz {
            bytes: [0; 128],
            len: 0,
        }
    }
}

pub fn tz_ready() -> bool {
    TZ_LOADED.load(Ordering::Relaxed)
}

pub fn load_tz() {
    if TZ_LOADED.load(Ordering::Relaxed) {
        return;
    }
    let data = {
        let mut g = TZ_DATA.lock();
        if g.is_some() {
            return;
        }
        let mut tzd = None;
        if let Some(tzstr) = tz_override() {
            tzd = parse_posix_tz(&tzstr.bytes[..tzstr.len]);
        }
        if tzd.is_none()
            && let Ok(fd) = io::open(b"/etc/localtime", io::O_RDONLY, 0)
        {
            let mut buf = [0u8; 16384];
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
            tzd = parse_tzif(&buf[..n]);
        }
        if tzd.is_none() {
            tzd = Some(parse_posix_tz(b"UTC0").unwrap());
        }
        *g = tzd;
        true
    };
    if data {
        TZ_LOADED.store(true, Ordering::Release);
    }
}

pub fn localtime(secs: i64) -> Tm {
    load_tz();
    let g = TZ_DATA.lock();
    let (off, isdst, zone) = match &*g {
        Some(tz) => offset_for(tz, secs),
        None => {
            let mut z = Vec8Zone::new();
            z.bytes[..3].copy_from_slice(b"UTC");
            z.len = 3;
            (0, false, z)
        }
    };
    let mut tm = gmtime(secs + off);
    tm.gmtoff = off;
    tm.isdst = isdst;
    tm.zone_len = copy_zone(&mut tm.zone, &zone.bytes[..zone.len]);
    tm
}

pub fn mktime(tm: &mut Tm) -> i64 {
    let y = tm.year + 1900;
    let days = days_from_civil(y, tm.mon + 1, tm.mday);
    let secs = days * 86400 + tm.hour * 3600 + tm.min * 60 + tm.sec;
    let off = if tm.gmtoff != 0 {
        tm.gmtoff
    } else {
        localtime(secs).gmtoff
    };
    let utc = secs - off;
    tm.gmtoff = off;
    tm.wday = (utc.div_euclid(86400) + 4).rem_euclid(7);
    let (yy, _, _) = civil_from_days(utc.div_euclid(86400));
    tm.yday = utc.div_euclid(86400) - days_from_civil(yy, 1, 1);
    utc
}

pub fn strftime(buf: &mut [u8], fmt: &[u8], tm: &Tm) -> usize {
    let mut o = 0usize;
    let put = |o: &mut usize, buf: &mut [u8], s: &[u8]| {
        for &c in s {
            if *o + 1 < buf.len() {
                buf[*o] = c;
                *o += 1;
            }
        }
    };
    let put_num = |o: &mut usize, buf: &mut [u8], v: i64, pad: usize| {
        let mut tmp = [0u8; 20];
        let n = crate::fmt::u64_dec(v.unsigned_abs(), &mut tmp).unwrap_or(0);
        let mut num = [0u8; 24];
        let mut k = 0usize;
        if v < 0 && o != &mut 0usize {
            num[k] = b'-';
            k += 1;
        }
        while k + n < pad.max(n) {
            num[k] = b'0';
            k += 1;
        }
        num[k..k + n].copy_from_slice(&tmp[..n]);
        k += n;
        put(o, buf, &num[..k]);
    };
    let mut i = 0usize;
    while i < fmt.len() {
        let c = fmt[i];
        if c != b'%' {
            if o + 1 < buf.len() {
                buf[o] = c;
                o += 1;
            }
            i += 1;
            continue;
        }
        i += 1;
        if i >= fmt.len() {
            break;
        }
        let conv = fmt[i];
        i += 1;
        match conv {
            b'Y' => put_num(&mut o, buf, tm.year + 1900, 4),
            b'y' => put_num(&mut o, buf, (tm.year + 1900).rem_euclid(100), 2),
            b'm' => put_num(&mut o, buf, tm.mon + 1, 2),
            b'd' => put_num(&mut o, buf, tm.mday, 2),
            b'e' => put_num(&mut o, buf, tm.mday, 2),
            b'H' => put_num(&mut o, buf, tm.hour, 2),
            b'M' => put_num(&mut o, buf, tm.min, 2),
            b'S' => put_num(&mut o, buf, tm.sec, 2),
            b'j' => put_num(&mut o, buf, tm.yday + 1, 3),
            b'w' => put_num(&mut o, buf, tm.wday, 1),
            b'a' => {
                let w = tm.wday.rem_euclid(7) as usize;
                put(&mut o, buf, &WEEK_DAYS[w][..3]);
            }
            b'A' => {
                let w = tm.wday.rem_euclid(7) as usize;
                put(&mut o, buf, WEEK_DAYS[w]);
            }
            b'b' | b'h' => {
                let m = tm.mon.clamp(0, 11) as usize;
                put(&mut o, buf, &MONTHS[m][..3]);
            }
            b'B' => {
                let m = tm.mon.clamp(0, 11) as usize;
                put(&mut o, buf, MONTHS[m]);
            }
            b'F' => {
                put_num(&mut o, buf, tm.year + 1900, 4);
                put(&mut o, buf, b"-");
                put_num(&mut o, buf, tm.mon + 1, 2);
                put(&mut o, buf, b"-");
                put_num(&mut o, buf, tm.mday, 2);
            }
            b'T' => {
                put_num(&mut o, buf, tm.hour, 2);
                put(&mut o, buf, b":");
                put_num(&mut o, buf, tm.min, 2);
                put(&mut o, buf, b":");
                put_num(&mut o, buf, tm.sec, 2);
            }
            b'Z' => put(&mut o, buf, tm.zone_name()),
            b'z' => {
                let off = tm.gmtoff;
                let sign = if off < 0 { b'-' } else { b'+' };
                let a = off.abs();
                let hh = a / 3600;
                let mm = (a % 3600) / 60;
                let mut tmp = [0u8; 8];
                let mut k = 0usize;
                tmp[k] = sign;
                k += 1;
                let mut two = [0u8; 4];
                let n1 = crate::fmt::u64_dec(hh as u64, &mut two).unwrap_or(0);
                if n1 < 2 {
                    tmp[k] = b'0';
                    k += 1;
                }
                tmp[k..k + n1].copy_from_slice(&two[..n1]);
                k += n1;
                let n2 = crate::fmt::u64_dec(mm as u64, &mut two).unwrap_or(0);
                if n2 < 2 {
                    tmp[k] = b'0';
                    k += 1;
                }
                tmp[k..k + n2].copy_from_slice(&two[..n2]);
                k += n2;
                put(&mut o, buf, &tmp[..k]);
            }
            b'%' => put(&mut o, buf, b"%"),
            _ => {
                put(&mut o, buf, b"%");
                put(&mut o, buf, &[conv]);
            }
        }
    }
    if !buf.is_empty() {
        buf[o.min(buf.len() - 1)] = 0;
    }
    o
}

pub fn tzset() {
    load_tz();
}

pub fn tz_offset_now() -> i64 {
    load_tz();
    let secs = crate::time::now_secs();
    let g = TZ_DATA.lock();
    match &*g {
        Some(tz) => offset_for(tz, secs).0,
        None => 0,
    }
}
