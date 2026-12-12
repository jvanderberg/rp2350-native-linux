#include "abi.h"

static struct node heap[NODES];
static struct node *volatile head = heap;
static volatile unsigned *volatile stack_word;
static volatile unsigned sequence;
static volatile unsigned identity;

/* Returning from this call can mean that the entire task just moved,
 * or that this is a freshly copied child. */
static unsigned yield(unsigned value)
{
    register unsigned result asm("r0") = value;
    asm volatile ("svc 0" : "+r" (result) :: "memory");
    return result;
}

__attribute__((section(".entry"), noreturn)) void start(unsigned id, unsigned neighbor)
{
    /* Regression check before the timed loop. The supervisor expects this
     * exact 16-bit load to fault on the other task's private page. */
    register unsigned addr asm("r1") = neighbor;
    register unsigned value asm("r0") = id;
    asm volatile ("ldr.n %0, [%1]" : "+r" (value) : "r" (addr) : "memory");
    id = value;
    volatile unsigned cookie = 0;
    identity = id;
    stack_word = &cookie;
    for (unsigned i = 0; i < NODES; i++) {
        heap[i].next = &heap[(i + 37) % NODES];
        heap[i].value = i;
    }
    for (;;) {
        struct node *p = head;
        unsigned n = ++sequence;
        cookie = n * 31 + identity;
        unsigned message = *stack_word ^ p->value;
#ifdef APP_mix
        // A second image with a different computation and persistent state.
        static volatile unsigned hash;
        hash = (hash ^ message) * 16777619u;
        message = hash;
#endif
        unsigned reply = yield(message);
        if (stack_word != &cookie || *stack_word != n * 31 + identity ||
            head != p || p->next != &heap[(n * 37) % NODES])
            yield(~0u);
        head = p->next;
        if (reply == 0)
            identity = 3; // the child
        else if (reply != ~0u && (reply != 3 || identity != 1))
            yield(~0u);
    }
}
