pub type JmpBuf = [usize; 32];

pub const JMP_BUF_WORDS: usize = 32;

#[cfg(target_arch = "x86_64")]
#[unsafe(naked)]
pub unsafe extern "C" fn setjmp(env: *mut JmpBuf) -> i32 {
    core::arch::naked_asm!(
        "mov rcx, [rsp]",
        "mov [rdi + 0], rbx",
        "mov [rdi + 8], rbp",
        "mov [rdi + 16], r12",
        "mov [rdi + 24], r13",
        "mov [rdi + 32], r14",
        "mov [rdi + 40], r15",
        "lea rax, [rsp + 8]",
        "mov [rdi + 48], rax",
        "mov [rdi + 56], rcx",
        "xor eax, eax",
        "ret",
    );
}

#[cfg(target_arch = "x86_64")]
#[unsafe(naked)]
pub unsafe extern "C" fn longjmp(env: *mut JmpBuf, val: i32) -> ! {
    core::arch::naked_asm!(
        "mov rcx, [rdi + 56]",
        "mov rbx, [rdi + 0]",
        "mov rbp, [rdi + 8]",
        "mov r12, [rdi + 16]",
        "mov r13, [rdi + 24]",
        "mov r14, [rdi + 32]",
        "mov r15, [rdi + 40]",
        "mov rsp, [rdi + 48]",
        "mov eax, esi",
        "test eax, eax",
        "jnz 9f",
        "mov eax, 1",
        "9:",
        "jmp rcx",
    );
}

#[cfg(target_arch = "aarch64")]
#[unsafe(naked)]
pub unsafe extern "C" fn setjmp(env: *mut JmpBuf) -> i32 {
    core::arch::naked_asm!(
        "stp x19, x20, [x0, #0]",
        "stp x21, x22, [x0, #16]",
        "stp x23, x24, [x0, #32]",
        "stp x25, x26, [x0, #48]",
        "stp x27, x28, [x0, #64]",
        "mov x2, sp",
        "stp x29, x2, [x0, #80]",
        "str x30, [x0, #96]",
        "mov w0, #0",
        "ret",
    );
}

#[cfg(target_arch = "aarch64")]
#[unsafe(naked)]
pub unsafe extern "C" fn longjmp(env: *mut JmpBuf, val: i32) -> ! {
    core::arch::naked_asm!(
        "ldp x19, x20, [x0, #0]",
        "ldp x21, x22, [x0, #16]",
        "ldp x23, x24, [x0, #32]",
        "ldp x25, x26, [x0, #48]",
        "ldp x27, x28, [x0, #64]",
        "ldp x29, x2, [x0, #80]",
        "ldr x30, [x0, #96]",
        "mov sp, x2",
        "mov w0, w1",
        "cbnz w0, 1f",
        "mov w0, #1",
        "1:",
        "ret",
    );
}
