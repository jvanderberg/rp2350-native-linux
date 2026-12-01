/* cg_env_dir.rs through the runtime (contract 3.5.1, G195): rs_setenv and
 * rs_unsetenv as env::set_var/remove_var, rs_mkdir/rs_rmdir as
 * fs::create_dir/remove_dir, rs_opendir/rs_getdents as read_dir (names
 * sorted, "." and ".." skipped), rs_readlink of /proc/self/fd/N and
 * rs_fcntl(F_GETFL) as Debug for File. */
#include <stdlib.h>
#include <string.h>
#include "rsrt.h"
#define W(s) rs_write(&rs_stdout, s, sizeof s - 1)
#define S(s) (const uint8_t *)s, sizeof s - 1

static void num(int32_t v)
{
	rs_fmt_u32(&rs_stdout, &rs_spec_display, (uint32_t)v);
}

static void show(const char *k)
{
	const uint8_t *v;
	intptr_t r = rs_getenv((const uint8_t *)k, strlen(k), &v);
	W("env "); rs_write(&rs_stdout, k, strlen(k)); W(": ");
	if (r < 0) {
		W("unset\n");
		return;
	}
	W("\""); rs_write(&rs_stdout, (const char *)v, (size_t)r); W("\"\n");
}

/* as the .rs's code(): ok, err N for the numbers both hosts share */
static void code(int32_t r)
{
	if (r >= 0)
		W("ok");
	else if (r == -2 || r == -17 || r == -20) {
		W("err "); num(-r);
	} else
		W("err");
	W("\n");
}

static int cmp(const void *a, const void *b)
{
	return strcmp(*(char *const *)a, *(char *const *)b);
}

static void file(int32_t fd)
{
	char buf[32], *p = buf + sizeof buf;
	uint8_t out[512];
	int32_t n, fl;
	uint32_t v = (uint32_t)fd;
	*--p = 0;
	do
		*--p = (char)('0' + v % 10);
	while (v /= 10);
	p -= 14;
	memcpy(p, "/proc/self/fd/", 14);
	n = rs_readlink((const uint8_t *)p, strlen(p), out, sizeof out);
	fl = rs_fcntl(fd, 3, 0) & 3;	/* F_GETFL's access mode */
	W("file: path t.txt ");
	if (n >= 6 && !memcmp(out + n - 6, "/t.txt", 6))
		W("true");
	else
		W("false");
	W(", read: "); if (fl == 0 || fl == 2) W("true"); else W("false");
	W(", write: "); if (fl == 1 || fl == 2) W("true"); else W("false");
	W("\n");
}

int rs_user_main(void)
{
	uint8_t buf[256];
	char *names[16];
	int nn = 0, fd;
	int32_t k;
	rs_setenv(S("RS_SET"), S("one"));
	show("RS_SET");
	rs_setenv(S("RS_SET"), S("two"));
	show("RS_SET");
	rs_setenv(S("RS_EMPTY"), S(""));
	show("RS_EMPTY");
	rs_unsetenv(S("RS_SET"));
	show("RS_SET");
	rs_unsetenv(S("RS_NEVER"));
	show("RS_NEVER");
	W("mkdir d: "); code(rs_mkdir(S("d"), 0777));
	W("mkdir d again: "); code(rs_mkdir(S("d"), 0777));
	W("mkdir x/y: "); code(rs_mkdir(S("x/y"), 0777));
	fd = rs_open(S("d/b.txt"), 1); rs_write_fd(fd, S("b")); rs_close(fd);
	fd = rs_open(S("d/a.txt"), 1); rs_write_fd(fd, S("a")); rs_close(fd);
	W("mkdir d/sub: "); code(rs_mkdir(S("d/sub"), 0777));
	/* a small buffer: several calls */
	fd = rs_opendir(S("d"));
	while ((k = rs_getdents(fd, buf, 40)) > 0)
		for (int32_t o = 0; o < k; ) {
			uint16_t rl;
			memcpy(&rl, buf + o + 16, 2);
			const char *nm = (const char *)buf + o + 19;
			if (strcmp(nm, ".") && strcmp(nm, "..") && nn < 16) {
				names[nn] = rs_alloc(strlen(nm) + 1, 1);
				memcpy(names[nn++], nm, strlen(nm) + 1);
			}
			o += rl;
		}
	rs_close(fd);
	qsort(names, (size_t)nn, sizeof names[0], cmp);
	W("read_dir d: [");
	for (int i = 0; i < nn; i++) {
		if (i)
			W(", ");
		W("\""); rs_write(&rs_stdout, names[i], strlen(names[i])); W("\"");
	}
	W("]\n");
	W("read_dir nope: "); fd = rs_opendir(S("nope")); code(fd < 0 ? fd : rs_close(fd));
	W("read_dir d/a.txt: "); fd = rs_opendir(S("d/a.txt")); code(fd < 0 ? fd : rs_close(fd));
	W("rmdir d (full): "); code(rs_rmdir(S("d")));
	rs_unlink(S("d/a.txt"));
	rs_unlink(S("d/b.txt"));
	W("rmdir d/sub: "); code(rs_rmdir(S("d/sub")));
	W("rmdir d: "); code(rs_rmdir(S("d")));
	W("rmdir d again: "); code(rs_rmdir(S("d")));
	fd = rs_open(S("t.txt"), 1);
	file(fd);
	fd = rs_open(S("t.txt"), 0);
	file(fd);
	return 0;
}
