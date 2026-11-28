/* hello.rs: the smallest program, for the size of a minimal link. */
#include "rsrt.h"
int rs_user_main(void)
{
	rs_write(&rs_stdout, "Hello, world!\n", 14);
	return 0;
}
