//! GotoBLAS/BLIS-style GEMM: pack panels of A and B into contiguous buffers sized for L2/L3,
//! then run a 6×16 register-tile microkernel (12 AVX2 accumulators, one FMA per 8 lanes).
//!
//! Loop nest (from outside in): jc over NC columns → pc over KC depth → ic over MC rows
//! → jr over NR slivers → ir over MR slivers → microkernel over kc.

pub const MR: usize = 6;
pub const NR: usize = 16;
// Block sizes found by the autotuner (`lab autotune gemm`, then `lab autotune gemmcheck` on n = 256…4096,
// Ryzen 7 7840HS, run results/20261219-ryzen7840hs-t). The textbook choice (KC 256, MC 96, NC 3072: B sliver
// in L1, A block in L2) was 4–20% slower on every size; the grid search of stage 3 never tried MC < 48 or KC > 512.
// Why it works: a deep KC halves how often each C tile is loaded and stored; a short MC keeps the whole A block
// (24×512 floats, 48 KiB) next to the core, and the hardware prefetcher streams the B slivers well.
/// Depth of one packed panel: a KC×NR sliver of B is 32 KiB.
pub const KC: usize = 512;
/// Rows of A per packed block: MC×KC floats (48 KiB).
pub const MC: usize = 24;
/// Columns of B per packed block: KC×NC floats (8 MiB) stay in L3 (16 MiB on the 7840HS).
pub const NC: usize = 4096;

/// Cache block sizes. The defaults were measured on Zen 4; `lab autotune gemm` finds others for another CPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blocking {
    pub kc: usize,
    pub mc: usize,
    pub nc: usize,
}

impl Blocking {
    pub const DEFAULT: Blocking = Blocking {
        kc: KC,
        mc: MC,
        nc: NC,
    };

    /// Rounds MC up to a multiple of MR and NC to a multiple of NR, and keeps all ≥ 1 tile.
    pub fn normalized(self) -> Blocking {
        Blocking {
            kc: self.kc.max(1),
            mc: round_up(self.mc.max(MR), MR),
            nc: round_up(self.nc.max(NR), NR),
        }
    }
}

/// C (m×n) = A (m×k) · B (k×n), all row-major and contiguous; `c` is overwritten.
pub fn gemm(m: usize, k: usize, n: usize, a: &[f32], b: &[f32], c: &mut [f32]) {
    gemm_with(Blocking::DEFAULT, m, k, n, a, b, c);
}

pub fn gemm_with(blk: Blocking, m: usize, k: usize, n: usize, a: &[f32], b: &[f32], c: &mut [f32]) {
    assert!(
        a.len() == m * k && b.len() == k * n && c.len() == m * n,
        "gemm: shape mismatch"
    );
    gemm_generic::<MR, NR, _>(blk, m, k, n, a, k, b, n, c, n, kernel);
}

/// C (m×n, row stride ldc) = A (m×k, row stride lda) · B (k×n, row stride ldb): works on sub-blocks of
/// larger matrices without copying them (used by Strassen–Winograd on quadrants).
#[allow(clippy::too_many_arguments)]
pub fn gemm_strided(
    m: usize,
    k: usize,
    n: usize,
    a: &[f32],
    lda: usize,
    b: &[f32],
    ldb: usize,
    c: &mut [f32],
    ldc: usize,
) {
    gemm_generic::<MR, NR, _>(Blocking::DEFAULT, m, k, n, a, lda, b, ldb, c, ldc, kernel);
}

/// Smallest slice that holds a rows×cols block with row stride ld.
fn span(rows: usize, cols: usize, ld: usize) -> usize {
    if rows == 0 || cols == 0 {
        0
    } else {
        (rows - 1) * ld + cols
    }
}

/// Largest register tile of any kernel here (12×32 for AVX-512).
const TILE_MAX: usize = 12 * 32;

/// The loop nest shared by every microkernel: `kern(kc, a_sliver, b_sliver, tile)` writes the MR×NR tile.
#[allow(clippy::too_many_arguments)]
fn gemm_generic<const R: usize, const C: usize, K: Fn(usize, &[f32], &[f32], &mut [f32])>(
    blk: Blocking,
    m: usize,
    k: usize,
    n: usize,
    a: &[f32],
    lda: usize,
    b: &[f32],
    ldb: usize,
    c: &mut [f32],
    ldc: usize,
    kern: K,
) {
    assert!(
        lda >= k && ldb >= n && ldc >= n,
        "gemm: row stride shorter than a row"
    );
    assert!(
        a.len() >= span(m, k, lda) && b.len() >= span(k, n, ldb) && c.len() >= span(m, n, ldc),
        "gemm: shape mismatch"
    );
    assert!(R * C <= TILE_MAX);
    for i in 0..m {
        c[i * ldc..i * ldc + n].fill(0.0);
    }
    if m == 0 || n == 0 || k == 0 {
        return;
    }
    let kcb = blk.kc.max(1);
    let mcb = round_up(blk.mc.max(R), R);
    let ncb = round_up(blk.nc.max(C), C);
    let mut bp = vec![0.0f32; kcb.min(k) * round_up(ncb.min(n), C)];
    let mut ap = vec![0.0f32; kcb.min(k) * round_up(mcb.min(m), R)];
    let mut tile = [0.0f32; TILE_MAX];
    for jc in (0..n).step_by(ncb) {
        let nc = ncb.min(n - jc);
        for pc in (0..k).step_by(kcb) {
            let kc = kcb.min(k - pc);
            pack_b::<C>(b, ldb, pc, kc, jc, nc, &mut bp);
            for ic in (0..m).step_by(mcb) {
                let mc = mcb.min(m - ic);
                pack_a::<R>(a, lda, ic, mc, pc, kc, &mut ap);
                for jr in 0..nc.div_ceil(C) {
                    let bs = &bp[jr * C * kc..(jr + 1) * C * kc];
                    let cols = C.min(nc - jr * C);
                    for ir in 0..mc.div_ceil(R) {
                        let as_ = &ap[ir * R * kc..(ir + 1) * R * kc];
                        let rows = R.min(mc - ir * R);
                        kern(kc, as_, bs, &mut tile[..R * C]);
                        let (r0, c0) = (ic + ir * R, jc + jr * C);
                        for i in 0..rows {
                            let dst = &mut c[(r0 + i) * ldc + c0..(r0 + i) * ldc + c0 + cols];
                            for (d, &t) in dst.iter_mut().zip(&tile[i * C..i * C + cols]) {
                                *d += t;
                            }
                        }
                    }
                }
            }
        }
    }
}

/// AVX-512 tile: 12 rows × 32 columns (24 of the 32 zmm registers hold the accumulators).
pub const MR512: usize = 12;
pub const NR512: usize = 32;

/// True when this CPU runs AVX-512F (checked once; Zen 4, Ice Lake and newer server cores).
pub fn has_avx512() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *HAS.get_or_init(|| std::arch::is_x86_feature_detected!("avx512f"))
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

/// [`gemm_with`] on the 12×32 AVX-512 kernel; on a CPU without AVX-512 it falls back to the 6×16 kernel.
pub fn gemm512_with(
    blk: Blocking,
    m: usize,
    k: usize,
    n: usize,
    a: &[f32],
    b: &[f32],
    c: &mut [f32],
) {
    #[cfg(target_arch = "x86_64")]
    if has_avx512() {
        {
            assert!(
                a.len() == m * k && b.len() == k * n && c.len() == m * n,
                "gemm: shape mismatch"
            );
            return gemm_generic::<MR512, NR512, _>(blk, m, k, n, a, k, b, n, c, n, kernel512);
        }
    }
    gemm_with(blk, m, k, n, a, b, c)
}

/// Square product on the AVX-512 kernel (fallback: 6×16), default blocks.
pub fn packed512(n: usize, a: &[f32], b: &[f32], c: &mut [f32]) {
    crate::simple::check(n, a, b, c);
    gemm512_with(Blocking::DEFAULT, n, n, n, a, b, c);
}

pub fn packed(n: usize, a: &[f32], b: &[f32], c: &mut [f32]) {
    gemm(n, n, n, a, b, c);
}

/// Row bands of C on separate threads; each thread packs its own panels (no sharing, no locks).
pub fn packed_threads(n: usize, a: &[f32], b: &[f32], c: &mut [f32]) {
    // available_parallelism() reads cgroup files on Linux (tens of µs): ask once.
    static THREADS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let t = *THREADS.get_or_init(|| {
        std::thread::available_parallelism()
            .map(|x| x.get())
            .unwrap_or(1)
    });
    packed_threads_with(n, a, b, c, t);
}

/// Below this size starting threads (≈ 50–100 µs) costs more than the whole product.
pub const PAR_MIN_N: usize = 256;

pub fn packed_threads_with(n: usize, a: &[f32], b: &[f32], c: &mut [f32], threads: usize) {
    crate::simple::check(n, a, b, c);
    let band = round_up(n.div_ceil(threads.max(1)), MR).max(MR);
    if threads <= 1 || n < PAR_MIN_N || n <= band {
        return gemm(n, n, n, a, b, c);
    }
    std::thread::scope(|s| {
        for (ab, cb) in a.chunks(band * n).zip(c.chunks_mut(band * n)) {
            s.spawn(move || gemm(ab.len() / n, n, n, ab, b, cb));
        }
    });
}

/// Packs B[pc..pc+kc, jc..jc+nc] as slivers of NR columns: sliver-major, then depth, then column.
/// Columns past the edge are zero, so the kernel never needs a bounds branch.
fn pack_b<const NR: usize>(
    b: &[f32],
    ldb: usize,
    pc: usize,
    kc: usize,
    jc: usize,
    nc: usize,
    out: &mut [f32],
) {
    for s in 0..nc.div_ceil(NR) {
        let c0 = jc + s * NR;
        let w = NR.min(jc + nc - c0);
        let dst = &mut out[s * NR * kc..(s + 1) * NR * kc];
        for p in 0..kc {
            let row = &b[(pc + p) * ldb + c0..(pc + p) * ldb + c0 + w];
            let d = &mut dst[p * NR..(p + 1) * NR];
            d[..w].copy_from_slice(row);
            d[w..].fill(0.0);
        }
    }
}

/// Packs A[ic..ic+mc, pc..pc+kc] as slivers of MR rows: sliver-major, then depth, then row.
fn pack_a<const MR: usize>(
    a: &[f32],
    lda: usize,
    ic: usize,
    mc: usize,
    pc: usize,
    kc: usize,
    out: &mut [f32],
) {
    for s in 0..mc.div_ceil(MR) {
        let r0 = ic + s * MR;
        let h = MR.min(ic + mc - r0);
        let dst = &mut out[s * MR * kc..(s + 1) * MR * kc];
        for i in 0..MR {
            if i < h {
                let row = &a[(r0 + i) * lda + pc..(r0 + i) * lda + pc + kc];
                for (p, &x) in row.iter().enumerate() {
                    dst[p * MR + i] = x;
                }
            } else {
                for p in 0..kc {
                    dst[p * MR + i] = 0.0;
                }
            }
        }
    }
}

/// tile = Σ_p a[p·MR..][..MR] ⊗ b[p·NR..][..NR]  (rank-1 updates of a 6×16 register tile).
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx2",
    target_feature = "fma"
))]
#[inline]
fn kernel(kc: usize, a: &[f32], b: &[f32], tile: &mut [f32]) {
    use std::arch::x86_64::*;
    // These asserts make every pointer access below in bounds.
    assert!(a.len() >= kc * MR && b.len() >= kc * NR && tile.len() >= MR * NR);
    // SAFETY: AVX2 and FMA are enabled at compile time (cfg above); reads stay inside `a[..kc*MR]`
    // and `b[..kc*NR]` (asserted); stores write exactly MR*NR floats into `tile`.
    unsafe {
        let mut acc = [[_mm256_setzero_ps(); 2]; MR];
        let (mut pa, mut pb) = (a.as_ptr(), b.as_ptr());
        for _ in 0..kc {
            let b0 = _mm256_loadu_ps(pb);
            let b1 = _mm256_loadu_ps(pb.add(8));
            for (i, row) in acc.iter_mut().enumerate() {
                let ai = _mm256_set1_ps(*pa.add(i));
                row[0] = _mm256_fmadd_ps(ai, b0, row[0]);
                row[1] = _mm256_fmadd_ps(ai, b1, row[1]);
            }
            pa = pa.add(MR);
            pb = pb.add(NR);
        }
        for (i, row) in acc.iter().enumerate() {
            _mm256_storeu_ps(tile.as_mut_ptr().add(i * NR), row[0]);
            _mm256_storeu_ps(tile.as_mut_ptr().add(i * NR + 8), row[1]);
        }
    }
}

/// Portable fallback (other CPUs): same tile, plain loops.
#[cfg(not(all(
    target_arch = "x86_64",
    target_feature = "avx2",
    target_feature = "fma"
)))]
#[inline]
fn kernel(kc: usize, a: &[f32], b: &[f32], tile: &mut [f32]) {
    tile[..MR * NR].fill(0.0);
    for p in 0..kc {
        let (ap, bp) = (&a[p * MR..(p + 1) * MR], &b[p * NR..(p + 1) * NR]);
        for i in 0..MR {
            for j in 0..NR {
                tile[i * NR + j] += ap[i] * bp[j];
            }
        }
    }
}

/// Safe entry to the AVX-512 kernel: only reached after `has_avx512()` returned true.
#[cfg(target_arch = "x86_64")]
fn kernel512(kc: usize, a: &[f32], b: &[f32], tile: &mut [f32]) {
    assert!(a.len() >= kc * MR512 && b.len() >= kc * NR512 && tile.len() >= MR512 * NR512);
    assert!(has_avx512());
    // SAFETY: AVX-512F is present (asserted at run time); lengths asserted above.
    unsafe { kernel512_avx(kc, a, b, tile) }
}

/// tile = Σ_p a[p·12..][..12] ⊗ b[p·32..][..32]: 24 zmm accumulators, 2 loads of B and 12 broadcasts of A per step.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx512f")]
unsafe fn kernel512_avx(kc: usize, a: &[f32], b: &[f32], tile: &mut [f32]) {
    use std::arch::x86_64::*;
    // SAFETY (whole body): the caller checked AVX-512F and that a has kc·12, b kc·32 and tile 12·32 floats;
    // pa/pb advance by exactly 12/32 floats per step for kc steps.
    unsafe {
        let mut acc = [[_mm512_setzero_ps(); 2]; MR512];
        let (mut pa, mut pb) = (a.as_ptr(), b.as_ptr());
        for _ in 0..kc {
            let b0 = _mm512_loadu_ps(pb);
            let b1 = _mm512_loadu_ps(pb.add(16));
            for (i, row) in acc.iter_mut().enumerate() {
                let ai = _mm512_set1_ps(*pa.add(i));
                row[0] = _mm512_fmadd_ps(ai, b0, row[0]);
                row[1] = _mm512_fmadd_ps(ai, b1, row[1]);
            }
            pa = pa.add(MR512);
            pb = pb.add(NR512);
        }
        for (i, row) in acc.iter().enumerate() {
            _mm512_storeu_ps(tile.as_mut_ptr().add(i * NR512), row[0]);
            _mm512_storeu_ps(tile.as_mut_ptr().add(i * NR512 + 16), row[1]);
        }
    }
}

fn round_up(x: usize, m: usize) -> usize {
    x.div_ceil(m) * m
}

/// Reference library: `matrixmultiply` (BLIS-style, runtime CPU dispatch), single thread.
pub fn matrixmultiply(n: usize, a: &[f32], b: &[f32], c: &mut [f32]) {
    crate::simple::check(n, a, b, c);
    let s = n as isize;
    // SAFETY: a, b, c are n×n row-major (checked above): row stride n, column stride 1, and
    // `c` does not alias `a` or `b` (it is a distinct &mut).
    unsafe {
        matrixmultiply::sgemm(
            n,
            n,
            n,
            1.0,
            a.as_ptr(),
            s,
            1,
            b.as_ptr(),
            s,
            1,
            0.0,
            c.as_mut_ptr(),
            s,
            1,
        );
    }
}
