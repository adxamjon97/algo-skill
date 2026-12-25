/* algo-skill: the same sorting algorithms as in Rust, written in C11, for a fair cross-language comparison. */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

void c_insertion(uint32_t *a, size_t n) {
    for (size_t i = 1; i < n; i++) {
        uint32_t x = a[i];
        size_t j = i;
        while (j > 0 && a[j - 1] > x) { a[j] = a[j - 1]; j--; }
        a[j] = x;
    }
}

static inline void swap_u32(uint32_t *a, uint32_t *b) { uint32_t t = *a; *a = *b; *b = t; }

/* Median-of-3 Hoare quicksort; ranges shorter than `cutoff` are finished by insertion sort. */
static void quick(uint32_t *a, size_t n, size_t cutoff) {
    while (n > cutoff && n > 1) {
        size_t m = (n - 1) / 2; /* never the last element, so j < n-1 and both sides shrink */
        if (a[m] < a[0]) swap_u32(&a[m], &a[0]);
        if (a[n - 1] < a[0]) swap_u32(&a[n - 1], &a[0]);
        if (a[n - 1] < a[m]) swap_u32(&a[n - 1], &a[m]);
        uint32_t p = a[m];
        size_t i = (size_t)-1, j = n;
        for (;;) {
            do i++; while (a[i] < p);
            do j--; while (a[j] > p);
            if (i >= j) break;
            swap_u32(&a[i], &a[j]);
        }
        size_t left = j + 1;          /* [0, left) <= p <= [left, n) */
        if (left < n - left) { quick(a, left, cutoff); a += left; n -= left; }
        else { quick(a + left, n - left, cutoff); n = left; }
    }
    if (n > 1) c_insertion(a, n);
}

void c_quicksort(uint32_t *a, size_t n) { quick(a, n, 16); }

void c_radix(uint32_t *a, size_t n) {
    if (n < 2) return;
    uint32_t *buf = malloc(n * sizeof *buf);
    if (!buf) return;
    size_t cnt[4][256];
    memset(cnt, 0, sizeof cnt);
    for (size_t i = 0; i < n; i++) {
        uint32_t x = a[i];
        cnt[0][x & 255]++; cnt[1][(x >> 8) & 255]++; cnt[2][(x >> 16) & 255]++; cnt[3][x >> 24]++;
    }
    uint32_t *src = a, *dst = buf;
    for (int pass = 0; pass < 4; pass++) {
        size_t *c = cnt[pass];
        int shift = pass * 8;
        if (c[(src[0] >> shift) & 255] == n) continue; /* every key has the same digit: skip pass */
        size_t sum = 0;
        for (int d = 0; d < 256; d++) { size_t t = c[d]; c[d] = sum; sum += t; }
        for (size_t i = 0; i < n; i++) { uint32_t x = src[i]; dst[c[(x >> shift) & 255]++] = x; }
        uint32_t *t = src; src = dst; dst = t;
    }
    if (src != a) memcpy(a, src, n * sizeof *a);
    free(buf);
}

static int cmp_u32(const void *x, const void *y) {
    uint32_t a = *(const uint32_t *)x, b = *(const uint32_t *)y;
    return (a > b) - (a < b);
}

void c_qsort(uint32_t *a, size_t n) { qsort(a, n, sizeof *a, cmp_u32); }

/* Branchless 3-element sorting network: the compiler turns the ternaries into cmov. */
#define CSWAP(x, y) do { uint32_t lo = (x) < (y) ? (x) : (y); uint32_t hi = (x) < (y) ? (y) : (x); (x) = lo; (y) = hi; } while (0)
void c_sort3(uint32_t *p) {
    uint32_t a = p[0], b = p[1], c = p[2];
    CSWAP(a, b); CSWAP(b, c); CSWAP(a, b);
    p[0] = a; p[1] = b; p[2] = c;
}
