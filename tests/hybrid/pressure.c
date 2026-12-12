#include "abi.h"
#include "pressure.h"
#include "hardware/sync.h"
#include "pico/stdlib.h"

// A deliberately small arena within CS1. Each nonzero owner is a block
// index plus one. The first five blocks are live task images throughout.
#define BASE 0x200000u
#define PAGES 64u
#define PRIVATE (SLOT / PAGE)
#define LIVE 5u
#define REQUIRE(c) do { if (!(c)) pressure_error(__LINE__); } while (0)
struct block {
    unsigned phys, pages;
    unsigned *location;
};
static struct block blocks[PAGES];
static uint8_t owner[PAGES];
static struct location *tasks;
static unsigned edges[3][3], page_us;
static unsigned seed;

static unsigned random_word(void)
{
    seed ^= seed << 13;
    seed ^= seed >> 17;
    seed ^= seed << 5;
    return seed;
}

static volatile unsigned *raw(unsigned phys)
{
    return (volatile unsigned *)(0x1d000000u + phys);
}

static unsigned page(unsigned id)
{
    return (blocks[id].phys - BASE) / PAGE;
}

static unsigned gap(unsigned pages)
{
    unsigned free = 0;
    for (unsigned i = 0; i < PAGES; i++) {
        free = owner[i] ? 0 : free + 1;
        if (free == pages)
            return i + 1 - free;
    }
    return PAGES;
}

static void mark(unsigned id, unsigned dest)
{
    struct block *b = &blocks[id];
    REQUIRE(dest + b->pages <= PAGES);
    for (unsigned j = 0; j < b->pages; j++) {
        REQUIRE(!owner[dest+j]);
        owner[dest+j] = id + 1;
    }
    b->phys = BASE + dest * PAGE;
    if (b->location)
        *b->location = b->phys;
}

static void unmark(unsigned id)
{
    unsigned pos = page(id);
    for (unsigned j = 0; j < blocks[id].pages; j++) {
        REQUIRE(owner[pos+j] == id + 1);
        owner[pos+j] = 0;
    }
}

// Caller has drained the cache and is executing entirely from SRAM.
// Compaction slides downward, so a forward copy also handles overlap.
static void relocate(unsigned id, unsigned dest)
{
    struct block *b = &blocks[id];
    unsigned old = b->phys;
    if (old >= BASE && old < BASE + PAGES * PAGE) {
        REQUIRE(dest < page(id) || dest >= page(id) + b->pages);
        unmark(id);
    }
    mark(id, dest);
    volatile unsigned *src = raw(old), *dst = raw(b->phys);
    for (unsigned j = 0; j < b->pages * PAGE / 4; j++)
        dst[j] = src[j];
    __dsb();
}

void pressure_init(struct location locations[3], unsigned round)
{
    // Reset placement between paired trials. Stage outside the arena so
    // restoring an initial position never overwrites a live source.
    flush();
    if (tasks) {
        for (unsigned id = 0; id < LIVE; id++) {
            struct block *b = &blocks[id];
            unsigned tmp = 0x300000u + id * SLOT;
            unmark(id);
            for (unsigned j = 0; j < b->pages * PAGE / 4; j++)
                raw(tmp)[j] = raw(b->phys)[j];
            *b->location = tmp;
        }
        __dsb();
    }
    tasks = locations;
    seed = 0x2350u + round;
    unsigned start = time_us_32();
    for (unsigned id = 0; id < LIVE; id++) {
        unsigned *p = id < 3 ? tasks[id].data : tasks[id-3].code;
        blocks[id] = (struct block){*p, id < 3 ? PRIVATE : 1, p};
        relocate(id, 6 + ((id + round) % LIVE) * 10);
    }
    page_us = (time_us_32() - start) / (3 * PRIVATE + 2) + 1;

    // Outside the timed workload, verify the admission rules. One switch
    // cannot pay for a move, and fork siblings cannot share a data base.
    struct trial probe = {.before = {.switches = 1, .flushes = 1}};
    observe(0, 1);
    regroup(&probe, 100);
    REQUIRE(probe.hot == 12 && !probe.moved_pages);
    observe(0, 2);
    regroup(&probe, 100);
    REQUIRE(!probe.hot && !probe.moved_pages);
}

static void pattern(unsigned id, bool write)
{
    volatile unsigned *p = raw(blocks[id].phys);
    for (unsigned i = 0; i < blocks[id].pages * PAGE / 4; i++) {
        unsigned value = (id << 24) ^ i ^ 0xabc123u;
        if (write)
            p[i] = value;
        else
            REQUIRE(p[i] == value);
    }
}

static void compact(volatile struct pressure_stats *s)
{
    unsigned start = time_us_32(), dst = 0;
    for (unsigned i = 0; i < PAGES;) {
        if (!owner[i]) {
            i++;
            continue;
        }
        unsigned id = owner[i] - 1;
        REQUIRE(page(id) == i);
        if (i != dst) {
            relocate(id, dst);
            s->compact_pages += blocks[id].pages;
        }
        dst += blocks[id].pages;
        i += blocks[id].pages;
    }
    s->compact_us += time_us_32() - start;
    s->compactions++;
}

static bool allocate(unsigned id, unsigned n, volatile struct pressure_stats *s)
{
    unsigned pos = gap(n);
    if (pos == PAGES) {
        unsigned free = 0;
        for (unsigned i = 0; i < PAGES; i++)
            free += !owner[i];
        if (free < n) {
            s->rejects++;
            return false;
        }
        compact(s);
        pos = gap(n);
        REQUIRE(pos != PAGES);
    }
    blocks[id] = (struct block){.pages = n};
    mark(id, pos);
    pattern(id, true);
    s->allocations++;
    return true;
}

void fragment(volatile struct pressure_stats *s)
{
    flush();
    // Disturb the live layout between workloads, then fill all holes with
    // variable-size buffers. Force both real exhaustion and fragmentation.
    unsigned victim = random_word() % LIVE;
    unsigned dest = gap(blocks[victim].pages);
    REQUIRE(dest < PAGES);
    relocate(victim, dest);
    unsigned end = LIVE;
    while (gap(1) != PAGES) {
        unsigned n = 1 + random_word() % 4;
        if (gap(n) == PAGES)
            n = 1;
        REQUIRE(end < PAGES && allocate(end, n, s));
        end++;
    }
    REQUIRE(end < PAGES && !allocate(end, 1, s));
    unsigned parity = random_word() & 1;
    for (unsigned pos = 0; pos < PAGES;) {
        unsigned id = owner[pos] - 1;
        pos += blocks[id].pages;
        if (id >= LIVE) {
            parity ^= 1;
            if (parity)
                unmark(id);
        }
    }
    REQUIRE(gap(5) == PAGES && allocate(end, 5, s));
    // Keep the larger allocation and surviving buffers resident during
    // both measurements. Validate all of them before the next round.
    __dsb();
}

void release_buffers(void)
{
    flush();
    for (unsigned i = 0; i < PAGES; i++) {
        if (owner[i] > LIVE) {
            unsigned id = owner[i] - 1;
            pattern(id, false);
            unmark(id);
        }
    }
}

void observe(unsigned from, unsigned to)
{
    if (from < to)
        edges[from][to]++;
    else
        edges[to][from]++;
}

struct plan { unsigned a, b, da, db, cost; };

// Try all common translations, retaining either block in place when
// possible. Never overwrite a source or evict another live allocation.
static bool fits(unsigned id, unsigned dest)
{
    if (page(id) == dest)
        return true;
    if (dest + blocks[id].pages > PAGES)
        return false;
    for (unsigned i = 0; i < blocks[id].pages; i++)
        if (owner[dest+i])
            return false;
    return true;
}

static struct plan pair(unsigned a, unsigned b, int distance, const struct plan *reserved)
{
    struct plan best = {.cost = PAGES};
    if (a == b)
        return (struct plan){a,b,page(a),page(b),0};
    for (int x = 0; x < (int)PAGES; x++) {
        int y = x + distance;
        if (y < 0 || y >= (int)PAGES || !fits(a,x) || !fits(b,y))
            continue;
        if (x + blocks[a].pages > (unsigned)y && y + blocks[b].pages > (unsigned)x)
            continue;
        // A text destination is one page. It must not alias either
        // of the private slots selected by the data planner.
        if (reserved && reserved->cost < PAGES &&
            ((unsigned)x - reserved->da < PRIVATE || (unsigned)x - reserved->db < PRIVATE ||
             (unsigned)y - reserved->da < PRIVATE || (unsigned)y - reserved->db < PRIVATE))
            continue;
        unsigned cost = (page(a) == (unsigned)x ? 0 : blocks[a].pages) +
                        (page(b) == (unsigned)y ? 0 : blocks[b].pages);
        if (cost < best.cost)
            best = (struct plan){a,b,x,y,cost};
    }
    return best;
}

static void apply(struct plan p)
{
    if (page(p.a) != p.da)
        relocate(p.a, p.da);
    if (page(p.b) != p.db)
        relocate(p.b, p.db);
}

void regroup(volatile struct trial *trial, unsigned miss_us)
{
    unsigned start = time_us_32(), a = 0, b = 0, weight = 0;
    for (unsigned i = 0; i < 3; i++)
        for (unsigned j = i + 1; j < 3; j++) {
            if (tasks[i].data_va != tasks[j].data_va && edges[i][j] > weight) {
                a = i;
                b = j;
                weight = edges[i][j];
            }
            edges[i][j] = 0;
        }
    trial->hot = weight ? 10 * (a + 1) + b + 1 : 0;
    if (weight) {
        int delta = ((int)tasks[b].data_va - (int)tasks[a].data_va) / (int)PAGE;
        struct plan data = pair(a, b, delta, NULL);
        unsigned ca = tasks[a].code == tasks[0].code ? 3 : 4;
        unsigned cb = tasks[b].code == tasks[0].code ? 3 : 4;
        delta = ((int)tasks[b].code_va - (int)tasks[a].code_va) / (int)PAGE;
        struct plan code = pair(ca, cb, delta, &data);
        unsigned cost = data.cost + code.cost;
        // Assume even the cold edges will miss after moving the hot pair.
        unsigned cold = trial->before.switches - weight;
        unsigned misses = trial->before.flushes;
        if (cost && cost < PAGES && misses > cold &&
            (misses - cold) * miss_us > cost * page_us + miss_us) {
            flush();
            apply(data);
            apply(code);
            trial->moved_pages = cost;
        }
    }
    trial->policy_us = time_us_32() - start;
}
