// SPDX-License-Identifier: MIT
// A small multicall image. Only the stdio and clock operations the two
// sample programs use are supplied here. No musl startup or TLS required.
#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <stdint.h>
#include <stdarg.h>
#include <sys/syscall.h>
#include <linux/sched.h>
#include <signal.h>

struct state {
    unsigned used;
    unsigned cookie;
    unsigned *pointer;
    char buf[256];
};
_Static_assert(sizeof(struct state) <= 4096, "r9 page overflow");
register struct state *state asm("r9");

static long call(long nr, long a, long b, long c, long d)
{
    register long r7 asm("r7") = nr;
    register long r0 asm("r0") = a;
    register long r1 asm("r1") = b;
    register long r2 asm("r2") = c;
    register long r3 asm("r3") = d;
    asm volatile("svc 0" : "+r"(r0) : "r"(r7), "r"(r1), "r"(r2), "r"(r3) : "memory");
    return r0;
}

static void __attribute__((noreturn)) quit(int status)
{
    call(SYS_exit_group, status, 0, 0, 0);
    __builtin_unreachable();
}

static void drain(int fd)
{
    unsigned sent = 0;
    while (sent < state->used) {
        long n = call(SYS_write, fd, (long)state->buf + sent, state->used - sent, 0);
        if (n == -4) continue;
        if (n <= 0) quit(2);
        sent += n;
    }
    state->used = 0;
}

static void emit(char c)
{
    if (state->used == sizeof(state->buf)) drain(1);
    state->buf[state->used++] = c;
}

static void str(const char *p)
{
    while (*p) emit(*p++);
}

static void number(unsigned long long x, unsigned digits)
{
    char b[24];
    unsigned i = 0;
    do {
        b[i++] = '0' + x % 10;
        x /= 10;
    } while (x || i < digits);
    while (i) emit(b[--i]);
}

static void format(const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    while (*fmt) {
        if (*fmt != '%') {
            emit(*fmt++);
            continue;
        }
        fmt++;
        if (*fmt == 's') {
            str(va_arg(ap, char *));
            fmt++;
        } else if (*fmt == 'l') {
            number(va_arg(ap, unsigned long long), 1);
            fmt += 3;
        } else if (*fmt == '.') {
            unsigned precision = fmt[1] - '0', scale = 1;
            for (unsigned i = 0; i < precision; i++) scale *= 10;
            unsigned long long v = va_arg(ap, double) * scale + 0.5;
            number(v / scale, 1);
            if (precision) {
                emit('.');
                number(v % scale, precision);
            }
            fmt += 3;
        } else {
            quit(2);
        }
    }
    va_end(ap);
}

static int clock_read(struct timespec *ts)
{
    int64_t pair[2];
    if (call(SYS_clock_gettime64, CLOCK_MONOTONIC, (long)pair, 0, 0)) return -1;
    ts->tv_sec = pair[0];
    ts->tv_nsec = pair[1];
    return 0;
}

static int decimal(const char *s)
{
    unsigned n = 0;
    while (*s >= '0' && *s <= '9' && n <= 1000)
        n = 10 * n + *s++ - '0';
    return n;
}

#define putchar(c) emit(c)
#define puts(s) do { str(s); emit('\n'); } while (0)
#define printf format
#define fprintf(stream, ...) do { format(__VA_ARGS__); drain(2); } while (0)
#define fflush(stream) drain(1)
#define atoi decimal
#define clock_gettime(clock, ts) clock_read(ts)
#define perror(s) do { str(s " failed\n"); drain(2); } while (0)
#define exit quit
#define main mandel
#include "../../extras/samples/mandel.c"
#undef main
#define main bogomips
#include "../../extras/samples/bogomips.c"
#undef main

static int equal(const char *a, const char *b)
{
    while (*a && *a == *b) { a++; b++; }
    return *a == *b;
}

static void io(int nr, int fd, unsigned *value)
{
    if (call(nr, fd, (long)value, sizeof(*value), 0) != sizeof(*value))
        quit(3);
}

#define ROUNDS 500
static int peer(int in, int out)
{
    unsigned v = (unsigned)state;
    state->cookie = 345;
    state->pointer = &state->cookie;
    io(SYS_write, out, &v);
    for (unsigned i = 0; i < ROUNDS; i++) {
        io(SYS_read, in, &v);
        if (state->pointer != &state->cookie || *(volatile unsigned *)state->pointer != 345)
            quit(7);
        v++;
        io(SYS_write, out, &v);
    }
    return 0;
}

static void close_fd(int fd)
{
    call(SYS_close, fd, 0, 0, 0);
}

// Leave the exec slot free, with a copy at the same VA elsewhere. The
// original benchmark process reaps both children. No shared address space.
static void relay(void)
{
    long pid = call(SYS_clone, CLONE_PARENT | SIGCHLD, 0, 0, 0);
    if (pid) quit(pid < 0 ? 8 : 0);
}

static char *fd_arg(char buf[12], unsigned fd)
{
    char *p = buf + 11;
    *p = 0;
    do {
        *--p = '0' + fd % 10;
        fd /= 10;
    } while (fd);
    return p;
}

static int bench(int reexec)
{
    int a[2], b[2], status;
    unsigned v, child_base;
    if (call(SYS_pipe, (long)a, 0, 0, 0) || call(SYS_pipe, (long)b, 0, 0, 0))
        return 1;
    state->cookie = 123;
    state->pointer = &state->cookie;
    long pid = call(SYS_fork, 0, 0, 0, 0);
    if (pid < 0) return 1;
    if (!pid) {
        close_fd(a[1]);
        close_fd(b[0]);
        if (*state->pointer != 123) quit(4);
        *state->pointer = 321;
        if (reexec) {
            const char *name = "/usr/bin/hybrid-test";
            char in[12], out[12];
            const char *args[] = {name, reexec == 2 ? "relay" : "peer",
                                  fd_arg(in, a[0]), fd_arg(out, b[1]), NULL};
            call(SYS_execve, (long)name, (long)args, 0, 0);
            quit(6);
        }
        quit(peer(a[0], b[1]));
    }
    close_fd(a[0]);
    close_fd(b[1]);
    if (reexec == 2) {
        if (call(SYS_wait4, pid, (long)&status, 0, 0) != pid || status) return 1;
        pid = -1;
    }
    io(SYS_read, b[0], &child_base);
    double start = now();
    for (unsigned i = 0; i < ROUNDS; i++) {
        v = i;
        io(SYS_write, a[1], &v);
        io(SYS_read, b[0], &v);
        if (v != i + 1 || *(volatile unsigned *)state->pointer != 123) return 1;
    }
    double us = (now() - start) * 1e6 / ROUNDS;
    close_fd(a[1]);
    close_fd(b[0]);
    if (call(SYS_wait4, pid, (long)&status, 0, 0) <= 0 || status) return 1;
    if (!reexec && child_base != (unsigned)state) return 1;
    str(reexec == 2 ? "relay" : reexec ? "exec" : "fork");
    str(" r9="); number((unsigned)state, 1);
    str(" peer="); number(child_base, 1);
    format(" roundtrip=%.2f us\n", us);
    drain(1);
    return 0;
}

__attribute__((used,noreturn)) void run(unsigned *sp)
{
    int argc = *sp;
    char **argv = (char **)(sp + 1);
    const char *name = argv[0];
    for (const char *p = name; *p; p++) if (*p == '/') name = p + 1;
    int status;
    if (equal(name, "hybrid-mandel"))
        status = mandel(argc, argv);
    else if (equal(name, "hybrid-bogomips"))
        status = bogomips();
    else if (argc == 4 && (equal(argv[1], "peer") || equal(argv[1], "relay"))) {
        if (equal(argv[1], "relay")) relay();
        status = peer(decimal(argv[2]), decimal(argv[3]));
    } else {
        status = bench(0) || bench(1) || bench(2);
        str(status ? "hybrid FAIL\n" : "hybrid PASS\n");
    }
    drain(1);
    quit(status);
}

__attribute__((naked,noreturn,section(".entry"))) void _start(void)
{
    asm volatile("mov r0, sp\n b run");
}

// libgcc's divide-by-zero path.
int raise(int sig)
{
    quit(128 + sig);
}
