# CHANGELOG

Политика версий: до 1.0 только additive-only, ни одного переименования и смены сигнатур. Семантика ошибок и ABI-контракты системных вызовов не меняются в пределах 0.x.

## 0.7.0

Фаза 6: POSIX и pthread. На kurogane собирается программа с pthread, stdio, каталогами, getaddrinfo, localtime и passwd без сторонней libc.

- pthread: create, join, detach, self, equal поверх thread; retval через PCtx в куче и реестр слотов на 64 записи, pthread_exit через setjmp и longjmp обратно в trampoline. mutex, cond и rwlock с writer-preference на голых футексах, once и barrier поверх той же пары. TSD на 32 ключа с деструкторами в новом поле tsd TlsBlock, деструкторы гоняются при выходе потока. attr-структуры с detachstate и stacksize. Хост-тесты ловили порчу стека воркера: entry-ассемблер x86_64 делал два push и ломал 16-байтное выравнивание для movaps в трамплине, исправлено третьим push.
- dirent: opendir, readdir, closedir, telldir и seekdir через d_off, rewinddir поверх getdents64 с собственным буфером 4 КиБ и парсингом linux_dirent64 на месте. opendir при EINVAL от O_DIRECTORY повторяет открытие без флага и проверяет каталог через fstat: qemu-user на этой связке ядро+эмулятор возвращает EINVAL на O_DIRECTORY даже для каталогов.
- stdio: FILE с раздельными буферами чтения 1 КиБ и записи 4 КиБ, режимами IONBF, IOLBF и IOFBF, ungetc, fseek и ftell с учётом не вытолкнутых байтов, feof и ferror. fopen с разбором r, w, a и плюсовых режимов, fdopen, fclose, fflush. flockfile, funlockfile и ftrylockfile на футексе. fprintf поверх vsnprintf с довыделением через malloc для длинных строк, sprintf и snprintf. fscanf со сканером d, u, x, s, c и однобайтовым pushback, sscanf без лишних вызовов.
- netdb: getaddrinfo с флагами AI_PASSIVE, AI_NUMERICHOST, AI_CANONNAME, AI_NUMERICSERV, разбором числовых адресов v4 и v6, /etc/hosts для localhost, DNS через resolve4 как последняя ступень; getnameinfo с числовым реверсом и реверсом порта по таблице.
- tzif: парсер TZif v1 и v2 с переходами, ttinfo и аббревиатурами в правильном порядке секций; gmtime по гражданскому алгоритму дней, localtime с кешем зоны, POSIX-TZ строка со именами в угловых скобках, смещениями и правилами M.m.w.d с переходом на летнее время, вычисляемым по году запрошенного момента; mktime доверяет tm_gmtoff, strftime на 16 спецификаторах.
- pwd: getpwnam, getpwuid, getgrnam, getgrgid с парсерами /etc/passwd и /etc/group на фиксированных буферах и _at-вариантами для тестов.
- posix: тонкие обёртки open, read, write, close, lseek, unlink, mkdir, rmdir, rename, dup, dup2 с errno-слотом, waitpid, getpid и компания; sysconf для страниц, клока, процессоров через sched_getaffinity и лимитов через prlimit64.
- process: spawn_with_actions поверх clone и execve с file_actions Open, Close, Dup2, применяемыми в потомке до execve.
- examples/selftest: блок t_posix из десяти проверок (pthread с retval, mutex, opendir /etc, stdio roundtrip, getaddrinfo numeric, localtime, posix-open, sysconf), pass на обеих архитектурах.
- tests/phase6: 17 тестов от retval pthread-потоков и барьера до LIFO-порядка atexit, точных строк vsnprintf, POSIX-переходов на летнее время для зимы и лета, парсинга TZif-фикстуры и file_actions posix_spawn через /bin/sh.

## 0.6.0

Начало фазы 5: рантайм под POSIX-ABI. На kurogane собирается C-программа без сторонней libc.

- mem: malloc, free, realloc, calloc, aligned_alloc, malloc_usable_size. First-fit free-list поверх anon_mmap, заголовок блока с магией и сегментными полями, коалесция с соседями по обоим направлениям, сплит с выниманием найденного блока из списка, крупные запросы от 64 КиБ уходят в выделенный сегмент с возвратом ядру через munmap, aligned_alloc выдаёт выровненный слот из выделенного сегмента с обратным указателем на сегмент. Потокобезопасность через sync::Mutex. Хост-тесты ловили двойное добавление сплита в freelist, выравнивание заголовка и гонку завершения потока с join.
- thread: TLS-блок главного потока через arch_prctl ARCH_SET_FS на x86_64 и запись tpidr_el0 на aarch64, TlsBlock с self-указателем и магией в начале TLS-страницы каждого потока. В entry-ассемблере обоих архитектур owns_stack, map_base и map_len читаются в callee-saved регистры до запуска функции: после публикации done поток не трогает страницу ctx, которую join уже munmap-ит. Гонка жила с фазы 2 и проявлялась сегфолтом воркера раз в несколько прогонов malloc_threads.
- errno: слот errno в TLS-блоке по thread pointer с проверкой магии и fallback в статическую переменную для процессов без TLS, errno_location, get_errno, set_errno, tls_disable для свободностоящих бинарей без arch_prctl. Хост-тест проверяет изоляцию слотов двух потоков и главный поток через fork с arch_prctl, где песочница это позволяет.
- process: atexit и __cxa_atexit с таблицей на 64 слота под sync::Mutex, LIFO-прогон из exit перед exit_group, abort с разблокировкой SIGABRT, повторным raise после вернувшегося обработчика и кодом 127 в крайнем случае.
- jmp: setjmp и longjmp на naked_asm для x86_64 и aarch64, jmp_buf на 32 слова, сохранение callee-saved, rsp со смещением адреса возврата и самого адреса. Смещение компенсирует непомянутый адрес возврата: без него rsp после longjmp уходит на восемь байт ниже нормы и эпилог вызывающего прыгает по мусору. Маска сигналов по sigsetjmp отложена в фазу 6.
- fmt: vsnprintf-ядро поверх FmtArg, флаги минус, ноль и плюс, ширина через цифры и звёздочку, точность, d, i, u, x, X, o, p, s, c, f, g, нуль-терминация и возврат полной длины как в C. Дроби через fixed-point форматтер f64_fixed с ручным разбором целой части за границей u64, nan, inf, знак до нулевого паддинга. Процент e и E отложены.
- cstr: memcpy, memmove, memset, memcmp, memchr, strlen, strnlen, strcmp, strncmp, strcpy, strncpy, strchr, strrchr, strstr, strdup и strndup через malloc, qsort heapsort-ом без scratch-буфера и bsearch. Хост-тест гоняет перекрывающийся memmove, порядок qsort на возрастании, убывании и строках, поиск bsearch по попаданию и мимо.
- examples/selftest: блок t_runtime из двенадцати проверок рантайма поверх прежних двадцати восьми, selftest pass на обеих архитектурах.
- tests/phase5: 16 тестов от паттернов malloc под четырьмя потоками до LIFO-порядка atexit через pipe и fork, второго raise после обработчика abort, setjmp через три кадра и точных строк vsnprintf.

## 0.5.0

- fs: walk_dir поверх getdents64, свой dirent-буфер на каждый уровень рекурсии, лимит глубины, callback-фильтр без аллокаций.
- net: типизированные SO_RCVTIMEO и SO_SNDTIMEO со структурой Timeval, SO_PEERCRED с Ucred, сравнение pid по getpid.
- netlink: if_nametoindex, if_indextoname и list_links через RTM_GETLINK-дамп на SockaddrNl.
- aarch64: порт всей библиотеки. Свои номера вызовов из таблицы asm-generic (openat 56, close 57, read 63, write 64, clone 220, futex 98, getdents64 61, socket 198 и далее), svc-трамплины вместо syscall, порядок аргументов clone с tls третьим и child_tid четвёртым, выравнивание стека под 16 байт, rt_sigreturn 139. Path-вызовы идут через openat, unlinkat, mkdirat, renameat, linkat, symlinkat, readlinkat, fchmodat, stat и lstat через newfstatat 79. fork заменён на clone с SIGCHLD. epoll_wait через epoll_pwait 22 с пустой маской, poll через ppoll 73 с timespec. Каждая операционная проверка выполняется на обеих архитектурах.
- examples/selftest: no_main-программа без std, 28 проверок от чистой логики до потоков через clone и clone3, spawn, sockopts, netlink и uname. На x86_64 идёт нативно, на aarch64 под qemu-user с пробросом системных вызовов в реальное ядро.
- fuzz: детерминированный набор мутаций по парсерам inet6/inet4, dns, dirent64, netlink, fmt и path. По 20000 итераций на цель, seeds фиксированы, набор воспроизводим в CI без внешних инструментов. Первым же прогоном нашёл и закрыл выход за границы в dns: parse_addr и soa_neg_ttl принимали qend больше длины буфера.
- miri: тесты tests/pure.rs покрывают чистый слой без системных вызовов, прогон под miri на nightly-2026-10-11.
- netlink: публичный парсер list_links_from_bytes поверх RTM_GETLINK-дампа, используется fuzz-тестами.
- dns: parse_addr и soa_neg_ttl больше не читают за пределами буфера при некорректном qend.
- CI: джобы miri и selftest с qemu-прогоном aarch64, сборка под оба none-таргета.

## 0.4.0

- fmt: запись u64/i64 в буфер в dec/hex, парсинг int из срезов с проверкой переполнения, trim_ascii.
- bufio: BufReader и LineWriter поверх Fd с const-generic размером буфера, read_until, read_line, discard_line.
- path: basename, dirname, components, join, normalize, realpath через readlink-цикл с лимитом 40 переходов, относительные пути предваряются getcwd.
- net: inet_pton6 и inet_ntop6 по RFC 4291 со сжатием нулевых групп, embedded IPv4 и формой ::ffff:a.b.c.d.
- dns: TCP-fallback по TC-биту с двумя таймаутами poll, EDNS0 с UDP payload 1232, ID запроса из getrandom вместо rdtsc, кеш ответов с TTL на sync::Mutex.
- thread: clone3 435 через struct clone_args, spawn3 с откатом на clone 56 по ENOSYS.
- process: spawn и spawn_wait, сборка argv/envp в scratch-буфере вызывающего, exec-неудача даёт код 127.

## 0.3.0

- futex: wait, wake, wake_all через FUTEX_PRIVATE_FLAG, nr_wake ограничен INT_MAX под знаком ядра.
- thread: spawn, spawn_with_stack, join, detach, guard-страница, TLS-блок, снятие отображений умирающим потоком.
- sync: Mutex и Condvar на futex без аллокаций.
- signal: rt_sigaction, rt_sigprocmask, SigSet, sigreturn-трамплин.
- eventfd, signalfd, timerfd, epoll с typed-обёртками.
- CI: джобы build, test и lint, continue-on-error на тестовом раннере.

## 0.2.0

- net: сокеты AF_UNIX/AF_INET, poll, inet_pton4/inet_ntop4, typed-хелперы bind_in и connect_in.
- dns: резолвер A/AAAA, разбор ответа, негативные ответы по RFC 2308, /etc/resolv.conf и /proc/net/pnp.
- mem: anon_mmap, mprotect, guard-страницы, блоки TLS.
- process: fork, execve, wait4 с разбором статуса, getpid и семейство.
- rand: getrandom. time: clock_gettime, nanosleep. uname.

## 0.1.0

- sys: таблица номеров x86_64, обёртки syscall0-6, errno-мост.
- io: open, read, write, dup, pipe2, fcntl, lseek, retry_eintr.
- fs: *at-семейство, stat и разбор режима, getdents64.
- errno: тип Errno с константами. env: argv и environ из стека.
