/* cg_atomics.rs through the runtime (contract 3.5.7, G244): thread.c's
 * atomics (32- and 8-bit, every RS_RMW_ op), rs_futex_wait's ETIMEDOUT and
 * EAGAIN on one thread, rs_sleep and rs_yield; the print lock is a no-op
 * without a spawn. */
#include "rsrt.h"
#define W(s) rs_write(&rs_stdout, s, sizeof s - 1)

static void num(uint32_t v) { rs_fmt_u32(&rs_stdout, &rs_spec_display, v); }
static void inum(int32_t v) { rs_fmt_i32(&rs_stdout, &rs_spec_display, v); }
static void sp(void) { W(" "); }
static void bl(uint32_t v) { if (v) W("true"); else W("false"); }
static void nl(void) { W("\n"); }
/* compare_exchange's Debug: Ok(prev) when it stored */
static void cx(uint32_t prev, uint32_t old)
{
	if (prev == old) W("Ok("); else W("Err(");
	num(prev); W(")");
}

int main(void)
{
	uint32_t a = 5, x = 0, y = 1;
	int32_t s = -5;
	uint8_t b = 250, f = 0;
	int8_t c = -3;
	rs_out_lock();
	num(rs_atomic_rmw(&a, RS_RMW_ADD, 3)); sp(); num(rs_atomic_rmw(&a, RS_RMW_SUB, 10)); sp(); num(rs_atomic_load(&a)); nl();
	cx(rs_atomic_cas(&a, 1, 2), 1); nl();
	rs_atomic_store(&a, 7);
	cx(rs_atomic_cas(&a, 7, 9), 7); sp(); num(rs_atomic_load(&a)); nl();
	num(rs_atomic_rmw(&a, RS_RMW_AND, 12)); sp(); num(rs_atomic_rmw(&a, RS_RMW_OR, 3)); sp(); num(rs_atomic_rmw(&a, RS_RMW_XOR, 5)); sp();
	num(rs_atomic_rmw(&a, RS_RMW_NAND, 6)); sp(); num(rs_atomic_rmw(&a, RS_RMW_XCHG, 40)); nl();
	num(rs_atomic_rmw(&a, RS_RMW_UMAX, 30)); sp(); num(rs_atomic_rmw(&a, RS_RMW_UMIN, 35)); sp(); num(rs_atomic_load(&a)); nl();
	inum((int32_t)rs_atomic_rmw((uint32_t *)&s, RS_RMW_MAX, (uint32_t)-7)); sp();
	inum((int32_t)rs_atomic_rmw((uint32_t *)&s, RS_RMW_MIN, (uint32_t)-9)); sp(); inum((int32_t)rs_atomic_load((uint32_t *)&s)); nl();
	num(rs_atomic_rmw8(&b, RS_RMW_ADD, 10)); sp(); num(rs_atomic_rmw8(&b, RS_RMW_UMAX, 200)); sp(); num(rs_atomic_load8(&b)); nl();
	cx(rs_atomic_cas8(&b, 200, 1), 200); sp(); cx(rs_atomic_cas8(&b, 4, 1), 4); nl();
	inum((int8_t)rs_atomic_rmw8((uint8_t *)&c, RS_RMW_MAX, (uint8_t)-5)); sp();
	inum((int8_t)rs_atomic_rmw8((uint8_t *)&c, RS_RMW_MIN, (uint8_t)-100)); sp(); inum((int8_t)rs_atomic_load8((uint8_t *)&c)); nl();
	bl(rs_atomic_rmw8(&f, RS_RMW_XCHG, 1)); sp(); bl(rs_atomic_rmw8(&f, RS_RMW_AND, 0)); sp(); bl(rs_atomic_load8(&f)); nl();
	W("futex "); num(rs_futex_wait(&x, 0, 1000000)); sp(); num(rs_futex_wait(&y, 0, ~(uint64_t)0)); nl();
	rs_futex_wake(&x, 1);
	rs_sleep(0, 2000000);
	rs_yield();
	W("slept\n");
	rs_out_unlock();
	rs_exit(0);
	return 0;
}
