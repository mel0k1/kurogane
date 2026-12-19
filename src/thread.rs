use crate::errno::Errno;
use crate::mem;
use crate::sys::{self, nr};
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};

pub const CLONE_VM: usize = 0x00000100;
pub const CLONE_FS: usize = 0x00000200;
pub const CLONE_FILES: usize = 0x00000400;
pub const CLONE_SIGHAND: usize = 0x00000800;
pub const CLONE_THREAD: usize = 0x00010000;
pub const CLONE_SYSVSEM: usize = 0x00040000;
pub const CLONE_SETTLS: usize = 0x00080000;
pub const CLONE_PARENT_SETTID: usize = 0x00100000;
pub const CLONE_CHILD_CLEARTID: usize = 0x00200000;
pub const CLONE_CHILD_SETTID: usize = 0x01000000;

pub const TLS_SIZE: usize = 4096;
pub const GUARD_SIZE: usize = 4096;
pub const CTX_PAGE_SIZE: usize = 4096;
pub const DEFAULT_STACK_SIZE: usize = 65536;
pub const MIN_STACK_SIZE: usize = 4096;

pub const THREAD_FLAGS: usize = CLONE_VM
    | CLONE_FS
    | CLONE_FILES
    | CLONE_SIGHAND
    | CLONE_THREAD
    | CLONE_SYSVSEM
    | CLONE_CHILD_SETTID
    | CLONE_CHILD_CLEARTID;

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(
    ".text",
    ".globl __kurogane_thread_entry",
    "__kurogane_thread_entry:",
    "push rbx",
    "push r14",
    "push rax",
    "mov rbx, rdi",
    "movzx r14d, byte ptr [rbx + 28]",
    "mov r15, [rbx + 32]",
    "mov rbp, [rbx + 40]",
    "mov r12, [rbx + 48]",
    "mov rdi, [rbx + 8]",
    "call qword ptr [rbx]",
    "mov [rbx + 16], eax",
    "mov dword ptr [rbx + 20], 1",
    "lea rdi, [rbx + 20]",
    "mov esi, 129",
    "mov edx, 2147483647",
    "xor r10d, r10d",
    "xor r8d, r8d",
    "mov eax, 202",
    "syscall",
    "cmp r12d, 0",
    "je 3f",
    "mov rdi, r15",
    "mov rsi, rbp",
    "mov eax, 11",
    "syscall",
    "3:",
    "test r14d, r14d",
    "jz 4f",
    "mov rdi, rbx",
    "mov esi, 4096",
    "mov eax, 11",
    "syscall",
    "4:",
    "mov eax, 60",
    "syscall",
    "ud2",
    ".globl __kurogane_clone",
    "__kurogane_clone:",
    "mov r10, rcx",
    "mov rax, 56",
    "syscall",
    "test rax, rax",
    "jnz 1f",
    "mov rdi, r9",
    "jmp __kurogane_thread_entry",
    "1:",
    "ret",
    ".globl __kurogane_clone3",
    "__kurogane_clone3:",
    "mov rax, 435",
    "syscall",
    "test rax, rax",
    "jnz 5f",
    "mov rdi, rdx",
    "jmp __kurogane_thread_entry",
    "5:",
    "ret",
);

#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(
    ".text",
    ".globl __kurogane_thread_entry",
    "__kurogane_thread_entry:",
    "stp x19, x20, [sp, #-16]!",
    "stp x21, x22, [sp, #-16]!",
    "stp x23, x24, [sp, #-16]!",
    "stp x25, xzr, [sp, #-16]!",
    "mov x19, x0",
    "ldr w22, [x19, #28]",
    "ldr x23, [x19, #32]",
    "ldr x24, [x19, #40]",
    "ldr x25, [x19, #48]",
    "ldr x20, [x19, #8]",
    "ldr x21, [x19, #0]",
    "mov x0, x20",
    "blr x21",
    "str w0, [x19, #16]",
    "mov w1, #1",
    "str w1, [x19, #20]",
    "add x0, x19, #20",
    "mov w1, #129",
    "mov x2, #2147483647",
    "mov x3, xzr",
    "mov x4, xzr",
    "mov x5, xzr",
    "mov x8, #98",
    "svc #0",
    "cbz x25, 3f",
    "mov x0, x23",
    "mov x1, x24",
    "mov x8, #215",
    "svc #0",
    "3:",
    "cbz w22, 4f",
    "mov x0, x19",
    "mov x1, #4096",
    "mov x8, #215",
    "svc #0",
    "4:",
    "mov x0, xzr",
    "mov x8, #93",
    "svc #0",
    "brk #0",
    ".globl __kurogane_clone",
    "__kurogane_clone:",
    "mov x6, x3",
    "mov x3, x4",
    "mov x4, x6",
    "mov x8, #220",
    "svc #0",
    "cbnz x0, 1f",
    "mov x0, x5",
    "b __kurogane_thread_entry",
    "1:",
    "ret",
    ".globl __kurogane_clone3",
    "__kurogane_clone3:",
    "mov x8, #435",
    "svc #0",
    "cbnz x0, 5f",
    "mov x0, x2",
    "b __kurogane_thread_entry",
    "5:",
    "ret",
);

unsafe extern "C" {
    fn __kurogane_thread_entry(ctx: usize);
    fn __kurogane_clone(
        flags: usize,
        stack: usize,
        ptid: usize,
        ctid: usize,
        tls: usize,
        ctx: usize,
    ) -> isize;
    fn __kurogane_clone3(args: usize, size: usize, ctx: usize) -> isize;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CloneArgs {
    pub flags: u64,
    pub pidfd: u64,
    pub child_tid: u64,
    pub parent_tid: u64,
    pub exit_signal: u64,
    pub stack: u64,
    pub stack_size: u64,
    pub tls: u64,
}

impl Default for CloneArgs {
    fn default() -> CloneArgs {
        CloneArgs::new()
    }
}

impl CloneArgs {
    pub const fn new() -> CloneArgs {
        CloneArgs {
            flags: 0,
            pidfd: 0,
            child_tid: 0,
            parent_tid: 0,
            exit_signal: 0,
            stack: 0,
            stack_size: 0,
            tls: 0,
        }
    }
}

pub struct LaunchSpec {
    stack_base: *mut u8,
    len: usize,
    tls: *mut u8,
    ctx: *mut u8,
    f: extern "C" fn(usize) -> u32,
    arg: usize,
    owns: u32,
    map_base: usize,
    map_len: usize,
    via3: bool,
}

#[repr(C)]
pub struct ThreadCtx {
    pub f: usize,
    pub arg: usize,
    pub result: AtomicU32,
    pub done: AtomicU32,
    pub tid: AtomicI32,
    pub detached: u32,
    pub map_base: usize,
    pub map_len: usize,
    pub owns_stack: u32,
}

pub struct Thread {
    ctx: *mut ThreadCtx,
}

unsafe impl Send for Thread {}

impl Thread {
    pub fn spawn(f: extern "C" fn(usize) -> u32, arg: usize) -> Result<Thread, Errno> {
        let total = TLS_SIZE + GUARD_SIZE + DEFAULT_STACK_SIZE;
        let base = mem::anon_mmap(total, mem::PROT_READ | mem::PROT_WRITE)?;
        let ctx = mem::anon_mmap(CTX_PAGE_SIZE, mem::PROT_READ | mem::PROT_WRITE)?;
        unsafe {
            (base as *mut crate::errno::TlsBlock)
                .write(crate::errno::TlsBlock::init_at(base as usize));
        }
        let r = unsafe {
            let _ = mem::mprotect(base.add(TLS_SIZE), GUARD_SIZE, mem::PROT_NONE);
            let stack_base = base.add(TLS_SIZE + GUARD_SIZE);
            Thread::launch(LaunchSpec {
                stack_base,
                len: DEFAULT_STACK_SIZE,
                tls: base,
                ctx,
                f,
                arg,
                owns: 1,
                map_base: base as usize,
                map_len: total,
                via3: false,
            })
        };
        match r {
            Ok(t) => Ok(t),
            Err(e) => {
                let _ = mem::munmap(base, total);
                let _ = mem::munmap(ctx, CTX_PAGE_SIZE);
                Err(e)
            }
        }
    }

    pub fn spawn3(f: extern "C" fn(usize) -> u32, arg: usize) -> Result<Thread, Errno> {
        let total = TLS_SIZE + GUARD_SIZE + DEFAULT_STACK_SIZE;
        let base = mem::anon_mmap(total, mem::PROT_READ | mem::PROT_WRITE)?;
        let ctx = mem::anon_mmap(CTX_PAGE_SIZE, mem::PROT_READ | mem::PROT_WRITE)?;
        unsafe {
            (base as *mut crate::errno::TlsBlock)
                .write(crate::errno::TlsBlock::init_at(base as usize));
        }
        let r = unsafe {
            let _ = mem::mprotect(base.add(TLS_SIZE), GUARD_SIZE, mem::PROT_NONE);
            let stack_base = base.add(TLS_SIZE + GUARD_SIZE);
            Thread::launch(LaunchSpec {
                stack_base,
                len: DEFAULT_STACK_SIZE,
                tls: base,
                ctx,
                f,
                arg,
                owns: 1,
                map_base: base as usize,
                map_len: total,
                via3: true,
            })
        };
        match r {
            Ok(t) => Ok(t),
            Err(e) => {
                let _ = mem::munmap(base, total);
                let _ = mem::munmap(ctx, CTX_PAGE_SIZE);
                Err(e)
            }
        }
    }

    pub unsafe fn spawn_with_stack(
        stack: *mut u8,
        len: usize,
        f: extern "C" fn(usize) -> u32,
        arg: usize,
    ) -> Result<Thread, Errno> {
        if len < MIN_STACK_SIZE {
            return Err(crate::errno::EINVAL);
        }
        let ctx = mem::anon_mmap(CTX_PAGE_SIZE, mem::PROT_READ | mem::PROT_WRITE)?;
        let r = unsafe {
            Thread::launch(LaunchSpec {
                stack_base: stack,
                len,
                tls: core::ptr::null_mut(),
                ctx,
                f,
                arg,
                owns: 0,
                map_base: stack as usize,
                map_len: len,
                via3: false,
            })
        };
        match r {
            Ok(t) => Ok(t),
            Err(e) => {
                let _ = mem::munmap(ctx, CTX_PAGE_SIZE);
                Err(e)
            }
        }
    }

    unsafe fn launch(spec: LaunchSpec) -> Result<Thread, Errno> {
        let LaunchSpec {
            stack_base,
            len,
            tls,
            ctx,
            f,
            arg,
            owns,
            map_base,
            map_len,
            via3,
        } = spec;
        let ctx = ctx as *mut ThreadCtx;
        unsafe {
            ctx.write(ThreadCtx {
                f: f as usize,
                arg,
                result: AtomicU32::new(0),
                done: AtomicU32::new(0),
                tid: AtomicI32::new(0),
                detached: 0,
                map_base,
                map_len,
                owns_stack: owns,
            });
            let tid_arg = &mut (*ctx).tid as *mut AtomicI32 as usize;
            let stack_top = (stack_base as usize + len) & !15usize;
            #[cfg(target_arch = "x86_64")]
            let slot = stack_top - 8;
            #[cfg(target_arch = "aarch64")]
            let slot = stack_top - 16;
            let mut flags = THREAD_FLAGS;
            let tls_arg = if !tls.is_null() {
                flags |= CLONE_SETTLS;
                tls as usize
            } else {
                0
            };
            let ret = if via3 {
                let ca = CloneArgs {
                    flags: flags as u64,
                    pidfd: 0,
                    child_tid: tid_arg as u64,
                    parent_tid: 0,
                    exit_signal: 0,
                    stack: slot as u64,
                    stack_size: (stack_top - slot) as u64,
                    tls: tls_arg as u64,
                };
                let r3 = __kurogane_clone3(&ca as *const CloneArgs as usize, 64, ctx as usize);
                if r3 == -38 {
                    __kurogane_clone(flags, slot, 0, tid_arg, tls_arg, ctx as usize)
                } else {
                    r3
                }
            } else {
                __kurogane_clone(flags, slot, 0, tid_arg, tls_arg, ctx as usize)
            };
            if (sys::ERRNO_MAX..0).contains(&ret) {
                return Err(crate::errno::Errno((-ret) as u32));
            }
            Ok(Thread { ctx })
        }
    }

    pub fn tid(&self) -> i32 {
        unsafe { (*self.ctx).tid.load(Ordering::Acquire) }
    }

    pub fn ctx_ptr(&self) -> *mut ThreadCtx {
        self.ctx
    }

    pub fn detach(self) {
        unsafe {
            (*self.ctx).detached = 1;
        }
    }

    pub fn join(self) -> Result<u32, Errno> {
        let ctx = self.ctx;
        loop {
            let d = unsafe { (*ctx).done.load(Ordering::Acquire) };
            if d == 1 {
                break;
            }
            let _ = crate::futex::wait(unsafe { &(*ctx).done }, d, None);
        }
        let result = unsafe { (*ctx).result.load(Ordering::Acquire) };
        let _ = mem::munmap(ctx as *mut u8, CTX_PAGE_SIZE);
        Ok(result)
    }
}

pub fn gettid() -> i32 {
    let ret = unsafe { sys::syscall0(nr::GETTID) };
    ret as i32
}

pub struct MainTls(core::cell::UnsafeCell<crate::errno::TlsBlock>);

unsafe impl Send for MainTls {}
unsafe impl Sync for MainTls {}

pub static MAIN_TLS: MainTls = MainTls(core::cell::UnsafeCell::new(crate::errno::TlsBlock::new()));

pub fn init_main_tls() -> Result<(), Errno> {
    let addr = MAIN_TLS.0.get();
    unsafe {
        (*addr) = crate::errno::TlsBlock::init_at(addr as usize);
        #[cfg(target_arch = "x86_64")]
        {
            const ARCH_SET_FS: usize = 1002;
            let ret = sys::syscall2(nr::ARCH_PRCTL, ARCH_SET_FS, addr as usize);
            sys::cvt(ret)?;
        }
        #[cfg(target_arch = "aarch64")]
        core::arch::asm!("msr tpidr_el0, {}", in(reg) addr);
    }
    Ok(())
}
