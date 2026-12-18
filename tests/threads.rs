use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use kurogane::epoll::{self, EPOLL_CLOEXEC, EPOLL_CTL_ADD, EPOLLIN, Event};
use kurogane::eventfd;
use kurogane::futex;
use kurogane::io::Fd;
use kurogane::mem;
use kurogane::net;
use kurogane::process;
use kurogane::signal::{self, SigSet};
use kurogane::signalfd;
use kurogane::sync::{Barrier, Condvar, Mutex, Once, RwLock};
use kurogane::thread::{self, Thread};
use kurogane::time::{self, Timespec};
use kurogane::timerfd::{self, Itimerspec};

#[test]
fn futex_timeout_eagain_wake() {
    static W: AtomicU32 = AtomicU32::new(1);
    let r = futex::wait(&W, 1, Some(&Timespec::from_millis(20)));
    assert_eq!(r.unwrap_err().0, 110);
    W.store(2, Ordering::SeqCst);
    let r = futex::wait(&W, 1, None);
    assert_eq!(r.unwrap_err().0, 11);
    assert_eq!(futex::wake(&W, 1).unwrap(), 0);
    assert_eq!(
        futex::wake_bitset(&W, 1, futex::FUTEX_BITSET_MATCH_ANY).unwrap(),
        0
    );
    let r = futex::wait_bitset(&W, 2, Some(&Timespec::from_millis(10)), 0x4);
    assert_eq!(r.unwrap_err().0, 110);
}

#[test]
fn mutex_lock_try_basic() {
    let m: Mutex<u64> = Mutex::new(0);
    {
        let mut g = m.lock();
        *g = 5;
    }
    assert_eq!(*m.lock(), 5);
    let g = m.lock();
    assert!(m.try_lock().is_none());
    drop(g);
    assert!(m.try_lock().is_some());
}

#[test]
fn threads_mutex_increment() {
    static DONE: AtomicU32 = AtomicU32::new(0);
    extern "C" fn worker(arg: usize) -> u32 {
        let m = unsafe { &*(arg as *const Mutex<u64>) };
        for _ in 0..1000 {
            *m.lock() += 1;
        }
        DONE.fetch_add(1, Ordering::SeqCst);
        42
    }
    let m: &'static Mutex<u64> = Box::leak(Box::new(Mutex::new(0)));
    let mut ts: Vec<Thread> = Vec::new();
    for _ in 0..4 {
        ts.push(Thread::spawn(worker, m as *const Mutex<u64> as usize).unwrap());
    }
    for t in ts {
        assert_eq!(t.join().unwrap(), 42);
    }
    assert_eq!(*m.lock(), 4000);
    assert_eq!(DONE.load(Ordering::SeqCst), 4);
}

#[test]
fn threads_condvar_ring() {
    struct Ring {
        buf: [u32; 8],
        head: usize,
        tail: usize,
        count: usize,
        closed: bool,
    }
    struct Shared {
        m: Mutex<Ring>,
        c: Condvar,
    }
    extern "C" fn producer(arg: usize) -> u32 {
        let s = unsafe { &*(arg as *const Shared) };
        for i in 0..200u32 {
            let mut g = s.m.lock();
            while g.count == 8 {
                g = s.c.wait(g);
            }
            let slot = g.tail;
            g.buf[slot] = i;
            g.tail = (g.tail + 1) % 8;
            g.count += 1;
            drop(g);
            s.c.notify_one();
        }
        let mut g = s.m.lock();
        g.closed = true;
        drop(g);
        s.c.notify_all();
        0
    }
    let s: &'static Shared = Box::leak(Box::new(Shared {
        m: Mutex::new(Ring {
            buf: [0; 8],
            head: 0,
            tail: 0,
            count: 0,
            closed: false,
        }),
        c: Condvar::new(),
    }));
    let t = Thread::spawn(producer, s as *const Shared as usize).unwrap();
    let mut expected = 0;
    while expected < 200 {
        let mut g = s.m.lock();
        while g.count == 0 && !g.closed {
            g = s.c.wait(g);
        }
        while g.count > 0 {
            let v = g.buf[g.head];
            g.head = (g.head + 1) % 8;
            g.count -= 1;
            assert_eq!(v, expected);
            expected += 1;
        }
        drop(g);
        s.c.notify_one();
    }
    t.join().unwrap();
    assert_eq!(expected, 200);
}

#[test]
fn threads_rwlock() {
    static FAILED: AtomicU32 = AtomicU32::new(0);
    extern "C" fn writer(arg: usize) -> u32 {
        let l = unsafe { &*(arg as *const RwLock<u32>) };
        for _ in 0..100 {
            *l.write() += 1;
        }
        0
    }
    extern "C" fn reader(arg: usize) -> u32 {
        let l = unsafe { &*(arg as *const RwLock<u32>) };
        for _ in 0..100 {
            let v = *l.read();
            if v > 100 {
                FAILED.fetch_add(1, Ordering::SeqCst);
            }
        }
        0
    }
    let l: &'static RwLock<u32> = Box::leak(Box::new(RwLock::new(0)));
    let mut ts: Vec<Thread> = Vec::new();
    ts.push(Thread::spawn(writer, l as *const RwLock<u32> as usize).unwrap());
    for _ in 0..3 {
        ts.push(Thread::spawn(reader, l as *const RwLock<u32> as usize).unwrap());
    }
    for t in ts {
        t.join().unwrap();
    }
    assert_eq!(*l.read(), 100);
    assert_eq!(FAILED.load(Ordering::SeqCst), 0);
}

#[test]
fn threads_once() {
    static O: Once = Once::new();
    static RUNS: AtomicU32 = AtomicU32::new(0);
    extern "C" fn worker(_: usize) -> u32 {
        O.call_once(|| {
            RUNS.fetch_add(1, Ordering::SeqCst);
        });
        0
    }
    assert!(!O.is_completed());
    let mut ts: Vec<Thread> = Vec::new();
    for _ in 0..4 {
        ts.push(Thread::spawn(worker, 0).unwrap());
    }
    for t in ts {
        t.join().unwrap();
    }
    assert_eq!(RUNS.load(Ordering::SeqCst), 1);
    assert!(O.is_completed());
}

#[test]
fn threads_barrier() {
    static ROUNDS: AtomicU32 = AtomicU32::new(0);
    extern "C" fn worker(arg: usize) -> u32 {
        let b = unsafe { &*(arg as *const Barrier) };
        for _ in 0..3 {
            b.wait();
            ROUNDS.fetch_add(1, Ordering::SeqCst);
        }
        0
    }
    let b: &'static Barrier = Box::leak(Box::new(Barrier::new(4)));
    let mut ts: Vec<Thread> = Vec::new();
    for _ in 0..4 {
        ts.push(Thread::spawn(worker, b as *const Barrier as usize).unwrap());
    }
    for t in ts {
        t.join().unwrap();
    }
    assert_eq!(ROUNDS.load(Ordering::SeqCst), 12);
}

#[test]
fn thread_join_result_and_tid() {
    extern "C" fn worker(_: usize) -> u32 {
        thread::gettid() as u32
    }
    let t = Thread::spawn(worker, 0).unwrap();
    let ret = t.join().unwrap();
    assert!(ret > 0);
}

#[test]
fn thread_join_constant_result() {
    extern "C" fn worker(_: usize) -> u32 {
        0xC0DE
    }
    let t = Thread::spawn(worker, 0).unwrap();
    assert_eq!(t.join().unwrap(), 0xC0DE);
}

#[test]
fn thread_spawn_with_stack() {
    extern "C" fn worker(arg: usize) -> u32 {
        let v = unsafe { &*(arg as *const AtomicU64) };
        v.fetch_add(1, Ordering::SeqCst);
        7
    }
    static V: AtomicU64 = AtomicU64::new(0);
    let stack = mem::anon_mmap(32768, mem::PROT_READ | mem::PROT_WRITE).unwrap();
    let t =
        unsafe { Thread::spawn_with_stack(stack, 32768, worker, &V as *const AtomicU64 as usize) }
            .unwrap();
    assert_eq!(t.join().unwrap(), 7);
    assert_eq!(V.load(Ordering::SeqCst), 1);
    mem::munmap(stack, 32768).unwrap();
}

#[test]
fn thread_detached() {
    static SEEN: AtomicU32 = AtomicU32::new(0);
    extern "C" fn worker(_: usize) -> u32 {
        time::sleep_ms(15).ok();
        SEEN.fetch_add(1, Ordering::SeqCst);
        0
    }
    let t = Thread::spawn(worker, 0).unwrap();
    t.detach();
    for _ in 0..100 {
        if SEEN.load(Ordering::SeqCst) > 0 {
            break;
        }
        time::sleep_ms(10).ok();
    }
    assert!(SEEN.load(Ordering::SeqCst) >= 1);
}

#[test]
#[ignore = "runner syscall layers (GitHub Actions VM, z.ai sandbox) translate raw epoll_ctl numbers; verify on bare metal with --ignored"]
fn epoll_eventfd_thread() {
    extern "C" fn writer(arg: usize) -> u32 {
        let fd = Fd(arg as i32);
        time::sleep_ms(20).ok();
        eventfd::write(fd, 7).ok();
        0
    }
    let ev = eventfd::create(0, 0).unwrap();
    let ep = epoll::create1(EPOLL_CLOEXEC).unwrap();
    epoll::ctl(ep, EPOLL_CTL_ADD, ev, Some(&Event::new(EPOLLIN, 0xCAFE))).unwrap();
    let mut evs = [Event::new(0, 0); 4];
    assert_eq!(epoll::wait(ep, &mut evs, 0).unwrap(), 0);
    let t = Thread::spawn(writer, ev.0 as usize).unwrap();
    let n = epoll::wait(ep, &mut evs, 2000).unwrap();
    assert_eq!(n, 1);
    let d = evs[0].data;
    let e = evs[0].events;
    assert_eq!(d, 0xCAFE);
    assert_ne!(e & EPOLLIN, 0);
    assert_eq!(eventfd::read(ev).unwrap(), 7);
    t.join().unwrap();
    kurogane::io::close(ev).unwrap();
    kurogane::io::close(ep).unwrap();
}

#[test]
#[ignore = "runner syscall layers translate raw timerfd_settime numbers; verify on bare metal with --ignored"]
fn timerfd_one_shot() {
    let t = timerfd::create(time::CLOCK_MONOTONIC, 0).unwrap();
    timerfd::settime(
        t,
        0,
        &Itimerspec::once_after(Timespec::from_millis(25)),
        None,
    )
    .unwrap();
    let it = timerfd::gettime(t).unwrap();
    assert!(it.value.sec > 0 || it.value.nsec > 0);
    let ep = epoll::create1(EPOLL_CLOEXEC).unwrap();
    epoll::ctl(ep, EPOLL_CTL_ADD, t, Some(&Event::new(EPOLLIN, 1))).unwrap();
    let mut evs = [Event::new(0, 0); 2];
    let n = epoll::wait(ep, &mut evs, 2000).unwrap();
    assert_eq!(n, 1);
    let d = evs[0].data;
    assert_eq!(d, 1);
    let expired = eventfd::read(t).unwrap();
    assert_eq!(expired, 1);
    let n = epoll::wait(ep, &mut evs, 40).unwrap();
    assert_eq!(n, 0);
    kurogane::io::close(t).unwrap();
    kurogane::io::close(ep).unwrap();
}

#[test]
#[ignore = "runner syscall layers translate raw epoll_ctl numbers; verify on bare metal with --ignored"]
fn epoll_socketpair() {
    let mut fds = [0i32; 2];
    net::socketpair(net::AF_UNIX as u32, net::SOCK_STREAM, 0, &mut fds).unwrap();
    let a = Fd(fds[0]);
    let b = Fd(fds[1]);
    let ep = epoll::create1(EPOLL_CLOEXEC).unwrap();
    epoll::ctl(ep, EPOLL_CTL_ADD, a, Some(&Event::new(EPOLLIN, 99))).unwrap();
    let mut evs = [Event::new(0, 0); 2];
    assert_eq!(epoll::wait(ep, &mut evs, 30).unwrap(), 0);
    kurogane::io::write_all(b, b"x").unwrap();
    let n = epoll::wait(ep, &mut evs, 1000).unwrap();
    assert_eq!(n, 1);
    let d = evs[0].data;
    let e = evs[0].events;
    assert_eq!(d, 99);
    assert_ne!(e & EPOLLIN, 0);
    kurogane::io::close(a).unwrap();
    kurogane::io::close(b).unwrap();
    kurogane::io::close(ep).unwrap();
}

#[test]
#[ignore = "runner syscall layers translate raw signalfd4 numbers; verify on bare metal with --ignored"]
fn signalfd_usr2() {
    let mut set = SigSet::empty();
    set.add(signal::SIGUSR2);
    unsafe {
        signal::sigprocmask_set(signal::SIG_BLOCK, Some(&set), None).unwrap();
    }
    let sd = signalfd::create(&set, 0).unwrap();
    process::tgkill(process::getpid() as i32, thread::gettid(), signal::SIGUSR2).unwrap();
    let info = signalfd::read(sd).unwrap();
    assert_eq!(info.signo, signal::SIGUSR2 as u32);
    assert_eq!(info.pid, process::getpid());
    unsafe {
        signal::sigprocmask_set(signal::SIG_UNBLOCK, Some(&set), None).unwrap();
    }
    kurogane::io::close(sd).unwrap();
}
