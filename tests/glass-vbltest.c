// SPDX-License-Identifier: MIT
/*
 * glass-vbltest.c (vbltest): is a copy from PSRAM, started at the vertical blank, always
 * ahead of core 1? A test for rp2350_glass's present_vblank.
 *
 *   vbltest [-v VT] [-n FRAMES] [-r ROWS] [-y FIRST] [-l LOADERS] [-o] [-c]
 *
 * Takes console VT (default 6) in graphics mode, shows a 640x480x4
 * framebuffer and presents FRAMES frames (default 600) by RP_GLASS_PRESENT,
 * each different from the last everywhere: the background alternates blue
 * and yellow, a white bar moves 16 pixels a frame, and each row band
 * carries the frame's number in binary as black/white blocks on the
 * left (so a captured frame that shows two numbers is a tear). -r ROWS
 * presents only ROWS rows from the top (damage). -l LOADERS forks that
 * many children that stream 1 MiB of PSRAM (past the XIP cache) for the
 * whole run, to load the QMI as busy programs would. -o leaves
 * present_vblank as it is (default: the run sets it to 1).
 * -c presents by RP_GLASS_CHASE (core 1 feeds the copy behind its reads),
 * with vbl_check on; -y FIRST presents rows from FIRST.
 * Prints the driver's vbl_stats at the end.
 */
#include <fcntl.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/time.h>
#include <sys/wait.h>
#include <unistd.h>

#define MAP		0x25940
#define OWNER_OFF	0x020
#define OWNER_FB	2
#define FB_FORMAT_OFF	0x03c
#define SHOW_AT_OFF	0x040
#define POINTER_OFF	0x048
#define PALETTE_OFF	0x0a0
#define FB		0x100
#define W		640
#define H		480
#define STRIDE		(W / 2)
#define BYTES		(STRIDE * H)

#define RP_GLASS_PRESENT	0x400c4701
#define RP_GLASS_CHASE		0x400c4703
#define RP_GLASS_CLAIM		0x40044702
#define KDSETMODE		0x4b3a
#define KD_TEXT			0
#define KD_GRAPHICS		1
#define VT_GETSTATE		0x5603
#define VT_ACTIVATE		0x5606
#define VT_WAITACTIVE		0x5607

struct present { unsigned src, off, len; };
struct vtstat { unsigned short active, signal, state; };

static const unsigned short vga[16] = {
	0x0000, 0x0015, 0x0540, 0x0555, 0xa800, 0xa815, 0xaaa0, 0xad55,
	0x52aa, 0x52bf, 0x57ea, 0x57ff, 0xfaaa, 0xfabf, 0xffea, 0xffff,
};

static volatile unsigned *area;
static int tty = -1, prev_vt;

static void wr(unsigned off, unsigned v) { area[off / 4] = v; }

static void put_sys(const char *name, const char *v)
{
	char p[128];
	int fd;

	snprintf(p, sizeof(p), "/sys/module/rp2350_glass/parameters/%s", name);
	fd = open(p, O_WRONLY);
	if (fd >= 0) {
		write(fd, v, strlen(v));
		close(fd);
	}
}

static void cat_sys(const char *name)
{
	char p[128], buf[1024];
	int fd, n;

	snprintf(p, sizeof(p), "/sys/module/rp2350_glass/parameters/%s", name);
	fd = open(p, O_RDONLY);
	if (fd < 0)
		return;
	n = read(fd, buf, sizeof(buf) - 1);
	close(fd);
	if (n > 0) {
		buf[n] = 0;
		printf("%s:\n%s", name, buf);
	}
}

static void restore(void)
{
	if (tty >= 0) {
		ioctl(tty, KDSETMODE, KD_TEXT);
		if (prev_vt)
			ioctl(tty, VT_ACTIVATE, prev_vt);
	}
}

static void on_sig(int s) { (void)s; restore(); _exit(1); }

/* frame n: a 4-bit packed screen, the first pixel in a byte's top bits */
static void draw(unsigned char *b, unsigned n, int rows)
{
	unsigned char bg = (n & 1) ? 0xee : 0x11;	/* yellow : blue */
	int bar = (n * 16) % (W - 32);
	int y, i;

	for (y = 0; y < rows; y++) {
		unsigned char *r = b + y * STRIDE;

		memset(r, bg, STRIDE);
		memset(r + bar / 2, 0xff, 16);		/* 32 white pixels */
		/* the frame number, 12 bits, 16-pixel blocks from x 0 */
		for (i = 0; i < 12; i++)
			memset(r + i * 8, (n >> (11 - i) & 1) ? 0xff : 0x00, 8);
	}
}

static void loader(void)
{
	unsigned *m = malloc(1 << 20), x = 0;
	unsigned i;

	if (!m)
		_exit(1);
	memset(m, 1, 1 << 20);
	for (;;) {
		for (i = 0; i < (1 << 18); i += 8) {
			x += m[i];
			m[i + 4] = x;
		}
	}
}

int main(int argc, char **argv)
{
	int vt = 6, frames = 600, rows = H, loaders = 0, keep = 0, chase = 0, y0 = 0, i, fd, c;
	pid_t kids[8];
	struct vtstat st;
	struct timeval t0, t1;
	unsigned char *buf;
	char ttyname[32];
	int fails = 0;

	while ((c = getopt(argc, argv, "v:n:r:l:ocy:")) != -1) {
		switch (c) {
		case 'v': vt = atoi(optarg); break;
		case 'n': frames = atoi(optarg); break;
		case 'r': rows = atoi(optarg); break;
		case 'l': loaders = atoi(optarg); break;
		case 'o': keep = 1; break;
		case 'c': chase = 1; break;
		case 'y': y0 = atoi(optarg); break;
		default:
			fprintf(stderr, "usage: vbltest [-v VT] [-n FRAMES] [-r ROWS] [-l LOADERS] [-o]\n");
			return 2;
		}
	}
	if (rows < 1 || y0 < 0 || y0 + rows > H || loaders > 8)
		return 2;
	buf = malloc(BYTES);
	if (!buf) {
		perror("malloc");
		return 1;
	}
	fd = open("/dev/glass", O_RDWR);
	if (fd < 0) {
		perror("/dev/glass");
		return 1;
	}
	area = mmap(0, (MAP + 4095) & ~4095, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
	if (area == MAP_FAILED) {
		perror("mmap");
		return 1;
	}
	snprintf(ttyname, sizeof(ttyname), "/dev/tty%d", vt);
	tty = open(ttyname, O_RDWR);
	if (tty < 0) {
		perror(ttyname);
		return 1;
	}
	if (ioctl(tty, VT_GETSTATE, &st) == 0)
		prev_vt = st.active;
	signal(SIGINT, on_sig);
	signal(SIGTERM, on_sig);
	ioctl(tty, VT_ACTIVATE, vt);
	ioctl(tty, VT_WAITACTIVE, vt);
	ioctl(fd, RP_GLASS_CLAIM, vt);
	if (ioctl(tty, KDSETMODE, KD_GRAPHICS)) {
		perror("KDSETMODE");
		restore();
		return 1;
	}
	for (i = 0; i < 8; i++)
		wr(PALETTE_OFF + 4 * i, vga[2 * i] | vga[2 * i + 1] << 16);
	wr(FB_FORMAT_OFF, 4);
	wr(SHOW_AT_OFF, 0);
	wr(POINTER_OFF, 0);
	memset((void *)((char *)area + FB), 0, BYTES);
	wr(OWNER_OFF, OWNER_FB);
	usleep(100000);

	for (i = 0; i < loaders; i++) {
		kids[i] = fork();
		if (kids[i] == 0)
			loader();
	}
	if (!keep)
		put_sys(chase ? "vbl_check" : "present_vblank", "1");
	put_sys("vbl_stats", "0");
	draw(buf, 0, H);
	gettimeofday(&t0, 0);
	for (i = 0; i < frames; i++) {
		struct present p = { (unsigned)buf + y0 * STRIDE, y0 * STRIDE, (unsigned)(rows * STRIDE) };

		draw(buf, i, y0 + rows);
		if (ioctl(fd, chase ? RP_GLASS_CHASE : RP_GLASS_PRESENT, &p)) {
			if (fails++ < 5)
				perror("RP_GLASS_PRESENT");
		}
	}
	gettimeofday(&t1, 0);
	for (i = 0; i < loaders; i++) {
		kill(kids[i], SIGKILL);
		waitpid(kids[i], 0, 0);
	}
	restore();
	printf("%s frames %d rows %d..%d loaders %d fails %d, %.1f presents/s\n", chase ? "chase" : "present", frames, y0, y0 + rows, loaders, fails,
	       frames / ((t1.tv_sec - t0.tv_sec) + (t1.tv_usec - t0.tv_usec) / 1e6));
	cat_sys(chase ? "vbl_check" : "present_vblank");
	cat_sys("vbl_stats");
	return 0;
}
