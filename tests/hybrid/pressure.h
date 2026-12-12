#pragma once

#define EPOCHS 8
#define TRACE 1024
#define PAGE 4096u

struct sample { unsigned switches, flushes, elapsed_us; };
struct trial {
    struct sample before, after;
    unsigned hot, moved_pages, policy_us;
};
struct pressure_stats {
    unsigned compactions, compact_pages, allocations, rejects, compact_us;
    unsigned elapsed_us, switch_flushes, total_flushes, policy_us, moved_pages;
    struct trial trial[EPOCHS];
};

// Locations are byte offsets on CS1. Fork siblings point to the same text.
struct location {
    unsigned *data, *code;
    unsigned data_va, code_va;
};
void pressure_init(struct location locations[3], unsigned round);
void fragment(volatile struct pressure_stats *stats);
void observe(unsigned from, unsigned to);
void regroup(volatile struct trial *trial, unsigned miss_us);

void flush(void);
_Noreturn void pressure_error(unsigned line);
void release_buffers(void);
