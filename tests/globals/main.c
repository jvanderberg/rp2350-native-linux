#include "hardware/clocks.h"
#include "pico/stdlib.h"
#include "hardware/sync.h"
#include "state.h"

struct state fixed_state, got_state;
extern const unsigned state_slot;
extern unsigned run_with_base(workload *, void *, unsigned);
static struct node nodes[256];
static struct state a, b;
static struct state *tables[3][64];

static unsigned measure(workload *fn, void *base, unsigned *result)
{
    unsigned flags = save_and_disable_interrupts();
    unsigned start = time_us_32();
    *result = run_with_base(fn, base, 200000);
    unsigned elapsed = time_us_32() - start;
    restore_interrupts(flags);
    return elapsed;
}

volatile struct {
    unsigned hz, slot, times[2][7][4], checksums[2], errors;
} results;

__attribute__((noinline, noreturn)) void done(void)
{
    for (;;) tight_loop_contents();
}

int main(void)
{
    results.hz = clock_get_hz(clk_sys);
    results.slot = state_slot;
    if (state_slot % 4 || state_slot >= sizeof tables[0]) {
        results.errors = ~0u;
        done();
    }
    tables[0][state_slot/4] = &a;
    tables[1][state_slot/4] = &b;
    tables[2][state_slot/4] = &fixed_state;
    for (unsigned i = 0; i < 256; i++)
        nodes[i] = (struct node){&nodes[(i + 73) % 256], i};
    workload *jobs[][4] = {
        {fixed_walk, got_walk, direct_walk, low_walk},
        {fixed_batch, got_batch, direct_batch, low_batch}
    };
    void *bases[] = {NULL, tables[2], &fixed_state, &fixed_state};
    unsigned errors = 0;

    for (unsigned j = 0; j < 2; j++) {
        // Discard the first interval after debugger startup.
        fixed_state = (struct state){nodes, 123, 0};
        unsigned warmup;
        measure(jobs[j][0], NULL, &warmup);
        for (unsigned r = 0; r < 7; r++) {
            unsigned values[4];
            for (unsigned k = 0; k < 4; k++) {
                unsigned i = (k + r) % 4;
                fixed_state = (struct state){nodes, 123, 0};
                results.times[j][r][i] = measure(jobs[j][i], bases[i], &values[i]);
            }
            errors += values[0] != values[1] || values[0] != values[2] || values[0] != values[3];
            results.checksums[j] = values[0];
        }
    }
    workload *updates[] = {fixed_update, got_update, direct_update, low_update};
    for (unsigned mode = 1; mode <= 3; mode++) {
        a = (struct state){nodes, 1, 0};
        b = (struct state){nodes + 1, 2, 0};
        for (unsigned i = 0; i < 10000; i++) {
            unsigned id = i & 1;
            struct state *s = id ? &b : &a;
            void *base = mode == 1 ? (void *)tables[id] : (void *)s;
            unsigned expected = (s->seed ^ i) * 33u + i/2;
            errors += run_with_base(jobs[0][mode], base, 1) != id;
            errors += run_with_base(updates[mode], base, i) != expected;
        }
        errors += a.count != 5000 || b.count != 5000;
    }
    results.errors = errors;
    done();
}
