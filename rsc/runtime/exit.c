/* exit.c: process::exit. */
#include <unistd.h>
#include "rsrt_impl.h"

void rs_exit(int32_t code)
{
	rs__stdout_flush_quiet();
	_exit(code);
}
