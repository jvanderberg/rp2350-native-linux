// SPDX-License-Identifier: MIT
/*
 * ntpsync: keep the clock set from NTP servers (an SNTP client, RFC 4330).
 *
 *   ntpsync [-q] [-v] [-i SECONDS] [-f FILE] [-p PIDFILE] [SERVER]...
 *
 * Sets the clock from the first SERVER that answers, at once and then every
 * SECONDS (3600 by default), and again on SIGHUP. Servers named in FILE
 * (/var/run/ntp.servers by default: the DHCP lease's NTP servers, written
 * by udhcpc's 60-ntp hook, which sends the SIGHUP) are asked first, then
 * the SERVERs (pool.ntp.org when none are given). While no server answers
 * (no network yet, or one without the Internet) it asks again after 15 s,
 * doubling up to SECONDS. -q sets the clock once and exits: 0 when it was
 * set, 1 when no server answered. -v reports each exchange on stderr.
 * -p writes the pid to PIDFILE once SIGHUP is handled, so that whoever
 * reads it there can't kill it with a SIGHUP that comes too early.
 *
 * An offset under 0.5 s is slewed out (adjtime), so that time never runs
 * backwards; a bigger one (the first sync after boot, from 1970) steps the
 * clock and is logged to the kernel log (dmesg; there is no syslogd), at
 * debug level so that it stays off the console. The board has no battery-backed clock,
 * so until the first sync after a boot the time is wrong.
 *
 * Busybox's ntpd would do the same as a resident busybox process (its
 * data, heap and stack); this is one small one, like watchd and mdnsd.
 */
#define _GNU_SOURCE /* ppoll */
#include <errno.h>
#include <fcntl.h>
#include <netdb.h>
#include <netinet/in.h>
#include <poll.h>
#include <stdarg.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

#define NTP_PORT "123"
#define NTP_UNIX_DELTA 2208988800u /* 1900-01-01 to 1970-01-01, in seconds */
#define MAXSRV 8
#define MAXADDR 3	   /* addresses tried per name */
#define REPLY_MS 2000	   /* wait for one reply */
#define RETRY_FIRST 15	   /* s, first retry after a failure */
#define SLEW_LIMIT 500000  /* us: smaller offsets are slewed */
#define DELAY_LIMIT 4000000 /* us: an exchange that took longer is not used */

static volatile sig_atomic_t hup;
static int verbose;

/* a line in the kernel log, and on stderr with -v (without the <N> level) */
static void logmsg(const char *fmt, ...)
{
	char line[160];
	va_list ap;
	int n, fd;

	va_start(ap, fmt);
	n = vsnprintf(line, sizeof(line), fmt, ap);
	va_end(ap);
	if (n < 0)
		return;
	if (n >= (int)sizeof(line))
		n = sizeof(line) - 1;
	fd = open("/dev/kmsg", O_WRONLY | O_CLOEXEC);
	if (fd >= 0) {
		write(fd, line, n);
		close(fd);
	}
	if (verbose)
		fputs(line[0] == '<' ? line + 3 : line, stderr);
}

static void on_hup(int sig)
{
	(void)sig;
	hup = 1;
}

/* microseconds since 1970 <-> NTP's 32.32 fixed point since 1900 */
static int64_t now_us(void)
{
	struct timespec ts;

	clock_gettime(CLOCK_REALTIME, &ts);
	return (int64_t)ts.tv_sec * 1000000 + ts.tv_nsec / 1000;
}

static void put_ntp(unsigned char *p, int64_t us)
{
	uint32_t s = (uint32_t)(us / 1000000 + NTP_UNIX_DELTA);
	uint32_t f = (uint32_t)(((uint64_t)(us % 1000000) << 32) / 1000000);
	int i;

	for (i = 0; i < 4; i++) {
		p[i] = (unsigned char)(s >> (24 - 8 * i));
		p[4 + i] = (unsigned char)(f >> (24 - 8 * i));
	}
}

static uint32_t get32(const unsigned char *p)
{
	return (uint32_t)p[0] << 24 | (uint32_t)p[1] << 16 | (uint32_t)p[2] << 8 | p[3];
}

static int64_t get_ntp(const unsigned char *p)
{
	uint32_t s = get32(p), f = get32(p + 4);
	/* NTP era 1 starts in 2036: a seconds count with the top bit clear is
	 * after that (RFC 4330 section 3) */
	int64_t unix_s = (int64_t)s - NTP_UNIX_DELTA + ((s & 0x80000000u) ? 0 : 0x100000000LL);

	return unix_s * 1000000 + (int64_t)(((uint64_t)f * 1000000) >> 32);
}

/* one exchange with one address: the clock's offset in *off (us) */
static int ask(const struct addrinfo *ai, int64_t *off, int64_t *delay, int *stratum)
{
	unsigned char req[48], rep[68];
	struct pollfd pfd;
	int64_t t1, t2, t3, t4, end;
	int fd, ok = -1;
	ssize_t n;

	fd = socket(ai->ai_family, SOCK_DGRAM, 0);
	if (fd < 0)
		return -1;
	if (connect(fd, ai->ai_addr, ai->ai_addrlen) < 0)
		goto out;
	memset(req, 0, sizeof(req));
	req[0] = 0 << 6 | 4 << 3 | 3; /* LI 0, version 4, mode 3 (client) */
	t1 = now_us();
	put_ntp(req + 40, t1); /* transmit; the server echoes it as originate */
	if (send(fd, req, sizeof(req), 0) != sizeof(req))
		goto out;
	end = t1 + REPLY_MS * 1000;
	pfd.fd = fd;
	pfd.events = POLLIN;
	for (;;) {
		int64_t left = end - now_us();

		if (left <= 0 || poll(&pfd, 1, (int)(left / 1000) + 1) <= 0)
			goto out;
		n = recv(fd, rep, sizeof(rep), 0);
		t4 = now_us();
		if (n < 48)
			continue;
		/* a reply to this request: server mode, our timestamp back, a
		 * synchronized server (not LI 3, stratum 1-15; 0 is a
		 * kiss-o'-death), a transmit time */
		if ((rep[0] & 7) != 4 || memcmp(rep + 24, req + 40, 8))
			continue;
		if ((rep[0] >> 6) == 3 || rep[1] == 0 || rep[1] > 15 || !get32(rep + 40))
			goto out;
		break;
	}
	t2 = get_ntp(rep + 32); /* receive */
	t3 = get_ntp(rep + 40); /* transmit */
	*delay = (t4 - t1) - (t3 - t2);
	*off = ((t2 - t1) + (t3 - t4)) / 2;
	*stratum = rep[1];
	ok = *delay >= 0 && *delay <= DELAY_LIMIT ? 0 : -1;
out:
	close(fd);
	return ok;
}

static int set_clock(int64_t off, const char *server)
{
	struct timeval tv;

	if (off > -SLEW_LIMIT && off < SLEW_LIMIT) {
		tv.tv_sec = off / 1000000;
		tv.tv_usec = off % 1000000;
		if (adjtime(&tv, NULL) == 0)
			return 0;
	}
	{
		struct timespec ts;
		int64_t t = now_us() + off;

		ts.tv_sec = (time_t)(t / 1000000);
		ts.tv_nsec = (long)(t % 1000000) * 1000;
		if (clock_settime(CLOCK_REALTIME, &ts) < 0) {
			logmsg("<3>ntpsync: can't set the clock: %s\n", strerror(errno));
			return -1;
		}
	}
	logmsg("<7>ntpsync: clock stepped by %s%lld.%06lld s from %s\n", off < 0 ? "-" : "+",
	       (long long)((off < 0 ? -off : off) / 1000000),
	       (long long)((off < 0 ? -off : off) % 1000000), server);
	return 0;
}

/* the servers in FILE (whitespace-separated) then the fixed ones */
static int servers(const char *file, char **fixed, int nfixed, char *buf, size_t len, char **out)
{
	int n = 0, i;
	FILE *f = fopen(file, "r");

	buf[0] = 0;
	if (f) {
		size_t r = fread(buf, 1, len - 1, f);

		buf[r] = 0;
		fclose(f);
	}
	for (char *s = strtok(buf, " \t\r\n"); s && n < MAXSRV; s = strtok(NULL, " \t\r\n"))
		out[n++] = s;
	for (i = 0; i < nfixed && n < MAXSRV; i++)
		out[n++] = fixed[i];
	return n;
}

static int sync_once(const char *file, char **fixed, int nfixed)
{
	char buf[256], *srv[MAXSRV];
	int n = servers(file, fixed, nfixed, buf, sizeof(buf), srv), i;

	for (i = 0; i < n; i++) {
		struct addrinfo hints, *res, *ai;
		int tried = 0, e;

		memset(&hints, 0, sizeof(hints));
		hints.ai_family = AF_INET;
		hints.ai_socktype = SOCK_DGRAM;
		e = getaddrinfo(srv[i], NTP_PORT, &hints, &res);
		if (e) {
			if (verbose)
				fprintf(stderr, "ntpsync: %s: %s\n", srv[i], gai_strerror(e));
			continue;
		}
		for (ai = res; ai && tried < MAXADDR; ai = ai->ai_next, tried++) {
			int64_t off, delay;
			int stratum;

			if (ask(ai, &off, &delay, &stratum) < 0) {
				if (verbose)
					fprintf(stderr, "ntpsync: %s: no usable reply\n", srv[i]);
				continue;
			}
			if (verbose)
				fprintf(stderr, "ntpsync: %s: stratum %d, offset %+lld us, delay %lld us\n",
					srv[i], stratum, (long long)off, (long long)delay);
			freeaddrinfo(res);
			return set_clock(off, srv[i]);
		}
		freeaddrinfo(res);
	}
	return -1;
}

int main(int argc, char **argv)
{
	static char *dflt[] = { "pool.ntp.org" };
	const char *file = "/var/run/ntp.servers", *pidfile = NULL;
	struct sigaction sa;
	sigset_t hupset, waitmask;
	int interval = 3600, once = 0, wait, c;
	char **fixed;
	int nfixed;

	while ((c = getopt(argc, argv, "qvi:f:p:")) != -1) {
		switch (c) {
		case 'q': once = 1; break;
		case 'v': verbose = 1; break;
		case 'i': interval = atoi(optarg); break;
		case 'f': file = optarg; break;
		case 'p': pidfile = optarg; break;
		default: interval = 0; break;
		}
	}
	if (interval < RETRY_FIRST) {
		fprintf(stderr, "usage: ntpsync [-q] [-v] [-i SECONDS] [-f FILE] [-p PIDFILE] [SERVER]...\n");
		return 2;
	}
	fixed = optind < argc ? argv + optind : dflt;
	nfixed = optind < argc ? argc - optind : 1;
	if (once)
		return sync_once(file, fixed, nfixed) ? 1 : 0;

	/* SIGHUP is blocked but while waiting, so one that comes during an
	 * exchange ends the next wait at once */
	memset(&sa, 0, sizeof(sa));
	sa.sa_handler = on_hup;
	sigaction(SIGHUP, &sa, NULL);
	sigemptyset(&hupset);
	sigaddset(&hupset, SIGHUP);
	sigprocmask(SIG_BLOCK, &hupset, &waitmask);
	sigdelset(&waitmask, SIGHUP);
	if (pidfile) {
		FILE *f = fopen(pidfile, "w");

		if (f) {
			fprintf(f, "%d\n", (int)getpid());
			fclose(f);
		}
	}
	wait = RETRY_FIRST;
	for (;;) {
		struct timespec ts = { 0, 0 };

		hup = 0;
		if (sync_once(file, fixed, nfixed) == 0) {
			wait = RETRY_FIRST;
			ts.tv_sec = interval;
		} else {
			ts.tv_sec = wait;
			wait = wait * 2 > interval ? interval : wait * 2;
		}
		ppoll(NULL, 0, &ts, &waitmask);
	}
}
