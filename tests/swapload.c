// SPDX-License-Identifier: MIT
/*
 * swapload: a swap soak for ATRANS processes (rp2350-atrans-swap.c).
 * Freestanding like swaptest, v3 layout, 128 KiB stack region.
 *
 *   swapload [PROCS [SECONDS [KIB [z]]]]   (default 12 processes, 120 s, 512 KiB)
 *
 * Forks PROCS workers that together hold far more than fits in RAM, so swap
 * is busy the whole time. Each worker holds a heap of KIB/2..KIB KiB and a
 * few mmapped runs, all filled with patterns, and loops until the time is up:
 *
 *   - sleeps (mostly 50-500 ms, sometimes 2-8 s), either plainly or at the
 *     bottom of a deep recursion whose frames hold patterns (stack up to
 *     ~96 KiB), or blocked in read() on a pipe the parent writes to;
 *   - on waking, measures how late it is (the swap-in), checks every word
 *     it owns, and then does one of: rewrite a region, grow or shrink its
 *     heap, mmap or munmap a run, fork a child (which checks the copy,
 *     rewrites it, sleeps, checks again and exits), or fork+exec a "hold"
 *     child (this binary again: allocate, fill, sleep, check).
 *
 * ENOMEM from brk, mmap, fork or exec is counted, not a failure. A wrong
 * word, a child that exits with an error, or any process killed by a
 * signal (the swap-in "no room" kill included) is a failure. The parent
 * also reads every worker's /proc/<pid>/cmdline now and then (from swap if
 * it is out), and prints /proc/atrans-swap's counters as it goes.
 *
 * "z": compressible patterns (each word repeated 8 times, a fifth of the
 * pages zero), for the compressed swap tier; otherwise LZ4 can't shrink
 * them and every process goes to the swap device.
 *
 *   swapload hold KIB MS SEED [z]      (the exec'd child)
 */
typedef unsigned long ul;
typedef unsigned long long ull;

#define SYS_exit		1
#define SYS_fork		2
#define SYS_read		3
#define SYS_write		4
#define SYS_open		5
#define SYS_close		6
#define SYS_execve		11
#define SYS_getpid		20
#define SYS_kill		37
#define SYS_pipe		42
#define SYS_brk			45
#define SYS_munmap		91
#define SYS_wait4		114
#define SYS_mmap2		192
#define SYS_exit_group		248
#define SYS_clock_gettime64	403
#define SYS_clock_nanosleep64	407

#define WNOHANG		1
#define ENOMEM		12
#define EINTR		4

static long sc(long n, long a, long b, long c, long d)
{
	register long r7 __asm__("r7") = n;
	register long r0 __asm__("r0") = a;
	register long r1 __asm__("r1") = b;
	register long r2 __asm__("r2") = c;
	register long r3 __asm__("r3") = d;

	__asm__ volatile("svc 0" : "+r"(r0) : "r"(r7), "r"(r1), "r"(r2), "r"(r3) : "memory");
	return r0;
}

static long sc6(long n, long a, long b, long c, long d, long e, long f)
{
	register long r7 __asm__("r7") = n;
	register long r0 __asm__("r0") = a;
	register long r1 __asm__("r1") = b;
	register long r2 __asm__("r2") = c;
	register long r3 __asm__("r3") = d;
	register long r4 __asm__("r4") = e;
	register long r5 __asm__("r5") = f;

	__asm__ volatile("svc 0" : "+r"(r0) : "r"(r7), "r"(r1), "r"(r2), "r"(r3), "r"(r4), "r"(r5)
			 : "memory");
	return r0;
}

void *memset(void *d, int c, ul n)
{
	unsigned char *p = d;

	while (n--)
		*p++ = c;
	return d;
}

void *memcpy(void *d, const void *s, ul n)
{
	unsigned char *p = d;
	const unsigned char *q = s;

	while (n--)
		*p++ = *q++;
	return d;
}

static int streq(const char *a, const char *b)
{
	while (*a && *a == *b)
		a++, b++;
	return *a == *b;
}

/* output goes through a line buffer, one write() per line, so the lines of
 * concurrent processes don't interleave mid-line */
static char obuf[256];
static ul olen;

static void flush(void)
{
	if (olen)
		sc(SYS_write, 1, (long)obuf, olen, 0);
	olen = 0;
}

static void out(const char *s)
{
	while (*s) {
		if (olen == sizeof(obuf))
			flush();
		obuf[olen++] = *s;
		if (*s++ == '\n')
			flush();
	}
}

static char *utoa(char *end, ul v, int base)
{
	*--end = 0;
	do {
		*--end = "0123456789abcdef"[v % base];
		v /= base;
	} while (v);
	return end;
}

static void outn(ul v)
{
	char b[12];

	out(utoa(b + sizeof(b), v, 10));
}

static void outx(ul v)
{
	char b[12];

	out("0x");
	out(utoa(b + sizeof(b), v, 16));
}

static ul num(const char *p)
{
	ul v = 0;

	while (*p >= '0' && *p <= '9')
		v = v * 10 + *p++ - '0';
	return v;
}

static void __attribute__((noreturn)) die(int code)
{
	flush();
	sc(SYS_exit_group, code, 0, 0, 0);
	for (;;)
		;
}

static ul now_ms(void)
{
	long long ts[2] = { 0, 0 };

	sc(SYS_clock_gettime64, 1, (long)ts, 0, 0);
	return (ul)ts[0] * 1000 + (ul)ts[1] / 1000000;
}

static void sleep_ms(ul ms)
{
	long long ts[2] = { ms / 1000, (ms % 1000) * 1000000 };

	while (sc(SYS_clock_nanosleep64, 1, 0, (long)ts, (long)ts) == -EINTR)
		;
}

static ul rs;				/* xorshift state */

static ul rnd(void)
{
	rs ^= rs << 13;
	rs ^= rs >> 17;
	rs ^= rs << 5;
	return rs;
}

static ul rr(ul lo, ul hi)		/* lo..hi inclusive */
{
	return lo + rnd() % (hi - lo + 1);
}

static int zmode;			/* compressible patterns */

static inline ul pat(ul seed, ul i)
{
	ul x;

	if (zmode) {
		if ((seed ^ (i >> 10)) % 5 == 0)
			return 0;		/* a zero page (or so: regions aren't page aligned) */
		i >>= 3;
	}
	x = seed ^ (i * 2654435761UL);

	x ^= x >> 13;
	return x * 0x9e3779b1UL;
}

/* ---- regions ---- */

struct region {
	ul *p, words, seed;
};

static void fill_from(struct region *r, ul from)
{
	ul i;

	for (i = from; i < r->words; i++)
		r->p[i] = pat(r->seed, i);
}

static const char *who = "?";
static long mypid;

static ul check(const char *what, struct region *r)
{
	ul i, bad = 0;

	for (i = 0; i < r->words; i++)
		if (r->p[i] != pat(r->seed, i)) {
			if (!bad) {
				out("swapload: ");
				out(who);
				out(" ");
				outn(mypid);
				out(": ");
				out(what);
				out(" word ");
				outn(i);
				out(" of ");
				outn(r->words);
				out(" at ");
				outx((ul)&r->p[i]);
				out(" is ");
				outx(r->p[i]);
				out(", not ");
				outx(pat(r->seed, i));
				out("\n");
			}
			bad++;
		}
	if (bad) {
		out("swapload: ");
		out(who);
		out(" ");
		outn(mypid);
		out(": ");
		out(what);
		out(": ");
		outn(bad);
		out(" bad words\n");
	}
	return bad;
}

#define MAXMAP	6

static struct region heap, maps[MAXMAP];
static ul heap_base, heap_max_words;

static ul check_all(void)
{
	ul bad = check("heap", &heap);
	int i;

	for (i = 0; i < MAXMAP; i++)
		if (maps[i].p)
			bad += check("mmap", &maps[i]);
	return bad;
}

/* deep sleep: frames of 64 words, each filled and checked on the way back */
static ul __attribute__((noinline)) deep(int depth, ul seed, ul ms)
{
	volatile ul f[64];
	ul i, bad = 0;

	for (i = 0; i < 64; i++)
		f[i] = pat(seed + depth, i);
	if (depth)
		bad = deep(depth - 1, seed, ms);
	else
		sleep_ms(ms);
	for (i = 0; i < 64; i++)
		if (f[i] != pat(seed + depth, i)) {
			if (!bad) {
				out("swapload: ");
				out(who);
				out(" ");
				outn(mypid);
				out(": stack frame ");
				outn(depth);
				out(" word ");
				outn(i);
				out(" at ");
				outx((ul)&f[i]);
				out(" is ");
				outx(f[i]);
				out(", not ");
				outx(pat(seed + depth, i));
				out("\n");
			}
			bad++;
		}
	return bad;
}

/* ---- results a worker sends its parent ---- */

struct res {
	ul wakes, late_sum, late_max, hist[5];	/* lateness: <50, <250, <1000, <4000, more (ms) */
	ul bad, enomem, forks, execs, kids_bad, grows, shrinks, mmaps, munmaps, deep, piped;
};

static struct res R;

static void late(ul ms)
{
	R.wakes++;
	R.late_sum += ms;
	if (ms > R.late_max)
		R.late_max = ms;
	R.hist[ms < 50 ? 0 : ms < 250 ? 1 : ms < 1000 ? 2 : ms < 4000 ? 3 : 4]++;
}

/* ---- children ---- */

#define MAXKID	8
static long kids[MAXKID];
static int nkids;

static void kid_status(long pid, int st)
{
	int i;

	for (i = 0; i < nkids; i++)
		if (kids[i] == pid) {
			kids[i] = kids[--nkids];
			break;
		}
	if ((st & 0x7f) == 0 && (st >> 8 & 0xff) == 99) {
		R.enomem++;			/* exec: no memory */
		return;
	}
	if (st) {
		R.kids_bad++;
		out("swapload: worker ");
		outn(mypid);
		out(": child ");
		outn(pid);
		if (st & 0x7f) {
			out(" killed by signal ");
			outn(st & 0x7f);
		} else {
			out(" exit status ");
			outn(st >> 8 & 0xff);
		}
		out("\n");
	}
}

static void reap(int block)
{
	int st;
	long pid;

	while (nkids) {
		st = 0;
		pid = sc(SYS_wait4, -1, (long)&st, block ? 0 : WNOHANG, 0);
		if (pid <= 0)
			break;
		kid_status(pid, st);
	}
}

/* fork child: the copy must match, then it lives a while on its own */
static void __attribute__((noreturn)) fork_child(ul ms)
{
	ul bad;
	int i;

	who = "fork child";
	mypid = sc(SYS_getpid, 0, 0, 0, 0);
	nkids = 0;
	bad = check_all();
	heap.seed = rnd();
	fill_from(&heap, 0);
	for (i = 0; i < MAXMAP; i++)
		if (maps[i].p) {
			maps[i].seed = rnd();
			fill_from(&maps[i], 0);
		}
	bad += deep(rr(0, 200), rnd(), ms);
	bad += check_all();
	die(bad ? 1 : 0);
}

/* "hold KIB MS SEED": the exec'd child */
static int hold(ul kib, ul ms, ul seed)
{
	ul cur = sc(SYS_brk, 0, 0, 0, 0), bad;

	who = "exec child";
	mypid = sc(SYS_getpid, 0, 0, 0, 0);
	if ((ul)sc(SYS_brk, cur + kib * 1024, 0, 0, 0) != cur + kib * 1024)
		return 99;
	heap.p = (ul *)cur;
	heap.words = kib * 1024 / sizeof(ul);
	heap.seed = seed;
	fill_from(&heap, 0);
	bad = deep(rr(0, 300), seed, ms);
	bad += check("heap", &heap);
	return bad ? 1 : 0;
}

static void spawn_exec(ul kib, ul ms)
{
	char a1[12], a2[12], a3[12];
	char *argv[] = { "swapload", "hold", 0, 0, 0, 0, 0 };
	char *envp[] = { 0 };
	long pid;

	argv[2] = utoa(a1 + sizeof(a1), kib, 10);
	argv[3] = utoa(a2 + sizeof(a2), ms, 10);
	argv[4] = utoa(a3 + sizeof(a3), rnd() & 0xffffff, 10);
	argv[5] = zmode ? "z" : 0;
	pid = sc(SYS_fork, 0, 0, 0, 0);
	if (pid == 0) {
		sc(SYS_execve, (long)"/proc/self/exe", (long)argv, (long)envp, 0);
		die(99);		/* exec failed (ENOMEM) */
	}
	if (pid < 0) {
		R.enomem++;
		return;
	}
	kids[nkids++] = pid;
	R.execs++;
}

/* ---- a worker ---- */

static void do_op(ul kib)
{
	ul op = rnd() % 100, n, w;
	long r, pid;
	int i;

	if (op < 25) {				/* rewrite a region */
		heap.seed = rnd();
		fill_from(&heap, 0);
		for (i = 0; i < MAXMAP; i++)
			if (maps[i].p && (rnd() & 1)) {
				maps[i].seed = rnd();
				fill_from(&maps[i], 0);
			}
	} else if (op < 40) {			/* grow the heap */
		n = heap.words + rr(4, kib / 4) * 256;
		if (n > heap_max_words)
			n = heap_max_words;
		if ((ul)sc(SYS_brk, heap_base + n * 4, 0, 0, 0) == heap_base + n * 4) {
			w = heap.words;
			heap.words = n;
			fill_from(&heap, w);
			R.grows++;
		} else {
			R.enomem++;
		}
	} else if (op < 50) {			/* shrink it (to a page at least) */
		n = heap.words - (heap.words / 4) * (rnd() % 3) / 2;
		if (n < 1024)
			n = 1024;
		if (n >= heap.words)
			return;		/* (a heap that never got its first brk) */
		if ((ul)sc(SYS_brk, heap_base + n * 4, 0, 0, 0) != heap_base + n * 4)
			return;
		heap.words = n;
		R.shrinks++;
	} else if (op < 62) {			/* mmap a run */
		for (i = 0; i < MAXMAP && maps[i].p; i++)
			;
		if (i == MAXMAP)
			return;
		n = rr(1, 32) * 4096;
		r = sc6(SYS_mmap2, 0, n, 3, 0x22, -1, 0);
		if (r < 0 && r > -4096) {
			R.enomem++;
			return;
		}
		maps[i].p = (ul *)r;
		maps[i].words = n / 4;
		maps[i].seed = rnd();
		fill_from(&maps[i], 0);
		R.mmaps++;
	} else if (op < 72) {			/* munmap one */
		i = rnd() % MAXMAP;
		if (maps[i].p) {
			sc(SYS_munmap, (long)maps[i].p, maps[i].words * 4, 0, 0);
			maps[i].p = 0;
			R.munmaps++;
		}
	} else if (op < 88) {			/* fork */
		if (nkids == MAXKID)
			return;
		w = rr(100, 3000);
		pid = sc(SYS_fork, 0, 0, 0, 0);
		if (pid == 0)
			fork_child(w);
		if (pid < 0) {
			R.enomem++;
			return;
		}
		kids[nkids++] = pid;
		R.forks++;
	} else {				/* fork + exec */
		if (nkids < MAXKID)
			spawn_exec(rr(64, kib / 2), rr(100, 3000));
	}
}

static void __attribute__((noreturn)) worker(int idx, ul secs, ul kib, int wake_fd, int res_fd)
{
	ul end = now_ms() + secs * 1000, t0, want, got;
	char c;

	who = "worker";
	mypid = sc(SYS_getpid, 0, 0, 0, 0);
	rs = 0x9e3779b9UL * (idx + 1) ^ now_ms();
	heap_base = sc(SYS_brk, 0, 0, 0, 0);
	heap_max_words = kib * 256;
	heap.p = (ul *)heap_base;
	heap.words = rr(kib / 2, kib) * 256;
	heap.seed = rnd();
	if ((ul)sc(SYS_brk, heap_base + heap.words * 4, 0, 0, 0) != heap_base + heap.words * 4) {
		out("swapload: worker: no memory for its heap at the start\n");
		R.enomem++;
		heap.words = 0;
	}
	fill_from(&heap, 0);
	while (now_ms() < end) {
		ul kind = rnd() % 10;

		want = rnd() % 8 ? rr(50, 500) : rr(2000, 8000);
		t0 = now_ms();
		if (kind < 4) {
			sleep_ms(want);
		} else if (kind < 8) {
			R.bad += deep(rr(10, 360), rnd(), want);
			R.deep++;
		} else {
			/* blocked in read(): the parent writes a byte now and then */
			want = 0;
			if (sc(SYS_read, wake_fd, (long)&c, 1, 0) != 1)
				break;
			R.piped++;
		}
		got = now_ms() - t0;
		if (want)
			late(got > want ? got - want : 0);
		R.bad += check_all();
		if (R.bad)
			break;
		do_op(kib);
		reap(0);
	}
	reap(1);
	R.bad += check_all();
	sc(SYS_write, res_fd, (long)&R, sizeof(R), 0);
	die(R.bad || R.kids_bad ? 1 : 0);
}

/* ---- the parent ---- */

static int cmdline_ok(long pid)
{
	char path[32] = "/proc/", buf[64], b[12], *p = path + 6, *q;
	long fd, n;

	q = utoa(b + sizeof(b), pid, 10);
	while (*q)
		*p++ = *q++;
	memcpy(p, "/cmdline", 9);
	fd = sc(SYS_open, (long)path, 0, 0, 0);
	if (fd < 0)
		return 1;		/* gone already */
	n = sc(SYS_read, fd, (long)buf, sizeof(buf) - 1, 0);
	sc(SYS_close, fd, 0, 0, 0);
	if (n >= 8)
		return 1;
	/* empty: fine for a zombie (a worker that stopped early) */
	memcpy(p, "/stat", 6);
	fd = sc(SYS_open, (long)path, 0, 0, 0);
	if (fd < 0)
		return 1;
	n = sc(SYS_read, fd, (long)buf, sizeof(buf) - 1, 0);
	sc(SYS_close, fd, 0, 0, 0);
	for (q = buf; n > 2 && q < buf + n - 2; q++)
		if (q[0] == ')' && q[1] == ' ')
			return q[2] == 'Z' || q[2] == 'X';
	return 0;
}

/* print the lines of /proc/atrans-swap that start with one of the prefixes */
static void swap_stats(int all)
{
	static char buf[2048];
	long fd = sc(SYS_open, (long)"/proc/atrans-swap", 0, 0, 0), n;
	char *p, *e;

	if (fd < 0)
		return;
	n = sc(SYS_read, fd, (long)buf, sizeof(buf) - 1, 0);
	sc(SYS_close, fd, 0, 0, 0);
	if (n <= 0)
		return;
	buf[n] = 0;
	for (p = buf; *p; p = e) {
		for (e = p; *e && *e != '\n'; e++)
			;
		if (*e)
			*e++ = 0;
		if (all || (p[0] == 's' && p[5] == '-') || p[0] == 't') {
			out("  ");
			out(p);
			out("\n");
		}
	}
}

#define MAXW	24

static int run(int n, ul secs, ul kib)
{
	int wake[2], res[2], i, bad = 0, done = 0, st;
	long pid[MAXW], p;
	ul t0 = now_ms(), next = t0 + 15000, cmd_bad = 0;
	struct res tot, r;
	char c = 'w';

	if (sc(SYS_pipe, (long)wake, 0, 0, 0) || sc(SYS_pipe, (long)res, 0, 0, 0))
		return 1;
	out("swapload: ");
	outn(n);
	out(" workers x ");
	outn(kib / 2);
	out("..");
	outn(kib);
	out(" KiB, ");
	outn(secs);
	out(" s\n");
	for (i = 0; i < n; i++) {
		pid[i] = sc(SYS_fork, 0, 0, 0, 0);
		if (pid[i] == 0) {
			sc(SYS_close, wake[1], 0, 0, 0);
			sc(SYS_close, res[0], 0, 0, 0);
			worker(i, secs, kib, wake[0], res[1]);
		}
		if (pid[i] < 0) {
			out("swapload: fork of worker failed\n");
			n = i;
			bad++;
			break;
		}
	}
	sc(SYS_close, wake[0], 0, 0, 0);
	sc(SYS_close, res[1], 0, 0, 0);
	/* wake the readers now and then, read cmdlines, print progress */
	while (now_ms() < t0 + secs * 1000 + 2000) {
		sleep_ms(rr(100, 700));
		sc(SYS_write, wake[1], (long)&c, 1, 0);
		i = rnd() % n;
		/* (a worker that finished is a zombie: no cmdline) */
		if (now_ms() + 1000 < t0 + secs * 1000 && !cmdline_ok(pid[i]))
			cmd_bad++;
		if (now_ms() >= next) {
			next += 15000;
			out("  ");
			outn((now_ms() - t0) / 1000);
			out(" s:\n");
			swap_stats(0);
		}
	}
	/* stragglers: still blocked in read(), or a last sleep */
	for (i = 0; i < 4 * n; i++)
		sc(SYS_write, wake[1], (long)&c, 1, 0);
	memset(&tot, 0, sizeof(tot));
	while (done < n) {
		st = 0;
		p = sc(SYS_wait4, -1, (long)&st, 0, 0);
		if (p <= 0)
			break;
		for (i = 0; i < n && pid[i] != p; i++)
			;
		if (i == n)
			continue;
		done++;
		if (st & 0x7f) {
			out("swapload: worker ");
			outn(p);
			out(" killed by signal ");
			outn(st & 0x7f);
			out("\n");
			bad++;
		} else if (st) {
			bad++;
		}
	}
	while (sc(SYS_read, res[0], (long)&r, sizeof(r), 0) == sizeof(r)) {
		ul *a = (ul *)&tot, *b = (ul *)&r;

		for (i = 0; i < (int)(sizeof(r) / sizeof(ul)); i++)
			a[i] += b[i];
		if (r.late_max > tot.late_max - r.late_max)
			tot.late_max = r.late_max;
		else
			tot.late_max -= r.late_max;
	}
	out("swapload: ");
	outn(tot.wakes);
	out(" timed wake-ups, late by avg ");
	outn(tot.wakes ? tot.late_sum / tot.wakes : 0);
	out(" ms, max ");
	outn(tot.late_max);
	out(" ms; <50 ms ");
	outn(tot.hist[0]);
	out(", <250 ");
	outn(tot.hist[1]);
	out(", <1 s ");
	outn(tot.hist[2]);
	out(", <4 s ");
	outn(tot.hist[3]);
	out(", more ");
	outn(tot.hist[4]);
	out("\n  ");
	outn(tot.piped);
	out(" pipe wake-ups, ");
	outn(tot.deep);
	out(" deep-stack sleeps, ");
	outn(tot.forks);
	out(" forks, ");
	outn(tot.execs);
	out(" execs, ");
	outn(tot.grows);
	out(" grows, ");
	outn(tot.shrinks);
	out(" shrinks, ");
	outn(tot.mmaps);
	out(" mmaps, ");
	outn(tot.munmaps);
	out(" munmaps, ");
	outn(tot.enomem);
	out(" ENOMEM, ");
	outn(cmd_bad);
	out(" unreadable cmdlines\n  ");
	outn(tot.bad);
	out(" bad words, ");
	outn(tot.kids_bad);
	out(" failed children, ");
	outn(bad);
	out(" failed workers\n");
	swap_stats(1);
	bad += tot.bad + tot.kids_bad + cmd_bad;
	out(bad ? "swapload: FAIL\n" : "swapload: PASS\n");
	return bad != 0;
}

void __attribute__((noreturn, used)) cmain(long *sp)
{
	long argc = sp[0];
	char **argv = (char **)(sp + 1);
	int n = 12;
	ul secs = 120, kib = 512;

	rs = 0x2545f491UL ^ now_ms();
	if (argc > 4 && streq(argv[1], "hold")) {
		zmode = argc > 5 && argv[5][0] == 'z';
		rs ^= num(argv[4]);
		die(hold(num(argv[2]), num(argv[3]), num(argv[4])));
	}
	if (argc > 1)
		n = num(argv[1]);
	if (argc > 2)
		secs = num(argv[2]);
	if (argc > 3)
		kib = num(argv[3]);
	zmode = argc > 4 && argv[4][0] == 'z';
	if (n < 1 || n > MAXW)
		n = 12;
	if (kib < 16)
		kib = 16;
	die(run(n, secs, kib));
}

void __attribute__((naked, noreturn, section(".text.start"))) _start(void)
{
	__asm__ volatile("mov r0, sp\n\tbl cmain\n");
}
