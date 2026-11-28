/* main.c: the process entry. Its own object, so a C program with its own
 * main can still link librsrt.a. */
#include <signal.h>
#include <unistd.h>
#include "rsrt_impl.h"

static int nargs;
static char **args;

int main(int argc, char **argv)
{
	nargs = argc;
	args = argv;
	signal(SIGPIPE, SIG_IGN); /* as Rust's runtime: writes get EPIPE */
	rs_exit(rs_user_main());
}

uint32_t rs_args_len(void)
{
	return (uint32_t)nargs;
}

uint64_t rs_arg(uint32_t i)
{
	const char *p;
	size_t n = 0;
	if (i >= (uint32_t)nargs)
		return 0;
	p = args[i];
	while (p[n])
		n++;
	return (uint64_t)n << 32 | (uint32_t)(uintptr_t)p;
}
