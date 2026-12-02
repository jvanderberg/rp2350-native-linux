/* oom.rs: a 4 GiB - 16 allocation cannot succeed in a 32-bit process. */
#include "rsrt.h"
int rs_user_main(void)
{
	rs_write(&rs_stdout, "partial", 7);
	rs_alloc(4294967280u, 1);
	return 0;
}
