#define _GNU_SOURCE
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <signal.h>
#include <time.h>
#include <unistd.h>
#include <errno.h>
#include <sys/syscall.h>
#include <sys/epoll.h>
#include <sys/timerfd.h>
#include <sys/signalfd.h>

struct ep_event {
    uint32_t events;
    uint64_t data;
} __attribute__((packed));

struct k_itimerspec {
    long sec;
    long nsec;
};

int main() {
    long ep = syscall(213, 0x80000L);
    fprintf(stderr, "epoll_create1: %ld errno=%d\n", ep, errno);
    long ev = syscall(290, 0, 0);
    fprintf(stderr, "eventfd2: %ld errno=%d\n", ev, errno);

    struct ep_event e = { .events = 1, .data = 0xCAFEBABE };
    errno = 0;
    long r = syscall(281, (int)ep, 1, (int)ev, &e);
    fprintf(stderr, "epoll_ctl ADD raw: %ld errno=%d\n", r, errno);

    errno = 0;
    r = epoll_ctl((int)ep, EPOLL_CTL_ADD, (int)ev, (struct epoll_event *)&e);
    fprintf(stderr, "epoll_ctl ADD glibc: %d errno=%d\n", (int)r, errno);

    long tf = syscall(253, 1, 0);
    fprintf(stderr, "timerfd_create: %ld errno=%d\n", tf, errno);
    struct k_itimerspec its = { .sec = 0, .nsec = 25000000 };
    errno = 0;
    r = syscall(254, (long)tf, 0L, &its, NULL);
    fprintf(stderr, "timerfd_settime raw: %ld errno=%d\n", r, errno);
    errno = 0;
    struct itimerspec gits;
    gits.it_interval.tv_sec = 0;
    gits.it_interval.tv_nsec = 0;
    gits.it_value.tv_sec = 0;
    gits.it_value.tv_nsec = 25000000;
    r = timerfd_settime((int)tf, 0, &gits, NULL);
    fprintf(stderr, "timerfd_settime glibc: %d errno=%d\n", (int)r, errno);

    struct k_itimerspec zero = { .sec = 0, .nsec = 0 };
    errno = 0;
    r = syscall(254, (long)tf, 0, &zero, NULL);
    fprintf(stderr, "timerfd_settime disarm: %ld errno=%d\n", r, errno);
    struct k_itimerspec got;
    errno = 0;
    r = syscall(255, (long)tf, &got);
    fprintf(stderr, "timerfd_gettime: %ld errno=%d\n", r, errno);

    sigset_t mask;
    sigemptyset(&mask);
    sigaddset(&mask, SIGUSR2);
    errno = 0;
    long sd = syscall(289, -1, &mask, 8, 0);
    fprintf(stderr, "signalfd4 raw: %ld errno=%d\n", sd, errno);
    errno = 0;
    sd = signalfd(-1, &mask, 0);
    fprintf(stderr, "signalfd glibc: %d errno=%d\n", (int)sd, errno);
    return 0;
}
