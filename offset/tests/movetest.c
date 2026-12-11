/* movetest: keep pointer-heavy state live (heap lists and trees, pointers to
 * stack locals, function pointers, a jmp_buf, the heap growing and shrinking)
 * and check it over and over, so that a process moved under it (compaction,
 * swap, fork) shows up as a checksum mismatch or a crash.
 *   movetest [-k KB] [-n rounds] [-u usec sleep] [-f forks] [-q]
 * Prints "movetest OK rounds=N moves=M" (moves = times r9 changed) or
 * "movetest FAIL ..." and exits 1. */
#include <setjmp.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

struct node { struct node *next, *l, *r; uint32_t v; uint32_t (*f)(uint32_t); char pad[12]; };

static uint32_t f1(uint32_t x) { return x * 2654435761u; }
static uint32_t f2(uint32_t x) { return (x << 7) ^ (x >> 3); }
static uint32_t (*const ftab[])(uint32_t) = { f1, f2 };

static struct node *list;
static struct node *tree;
static unsigned nnodes;
static const char *fail;
static jmp_buf jb;

static unsigned rd_r9(void) { register unsigned r9 asm("r9"); asm volatile("" : "=r"(r9)); return r9; }

static struct node *insert(struct node *t, struct node *n)
{
  struct node **pp = &t;
  while (*pp) pp = n->v < (*pp)->v ? &(*pp)->l : &(*pp)->r;
  *pp = n;
  return t;
}

static uint32_t walk(struct node *t, unsigned *cnt, uint32_t prev)
{
  uint32_t h = 0;
  if (!t) return 0;
  h ^= walk(t->l, cnt, prev);
  ++*cnt;
  h = h * 31 + t->f(t->v);
  h ^= walk(t->r, cnt, prev);
  return h;
}

static uint32_t list_sum(unsigned *cnt)
{
  uint32_t h = 0;
  for (struct node *n = list; n; n = n->next) { h = h * 33 + n->f(n->v); ++*cnt; }
  return h;
}

/* a chain of stack frames that point at each other */
struct frame { struct frame *up; uint32_t v; uint32_t *pv; };
static uint32_t deep(struct frame *up, int d, uint32_t seed)
{
  struct frame f = { up, seed * 7 + d, 0 };
  f.pv = &f.v;
  if (d) return deep(&f, d - 1, seed);
  uint32_t h = 0;
  for (struct frame *p = &f; p; p = p->up) {
    if (p->pv != &p->v) { fail = "stack pointer chain"; longjmp(jb, 1); }
    h = h * 3 + *p->pv;
  }
  return h;
}

static void build(unsigned kb, uint32_t seed)
{
  nnodes = kb * 1024 / sizeof(struct node);
  for (unsigned i = 0; i < nnodes; i++) {
    struct node *n = malloc(sizeof *n);
    if (!n) { fprintf(stderr, "movetest: out of memory\n"); exit(2); }
    memset(n, 0, sizeof *n);
    seed = seed * 1103515245 + 12345;
    n->v = seed >> 8;
    n->f = ftab[i & 1];
    n->next = list;
    list = n;
    tree = insert(tree, n);
  }
}

int main(int argc, char **argv)
{
  unsigned kb = 32, rounds = 200, us = 0, forks = 0, quiet = 0;
  int c;
  while ((c = getopt(argc, argv, "k:n:u:f:q")) != -1) {
    if (c == 'k') kb = atoi(optarg);
    else if (c == 'n') rounds = atoi(optarg);
    else if (c == 'u') us = atoi(optarg);
    else if (c == 'f') forks = atoi(optarg);
    else if (c == 'q') quiet = 1;
  }
  build(kb, getpid());
  unsigned cnt = 0;
  uint32_t lref = list_sum(&cnt), tref, sref = deep(NULL, 40, 5);
  cnt = 0;
  tref = walk(tree, &cnt, 0);
  if (cnt != nnodes) { printf("movetest FAIL tree count %u/%u\n", cnt, nnodes); return 1; }
  unsigned r9 = rd_r9(), moves = 0, children = 0;
  volatile unsigned round = 0;
  if (setjmp(jb)) {
    printf("movetest FAIL %s round=%u r9=%#x\n", fail, round, rd_r9());
    return 1;
  }
  for (round = 0; round < rounds; round++) {
    /* churn: free and reallocate a scratch block so brk moves */
    size_t sz = 1024 + (round * 4096) % (kb * 512 + 1);
    char *scratch = malloc(sz);
    if (scratch) { memset(scratch, round, sz); }
    cnt = 0;
    if (list_sum(&cnt) != lref || cnt != nnodes) { fail = "list"; longjmp(jb, 1); }
    cnt = 0;
    if (walk(tree, &cnt, 0) != tref || cnt != nnodes) { fail = "tree"; longjmp(jb, 1); }
    if (deep(NULL, 40, 5) != sref) { fail = "stack"; longjmp(jb, 1); }
    if (scratch) {
      for (size_t i = 0; i < sz; i += 61)
        if (scratch[i] != (char)round) { fail = "scratch"; longjmp(jb, 1); }
      free(scratch);
    }
    if (rd_r9() != r9) { r9 = rd_r9(); moves++; }
    if (forks && round % (rounds / forks ? rounds / forks : 1) == 0 && children < forks) {
      pid_t p = fork();
      if (p == 0) {
        /* the child checks its copy, then exits with the result */
        cnt = 0;
        int ok = list_sum(&cnt) == lref && walk(tree, &cnt, 0) == tref && deep(NULL, 20, 5) == deep(NULL, 20, 5);
        _exit(ok ? 0 : 3);
      }
      int st;
      if (p < 0 || waitpid(p, &st, 0) != p || !WIFEXITED(st) || WEXITSTATUS(st)) {
        printf("movetest FAIL fork child status %#x round=%u\n", p < 0 ? -1 : st, round);
        return 1;
      }
      children++;
    }
    if (us) usleep(us);
  }
  if (!quiet || moves)
    printf("movetest OK rounds=%u nodes=%u moves=%u forks=%u r9=%#x\n", rounds, nnodes, moves, children, rd_r9());
  return 0;
}
