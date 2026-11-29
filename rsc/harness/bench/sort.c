/* sort.rs in C, for tcc: the same four sorts (slices as pointer and
   length; no bounds checks). */
#include <stdio.h>
#include <string.h>

#define LEN 300

static void insertion(int *a, unsigned n) {
    for (unsigned i = 1; i < n; i++) {
        int x = a[i];
        unsigned j = i;
        while (j > 0 && a[j - 1] > x) {
            a[j] = a[j - 1];
            j -= 1;
        }
        a[j] = x;
    }
}

static void swap(int *a, unsigned i, unsigned j) {
    int t = a[i];
    a[i] = a[j];
    a[j] = t;
}

static void quicksort(int *a, unsigned n) {
    if (n <= 1)
        return;
    unsigned last = n - 1;
    swap(a, n / 2, last);
    int p = a[last];
    unsigned store = 0;
    for (unsigned i = 0; i < last; i++)
        if (a[i] < p) {
            swap(a, i, store);
            store += 1;
        }
    swap(a, store, last);
    quicksort(a, store);
    quicksort(a + store + 1, n - store - 1);
}

static void sift_down(int *a, unsigned root, unsigned end) {
    for (;;) {
        unsigned child = 2 * root + 1;
        if (child >= end)
            return;
        if (child + 1 < end && a[child] < a[child + 1])
            child += 1;
        if (a[root] >= a[child])
            return;
        swap(a, root, child);
        root = child;
    }
}

static void heapsort(int *a, unsigned n) {
    unsigned i = n / 2;
    while (i > 0) {
        i -= 1;
        sift_down(a, i, n);
    }
    unsigned end = n;
    while (end > 1) {
        end -= 1;
        swap(a, 0, end);
        sift_down(a, 0, end);
    }
}

static void merge_sort(int *a, unsigned n, int *buf) {
    if (n <= 1)
        return;
    unsigned mid = n / 2;
    merge_sort(a, mid, buf);
    merge_sort(a + mid, n - mid, buf);
    unsigned i = 0, j = mid, k = 0;
    while (i < mid && j < n) {
        if (a[i] <= a[j])
            buf[k] = a[i++];
        else
            buf[k] = a[j++];
        k += 1;
    }
    while (i < mid)
        buf[k++] = a[i++];
    while (j < n)
        buf[k++] = a[j++];
    for (unsigned t = 0; t < n; t++)
        a[t] = buf[t];
}

static int is_sorted(const int *a, unsigned n) {
    for (unsigned i = 1; i < n; i++)
        if (a[i - 1] > a[i])
            return 0;
    return 1;
}

static int same(const int *a, const int *b, unsigned n) {
    for (unsigned i = 0; i < n; i++)
        if (a[i] != b[i])
            return 0;
    return 1;
}

int main(void) {
    unsigned seed = 2463534242u, sum = 0;
    int ok = 1;
    for (unsigned round = 0; round < 20; round++) {
        int data[LEN], a[LEN], b[LEN], c[LEN], d[LEN], buf[LEN];
        for (unsigned i = 0; i < LEN; i++) {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            data[i] = (int)(seed % 1000) - 500;
        }
        memcpy(a, data, sizeof data);
        memcpy(b, data, sizeof data);
        memcpy(c, data, sizeof data);
        memcpy(d, data, sizeof data);
        memset(buf, 0, sizeof buf);
        insertion(a, LEN);
        quicksort(b, LEN);
        heapsort(c, LEN);
        merge_sort(d, LEN, buf);
        ok = ok && is_sorted(a, LEN) && same(a, b, LEN) && same(a, c, LEN) && same(a, d, LEN);
        for (unsigned i = 0; i < LEN; i++)
            sum = (sum ^ (unsigned)(a[i] + 500)) % 1000003 * 31 % 1000003;
        sum = sum % 1000003 + round;
    }
    printf("sort: ok %s checksum %u\n", ok ? "true" : "false", sum);
    return 0;
}
