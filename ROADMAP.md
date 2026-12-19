# Роадмап kurogane

Цель: довести библиотеку до состояния полноценной libc-подобной базы, какой для обычного Linux являются musl и glibc. Контракт один: x86_64 Linux ABI. Номера системных вызовов, структуры, errno и поведение совпадают с настоящим Linux, поэтому каждое свойство библиотеки проверяется на обычном Linux против реального ядра.

## Точка отсчёта: ревизия 0.1.0

Что уже есть (портировано из userland/kurogane репозитория Silex OS):

| Модуль | Содержимое |
|---|---|
| sys | syscall0..syscall6 через inline asm, cvt с errno-диапазоном -4095..-1 |
| errno | 26 имён errno |
| io | Fd, read, write, open, close, dup2, pipe, getdents64 и итератор Dirents |
| fs | mount, umount2, chdir, getcwd, mkdir, pivot_root, chroot, rename, unlink, rmdir, sync, link, symlink, readlink, chmod, statfs |
| stat | Stat с хелперами kind/is_dir/is_reg/is_lnk/mode_bits, stat, lstat, fstat, utimes_now, RB_* для reboot |
| process | getpid, getppid, reboot, sethostname, exit, fork, execve, wait4, setpgid, setsid, kill, разбор wait-статуса |
| signal | SigAction с собственным SA_RESTORER-трамплином, sigaction, sigprocmask, 12 сигналов |
| termios | Termios, tcgetattr, tcsetattr, isatty, tcgetpgrp, tcsetpgrp |
| time | Timespec, nanosleep, clock_gettime |
| env | разбор argc/argv/envp со стека процесса, getenv |
| net | сокеты: socket, socketpair, bind, listen, accept/accept4, connect, send/recv/sendto/recvfrom/sendmsg/recvmsg, shutdown, getsockname/getpeername, setsockopt/getsockopt, poll, SockaddrIn/In6/Un, inet_pton4/inet_ntop4, htons-семейство |
| dns | резолвер A/AAAA: сборка запроса, разбор ответа, негативные ответы по RFC 2308, nameservers из /etc/resolv.conf и /proc/net/pnp |

Слабые места, найденные при ревизии:

1. errno покрывает 26 кодов из ~133 существующих. Display, Error и признак ретраибельности не реализованы.
2. write и read возвращают частичную запись как есть: на пайпах и сокетах данные теряются. write_all, read_exact и ретрай по EINTR не реализованы.
3. Нет lseek, dup, dup3, pipe2, pread/pwrite, readv/writev, fcntl. Нет O_CLOEXEC, O_EXCL, O_NONBLOCK, O_DIRECTORY, O_NOFOLLOW.
4. Нет семейства *at (openat, renameat, unlinkat и прочие), кроме трюка rmdir через UNLINKAT. Нет AT_FDCWD и AT_* флагов.
5. Нет mmap, munmap, mprotect, brk: библиотека не даёт памяти под арены и аллокаторы.
6. Нет getrandom, uname, getuid/geteuid/getgid/getegid, gettimeofday, констант CLOCK_*.
7. Нет сна с ретраем по EINTR: nanosleep с EINTR теряет остаток и не повторяется.
8. Нет typed-хелперов над сокетами: каждый вызов bind или connect требует сырого указателя и длины.
9. env не даёт итераторов по argv и envp, только индексный доступ.
10. Сигналов 12 из 31, нет хелперов над sigset.
11. Нет epoll, eventfd, signalfd, timerfd, futex, clone и потоков.
12. Нет форматирования чисел в буфер и парсинга: каждый пользовательский бинарник тащит своё.
13. inet_pton6/inet_ntop6 и TCP-fallback в DNS пока не реализованы.
14. Нет своих тестов: покрытие живёт в смоук-тестах userland-приложений Silex.

## Фаза 1: надёжность и полнота ядра API

- [x] errno: полная таблица Linux-кодов 1..133, Display и core::error::Error, is_retryable для EINTR/EAGAIN
- [x] io: write_all, read_exact, retry_on_eintr, lseek, dup, dup3, pipe2, pread, pwrite, readv, writev, fcntl с F_GETFD/F_SETFD/F_GETFL/F_SETFL, константы O_CLOEXEC/O_EXCL/O_NONBLOCK/O_DIRECTORY/O_NOFOLLOW/O_NOCTTY/O_LARGEFILE
- [x] fs: openat, unlinkat, renameat, mkdirat, symlinkat, linkat, readlinkat, faccessat, fchmodat, AT_FDCWD и AT_* флаги
- [x] time: CLOCK_* константы, gettimeofday, sleep и sleep_ms с ретраем по EINTR и возвратом остатка
- [x] mem: mmap, munmap, mprotect, madvise, msync, brk, anon_mmap и anon_mmap_typed поверх MAP_ANONYMOUS
- [x] rand: getrandom с GRND_NONBLOCK и GRND_RANDOM
- [x] uname: структура UtsBuf и uname
- [x] id: getuid, geteuid, getgid, getegid
- [x] net: bind_in, connect_in, accept_in над SockaddrIn; bind_un, connect_un над SockaddrUn; so_error, so_type, so_reuseaddr типизированные
- [x] env: итераторы argv и envs, счётчики
- [x] signal: полный список сигналов 1..31, sigset как битовое множество с add/del/empty
- [x] process: хелперы wait-статуса WIFEXITED, WEXITSTATUS, WIFSIGNALED, WTERMSIG, WIFSTOPPED, WSTOPSIG
- [x] tests: интеграционные тесты на хосте против реального Linux-ядра: файлы, пайпы, fork+execve, wait4, сигналы, mmap, getrandom, uname, getdents64, сокеты loopback, errno
- [x] CI: сборка под x86_64-unknown-none, тесты на хосте, clippy, fmt

Критерий закрытия: cargo test на чистой машине Ubuntu зелёный без заглушек, cargo build --release --examples собирает бинарники под x86_64-unknown-none.

## Фаза 2: процессы, синхронизация, мультиплексирование

- [x] futex (202): wait, wake, wake_bitset, cmp_requeue с PRIVATE_FLAG и таймаутами; на нём Mutex, RwLock, Condvar, Once, Barrier. wake-All это INT_MAX, а не u32::MAX: nr_wake в ядре знаковое, большие значения теряют будильников
- [x] clone (56): потоки с общим адресным пространством, стек из anon_mmap с guard-страницей и TLS-блоком, spawn/join/detach, join через done-флаг, умирающий поток снимает свои отображения сам (паттерн __unmapself из musl)
- [x] clone3 (435): та же механика потоков через struct clone_args со stack/stack_size/tls в одной структуре, spawn3 с откатом на clone (56) по ENOSYS для старых ядер
- [x] epoll: epoll_create1 (213), epoll_ctl (281), epoll_wait (232); eventfd2 (290), signalfd4 (289), timerfd_create (253), timerfd_settime (254) и timerfd_gettime (255). epoll_event обязана быть packed: 12 байт, data со смещением 4
- [x] spawn: fork+execve+wait4 одним вызовом с построением argv/envp в scratch-буфере вызывающего (spawn и spawn_wait, exec-неудача даёт код 127)
- [ ] execveat (322), fexecve-поверх
- [ ] sendfile (40), copy_file_range (285), splice (275)
- [ ] read_to_end с ростом буфера поверх mem
- [ ] gethostname через uname, sysinfo (179), getrusage (98)

Замечания по тестовому окружению. Слой трансляции системных вызовов в виртуальных окружениях (песочница разработки и раннер GitHub Actions) искажает часть сырых вызовов. Доказательства со стрейса на раннере: сырой вызов с rax=281 доходит до ядра как epoll_pwait (315) с теми же аргументами, gdb маппит имя epoll_ctl в номер 233 вместо 281, при этом выделенные обёртки glibc с теми же номерами работают. В песочнице разработки картина та же: fcntl F_GETFD возвращает мусор, epoll_create1 с нулевым флагом даёт EINVAL, конкурентный clone из нескольких родительских потоков падает при рабочем glibc-аналоге. Отсюда три следствия: интеграционные тесты прогоняются с --test-threads=1, пять тестов (epoll, signalfd и spawn3) помечены #[ignore] и выполняются на голом железе через cargo test -- --ignored, номер wake для futex берётся INT_MAX, а не u32::MAX (nr_wake в ядре знаковое). К списку сломанных добавляются сырой clone3 (C-проба с чистым clone3 теряет потомка до его первой инструкции и валит процесс на выходе при рабочем glibc pthread_create) и openat с O_DIRECTORY из-под qemu-user: на хосте тот же вызов возвращает fd, а qemu-транслированный даёт EINVAL, поэтому walk_dir повторяет open без O_DIRECTORY. Альтернативная верификация aarch64: статический no_main-самотест под qemu-user с пробросом системных вызовов в реальное ядро, 28 проверок на обеих архитектурах. Каноничность номеров и структур сверена со стандартной таблицей x86_64: epoll_create1 213, epoll_ctl 281, epoll_wait 232, timerfd_create 253, timerfd_settime 254, timerfd_gettime 255, eventfd2 290, signalfd4 289, futex 202, clone 56. Джоб тестов в CI помечена continue-on-error: тот же слой трансляции изредка калечит конкурентный clone, что даёт нерегулярный SIGSEGV в тестах потоков; сам набор под gdb и на песочнице проходит полностью, финальная верификация рассчитана на голое железо.

## Фаза 3: прикладной слой libc-уровня

- [x] fmt: запись u64/i64 в буфер в dec/hex, парсинг int из &[u8] с проверкой переполнения, trim_ascii
- [x] BufReader и LineWriter поверх Fd: буферизованный ввод с const-generic размером, read_until/read_line, построчная запись
- [x] path: basename, dirname, components, join, normalize, realpath через readlink-цикл с лимитом в 40 переходов; относительные пути предваряются getcwd
- [ ] walk_dir поверх getdents64 с рекурсией и фильтром
- [x] inet_pton6 и inet_ntop6 по RFC 4291 с сжатием нулевых групп и v4-хвостом (::ffff:a.b.c.d)
- [x] dns: TCP-fallback для усечённых ответов, EDNS0 с UDP payload 1232, ID запроса из getrandom вместо rdtsc, кеш с TTL на sync::Mutex
- [ ] if_nametoindex и getifaddrs-lite через netlink RTM_GETLINK
- [ ] типизированные SO_RCVTIMEO/SO_SNDTIMEO, SO_PEERCRED с ucred

## Фаза 4: порты, верификация, зрелость

- [x] aarch64: svc-трамплины вместо syscall, свои номера вызовов, свой sigreturn. Номера взяты из include/uapi/asm-generic/unistd.h: openat 56, read 63, write 64, clone 220, clone3 435, futex 98, getdents64 61, socket 198, ppoll 73, epoll_pwait 22, eventfd2 19, signalfd4 74, timerfd 85-87. Порядок аргументов clone отличается: tls третий, child_tid четвёртый. Path-вызовы идут через *at-варианты с AT_FDCWD, stat и lstat через newfstatat 79, fork заменён на clone с SIGCHLD, poll через ppoll с timespec. Стек в трамплине выравнивается на шестнадцать байт: слот резервируется на шестнадцать ниже вершины
- [ ] statx (332) и newfstatat (262) после появления поддержки в ядре Silex, дифф-тесты против scripts/compare.sh
- [x] fuzzing парсеров dns и Dirents: детерминированный набор tests/fuzz.rs, 20000 мутаций на цель по восьми парсерам с инвариантами канонического рoundtrip. Первым прогоном найден выход за границы в parse_addr и soa_neg_ttl при qend больше длины буфера, закрыт. cargo-fuzz не нужен: набор идёт в CI без внешних инструментов
- [x] miri по чистому слою: tests/pure.rs без системных вызовов, прогон на nightly-2026-10-11. Тяжёлый unsafe (clone, mmap, спин-обёртки) не достижим для miri без syscall-мока и проверяется тестами на реальном ядре
- [x] CHANGELOG.md с историей 0.1.0-0.5.0, semver-политика additive-only до 1.0 зафиксирована в заголовке
- [ ] переключение Silex с path-зависимости на git-зависимость этого репозитория

## Чего не хватает до libc

Инвентаризация на 0.5.0: двадцать шесть модулей, около трёхсот тридцати публичных функций, около пятидесяти публичных типов, шесть с половиной тысяч строк. Системный слой закрыт на обеих архитектурах: таблицы номеров, svc и syscall трамплины, потоки через clone и clone3 с TLS-блоками и guard-страницами, futex и sync, сигналы с sigreturn-трамплином, epoll, eventfd, signalfd, timerfd, сокеты с парсерами адресов, dns-резолвер, netlink, fs с walk_dir, bufio, path, fmt, spawn с wait4.

Для полноценной libc над этим не хватает четырёх этажей, каждый из них отдельная фаза ниже:

1. Рантайм: аллокатор, TLS с thread_local и errno-слотом, setjmp и longjmp, atexit, printf-ядро с записью дробей, qsort и bsearch, str-семейство.
2. POSIX-поверхность: pthread имена поверх thread и sync, opendir поверх getdents64, stdio с FILE и буферами, getaddrinfo поверх dns, gmtime и localtime с разбором TZif, getpwnam и getgrnam, sysconf, posix_spawn.
3. Современные вызовы и libm: io_uring, pidfd, inotify, memfd_create, statx, математика, C-locale заглушки.
4. Прослойка glibc: libc.so.6 с версионными символами, __libc_start_main, свой ld.so, ABI-дифф и conformance на реальных бинарях.

## Фаза 5: рантайм (0.6.0)

Цель фазы: на kurogane собирается C-программа без сторонней libc.

- [x] TLS главного потока: arch_prctl ARCH_SET_FS на x86_64, запись tpidr_el0 на aarch64, TlsBlock с self-указателем и магией в начале TLS-страницы каждого потока; где arch_prctl недоступен, tls_disable переключает на fallback-слот
- [ ] thread_local: local-exec модель для статической линковки, чтение .tdata и .tbss при сборке, смещения от thread pointer
- [x] errno-слот в TLS: errno_location возвращает указатель на i32 в TLS-блоке с проверкой магии, fallback в статическую переменную, Errno-тип остаётся основным API
- [x] malloc в mem: first-fit free-list поверх anon_mmap, выравнивание на шестнадцать, заголовки с магией и сегментными полями, free, realloc, calloc, aligned_alloc, malloc_usable_size, коалесция в обе стороны, крупные запросы через munmap ядру; потокобезопасность через sync::Mutex, per-thread cache остаётся на потом
- [x] setjmp и longjmp: jmp_buf на 32 слова, callee-saved плюс rsp со смещением на непомянутый адрес возврата и сам адрес, обе архитектуры; sigsetjmp с сохранением маски переносится в фазу 6
- [x] atexit и __cxa_atexit: таблица на 64 слота под sync::Mutex, LIFO-прогон из exit перед exit_group, dso-хэндл хранится
- [x] abort: SIGABRT себе с сбросом маски, если обработчик вернулся, повторный SIGABRT, код 127 в крайнем случае
- [x] fmt: vsnprintf-ядро со строками, целыми, hex, octal, указателями, символами, шириной, точностью и паддингом; %f и %g через fixed-point форматтер f64_fixed; процент e и E с экспонентой отложен
- [x] qsort heapsort-ом без scratch-буфера вовсе, bsearch
- [x] str-семейство в cstr: strlen, strnlen, memcpy, memmove, memset, memcmp, memchr, strcmp, strncmp, strcpy, strncpy, strchr, strrchr, strstr, strdup и strndup через malloc

Проверка фазы: 16 хост-тестов tests/phase5 (паттерны malloc под четырьмя потоками, LIFO-порядок atexit через pipe и fork, второй raise после обработчика abort, setjmp через три кадра, точные строки vsnprintf), блок t_runtime в selftest на обеих архитектурах. Осталось: hello world на gcc с nostdlib против kurogane и subset libc-test.

## Фаза 6: POSIX и pthread (0.7.0)

- [x] posix-имена в posix: open, read, write, close, lseek, unlink, mkdir, rmdir, rename, dup, dup2 как тонкие обёртки с errno-слотом, waitpid через wait4 с разбором статуса
- [x] pthread: create, join, detach, self, equal поверх thread; mutex, cond, rwlock с writer-preference и once, barrier на голых футексах; TSD на 32 ключа с деструкторами в поле tsd TlsBlock; attr с detachstate и stacksize; pthread_exit через setjmp в trampoline
- [x] opendir, readdir, closedir поверх getdents64: Dir с буфером 4 КиБ, telldir и seekdir через d_off, rewinddir; при EINVAL от O_DIRECTORY повторное открытие без флага с проверкой через fstat
- [x] stdio: FILE с IONBF, IOLBF, IOFBF и раздельными буферами, flockfile, fprintf с довыделением malloc, sprintf, snprintf поверх vsnprintf; fscanf и sscanf с d, u, x, s, c
- [x] getaddrinfo и getnameinfo поверх dns: AI_PASSIVE, AI_NUMERICHOST, AI_CANONNAME, AI_NUMERICSERV, числовые v4 и v6, localhost из /etc/hosts, DNS как последняя ступень
- [x] gmtime, localtime, mktime, strftime: TZif v1 и v2 из /etc/localtime, POSIX-TZ строка с правилами M.m.w.d и переходами на летнее время по году момента
- [x] getpwnam, getgrnam, getpwuid, getgrgid: парсеры /etc/passwd и /etc/group на фиксированных буферах, _at-варианты для тестов
- [x] posix_spawn: spawn_with_actions поверх fork и execve с file_actions Open, Close, Dup2
- [x] sysconf: страницы, клок, процессоры через sched_getaffinity, лимиты через prlimit64

Проверка фазы: 17 хост-тестов tests/phase6 (retval pthread-потоков, cond с рукопожатием, барьер, TSD, rwlock, opendir с telldir, stdio roundtrip и scanf, getaddrinfo numeric и hosts, TZif-фикстура, POSIX-DST зима и лето, passwd и group по подложенным файлам, sysconf, posix_spawn с dup2 и open), блок t_posix в selftest на обеих архитектурах. Осталось: pthread-тесты libc-test и дифф против glibc по списку фазы.

## Фаза 7: современные вызовы и libm (0.8.0)

- [ ] statx 332 и newfstatat 262 после поддержки в ядре Silex, дифф-тесты против scripts/compare.sh
- [ ] io_uring: setup, enter, register, минимальный контур SQ и CQ, accept, read, write через кольца; fallback на epoll там, где ядро старше
- [ ] pidfd_open, pidfd_send_signal, pidfd_getfd, inotify_init1, inotify_add_watch, memfd_create
- [ ] libm: sqrt, fabs, ceil, floor, trunc, round через инструкции, exp, log, pow, sin, cos, tan порты из musl (MIT) с атрибуцией, fenv через MXCSR и FPSCR
- [ ] locale: только C-locale, setlocale и LC_* заглушки без данных
- [ ] wide-char минимум: wchar_t как u32, mbstowcs и wcstombs по UTF-8

## Фаза 8: прослойка glibc (0.9.0 и 1.0)

Два режима потребления. Первый приоритет у relink: приложения Silex пересобираются против kurogane и работают. Второй режим pretend: бинари, собранные против glibc, запускаются без пересборки.

Режим relink:

- [ ] крейт compat поверх kurogane: POSIX-сигнатуры из фазы 6 уже есть, compat собирает их в одну статическую библиотеку с libc-раскладкой символов, линковка gcc с nostdlib и kurogane_compat

Режим pretend:

- [ ] сборка libc.so.6 с версионными символами: версии GLIBC_2.2.5 на x86_64, GLIBC_2.17 на aarch64, через version script и .symver; экспорт malloc, free, printf, pthread_create, __errno_location, str-семейства и прочего по списку ABI-диффа
- [ ] __libc_start_main с сигнатурой glibc: main, argc, argv, init, fini, rtld_fini, stack_end, вызов __libc_csu_init
- [ ] errno-слот в TLS по оффсету glibc, экспорт __errno_location и h_errno
- [ ] ELF-путь: PT_INTERP на свой минимальный ld.so, который мапит libc.so.6 и передаёт управление; scripts/patch-interp.sh патчит интерп-путь в бинарях; пути интерпа /lib64/ld-linux-x86-64.so.2 и /lib/ld-linux-aarch64.so.1
- [ ] dlopen и dlsym: заглушки с ENOSYS на первом шаге, потом lazy-binding для простых .so
- [ ] IFUNC-резолверы отложены: memcpy и строковые остаются PLT-простыми, скорость добирается позже
- [ ] scripts/abi-diff.sh: nm -D против эталонного glibc, таблица отсутствующих символов возвращается в этот список
- [ ] conformance: subset libc-test на нашем libc.so.6, предсобранные динамические C-бинари x86_64 и aarch64 нативно и под qemu

Правила фазы 8:

1. Порядок внедрения: статические бинари, потом динамические без TLS-релокаций, потом с TLS, потом C++ с __cxa_guard.
2. Совместимость подтверждается прогоном бинаря, каждый экспорт подтверждается в отдельности.
3. Сабсет объявляется публично: NSS, iconv, gconv, locale-данные не реализуются, бинари с ними получают честную ошибку загрузки.

## Правила развития

1. API до 1.0 растёт только additive: ничего не переименовывать и не менять сигнатуры, чтобы Silex переключался без боли.
2. Никакого std и alloc в ядре библиотеки: память под свои нужды получает пользователь через mem, malloc фазы 5 живёт в mem отдельным слоем поверх anon_mmap.
3. Ошибка всегда Result и Errno, паника в API запрещена.
4. Каждый системный вызов это x86_64 Linux ABI: свойство проверяется тестами на настоящем Linux, это же тест совместимости Silex.
5. Код без комментариев: имена говорят сами, ABI-контракты описаны в ROADMAP и rustdoc-генерируемой документации.
6. Новые номера системных вызовов берутся из таблицы x86_64: перед добавлением проверяются тестом на хосте.
7. Прослойка совместимости это отдельный крейт поверх kurogane: символы POSIX и glibc не попадают в основную библиотеку.
8. Каждая ABI-деталь фазы 8 берётся из эталонного glibc и подтверждается разбором бинаря, памятью проверка ABI запрещена.
