// SPDX-License-Identifier: MIT
/*
 * glass-login: login's username prompt without BusyBox login's 60-second
 * timeout, cross-compiled as an ATRANS binary with a 16 KiB stack so idle
 * HDMI consoles stay out of low 8 MiB kernel RAM (unlike #!/bin/hush).
 *
 * Prints /etc/issue, prompts "<hostname> login: ", ignores empty or
 * option-like ("-...") usernames, and execs /bin/login -- <user>.
 */
#include <errno.h>
#include <fcntl.h>
#include <string.h>
#include <unistd.h>

static void write_all(int fd, const char *buf, size_t n)
{
	while (n > 0) {
		ssize_t w = write(fd, buf, n);

		if (w < 0) {
			if (errno == EINTR)
				continue;
			return;
		}
		buf += w;
		n -= (size_t)w;
	}
}

static void show_issue(void)
{
	int fd = open("/etc/issue", O_RDONLY);
	char buf[256];
	ssize_t r;

	if (fd < 0)
		return;
	for (;;) {
		r = read(fd, buf, sizeof(buf));
		if (r < 0) {
			if (errno == EINTR)
				continue;
			break;
		}
		if (r == 0)
			break;
		write_all(STDOUT_FILENO, buf, (size_t)r);
	}
	close(fd);
}

static int read_line(char *buf, size_t cap)
{
	size_t n = 0;
	int overflow = 0;

	for (;;) {
		char c;
		ssize_t r = read(STDIN_FILENO, &c, 1);

		if (r < 0) {
			if (errno == EINTR)
				continue;
			return -1;
		}
		if (r == 0) {
			if (n == 0)
				return -1;
			break;
		}
		if (c == '\n' || c == '\r')
			break;
		if (n + 1 < cap)
			buf[n++] = c;
		else
			overflow = 1;
	}
	buf[n] = '\0';
	return overflow ? -2 : (int)n;
}

int main(void)
{
	char host[65];
	char user[128];

	show_issue();
	memset(host, 0, sizeof(host));
	if (gethostname(host, sizeof(host) - 1) != 0 || host[0] == '\0')
		strcpy(host, "rp2350");

	for (;;) {
		int rc;
		char *p, *end;
		int bad = 0;

		write_all(STDOUT_FILENO, host, strlen(host));
		write_all(STDOUT_FILENO, " login: ", 8);

		rc = read_line(user, sizeof(user));
		if (rc == -1)
			return 1;
		if (rc == -2)
			continue;

		p = user;
		while (*p == ' ' || *p == '\t')
			p++;
		end = p + strlen(p);
		while (end > p && (end[-1] == ' ' || end[-1] == '\t'))
			*--end = '\0';

		if (*p == '\0' || *p == '-')
			continue;
		for (const char *q = p; *q; q++) {
			unsigned char ch = (unsigned char)*q;

			if (ch < 0x20 || ch == 0x7f) {
				bad = 1;
				break;
			}
		}
		if (bad)
			continue;

		{
			char *argv[] = { "/bin/login", "--", p, NULL };

			execv("/bin/login", argv);
			write_all(STDERR_FILENO, "glass-login: exec /bin/login failed\n", 36);
			return 127;
		}
	}
}
