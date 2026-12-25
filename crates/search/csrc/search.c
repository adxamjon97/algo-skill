/* algo-skill: branchless lower bound in C (Khuong & Morin, "Array layouts for comparison-based searching", 2017). */
#include <stddef.h>
#include <stdint.h>

size_t c_lower_bound_branchless(const uint32_t *a, size_t n, uint32_t x) {
    if (n == 0) return 0;
    const uint32_t *base = a;
    while (n > 1) {
        size_t half = n / 2;
        base = (base[half - 1] < x) ? base + half : base; /* cmov, no branch to mispredict */
        n -= half;
    }
    return (size_t)(base - a) + (*base < x);
}
