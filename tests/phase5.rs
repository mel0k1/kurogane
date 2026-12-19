#![allow(
    clippy::manual_c_str_literals,
    clippy::needless_range_loop,
    clippy::ptr_eq,
    unused_unsafe
)]

use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use kurogane::cstr;
use kurogane::errno::{self, EACCES, EINVAL, ENOENT, Errno};
use kurogane::fmt::{FmtArg, vsnprintf};
use kurogane::io::{self, Fd};
use kurogane::jmp;
use kurogane::mem;
use kurogane::process;
use kurogane::thread::Thread;

#[test]
fn malloc_roundtrip() {
    let p = mem::malloc(100).unwrap();
    assert!(!p.is_null());
    assert_eq!((p as usize) % mem::MALLOC_ALIGN, 0);
    assert!(mem::malloc_usable_size(p) >= 100);
    unsafe {
        for i in 0..100 {
            *p.add(i) = (i % 251) as u8;
        }
    }
    let big = mem::realloc(p, 200).unwrap();
    unsafe {
        for i in 0..100 {
            assert_eq!(*big.add(i), (i % 251) as u8);
        }
        *big.add(150) = 7;
    }
    mem::free(big);
    let z = mem::calloc(16, 8).unwrap();
    unsafe {
        for i in 0..128 {
            assert_eq!(*z.add(i), 0);
        }
    }
    mem::free(z);
    assert!(mem::malloc(0).unwrap().is_null());
    assert_eq!(mem::malloc_usable_size(core::ptr::null_mut()), 0);
    assert!(mem::realloc(core::ptr::null_mut(), 64).is_ok());
}

#[test]
fn malloc_patterns_and_split() {
    let mut ps = [core::ptr::null_mut::<u8>(); 64];
    for (k, slot) in ps.iter_mut().enumerate() {
        let sz = 8 + k * 13;
        let p = mem::malloc(sz).unwrap();
        assert_eq!((p as usize) % 16, 0);
        unsafe { core::ptr::write_bytes(p, (k % 251) as u8 + 1, sz) };
        *slot = p;
    }
    for (k, &slot) in ps.iter().enumerate() {
        let sz = 8 + k * 13;
        unsafe {
            for (i, byte) in (0..sz).enumerate() {
                assert_eq!(*slot.add(byte), (k % 251) as u8 + 1, "slot {k} byte {i}");
            }
        }
    }
    for &slot in ps.iter() {
        mem::free(slot);
    }
    let p2 = mem::malloc(40).unwrap();
    mem::free(p2);
}

#[test]
fn malloc_large_and_aligned() {
    let big = mem::malloc(128 * 1024).unwrap();
    assert!(mem::malloc_usable_size(big) >= 128 * 1024);
    unsafe {
        *big.add(127 * 1024) = 9;
        *big.add(0) = 8;
    }
    mem::free(big);
    let a = mem::aligned_alloc(64, 100).unwrap();
    assert_eq!(a as usize % 64, 0);
    unsafe { *a.add(99) = 5 };
    mem::free(a);
    let a2 = mem::aligned_alloc(4096, 50).unwrap();
    assert_eq!(a2 as usize % 4096, 0);
    mem::free(a2);
    assert!(matches!(mem::aligned_alloc(3, 10), Err(EINVAL)));
    let one = mem::aligned_alloc(8, 32).unwrap();
    unsafe { *one.add(31) = 3 };
    mem::free(one);
}

#[test]
fn malloc_threads() {
    let mut handles = Vec::new();
    for t in 0u32..4 {
        handles.push(Thread::spawn(malloc_worker, t as usize).unwrap());
    }
    for h in handles {
        let r = h.join().unwrap();
        assert_eq!(r, 0);
    }
}

extern "C" fn malloc_worker(t: usize) -> u32 {
    let mut ps = [core::ptr::null_mut::<u8>(); 60];
    for (k, slot) in ps.iter_mut().enumerate() {
        let sz = 16 + ((t * 7 + k) % 90) * 4;
        let p = match mem::malloc(sz) {
            Ok(p) => p,
            Err(_) => return 1,
        };
        unsafe { core::ptr::write_bytes(p, (t % 251) as u8 + 1, sz) };
        *slot = p;
    }
    for (k, &slot) in ps.iter().enumerate() {
        let sz = 16 + ((t * 7 + k) % 90) * 4;
        unsafe {
            for i in 0..sz {
                if *slot.add(i) != (t % 251) as u8 + 1 {
                    return 2;
                }
            }
        }
    }
    for &slot in ps.iter() {
        mem::free(slot);
    }
    0
}

#[test]
fn errno_tls_slots() {
    let main_loc = errno::errno_location();
    let t1 = Thread::spawn(errno_worker, ENOENT.0 as usize).unwrap();
    assert_eq!(t1.join().unwrap(), 0);
    let t2 = Thread::spawn(errno_worker, EACCES.0 as usize).unwrap();
    assert_eq!(t2.join().unwrap(), 0);
    let loc2 = errno::errno_location();
    assert_eq!(loc2, main_loc);
    assert_eq!(errno::get_errno(), 0);
}

extern "C" fn errno_worker(code: usize) -> u32 {
    let before = errno::errno_location();
    if before as usize == errno::fallback_addr() as usize {
        return 77;
    }
    if errno::thread_ptr() == 0 {
        return 78;
    }
    errno::set_errno(Errno(code as u32));
    let got = errno::get_errno();
    let after = errno::errno_location();
    if got != code as i32 {
        return 1;
    }
    if before != after {
        return 2;
    }
    0
}

#[cfg(target_arch = "x86_64")]
#[test]
fn main_tls_arch_prctl() {
    let (r, w) = io::pipe().unwrap();
    let pid = unsafe { process::fork().unwrap() };
    if pid == 0 {
        let _ = io::close(r);
        let ok = match kurogane::thread::init_main_tls() {
            Ok(_) => {
                let tp = errno::thread_ptr();
                if tp == 0 {
                    1
                } else {
                    errno::set_errno(ENOENT);
                    let v = errno::get_errno();
                    if v == 2 { 2 } else { 3 }
                }
            }
            Err(e) => 100 + e.0 as i32,
        };
        process::exit(ok);
    }
    let _ = io::close(w);
    let mut buf = [0u8; 4];
    let _ = io::read(r, &mut buf);
    let (_, status) = process::wait4(pid as i32, 0).unwrap();
    assert!(process::wifexited(status));
    let code = process::wexitstatus(status);
    assert!(code == 2 || code == 122, "tls child code {code}");
}

#[cfg(target_arch = "x86_64")]
static ORDER_WFD: AtomicI32 = AtomicI32::new(0);
#[cfg(target_arch = "x86_64")]
static ORDER_SEQ: AtomicU32 = AtomicU32::new(0);

#[cfg(target_arch = "x86_64")]
extern "C" fn atexit_h1() {
    let _ = io::write(Fd(ORDER_WFD.load(Ordering::Relaxed)), b"1");
}
#[cfg(target_arch = "x86_64")]
extern "C" fn atexit_h3() {
    let _ = io::write(Fd(ORDER_WFD.load(Ordering::Relaxed)), b"3");
}
#[cfg(target_arch = "x86_64")]
extern "C" fn cxa_h(arg: *mut u8) {
    let b = arg as usize as u8;
    let buf = [b];
    let _ = io::write(Fd(ORDER_WFD.load(Ordering::Relaxed)), &buf);
}

#[cfg(target_arch = "x86_64")]
#[test]
fn atexit_lifo_and_cxa() {
    let (r, w) = io::pipe().unwrap();
    let pid = unsafe { process::fork().unwrap() };
    if pid == 0 {
        let _ = io::close(r);
        ORDER_WFD.store(w.0, Ordering::Relaxed);
        ORDER_SEQ.store(0, Ordering::Relaxed);
        assert!(process::atexit(atexit_h1).is_ok());
        assert!(process::__cxa_atexit(cxa_h, 55usize as *mut u8, core::ptr::null_mut()).is_ok());
        assert!(process::atexit(atexit_h3).is_ok());
        process::exit(0);
    }
    let _ = io::close(w);
    let mut buf = [0u8; 16];
    let mut total = 0usize;
    while total < 3 {
        let n = io::read(r, &mut buf[total..]).unwrap_or(0);
        if n == 0 {
            break;
        }
        total += n;
    }
    let (_, status) = process::wait4(pid as i32, 0).unwrap();
    assert!(process::wifexited(status));
    assert_eq!(&buf[..total], b"371");
    let _ = io::close(r);
}

#[cfg(target_arch = "x86_64")]
#[test]
fn abort_kills_by_sigabrt() {
    let pid = unsafe { process::fork().unwrap() };
    if pid == 0 {
        process::abort();
    }
    let (_, status) = process::wait4(pid as i32, 0).unwrap();
    assert!(process::wifsignaled(status), "status {status:#x}");
    assert_eq!(process::wtermsig(status), kurogane::signal::SIGABRT);
}

#[cfg(target_arch = "x86_64")]
static ABORT_HITS: AtomicU32 = AtomicU32::new(0);

#[cfg(target_arch = "x86_64")]
extern "C" fn abort_handler(_: i32) {
    ABORT_HITS.fetch_add(1, Ordering::Relaxed);
}

#[cfg(target_arch = "x86_64")]
#[test]
fn abort_second_raise_after_handler() {
    let pid = unsafe { process::fork().unwrap() };
    if pid == 0 {
        ABORT_HITS.store(0, Ordering::Relaxed);
        let act = kurogane::signal::SigAction::new(abort_handler, 0);
        unsafe {
            let _ = kurogane::signal::sigaction(kurogane::signal::SIGABRT, &act, None);
        }
        process::abort();
    }
    let (_, status) = process::wait4(pid as i32, 0).unwrap();
    assert!(process::wifsignaled(status));
    assert_eq!(process::wtermsig(status), kurogane::signal::SIGABRT);
}

#[test]
fn setjmp_direct_and_longjmp() {
    let mut env: jmp::JmpBuf = [0; jmp::JMP_BUF_WORDS];
    let mut count: u32 = 0;
    let v = unsafe { jmp::setjmp(&mut env as *mut jmp::JmpBuf) };
    unsafe { core::ptr::write_volatile(&mut count as *mut u32, count.wrapping_add(1)) };
    if v == 0 {
        unsafe { jmp::longjmp(&mut env as *mut jmp::JmpBuf, 42) };
    }
    assert_eq!(v, 42);
    assert!(count >= 2, "count after longjmp: {count}");
}

static LJ_BUF: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

#[test]
fn setjmp_longjmp_zero_becomes_one() {
    let mut env: jmp::JmpBuf = [0; jmp::JMP_BUF_WORDS];
    let v = unsafe { jmp::setjmp(&mut env as *mut jmp::JmpBuf) };
    if v == 0 {
        unsafe { jmp::longjmp(&mut env as *mut jmp::JmpBuf, 0) };
    }
    assert_eq!(v, 1);
}

#[test]
fn setjmp_across_frames() {
    let mut env: jmp::JmpBuf = [0; jmp::JMP_BUF_WORDS];
    let stage = unsafe { jmp::setjmp(&mut env as *mut jmp::JmpBuf) };
    if stage == 0 {
        LJ_BUF.store(1, Ordering::Relaxed);
        deep_three(&mut env as *mut jmp::JmpBuf);
    }
    assert_eq!(stage, 77);
    assert_eq!(LJ_BUF.load(Ordering::Relaxed), 3);
}

fn deep_three(env: *mut jmp::JmpBuf) {
    LJ_BUF.store(2, Ordering::Relaxed);
    deep_two(env);
}

fn deep_two(env: *mut jmp::JmpBuf) {
    LJ_BUF.store(3, Ordering::Relaxed);
    unsafe { jmp::longjmp(env, 77) };
}

#[test]
fn vsnprintf_formats() {
    let mut b = [0u8; 128];
    check(&mut b, "%d", &[FmtArg::I(-5)], "-5");
    check(&mut b, "%5d|", &[FmtArg::I(42)], "   42|");
    check(&mut b, "%-5d|", &[FmtArg::I(42)], "42   |");
    check(&mut b, "%05d", &[FmtArg::I(-42)], "-0042");
    check(&mut b, "%+d", &[FmtArg::I(9)], "+9");
    check(&mut b, "%x", &[FmtArg::U(255)], "ff");
    check(&mut b, "%X", &[FmtArg::U(48879)], "BEEF");
    check(&mut b, "%o", &[FmtArg::U(8)], "10");
    check(
        &mut b,
        "%u",
        &[FmtArg::U(18446744073709551615)],
        "18446744073709551615",
    );
    check(&mut b, "%s", &[FmtArg::S(b"hi")], "hi");
    check(&mut b, "%10s|", &[FmtArg::S(b"hi")], "        hi|");
    check(&mut b, "%-10s|", &[FmtArg::S(b"hi")], "hi        |");
    check(&mut b, "%.2s", &[FmtArg::S(b"hello")], "he");
    check(&mut b, "%p", &[FmtArg::P(0)], "(nil)");
    check(&mut b, "%c", &[FmtArg::I(65)], "A");
    check(&mut b, "%%", &[], "%");
    check(&mut b, "%f", &[FmtArg::F(3.5)], "3.500000");
    check(&mut b, "%f", &[FmtArg::F(-0.25)], "-0.250000");
    check(&mut b, "%.2f", &[FmtArg::F(1.005)], "1.00");
    check(&mut b, "%.0f", &[FmtArg::F(2.7)], "2");
    check(&mut b, "%g", &[FmtArg::F(1.5)], "1.5");
    check(&mut b, "%g", &[FmtArg::F(1.0)], "1");
    check(&mut b, "%f", &[FmtArg::F(1e15)], "1000000000000000.000000");
    check(&mut b, "%*d", &[FmtArg::I(5), FmtArg::I(7)], "    7");
    check(
        &mut b,
        "%d%s%d",
        &[FmtArg::I(1), FmtArg::S(b"-"), FmtArg::I(2)],
        "1-2",
    );
    check(&mut b, "%d", &[], "0");

    let n = vsnprintf(&mut b, b"hello", &[]);
    assert_eq!(n, 5);
    let z = b.iter().position(|&c| c == 0).unwrap();
    assert_eq!(&b[..z], b"hello");
    let mut small = [0u8; 4];
    let n2 = vsnprintf(&mut small, b"%s", &[FmtArg::S(b"hello")]);
    assert_eq!(n2, 5);
    let z2 = small.iter().position(|&c| c == 0).unwrap();
    assert_eq!(&small[..z2], b"hel");
}

fn check(buf: &mut [u8], s: &str, args: &[FmtArg], want: &str) {
    let n = vsnprintf(buf, s.as_bytes(), args);
    let z = buf.iter().position(|&c| c == 0).unwrap();
    assert_eq!(&buf[..z], want.as_bytes(), "fmt {s}");
    assert_eq!(n, want.len(), "fmt {s}");
}

#[test]
fn cstr_mem_and_str() {
    unsafe {
        let mut a = [0u8; 16];
        let src = b"abcdef";
        cstr::memcpy(a.as_mut_ptr(), src.as_ptr(), 6);
        assert_eq!(&a[..6], b"abcdef");
        cstr::memmove(a.as_mut_ptr().add(2), a.as_ptr(), 4);
        assert_eq!(&a[..6], b"ababcd");
        cstr::memset(a.as_mut_ptr(), 7, 3);
        assert_eq!(a[0], 7);
        cstr::memset(a.as_mut_ptr(), 0, a.len());
        assert_eq!(cstr::strlen(b"hello\0".as_ptr()), 5);
        let x = b"abc\0".as_ptr();
        let y = b"abd\0".as_ptr();
        assert!(cstr::strcmp(x, y) < 0);
        assert!(cstr::strcmp(x, x) == 0);
        assert!(cstr::strncmp(x, y, 2) == 0);
        assert!(cstr::strncmp(x, y, 3) < 0);
        let mut d = [0u8; 8];
        cstr::strcpy(d.as_mut_ptr(), b"zz\0".as_ptr());
        assert_eq!(&d[..3], b"zz\0");
        cstr::memset(d.as_mut_ptr(), 0, d.len());
        cstr::strncpy(d.as_mut_ptr(), b"qqq\0".as_ptr(), 6);
        assert_eq!(d, [b'q', b'q', b'q', 0, 0, 0, 0, 0]);
        let h = b"hello world\0".as_ptr();
        let found = cstr::strchr(h, b'o');
        assert_eq!(found as usize - h as usize, 4);
        let last = cstr::strrchr(h, b'o');
        assert_eq!(last as usize - h as usize, 7);
        assert!(cstr::strchr(h, b'z').is_null());
        let sub = cstr::strstr(h, b"world\0".as_ptr());
        assert_eq!(sub as usize - h as usize, 6);
        let m = cstr::memchr(h, b'w', 11);
        assert_eq!(m as usize - h as usize, 6);
        let s = cstr::strdup(h).unwrap();
        assert_eq!(cstr::strcmp(s, h), 0);
        mem::free(s);
        let s2 = cstr::strndup(h, 5).unwrap();
        assert_eq!(cstr::strlen(s2), 5);
        mem::free(s2);
        assert!(cstr::memcmp(b"aaa\0".as_ptr(), b"aab\0".as_ptr(), 3) < 0);
    }
}

extern "C" fn cmp_i32(a: *const u8, b: *const u8) -> i32 {
    let x = unsafe { core::ptr::read_unaligned(a as *const i32) };
    let y = unsafe { core::ptr::read_unaligned(b as *const i32) };
    x - y
}

extern "C" fn cmp_str(a: *const u8, b: *const u8) -> i32 {
    unsafe {
        let x = core::ptr::read_unaligned(a as *const *const u8);
        let y = core::ptr::read_unaligned(b as *const *const u8);
        cstr::strcmp(x, y)
    }
}

#[test]
fn qsort_and_bsearch() {
    unsafe {
        let mut v: [i32; 10] = [5, -3, 9, 0, 7, 1, -8, 4, 2, 6];
        cstr::qsort(v.as_mut_ptr() as *mut u8, 10, 4, cmp_i32);
        let expect = [-8, -3, 0, 1, 2, 4, 5, 6, 7, 9];
        assert_eq!(v, expect);
        let mut rev: [i32; 16] = [15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
        cstr::qsort(rev.as_mut_ptr() as *mut u8, 16, 4, cmp_i32);
        for i in 0..16 {
            assert_eq!(rev[i], i as i32);
        }
        let mut dup: [i32; 1] = [42];
        cstr::qsort(dup.as_mut_ptr() as *mut u8, 1, 4, cmp_i32);
        assert_eq!(dup[0], 42);
        cstr::qsort(dup.as_mut_ptr() as *mut u8, 0, 4, cmp_i32);
        let key = 5i32;
        let hit = cstr::bsearch(
            &key as *const i32 as *const u8,
            v.as_ptr() as *const u8,
            10,
            4,
            cmp_i32,
        );
        assert!(!hit.is_null());
        let kv = core::ptr::read_unaligned(hit as *const i32);
        assert_eq!(kv, 5);
        let miss_key = 100i32;
        let miss = cstr::bsearch(
            &miss_key as *const i32 as *const u8,
            v.as_ptr() as *const u8,
            10,
            4,
            cmp_i32,
        );
        assert!(miss.is_null());
        let mut names: [*const u8; 4] = [
            b"pear\0".as_ptr(),
            b"apple\0".as_ptr(),
            b"zoo\0".as_ptr(),
            b"fig\0".as_ptr(),
        ];
        cstr::qsort(
            names.as_mut_ptr() as *mut u8,
            4,
            core::mem::size_of::<*const u8>(),
            cmp_str,
        );
        assert_eq!(cstr::strcmp(names[0], b"apple\0".as_ptr()), 0);
        assert_eq!(cstr::strcmp(names[1], b"fig\0".as_ptr()), 0);
        assert_eq!(cstr::strcmp(names[2], b"pear\0".as_ptr()), 0);
        assert_eq!(cstr::strcmp(names[3], b"zoo\0".as_ptr()), 0);
    }
}

#[test]
fn f64_fixed_edges() {
    let mut b = [0u8; 64];
    let n = kurogane::fmt::f64_fixed(0.0, 2, &mut b).unwrap();
    assert_eq!(&b[..n], b"0.00");
    let n = kurogane::fmt::f64_fixed(f64::NAN, 2, &mut b).unwrap();
    assert_eq!(&b[..n], b"nan");
    let n = kurogane::fmt::f64_fixed(f64::INFINITY, 2, &mut b).unwrap();
    assert_eq!(&b[..n], b"inf");
    let n = kurogane::fmt::f64_fixed(f64::NEG_INFINITY, 2, &mut b).unwrap();
    assert_eq!(&b[..n], b"-inf");
    let mut small = [0u8; 2];
    assert!(kurogane::fmt::f64_fixed(1.0, 6, &mut small).is_none());
}
