// SPDX-License-Identifier: MIT
/*
 * vt-watch: lazy login supervisor for HDMI virtual consoles (tty2..tty4).
 *
 * BusyBox init's "askfirst" runs immediately on nommu (!BB_MMU), which
 * would otherwise spawn 3 idle glassterm + glass-login pairs at boot on
 * HDMI boards. Instead, this single tiny ATRANS daemon waits on
 * /sys/class/tty/tty0/active (POLLPRI|POLLERR: Linux vt.c calls
 * sysfs_notify on every VT switch, so zero polling) and spawns vt-login
 * on ttyN the first time the user switches to it. When a session exits,
 * it respawns immediately if ttyN is still active, or returns ttyN to idle.
 *
 * Usage: vt-watch [MIN_VT MAX_VT]   (default: 2 4)
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#define MAX_VT 12

static int sigpipe[2] = { -1, -1 };
static volatile sig_atomic_t stopping;

static void on_sigchld(int sig)
{
	int saved = errno;
	char b = (char)sig;

	if (sigpipe[1] >= 0) {
		ssize_t r = write(sigpipe[1], &b, 1);
		(void)r;
	}
	errno = saved;
}

static void on_term(int sig)
{
	int saved = errno;
	char b = (char)sig;

	stopping = 1;
	if (sigpipe[1] >= 0) {
		ssize_t r = write(sigpipe[1], &b, 1);
		(void)r;
	}
	errno = saved;
}

static int read_active_vt(int fd)
{
	char buf[32];
	ssize_t r;

	if (lseek(fd, 0, SEEK_SET) < 0)
		return 0;
	r = read(fd, buf, sizeof(buf) - 1);
	if (r <= 0)
		return 0;
	buf[r] = '\0';
	if (strncmp(buf, "tty", 3) != 0)
		return 0;
	return atoi(buf + 3);
}

static int64_t mono_ms(void)
{
	struct timespec ts;

	clock_gettime(CLOCK_MONOTONIC, &ts);
	return (int64_t)ts.tv_sec * 1000LL + ts.tv_nsec / 1000000LL;
}

static pid_t spawn_vt(int n, int active_fd)
{
	pid_t pid = fork();

	if (pid < 0)
		return 0;
	if (pid > 0)
		return pid;

	/* Child: become session leader on /dev/ttyN and exec glassterm/glass-login */
	signal(SIGCHLD, SIG_DFL);
	signal(SIGTERM, SIG_DFL);
	signal(SIGINT, SIG_DFL);
	close(active_fd);
	if (sigpipe[0] >= 0)
		close(sigpipe[0]);
	if (sigpipe[1] >= 0)
		close(sigpipe[1]);

	setsid();
	{
		char dev[24];
		int fd;

		snprintf(dev, sizeof(dev), "/dev/tty%d", n);
		fd = open(dev, O_RDWR);
		if (fd < 0)
			_exit(126);
		ioctl(fd, TIOCSCTTY, 1);
		dup2(fd, STDIN_FILENO);
		dup2(fd, STDOUT_FILENO);
		dup2(fd, STDERR_FILENO);
		if (fd > STDERR_FILENO)
			close(fd);
	}
	setenv("TERM", "linux", 0);

	if (access("/dev/glass", R_OK | W_OK) == 0 &&
	    access("/usr/bin/glassterm", X_OK) == 0 &&
	    access("/run/glassterm.failed", F_OK) != 0) {
		char *argv[] = {
			"/usr/bin/glassterm",
			"-F", "/run/glassterm.failed",
			"-e", "/sbin/glass-login",
			NULL
		};
		execv(argv[0], argv);
	}
	{
		char *argv[] = { "/sbin/glass-login", NULL };

		execv(argv[0], argv);
	}
	_exit(127);
}

int main(int argc, char **argv)
{
	int min_vt = 2, max_vt = 4;
	pid_t vt_pid[MAX_VT + 1];
	int64_t last_spawn[MAX_VT + 1];
	int active_fd;
	struct sigaction sa;

	if (argc == 3) {
		min_vt = atoi(argv[1]);
		max_vt = atoi(argv[2]);
	} else if (argc != 1) {
		fprintf(stderr, "usage: vt-watch [MIN_VT MAX_VT]\n");
		return 2;
	}
	if (min_vt < 1 || max_vt > MAX_VT || min_vt > max_vt) {
		fprintf(stderr, "vt-watch: invalid VT range %d..%d\n", min_vt, max_vt);
		return 2;
	}

	memset(vt_pid, 0, sizeof(vt_pid));
	memset(last_spawn, 0, sizeof(last_spawn));

	if (pipe(sigpipe) < 0) {
		perror("vt-watch: pipe");
		return 1;
	}
	fcntl(sigpipe[0], F_SETFL, O_NONBLOCK);
	fcntl(sigpipe[1], F_SETFL, O_NONBLOCK);
	fcntl(sigpipe[0], F_SETFD, FD_CLOEXEC);
	fcntl(sigpipe[1], F_SETFD, FD_CLOEXEC);

	memset(&sa, 0, sizeof(sa));
	sa.sa_handler = on_sigchld;
	sa.sa_flags = SA_RESTART;
	sigaction(SIGCHLD, &sa, NULL);
	sa.sa_handler = on_term;
	sigaction(SIGTERM, &sa, NULL);
	sigaction(SIGINT, &sa, NULL);

	active_fd = open("/sys/class/tty/tty0/active", O_RDONLY | O_CLOEXEC);
	if (active_fd < 0) {
		perror("vt-watch: /sys/class/tty/tty0/active");
		return 1;
	}

	while (!stopping) {
		int cur;
		int timeout = -1;
		struct pollfd pfds[2];
		int64_t now;

		/* Reap any exited VT sessions */
		for (;;) {
			int st = 0;
			pid_t pid = waitpid(-1, &st, WNOHANG);

			if (pid <= 0)
				break;
			for (int n = min_vt; n <= max_vt; n++) {
				if (vt_pid[n] == pid) {
					vt_pid[n] = 0;
					break;
				}
			}
		}

		/* Spawn a session on the active VT if it's in our range and idle */
		cur = read_active_vt(active_fd);
		now = mono_ms();
		if (cur >= min_vt && cur <= max_vt && vt_pid[cur] == 0) {
			int64_t elapsed = now - last_spawn[cur];

			if (last_spawn[cur] != 0 && elapsed < 1000) {
				timeout = (int)(1000 - elapsed);
			} else {
				last_spawn[cur] = now;
				vt_pid[cur] = spawn_vt(cur, active_fd);
			}
		}

		pfds[0].fd = active_fd;
		pfds[0].events = POLLPRI | POLLERR;
		pfds[1].fd = sigpipe[0];
		pfds[1].events = POLLIN;

		if (poll(pfds, 2, timeout) < 0) {
			if (errno == EINTR)
				continue;
			break;
		}
		if (pfds[1].revents & POLLIN) {
			char junk[32];

			while (read(sigpipe[0], junk, sizeof(junk)) > 0)
				;
		}
	}

	close(active_fd);
	close(sigpipe[0]);
	close(sigpipe[1]);
	return 0;
}
