#include "hardware/sync.h"
#include "abi.h"
#include "pressure.h"
#include "hardware/psram.h"
#include "hardware/structs/qmi.h"
#include "pico/stdlib.h"

#define REG(a) (*(volatile unsigned *)(a))
#define RAW 0x1d000000u
#define TEXT_PHYS 0x600000u
#define SPARE 0x400000u
#define MAINT 0x18000000u
#define MPU_CTRL REG(0xe000ed94)
#define MPU_RNR  REG(0xe000ed98)
#define MPU_RBAR REG(0xe000ed9c)
#define MPU_RLAR REG(0xe000eda0)
#define MAIR0    REG(0xe000edc0)

#define BLOB(name) extern const unsigned name[], name##_end[]
BLOB(ring); BLOB(ring_data); BLOB(ring_fixes);
BLOB(mix); BLOB(mix_data); BLOB(mix_fixes);

struct program {
    const unsigned *image, *end, *data, *data_end, *fixes, *fixes_end;
    unsigned va, phys;
};
static struct program programs[] = {
    {ring, ring_end, ring_data, ring_data_end, ring_fixes, ring_fixes_end, TEXT, TEXT_PHYS},
    {mix, mix_end, mix_data, mix_data_end, mix_fixes, mix_fixes_end, TEXT + PAGE, TEXT_PHYS + PAGE}
};
struct frame {
    unsigned saved[8];  /* r4-r11 */
    unsigned r0, r1, r2, r3, r12, lr, pc, xpsr;
};
struct task {
    unsigned va, phys, id, sequence, hash;
    struct program *app;
    struct frame *sp;
};
static struct task tasks[3];
static unsigned current;
static unsigned mapped = ~0u, mapped_text = ~0u;

enum phase { SHARED, SPLIT, BOTH, TEXT_ONLY, REJOINED, FORKED, STRESS, PRESSURE, FINISHED };

volatile struct {
    unsigned psram, hz, stage, error, moves, flushes, checks;
    struct sample samples[STRESS];
    struct pressure_stats control, affinity;
    unsigned cfsr, address, guards, stress;
} results;

__attribute__((noinline,noreturn)) void done(void)
{
    for (;;) tight_loop_contents();
}

#define CHECK(test) do { if (!(test)) { results.error = __LINE__; done(); } } while (0)

void isr_hardfault(void)
{
    results.cfsr = REG(0xe000ed28);
    results.address = REG(0xe000ed34);
    results.error = ~0u;
    done();
}

void check_guard(unsigned *hw)
{
    unsigned pc = hw[6];
    CHECK(current < 2 && !tasks[current].sequence);
    CHECK(!(results.guards & (1u << current)));
    CHECK((REG(0xe000ed28) & 255) == 0x82);
    CHECK(REG(0xe000ed34) == tasks[current ^ 1].va);
    unsigned entry = tasks[current].app->va;
    CHECK(pc >= entry && pc < entry + PAGE && *(uint16_t *)pc == 0x6808);
    REG(0xe000ed28) = 0x82;
    results.guards |= 1u << current;
    hw[6] += 2;
    __dsb();
}

void flush(void)
{
    // RP2350-E11. Clean with the high tag, then invalidate each set/way.
    __dsb();
#pragma GCC unroll 8
    for (unsigned i = 0; i < 16384; i += 8) {
        *(volatile uint8_t *)(MAINT + 0x03ffc001u + i) = 0;
        *(volatile uint8_t *)(MAINT + i) = 0;
    }
    __dsb();
    results.flushes++;
}

static void region(unsigned nr, unsigned start, unsigned size, unsigned access)
{
    MPU_RNR = nr;
    MPU_RBAR = start | access;
    MPU_RLAR = ((start + size - 1) & ~31u) | 1;
}

static unsigned translation(const struct task *t)
{
    return ((t->phys - (t->va - WINDOW)) >> 12) & 0xfff;
}

static void activate(const struct task *t)
{
    unsigned base = translation(t);
    const struct program *app = t->app;
    unsigned text = ((app->phys - (app->va - TEXT)) >> 12) & 0xfff;
    if (mapped != base || mapped_text != text) {
        flush();
        if (mapped != base) {
            qmi_hw->atrans[4] = (1024u << 16) | base;
            CHECK(qmi_hw->atrans[4] == ((1024u << 16) | base));
            mapped = base;
        }
        if (mapped_text != text) {
            qmi_hw->atrans[7] = (2u << 16) | text;
            CHECK(qmi_hw->atrans[7] == ((2u << 16) | text));
            mapped_text = text;
        }
    }
    __dsb();
    MPU_CTRL = 0;
    region(0, t->va, SLOT, 3); // RW, XN
    region(1, app->va, PAGE, 6); // only this executable, read-only
    MPU_CTRL = 5;              // privileged default map
    __dsb();
    __isb();
}

/* All physical copies bypass both translation and cache. Call with no
 * live window accesses between the flush and the next activation. */
static void copy_slot(unsigned dst, unsigned src)
{
    CHECK(dst != src && dst % SLOT == 0 && dst <= TEXT_PHYS - SLOT);
    for (unsigned i = 0; i < 3; i++)
        CHECK(!tasks[i].id || tasks[i].phys != dst);
    flush();
    for (unsigned i = 0; i < SLOT; i += 4)
        REG(RAW + dst + i) = REG(RAW + src + i);
    __dsb();
}

static void move(struct task *t, unsigned dst)
{
    copy_slot(dst, t->phys);
    t->phys = dst;
    results.moves++;
}

static void move_text(struct program *app, unsigned dst)
{
    flush();
    for (unsigned i = 0; i < PAGE; i += 4)
        REG(RAW + dst + i) = REG(RAW + app->phys + i);
    __dsb();
    app->phys = dst;
}

static void launch(unsigned index)
{
    // First-fit in the identity group. A different physical base can
    // subsequently host the same virtual slot without changing any pointers.
    unsigned offset = 0;
    for (; offset < 0x400000; offset += SLOT) {
        unsigned i;
        for (i = 0; i < 3; i++)
            if (tasks[i].id && tasks[i].phys == offset)
                break;
        if (i == 3)
            break;
    }
    CHECK(offset < 0x400000);
    struct task *t = &tasks[index];
    struct program *app = &programs[index];
    *t = (struct task){.app = app, .id = index + 1, .va = WINDOW + offset, .phys = offset};
    activate(t);
    for (unsigned i = 0; i < SLOT; i += 4)
        REG(t->va + i) = 0;
    unsigned bytes = (unsigned)app->data_end - (unsigned)app->data;
    CHECK(bytes <= PAGE);
    for (unsigned i = 0; i < bytes; i += 4)
        REG(t->va + i) = app->data[i / 4];
    for (const unsigned *p = app->fixes; p < app->fixes_end; p++) {
        CHECK(*p < bytes && !(*p & 3));
        CHECK(REG(t->va + *p) < PAGE);
        REG(t->va + *p) += t->va;
    }
    t->sp = (struct frame *)(t->va + SLOT) - 1;
    t->sp->saved[5] = t->va; // r9
    t->sp->r0 = t->id;
    t->sp->pc = app->va;
    t->sp->xpsr = 1u << 24;
}

static void fork_task(void)
{
    struct task *parent = &tasks[0], *child = &tasks[2];
    copy_slot(SPARE, parent->phys);
    *child = *parent;
    child->id = 3;
    child->phys = SPARE;
    // Copy first, then set independent return values in the two frames.
    unsigned offset = (unsigned)&parent->sp->r0 - parent->va;
    REG(RAW + parent->phys + offset) = child->id;
    REG(RAW + child->phys + offset) = 0;
    __dsb();
}

static unsigned started, start_flushes;

_Noreturn void pressure_error(unsigned line)
{
    results.error = 10000 + line;
    done();
}

static struct frame *traffic(void)
{
    static struct location loc[3];
    static unsigned epoch, replay, adaptive, round_start, round_flushes;
    if (results.stage == STRESS) {
        results.stage = PRESSURE;
        for (unsigned i = 0; i < 3; i++) {
            struct task *t = &tasks[i];
            loc[i] = (struct location){&t->phys, &t->app->phys, t->va, t->app->va};
        }
    }
    volatile struct pressure_stats *stats = adaptive ? &results.affinity : &results.control;
    volatile struct trial *trial = &stats->trial[epoch];
    volatile struct sample *s = replay ? &trial->after : &trial->before;
    if (s->switches == TRACE) {
        s->elapsed_us = time_us_32() - started;
        s->flushes = results.flushes - start_flushes;
        stats->switch_flushes += s->flushes;
        CHECK(current == 2);
        if (!replay) {
            unsigned miss = results.samples[SPLIT].elapsed_us / results.samples[SPLIT].switches;
            unsigned hit = results.samples[SHARED].elapsed_us / results.samples[SHARED].switches;
            CHECK(miss > hit);
            if (adaptive) {
                regroup(trial, miss - hit);
                CHECK(trial->hot == ((epoch & 1) ? 23 : 12));
                stats->moved_pages += trial->moved_pages;
                stats->policy_us += trial->policy_us;
            }
            replay = 1;
            s = &trial->after;
        } else {
            if (!adaptive)
                CHECK(s->flushes == trial->before.flushes);
            CHECK(s->flushes <= trial->before.flushes);
            if (trial->moved_pages)
                CHECK(s->flushes < trial->before.flushes);
            if (epoch & 1) {
                release_buffers();
                stats->elapsed_us += time_us_32() - round_start;
                stats->total_flushes += results.flushes - round_flushes;
            }
            if (++epoch == EPOCHS) {
                CHECK(stats->compactions == EPOCHS / 2 && stats->rejects == EPOCHS / 2);
                if (adaptive) {
                    CHECK(stats->allocations == results.control.allocations);
                    CHECK(stats->compact_pages == results.control.compact_pages);
                    CHECK(stats->switch_flushes < results.control.switch_flushes);
                    results.stage = FINISHED;
                    done();
                }
                epoch = 0;
                adaptive = 1;
                stats = &results.affinity;
            }
            replay = 0;
            s = &stats->trial[epoch].before;
        }
    }
    if (!s->switches) {
        if (!replay && !(epoch & 1)) {
            pressure_init(loc, epoch / 2);
            activate(&tasks[current]);
            round_start = time_us_32();
            round_flushes = results.flushes;
            fragment(stats);
        }
        // Both passes start with the child mapped. Keep movement and
        // allocator maintenance outside the timed dispatch interval.
        activate(&tasks[current]);
        started = time_us_32();
        start_flushes = results.flushes;
    }
    // The middle task alternates with one of the fork siblings. Reverse
    // the preferred peer every epoch and replay the exact same sequence.
    unsigned step = s->switches++;
    unsigned hot = (epoch & 1) ? 2 : 0;
    unsigned next = 1;
    if (step & 1)
        next = (step % 16 == 15) ? (hot ^ 2) : hot;
    if (step + 1 == TRACE)
        next = 2;
    if (adaptive && !replay)
        observe(current, next);
    current = next;
    activate(&tasks[current]);
    return tasks[current].sp;
}

struct frame *schedule(struct frame *frame)
{
    static const unsigned rounds[] = {4000, 200, 200, 200, 4000, 200};
    if (frame) {
        struct task *t = &tasks[current];
        CHECK((unsigned)frame >= t->va + PAGE &&
              (unsigned)(frame + 1) <= t->va + SLOT);
        CHECK(frame->saved[5] == t->va);
        CHECK(frame->pc >= t->app->va && frame->pc < t->app->va + PAGE);
        unsigned n = ++t->sequence;
        unsigned expected = (n * 31 + t->id) ^ (((n - 1) * 37) % NODES);
        if (t->app == &programs[1]) {
            t->hash = (t->hash ^ expected) * 16777619u;
            expected = t->hash;
        }
        CHECK(frame->r0 == expected);
        results.checks++;
        t->sp = frame;
        frame->r0 = ~0u; // ordinary yield, distinct from either fork return
        if (results.stage == PRESSURE)
            return traffic();
        if (results.stage == STRESS) {
            if (current == 2) {
                if (++results.stress == 128) {
                    CHECK(results.guards == 3 && results.moves == 130);
                    return traffic();
                }
                move(t, t->phys == SPARE ? SPARE + SLOT : SPARE);
            }
            current ^= 2;
            activate(&tasks[current]);
            return tasks[current].sp;
        }
        volatile struct sample *s = &results.samples[results.stage];
        if (s->switches == rounds[results.stage]) {
            s->elapsed_us = time_us_32() - started;
            s->flushes = results.flushes - start_flushes;
            unsigned split = results.stage != SHARED && results.stage != REJOINED;
            CHECK(s->flushes == (split ? s->switches : 0));
            CHECK(current == 0);
            switch (++results.stage) {
            case SPLIT: move(&tasks[1], SPARE); break;
            case BOTH: move_text(&programs[1], TEXT_PHYS + 3 * PAGE); break;
            case TEXT_ONLY: move(&tasks[1], tasks[1].va - WINDOW); break;
            case REJOINED: move_text(&programs[1], TEXT_PHYS + PAGE); break;
            case FORKED: fork_task(); break;
            case STRESS:
                move(&tasks[2], SPARE + SLOT);
                current = 2;
                activate(&tasks[current]);
                return tasks[current].sp;
            }
        }
        s = &results.samples[results.stage];
        if (!s->switches) {
            started = time_us_32();
            start_flushes = results.flushes;
        }
        s->switches++;
        current = current ? 0 : (results.stage == FORKED ? 2 : 1);
    }
    activate(&tasks[current]);
    return tasks[current].sp;
}

int main(void)
{
    results.hz = clock_get_hz(clk_sys);
    results.psram = psram_get_size();
    CHECK(results.psram >= 8u << 20);
    flush();
    for (unsigned j = 0; j < 2; j++) {
        struct program *app = &programs[j];
        unsigned bytes = (unsigned)app->end - (unsigned)app->image;
        CHECK(bytes && bytes <= PAGE);
        for (unsigned i = 0; i < PAGE / 4; i++)
            REG(RAW + app->phys + 4*i) = i < bytes / 4 ? app->image[i] : 0;
    }
    __dsb();
    MAIR0 = 0xaa;
    launch(0);
    launch(1);
    tasks[0].sp->r1 = tasks[1].va;
    tasks[1].sp->r1 = tasks[0].va;
    REG(0xe000ed24) |= 1u << 16; // enable MemManage
    asm volatile ("svc 0" ::: "memory");
    __builtin_unreachable();
}
