// SPDX-License-Identifier: MIT
/*
 * perfbench: ATRANS / kernel microbenchmarks for RP2350 native Linux.
 * Compiles on the board with `tcc -o /tmp/perfbench tests/perfbench.c`
 * (or with atrans-gcc). Prints machine-parseable `BENCH` lines.
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static uint64_t now_us(void)
{
	struct timespec ts;

	clock_gettime(CLOCK_MONOTONIC, &ts);
	return (uint64_t)ts.tv_sec * 1000000ULL + (uint64_t)ts.tv_nsec / 1000ULL;
}

static void bench_syscall(void)
{
	const int n = 10000;
	uint64_t t0 = now_us();
	int i;

	for (i = 0; i < n; i++)
		(void)getpid();
	uint64_t dt = now_us() - t0;
	/* ns per syscall = dt * 1000 / n */
	printf("BENCH syscall_getpid_ns %llu ns\n", (unsigned long long)(dt * 1000ULL / n));
}

static void bench_atrans_pipe(void)
{
	const int n = 200;
	int a[2], b[2], i, st = 0;
	char c = 'x';
	pid_t pid;

	if (pipe(a) || pipe(b)) {
		perror("pipe");
		return;
	}
	pid = fork();
	if (pid < 0) {
		perror("fork");
		return;
	}
	if (pid == 0) {
		close(a[1]);
		close(b[0]);
		for (i = 0; i < n; i++) {
			if (read(a[0], &c, 1) != 1)
				_exit(1);
			if (write(b[1], &c, 1) != 1)
				_exit(2);
		}
		_exit(0);
	}
	close(a[0]);
	close(b[1]);
	/* Warm up one round trip so child is ready */
	if (write(a[1], &c, 1) != 1 || read(b[0], &c, 1) != 1) {
		perror("pipe warmup");
		return;
	}
	uint64_t t0 = now_us();
	for (i = 1; i < n; i++) {
		if (write(a[1], &c, 1) != 1 || read(b[0], &c, 1) != 1)
			break;
	}
	uint64_t dt = now_us() - t0;
	close(a[1]);
	close(b[0]);
	waitpid(pid, &st, 0);
	printf("BENCH atrans_pipe_rtt_us %llu us\n", (unsigned long long)(dt / (n - 1)));
}

static void bench_brk_grow(void)
{
	const int rounds = 8;
	const size_t step = 256 * 1024;
	unsigned long base = (unsigned long)syscall(SYS_brk, 0);
	uint64_t total_us = 0;
	int i;

	if (!base)
		return;
	for (i = 0; i < rounds; i++) {
		uint64_t t0 = now_us();
		unsigned long cur = (unsigned long)syscall(SYS_brk, base + step);
		uint64_t dt = now_us() - t0;
		if (cur < base + step) {
			fprintf(stderr, "brk grow failed: base=%#lx got=%#lx\n", base, cur);
			return;
		}
		total_us += dt;
		(void)syscall(SYS_brk, base);
	}
	uint64_t avg_us = total_us / rounds;
	/* MB/s (10^6 bytes/s): (step * rounds) / total_us */
	double mbps = total_us ? ((double)step * rounds) / (double)total_us : 0.0;
	printf("BENCH brk_grow_256k_us %llu us\n", (unsigned long long)avg_us);
	printf("BENCH brk_grow_mbps %.2f MB/s\n", mbps);
}

static void bench_mmap_anon(void)
{
	const int rounds = 8;
	const size_t len = 256 * 1024;
	uint64_t total_us = 0;
	int i;

	for (i = 0; i < rounds; i++) {
		uint64_t t0 = now_us();
		void *p = mmap(NULL, len, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
		uint64_t dt = now_us() - t0;
		if (p == MAP_FAILED) {
			perror("mmap anon");
			return;
		}
		total_us += dt;
		munmap(p, len);
	}
	uint64_t avg_us = total_us / rounds;
	double mbps = total_us ? ((double)len * rounds) / (double)total_us : 0.0;
	printf("BENCH mmap_anon_256k_us %llu us\n", (unsigned long long)avg_us);
	printf("BENCH mmap_anon_mbps %.2f MB/s\n", mbps);
}

static void bench_mmap_file(void)
{
	const char *path = "/xip/usr/bin/micropython.bin";
	const int rounds = 4;
	const size_t len = 256 * 1024;
	int fd = open(path, O_RDONLY);
	uint64_t total_us = 0;
	int i;

	if (fd < 0) {
		path = "/bin/busybox";
		fd = open(path, O_RDONLY);
		if (fd < 0)
			return;
	}
	for (i = 0; i < rounds; i++) {
		uint64_t t0 = now_us();
		void *p = mmap(NULL, len, PROT_READ, MAP_PRIVATE, fd, 0);
		uint64_t dt = now_us() - t0;
		if (p == MAP_FAILED) {
			perror("mmap file");
			close(fd);
			return;
		}
		total_us += dt;
		munmap(p, len);
	}
	close(fd);
	printf("BENCH mmap_file_256k_us %llu us\n", (unsigned long long)(total_us / rounds));
}

static void bench_fork_small(void)
{
	const int rounds = 20;
	uint64_t t0 = now_us();
	int i, st = 0;

	for (i = 0; i < rounds; i++) {
		pid_t pid = fork();
		if (pid < 0) {
			perror("fork small");
			return;
		}
		if (pid == 0)
			_exit(0);
		waitpid(pid, &st, 0);
	}
	uint64_t dt = now_us() - t0;
	printf("BENCH fork_small_us %llu us\n", (unsigned long long)(dt / rounds));
}

static void bench_fork_512k(void)
{
	const int rounds = 5;
	const size_t len = 512 * 1024;
	char *buf = mmap(NULL, len, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	uint64_t t0, dt;
	int i, st = 0;

	if (buf == MAP_FAILED) {
		perror("mmap fork_512k");
		return;
	}
	/* Touch every page so it is live in the parent */
	for (size_t off = 0; off < len; off += 4096)
		buf[off] = (char)(off >> 12);

	t0 = now_us();
	for (i = 0; i < rounds; i++) {
		pid_t pid = fork();
		if (pid < 0) {
			perror("fork 512k");
			munmap(buf, len);
			return;
		}
		if (pid == 0)
			_exit(buf[len - 4096] == (char)((len - 4096) >> 12) ? 0 : 1);
		waitpid(pid, &st, 0);
	}
	dt = now_us() - t0;
	munmap(buf, len);
	printf("BENCH fork_512k_us %llu us\n", (unsigned long long)(dt / rounds));
}

static void bench_vfork_exec(const char *name, const char *prog, char *const argv[], int rounds)
{
	uint64_t t0 = now_us();
	int i, st = 0;

	if (access(prog, X_OK) != 0)
		return;
	for (i = 0; i < rounds; i++) {
		pid_t pid = vfork();
		if (pid < 0) {
			perror("vfork");
			return;
		}
		if (pid == 0) {
			execv(prog, argv);
			_exit(127);
		}
		waitpid(pid, &st, 0);
	}
	uint64_t dt = now_us() - t0;
	printf("BENCH %s %llu us\n", name, (unsigned long long)(dt / rounds));
}

int main(void)
{
	char *argv_true[] = { "/bin/true", NULL };
	char *argv_lua[] = { "/usr/bin/lua", "-e", "", NULL };

	bench_syscall();
	bench_atrans_pipe();
	bench_brk_grow();
	bench_mmap_anon();
	bench_mmap_file();
	bench_fork_small();
	bench_fork_512k();
	bench_vfork_exec("vfork_exec_true_us", "/bin/true", argv_true, 20);
	bench_vfork_exec("vfork_exec_lua_us", "/usr/bin/lua", argv_lua, 5);
	return 0;
}
