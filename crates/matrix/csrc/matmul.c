// algo-skill stage 3, C side: C = A * B for row-major n×n f32 matrices.
// Same contracts as the Rust versions: c is fully overwritten.
#include <stddef.h>
#include <string.h>

void lab_mm_naive_c(size_t n, const float *restrict a, const float *restrict b, float *restrict c) {
    for (size_t i = 0; i < n; i++)
        for (size_t j = 0; j < n; j++) {
            float s = 0.0f;
            for (size_t k = 0; k < n; k++) s += a[i * n + k] * b[k * n + j];
            c[i * n + j] = s;
        }
}

// i-k-j: the inner loop walks B and C rows contiguously, so the compiler vectorizes it.
void lab_mm_ikj_c(size_t n, const float *restrict a, const float *restrict b, float *restrict c) {
    memset(c, 0, n * n * sizeof(float));
    for (size_t i = 0; i < n; i++)
        for (size_t k = 0; k < n; k++) {
            const float aik = a[i * n + k];
            const float *restrict br = b + k * n;
            float *restrict cr = c + i * n;
            for (size_t j = 0; j < n; j++) cr[j] += aik * br[j];
        }
}

// Tiled i-k-j: a BS×BS block of B stays in L1/L2 while all rows of the A tile use it.
void lab_mm_blocked_c(size_t n, const float *restrict a, const float *restrict b, float *restrict c) {
    enum { BS = 64 };
    memset(c, 0, n * n * sizeof(float));
    for (size_t ii = 0; ii < n; ii += BS)
        for (size_t kk = 0; kk < n; kk += BS)
            for (size_t jj = 0; jj < n; jj += BS) {
                const size_t ie = ii + BS < n ? ii + BS : n;
                const size_t ke = kk + BS < n ? kk + BS : n;
                const size_t je = jj + BS < n ? jj + BS : n;
                for (size_t i = ii; i < ie; i++)
                    for (size_t k = kk; k < ke; k++) {
                        const float aik = a[i * n + k];
                        const float *restrict br = b + k * n;
                        float *restrict cr = c + i * n;
                        for (size_t j = jj; j < je; j++) cr[j] += aik * br[j];
                    }
            }
}
