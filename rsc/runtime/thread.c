/* thread.c: std::thread's and std::sync's runtime (contract 3.5.7): spawn,
 * join, futexes, atomics, sleep. Linked only into programs that use them.
 *
 * Stacks are the runtime's own (malloc), never musl's mmap with a guard:
 * the ATRANS block can't protect a guard page, and a detached thread that
 * unmaps its own stack could let the block shrink below its sp. So no
 * thread is detached: a dropped JoinHandle's thread goes on a zombie list,
 * which the next spawn reaps with pthread_tryjoin_np.
 *
 * Atomics are SeqCst always (one core: correct for every Ordering), and
 * use only the generic __atomic_load/store/compare_exchange, which tcc
 * turns into calls of libtcc1's ARMv7-M helpers (gcc inlines LDREX/STREX). */
#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include "rsrt_impl.h"

struct thr {
	pthread_t t;
	struct thr *next;
	rs_thread_fn f;
	uint8_t *arg;
	void *stack;
	size_t nlen;
	char name[];
};

static pthread_key_t key;
static volatile uint32_t list_word;
static struct thr *zombies;

/* the panic header's name: "main", "<unnamed>" or the Builder's */
static const char *name_of(size_t *len)
{
	struct thr *t = pthread_getspecific(key);
	if (!t) {
		*len = 4;
		return "main";
	}
	if (!t->nlen) {
		*len = 9;
		return "<unnamed>";
	}
	*len = t->nlen;
	return t->name;
}

static void *start(void *p)
{
	struct thr *t = p;
	pthread_setspecific(key, t);
	t->f(t->arg);
	return NULL;
}

static void release(struct thr *t)
{
	free(t->stack);
	free(t);
}

static void reap(void)
{
	struct thr **pp, *t;
	rs__lock(&list_word);
	for (pp = &zombies; (t = *pp);) {
		if (pthread_tryjoin_np(t->t, NULL) == 0) {
			*pp = t->next;
			release(t);
		} else {
			pp = &t->next;
		}
	}
	rs__unlock(&list_word);
}

int32_t rs_thread_spawn(rs_thread_fn f, uint8_t *arg, size_t stack,
	const uint8_t *name, size_t nlen, uint32_t *h)
{
	struct thr *t;
	pthread_attr_t a;
	int e;
	if (!rs__thread_name) {
		if ((e = pthread_key_create(&key, NULL)))
			return e;
		rs__thread_name = name_of;
	}
	reap();
	if (!stack)
		stack = RS_THREAD_STACK;
	if (stack < RS_THREAD_STACK_MIN)
		stack = RS_THREAD_STACK_MIN;
	stack = (stack + 15) & ~(size_t)15;
	t = calloc(1, sizeof *t + nlen);
	if (!t)
		return ENOMEM;
	if (!(t->stack = malloc(stack))) {
		free(t);
		return ENOMEM;
	}
	t->f = f;
	t->arg = arg;
	t->nlen = nlen;
	memcpy(t->name, name, nlen);
	rs__threaded = 1;
	pthread_attr_init(&a);
	pthread_attr_setstack(&a, t->stack, stack);
	e = pthread_create(&t->t, &a, start, t);
	pthread_attr_destroy(&a);
	if (e) {
		release(t);
		return e;
	}
	*h = (uint32_t)(uintptr_t)t;
	return 0;
}

int32_t rs_thread_join(uint32_t h)
{
	struct thr *t = (struct thr *)(uintptr_t)h;
	int e = pthread_join(t->t, NULL);
	if (!e)
		release(t);
	return e;
}

void rs_thread_drop(uint32_t h)
{
	struct thr *t = (struct thr *)(uintptr_t)h;
	rs__lock(&list_word);
	t->next = zombies;
	zombies = t;
	rs__unlock(&list_word);
}

uint32_t rs_futex_wait(uint32_t *a, uint32_t expect, uint64_t timeout_ns)
{
	struct timespec ts;
	if (timeout_ns != ~(uint64_t)0) {
		ts.tv_sec = (time_t)(timeout_ns / 1000000000u);
		ts.tv_nsec = (long)(timeout_ns % 1000000000u);
	}
	if (rs__futex(a, 128 /* FUTEX_WAIT_PRIVATE */, expect, timeout_ns == ~(uint64_t)0 ? NULL : &ts) < 0 && errno != EINTR)
		return (uint32_t)errno;
	return 0;
}

void rs_futex_wake(uint32_t *a, uint32_t n)
{
	rs__futex(a, 129 /* FUTEX_WAKE_PRIVATE */, n > 0x7fffffff ? 0x7fffffff : n, NULL);
}

/* the new value of a read-modify-write (RS_RMW_*), on 32 bits; s8: the
 * signed comparisons are on i8 (AtomicI8) */
static uint32_t rmw(uint32_t op, uint32_t old, uint32_t v, int s8)
{
	int32_t so = s8 ? (int8_t)old : (int32_t)old, sv = s8 ? (int8_t)v : (int32_t)v;
	switch (op) {
	case RS_RMW_XCHG: return v;
	case RS_RMW_ADD: return old + v;
	case RS_RMW_SUB: return old - v;
	case RS_RMW_AND: return old & v;
	case RS_RMW_OR: return old | v;
	case RS_RMW_XOR: return old ^ v;
	case RS_RMW_NAND: return ~(old & v);
	case RS_RMW_MAX: return so > sv ? old : v;
	case RS_RMW_MIN: return so < sv ? old : v;
	case RS_RMW_UMAX: return old > v ? old : v;
	default: return old < v ? old : v;	/* RS_RMW_UMIN */
	}
}

uint32_t rs_atomic_cas(uint32_t *p, uint32_t old, uint32_t new_)
{
	return rs__cas(p, old, new_);
}

uint32_t rs_atomic_rmw(uint32_t *p, uint32_t op, uint32_t v)
{
	uint32_t old, n;
	__atomic_load(p, &old, __ATOMIC_SEQ_CST);
	do
		n = rmw(op, old, v, 0);
	while (!__atomic_compare_exchange(p, &old, &n, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST));
	return old;
}

uint32_t rs_atomic_load(const uint32_t *p)
{
	uint32_t v;
	__atomic_load(p, &v, __ATOMIC_SEQ_CST);
	return v;
}

void rs_atomic_store(uint32_t *p, uint32_t v)
{
	__atomic_store(p, &v, __ATOMIC_SEQ_CST);
}

uint32_t rs_atomic_cas8(uint8_t *p, uint32_t old, uint32_t new_)
{
	uint8_t o = (uint8_t)old, n = (uint8_t)new_;
	__atomic_compare_exchange(p, &o, &n, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);
	return o;
}

uint32_t rs_atomic_rmw8(uint8_t *p, uint32_t op, uint32_t v)
{
	uint8_t old, n;
	__atomic_load(p, &old, __ATOMIC_SEQ_CST);
	do
		n = (uint8_t)rmw(op, old, v, 1);
	while (!__atomic_compare_exchange(p, &old, &n, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST));
	return old;
}

uint32_t rs_atomic_load8(const uint8_t *p)
{
	uint8_t v;
	__atomic_load(p, &v, __ATOMIC_SEQ_CST);
	return v;
}

void rs_atomic_store8(uint8_t *p, uint32_t v)
{
	uint8_t b = (uint8_t)v;
	__atomic_store(p, &b, __ATOMIC_SEQ_CST);
}

void rs_sleep(uint64_t secs, uint32_t nanos)
{
	struct timespec ts;
	ts.tv_sec = (time_t)secs;
	ts.tv_nsec = (long)nanos;
	while (nanosleep(&ts, &ts) && errno == EINTR)
		;
}

void rs_yield(void)
{
	sched_yield();
}
