#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
static double now(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec*1e3+t.tv_nsec/1e6;}
static char a[4096], b[4096];
volatile size_t sink;
int main(void){
  memset(a,'x',4095);
  double t;
  t=now(); for(int i=0;i<20000;i++){memcpy(b,a+(i&7),256); sink+=b[3];} printf("memcpy256 %.1f ms\n",now()-t);
  t=now(); for(int i=0;i<2000;i++){memcpy(b,a,4000); sink+=b[3];} printf("memcpy4k  %.1f ms\n",now()-t);
  t=now(); for(int i=0;i<2000;i++){memset(b,i,4000); sink+=b[3];} printf("memset4k  %.1f ms\n",now()-t);
  a[200]=0; t=now(); for(int i=0;i<20000;i++) sink+=strlen(a+(i&7)); printf("strlen200 %.1f ms\n",now()-t);
  memcpy(b,a,201); t=now(); for(int i=0;i<20000;i++) sink+=strcmp(a,b); printf("strcmp200 %.1f ms\n",now()-t);
  t=now(); for(int i=0;i<20000;i++){void*p=malloc(16+(i&63)); void*q=malloc(40); free(p); free(q);} printf("malloc    %.1f ms\n",now()-t);
  t=now(); {unsigned h=0; for(int i=0;i<200000;i++){h=h*31+a[i&1023];} sink+=h;} printf("loop      %.1f ms\n",now()-t);
  return 0;
}
