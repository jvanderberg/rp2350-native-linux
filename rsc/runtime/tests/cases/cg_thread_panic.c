/* cg_thread_panic.rs through the runtime (G244): a panic in a thread
 * spawned with a name: the header names it ('worker') with its tid, and
 * the process ends with 101 from the thread (no unwinding). */
#include "rsrt.h"

static const rs_loc L7 = { "cases/cg_thread_panic.rs", 24, 7, 9 };

static void boom(uint8_t *arg)
{
	(void)arg;
	rs_panic_str("boom", 4, &L7);
}

int main(void)
{
	uint32_t h;
	rs_out_lock();
	rs_write(&rs_stdout, "start\n", 6);
	rs_out_unlock();
	if (rs_thread_spawn(boom, NULL, 0, (const uint8_t *)"worker", 6, &h))
		return 1;
	rs_thread_join(h);
	rs_exit(0);
	return 0;
}
