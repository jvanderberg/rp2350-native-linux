/* SPDX-License-Identifier: GPL-2.0-only */
/* Optional sampling build. Keep all output outside the measured work.
 * PPC is the last guest instruction dispatched, even during a host
 * callback. This is a statistical profile, not an instruction trace. */
#include <sys/time.h>

enum { MAX_SAMPLES = 16384 };
static volatile sig_atomic_t samples[MAX_SAMPLES], sampled;
static struct {
    const char *name;
    int end;
} checkpoints[5];
static unsigned ncheck;

static void sample_pc(int sig)
{
    (void)sig;
    sig_atomic_t i = sampled;
    if (i < MAX_SAMPLES) {
        /* In this build get_reg(PPC) reads a single CPU field. */
        samples[i] = m68k_get_reg(NULL, M68K_REG_PPC) & 0xffffff;
        sampled = i + 1;
    }
}

static int start_sampling(void)
{
    struct sigaction sa = { .sa_handler = sample_pc, .sa_flags = SA_RESTART };
    struct itimerval it = { .it_interval = {0, 3703}, .it_value = {0, 3703} };
    sigemptyset(&sa.sa_mask);
    if (sigaction(SIGPROF, &sa, NULL) || setitimer(ITIMER_PROF, &it, NULL)) {
        perror("mac: CPU sampling");
        return -1;
    }
    return 0;
}

static void mark_samples(const char *name)
{
    if (ncheck < sizeof checkpoints / sizeof checkpoints[0]) {
        checkpoints[ncheck].name = name;
        checkpoints[ncheck++].end = sampled;
    }
}

static void print_samples(void)
{
    struct itimerval stop = {0};
    setitimer(ITIMER_PROF, &stop, NULL);
    if (sampled == MAX_SAMPLES)
        fprintf(stderr, "mac: sample buffer full, profile truncated\n");
    int pos = 0;
    for (unsigned i = 0; i < ncheck; ++i)
        while (pos < checkpoints[i].end)
            printf("sample,%s,%06x\n", checkpoints[i].name, (unsigned)samples[pos++]);
}
