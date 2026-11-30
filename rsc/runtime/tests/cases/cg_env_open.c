/* cg_env_open.rs through the runtime (contract 3.5.1): rs_getenv as
 * env::var_os, rs_open's mode 0x100 | OpenOptions' bits as
 * OpenOptions::open. */
#include <stdlib.h>
#include <string.h>
#include "rsrt.h"
#define W(s) rs_write(&rs_stdout, s, sizeof s - 1)
#define S(s) (const uint8_t *)s, sizeof s - 1

static void num(int32_t v)
{
	if (v < 0) {
		W("-");
		v = -v;
	}
	rs_fmt_u32(&rs_stdout, &rs_spec_display, (uint32_t)v);
}

static void env(const char *k, size_t n)
{
	const uint8_t *v;
	intptr_t r = rs_getenv((const uint8_t *)k, n, &v);
	W("env "); num((int32_t)n); W(": ");
	if (r < 0) {
		W("unset\n");
		return;
	}
	W("\"");
	rs_write(&rs_stdout, (const char *)v, (size_t)r);
	W("\"\n");
}

int rs_user_main(void)
{
	char long_[301];
	memset(long_, 'L', 300);
	long_[300] = 0;
	setenv("RS_A", "alpha", 1);
	setenv("RS_EMPTY", "", 1);
	setenv(long_, "long", 1);
	env("RS_A", 4);
	env("RS_EMPTY", 8);
	env("RS_UNSET", 8);
	env("RS_A=", 5);
	env("", 0);
	env("RS_\0A", 5);
	env(long_, 300);
	for (int exists = 0; exists < 2; exists++)
		for (uint32_t b = 0; b < 64; b++) {
			int32_t fd, k;
			uint8_t buf[64];
			if (exists) {
				fd = rs_open(S("t.txt"), 1);
				rs_write_fd(fd, S("old"));
				rs_close(fd);
			} else {
				rs_unlink(S("t.txt"));
			}
			fd = rs_open(S("t.txt"), 0x100 | b);
			num(exists); W(" "); num((int32_t)b); W(": ");
			if (fd < 0) {
				W("err "); num(-fd); W("\n");
				continue;
			}
			k = rs_read(fd, buf, sizeof buf);
			if (k < 0) {
				W("read err "); num(-k); W(" ");
			} else {
				W("read "); num(k); W(" ");
			}
			k = rs_write_fd(fd, S("new"));
			if (k < 0) {
				W("write err "); num(-k); W(" ");
			} else {
				W("write "); num(k); W(" ");
			}
			rs_close(fd);
			fd = rs_open(S("t.txt"), 0);
			if (fd < 0) {
				W("file err "); num(-fd); W("\n");
				continue;
			}
			k = rs_read(fd, buf, sizeof buf);
			rs_close(fd);
			W("file ");
			rs_write(&rs_stdout, (const char *)buf, k > 0 ? (size_t)k : 0);
			W("\n");
		}
	return 0;
}
