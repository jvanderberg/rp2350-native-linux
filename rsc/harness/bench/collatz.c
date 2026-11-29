/* collatz.rs in C, for tcc: the same loops (no overflow checks). */
#include <stdio.h>

static int steps(int n) {
    int s = 0;
    while (n != 1) {
        if (n % 2 == 0)
            n = n / 2;
        else
            n = 3 * n + 1;
        s += 1;
    }
    return s;
}

int main(void) {
    int best = 0, best_n = 0, total = 0;
    for (int n = 1; n < 30000; n++) {
        int s = steps(n);
        total += s;
        if (s > best) {
            best = s;
            best_n = n;
        }
    }
    printf("collatz: %d with %d steps, %d in all\n", best_n, best, total);
    return 0;
}
