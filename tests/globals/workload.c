#include "state.h"

#define CAT(a,b) a##b
#define NAME(a,b) CAT(a,b)
#define FN(suffix) NAME(MODE,suffix)
#ifdef USE_low
register struct state *base asm("r7");
#define S (*base)
#elif defined(USE_direct)
register struct state *base asm("r9");
#define S (*base)
#else
#define S FN(_state)
#endif

__attribute__((aligned(16)))
unsigned FN(_walk)(unsigned n)
{
    struct node *p = S.head;
    /* Match loop placement despite the different lengths of the head load. */
    asm volatile (".balign 16" : "+r" (p));
    unsigned acc = 0;
    while (n--) {
        acc += p->value;
        p = p->next;
    }
    return acc;
}

__attribute__((noinline, aligned(16))) unsigned FN(_update)(unsigned x)
{
    S.seed = (S.seed ^ x) * 33u + S.count++;
    return S.seed;
}

__attribute__((aligned(16)))
unsigned FN(_batch)(unsigned n)
{
    unsigned acc = 0;
    for (unsigned i = 0; i < n; i++)
        acc ^= FN(_update)(i);
    return acc;
}
