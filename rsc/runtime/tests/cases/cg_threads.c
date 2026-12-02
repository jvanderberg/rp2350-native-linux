/* cg_threads.rs through the runtime (contract 3.5.7, G244): rs_thread_spawn
 * and rs_thread_join with rs_atomic_rmw on a shared counter, a named
 * thread with a 32 KiB stack, a dropped handle (rs_thread_drop, reaped by
 * the next spawn), and a futex handoff: the thread stores and wakes, main
 * waits. */
#include "rsrt.h"
#define W(s) rs_write(&rs_stdout, s, sizeof s - 1)
#define S(s) (const uint8_t *)s, sizeof s - 1

static uint32_t counter, out[4], flag, val;

static void num(uint32_t v) { rs_fmt_u32(&rs_stdout, &rs_spec_display, v); }

static void adder(uint8_t *arg)
{
	uint32_t i = (uint32_t)(uintptr_t)arg, k;
	for (k = 0; k < 1000; k++)
		rs_atomic_rmw(&counter, RS_RMW_ADD, 1);
	out[i] = i * 10;
}

static void worker(uint8_t *arg)
{
	(void)arg;
	rs_out_lock();
	W("in worker\n");
	rs_out_unlock();
}

static void nothing(uint8_t *arg)
{
	(void)arg;
}

static void sender(uint8_t *arg)
{
	(void)arg;
	rs_sleep(0, 1000000);
	val = 7;
	rs_atomic_store(&flag, 1);
	rs_futex_wake(&flag, 1);
}

int main(void)
{
	uint32_t h[4], w, d, s, i, sum = 0;
	for (i = 0; i < 4; i++)
		if (rs_thread_spawn(adder, (uint8_t *)(uintptr_t)i, 0, (const uint8_t *)"", 0, &h[i]))
			return 1;
	for (i = 0; i < 4; i++) {
		if (rs_thread_join(h[i]))
			return 2;
		sum += out[i];
	}
	rs_out_lock();
	num(rs_atomic_load(&counter)); W(" "); num(sum); W("\n");
	rs_out_unlock();
	if (rs_thread_spawn(worker, NULL, 32 << 10, S("worker"), &w) || rs_thread_join(w))
		return 3;
	if (rs_thread_spawn(nothing, NULL, 0, S(""), &d))
		return 4;
	rs_thread_drop(d);
	if (rs_thread_spawn(nothing, NULL, 0, S(""), &s) || rs_thread_join(s))
		return 5;
	rs_out_lock(); W("6\n"); rs_out_unlock();
	if (rs_thread_spawn(sender, NULL, 0, S(""), &s))
		return 6;
	while (!rs_atomic_load(&flag))
		rs_futex_wait(&flag, 0, ~(uint64_t)0);
	if (rs_thread_join(s))
		return 7;
	rs_out_lock(); W("handoff "); num(val); W("\ndone\n"); rs_out_unlock();
	rs_exit(0);
	return 0;
}
