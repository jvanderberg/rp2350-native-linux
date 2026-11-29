/* exit.c: process::exit, and every other end of the program. */
#include <stdlib.h>
#include <unistd.h>
#include "rsrt_impl.h"

/* std's stdout flushed, then libc's exit: atexit handlers run (a C
 * helper's terminal restore) and stdio flushes, as rustc's process::exit
 * and a return from main do. A second exit (a handler that exits or
 * panics) is _exit: exit inside exit is undefined. */
void rs_exit(int32_t code)
{
	static int exiting;
	rs__stdout_flush_quiet();
	if (exiting++)
		_exit(code);
	exit(code);
}
