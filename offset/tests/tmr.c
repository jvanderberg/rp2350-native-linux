/* tmr N cmd args...: run cmd N times (vfork+exec), print best and median ms */
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <unistd.h>
#include <sys/wait.h>
static double now(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec*1e3+t.tv_nsec/1e6;}
static int cmp(const void*a,const void*b){double x=*(double*)a,y=*(double*)b;return x<y?-1:x>y;}
int main(int c,char**v){int n=atoi(v[1]);double r[64];if(n>64)n=64;
for(int i=0;i<n;i++){double t=now();pid_t p=vfork();if(!p){execv(v[2],v+2);_exit(127);}int st;waitpid(p,&st,0);r[i]=now()-t;
if(!WIFEXITED(st)||WEXITSTATUS(st)){fprintf(stderr,"tmr: status %#x\n",st);}}
qsort(r,n,sizeof r[0],cmp);printf("best %.1f med %.1f ms\n",r[0],r[n/2]);return 0;}
