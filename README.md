# kurogane

Базовая библиотека пользовательского мира Silex OS. Сырые системные вызовы Linux ABI напрямую из Rust, без libc. Роль в системе та же, что у musl или glibc в обычном Linux: единая точка входа пользовательской программы в ядро. Отличие в подходе: размер и поверхность API растут ровно под нужды Silex, а не под сорок лет POSIX-совместимости.

```text
программа на Rust (no_std)
        │
     kurogane
        │  inline asm: syscall, номера и errno по Linux ABI
        │
ядро Silex / ядро Linux
```

## Как это работает

Библиотека собирается под `x86_64-unknown-none`: ни std, ни libc в линковке нет. Каждый системный вызов это инструкция `syscall` в inline asm: номер в `rax`, аргументы в `rdi`, `rsi`, `rdx`, `r10`, `r8`, `r9`, по x86_64 System V ABI. Ошибка возвращается по Linux-конвенции, минус errno в диапазоне -4095..-1, и `sys::cvt` превращает её в `Result<usize, Errno>`.

Номера системных вызовов, структуры (`stat`, `termios`, `sockaddr`, `sigaction`), errno и поведение совпадают с настоящим Linux. Бинарники, собранные на kurogane, одинаково работают в Silex и на обычном Linux, поэтому тесты гоняются на Linux против реального ядра: если тест зелёный на хосте, ABI-контракт соблюдён.

## Модули

| Модуль | Что даёт |
|---|---|
| `sys` | syscall0..syscall6, конвертация errno, номера системных вызовов |
| `errno` | Errno, полная таблица Linux-кодов, Display, Error |
| `io` | дескрипторы, read/write с write_all и read_exact, open/close, lseek, dup/dup2/dup3, pipe/pipe2, pread/pwrite, readv/writev, fcntl, getdents64 с итератором Dirents |
| `fs` | mount, umount2, chdir, getcwd, mkdir, pivot_root, chroot, rename/unlink/rmdir, link/symlink/readlink, chmod, sync, statfs, семейство *at: openat, unlinkat, renameat, mkdirat и прочие |
| `stat` | Stat с хелперами, stat/lstat/fstat, права и типы файлов, RB_* для reboot |
| `process` | getpid/getppid, fork, execve, wait4 и разбор wait-статуса, setpgid, setsid, kill, exit, reboot, getuid/geteuid/getgid/getegid, spawn и spawn_wait со сборкой argv/envp в scratch-буфере |
| `signal` | SigAction с собственным SA_RESTORER-трамплином, sigaction, sigprocmask, все сигналы 1..31, sigset |
| `termios` | Termios, tcgetattr/tcsetattr, isatty, группы процессов терминала |
| `time` | Timespec, nanosleep, sleep с ретраем по EINTR, clock_gettime, gettimeofday, CLOCK_* |
| `mem` | mmap, munmap, mprotect, madvise, msync, brk, анонимные отображения |
| `rand` | getrandom |
| `uname` | uname: ядро, версия, архитектура, hostname |
| `fmt` | запись u64/i64 в буфер в dec/hex, парсинг int из срезов с проверкой переполнения, trim_ascii |
| `bufio` | BufReader и LineWriter поверх Fd: буферизованный ввод, read_until/read_line, построчная запись |
| `path` | basename, dirname, components, join, normalize, realpath через readlink-цикл с лимитом переходов |
| `env` | разбор argc/argv/envp со стека процесса, итераторы, getenv |
| `net` | сокеты: полный API, poll, SockaddrIn/In6/Un, inet_pton4/inet_ntop4, inet_pton6/inet_ntop6 по RFC 4291, typed-хелперы bind_in/connect_in и прочие |
| `dns` | резолвер A/AAAA: EDNS0-запросы, TCP-fallback по TC-биту, ID из getrandom, негативные ответы по RFC 2308, кеш с TTL, nameservers из /etc/resolv.conf и /proc/net/pnp |
| `netlink` | if_nametoindex, if_indextoname, list_links через RTM_GETLINK-дамп на NETLINK_ROUTE |
| `futex` | FUTEX_WAIT, FUTEX_WAKE, WAIT_BITSET, WAKE_BITSET, CMP_REQUEUE с PRIVATE_FLAG, таймауты |
| `sync` | Mutex с MutexGuard, Condvar с wait_timeout, RwLock с ReadGuard/WriteGuard, Once, Barrier |
| `thread` | потоки через clone и clone3: spawn, spawn3 с откатом на clone, spawn_with_stack, join, detach, стек с guard-страницей и TLS-блоком, gettid |
| `epoll` | create1, ctl, wait, Event с user-data |
| `eventfd` | eventfd2, чтение и запись счётчика |
| `timerfd` | create, settime, gettime, Itimerspec |
| `signalfd` | signalfd4, SigInfo с номером сигнала и отправителем |

## Использование

Зависимость:

```toml
[dependencies]
kurogane = { git = "https://github.com/mel0k1/kurogane" }
```

Точка входа и печать в stdout:

```rust
#![no_std]
#![no_main]

use core::arch::global_asm;
use core::panic::PanicInfo;
use kurogane::env::Args;
use kurogane::io;
use kurogane::process;

global_asm!(
    ".globl _start",
    "_start:",
    "mov [{init_rsp}], rsp",
    "call {rust_main}",
    init_rsp = sym INIT_RSP,
    rust_main = sym rust_main,
);

static INIT_RSP: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    process::exit(101)
}

fn rust_main() -> ! {
    let args = unsafe { Args::from_sp(INIT_RSP.load(core::sync::atomic::Ordering::Relaxed)) };
    if let Some(name) = unsafe { args.arg(1) } {
        let _ = io::write_all(io::STDOUT, name);
    }
    let _ = io::write_all(io::STDOUT, b"\n");
    process::exit(0)
}
```

Чтение файла целиком:

```rust
use kurogane::io::{self, Fd};

let fd = io::open(b"/etc/hostname\0", io::O_RDONLY, 0)?;
let mut buf = [0u8; 256];
let n = io::read_exact(fd, &mut buf)?;
io::close(fd)?;
```

Потоки и синхронизация: общий счётчик под Mutex, четыре потока, join:

```rust
use core::sync::atomic::Ordering;
use kurogane::sync::Mutex;
use kurogane::thread::Thread;

static COUNTER: Mutex<u64> = Mutex::new(0);

extern "C" fn worker(_: usize) -> u32 {
    for _ in 0..1000 {
        *COUNTER.lock() += 1;
    }
    0
}

let mut threads = [
    Thread::spawn(worker, 0)?,
    Thread::spawn(worker, 0)?,
    Thread::spawn(worker, 0)?,
    Thread::spawn(worker, 0)?,
];
for t in threads {
    t.join()?;
}
assert_eq!(*COUNTER.lock(), 4000);
```

Каждый поток получает стек 64 KiB из anon_mmap с guard-страницей и отдельный TLS-блок; адресное пространство, файловые дескрипторы и обработчики сигналов общие. Завершение потока снимает его отображения само, join ждёт результата через futex.

Таймер, сигнал, работа с памятью:

```rust
use kurogane::{mem, time};

let page = mem::anon_mmap(4096, mem::PROT_READ | mem::PROT_WRITE)?;
let _ = time::sleep(&time::Timespec::from_millis(50));
```

## Сборка и тесты

Нужен Linux x86_64 с nightly-тулчейном, версия пиннута в `rust-toolchain.toml`, rustup подхватит её сам.

```sh
cargo build --release --lib
cargo build --release --examples
```

Готовая библиотека: `target/x86_64-unknown-none/release/libkurogane.rlib`. Таргет задан в `.cargo/config.toml`.

Тесты идут на хосте против реального Linux-ядра, отдельное ядро для этого не нужно:

```sh
cargo test --target x86_64-unknown-linux-gnu
```

Чистый слой без системных вызовов проверяется под miri:

```sh
cargo +nightly-2026-10-11 miri test --target x86_64-unknown-linux-gnu --test pure
```

Детерминированный фаззинг парсеров запускается обычным cargo test и повторяем по seeds:

```sh
cargo test --target x86_64-unknown-linux-gnu --test fuzz
```

Проверка обеих архитектур: example selftest собирается без std и main, на x86_64 идёт нативно, на aarch64 под qemu-user, который пробрасывает системные вызовы в реальное ядро:

```sh
cargo build --release --example selftest --target x86_64-unknown-none
./target/x86_64-unknown-none/release/examples/selftest
cargo build --release --example selftest --target aarch64-unknown-none
qemu-aarch64-static ./target/aarch64-unknown-none/release/examples/selftest
```

## CI

При каждом пуше: сборка библиотеки и примеров под `x86_64-unknown-none` и `aarch64-unknown-none`, интеграционные тесты на Ubuntu против реального ядра, miri по pure-тестам, selftest на обеих архитектурах с qemu-прогоном, clippy и fmt.

## Состояние и планы

Текущая версия 0.7.0. Фаза 6 закрыта: pthread (потоки, мьютексы, cond, rwlock, once, barrier, TSD), opendir и readdir, stdio с fprintf и fscanf, getaddrinfo и getnameinfo, localtime с TZif и POSIX-TZ, passwd и group, posix_spawn с file_actions, sysconf. Фаза 5: malloc, TLS с errno-слотом, setjmp и longjmp, atexit и abort, vsnprintf-ядро, qsort и str-семейство — на kurogane собирается C-программа без сторонней libc. Путь до полноценной libc описан в [ROADMAP.md](ROADMAP.md) фазами 5-8: рантайм с аллокатором и TLS, POSIX и pthread, современные вызовы и libm, прослойка совместимости с glibc. Прослойка работает в двух режимах: relink для пересборки приложений Silex и pretend в виде libc.so.6 с версионными символами для запуска собранных против glibc бинарей. До 1.0 API меняется только в сторону добавления.

## Связь с Silex

Библиотека живёт в ядре системы по пути `userland/kurogane` и развивается здесь как отдельный проект. Ядро Silex, шелл dashell, busybox-подобный apis и init aetheris собираются на ней. [Silex OS](https://github.com/mel0k1/silex).

## Лицензия

MIT, текст в [LICENSE](LICENSE).
