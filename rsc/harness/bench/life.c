/* life.rs in C, for tcc: the same loops (no bounds checks). */
#include <stdio.h>
#include <string.h>

#define N 32

struct world {
    unsigned char cells[N][N];
    unsigned generation;
};

static unsigned neighbours(const struct world *w, unsigned r, unsigned c) {
    unsigned n = 0;
    for (unsigned dr = 0; dr < 3; dr++)
        for (unsigned dc = 0; dc < 3; dc++) {
            if (dr == 1 && dc == 1)
                continue;
            unsigned rr = (r + N + dr - 1) % N;
            unsigned cc = (c + N + dc - 1) % N;
            if (w->cells[rr][cc])
                n += 1;
        }
    return n;
}

static void step(struct world *w) {
    unsigned char next[N][N];
    memset(next, 0, sizeof next);
    for (unsigned r = 0; r < N; r++)
        for (unsigned c = 0; c < N; c++) {
            unsigned n = neighbours(w, r, c);
            unsigned char alive = w->cells[r][c];
            next[r][c] = (alive && (n == 2 || n == 3)) || (!alive && n == 3);
        }
    memcpy(w->cells, next, sizeof next);
    w->generation += 1;
}

static unsigned alive(const struct world *w) {
    unsigned a = 0;
    for (unsigned r = 0; r < N; r++)
        for (unsigned c = 0; c < N; c++)
            if (w->cells[r][c])
                a += 1;
    return a;
}

int main(void) {
    struct world w;
    memset(&w, 0, sizeof w);
    unsigned seed = 12345;
    for (unsigned r = 0; r < N; r++)
        for (unsigned c = 0; c < N; c++) {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            w.cells[r][c] = seed % 3 == 0;
        }
    unsigned trace = 0;
    for (int g = 0; g < 150; g++) {
        step(&w);
        trace = (trace * 7 + alive(&w)) % 1000003;
    }
    printf("life: generation %u alive %u trace %u\n", w.generation, alive(&w), trace);
    return 0;
}
