use crate::errno::{self, Errno};
use crate::futex;
use crate::mem;
use crate::sync::Mutex;
use crate::thread::{self, Thread};
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

pub const PTHREAD_CREATE_JOINABLE: i32 = 0;
pub const PTHREAD_CREATE_DETACHED: i32 = 1;

pub type PthreadT = usize;
pub type StartFn = extern "C" fn(*mut u8) -> *mut u8;
pub type DtorFn = extern "C" fn(*mut u8);

pub const PTHREAD_KEYS_MAX: usize = 32;
const PTHREAD_SLOTS_MAX: usize = 64;

pub const PTHREAD_MUTEX_INITIALIZER_MAGIC: u32 = 0x5054_4D58;

#[repr(C)]
pub struct PthreadAttr {
    detach: i32,
    stack: usize,
}

impl PthreadAttr {
    pub const fn new() -> PthreadAttr {
        PthreadAttr {
            detach: PTHREAD_CREATE_JOINABLE,
            stack: 0,
        }
    }

    pub fn init(&mut self) {
        self.detach = PTHREAD_CREATE_JOINABLE;
        self.stack = 0;
    }

    pub fn destroy(&mut self) {}

    pub fn set_detach_state(&mut self, state: i32) -> Result<(), Errno> {
        if state != PTHREAD_CREATE_JOINABLE && state != PTHREAD_CREATE_DETACHED {
            return Err(errno::EINVAL);
        }
        self.detach = state;
        Ok(())
    }

    pub fn get_detach_state(&self) -> i32 {
        self.detach
    }

    pub fn set_stack_size(&mut self, sz: usize) -> Result<(), Errno> {
        if sz != 0 && sz < thread::MIN_STACK_SIZE {
            return Err(errno::EINVAL);
        }
        self.stack = sz;
        Ok(())
    }

    pub fn get_stack_size(&self) -> usize {
        self.stack
    }
}

impl Default for PthreadAttr {
    fn default() -> PthreadAttr {
        PthreadAttr::new()
    }
}

pub fn attr_init(a: &mut PthreadAttr) -> i32 {
    a.init();
    0
}

pub fn attr_destroy(a: &mut PthreadAttr) -> i32 {
    a.destroy();
    0
}

pub fn attr_setdetachstate(a: &mut PthreadAttr, s: i32) -> i32 {
    match a.set_detach_state(s) {
        Ok(_) => 0,
        Err(e) => e.0 as i32,
    }
}

pub fn attr_getdetachstate(a: &PthreadAttr) -> i32 {
    a.get_detach_state()
}

pub fn attr_setstacksize(a: &mut PthreadAttr, sz: usize) -> i32 {
    match a.set_stack_size(sz) {
        Ok(_) => 0,
        Err(e) => e.0 as i32,
    }
}

pub fn attr_getstacksize(a: &PthreadAttr) -> usize {
    a.get_stack_size()
}

struct PCtx {
    start: StartFn,
    arg: *mut u8,
    retval: AtomicUsize,
    done: AtomicU32,
    detached: AtomicU32,
    env: AtomicUsize,
}

extern "C" fn tramp(c: usize) -> u32 {
    unsafe {
        let pc = c as *mut PCtx;
        let mut env: [usize; 32] = [0; 32];
        (*pc)
            .env
            .store(&mut env as *mut [usize; 32] as usize, Ordering::Release);
        let jmp = crate::jmp::setjmp(&mut env as *mut crate::jmp::JmpBuf);
        if jmp == 0 {
            let start = (*pc).start;
            let arg = (*pc).arg;
            let r = start(arg);
            (*pc).retval.store(r as usize, Ordering::Release);
        }
        run_key_dtors();
        (*pc).done.store(1, Ordering::Release);
        let _ = futex::wake(&(*pc).done, futex::WAKE_ALL);
        if (*pc).detached.load(Ordering::Acquire) == 1 {
            mem::free(c as *mut u8);
        }
    }
    0
}

struct Slot {
    tid: u32,
    thread: Option<Thread>,
    pctx: usize,
}

const EMPTY_SLOT: Slot = Slot {
    tid: 0,
    thread: None,
    pctx: 0,
};

static SLOTS: Mutex<[Slot; PTHREAD_SLOTS_MAX]> = Mutex::new([EMPTY_SLOT; PTHREAD_SLOTS_MAX]);

fn take_slot(tid: u32) -> Option<(Option<Thread>, usize)> {
    let mut g = SLOTS.lock();
    for s in g.iter_mut() {
        if s.tid == tid && s.thread.is_some() {
            s.tid = 0;
            return Some((s.thread.take(), s.pctx));
        }
    }
    None
}

fn free_slot(tid: u32) {
    let mut g = SLOTS.lock();
    for s in g.iter_mut() {
        if s.tid == tid {
            s.tid = 0;
            s.pctx = 0;
            return;
        }
    }
}

pub fn self_() -> PthreadT {
    thread::gettid() as PthreadT
}

pub fn equal(a: PthreadT, b: PthreadT) -> i32 {
    (a == b) as i32
}

pub fn create(attr: Option<&PthreadAttr>, start: StartFn, arg: *mut u8) -> Result<PthreadT, Errno> {
    let detached = match attr {
        Some(a) => a.detach == PTHREAD_CREATE_DETACHED,
        None => false,
    };
    let raw = mem::malloc(core::mem::size_of::<PCtx>())?;
    unsafe {
        let pc = raw as *mut PCtx;
        core::ptr::write(
            pc,
            PCtx {
                start,
                arg,
                retval: AtomicUsize::new(0),
                done: AtomicU32::new(0),
                detached: AtomicU32::new(detached as u32),
                env: AtomicUsize::new(0),
            },
        );
    }
    let th = Thread::spawn(tramp, raw as usize)?;
    let tid = th.tid() as u32;
    let mut placed = false;
    {
        let mut g = SLOTS.lock();
        for s in g.iter_mut() {
            if s.tid == 0 && s.thread.is_none() {
                s.tid = tid;
                s.thread = Some(th);
                s.pctx = raw as usize;
                placed = true;
                break;
            }
        }
    }
    if !placed && let Ok(t) = Thread::spawn(tramp, raw as usize) {
        t.detach();
        unsafe {
            (*(raw as *mut PCtx)).detached.store(1, Ordering::Release);
        }
        return Err(errno::EAGAIN);
    }
    if detached && let Some((Some(t), _)) = take_slot(tid) {
        t.detach();
    }
    Ok(tid as PthreadT)
}

pub fn join(t: PthreadT, retval: Option<&mut usize>) -> Result<(), Errno> {
    let tid = t as u32;
    let (th, pctx) = match take_slot(tid) {
        Some(v) => v,
        None => return Err(errno::ESRCH),
    };
    unsafe {
        let pc = pctx as *mut PCtx;
        loop {
            let d = (*pc).done.load(Ordering::Acquire);
            if d == 1 {
                break;
            }
            let _ = futex::wait(&(*pc).done, d, None);
        }
        let r = (*pc).retval.load(Ordering::Acquire);
        if let Some(out) = retval {
            *out = r;
        }
    }
    free_slot(tid);
    mem::free(pctx as *mut u8);
    if let Some(th) = th {
        th.join()?;
    }
    Ok(())
}

pub fn detach(t: PthreadT) -> Result<(), Errno> {
    let tid = t as u32;
    match take_slot(tid) {
        Some((th, pctx)) => {
            unsafe {
                (*(pctx as *mut PCtx)).detached.store(1, Ordering::Release);
            }
            if let Some(th) = th {
                th.detach();
            }
            Ok(())
        }
        None => Err(errno::ESRCH),
    }
}

pub fn exit(retval: *mut u8) -> ! {
    let tid = thread::gettid() as u32;
    unsafe {
        let slot = {
            let g = SLOTS.lock();
            let mut found = 0usize;
            for s in g.iter() {
                if s.tid == tid {
                    found = s.pctx;
                    break;
                }
            }
            found
        };
        if slot != 0 {
            let pc = slot as *mut PCtx;
            (*pc).retval.store(retval as usize, Ordering::Release);
            let env = (*pc).env.load(Ordering::Acquire);
            if env != 0 {
                crate::jmp::longjmp(env as *mut crate::jmp::JmpBuf, 1);
            }
        }
    }
    crate::process::exit(0)
}

#[repr(C)]
pub struct PthreadMutexT {
    word: AtomicU32,
}

const M_LOCKED: u32 = 1;
const M_CONTENDED: u32 = 2;

impl Default for PthreadMutexT {
    fn default() -> PthreadMutexT {
        PthreadMutexT::new()
    }
}

impl PthreadMutexT {
    pub const fn new() -> PthreadMutexT {
        PthreadMutexT {
            word: AtomicU32::new(0),
        }
    }

    pub fn lock(&self) {
        if self
            .word
            .compare_exchange(0, M_LOCKED, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            let mut spins = 64;
            loop {
                if self.word.swap(M_CONTENDED, Ordering::Acquire) == 0 {
                    return;
                }
                if spins > 0 {
                    core::hint::spin_loop();
                    spins -= 1;
                    continue;
                }
                let _ = futex::wait(&self.word, M_CONTENDED, None);
            }
        }
    }

    pub fn try_lock(&self) -> bool {
        self.word
            .compare_exchange(0, M_LOCKED, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
    }

    pub fn unlock(&self) {
        if self.word.swap(0, Ordering::Release) == M_CONTENDED {
            let _ = futex::wake(&self.word, 1);
        }
    }
}

pub fn mutex_init(m: &PthreadMutexT) -> i32 {
    m.word.store(0, Ordering::Release);
    0
}

pub fn mutex_destroy(_m: &PthreadMutexT) -> i32 {
    0
}

pub fn mutex_lock(m: &PthreadMutexT) -> i32 {
    m.lock();
    0
}

pub fn mutex_trylock(m: &PthreadMutexT) -> i32 {
    if m.try_lock() {
        0
    } else {
        errno::EBUSY.0 as i32
    }
}

pub fn mutex_unlock(m: &PthreadMutexT) -> i32 {
    m.unlock();
    0
}

const RW_WRITER: u32 = 1 << 31;
const RW_WANTED: u32 = 1 << 30;
const RW_READERS_MASK: u32 = !(RW_WRITER | RW_WANTED);

#[repr(C)]
pub struct PthreadRwLockT {
    pub word: AtomicU32,
}

pub fn rwlock_init(r: &PthreadRwLockT) -> i32 {
    r.word.store(0, Ordering::Release);
    0
}

pub fn rwlock_destroy(_r: &PthreadRwLockT) -> i32 {
    0
}

pub fn rwlock_rdlock(r: &PthreadRwLockT) -> i32 {
    loop {
        let s = r.word.load(Ordering::Acquire);
        if s & (RW_WRITER | RW_WANTED) == 0 {
            if r.word
                .compare_exchange_weak(s, s + 1, Ordering::Acquire, Ordering::Relaxed)
                .is_ok()
            {
                return 0;
            }
        } else {
            let _ = futex::wait(&r.word, s, None);
        }
    }
}

pub fn rwlock_tryrdlock(r: &PthreadRwLockT) -> i32 {
    let s = r.word.load(Ordering::Acquire);
    if s & (RW_WRITER | RW_WANTED) == 0
        && r.word
            .compare_exchange(s, s + 1, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
    {
        0
    } else {
        errno::EBUSY.0 as i32
    }
}

pub fn rwlock_wrlock(r: &PthreadRwLockT) -> i32 {
    loop {
        let s = r.word.load(Ordering::Acquire);
        if s == 0 {
            if r.word
                .compare_exchange_weak(0, RW_WRITER, Ordering::Acquire, Ordering::Relaxed)
                .is_ok()
            {
                return 0;
            }
        } else {
            let want = s | RW_WANTED;
            if want != s {
                let _ = r
                    .word
                    .compare_exchange(s, want, Ordering::Release, Ordering::Relaxed);
            }
            let _ = futex::wait(&r.word, want, None);
        }
    }
}

pub fn rwlock_trywrlock(r: &PthreadRwLockT) -> i32 {
    if r.word
        .compare_exchange(0, RW_WRITER, Ordering::Acquire, Ordering::Relaxed)
        .is_ok()
    {
        0
    } else {
        errno::EBUSY.0 as i32
    }
}

pub fn rwlock_unlock(r: &PthreadRwLockT) -> i32 {
    loop {
        let s = r.word.load(Ordering::Acquire);
        if s & RW_WRITER != 0 {
            if r.word
                .compare_exchange(s, 0, Ordering::Release, Ordering::Relaxed)
                .is_ok()
            {
                let _ = futex::wake(&r.word, futex::WAKE_ALL);
                return 0;
            }
        } else {
            let readers = s & RW_READERS_MASK;
            if readers == 0 {
                return 0;
            }
            let next = (readers - 1) | (s & RW_WANTED);
            if r.word
                .compare_exchange(s, next, Ordering::Release, Ordering::Relaxed)
                .is_ok()
            {
                if readers == 1 && s & RW_WANTED != 0 {
                    let _ = futex::wake(&r.word, futex::WAKE_ALL);
                }
                return 0;
            }
        }
    }
}

#[repr(C)]
pub struct PthreadCondT {
    seq: AtomicU32,
}

impl Default for PthreadCondT {
    fn default() -> PthreadCondT {
        PthreadCondT::new()
    }
}

impl PthreadCondT {
    pub const fn new() -> PthreadCondT {
        PthreadCondT {
            seq: AtomicU32::new(0),
        }
    }

    pub fn wait(&self, m: &PthreadMutexT) {
        let old = self.seq.load(Ordering::Acquire);
        m.unlock();
        let _ = futex::wait(&self.seq, old, None);
        m.lock();
    }

    pub fn wait_timeout(&self, m: &PthreadMutexT, ts: &crate::time::Timespec) -> bool {
        let old = self.seq.load(Ordering::Acquire);
        m.unlock();
        let r = futex::wait(&self.seq, old, Some(ts));
        m.lock();
        r.is_err()
    }

    pub fn signal(&self) {
        self.seq.fetch_add(1, Ordering::Release);
        let _ = futex::wake(&self.seq, 1);
    }

    pub fn broadcast(&self) {
        self.seq.fetch_add(1, Ordering::Release);
        let _ = futex::wake(&self.seq, futex::WAKE_ALL);
    }
}

pub fn cond_init(c: &PthreadCondT) -> i32 {
    c.seq.store(0, Ordering::Release);
    0
}

pub fn cond_destroy(_c: &PthreadCondT) -> i32 {
    0
}

pub fn cond_wait(c: &PthreadCondT, m: &PthreadMutexT) -> i32 {
    c.wait(m);
    0
}

pub fn cond_signal(c: &PthreadCondT) -> i32 {
    c.signal();
    0
}

pub fn cond_broadcast(c: &PthreadCondT) -> i32 {
    c.broadcast();
    0
}

#[repr(C)]
pub struct PthreadOnceT {
    state: AtomicU32,
}

impl Default for PthreadOnceT {
    fn default() -> PthreadOnceT {
        PthreadOnceT::new()
    }
}

impl PthreadOnceT {
    pub const fn new() -> PthreadOnceT {
        PthreadOnceT {
            state: AtomicU32::new(0),
        }
    }

    pub fn call(&self, f: extern "C" fn()) {
        loop {
            match self
                .state
                .compare_exchange(0, 2, Ordering::Acquire, Ordering::Acquire)
            {
                Ok(_) => {
                    f();
                    self.state.store(1, Ordering::Release);
                    let _ = futex::wake(&self.state, futex::WAKE_ALL);
                    return;
                }
                Err(cur) => {
                    if cur == 1 {
                        return;
                    }
                    let _ = futex::wait(&self.state, 2, None);
                }
            }
        }
    }
}

pub fn once_init() -> PthreadOnceT {
    PthreadOnceT::new()
}

pub fn once(o: &PthreadOnceT, f: extern "C" fn()) -> i32 {
    o.call(f);
    0
}

#[repr(C)]
pub struct PthreadBarrierT {
    pub m: PthreadMutexT,
    pub c: PthreadCondT,
    pub total: usize,
    pub count: usize,
    pub generation: usize,
}

pub const PTHREAD_BARRIER_SERIAL_THREAD: i32 = -1;

pub fn barrier_init(b: &mut PthreadBarrierT, total: usize) -> i32 {
    if total == 0 {
        return errno::EINVAL.0 as i32;
    }
    b.m.word.store(0, Ordering::Release);
    b.c.seq.store(0, Ordering::Release);
    b.total = total;
    b.count = 0;
    b.generation = 0;
    0
}

pub fn barrier_destroy(_b: &PthreadBarrierT) -> i32 {
    0
}

pub fn barrier_wait(b: &mut PthreadBarrierT) -> i32 {
    b.m.lock();
    b.count += 1;
    let mut g = b.generation;
    if b.count == b.total {
        b.generation += 1;
        b.count = 0;
        b.c.broadcast();
        b.m.unlock();
        return PTHREAD_BARRIER_SERIAL_THREAD;
    }
    while g == b.generation {
        b.c.wait(&b.m);
        g = b.generation;
    }
    b.m.unlock();
    0
}

struct KeySlot {
    used: bool,
    dtor: Option<DtorFn>,
}

const EMPTY_KEY: KeySlot = KeySlot {
    used: false,
    dtor: None,
};

static KEY_DTORS: Mutex<[KeySlot; PTHREAD_KEYS_MAX]> = Mutex::new([EMPTY_KEY; PTHREAD_KEYS_MAX]);

pub fn key_create(key: &mut usize, dtor: Option<DtorFn>) -> Result<(), Errno> {
    let mut g = KEY_DTORS.lock();
    for (i, slot) in g.iter_mut().enumerate() {
        if !slot.used {
            slot.used = true;
            slot.dtor = dtor;
            *key = i;
            return Ok(());
        }
    }
    Err(errno::EAGAIN)
}

pub fn key_delete(key: usize) -> i32 {
    if key >= PTHREAD_KEYS_MAX {
        return errno::EINVAL.0 as i32;
    }
    let mut g = KEY_DTORS.lock();
    g[key].used = false;
    g[key].dtor = None;
    0
}

pub fn setspecific(key: usize, value: *mut u8) -> i32 {
    if key >= PTHREAD_KEYS_MAX {
        return errno::EINVAL.0 as i32;
    }
    let tp = errno::thread_ptr();
    if tp == 0 {
        return errno::EOPNOTSUPP.0 as i32;
    }
    unsafe {
        let b = tp as *mut errno::TlsBlock;
        (*b).tsd[key] = value as usize;
    }
    0
}

pub fn getspecific(key: usize) -> *mut u8 {
    if key >= PTHREAD_KEYS_MAX {
        return core::ptr::null_mut();
    }
    {
        let g = KEY_DTORS.lock();
        if !g[key].used {
            return core::ptr::null_mut();
        }
    }
    let tp = errno::thread_ptr();
    if tp == 0 {
        return core::ptr::null_mut();
    }
    unsafe {
        let b = tp as *mut errno::TlsBlock;
        (*b).tsd[key] as *mut u8
    }
}

fn run_key_dtors() {
    let dtors: [Option<DtorFn>; PTHREAD_KEYS_MAX] = {
        let g = KEY_DTORS.lock();
        let mut a = [None; PTHREAD_KEYS_MAX];
        for (i, slot) in g.iter().enumerate() {
            a[i] = slot.dtor;
        }
        a
    };
    let tp = errno::thread_ptr();
    if tp == 0 {
        return;
    }
    unsafe {
        let b = tp as *mut errno::TlsBlock;
        for (i, dtor) in dtors.iter().enumerate() {
            let v = (*b).tsd[i];
            if v != 0 {
                (*b).tsd[i] = 0;
                if let Some(d) = dtor {
                    d(v as *mut u8);
                }
            }
        }
    }
}
