/*
 * armrun: run a static 32-bit Arm Linux program (EABI, musl) on the host,
 * as qemu-arm's user mode does, but on any host Unicorn runs on (macOS
 * included): Unicorn emulates the CPU, and this file is the Linux kernel
 * the program sees: an ELF loader, the initial stack, the kuser helper
 * page, and the system calls that static musl programs make, passed on to
 * the host's.
 *
 *   armrun [-0 ARGV0] [-t SECONDS] [-strace] [-atrans|-atrans8] [-hist FILE] [-trace FILE] EXE [ARG...]
 *
 * -0 sets argv[0] (as qemu-arm's -0), -t kills the program after SECONDS
 * (exit status 124, as timeout(1)), -strace logs each system call to
 * stderr, -hist writes FILE: each instruction address executed and how
 * many times, "PC COUNT" lines in hex and decimal (bench.sh's histogram,
 * as qemu-arm -singlestep -d exec gives it), -trace writes FILE: each
 * instruction's PC as it runs, a "Trace 0: 0 [0/PC/0]" line (the format
 * of qemu-arm -singlestep -d exec, which bench-compile.py reads). The exit status is the program's, or 128+N when signal N ends
 * it (an exit with that status: see the end of main). armrun's own
 * failures (not an Arm program, no memory) print "armrun: fatal: " and
 * exit with 125.
 *
 * Threads (G240) are green threads on the one engine: clone with
 * CLONE_THREAD makes a thread (its registers a copy of the caller's, r0 0,
 * sp the new stack, SETTLS, PARENT_SETTID, CHILD_SETTID, CHILD_CLEARTID),
 * each with its own TLS, tid and signal mask. One runs at a time: a
 * switch happens when it blocks (futex WAIT, nanosleep), yields, exits,
 * or, once a second thread exists, after a time slice of SLICE
 * instructions (so a spin loop ends), round-robin and deterministic. exit
 * ends a thread (clearing CHILD_CLEARTID's word and waking it, what
 * pthread_join waits on), exit_group the program. When every thread
 * waits, the host sleeps until the earliest timeout; with none, it is a
 * deadlock: armrun says so and exits 125. Without CLONE_THREAD, clone
 * with CLONE_VFORK or a fork's SIGCHLD (posix_spawn, vfork, fork) is a
 * host fork, as qemu-user makes it (the calling thread only), and execve
 * runs the host's program (or, for an Arm ELF file, armrun on it); other
 * clones fail with ENOSYS. Signals: a signal the program
 * sends itself (kill, tkill, tgkill, raise), or a host signal it has a
 * handler for (SIGWINCH, SIGINT, ..), is delivered at the next system
 * call's return, as Linux's ARM kernel does it: an rt_sigframe (sigframe
 * without SA_SIGINFO) on the stack, r0 = the signal, lr = sa_restorer (or
 * a trampoline in the kuser page), and sigreturn / rt_sigreturn restoring
 * it; rt_sigprocmask's mask holds them back. A fault (SIGSEGV, SIGILL,
 * SIGBUS, ..) ends the program with the signal's default action.
 * Terminal ioctls (TCGETS, TCSETS*) translate Linux's termios to the
 * host's; a terminal the program changes is restored when armrun ends.
 */
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <sys/time.h>
#include <sys/uio.h>
#include <sys/wait.h>
#include <termios.h>
#include <time.h>
#include <unistd.h>
#include <unicorn/unicorn.h>
#ifdef __APPLE__
#include <mach-o/dyld.h>
#endif

#define PAGE 4096u
#define PAGES (1u << 20)	/* 4 GiB of guest address space */
#define STACK_TOP 0xbf000000u
#define STACK_SIZE (8u << 20)
#define MMAP_BASE 0x40000000u
#define KUSER 0xffff0000u

static uc_engine *uc;
static uint8_t pagemap[PAGES];	/* 0: unmapped, else UC_PROT_* | 0x80 */
static uint32_t brk_start, brk_cur;
static uint32_t tls_value;
static int strace;
static int exit_status = -1;	/* set when the program ends */
static int exit_signal;		/* nonzero: ended by this (Linux) signal */
/* the guest's sigactions (handler 0: SIG_DFL, 1: SIG_IGN), its blocked
 * and pending signals (Linux's bit n-1 for signal n), each pending one's
 * si_code, and host signals caught for it (sig_deliver takes them) */
struct sigact { uint32_t handler, flags, restorer, mask[2]; };
static struct sigact sig_act[65];
static uint64_t sig_mask, sig_pending;
static int32_t sig_code[65];
static volatile sig_atomic_t host_sig[65];
static int alarm_on;	/* -t: SIGALRM is armrun's */
static const char *exe_path;

/* ---- threads (G240): one engine, a saved context per thread ----
 * tls_value and sig_mask are the running thread's; the others' are in
 * their entries. A blocked thread's r0 (the system call's result) is
 * written into its context when it wakes. */
#define NTHR 256
#define SLICE 200000	/* instructions between switches, with two threads or more */
enum { T_FREE, T_RUN, T_FUTEX, T_SLEEP };
struct thr {
	int st;
	uint32_t tid, tls, clear_tid, faddr, fbits;
	uint64_t mask, seq;	/* seq: futex wait order (FIFO wakes) */
	int64_t deadline;	/* CLOCK_MONOTONIC ns of a timed wait, 0: none */
	uc_context *ctx;
};
static struct thr thr[NTHR];
static int cur, nlive = 1;
static int resched;	/* 1: switch threads, 2: restart (the time slice is on) */
static int blocked;	/* the current thread blocked in this system call */
static uint32_t next_tid;
static uint64_t wait_seq;

static void die(const char *fmt, ...)
{
	va_list ap;
	va_start(ap, fmt);
	fputs("armrun: fatal: ", stderr);
	vfprintf(stderr, fmt, ap);
	fputc('\n', stderr);
	va_end(ap);
	exit(125);
}

/* ---- guest memory ---- */

static uint32_t pg_up(uint64_t a) { return (uint32_t)((a + PAGE - 1) & ~(uint64_t)(PAGE - 1)); }

static int map_pages(uint32_t addr, uint32_t len, int prot)	/* addr, len page-aligned, range free */
{
	if (!len)
		return 0;
	if (uc_mem_map(uc, addr, len, prot) != UC_ERR_OK)
		return -1;
	for (uint32_t p = addr / PAGE; p < (addr + (uint64_t)len) / PAGE; p++)
		pagemap[p] = 0x80 | prot;
	return 0;
}

static void unmap_pages(uint32_t addr, uint64_t len)	/* unmaps the mapped pages in the range */
{
	uint32_t p = addr / PAGE, end = (uint32_t)((addr + len) / PAGE);
	while (p < end) {
		if (!pagemap[p]) { p++; continue; }
		uint32_t q = p;
		while (q < end && pagemap[q]) q++;
		uc_mem_unmap(uc, (uint64_t)p * PAGE, (uint64_t)(q - p) * PAGE);
		memset(pagemap + p, 0, q - p);
		p = q;
	}
}

static int range_free(uint32_t addr, uint64_t len)
{
	for (uint64_t p = addr / PAGE; p < (addr + len) / PAGE; p++)
		if (p >= PAGES || pagemap[p]) return 0;
	return 1;
}

static uint32_t find_free(uint32_t hint, uint32_t len)	/* 0 when none */
{
	uint32_t n = len / PAGE;
	if (hint && hint % PAGE == 0 && (uint64_t)hint + len <= STACK_TOP - STACK_SIZE && range_free(hint, len))
		return hint;
	for (uint32_t p = MMAP_BASE / PAGE; p + n <= (STACK_TOP - STACK_SIZE) / PAGE;) {
		uint32_t q = p;
		while (q < p + n && !pagemap[q]) q++;
		if (q == p + n) return p * PAGE;
		p = q + 1;
	}
	return 0;
}

static int rd(uint32_t a, void *b, size_t n) { return uc_mem_read(uc, a, b, n) == UC_ERR_OK ? 0 : -1; }
static int wr(uint32_t a, const void *b, size_t n) { return uc_mem_write(uc, a, b, n) == UC_ERR_OK ? 0 : -1; }
static uint32_t rd32(uint32_t a) { uint32_t v = 0; rd(a, &v, 4); return v; }
static int wr32(uint32_t a, uint32_t v) { return wr(a, &v, 4); }

/* the NUL-terminated string at a (malloc'd), NULL when unreadable */
static char *rdstr(uint32_t a)
{
	size_t cap = 256, n = 0;
	char *s = malloc(cap);
	for (;;) {
		char c;
		if (rd(a + n, &c, 1)) { free(s); return NULL; }
		if (n + 1 >= cap) s = realloc(s, cap *= 2);
		s[n++] = c;
		if (!c) return s;
		if (n > 65536) { free(s); return NULL; }
	}
}

/* ---- Linux constants (Arm EABI) and their host counterparts ---- */

static int lerrno(int e)	/* host errno -> Linux errno */
{
	switch (e) {
	case EAGAIN: return 11;
	case EDEADLK: return 35;
	case ENAMETOOLONG: return 36;
	case ENOLCK: return 37;
	case ENOSYS: return 38;
	case ENOTEMPTY: return 39;
	case ELOOP: return 40;
	case ENOTSUP: return 95;
	case EOVERFLOW: return 75;
	case EILSEQ: return 84;
	case ENOTSOCK: return 88;
	case EINPROGRESS: return 115;
	case EALREADY: return 114;
	case ETIMEDOUT: return 110;
	case ECONNREFUSED: return 111;
	case ECONNRESET: return 104;
	case EADDRINUSE: return 98;
	default: return e <= 34 ? e : 5 /* EIO */;
	}
}
#define LENOENT 2
#define LEBADF 9
#define LENOMEM 12
#define LEFAULT 14
#define LEINVAL 22
#define LENOTTY 25
#define LERANGE 34
#define LENOSYS 38

static int32_t herr(void) { return -lerrno(errno); }
static int32_t ret(long r) { return r < 0 ? herr() : (int32_t)r; }

static int hsig(int s)	/* Linux signal -> host signal (0: none) */
{
	switch (s) {
	case 7: return SIGBUS;
	case 10: return SIGUSR1;
	case 12: return SIGUSR2;
	case 17: return SIGCHLD;
	case 18: return SIGCONT;
	case 19: return SIGSTOP;
	case 20: return SIGTSTP;
	case 21: return SIGTTIN;
	case 22: return SIGTTOU;
	case 23: return SIGURG;
	case 24: return SIGXCPU;
	case 25: return SIGXFSZ;
	case 26: return SIGVTALRM;
	case 27: return SIGPROF;
	case 28: return SIGWINCH;
	case 29: return SIGIO;
	case 31: return SIGSYS;
	case 1: case 2: case 3: case 4: case 5: case 6: case 8: case 9: case 11:
	case 13: case 14: case 15: return s;
	default: return 0;
	}
}

static int lsig(int h)	/* host signal -> Linux */
{
	for (int l = 1; l < 32; l++)
		if (hsig(l) == h) return l;
	return h;
}

static int oflags(uint32_t l)	/* Linux open flags -> host */
{
	int h = l & 3;	/* O_RDONLY, O_WRONLY, O_RDWR */
	if (l & 0100) h |= O_CREAT;
	if (l & 0200) h |= O_EXCL;
	if (l & 0400) h |= O_NOCTTY;
	if (l & 01000) h |= O_TRUNC;
	if (l & 02000) h |= O_APPEND;
	if (l & 04000) h |= O_NONBLOCK;
	if (l & 040000) h |= O_DIRECTORY;	/* Arm's value */
	if (l & 0100000) h |= O_NOFOLLOW;	/* Arm's value */
	if (l & 02000000) h |= O_CLOEXEC;
	return h;
}

static uint32_t loflags(int h)	/* host status flags -> Linux */
{
	uint32_t l = h & 3;
	if (h & O_APPEND) l |= 02000;
	if (h & O_NONBLOCK) l |= 04000;
	return l | 0400000;	/* O_LARGEFILE */
}

static int dirfd_(int32_t d) { return d == -100 ? AT_FDCWD : d; }

/* getdents64 on the host: a DIR (over a dup of the guest's fd) per fd,
 * dropped when the guest closes it */
#define NDIRS 16
static struct { int fd; DIR *d; } dirs[NDIRS];

static void dir_close(int fd)
{
	for (int i = 0; i < NDIRS; i++)
		if (dirs[i].d && dirs[i].fd == fd) { closedir(dirs[i].d); dirs[i].d = NULL; }
}

static int32_t sys_getdents64(int fd, uint32_t buf, uint32_t cap)
{
	DIR *d = NULL;
	for (int i = 0; i < NDIRS && !d; i++)
		if (dirs[i].d && dirs[i].fd == fd) d = dirs[i].d;
	if (!d) {
		int i = 0, h;
		while (i < NDIRS && dirs[i].d) i++;
		if (i == NDIRS) return -LENOMEM;
		if ((h = dup(fd)) < 0) return herr();
		if (!(d = fdopendir(h))) { close(h); return herr(); }
		dirs[i].fd = fd;
		dirs[i].d = d;
	}
	uint8_t rec[8 + 8 + 2 + 1 + 1024 + 8];
	uint32_t n = 0;
	for (;;) {
		long at = telldir(d);
		errno = 0;
		struct dirent *e = readdir(d);
		if (!e) {
			if (errno) return herr();
			break;
		}
		size_t nl = strlen(e->d_name);
		uint32_t rl = (uint32_t)(19 + nl + 1 + 7) & ~7u;
		if (n + rl > cap) {
			seekdir(d, at);
			if (!n) return -LEINVAL;
			break;
		}
		uint64_t ino = e->d_ino;
		int64_t off = (int64_t)telldir(d);
		uint16_t r16 = (uint16_t)rl;
		memset(rec, 0, rl);
		memcpy(rec, &ino, 8);
		memcpy(rec + 8, &off, 8);
		memcpy(rec + 16, &r16, 2);
		rec[18] = e->d_type;	/* DT_* as Linux's */
		memcpy(rec + 19, e->d_name, nl);
		if (wr(buf + n, rec, rl)) return -LEFAULT;
		n += rl;
	}
	return (int32_t)n;
}

static int atflags(uint32_t l)
{
	int h = 0;
	if (l & 0x100) h |= AT_SYMLINK_NOFOLLOW;
	if (l & 0x200) h |= AT_REMOVEDIR;
	if (l & 0x400) h |= AT_SYMLINK_FOLLOW;
	return h;
}

/* struct stat64 of 32-bit Arm Linux (104 bytes) */
static int put_stat64(uint32_t a, const struct stat *st)
{
	uint8_t b[104] = {0};
#define P32(o, v) do { uint32_t x_ = (uint32_t)(v); memcpy(b + (o), &x_, 4); } while (0)
#define P64(o, v) do { uint64_t x_ = (uint64_t)(v); memcpy(b + (o), &x_, 8); } while (0)
	P64(0, st->st_dev);
	P32(12, st->st_ino);
	P32(16, st->st_mode);	/* the S_IF* and permission bits agree */
	P32(20, st->st_nlink);
	P32(24, st->st_uid);
	P32(28, st->st_gid);
	P64(32, st->st_rdev);
	P64(48, st->st_size);
	P32(56, st->st_blksize);
	P64(64, st->st_blocks);
	P32(72, st->st_atimespec.tv_sec);
	P32(76, st->st_atimespec.tv_nsec);
	P32(80, st->st_mtimespec.tv_sec);
	P32(84, st->st_mtimespec.tv_nsec);
	P32(88, st->st_ctimespec.tv_sec);
	P32(92, st->st_ctimespec.tv_nsec);
	P64(96, st->st_ino);
	return wr(a, b, sizeof b) ? -LEFAULT : 0;
}

static clockid_t hclock(uint32_t c)
{
	switch (c) {
	case 0: case 8: return CLOCK_REALTIME;	/* REALTIME, REALTIME_ALARM */
	case 1: case 7: case 9: return CLOCK_MONOTONIC;	/* MONOTONIC, BOOTTIME(_ALARM) */
	case 4: return CLOCK_MONOTONIC_RAW;
	case 2: return CLOCK_PROCESS_CPUTIME_ID;
	case 3: return CLOCK_THREAD_CPUTIME_ID;
	default: return (clockid_t)-1;
	}
}

/* ---- ending the program ---- */

static void stop(int status, int sig)
{
	exit_status = status;
	exit_signal = sig;
	uc_emu_stop(uc);
}

static int sig_default_ignored(int l)	/* SIGCHLD, SIGCONT, SIGURG, SIGWINCH */
{
	return l == 17 || l == 18 || l == 23 || l == 28;
}

static void fault_sig(int lsig)	/* a fault: the default action, never a handler */
{
	if (sig_act[lsig].handler == 1 && lsig != 9) return;	/* ignored */
	if (sig_default_ignored(lsig)) return;
	stop(128 + lsig, lsig);
}

/* a signal the program sent itself (code: SI_USER 0, SI_TKILL -6),
 * delivered at the system call's return (sig_deliver) */
static void kill_self(int lsig, int32_t code)
{
	if (lsig < 1 || lsig > 64) return;
	sig_pending |= 1ull << (lsig - 1);
	sig_code[lsig] = code;
}

static void on_host_sig(int h)
{
	int l = lsig(h);
	if (l > 0 && l < 65) host_sig[l] = 1;
}

/* ---- terminals: Linux's struct termios (36 bytes) <-> the host's ----
 * Each terminal the program changes is saved first, and restored when
 * armrun ends (exit, die, -t, or a host signal's default death), by the
 * process that saved it (not a forked child), so a failed run never
 * leaves the terminal raw. */
static const struct { uint8_t w; uint32_t l, h; } tio_bits[] = {
	{0, 01, IGNBRK}, {0, 02, BRKINT}, {0, 04, IGNPAR}, {0, 010, PARMRK},
	{0, 020, INPCK}, {0, 040, ISTRIP}, {0, 0100, INLCR}, {0, 0200, IGNCR},
	{0, 0400, ICRNL}, {0, 02000, IXON}, {0, 04000, IXANY}, {0, 010000, IXOFF},
	{0, 020000, IMAXBEL}, {0, 040000, IUTF8},
	{1, 01, OPOST}, {1, 04, ONLCR}, {1, 010, OCRNL}, {1, 020, ONOCR}, {1, 040, ONLRET},
	{2, 020, CS6}, {2, 040, CS7},	/* CS8: both */ {2, 0100, CSTOPB}, {2, 0200, CREAD},
	{2, 0400, PARENB}, {2, 01000, PARODD}, {2, 02000, HUPCL}, {2, 04000, CLOCAL},
	{3, 01, ISIG}, {3, 02, ICANON}, {3, 010, ECHO}, {3, 020, ECHOE}, {3, 040, ECHOK},
	{3, 0100, ECHONL}, {3, 0200, NOFLSH}, {3, 0400, TOSTOP}, {3, 01000, ECHOCTL},
	{3, 02000, ECHOPRT}, {3, 04000, ECHOKE}, {3, 010000, FLUSHO}, {3, 040000, PENDIN},
	{3, 0100000, IEXTEN},
};
/* c_cc: the host's index of each of Linux's (VINTR .. VEOL2; 7 is VSWTC) */
static const int8_t tio_cc[17] = {VINTR, VQUIT, VERASE, VKILL, VEOF, VTIME, VMIN, -1,
	VSTART, VSTOP, VSUSP, VEOL, VREPRINT, VDISCARD, VWERASE, VLNEXT, VEOL2};
static struct { int fd; struct termios t; } tty_saved[4];
static int tty_n;
static pid_t tty_pid;

static void tty_restore(void)
{
	if (getpid() != tty_pid) return;
	while (tty_n > 0) {
		tty_n--;
		tcsetattr(tty_saved[tty_n].fd, TCSANOW, &tty_saved[tty_n].t);
		close(tty_saved[tty_n].fd);
	}
}

static void on_tty_sig(int h)	/* a host signal's default death, after the restore */
{
	tty_restore();
	signal(h, SIG_DFL);
	raise(h);	/* blocked here: taken with the default action on return */
}

/* the host action for a guest SIG_DFL: on_tty_sig for a deadly signal
 * once a terminal is saved */
static void (*host_dfl(int h))(int)
{
	return tty_n && (h == SIGHUP || h == SIGINT || h == SIGQUIT || h == SIGTERM || h == SIGPIPE) ? on_tty_sig : SIG_DFL;
}

static void tty_save(int fd, const struct termios *t)
{
	static const int sigs[] = {SIGHUP, SIGINT, SIGQUIT, SIGTERM, SIGPIPE, SIGSEGV, SIGBUS, SIGABRT};
	struct stat a, b;
	if (tty_n == 4 || fstat(fd, &b)) return;
	for (int i = 0; i < tty_n; i++)	/* saved already (stdin and stdout, one tty) */
		if (!fstat(tty_saved[i].fd, &a) && a.st_rdev == b.st_rdev) return;
	/* its own descriptor (high, close-on-exec): the program may close fd */
	int d = fcntl(fd, F_DUPFD_CLOEXEC, 100);
	if (d < 0) return;
	if (!tty_n) {
		tty_pid = getpid();
		atexit(tty_restore);
		for (size_t i = 0; i < sizeof sigs / sizeof *sigs; i++) {
			struct sigaction o;
			if (!sigaction(sigs[i], NULL, &o) && o.sa_handler == SIG_DFL) signal(sigs[i], on_tty_sig);
		}
	}
	tty_saved[tty_n].fd = d, tty_saved[tty_n].t = *t, tty_n++;
}

static int32_t tty_get(int fd, uint32_t a)	/* TCGETS */
{
	struct termios t;
	uint32_t f[4] = {0, 0, 017 /* B38400 */, 0}, hf[4];
	uint8_t b[36] = {0};
	if (tcgetattr(fd, &t) < 0) return errno == EBADF ? -LEBADF : -LENOTTY;	/* macOS: ENODEV too */
	hf[0] = (uint32_t)t.c_iflag, hf[1] = (uint32_t)t.c_oflag, hf[2] = (uint32_t)t.c_cflag, hf[3] = (uint32_t)t.c_lflag;
	for (size_t i = 0; i < sizeof tio_bits / sizeof *tio_bits; i++)
		if ((hf[tio_bits[i].w] & tio_bits[i].h) == tio_bits[i].h) f[tio_bits[i].w] |= tio_bits[i].l;
	memcpy(b, f, 16);
	for (int i = 0; i < 17; i++)
		if (tio_cc[i] >= 0) {
			cc_t c = t.c_cc[tio_cc[i]];
			b[17 + i] = i == 5 || i == 6 || c != _POSIX_VDISABLE ? c : 0;	/* Linux disables with 0 */
		}
	return wr(a, b, sizeof b) ? -LEFAULT : 0;
}

static int32_t tty_set(int fd, uint32_t a, int how)	/* TCSETS, TCSETSW, TCSETSF */
{
	struct termios t;
	uint32_t f[4], hf[4];
	uint8_t b[36];
	if (rd(a, b, sizeof b)) return -LEFAULT;
	if (tcgetattr(fd, &t) < 0) return errno == EBADF ? -LEBADF : -LENOTTY;	/* macOS: ENODEV too */
	memcpy(f, b, 16);
	hf[0] = (uint32_t)t.c_iflag, hf[1] = (uint32_t)t.c_oflag, hf[2] = (uint32_t)t.c_cflag, hf[3] = (uint32_t)t.c_lflag;
	tty_save(fd, &t);
	hf[2] &= ~(uint32_t)CSIZE;
	for (size_t i = 0; i < sizeof tio_bits / sizeof *tio_bits; i++) {
		hf[tio_bits[i].w] &= ~tio_bits[i].h;
		if (f[tio_bits[i].w] & tio_bits[i].l) hf[tio_bits[i].w] |= tio_bits[i].h;
	}
	t.c_iflag = hf[0], t.c_oflag = hf[1], t.c_cflag = hf[2], t.c_lflag = hf[3];
	for (int i = 0; i < 17; i++)
		if (tio_cc[i] >= 0) t.c_cc[tio_cc[i]] = i == 5 || i == 6 || b[17 + i] ? b[17 + i] : _POSIX_VDISABLE;
	return ret(tcsetattr(fd, how, &t));
}

/* statfs64 / fstatfs64: struct statfs64 of 32-bit Arm Linux (88 bytes) */
static int32_t put_statfs64(int r, uint32_t size, uint32_t a, const struct statvfs *s)
{
	uint8_t b[88] = {0};
	if (r < 0) return herr();
	if (size != sizeof b) return -LEINVAL;
	P32(4, s->f_frsize);
	P64(8, s->f_blocks);
	P64(16, s->f_bfree);
	P64(24, s->f_bavail);
	P64(32, s->f_files);
	P64(40, s->f_ffree);
	P32(48, s->f_fsid);
	P32(56, s->f_namemax);
	P32(60, s->f_frsize);
	P32(64, (s->f_flag & ST_RDONLY ? 1 : 0) | (s->f_flag & ST_NOSUID ? 2 : 0) | 0x20 /* ST_VALID */);
	return wr(a, b, sizeof b) ? -LEFAULT : 0;
}

/* ---- system calls ---- */

static uint32_t reg(int r) { uint32_t v = 0; uc_reg_read(uc, r, &v); return v; }

static int64_t now_ns(clockid_t c)
{
	struct timespec t;
	clock_gettime(c, &t);
	return (int64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

/* the current thread waits (T_FUTEX, T_SLEEP) until woken or deadline */
static int32_t thr_block(int st, uint32_t faddr, uint32_t fbits, int64_t deadline)
{
	struct thr *t = &thr[cur];
	t->st = st, t->faddr = faddr, t->fbits = fbits, t->deadline = deadline, t->seq = wait_seq++;
	blocked = 1, resched = 1;
	uc_emu_stop(uc);
	return 0;
}

static void thr_wake(int i, int32_t r0)
{
	thr[i].st = T_RUN, thr[i].deadline = 0;
	uc_context_reg_write(thr[i].ctx, UC_ARM_REG_R0, &r0);
}

/* wake up to n of addr's waiters whose bits meet `bits`, in wait order */
static int32_t futex_wake(uint32_t addr, uint32_t n, uint32_t bits)
{
	int32_t woken = 0;
	for (; (uint32_t)woken < n; woken++) {
		int k = -1;
		for (int i = 0; i < NTHR; i++)
			if (thr[i].st == T_FUTEX && thr[i].faddr == addr && (thr[i].fbits & bits) && (k < 0 || thr[i].seq < thr[k].seq)) k = i;
		if (k < 0) break;
		thr_wake(k, 0);
	}
	return woken;
}

/* to the next runnable thread: the current one's state saved, timed
 * waits past their deadline woken; with none runnable the host sleeps
 * until the earliest deadline; with no deadline, a deadlock (0) */
static int schedule(void)
{
	struct thr *c = &thr[cur];
	if (c->st != T_FREE) {
		uc_context_save(uc, c->ctx);
		c->tls = tls_value, c->mask = sig_mask;
	}
	for (;;) {
		int64_t now = now_ns(CLOCK_MONOTONIC), soon = 0;
		for (int i = 0; i < NTHR; i++)
			if ((thr[i].st == T_FUTEX || thr[i].st == T_SLEEP) && thr[i].deadline) {
				if (thr[i].deadline <= now) thr_wake(i, thr[i].st == T_FUTEX ? -110 : 0);	/* ETIMEDOUT */
				else if (!soon || thr[i].deadline < soon) soon = thr[i].deadline;
			}
		for (int k = 1; k <= NTHR; k++) {
			int i = (cur + k) % NTHR;
			if (thr[i].st != T_RUN) continue;
			cur = i;
			uc_context_restore(uc, thr[i].ctx);
			tls_value = thr[i].tls, sig_mask = thr[i].mask;
			uc_reg_write(uc, UC_ARM_REG_C13_C0_3, &tls_value);
			wr32(KUSER + 0xff0, tls_value);
			return 1;
		}
		if (!soon) return 0;
		struct timespec ts = { (time_t)((soon - now) / 1000000000), (long)((soon - now) % 1000000000) };
		nanosleep(&ts, NULL);
	}
}

/* ---- -atrans: the board kernel's ATRANS data block ----
 * linux/drivers/rp2350/rp2350-atrans.c: an ATRANS program's data window
 * (0x11000000, 4 MiB) is backed by one block from the window's start;
 * mmap takes the lowest free run from 16 KiB above brk, else the block
 * grows (grow_target); after munmap it gives back its top (shrink). The
 * kernel's RSS is the block plus the text window's pages, so getrusage's
 * ru_maxrss here is the text plus the block's high-water: what rsc's
 * `peak memory` reads on the board. Inert for other programs. */
#define AT_WIN 0x11000000u
#define AT_MAX (4u << 20)
#define AT_PAGES (AT_MAX / PAGE)
#define AT_TEXT 0x11c00000u
#define AT_SLACK (32u << 10)	/* ATRANS_SLACK */
#define AT_SHRINK (64u << 10)	/* ATRANS_SHRINK */
#define AT_BRKROOM (16u << 10)	/* ATRANS_BRKROOM */
static int atrans;		/* -atrans, and the program is an ATRANS one */
static int atrans8;		/* -atrans8: grow_target as kernel-growth/grow-eighth.patch has it */
static uint32_t at_need, at_size, at_hi, at_text, at_dhi, at_dlo = 0xffffffffu, at_grows, at_shrinks;
static uint32_t stack_top = STACK_TOP, stack_size = STACK_SIZE;	/* -atrans: the board's, [AT_WIN, the data) */

static uint32_t at_order(uint32_t bytes)	/* get_order */
{
	uint32_t p = (bytes + PAGE - 1) / PAGE, o = 0;
	while ((1u << o) < p) o++;
	return o;
}

static uint32_t at_grow_target(uint32_t old, uint32_t need)
{
	uint32_t want = atrans8 ? need + (old / 8 > AT_SLACK ? old / 8 : AT_SLACK)
		: need + AT_SLACK > old + old / 2 ? need + AT_SLACK : old + old / 2;
	want = pg_up(want < AT_MAX ? want : AT_MAX);
	if (at_order(want) > at_order(need)) {
		want = PAGE << at_order(need);
		if (want > AT_MAX) want = AT_MAX;
	}
	return want > need ? want : need;
}

static int at_grow(uint32_t need)	/* the block covers `need` bytes of the window, or -1 */
{
	if (need > AT_MAX) return -1;
	if (need <= at_size) return 0;
	at_size = at_grow_target(at_size, need);
	if (at_size > at_hi) at_hi = at_size;
	at_grows++;
	return 0;
}

static int at_mapped(uint32_t p) { return pagemap[AT_WIN / PAGE + p] != 0; }

static uint32_t at_lo2(void) { return (pg_up(brk_cur) - AT_WIN + AT_BRKROOM) / PAGE; }

static int64_t at_find(uint32_t n)	/* find_run_low in [lo2, block top), or -1 */
{
	uint32_t top = at_size / PAGE, run = 0;
	for (uint32_t i = at_lo2(); i < top; i++) {
		run = at_mapped(i) ? 0 : run + 1;
		if (run == n) return i + 1 - n;
	}
	return -1;
}

static uint32_t at_used(void)	/* used_top - ATRANS_WINDOW: brk or the highest mapped page */
{
	uint32_t used = pg_up(brk_cur) - AT_WIN, p = AT_PAGES;
	while (p > used / PAGE && !at_mapped(p - 1)) p--;
	if (p * PAGE > used) used = p * PAGE;
	if (used > at_need) at_need = used;	/* the block's least size, high-water: smooth, unlike at_hi */
	return used;
}

static void at_shrink(void)	/* atrans_maybe_shrink */
{
	uint32_t used = at_used();
	uint32_t m = at_size / 4 > AT_SHRINK ? at_size / 4 : AT_SHRINK;
	if (used >= at_size || at_size - used < m) return;
	uint32_t ns = pg_up(used + AT_SLACK);
	if (ns < at_size) { at_size = ns; at_shrinks++; }
}

static int32_t sys_mmap(uint32_t addr, uint32_t len, uint32_t prot, uint32_t flags, int32_t fd, uint64_t off)
{
	if (!len) return -LEINVAL;
	len = pg_up(len);
	int uprot = (prot & 1 ? UC_PROT_READ : 0) | (prot & 2 ? UC_PROT_WRITE : 0) | (prot & 4 ? UC_PROT_EXEC : 0);
	uint32_t a;
	if (flags & 0x10) {	/* MAP_FIXED */
		if (addr % PAGE) return -LEINVAL;
		if (atrans && addr >= AT_WIN && addr < AT_WIN + AT_MAX && at_grow(addr + len - AT_WIN)) return -LENOMEM;
		unmap_pages(addr, len);
		a = addr;
	} else if (atrans) {	/* the lowest free run above brk, else the block grows */
		uint32_t n = len / PAGE, lo2 = at_lo2(), t = at_size / PAGE;
		int64_t f = at_find(n);
		if (f < 0) {
			if (t < lo2) t = lo2;
			while (t > lo2 && !at_mapped(t - 1)) t--;
			if (t + n > AT_PAGES || at_grow((t + n) * PAGE)) return -LENOMEM;
			if ((f = at_find(n)) < 0) return -LENOMEM;
		}
		a = AT_WIN + (uint32_t)f * PAGE;
	} else if (flags & 0x100000) {	/* MAP_FIXED_NOREPLACE */
		if (!range_free(addr, len)) return -17;	/* EEXIST */
		a = addr;
	} else if (!(a = find_free(addr & ~(PAGE - 1), len)))
		return -LENOMEM;
	/* mapped writable first, so a file's bytes can be copied in */
	if (map_pages(a, len, uprot | UC_PROT_WRITE)) return -LENOMEM;
	if (!(flags & 0x20)) {	/* a file: its bytes, copied (MAP_SHARED writes are not written back) */
		char buf[65536];
		uint32_t done = 0;
		while (done < len) {
			ssize_t n = pread(fd, buf, len - done < sizeof buf ? len - done : sizeof buf, (off_t)(off + done));
			if (n < 0) { int32_t e = herr(); unmap_pages(a, len); return e; }
			if (n == 0) break;
			wr(a + done, buf, n);
			done += n;
		}
	}
	if (!(uprot & UC_PROT_WRITE)) {
		uc_mem_protect(uc, a, len, uprot);
		for (uint32_t p = a / PAGE; p < (a + (uint64_t)len) / PAGE; p++) pagemap[p] = 0x80 | uprot;
	}
	if (atrans) at_used();
	return (int32_t)a;
}

static int32_t sys_brk(uint32_t want)
{
	if (want <= brk_cur) {
		if (want >= brk_start) {
			unmap_pages(pg_up(want), pg_up(brk_cur) - pg_up(want));
			brk_cur = want;
			if (atrans) at_shrink();
		}
		return (int32_t)brk_cur;
	}
	uint32_t from = pg_up(brk_cur), to = pg_up(want);
	if (atrans && to > from && at_grow(to - AT_WIN)) return (int32_t)brk_cur;
	if (to > from) {
		if (!range_free(from, to - from) || map_pages(from, to - from, UC_PROT_READ | UC_PROT_WRITE))
			return (int32_t)brk_cur;
	}
	brk_cur = want;
	if (atrans) at_used();
	return (int32_t)brk_cur;
}

static int32_t sys_rw_iov(int write_, int fd, uint32_t iov, uint32_t cnt)
{
	if (cnt > 1024) return -LEINVAL;
	struct iovec v[1024];
	uint8_t *bufs[1024];
	size_t total = 0;
	for (uint32_t i = 0; i < cnt; i++) {
		uint32_t b = rd32(iov + 8 * i), n = rd32(iov + 8 * i + 4);
		bufs[i] = malloc(n ? n : 1);
		if (write_ && n && rd(b, bufs[i], n)) { for (uint32_t j = 0; j <= i; j++) free(bufs[j]); return -LEFAULT; }
		v[i].iov_base = bufs[i];
		v[i].iov_len = n;
		total += n;
	}
	ssize_t r = write_ ? writev(fd, v, (int)cnt) : readv(fd, v, (int)cnt);
	int32_t res = r < 0 ? herr() : (int32_t)r;
	if (!write_ && r > 0) {
		size_t left = (size_t)r;
		for (uint32_t i = 0; i < cnt && left; i++) {
			size_t n = v[i].iov_len < left ? v[i].iov_len : left;
			wr(rd32(iov + 8 * i), bufs[i], n);
			left -= n;
		}
	}
	for (uint32_t i = 0; i < cnt; i++) free(bufs[i]);
	(void)total;
	return res;
}

static int32_t do_stat(int dfd, uint32_t path, uint32_t buf, uint32_t lflags)
{
	struct stat st;
	char *p = rdstr(path);
	int r;
	if (!p) return -LEFAULT;
	if (!*p && (lflags & 0x1000)) r = fstat(dfd, &st);	/* AT_EMPTY_PATH */
	else r = fstatat(dfd, p, &st, atflags(lflags) & AT_SYMLINK_NOFOLLOW);
	free(p);
	return r < 0 ? herr() : put_stat64(buf, &st);
}

static int32_t put_timespec(uint32_t a, const struct timespec *ts, int t64)
{
	if (t64) {
		int64_t v[2] = { ts->tv_sec, ts->tv_nsec };
		return wr(a, v, 16) ? -LEFAULT : 0;
	}
	int32_t v[2] = { (int32_t)ts->tv_sec, (int32_t)ts->tv_nsec };
	return wr(a, v, 8) ? -LEFAULT : 0;
}

/* A time64 timespec's tv_nsec is a long and a padding word: the kernel
 * takes its low 32 bits (get_timespec64's compat mask). Returns 0,
 * -EFAULT or, as timespec64_valid, -EINVAL. */
static int32_t get_timespec(uint32_t a, struct timespec *ts, int t64)
{
	int f;
	if (t64) { int64_t v[2] = {0}; f = rd(a, v, 16); ts->tv_sec = v[0]; ts->tv_nsec = (int32_t)v[1]; }
	else { int32_t v[2] = {0}; f = rd(a, v, 8); ts->tv_sec = v[0]; ts->tv_nsec = v[1]; }
	if (f) return -LEFAULT;
	return ts->tv_sec < 0 || ts->tv_nsec < 0 || ts->tv_nsec >= 1000000000 ? -LEINVAL : 0;
}

/* ---- signal frames (arch/arm/kernel/signal.c) ----
 * sigframe: a ucontext at sp; rt_sigframe: a siginfo (128 bytes), then
 * the ucontext. ucontext: uc_flags, uc_link, uc_stack (12), sigcontext
 * (trap_no, error_code, oldmask, r0-r10, fp, ip, sp, lr, pc, cpsr,
 * fault_address: 84), uc_sigmask (8, padded to 128), uc_regspace (512). */
#define UC_SIZE 744u
#define UC_MC 20u
#define UC_MASK 104u
#define SIG_TRAMP 0xf00u	/* in the kuser page: sigreturn, rt_sigreturn (Thumb) */
static const uint8_t sig_tramp[8] = {
	0x77, 0x27, 0x00, 0xdf,	/* movs r7, #119; svc 0 */
	0xad, 0x27, 0x00, 0xdf,	/* movs r7, #173; svc 0 */
};
static const int sig_regs[17] = {
	UC_ARM_REG_R0, UC_ARM_REG_R1, UC_ARM_REG_R2, UC_ARM_REG_R3, UC_ARM_REG_R4, UC_ARM_REG_R5,
	UC_ARM_REG_R6, UC_ARM_REG_R7, UC_ARM_REG_R8, UC_ARM_REG_R9, UC_ARM_REG_R10, UC_ARM_REG_R11,
	UC_ARM_REG_R12, UC_ARM_REG_SP, UC_ARM_REG_LR, UC_ARM_REG_PC, UC_ARM_REG_CPSR,
};

static void put32(uint8_t *b, uint32_t v) { memcpy(b, &v, 4); }
static uint32_t get32(const uint8_t *b) { uint32_t v; memcpy(&v, b, 4); return v; }

/* at a system call's return: the first pending signal not blocked; its
 * handler's frame, or its default action */
static void sig_deliver(void)
{
	for (int l = 1; l < 65; l++)
		if (host_sig[l]) { host_sig[l] = 0; sig_pending |= 1ull << (l - 1); sig_code[l] = 0; }
	for (;;) {
		uint64_t ready = sig_pending & ~sig_mask;
		if (!ready) return;
		int l = __builtin_ctzll(ready) + 1;
		sig_pending &= ~(1ull << (l - 1));
		struct sigact *a = &sig_act[l];
		if (a->handler == 1) continue;
		if (a->handler == 0) {
			if (sig_default_ignored(l)) continue;
			stop(128 + l, l);
			return;
		}
		int rt = (a->flags & 4) != 0;	/* SA_SIGINFO */
		uint32_t size = UC_SIZE + (rt ? 128 : 8);
		uint32_t sp = (reg(UC_ARM_REG_SP) - size) & ~7u;
		uint8_t f[UC_SIZE + 128];
		memset(f, 0, sizeof f);
		uint8_t *uc_ = f + (rt ? 128 : 0);
		if (rt) {
			put32(f, (uint32_t)l);
			put32(f + 8, (uint32_t)sig_code[l]);
			put32(f + 12, (uint32_t)getpid());
			put32(f + 16, (uint32_t)getuid());
		}
		put32(uc_ + 12, 2);	/* uc_stack.ss_flags: SS_DISABLE */
		for (int i = 0; i < 17; i++) put32(uc_ + UC_MC + 12 + 4 * i, reg(sig_regs[i]));
		put32(uc_ + UC_MC + 8, (uint32_t)sig_mask);
		memcpy(uc_ + UC_MASK, &sig_mask, 8);
		if (wr(sp, f, size)) { stop(128 + 11, 11); return; }
		uint64_t m;
		memcpy(&m, a->mask, 8);
		sig_mask |= m;
		if (!(a->flags & 0x40000000)) sig_mask |= 1ull << (l - 1);	/* SA_NODEFER */
		sig_mask &= ~((1ull << 8) | (1ull << 18));
		uint32_t handler = a->handler;
		uint32_t lr = (a->flags & 0x04000000) ? a->restorer : KUSER + SIG_TRAMP + (rt ? 4 : 0) + 1;	/* SA_RESTORER */
		if (a->flags & 0x80000000) a->handler = 0;	/* SA_RESETHAND */
		uint32_t r0 = (uint32_t)l, r1 = rt ? sp : 0, r2 = rt ? sp + 128 : 0;
		uc_reg_write(uc, UC_ARM_REG_R0, &r0);
		uc_reg_write(uc, UC_ARM_REG_R1, &r1);
		uc_reg_write(uc, UC_ARM_REG_R2, &r2);
		uc_reg_write(uc, UC_ARM_REG_SP, &sp);
		uc_reg_write(uc, UC_ARM_REG_LR, &lr);
		uc_reg_write(uc, UC_ARM_REG_PC, &handler);	/* bit 0: Thumb */
		return;
	}
}

/* sigreturn, rt_sigreturn: the frame at sp back (r0 is the result) */
static int32_t sig_return(int rt)
{
	uint8_t uc_[UC_SIZE];
	uint32_t sp = reg(UC_ARM_REG_SP);
	if (rd(sp + (rt ? 128 : 0), uc_, UC_SIZE)) { stop(128 + 11, 11); return 0; }
	memcpy(&sig_mask, uc_ + UC_MASK, 8);
	sig_mask &= ~((1ull << 8) | (1ull << 18));
	uint32_t v[17];
	for (int i = 0; i < 17; i++) v[i] = get32(uc_ + UC_MC + 12 + 4 * i);
	uc_reg_write(uc, UC_ARM_REG_CPSR, &v[16]);
	for (int i = 1; i < 15; i++) uc_reg_write(uc, sig_regs[i], &v[i]);
	uint32_t pc = (v[15] & ~1u) | ((v[16] >> 5) & 1);	/* the T bit as PC's bit 0 */
	uc_reg_write(uc, UC_ARM_REG_PC, &pc);
	return (int32_t)v[0];
}

static int32_t syscall_(uint32_t nr, uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5)
{
	char *p, *q;
	int32_t r;
	switch (nr) {
	case 1:	/* exit: the thread; the last one ends the program */
		if (nlive > 1) {
			struct thr *t = &thr[cur];
			if (t->clear_tid) { wr32(t->clear_tid, 0); futex_wake(t->clear_tid, 1, ~0u); }	/* CHILD_CLEARTID */
			t->st = T_FREE, nlive--;
			blocked = 1, resched = 1;
			uc_emu_stop(uc);
			return 0;
		}
		/* fall through */
	case 248:	/* exit_group */
		stop(a0 & 0xff, 0);
		return 0;
	case 3: {	/* read */
		void *b = malloc(a2 ? a2 : 1);
		ssize_t n = read((int)a0, b, a2);
		r = n < 0 ? herr() : (int32_t)n;
		if (n > 0 && wr(a1, b, n)) r = -LEFAULT;
		free(b);
		return r;
	}
	case 4: {	/* write */
		void *b = malloc(a2 ? a2 : 1);
		if (a2 && rd(a1, b, a2)) { free(b); return -LEFAULT; }
		r = ret(write((int)a0, b, a2));
		free(b);
		return r;
	}
	case 180: case 181: {	/* pread64, pwrite64 (fd, buf, count, pad, lo, hi) */
		off_t off = (off_t)((uint64_t)a5 << 32 | a4);
		void *b = malloc(a2 ? a2 : 1);
		if (nr == 181) {
			if (a2 && rd(a1, b, a2)) { free(b); return -LEFAULT; }
			r = ret(pwrite((int)a0, b, a2, off));
		} else {
			ssize_t n = pread((int)a0, b, a2, off);
			r = n < 0 ? herr() : (int32_t)n;
			if (n > 0) wr(a1, b, n);
		}
		free(b);
		return r;
	}
	case 145: return sys_rw_iov(0, (int)a0, a1, a2);	/* readv */
	case 146: return sys_rw_iov(1, (int)a0, a1, a2);	/* writev */
	case 5: case 322: {	/* open, openat */
		int d = AT_FDCWD;
		if (nr == 322) { d = dirfd_((int32_t)a0); a0 = a1; a1 = a2; a2 = a3; }
		if (!(p = rdstr(a0))) return -LEFAULT;
		if (!strcmp(p, "/proc/self/exe")) { free(p); p = strdup(exe_path); }
		r = ret(openat(d, p, oflags(a1), (mode_t)a2));
		free(p);
		return r;
	}
	case 6: dir_close((int)a0); return ret(close((int)a0));
	case 217: return sys_getdents64((int)a0, a1, a2);	/* getdents64 */
	case 19: return ret(lseek((int)a0, (int32_t)a1, (int)a2));
	case 140: {	/* _llseek (fd, hi, lo, result*, whence) */
		off_t o = lseek((int)a0, (off_t)((uint64_t)a1 << 32 | a2), (int)a4);
		if (o < 0) return herr();
		uint64_t v = (uint64_t)o;
		return wr(a3, &v, 8) ? -LEFAULT : 0;
	}
	case 41: return ret(dup((int)a0));
	case 63: return ret(dup2((int)a0, (int)a1));
	case 358:	/* dup3 */
		r = ret(dup2((int)a0, (int)a1));
		if (r >= 0 && (a2 & 02000000)) fcntl(r, F_SETFD, FD_CLOEXEC);
		return r;
	case 55: case 221:	/* fcntl, fcntl64 */
		switch (a1) {
		case 0: return ret(fcntl((int)a0, F_DUPFD, (int)a2));
		case 1030: return ret(fcntl((int)a0, F_DUPFD_CLOEXEC, (int)a2));
		case 1: return ret(fcntl((int)a0, F_GETFD));
		case 2: return ret(fcntl((int)a0, F_SETFD, (int)a2));
		case 3: r = fcntl((int)a0, F_GETFL); return r < 0 ? herr() : (int32_t)loflags(r);
		case 4: return ret(fcntl((int)a0, F_SETFL, oflags(a2) & (O_APPEND | O_NONBLOCK)));
		default: return -LEINVAL;
		}
	case 54:	/* ioctl */
		if (a1 == 0x5413) {	/* TIOCGWINSZ */
			struct winsize w;
			if (ioctl((int)a0, TIOCGWINSZ, &w) < 0) return herr();
			return wr(a2, &w, sizeof w) ? -LEFAULT : 0;
		}
		switch (a1) {
		case 0x5401: return tty_get((int)a0, a2);	/* TCGETS */
		case 0x5402: return tty_set((int)a0, a2, TCSANOW);	/* TCSETS */
		case 0x5403: return tty_set((int)a0, a2, TCSADRAIN);	/* TCSETSW */
		case 0x5404: return tty_set((int)a0, a2, TCSAFLUSH);	/* TCSETSF */
		case 0x5409: return ret(a2 ? tcdrain((int)a0) : tcsendbreak((int)a0, 0));	/* TCSBRK */
		case 0x540b: return a2 > 2 ? -LEINVAL : ret(tcflush((int)a0, a2 == 0 ? TCIFLUSH : a2 == 1 ? TCOFLUSH : TCIOFLUSH));	/* TCFLSH */
		}
		return -LENOTTY;
	case 168: case 336: case 414: {	/* poll, ppoll, ppoll_time64 */
		uint32_t n = a1;
		int to = -1;
		if (n > 256) return -LEINVAL;
		struct pollfd f[256];
		for (uint32_t i = 0; i < n; i++) {
			uint8_t b[8];
			if (rd(a0 + 8 * i, b, 8)) return -LEFAULT;
			memcpy(&f[i].fd, b, 4);
			memcpy(&f[i].events, b + 4, 2);
			f[i].revents = 0;
		}
		if (nr == 168) to = (int32_t)a2;
		else if (a2) {
			struct timespec ts;
			if ((r = get_timespec(a2, &ts, nr == 414))) return r;
			to = ts.tv_sec > 2000000 ? 2000000000 : (int)(ts.tv_sec * 1000 + ts.tv_nsec / 1000000);
		}
		r = ret(poll(f, n, to));
		for (uint32_t i = 0; i < n; i++) wr(a0 + 8 * i + 6, &f[i].revents, 2);
		return r;
	}
	case 195: case 196:	/* stat64, lstat64 */
		return do_stat(AT_FDCWD, a0, a1, nr == 196 ? 0x100 : 0);
	case 197: {	/* fstat64 */
		struct stat st;
		if (fstat((int)a0, &st) < 0) return herr();
		return put_stat64(a1, &st);
	}
	case 327: return do_stat(dirfd_((int32_t)a0), a1, a2, a3);	/* fstatat64 */
	case 266: case 267: {	/* statfs64 (path, size, buf), fstatfs64 (fd, size, buf) */
		struct statvfs s;
		int r;
		if (nr == 267) r = fstatvfs((int)a0, &s);
		else {
			char *p = rdstr(a0);
			if (!p) return -LEFAULT;
			r = statvfs(p, &s);
			free(p);
		}
		return put_statfs64(r, a1, a2, &s);
	}
	case 397: {	/* statx (dfd, path, flags, mask, buf): mode, size, blocks */
		struct stat st;
		char *p = rdstr(a1);
		int r;
		if (!p) return -LEFAULT;
		if (!*p && (a2 & 0x1000)) r = fstat((int)a0, &st);
		else r = fstatat(dirfd_((int32_t)a0), p, &st, atflags(a2) & AT_SYMLINK_NOFOLLOW);
		free(p);
		if (r < 0) return herr();
		uint8_t x[256] = {0};
		uint32_t m = 0x603; uint16_t mode = (uint16_t)st.st_mode; uint64_t sz = (uint64_t)st.st_size, bl = (uint64_t)st.st_blocks;
		memcpy(x, &m, 4); memcpy(x + 28, &mode, 2); memcpy(x + 40, &sz, 8); memcpy(x + 48, &bl, 8);
		return wr(a4, x, 256) ? -LEFAULT : 0;
	}
	case 10: case 40:	/* unlink, rmdir */
		if (!(p = rdstr(a0))) return -LEFAULT;
		r = ret(nr == 10 ? unlink(p) : rmdir(p));
		free(p);
		return r;
	case 328:	/* unlinkat */
		if (!(p = rdstr(a1))) return -LEFAULT;
		r = ret(unlinkat(dirfd_((int32_t)a0), p, atflags(a2)));
		free(p);
		return r;
	case 39: case 323:	/* mkdir, mkdirat */
		if (nr == 323) { if (!(p = rdstr(a1))) return -LEFAULT; r = ret(mkdirat(dirfd_((int32_t)a0), p, (mode_t)a2)); }
		else { if (!(p = rdstr(a0))) return -LEFAULT; r = ret(mkdir(p, (mode_t)a1)); }
		free(p);
		return r;
	case 38: case 329: case 382:	/* rename, renameat, renameat2 */
		if (nr == 38) { p = rdstr(a0); q = rdstr(a1); a0 = (uint32_t)-100; a2 = (uint32_t)-100; }
		else { p = rdstr(a1); q = rdstr(a3); }
		if (nr == 382 && a4) { free(p); free(q); return -LEINVAL; }
		r = p && q ? ret(renameat(dirfd_((int32_t)a0), p, dirfd_((int32_t)a2), q)) : -LEFAULT;
		free(p); free(q);
		return r;
	case 33: case 334: case 439:	/* access, faccessat, faccessat2 */
		if (nr == 33) { if (!(p = rdstr(a0))) return -LEFAULT; r = ret(access(p, (int)a1)); }
		else { if (!(p = rdstr(a1))) return -LEFAULT; r = ret(faccessat(dirfd_((int32_t)a0), p, (int)a2, 0)); }
		free(p);
		return r;
	case 12:	/* chdir */
		if (!(p = rdstr(a0))) return -LEFAULT;
		r = ret(chdir(p));
		free(p);
		return r;
	case 133: return ret(fchdir((int)a0));
	case 183: {	/* getcwd: the length, NUL included */
		char b[4096];
		if (!getcwd(b, sizeof b)) return herr();
		size_t n = strlen(b) + 1;
		if (n > a1) return -LERANGE;
		return wr(a0, b, n) ? -LEFAULT : (int32_t)n;
	}
	case 85: case 332: {	/* readlink, readlinkat */
		uint32_t path = nr == 85 ? a0 : a1, buf = nr == 85 ? a1 : a2, sz = nr == 85 ? a2 : a3;
		int d = nr == 85 ? AT_FDCWD : dirfd_((int32_t)a0);
		char b[4096];
		ssize_t n;
		if (!(p = rdstr(path))) return -LEFAULT;
		if (!strcmp(p, "/proc/self/exe")) { n = (ssize_t)strlen(exe_path); memcpy(b, exe_path, n); }
#ifdef F_GETPATH
		else if (!strncmp(p, "/proc/self/fd/", 14)) {	/* the fd's path, as Linux's */
			int f = atoi(p + 14);
			n = fcntl(f, F_GETPATH, b) < 0 ? -1 : (ssize_t)strlen(b);
		}
#endif
		else n = readlinkat(d, p, b, sizeof b);
		free(p);
		if (n < 0) return herr();
		if ((size_t)n > sz) n = sz;
		return wr(buf, b, n) ? -LEFAULT : (int32_t)n;
	}
	case 194: {	/* ftruncate64 (fd, pad, lo, hi) */
		return ret(ftruncate((int)a0, (off_t)((uint64_t)a3 << 32 | a2)));
	}
	case 118: case 148: return ret(fsync((int)a0));	/* fsync, fdatasync */
	case 42: case 359: {	/* pipe, pipe2 */
		int f[2];
		if (pipe(f) < 0) return herr();
		if (nr == 359 && (a1 & 02000000)) { fcntl(f[0], F_SETFD, FD_CLOEXEC); fcntl(f[1], F_SETFD, FD_CLOEXEC); }
		int32_t v[2] = { f[0], f[1] };
		return wr(a0, v, 8) ? -LEFAULT : 0;
	}
	case 60: return (int32_t)umask((mode_t)a0);
	case 45: return sys_brk(a0);
	case 192: return sys_mmap(a0, a1, a2, a3, (int32_t)a4, (uint64_t)a5 * PAGE);	/* mmap2 */
	case 91:	/* munmap */
		if (a0 % PAGE) return -LEINVAL;
		unmap_pages(a0, pg_up(a1));
		if (atrans) at_shrink();
		return 0;
	case 125: {	/* mprotect */
		if (a0 % PAGE) return -LEINVAL;
		uint32_t len = pg_up(a1);
		int uprot = (a2 & 1 ? UC_PROT_READ : 0) | (a2 & 2 ? UC_PROT_WRITE : 0) | (a2 & 4 ? UC_PROT_EXEC : 0);
		for (uint32_t pg = a0 / PAGE; pg < (a0 + (uint64_t)len) / PAGE; pg++)
			if (!pagemap[pg]) return -LENOMEM;
		if (len && uc_mem_protect(uc, a0, len, uprot) != UC_ERR_OK) return -LENOMEM;
		for (uint32_t pg = a0 / PAGE; pg < (a0 + (uint64_t)len) / PAGE; pg++) pagemap[pg] = 0x80 | uprot;
		return 0;
	}
	case 163: return -LENOMEM;	/* mremap: musl's pthread_getattr_np probes with it */
	case 220: return 0;	/* madvise */
	case 0xf0005:	/* set_tls */
		tls_value = a0;
		uc_reg_write(uc, UC_ARM_REG_C13_C0_3, &tls_value);
		wr32(KUSER + 0xff0, tls_value);
		return 0;
	case 0xf0006: return (int32_t)tls_value;	/* get_tls (no TPIDRURO on ARMv7-M) */
	case 0xf0002: return 0;	/* cacheflush */
	case 256: thr[cur].clear_tid = a0; return (int32_t)thr[cur].tid;	/* set_tid_address */
	case 224: return (int32_t)thr[cur].tid;	/* gettid */
	case 338: return 0;	/* set_robust_list (no robust futexes) */
	case 172:	/* prctl: a thread's name is accepted, not kept */
		if (a0 == 15) return 0;	/* PR_SET_NAME */
		if (a0 == 16) return wr(a1, "armrun\0", 7) ? -LEFAULT : 0;	/* PR_GET_NAME */
		return -LEINVAL;
	case 20: return getpid();
	case 64: return getppid();
	case 199: case 201: return getuid();
	case 200: case 202: return getgid();
	case 174: {	/* rt_sigaction (sig, act, oact, sigsetsize) */
		if (a0 < 1 || a0 > 64) return -LEINVAL;
		if (a1 && (a0 == 9 || a0 == 19)) return -LEINVAL;
		struct sigact *sa = &sig_act[a0], n;
		if (a1 && rd(a1, &n, sizeof n)) return -LEFAULT;
		if (a2 && wr(a2, sa, sizeof *sa)) return -LEFAULT;
		if (a1) {
			*sa = n;
			int hs = hsig((int)a0);
			/* the host's action: SIG_IGN (SIGPIPE: EPIPE instead of
			 * death), or catch it for the handler; not a fault (they
			 * are armrun's own) nor -t's SIGALRM */
			if (hs && hs != SIGSEGV && hs != SIGBUS && hs != SIGILL && hs != SIGFPE && hs != SIGTRAP && !(hs == SIGALRM && alarm_on)) {
				struct sigaction ha;
				memset(&ha, 0, sizeof ha);
				sigemptyset(&ha.sa_mask);
				ha.sa_handler = n.handler == 0 ? host_dfl(hs) : n.handler == 1 ? SIG_IGN : on_host_sig;
				if (n.flags & 0x10000000) ha.sa_flags = SA_RESTART;
				sigaction(hs, &ha, NULL);
			}
			if (n.handler == 1) sig_pending &= ~(1ull << (a0 - 1));
		}
		return 0;
	}
	case 175: {	/* rt_sigprocmask (how, set, oset, sigsetsize) */
		uint64_t m;
		if (a1 && rd(a1, &m, 8)) return -LEFAULT;
		if (a2 && wr(a2, &sig_mask, 8)) return -LEFAULT;
		if (a1) {
			if (a0 == 0) sig_mask |= m;	/* SIG_BLOCK */
			else if (a0 == 1) sig_mask &= ~m;	/* SIG_UNBLOCK */
			else if (a0 == 2) sig_mask = m;	/* SIG_SETMASK */
			else return -LEINVAL;
			sig_mask &= ~((1ull << 8) | (1ull << 18));	/* never SIGKILL, SIGSTOP */
		}
		return 0;
	}
	case 176: {	/* rt_sigpending */
		uint64_t m = sig_pending & sig_mask;
		return wr(a0, &m, 8) ? -LEFAULT : 0;
	}
	case 119: case 173:	/* sigreturn, rt_sigreturn */
		return sig_return(nr == 173);
	case 186: if (a1) { uint32_t z[3] = {0, 2 /* SS_DISABLE */, 0}; wr(a1, z, 12); } return 0;	/* sigaltstack */
	case 37:	/* kill: another process is the host's */
		if ((int32_t)a0 != getpid() && a0 != 0) {
			int hs = a1 ? hsig((int)a1) : 0;
			if (a1 && !hs) return -LEINVAL;
			return ret(kill((pid_t)(int32_t)a0, hs));
		}
		if (a1 > 64) return -LEINVAL;
		if (a1) kill_self((int)a1, 0);
		return 0;
	case 238: case 268: {	/* tkill, tgkill: a thread's (pending for the process) */
		uint32_t tid = nr == 268 ? a1 : a0;
		int k = 0;
		for (int i = 0; i < NTHR; i++) k |= thr[i].st != T_FREE && thr[i].tid == tid;
		if (!k) return -3;	/* ESRCH */
		if ((nr == 268 ? a2 : a1) > 64) return -LEINVAL;
		kill_self((int)(nr == 268 ? a2 : a1), -6);
		return 0;
	}
	case 240: case 422: {	/* futex, futex_time64 (FUTEX_PRIVATE_FLAG ignored) */
		uint32_t op = a1 & 0x7f;
		if (op == 0 || op == 9) {	/* WAIT, WAIT_BITSET */
			if (op == 9 && !a5) return -LEINVAL;
			int64_t dl = 0;
			if (a3) {	/* WAIT: relative; WAIT_BITSET: absolute, CLOCK_REALTIME with flag 256 */
				struct timespec ts;
				if ((r = get_timespec(a3, &ts, nr == 422))) return r;
				dl = (int64_t)ts.tv_sec * 1000000000 + ts.tv_nsec;
				if (op == 0) dl += now_ns(CLOCK_MONOTONIC);
				else if (a1 & 256) dl += now_ns(CLOCK_MONOTONIC) - now_ns(CLOCK_REALTIME);
				if (dl <= 0) dl = 1;
			}
			if (rd32(a0) != a2) return -11;	/* EAGAIN */
			return thr_block(T_FUTEX, a0, op == 9 ? a5 : ~0u, dl);
		}
		if (op == 1 || op == 10)	/* WAKE, WAKE_BITSET */
			return futex_wake(a0, a2, op == 10 ? a5 : ~0u);
		if (op == 3 || op == 4) {	/* REQUEUE, CMP_REQUEUE: a3 is val2, the count to move */
			if (op == 4 && rd32(a0) != a5) return -11;
			int32_t n = futex_wake(a0, a2, ~0u);
			for (uint32_t m = 0; m < a3; m++) {
				int k = -1;
				for (int i = 0; i < NTHR; i++)
					if (thr[i].st == T_FUTEX && thr[i].faddr == a0 && (k < 0 || thr[i].seq < thr[k].seq)) k = i;
				if (k < 0) break;
				thr[k].faddr = a4, n++;
			}
			return n;
		}
		return 0;
	}
	case 263: case 403: {	/* clock_gettime, clock_gettime64 */
		struct timespec ts;
		clockid_t c = hclock(a0);
		if (c == (clockid_t)-1) return -LEINVAL;
		if (clock_gettime(c, &ts) < 0) return herr();
		return put_timespec(a1, &ts, nr == 403);
	}
	case 264: case 406: {	/* clock_getres, clock_getres_time64 */
		struct timespec ts;
		clockid_t c = hclock(a0);
		if (c == (clockid_t)-1) return -LEINVAL;
		if (clock_getres(c, &ts) < 0) return herr();
		return a1 ? put_timespec(a1, &ts, nr == 406) : 0;
	}
	case 78: {	/* gettimeofday */
		struct timeval tv;
		gettimeofday(&tv, NULL);
		int32_t v[2] = { (int32_t)tv.tv_sec, (int32_t)tv.tv_usec };
		return a0 && wr(a0, v, 8) ? -LEFAULT : 0;
	}
	case 162: case 265: case 407: {	/* nanosleep, clock_nanosleep(_time64) */
		struct timespec ts;
		uint32_t t = nr == 162 ? a0 : a2;
		if ((r = get_timespec(t, &ts, nr == 407))) return r;
		if (nr != 162 && (a1 & 1)) {	/* TIMER_ABSTIME */
			struct timespec now;
			clock_gettime(hclock(a0), &now);
			ts.tv_sec -= now.tv_sec; ts.tv_nsec -= now.tv_nsec;
			if (ts.tv_nsec < 0) { ts.tv_nsec += 1000000000; ts.tv_sec--; }
			if (ts.tv_sec < 0) return 0;
		}
		if (nlive > 1)	/* another thread runs meanwhile */
			return thr_block(T_SLEEP, 0, 0, now_ns(CLOCK_MONOTONIC) + (int64_t)ts.tv_sec * 1000000000 + ts.tv_nsec);
		return ret(nanosleep(&ts, NULL));
	}
	case 384: {	/* getrandom */
		uint8_t *b = malloc(a1 ? a1 : 1);
		arc4random_buf(b, a1);
		r = wr(a0, b, a1) ? -LEFAULT : (int32_t)a1;
		free(b);
		return r;
	}
	case 122: {	/* uname */
		char u[6][65] = { "Linux", "armrun", "6.6.0", "#1", "armv7l", "(none)" };
		return wr(a0, u, sizeof u) ? -LEFAULT : 0;
	}
	case 191: case 369: {	/* ugetrlimit, prlimit64 */
		uint32_t res = nr == 191 ? a0 : a1, out = nr == 191 ? a1 : a3;
		if (nr == 369 && a0 && a0 != (uint32_t)getpid()) return -3;	/* ESRCH */
		if (!out) return 0;
		uint64_t cur = ~0ull, max = ~0ull;
		if (res == 3) cur = STACK_SIZE;	/* RLIMIT_STACK */
		if (res == 7) cur = max = 1024;	/* RLIMIT_NOFILE */
		if (nr == 191) { uint32_t v[2] = { (uint32_t)(cur > 0xffffffffu ? ~0u : cur), (uint32_t)(max > 0xffffffffu ? ~0u : max) }; return wr(out, v, 8) ? -LEFAULT : 0; }
		uint64_t v[2] = { cur, max };
		return wr(out, v, 16) ? -LEFAULT : 0;
	}
	case 242: {	/* sched_getaffinity: one CPU */
		if (a1 < 4) return -LEINVAL;
		uint8_t *b = calloc(1, a1);
		b[0] = 1;
		r = wr(a2, b, a1) ? -LEFAULT : (int32_t)(a1 < 128 ? a1 : 128);
		free(b);
		return r;
	}
	case 158:	/* sched_yield */
		if (nlive > 1) { resched = 1; uc_emu_stop(uc); }
		return 0;
	case 120:	/* clone (flags, stack, ptid, tls, ctid) */
		if (a0 & 0x10000) {	/* CLONE_THREAD: a green thread, its parent runs on */
			int n = 0;
			while (n < NTHR && thr[n].st != T_FREE) n++;
			if (n == NTHR) return -11;	/* EAGAIN */
			struct thr *t = &thr[n];
			if (!t->ctx && uc_context_alloc(uc, &t->ctx) != UC_ERR_OK) return -LENOMEM;
			uc_context_save(uc, t->ctx);	/* at the svc's return */
			uint32_t z = 0;
			uc_context_reg_write(t->ctx, UC_ARM_REG_R0, &z);
			if (a1) uc_context_reg_write(t->ctx, UC_ARM_REG_SP, &a1);
			t->st = T_RUN, t->tid = next_tid++, t->deadline = 0, t->mask = sig_mask;
			t->tls = (a0 & 0x80000) ? a3 : tls_value;	/* CLONE_SETTLS */
			t->clear_tid = (a0 & 0x200000) ? a4 : 0;	/* CLONE_CHILD_CLEARTID */
			if (a0 & 0x100000) wr32(a2, t->tid);	/* CLONE_PARENT_SETTID */
			if (a0 & 0x1000000) wr32(a4, t->tid);	/* CLONE_CHILD_SETTID */
			if (nlive++ == 1 && !resched) { resched = 2; uc_emu_stop(uc); }	/* the time slice on */
			return (int32_t)t->tid;
		}
		if (!(a0 & 0x4000) && (a0 & 0xff) != 17)	/* not vfork or fork */
			return -LENOSYS;
		/* fall through */
	case 2: case 190: {	/* fork, vfork: a host fork (CLONE_VM's sharing is not kept) */
		fflush(NULL);
		pid_t pid = fork();
		if (pid < 0) return herr();
		if (pid == 0 && nr == 120 && a1) uc_reg_write(uc, UC_ARM_REG_SP, &a1);
		if (pid == 0) {	/* the calling thread only */
			for (int i = 0; i < NTHR; i++) if (i != cur) thr[i].st = T_FREE;
			nlive = 1;
		}
		return pid;
	}
	case 11: {	/* execve */
		if (!(p = rdstr(a0))) return -LEFAULT;
		char **av = calloc(1026, sizeof *av), **ev = calloc(4096, sizeof *ev);
		int n = 0, m = 0;
		/* an Arm ELF file runs under armrun: argv[0] stays the program's */
		uint8_t hdr[20] = {0};
		int fd = open(p, O_RDONLY);
		if (fd >= 0) { if (read(fd, hdr, sizeof hdr) < 0) memset(hdr, 0, sizeof hdr); close(fd); }
		int arm = !memcmp(hdr, "\177ELF", 4) && hdr[18] == 40;
		static char self[4096];
		if (arm) {
#ifdef __APPLE__
			uint32_t sz = sizeof self;
			if (_NSGetExecutablePath(self, &sz)) strcpy(self, "armrun");
#else
			ssize_t sl = readlink("/proc/self/exe", self, sizeof self - 1);
			self[sl > 0 ? sl : 0] = 0;
			if (sl <= 0) strcpy(self, "armrun");
#endif
			av[n++] = self;
			av[n++] = "-0";
			av[n++] = a1 ? rdstr(rd32(a1)) : p;
			if (!av[n - 1]) av[n - 1] = p;
			av[n++] = "--";
			av[n++] = p;
			if (a1) a1 += 4;	/* argv[0] was given with -0 */
		}
		for (uint32_t q2; a1 && n < 1024 && (q2 = rd32(a1)); a1 += 4) av[n++] = rdstr(q2);
		for (uint32_t q2; a2 && m < 4095 && (q2 = rd32(a2)); a2 += 4) ev[m++] = rdstr(q2);
		fflush(NULL);
		execve(arm ? self : p, av, ev);
		r = herr();
		free(p);	/* (the strings leak: execve failing is rare) */
		free(av); free(ev);
		return r;
	}
	case 77: {	/* getrusage: the host process's (armrun's, as qemu-arm gives qemu's) */
		struct rusage u;
		if (getrusage((int32_t)a0 == -1 ? RUSAGE_CHILDREN : RUSAGE_SELF, &u) < 0) return herr();
		uint32_t b[18] = { (uint32_t)u.ru_utime.tv_sec, (uint32_t)u.ru_utime.tv_usec,
			(uint32_t)u.ru_stime.tv_sec, (uint32_t)u.ru_stime.tv_usec,
#ifdef __APPLE__
			(uint32_t)(u.ru_maxrss / 1024),	/* bytes here, KiB on Linux */
#else
			(uint32_t)u.ru_maxrss,
#endif
			0, 0, 0, (uint32_t)u.ru_minflt, (uint32_t)u.ru_majflt, 0, 0, 0, 0, 0, 0,
			(uint32_t)u.ru_nvcsw, (uint32_t)u.ru_nivcsw };
		if (atrans && (int32_t)a0 != -1) b[4] = (at_text + at_hi) / 1024;	/* the board's RSS high-water */
		return wr(a1, b, sizeof b) ? -LEFAULT : 0;
	}
	case 280: {	/* waitid (idtype, id, siginfo*, options, rusage*) */
		idtype_t t = a0 == 1 ? P_PID : a0 == 2 ? P_PGID : P_ALL;
		int o = (a3 & 1 ? WNOHANG : 0) | (a3 & 2 ? WSTOPPED : 0) | (a3 & 4 ? WEXITED : 0) |
			(a3 & 8 ? WCONTINUED : 0) | (a3 & 0x1000000 ? WNOWAIT : 0);
		siginfo_t si;
		memset(&si, 0, sizeof si);
		if (waitid(t, (id_t)a1, &si, o) < 0) return herr();
		if (a2) {	/* Linux's siginfo_t: 128 bytes, SIGCHLD's fields */
			uint32_t b[32] = {0};
			if (si.si_pid) {
				int st = si.si_status;
				if (si.si_code != CLD_EXITED) st = lsig(st);
				b[0] = 17; b[2] = (uint32_t)si.si_code; b[3] = (uint32_t)si.si_pid;
				b[4] = (uint32_t)si.si_uid; b[5] = (uint32_t)st;
			}
			if (wr(a2, b, sizeof b)) return -LEFAULT;
		}
		if (a4) { uint8_t z[72] = {0}; wr(a4, z, sizeof z); }
		return 0;
	}
	case 114: {	/* wait4 (pid, status*, options, rusage*) */
		int st = 0;
		pid_t w = wait4((pid_t)(int32_t)a0, &st, (int)(a2 & 3), NULL);	/* WNOHANG, WUNTRACED */
		if (w < 0) return herr();
		/* the encoding agrees; the signal numbers are Linux's */
		if (WIFSIGNALED(st)) st = (st & ~0x7f) | lsig(WTERMSIG(st));
		else if (WIFSTOPPED(st)) st = (lsig(WSTOPSIG(st)) << 8) | 0x7f;
		if (a1 && wr32(a1, (uint32_t)st)) return -LEFAULT;
		if (a3) { uint8_t z[72] = {0}; wr(a3, z, sizeof z); }
		return w;
	}
	default:
		fprintf(stderr, "armrun: unsupported syscall %u\n", nr);
		return -LENOSYS;
	}
}

static void on_intr(uc_engine *u, uint32_t intno, void *ud)
{
	(void)u; (void)ud;
	if (intno == 2) {	/* EXCP_SWI */
		uint32_t nr = reg(UC_ARM_REG_R7);
		uint32_t a[6] = { reg(UC_ARM_REG_R0), reg(UC_ARM_REG_R1), reg(UC_ARM_REG_R2),
				  reg(UC_ARM_REG_R3), reg(UC_ARM_REG_R4), reg(UC_ARM_REG_R5) };
		int32_t r = syscall_(nr, a[0], a[1], a[2], a[3], a[4], a[5]);
		if (strace)
			fprintf(stderr, "armrun: syscall %u(%#x, %#x, %#x, %#x, %#x, %#x) = %d\n",
				nr, a[0], a[1], a[2], a[3], a[4], a[5], r);
		/* (a blocked thread's result is written when it wakes) */
		if (exit_status < 0 && !blocked) uc_reg_write(uc, UC_ARM_REG_R0, &r);
		if (exit_status < 0 && !blocked) sig_deliver();
		blocked = 0;
		return;
	}
	if (strace) fprintf(stderr, "armrun: exception %u at %#x\n", intno, reg(UC_ARM_REG_PC));
	switch (intno) {
	case 1: fault_sig(4); break;	/* EXCP_UDEF: SIGILL */
	case 7: fault_sig(5); break;	/* EXCP_BKPT: SIGTRAP */
	default: fault_sig(11); break;	/* aborts: SIGSEGV */
	}
	if (exit_status < 0) stop(128 + 11, 11);	/* a fault the program ignores: no handlers here */
}

/* ---- loading ---- */

/* The kuser helpers, 0xffff0f60..0xffff0fff, as the kernel's (Arm code,
 * one CPU), assembled with arm-none-eabi-as:
 *   0xf60 __kuser_cmpxchg64: push {r4-r7}; ldrd r4, r5, [r0]; ldrd r6, r7, [r2];
 *         eors r3, r4, r6; eorseq r3, r5, r7; ldrdeq r4, r5, [r1];
 *         strdeq r4, r5, [r2]; rsbs r0, r3, #0; pop {r4-r7}; bx lr
 *   0xfa0 __kuser_memory_barrier: bx lr
 *   0xfc0 __kuser_cmpxchg: ldr r3, [r2]; subs r3, r3, r0; streq r1, [r2];
 *         rsbs r0, r3, #0; bx lr
 *   0xfe0 __kuser_get_tls: ldr r0, [pc, #8] (the word at 0xff0, set_tls's); bx lr
 *   0xffc __kuser_helper_version: 5 */
static const uint8_t kuser_page[160] = {
	0xf0, 0x00, 0x2d, 0xe9, 0xd0, 0x40, 0xc0, 0xe1, 0xd0, 0x60, 0xc2, 0xe1,
	0x06, 0x30, 0x34, 0xe0, 0x07, 0x30, 0x35, 0x00, 0xd0, 0x40, 0xc1, 0x01,
	0xf0, 0x40, 0xc2, 0x01, 0x00, 0x00, 0x73, 0xe2, 0xf0, 0x00, 0xbd, 0xe8,
	0x1e, 0xff, 0x2f, 0xe1, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
	0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
	0x00, 0x00, 0x00, 0x00, 0x1e, 0xff, 0x2f, 0xe1, 0x00, 0x00, 0x00, 0x00,
	0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
	0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
	0x00, 0x30, 0x92, 0xe5, 0x00, 0x30, 0x53, 0xe0, 0x00, 0x10, 0x82, 0x05,
	0x00, 0x00, 0x73, 0xe2, 0x1e, 0xff, 0x2f, 0xe1, 0x00, 0x00, 0x00, 0x00,
	0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x9f, 0xe5,
	0x1e, 0xff, 0x2f, 0xe1, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
	0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
	0x05, 0x00, 0x00, 0x00,
};

typedef struct { uint32_t type, offset, vaddr, paddr, filesz, memsz, flags, align; } Phdr;

static uint32_t load_elf(const char *path, uint32_t *phdr_addr, uint32_t *phnum)
{
	FILE *f = fopen(path, "rb");
	if (!f) die("%s: %s", path, strerror(errno));
	fseek(f, 0, SEEK_END);
	long size = ftell(f);
	fseek(f, 0, SEEK_SET);
	uint8_t *img = malloc(size);
	if (fread(img, 1, size, f) != (size_t)size) die("%s: short read", path);
	fclose(f);
	if (size < 52 || memcmp(img, "\177ELF", 4) || img[4] != 1 || img[5] != 1)
		die("%s: not a 32-bit little-endian ELF file", path);
	uint16_t type, machine, phentsize, n;
	uint32_t entry, phoff;
	memcpy(&type, img + 16, 2); memcpy(&machine, img + 18, 2);
	memcpy(&entry, img + 24, 4); memcpy(&phoff, img + 28, 4);
	memcpy(&phentsize, img + 42, 2); memcpy(&n, img + 44, 2);
	if (machine != 40) die("%s: not an Arm program", path);
	if (type != 2 && type != 3) die("%s: not an executable", path);
	if ((uint64_t)phoff + (uint64_t)n * phentsize > (uint64_t)size || phentsize < sizeof(Phdr))
		die("%s: bad program headers", path);
	/* a static PIE (ET_DYN) is loaded at 0x10000: musl's rcrt1 relocates itself */
	uint32_t bias = type == 3 ? 0x10000 : 0;
	uint32_t hi = 0;
	*phdr_addr = 0;
	for (int pass = 0; pass < 2; pass++)
		for (unsigned i = 0; i < n; i++) {
			Phdr ph;
			memcpy(&ph, img + phoff + i * phentsize, sizeof ph);
			if (ph.type == 3) die("%s: dynamically linked (PT_INTERP); armrun runs static programs", path);
			if (ph.type == 6 && pass == 0) *phdr_addr = ph.vaddr + bias;	/* PT_PHDR */
			if (ph.type != 1) continue;
			uint32_t va = ph.vaddr + bias;
			uint32_t lo = va & ~(PAGE - 1), end = pg_up((uint64_t)va + ph.memsz);
			int prot = (ph.flags & 4 ? UC_PROT_READ : 0) | (ph.flags & 2 ? UC_PROT_WRITE : 0) | (ph.flags & 1 ? UC_PROT_EXEC : 0);
			if (pass == 0 && va >= AT_TEXT && va < AT_TEXT + AT_MAX && end - AT_TEXT > at_text) at_text = end - AT_TEXT;	/* -atrans: the text block, PAGE_ALIGN(thi - ATRANS_TEXT) */
			if (pass == 0) {	/* map, writable, page by page (segments may share a page) */
				for (uint32_t a = lo; a < end;) {
					if (pagemap[a / PAGE]) { a += PAGE; continue; }
					uint32_t b = a;
					while (b < end && !pagemap[b / PAGE]) b += PAGE;
					if (map_pages(a, b - a, UC_PROT_ALL)) die("%s: cannot map %#x", path, a);
					a = b;
				}
				if ((uint64_t)ph.offset + ph.filesz > (uint64_t)size) die("%s: segment past the file's end", path);
				wr(va, img + ph.offset, ph.filesz);
				if (ph.offset <= phoff && phoff + n * phentsize <= ph.offset + ph.filesz && !*phdr_addr)
					*phdr_addr = va + (phoff - ph.offset);
				if (end > hi) hi = end;
				if (!(va >= AT_TEXT && va < AT_TEXT + AT_MAX) && end > at_dhi) at_dhi = end;	/* -atrans: brk follows the data, not the text window */
				if (!(va >= AT_TEXT && va < AT_TEXT + AT_MAX) && lo < at_dlo) at_dlo = lo;
			} else {	/* the segments' permissions; a shared page gets the union */
				for (uint32_t a = lo; a < end; a += PAGE)
					pagemap[a / PAGE] = (pagemap[a / PAGE] & 0x40 ? pagemap[a / PAGE] : 0xc0) | prot;
			}
		}
	for (uint32_t p = 0; p < PAGES; p++)
		if (pagemap[p] & 0x40) {
			pagemap[p] &= ~0x40;
			uc_mem_protect(uc, (uint64_t)p * PAGE, PAGE, pagemap[p] & 7);
		}
	free(img);
	*phnum = n;
	brk_start = brk_cur = hi;
	return entry + bias;
}

static uint32_t setup_stack(int argc, char **argv, uint32_t phdr, uint32_t phnum, uint32_t entry)
{
	extern char **environ;
	if (map_pages(stack_top - stack_size, stack_size, UC_PROT_READ | UC_PROT_WRITE)) die("cannot map the stack");
	uint32_t sp = stack_top;
	int envc = 0;
	while (environ[envc]) envc++;
	uint32_t *argp = malloc(sizeof(uint32_t) * (argc + 1)), *envp = malloc(sizeof(uint32_t) * (envc + 1));
#define PUSH_STR(s) (sp -= strlen(s) + 1, wr(sp, (s), strlen(s) + 1), sp)
	uint32_t execfn = PUSH_STR(exe_path);
	for (int i = envc - 1; i >= 0; i--) envp[i] = PUSH_STR(environ[i]);
	for (int i = argc - 1; i >= 0; i--) argp[i] = PUSH_STR(argv[i]);
	uint32_t platform = PUSH_STR("v7l");
	uint8_t rnd[16];
	arc4random_buf(rnd, sizeof rnd);
	sp = (sp - 16) & ~15u;
	uint32_t random = sp;
	wr(sp, rnd, 16);
	uint32_t hwcap = 1 | 2 | 4 | 16 | 128 | (1 << 15) | (1 << 17) | (1 << 18);	/* SWP HALF THUMB FAST_MULT EDSP TLS IDIVA IDIVT */
	uint32_t aux[] = { 3, phdr, 4, 32, 5, phnum, 6, PAGE, 7, 0, 8, 0, 9, entry,
		11, getuid(), 12, geteuid(), 13, getgid(), 14, getegid(), 16, hwcap, 17, 100,
		15, platform, 23, 0, 25, random, 26, 0, 31, execfn, 0, 0 };
	uint32_t words = 1 + argc + 1 + envc + 1 + sizeof aux / 4;
	sp = (sp - words * 4) & ~15u;
	uint32_t a = sp;
	wr32(a, argc); a += 4;
	for (int i = 0; i < argc; i++, a += 4) wr32(a, argp[i]);
	wr32(a, 0); a += 4;
	for (int i = 0; i < envc; i++, a += 4) wr32(a, envp[i]);
	wr32(a, 0); a += 4;
	wr(a, aux, sizeof aux);
	free(argp); free(envp);
	return sp;
}

/* -hist: an open-addressing table of PC -> count. Unicorn's code hook
 * skips a Thumb IT block's instructions whose condition fails, which
 * qemu's -singlestep log counts (each is a block it runs): so an IT
 * instruction credits the instructions of its block, once, and their own
 * hooks (for those that do run) are not counted again. */
#define HBITS 20
static uint32_t *hist_pc;
static uint64_t *hist_n;
static uint8_t *hist_it;	/* the IT block's length, for an IT instruction */
static uint32_t hist_used;
static const char *hist_path;
static FILE *trace;	/* -trace: each PC as it runs, in qemu's -d exec format */
static uint32_t it_pc[4];
static int it_left;

static uint32_t hslot(uint32_t pc, uint32_t size)	/* pc's slot, made when new */
{
	uint32_t i = (pc * 2654435761u) >> (32 - HBITS);
	while (hist_it[i]) {	/* nonzero: the slot is taken */
		if (hist_pc[i] == pc) return i;
		i = (i + 1) & ((1u << HBITS) - 1);
	}
	if (++hist_used > (1u << HBITS) * 3 / 4) die("-hist: more than %u addresses", hist_used);
	hist_pc[i] = pc;
	uint16_t hw;
	/* IT: 0xbfXY with a nonzero mask Y; Thumb only, where size 2 is possible */
	if (size == 2 && !rd(pc, &hw, 2) && (hw & 0xff00) == 0xbf00 && (hw & 0xf))
		hist_it[i] = 4 - __builtin_ctz(hw & 0xf);
	else
		hist_it[i] = 0x80;	/* not an IT */
	return i;
}

static void count(uint32_t slot, uint32_t pc)
{
	hist_n[slot]++;
	if (trace) fprintf(trace, "Trace 0: 0 [0/%08x/0]\n", pc);
}

static void on_code(uc_engine *u, uint64_t addr, uint32_t size, void *ud)
{
	(void)u; (void)ud;
	uint32_t pc = (uint32_t)addr, i = hslot(pc, size);
	int credited = 0;
	if (it_left) {
		for (int k = 0; k < 4; k++)
			if (it_pc[k] == pc) { it_pc[k] = 1; credited = 1; break; }	/* 1: no Thumb PC is odd */
		if (!credited) it_left = 0;
	}
	if (!credited) count(i, pc);
	if (hist_it[i] & 0x80) return;
	uint32_t a = pc + 2;
	it_left = hist_it[i];
	for (int k = 0; k < 4; k++) {
		if (k >= it_left) { it_pc[k] = 1; continue; }
		uint16_t hw = 0;
		rd(a, &hw, 2);
		uint32_t sz = (hw >> 11) >= 0x1d ? 4 : 2;
		it_pc[k] = a;
		count(hslot(a, sz), a);
		a += sz;
	}
}

static void write_hist(void)
{
	FILE *f = fopen(hist_path, "w");
	if (!f) die("%s: %s", hist_path, strerror(errno));
	for (uint32_t i = 0; i < 1u << HBITS; i++)
		if (hist_n[i]) fprintf(f, "%08x %llu\n", hist_pc[i], (unsigned long long)hist_n[i]);
	fclose(f);
}

static void on_alarm(int s)
{
	(void)s;
	if (hist_path) write_hist();	/* as qemu's log: what ran until the timeout */
	if (trace) fflush(trace);
	tty_restore();
	_exit(124);
}

int main(int argc, char **argv)
{
	const char *argv0 = NULL;
	int timeout = 0, i = 1;
	for (; i < argc && argv[i][0] == '-'; i++) {
		if (!strcmp(argv[i], "-0") && i + 1 < argc) argv0 = argv[++i];
		else if (!strcmp(argv[i], "-t") && i + 1 < argc) timeout = atoi(argv[++i]);
		else if (!strcmp(argv[i], "-strace")) strace = 1;
		else if (!strcmp(argv[i], "-atrans")) atrans = 1;
		else if (!strcmp(argv[i], "-atrans8")) atrans = atrans8 = 1;
		else if (!strcmp(argv[i], "-hist") && i + 1 < argc) hist_path = argv[++i];
		else if (!strcmp(argv[i], "-trace") && i + 1 < argc) {
			if (!(trace = fopen(argv[++i], "w"))) die("%s: %s", argv[i], strerror(errno));
			setvbuf(trace, NULL, _IOFBF, 1 << 20);
		}
		else if (!strcmp(argv[i], "--")) { i++; break; }
		else die("usage: armrun [-0 ARGV0] [-t SECONDS] [-strace] [-atrans|-atrans8] [-hist FILE] [-trace FILE] EXE [ARG...]");
	}
	if (i >= argc) die("usage: armrun [-0 ARGV0] [-t SECONDS] [-strace] [-atrans|-atrans8] [-hist FILE] [-trace FILE] EXE [ARG...]");
	static char abs_exe[4096];
	exe_path = realpath(argv[i], abs_exe) ? abs_exe : argv[i];
	if (argv0) argv[i] = (char *)argv0;

	struct rlimit nocore = {0, 0};
	setrlimit(RLIMIT_CORE, &nocore);
	if (timeout > 0) { signal(SIGALRM, on_alarm); alarm(timeout); alarm_on = 1; }

	if (uc_open(UC_ARCH_ARM, UC_MODE_ARM, &uc) != UC_ERR_OK) die("uc_open failed");
	uc_ctl_set_cpu_model(uc, UC_CPU_ARM_MAX);
	if (map_pages(KUSER, PAGE, UC_PROT_READ | UC_PROT_EXEC)) die("cannot map the kuser page");
	wr(KUSER + 0xf60, kuser_page, sizeof kuser_page);
	wr(KUSER + SIG_TRAMP, sig_tramp, sizeof sig_tramp);

	uint32_t phdr, phnum;
	uint32_t entry = load_elf(exe_path, &phdr, &phnum);
	/* -atrans: an ATRANS program's block starts as its image plus 64 KiB */
	if (atrans && at_dhi > AT_WIN && at_dhi <= AT_WIN + AT_MAX) {
		brk_start = brk_cur = pg_up(at_dhi);	/* mm->start_brk = PAGE_ALIGN(hi), hi the data's end */
		at_size = at_hi = brk_start - AT_WIN + (64u << 10);	/* ATRANS_HEAP0 */
		at_need = brk_start - AT_WIN;
		/* the stack as the board has it: below the data, from the window's
		 * start (a->stack_top); an overflow faults there too */
		if (at_dlo > AT_WIN && at_dlo < at_dhi) stack_top = at_dlo, stack_size = at_dlo - AT_WIN;
	}
	else atrans = 0;
	uint32_t sp = setup_stack(argc - i, argv + i, phdr, phnum, entry);
	uc_reg_write(uc, UC_ARM_REG_SP, &sp);
	uint32_t zero = 0;
	uc_reg_write(uc, UC_ARM_REG_R0, &zero);	/* no atexit function (rtld_fini) */

	uc_hook h, hc;
	uc_hook_add(uc, &h, UC_HOOK_INTR, (void *)on_intr, NULL, 1, 0);
	if (hist_path || trace) {
		hist_pc = calloc(1u << HBITS, sizeof *hist_pc);
		hist_n = calloc(1u << HBITS, sizeof *hist_n);
		hist_it = calloc(1u << HBITS, 1);
		uc_hook_add(uc, &hc, UC_HOOK_CODE, (void *)on_code, NULL, 1, 0);
	}

	thr[0].st = T_RUN, thr[0].tid = (uint32_t)getpid();
	next_tid = thr[0].tid + 1;
	if (uc_context_alloc(uc, &thr[0].ctx) != UC_ERR_OK) die("uc_context_alloc failed");
	uint32_t pc = entry;
	for (;;) {
		size_t slice = nlive > 1 ? SLICE : 0;
		uc_err e = uc_emu_start(uc, pc, 0, 0, slice);
		if (exit_status >= 0) break;
		pc = reg(UC_ARM_REG_PC);
		uint32_t cpsr = reg(UC_ARM_REG_CPSR);
		if (e == UC_ERR_OK && (resched || (slice && pc))) {	/* a switch, or the slice's end */
			if (resched != 2 && !schedule()) {
				fprintf(stderr, "armrun: deadlock: every thread waits, none with a timeout\n");
				exit_status = 125;
				break;
			}
			resched = 0;
			pc = reg(UC_ARM_REG_PC) | ((reg(UC_ARM_REG_CPSR) >> 5) & 1);	/* Thumb: bit 0 */
			continue;
		}
		if (e == UC_ERR_INSN_INVALID) {	/* after a YIELD hint (Unicorn stops there as on an invalid one): sched_yield */
			uint32_t w = 0;
			uint16_t hw = 0;
			if ((cpsr & 0x20) ? !rd(pc - 2, &hw, 2) && hw == 0xbf10 : !rd(pc - 4, &w, 4) && (w & 0x0fffffffu) == 0x0320f001u) {
				if (nlive > 1) schedule();	/* (the yielding thread is runnable: never a deadlock) */
				pc = reg(UC_ARM_REG_PC) | ((reg(UC_ARM_REG_CPSR) >> 5) & 1);
				continue;
			}
		}
		if (e == UC_ERR_OK) {	/* stopped at address 0: a jump to null */
			if (strace) fprintf(stderr, "armrun: jump to %#x\n", pc);
			fault_sig(11);
			if (exit_status < 0) stop(139, 11);
			break;
		}
		if (strace) fprintf(stderr, "armrun: %s at pc %#x\n", uc_strerror(e), pc);
		switch (e) {
		case UC_ERR_INSN_INVALID: fault_sig(4); break;
		case UC_ERR_READ_UNALIGNED: case UC_ERR_WRITE_UNALIGNED: case UC_ERR_FETCH_UNALIGNED: fault_sig(7); break;
		default: fault_sig(11); break;
		}
		if (exit_status < 0) stop(128 + 11, 11);
		(void)cpsr;
		break;
	}
	/* a signal's end is exit status 128+N, as a shell reports it, and not
	 * a real death by signal: on macOS each SIGABRT, SIGSEGV or SIGILL
	 * would start ReportCrash, which writes a crash report (the fuzzer's
	 * panic=abort oracles abort by the thousand) */
	(void)exit_signal;
	if (hist_path) write_hist();
	if (trace) fclose(trace);
	if (atrans) {
		/* the stack's depth: from its top to the lowest word written non-zero
		 * (the pages start zeroed); argv, envp and auxv included */
		static uint32_t w[PAGE / 4];
		uint32_t deep = 0;
		for (uint32_t a = stack_top - stack_size; a < stack_top && !deep; a += PAGE) {
			if (uc_mem_read(uc, a, w, PAGE) != UC_ERR_OK) continue;
			for (uint32_t k = 0; k < PAGE / 4; k++)
				if (w[k]) { deep = stack_top - (a + k * 4); break; }
		}
		fprintf(stderr, "armrun: atrans: text %u KiB, block high-water %u KiB: peak %u KiB (grows %u, shrinks %u); stack %u KiB of %u; need %u KiB\n",
			at_text >> 10, at_hi >> 10, (at_text + at_hi) >> 10, at_grows, at_shrinks, (deep + 1023) >> 10, stack_size >> 10, (at_text + at_need) >> 10);
	}
	return exit_status;
}
