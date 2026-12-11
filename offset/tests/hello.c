#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static int cmp(const void *a, const void *b) { return *(int*)a - *(int*)b; }
int main(int argc, char **argv) {
  register unsigned r9 asm("r9");
  int a[8] = {5,3,7,1,9,2,8,4};
  qsort(a, 8, sizeof a[0], cmp);
  char *p = malloc(100); strcpy(p, "heap");
  printf("hello offset: r9=%#x argv0=%s sorted=%d%d%d%d%d%d%d%d %s %p\n", r9, argv[0], a[0],a[1],a[2],a[3],a[4],a[5],a[6],a[7], p, (void*)&a);
  return 0;
}
