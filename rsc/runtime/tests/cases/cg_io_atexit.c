/* cg_io_atexit.rs: a C helper's atexit handler runs at the end, after
 * stdout's flush: on rs_exit (process::exit), on main's return and after
 * a panic. */
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include "rsrt.h"
#define W(s) rs_write(&rs_stdout, s, sizeof s - 1)
#define S(s) s, sizeof s - 1

static const rs_loc L28 = { "cases/cg_io_atexit.rs", 21, 28, 13 };

static void bye(void)
{
	write(1, "[atexit ran]\n", 13);
}

int rs_user_main(void)
{
	size_t n;
	const char *m;
	atexit(bye);
	m = (const char *)rs_arg(1, &n);
#define IS(s) (n == sizeof s - 1 && !memcmp(m, s, n))
	if (IS("exit")) {
		W("partial ");
		rs_exit(4);
	}
	if (IS("panic")) {
		W("before\n");
		W("buffered ");
		rs_panic_str(S("boom"), &L28);
	}
	W("returned ");
	return 0;
}
