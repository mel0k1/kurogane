use crate::errno::Errno;
use crate::sys::{self, nr};
use core::sync::atomic::{AtomicU32, Ordering};

pub const ATEXIT_MAX: usize = 64;

#[derive(Clone, Copy)]
struct AtexitSlot {
    f: usize,
    arg: usize,
    cxa: u32,
}

struct AtexitTable {
    slots: [AtexitSlot; ATEXIT_MAX],
    count: usize,
    over: u32,
}

unsafe impl Send for AtexitTable {}

impl AtexitTable {
    const fn new() -> AtexitTable {
        AtexitTable {
            slots: [AtexitSlot {
                f: 0,
                arg: 0,
                cxa: 0,
            }; ATEXIT_MAX],
            count: 0,
            over: 0,
        }
    }
}

static ATEXIT: crate::sync::Mutex<AtexitTable> = crate::sync::Mutex::new(AtexitTable::new());

pub fn atexit(f: extern "C" fn()) -> Result<(), Errno> {
    register(f as usize, 0, 0)
}

pub fn __cxa_atexit(f: extern "C" fn(*mut u8), arg: *mut u8, _dso: *mut u8) -> Result<(), Errno> {
    register(f as usize, arg as usize, 1)
}

fn register(f: usize, arg: usize, cxa: u32) -> Result<(), Errno> {
    if f == 0 {
        return Err(crate::errno::EINVAL);
    }
    let mut t = ATEXIT.lock();
    if t.count >= ATEXIT_MAX {
        t.over += 1;
        return Err(crate::errno::ENOMEM);
    }
    let i = t.count;
    t.slots[i] = AtexitSlot { f, arg, cxa };
    t.count = i + 1;
    Ok(())
}

fn run_exit_handlers() {
    loop {
        let slot = {
            let mut t = ATEXIT.lock();
            if t.count == 0 {
                None
            } else {
                t.count -= 1;
                Some(t.slots[t.count])
            }
        };
        let s = match slot {
            Some(s) => s,
            None => break,
        };
        unsafe {
            if s.cxa == 1 {
                let f: extern "C" fn(*mut u8) = core::mem::transmute(s.f);
                f(s.arg as *mut u8);
            } else {
                let f: extern "C" fn() = core::mem::transmute(s.f);
                f();
            }
        }
    }
}

pub fn abort() -> ! {
    unsafe {
        let _ = crate::signal::sigprocmask(crate::signal::SIG_SETMASK, Some(0), None);
        let _ = crate::signal::kill(getpid() as i32, crate::signal::SIGABRT);
        let act = crate::signal::SigAction::dfl();
        let _ = crate::signal::sigaction(crate::signal::SIGABRT, &act, None);
        let _ = crate::signal::kill(getpid() as i32, crate::signal::SIGABRT);
    }
    exit(127)
}

static ABORTING: AtomicU32 = AtomicU32::new(0);

pub fn exit(code: i32) -> ! {
    if ABORTING.swap(1, Ordering::AcqRel) == 0 {
        run_exit_handlers();
    }
    unsafe { sys::syscall1(nr::EXIT_GROUP, code as usize) };
    loop {
        core::hint::spin_loop();
    }
}

pub fn getpid() -> u32 {
    let ret = unsafe { sys::syscall0(nr::GETPID) };
    ret as u32
}

pub fn getppid() -> u32 {
    let ret = unsafe { sys::syscall0(nr::GETPPID) };
    ret as u32
}

pub fn getuid() -> u32 {
    let ret = unsafe { sys::syscall0(nr::GETUID) };
    ret as u32
}

pub fn geteuid() -> u32 {
    let ret = unsafe { sys::syscall0(nr::GETEUID) };
    ret as u32
}

pub fn getgid() -> u32 {
    let ret = unsafe { sys::syscall0(nr::GETGID) };
    ret as u32
}

pub fn getegid() -> u32 {
    let ret = unsafe { sys::syscall0(nr::GETEGID) };
    ret as u32
}

pub fn reboot(cmd: u32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall3(nr::REBOOT, 0xfee1dead, 672274793, cmd as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn sethostname(name: &[u8]) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall2(nr::SETHOSTNAME, name.as_ptr() as usize, name.len()) };
    sys::cvt(ret).map(|_| ())
}

#[cfg(target_arch = "x86_64")]
pub unsafe fn fork() -> Result<u32, Errno> {
    let ret = unsafe { sys::syscall0(nr::FORK) };
    if ret == 0 {
        Ok(0)
    } else {
        sys::cvt(ret).map(|v| v as u32)
    }
}

#[cfg(target_arch = "aarch64")]
pub unsafe fn fork() -> Result<u32, Errno> {
    let ret = unsafe { sys::syscall5(nr::CLONE, 17, 0, 0, 0, 0) };
    if ret == 0 {
        Ok(0)
    } else {
        sys::cvt(ret).map(|v| v as u32)
    }
}

pub unsafe fn execve(path: &[u8], argv: &[*const u8], envp: &[*const u8]) -> Result<(), Errno> {
    let ret = unsafe {
        sys::syscall3(
            nr::EXECVE,
            path.as_ptr() as usize,
            argv.as_ptr() as usize,
            envp.as_ptr() as usize,
        )
    };
    sys::cvt(ret).map(|_| ())
}

pub fn wait4(pid: i32, flags: i32) -> Result<(i32, i32), Errno> {
    let mut status: i32 = 0;
    let ret = unsafe {
        sys::syscall4(
            nr::WAIT4,
            pid as usize,
            &mut status as *mut i32 as usize,
            flags as usize,
            0,
        )
    };
    sys::cvt(ret).map(|r| (r as i32, status))
}

pub fn wifexited(status: i32) -> bool {
    status & 0x7f == 0
}

pub fn wexitstatus(status: i32) -> i32 {
    (status >> 8) & 0xff
}

pub fn wifsignaled(status: i32) -> bool {
    let s = status & 0x7f;
    s != 0 && s != 0x7f
}

pub fn wtermsig(status: i32) -> i32 {
    status & 0x7f
}

pub fn wifstopped(status: i32) -> bool {
    status & 0xff == 0x7f
}

pub fn wstopsig(status: i32) -> i32 {
    status >> 8
}

pub fn wifcontinued(status: i32) -> bool {
    status == 0xffff
}

pub fn exit_code(status: i32) -> i32 {
    (status >> 8) & 0xff
}

pub fn setpgid(pid: i32, pgid: i32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall2(nr::SETPGID, pid as usize, pgid as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn setsid() -> Result<u32, Errno> {
    let ret = unsafe { sys::syscall0(nr::SETSID) };
    sys::cvt(ret).map(|v| v as u32)
}

pub fn kill(pid: i32, sig: i32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall2(nr::KILL, pid as usize, sig as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn tgkill(tgid: i32, tid: i32, sig: i32) -> Result<(), Errno> {
    let ret = unsafe { sys::syscall3(nr::TGKILL, tgid as usize, tid as usize, sig as usize) };
    sys::cvt(ret).map(|_| ())
}

pub fn signaled(status: i32) -> bool {
    status & 0x7f != 0
}

pub const SPAWN_MAX_EXTRA: usize = 30;
pub const SPAWN_EXIT_EXEC_FAIL: i32 = 127;

pub struct Spawn<'a> {
    pub path: &'a [u8],
    pub args: &'a [&'a [u8]],
    pub envs: &'a [&'a [u8]],
}

fn put_str(scratch: &mut [u8], n: &mut usize, s: &[u8]) -> Result<usize, Errno> {
    if *n + s.len() + 1 > scratch.len() {
        return Err(crate::errno::EINVAL);
    }
    scratch[*n..*n + s.len()].copy_from_slice(s);
    scratch[*n + s.len()] = 0;
    let off = *n;
    *n += s.len() + 1;
    Ok(off)
}

pub fn spawn(spec: &Spawn, scratch: &mut [u8]) -> Result<u32, Errno> {
    if spec.path.is_empty() {
        return Err(crate::errno::EINVAL);
    }
    if spec.args.len() > SPAWN_MAX_EXTRA || spec.envs.len() > SPAWN_MAX_EXTRA {
        return Err(crate::errno::EINVAL);
    }
    let mut n = 0usize;
    let path_off = put_str(scratch, &mut n, spec.path)?;
    let mut arg_off = [0usize; SPAWN_MAX_EXTRA];
    for (i, a) in spec.args.iter().enumerate() {
        arg_off[i] = put_str(scratch, &mut n, a)?;
    }
    let mut env_off = [0usize; SPAWN_MAX_EXTRA];
    for (i, e) in spec.envs.iter().enumerate() {
        env_off[i] = put_str(scratch, &mut n, e)?;
    }
    let base = scratch.as_ptr() as usize;
    let mut argv = [0usize; SPAWN_MAX_EXTRA + 2];
    argv[0] = base + path_off;
    for i in 0..spec.args.len() {
        argv[i + 1] = base + arg_off[i];
    }
    argv[spec.args.len() + 1] = 0;
    let mut envp = [0usize; SPAWN_MAX_EXTRA + 1];
    for i in 0..spec.envs.len() {
        envp[i] = base + env_off[i];
    }
    envp[spec.envs.len()] = 0;
    let pid = unsafe { fork()? };
    if pid == 0 {
        let path_nul = &scratch[path_off..path_off + spec.path.len() + 1];
        let argv_ptrs: [*const u8; SPAWN_MAX_EXTRA + 2] =
            core::array::from_fn(|i| argv[i] as *const u8);
        let envp_ptrs: [*const u8; SPAWN_MAX_EXTRA + 1] =
            core::array::from_fn(|i| envp[i] as *const u8);
        let _ = unsafe {
            execve(
                path_nul,
                &argv_ptrs[..spec.args.len() + 2],
                &envp_ptrs[..spec.envs.len() + 1],
            )
        };
        exit(SPAWN_EXIT_EXEC_FAIL);
    }
    Ok(pid)
}

pub fn spawn_wait(spec: &Spawn, scratch: &mut [u8]) -> Result<(i32, i32), Errno> {
    let pid = spawn(spec, scratch)? as i32;
    wait4(pid, 0)
}

pub enum SpawnAction<'a> {
    Open {
        fd: i32,
        path: &'a [u8],
        flags: i32,
        mode: u32,
    },
    Close(i32),
    Dup2 {
        old: i32,
        new: i32,
    },
}

const SPAWN_ACTIONS_MAX: usize = 16;

pub fn spawn_with_actions(
    spec: &Spawn,
    actions: &[SpawnAction],
    scratch: &mut [u8],
) -> Result<u32, Errno> {
    if spec.path.is_empty() {
        return Err(crate::errno::EINVAL);
    }
    if spec.args.len() > SPAWN_MAX_EXTRA || spec.envs.len() > SPAWN_MAX_EXTRA {
        return Err(crate::errno::EINVAL);
    }
    if actions.len() > SPAWN_ACTIONS_MAX {
        return Err(crate::errno::EINVAL);
    }
    let mut n = 0usize;
    let path_off = put_str(scratch, &mut n, spec.path)?;
    let mut arg_off = [0usize; SPAWN_MAX_EXTRA];
    for (i, a) in spec.args.iter().enumerate() {
        arg_off[i] = put_str(scratch, &mut n, a)?;
    }
    let mut env_off = [0usize; SPAWN_MAX_EXTRA];
    for (i, e) in spec.envs.iter().enumerate() {
        env_off[i] = put_str(scratch, &mut n, e)?;
    }
    let mut act_off = [0usize; SPAWN_ACTIONS_MAX];
    for (i, a) in actions.iter().enumerate() {
        if let SpawnAction::Open { path, .. } = a {
            act_off[i] = put_str(scratch, &mut n, path)?;
        }
    }
    let base = scratch.as_ptr() as usize;
    let mut argv = [0usize; SPAWN_MAX_EXTRA + 2];
    argv[0] = base + path_off;
    for i in 0..spec.args.len() {
        argv[i + 1] = base + arg_off[i];
    }
    argv[spec.args.len() + 1] = 0;
    let mut envp = [0usize; SPAWN_MAX_EXTRA + 1];
    for i in 0..spec.envs.len() {
        envp[i] = base + env_off[i];
    }
    envp[spec.envs.len()] = 0;
    let pid = unsafe { fork()? };
    if pid == 0 {
        for (i, a) in actions.iter().enumerate() {
            let _ = i;
            match a {
                SpawnAction::Open {
                    fd,
                    path,
                    flags,
                    mode,
                } => {
                    let path_nul = &scratch[act_off[i]..act_off[i] + path.len() + 1];
                    let opened = match crate::io::open(path_nul, *flags, *mode) {
                        Ok(v) => v.0,
                        Err(_) => exit(126),
                    };
                    if opened != *fd {
                        let _ = crate::io::dup2(crate::io::Fd(opened), crate::io::Fd(*fd));
                        let _ = crate::io::close(crate::io::Fd(opened));
                    }
                }
                SpawnAction::Close(fd) => {
                    let _ = crate::io::close(crate::io::Fd(*fd));
                }
                SpawnAction::Dup2 { old, new } => {
                    let _ = crate::io::dup2(crate::io::Fd(*old), crate::io::Fd(*new));
                }
            }
        }
        let path_nul = &scratch[path_off..path_off + spec.path.len() + 1];
        let argv_ptrs: [*const u8; SPAWN_MAX_EXTRA + 2] =
            core::array::from_fn(|i| argv[i] as *const u8);
        let envp_ptrs: [*const u8; SPAWN_MAX_EXTRA + 1] =
            core::array::from_fn(|i| envp[i] as *const u8);
        let _ = unsafe {
            execve(
                path_nul,
                &argv_ptrs[..spec.args.len() + 2],
                &envp_ptrs[..spec.envs.len() + 1],
            )
        };
        exit(SPAWN_EXIT_EXEC_FAIL);
    }
    Ok(pid)
}
