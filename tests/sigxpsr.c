// SPDX-License-Identifier: MIT
/*
 * sigxpsr: a signal handler that rewrites the saved xPSR, then returns.
 * The kernel must sanitise it on sigreturn (valid_user_regs); an exception
 * number in the stacked xPSR used to fail the exception return (INVPC)
 * over and over, wedging the board.
 *
 *   sigxpsr ipsr   set IPSR = 3 in the frame
 *   sigxpsr arm    clear the Thumb bit
 * Prints "sigxpsr: survived" and exits 0 if it comes back.
 */
typedef unsigned long ul;

static long sc(long n, long a, long b, long c, long d)
{
	register long r7 __asm__("r7") = n;
	register long r0 __asm__("r0") = a;
	register long r1 __asm__("r1") = b;
	register long r2 __asm__("r2") = c;
	register long r3 __asm__("r3") = d;

	__asm__ volatile("svc 0" : "+r"(r0) : "r"(r7), "r"(r1), "r"(r2), "r"(r3) : "memory");
	return r0;
}

volatile int sx_data = 1;	/* a data segment: the loader wants one */

static ul slen(const char *s)
{
	ul n = 0;

	while (s[n])
		n++;
	return n;
}

static void out(const char *s) { sc(4, 1, (long)s, slen(s), 0); }

static int mode;	/* 0: ipsr, 1: arm */

/* ucontext: uc_flags, uc_link, uc_stack (3 words), then mcontext: trap_no,
 * error_code, oldmask, r0-r10, fp, ip, sp, lr, pc, cpsr */
#define CPSR_WORD	(5 + 3 + 11 + 5)

static void handler(int sig, void *info, void *uc)
{
	ul *u = uc;

	(void)sig;
	(void)info;
	if (mode)
		u[CPSR_WORD] &= ~0x01000000UL;
	else
		u[CPSR_WORD] |= 3;
	out("sigxpsr: handler rewrote the xPSR, returning\n");
}

void restorer(void);
__asm__(".syntax unified\n.thumb\n.text\n.global restorer\n.thumb_func\nrestorer:\n"
	"	movs	r7, #173\n	svc	0\n");

struct ksigaction {
	void *handler;
	ul flags;
	void *restorer;
	ul mask[2];
};

void __attribute__((noreturn, used)) cmain(long *sp)
{
	char **argv = (char **)(sp + 1);
	struct ksigaction sa = { handler, 0x04000004 /* SA_SIGINFO | SA_RESTORER */, restorer, { 0, 0 } };

	mode = sp[0] > 1 && argv[1][0] == 'a';
	if (sc(174, 10 /* SIGUSR1 */, (long)&sa, 0, 8)) {
		out("sigxpsr: rt_sigaction failed\n");
		sc(1, 2, 0, 0, 0);
	}
	sc(37, sc(20, 0, 0, 0, 0), 10, 0, 0);	/* kill(getpid(), SIGUSR1) */
	out("sigxpsr: survived\n");
	sc(1, 0, 0, 0, 0);
	for (;;)
		;
}

void __attribute__((naked, noreturn, section(".text.start"))) _start(void)
{
	__asm__ volatile("mov r0, sp\n\tbl cmain\n");
}
