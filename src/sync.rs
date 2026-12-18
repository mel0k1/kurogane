use crate::futex;
use crate::time::Timespec;
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU32, Ordering};

const LOCKED: u32 = 1;
const CONTENDED: u32 = 2;

pub struct Mutex<T> {
    state: AtomicU32,
    data: UnsafeCell<T>,
}

unsafe impl<T: Send> Send for Mutex<T> {}
unsafe impl<T: Send> Sync for Mutex<T> {}

pub struct MutexGuard<'a, T> {
    m: &'a Mutex<T>,
}

impl<T> Mutex<T> {
    pub const fn new(v: T) -> Mutex<T> {
        Mutex {
            state: AtomicU32::new(0),
            data: UnsafeCell::new(v),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, T> {
        if self
            .state
            .compare_exchange(0, LOCKED, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            self.lock_slow();
        }
        MutexGuard { m: self }
    }

    fn lock_slow(&self) {
        let mut spins = 64;
        loop {
            if self.state.swap(CONTENDED, Ordering::Acquire) == 0 {
                return;
            }
            if spins > 0 {
                core::hint::spin_loop();
                spins -= 1;
                continue;
            }
            let _ = futex::wait(&self.state, CONTENDED, None);
        }
    }

    pub fn try_lock(&self) -> Option<MutexGuard<'_, T>> {
        if self
            .state
            .compare_exchange(0, LOCKED, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
        {
            Some(MutexGuard { m: self })
        } else {
            None
        }
    }

    fn unlock(&self) {
        if self.state.swap(0, Ordering::Release) == CONTENDED {
            let _ = futex::wake(&self.state, 1);
        }
    }

    pub fn into_inner(self) -> T {
        self.data.into_inner()
    }

    pub fn get_mut(&mut self) -> &mut T {
        self.data.get_mut()
    }
}

impl<T> core::ops::Deref for MutexGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        unsafe { &*self.m.data.get() }
    }
}

impl<T> core::ops::DerefMut for MutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.m.data.get() }
    }
}

impl<T> Drop for MutexGuard<'_, T> {
    fn drop(&mut self) {
        self.m.unlock();
    }
}

impl<T: core::fmt::Debug> core::fmt::Debug for Mutex<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.try_lock() {
            Some(g) => f.debug_tuple("Mutex").field(&*g).finish(),
            None => f.write_str("Mutex(locked)"),
        }
    }
}

pub struct Condvar {
    seq: AtomicU32,
}

impl Default for Condvar {
    fn default() -> Condvar {
        Condvar::new()
    }
}

impl Condvar {
    pub const fn new() -> Condvar {
        Condvar {
            seq: AtomicU32::new(0),
        }
    }

    pub fn wait<'a, T>(&self, g: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
        let m = g.m;
        let seq = self.seq.load(Ordering::Acquire);
        drop(g);
        loop {
            if self.seq.load(Ordering::Acquire) != seq {
                break;
            }
            match futex::wait(&self.seq, seq, None) {
                Ok(_) => break,
                Err(e) if e.0 == 11 || e.0 == 4 => continue,
                Err(_) => break,
            }
        }
        m.lock()
    }

    pub fn wait_timeout<'a, T>(
        &self,
        g: MutexGuard<'a, T>,
        timeout: &Timespec,
    ) -> MutexGuard<'a, T> {
        let m = g.m;
        let seq = self.seq.load(Ordering::Acquire);
        drop(g);
        let left = *timeout;
        loop {
            if self.seq.load(Ordering::Acquire) != seq {
                break;
            }
            match futex::wait(&self.seq, seq, Some(&left)) {
                Ok(_) => break,
                Err(e) if e.0 == 11 || e.0 == 4 => continue,
                Err(_) => break,
            }
        }
        m.lock()
    }

    pub fn notify_one(&self) {
        self.seq.fetch_add(1, Ordering::Release);
        let _ = futex::wake(&self.seq, 1);
    }

    pub fn notify_all(&self) {
        self.seq.fetch_add(1, Ordering::Release);
        let _ = futex::wake(&self.seq, crate::futex::WAKE_ALL);
    }
}

const WRITER: u32 = 1;
const WRITER_WANTED: u32 = 2;

#[derive(Clone, Copy, Default)]
struct RwState {
    readers: u32,
    flags: u32,
}

pub struct RwLock<T> {
    state: Mutex<RwState>,
    cv: Condvar,
    data: UnsafeCell<T>,
}

unsafe impl<T: Send> Send for RwLock<T> {}
unsafe impl<T: Send> Sync for RwLock<T> {}

pub struct ReadGuard<'a, T> {
    l: &'a RwLock<T>,
}

pub struct WriteGuard<'a, T> {
    l: &'a RwLock<T>,
}

impl<T> RwLock<T> {
    pub const fn new(v: T) -> RwLock<T> {
        RwLock {
            state: Mutex::new(RwState {
                readers: 0,
                flags: 0,
            }),
            cv: Condvar::new(),
            data: UnsafeCell::new(v),
        }
    }

    pub fn read(&self) -> ReadGuard<'_, T> {
        let mut g = self.state.lock();
        loop {
            if g.flags & (WRITER | WRITER_WANTED) == 0 {
                g.readers += 1;
                break;
            }
            g = self.cv.wait(g);
        }
        drop(g);
        ReadGuard { l: self }
    }

    pub fn write(&self) -> WriteGuard<'_, T> {
        let mut g = self.state.lock();
        g.flags |= WRITER_WANTED;
        loop {
            if g.readers == 0 {
                break;
            }
            g = self.cv.wait(g);
        }
        g.flags = WRITER;
        drop(g);
        WriteGuard { l: self }
    }

    fn read_unlock(&self) {
        let mut g = self.state.lock();
        g.readers -= 1;
        if g.readers == 0 {
            self.cv.notify_one();
        }
        drop(g);
    }

    fn write_unlock(&self) {
        let mut g = self.state.lock();
        g.flags = 0;
        self.cv.notify_all();
        drop(g);
    }
}

impl<T> core::ops::Deref for ReadGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        unsafe { &*self.l.data.get() }
    }
}

impl<T> core::ops::Deref for WriteGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        unsafe { &*self.l.data.get() }
    }
}

impl<T> core::ops::DerefMut for WriteGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.l.data.get() }
    }
}

impl<T> Drop for ReadGuard<'_, T> {
    fn drop(&mut self) {
        self.l.read_unlock();
    }
}

impl<T> Drop for WriteGuard<'_, T> {
    fn drop(&mut self) {
        self.l.write_unlock();
    }
}

const ONCE_IDLE: u32 = 0;
const ONCE_RUNNING: u32 = 1;
const ONCE_DONE: u32 = 2;

pub struct Once {
    state: AtomicU32,
}

impl Default for Once {
    fn default() -> Once {
        Once::new()
    }
}

impl Once {
    pub const fn new() -> Once {
        Once {
            state: AtomicU32::new(ONCE_IDLE),
        }
    }

    pub fn call_once<F: FnMut()>(&self, mut f: F) {
        if self.state.load(Ordering::Acquire) == ONCE_DONE {
            return;
        }
        if self
            .state
            .compare_exchange(
                ONCE_IDLE,
                ONCE_RUNNING,
                Ordering::Acquire,
                Ordering::Relaxed,
            )
            .is_ok()
        {
            f();
            self.state.store(ONCE_DONE, Ordering::Release);
            let _ = futex::wake(&self.state, crate::futex::WAKE_ALL);
            return;
        }
        let mut spins = 64;
        loop {
            let s = self.state.load(Ordering::Acquire);
            if s == ONCE_DONE {
                return;
            }
            if spins > 0 {
                core::hint::spin_loop();
                spins -= 1;
                continue;
            }
            let _ = futex::wait(&self.state, ONCE_RUNNING, None);
        }
    }

    pub fn is_completed(&self) -> bool {
        self.state.load(Ordering::Acquire) == ONCE_DONE
    }
}

pub struct Barrier {
    m: Mutex<(u32, u32)>,
    cv: Condvar,
    n: u32,
}

impl Barrier {
    pub fn new(n: u32) -> Barrier {
        Barrier {
            m: Mutex::new((0, 0)),
            cv: Condvar::new(),
            n,
        }
    }

    pub fn wait(&self) -> bool {
        let mut g = self.m.lock();
        g.0 += 1;
        if g.0 == self.n {
            g.0 = 0;
            g.1 += 1;
            self.cv.notify_all();
            drop(g);
            return true;
        }
        let cur = g.1;
        loop {
            if g.1 != cur {
                break;
            }
            g = self.cv.wait(g);
        }
        drop(g);
        false
    }
}
