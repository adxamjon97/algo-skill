/* algo-skill: the same A* (octile heuristic, no corner cutting, stamp-reset workspace) in C11. */
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct { uint32_t *g, *stamp, *closed; uint64_t *heap; size_t n, cap; uint32_t cur; } Ws;
static _Thread_local Ws ws; /* one workspace per thread, grown on demand (tests run in parallel) */

static int ws_reserve(size_t n) {
    if (ws.n >= n) return 1;
    free(ws.g); free(ws.stamp); free(ws.closed);
    ws.g = malloc(n * 4); ws.stamp = calloc(n, 4); ws.closed = calloc(n, 4);
    if (!ws.g || !ws.stamp || !ws.closed) { ws.n = 0; return 0; }
    ws.n = n; ws.cur = 0;
    return 1;
}

static int heap_push(size_t *len, uint64_t v) {
    if (*len == ws.cap) {
        size_t nc = ws.cap ? ws.cap * 2 : 1024;
        uint64_t *nh = realloc(ws.heap, nc * sizeof *nh);
        if (!nh) return 0;
        ws.heap = nh; ws.cap = nc;
    }
    size_t i = (*len)++;
    while (i > 0) {
        size_t p = (i - 1) / 2;
        if (ws.heap[p] <= v) break;
        ws.heap[i] = ws.heap[p]; i = p;
    }
    ws.heap[i] = v;
    return 1;
}

static uint64_t heap_pop(size_t *len) {
    uint64_t top = ws.heap[0], last = ws.heap[--(*len)];
    size_t i = 0, n = *len;
    for (;;) {
        size_t c = 2 * i + 1;
        if (c >= n) break;
        if (c + 1 < n && ws.heap[c + 1] < ws.heap[c]) c++;
        if (ws.heap[c] >= last) break;
        ws.heap[i] = ws.heap[c]; i = c;
    }
    if (n) ws.heap[i] = last;
    return top;
}

static inline int is_free(const uint8_t *cell, int w, int h, int x, int y) {
    return x >= 0 && y >= 0 && x < w && y < h && cell[(size_t)y * w + x] != 0;
}

static inline uint32_t octile(int ax, int ay, int bx, int by) {
    uint32_t dx = (uint32_t)abs(ax - bx), dy = (uint32_t)abs(ay - by);
    uint32_t lo = dx < dy ? dx : dy, hi = dx < dy ? dy : dx;
    return 14 * lo + 10 * (hi - lo);
}

/* Returns path cost or UINT32_MAX; *expanded receives the number of expanded nodes. */
uint32_t c_astar(const uint8_t *cell, int w, int h, uint32_t s, uint32_t t, uint32_t *expanded) {
    static const int DX[8] = {1, -1, 0, 0, 1, 1, -1, -1}, DY[8] = {0, 0, 1, -1, 1, -1, 1, -1};
    static const uint32_t STEP[8] = {10, 10, 10, 10, 14, 14, 14, 14};
    *expanded = 0;
    if (!ws_reserve((size_t)w * h)) return UINT32_MAX;
    if (++ws.cur == 0) { memset(ws.stamp, 0, ws.n * 4); memset(ws.closed, 0, ws.n * 4); ws.cur = 1; }
    const uint32_t cur = ws.cur;
    int tx = (int)(t % w), ty = (int)(t / w);
    size_t len = 0;
    ws.stamp[s] = cur; ws.g[s] = 0;
    if (!heap_push(&len, ((uint64_t)octile((int)(s % w), (int)(s / w), tx, ty) << 32) | s)) return UINT32_MAX;
    while (len) {
        uint32_t i = (uint32_t)heap_pop(&len);
        if (ws.closed[i] == cur) continue;
        ws.closed[i] = cur;
        (*expanded)++;
        uint32_t gi = ws.g[i];
        if (i == t) return gi;
        int x = (int)(i % w), y = (int)(i / w);
        for (int d = 0; d < 8; d++) {
            int nx = x + DX[d], ny = y + DY[d];
            if (!is_free(cell, w, h, nx, ny)) continue;
            if (d >= 4 && !(is_free(cell, w, h, nx, y) && is_free(cell, w, h, x, ny))) continue;
            uint32_t j = (uint32_t)ny * (uint32_t)w + (uint32_t)nx;
            uint32_t ng = gi + STEP[d] * cell[j];
            uint32_t gj = ws.stamp[j] == cur ? ws.g[j] : UINT32_MAX;
            if (ng < gj && ws.closed[j] != cur) {
                ws.stamp[j] = cur; ws.g[j] = ng;
                if (!heap_push(&len, ((uint64_t)(ng + octile(nx, ny, tx, ty)) << 32) | j)) return UINT32_MAX;
            }
        }
    }
    return UINT32_MAX;
}

/* ---- AL-9 experiment: why is the C version slower than Rust with the same expanded nodes? ----
 * Hypothesis 1: `ws` is a thread-local global and the heap pointer, length and capacity live in it. Every
 * uint64_t store into the heap may alias `ws.cap`/`ws.n` (size_t is also a 64-bit unsigned type), and every
 * uint32_t store into g/stamp/closed may alias `ws.cur`, so the compiler reloads them from TLS memory in the
 * inner loop. Fix: copy everything into locals (a struct that never escapes), write back at the end.
 * Hypothesis 2: Rust's BinaryHeap::pop moves the hole to the bottom with one comparison per level
 * ("bottom-up" sift, Wegener 1993) and then sifts the last element up a level or two; the textbook pop
 * above does two comparisons per level, the second one hard to predict. */

typedef struct { uint64_t *a; size_t len, cap; } Heap;

static inline int hpush(Heap *h, uint64_t v) {
    if (h->len == h->cap) {
        size_t nc = h->cap ? h->cap * 2 : 1024;
        uint64_t *nh = realloc(h->a, nc * sizeof *nh);
        if (!nh) return 0;
        h->a = nh; h->cap = nc;
    }
    uint64_t *a = h->a;
    size_t i = h->len++;
    while (i > 0) {
        size_t p = (i - 1) / 2;
        if (a[p] <= v) break;
        a[i] = a[p]; i = p;
    }
    a[i] = v;
    return 1;
}

static inline uint64_t hpop_textbook(Heap *h) {
    uint64_t *a = h->a;
    uint64_t top = a[0], last = a[--h->len];
    size_t i = 0, n = h->len;
    for (;;) {
        size_t c = 2 * i + 1;
        if (c >= n) break;
        if (c + 1 < n && a[c + 1] < a[c]) c++;
        if (a[c] >= last) break;
        a[i] = a[c]; i = c;
    }
    if (n) a[i] = last;
    return top;
}

static inline uint64_t hpop_bottom_up(Heap *h) {
    uint64_t *a = h->a;
    uint64_t top = a[0], last = a[--h->len];
    size_t n = h->len, i = 0;
    if (n == 0) return top;
    /* walk the hole down to a leaf along the smaller child: one comparison per level */
    size_t c = 1;
    while (c + 1 < n) {
        c += a[c + 1] < a[c];
        a[i] = a[c]; i = c; c = 2 * i + 1;
    }
    if (c < n) { a[i] = a[c]; i = c; }
    /* then put `last` in place by sifting it up (usually 0–2 steps: it came from the bottom) */
    while (i > 0) {
        size_t p = (i - 1) / 2;
        if (a[p] <= last) break;
        a[i] = a[p]; i = p;
    }
    a[i] = last;
    return top;
}

static inline uint32_t astar_local(const uint8_t *cell, int w, int h, uint32_t s, uint32_t t, uint32_t *expanded, int bottom_up) {
    static const int DX[8] = {1, -1, 0, 0, 1, 1, -1, -1}, DY[8] = {0, 0, 1, -1, 1, -1, 1, -1};
    static const uint32_t STEP[8] = {10, 10, 10, 10, 14, 14, 14, 14};
    *expanded = 0;
    if (!ws_reserve((size_t)w * h)) return UINT32_MAX;
    if (++ws.cur == 0) { memset(ws.stamp, 0, ws.n * 4); memset(ws.closed, 0, ws.n * 4); ws.cur = 1; }
    uint32_t *restrict g = ws.g, *restrict stamp = ws.stamp, *restrict closed = ws.closed;
    const uint32_t cur = ws.cur;
    Heap hp = { ws.heap, 0, ws.cap };
    uint32_t result = UINT32_MAX, exp = 0;
    int tx = (int)(t % w), ty = (int)(t / w);
    stamp[s] = cur; g[s] = 0;
    if (!hpush(&hp, ((uint64_t)octile((int)(s % w), (int)(s / w), tx, ty) << 32) | s)) goto done;
    while (hp.len) {
        uint32_t i = (uint32_t)(bottom_up ? hpop_bottom_up(&hp) : hpop_textbook(&hp));
        if (closed[i] == cur) continue;
        closed[i] = cur;
        exp++;
        uint32_t gi = g[i];
        if (i == t) { result = gi; break; }
        int x = (int)(i % w), y = (int)(i / w);
        for (int d = 0; d < 8; d++) {
            int nx = x + DX[d], ny = y + DY[d];
            if (!is_free(cell, w, h, nx, ny)) continue;
            if (d >= 4 && !(is_free(cell, w, h, nx, y) && is_free(cell, w, h, x, ny))) continue;
            uint32_t j = (uint32_t)ny * (uint32_t)w + (uint32_t)nx;
            uint32_t ng = gi + STEP[d] * cell[j];
            uint32_t gj = stamp[j] == cur ? g[j] : UINT32_MAX;
            if (ng < gj && closed[j] != cur) {
                stamp[j] = cur; g[j] = ng;
                if (!hpush(&hp, ((uint64_t)(ng + octile(nx, ny, tx, ty)) << 32) | j)) goto done;
            }
        }
    }
done:
    ws.heap = hp.a; ws.cap = hp.cap; /* keep the grown buffer for the next query */
    *expanded = exp;
    return result;
}

uint32_t c_astar_local(const uint8_t *cell, int w, int h, uint32_t s, uint32_t t, uint32_t *expanded) {
    return astar_local(cell, w, h, s, t, expanded, 0);
}

uint32_t c_astar_local_bu(const uint8_t *cell, int w, int h, uint32_t s, uint32_t t, uint32_t *expanded) {
    return astar_local(cell, w, h, s, t, expanded, 1);
}

/* ---- AL-20: the AL-16 layout in C. The map gets a one-cell wall border (copied on every call, as in the
 * Rust bench), so a neighbour is cell[i + off] with no x/y and no edge tests; the state of a cell is one
 * uint64_t: search stamp in the high 32 bits, closed flag in bit 31, g in bits 0..30. 8 B per cell. */

typedef struct { uint8_t *cell; uint64_t *st; size_t n; uint32_t cur; } Pad;
static _Thread_local Pad pad;

uint32_t c_astar_padded(const uint8_t *src, int w, int h, uint32_t s, uint32_t t, uint32_t *expanded) {
    *expanded = 0;
    const size_t pw = (size_t)w + 2, n = pw * ((size_t)h + 2);
    if (n >= UINT32_MAX) return UINT32_MAX;
    if (pad.n < n) {
        free(pad.cell); free(pad.st);
        pad.cell = malloc(n); pad.st = calloc(n, 8);
        if (!pad.cell || !pad.st) { free(pad.cell); free(pad.st); pad.cell = NULL; pad.st = NULL; pad.n = 0; return UINT32_MAX; }
        pad.n = n; pad.cur = 0;
    }
    uint8_t *restrict cell = pad.cell;
    uint64_t *restrict st = pad.st;
    memset(cell, 0, pw);
    memset(cell + (size_t)(h + 1) * pw, 0, pw);
    for (int y = 0; y < h; y++) {
        uint8_t *row = cell + (size_t)(y + 1) * pw;
        row[0] = 0; row[pw - 1] = 0;
        memcpy(row + 1, src + (size_t)y * w, (size_t)w);
    }
    if (++pad.cur == 0) { memset(st, 0, pad.n * 8); pad.cur = 1; }
    const uint64_t stamp = (uint64_t)pad.cur << 32;
    const uint32_t CLOSED = 1u << 31, GMASK = CLOSED - 1;
    const uint32_t ps = (s / w + 1) * (uint32_t)pw + s % w + 1, pt = (t / w + 1) * (uint32_t)pw + t % w + 1;
    const int tx = (int)(pt % pw), ty = (int)(pt / pw);
    const ptrdiff_t W = (ptrdiff_t)pw;
    const ptrdiff_t OFF[8] = {1, -1, W, -W, 1 + W, 1 - W, -1 + W, -1 - W};
    const ptrdiff_t OX[8] = {0, 0, 0, 0, 1, 1, -1, -1}, OY[8] = {0, 0, 0, 0, W, -W, W, -W};
    static const uint32_t STEP[8] = {10, 10, 10, 10, 14, 14, 14, 14};
    Heap hp = { ws.heap, 0, ws.cap };
    uint32_t result = UINT32_MAX, exp = 0;
    st[ps] = stamp;
    if (!hpush(&hp, ((uint64_t)octile(ps % pw, ps / pw, tx, ty) << 32) | ps)) goto done;
    while (hp.len) {
        uint32_t i = (uint32_t)hpop_bottom_up(&hp);
        uint64_t si = st[i];
        if ((uint32_t)si & CLOSED) continue;
        st[i] = si | CLOSED;
        exp++;
        uint32_t gi = (uint32_t)si & GMASK;
        if (i == pt) { result = gi; break; }
        for (int d = 0; d < 8; d++) {
            size_t j = (size_t)((ptrdiff_t)i + OFF[d]);
            uint32_t cj = cell[j];
            if (!cj) continue;
            if (d >= 4 && !(cell[(ptrdiff_t)i + OX[d]] && cell[(ptrdiff_t)i + OY[d]])) continue;
            uint32_t ng = gi + STEP[d] * cj;
            uint64_t sj = st[j];
            uint32_t gj = (sj >> 32) == pad.cur ? ((uint32_t)sj & GMASK) : GMASK;
            if (ng < gj && !((sj >> 32) == pad.cur && ((uint32_t)sj & CLOSED))) {
                st[j] = stamp | ng;
                uint32_t jj = (uint32_t)j;
                if (!hpush(&hp, ((uint64_t)(ng + octile(jj % pw, jj / pw, tx, ty)) << 32) | jj)) goto done;
            }
        }
    }
done:
    ws.heap = hp.a; ws.cap = hp.cap;
    *expanded = exp;
    return result;
}
