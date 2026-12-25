package main

// Stage 3, Go side: C = A·B for row-major n×n float32 matrices (same inputs as the Rust side).

import (
	"fmt"
	"math"
	"runtime"
	"sync"
)

// F64 is uniform in [0, 1), bit-identical to SplitMix64::next_f64 in Rust.
func (r *SplitMix64) F64() float64 { return float64(r.Next()>>11) * (1.0 / float64(uint64(1)<<53)) }

// GenMatrix gives n×n entries uniform in [-1, 1), the same stream as matrix::gen_matrix.
func GenMatrix(n int, seed uint64) []float32 {
	r := &SplitMix64{seed}
	m := make([]float32, n*n)
	for i := range m {
		m[i] = float32(r.F64()*2 - 1)
	}
	return m
}

type MatAlgo struct {
	Name string
	F    func(n int, a, b, c []float32)
	MaxN int
	Mem  string
}

func MatAlgos() []MatAlgo {
	return []MatAlgo{
		{"naive_ijk", mmNaive, 512, "O(1)"},
		{"ikj", mmIKJ, 1024, "O(1)"},
		{"blocked64", mmBlocked, 2048, "O(1)"},
		{"blocked64_goroutines", mmBlockedPar, 2048, "O(1)"},
	}
}

func mmNaive(n int, a, b, c []float32) {
	for i := 0; i < n; i++ {
		for j := 0; j < n; j++ {
			var s float32
			for k := 0; k < n; k++ {
				s += a[i*n+k] * b[k*n+j]
			}
			c[i*n+j] = s
		}
	}
}

// axpy: y += s·x. Re-slicing to the same length lets the compiler drop the bounds checks.
func axpy(s float32, x, y []float32) {
	x = x[:len(y)]
	for j := range y {
		y[j] += s * x[j]
	}
}

func mmIKJ(n int, a, b, c []float32) {
	clear(c)
	for i := 0; i < n; i++ {
		cr := c[i*n : (i+1)*n]
		for k := 0; k < n; k++ {
			axpy(a[i*n+k], b[k*n:(k+1)*n], cr)
		}
	}
}

func blockedRows(n, i0, i1 int, a, b, c []float32) {
	const bs = 64
	for ii := i0; ii < i1; ii += bs {
		ie := min(ii+bs, i1)
		for kk := 0; kk < n; kk += bs {
			ke := min(kk+bs, n)
			for jj := 0; jj < n; jj += bs {
				je := min(jj+bs, n)
				for i := ii; i < ie; i++ {
					cr := c[i*n+jj : i*n+je]
					for k := kk; k < ke; k++ {
						axpy(a[i*n+k], b[k*n+jj:k*n+je], cr)
					}
				}
			}
		}
	}
}

func mmBlocked(n int, a, b, c []float32) {
	clear(c)
	blockedRows(n, 0, n, a, b, c)
}

// mmBlockedPar splits C into row bands, one goroutine per CPU; bands never overlap, so no locks.
func mmBlockedPar(n int, a, b, c []float32) {
	clear(c)
	t := runtime.GOMAXPROCS(0)
	if n < 256 || t < 2 {
		blockedRows(n, 0, n, a, b, c)
		return
	}
	band := (n + t - 1) / t
	var wg sync.WaitGroup
	for i0 := 0; i0 < n; i0 += band {
		wg.Add(1)
		go func(i0 int) {
			defer wg.Done()
			blockedRows(n, i0, min(i0+band, n), a, b, c)
		}(i0)
	}
	wg.Wait()
}

// relError matches matrix::rel_error: Frobenius error over evenly spaced rows, exact rows in float64.
func relError(n int, a, b, c []float32, rows int) float64 {
	step := max(n/max(rows, 1), 1)
	exact := make([]float64, n)
	var num, den float64
	for i := 0; i < n; i += step {
		clear(exact)
		for k := 0; k < n; k++ {
			aik := float64(a[i*n+k])
			br := b[k*n : (k+1)*n]
			for j, x := range br {
				exact[j] += aik * float64(x)
			}
		}
		for j, e := range exact {
			d := float64(c[i*n+j]) - e
			num += d * d
			den += e * e
		}
	}
	return math.Sqrt(num / math.Max(den, math.SmallestNonzeroFloat64))
}

func benchMatrix(quick bool, onlyN int) {
	fmt.Println("task,lang,algo,n,ns,gflops,rel_err,mem,samples")
	sizes := []int{16, 32, 64, 128, 256, 512, 1024}
	if !quick {
		sizes = append(sizes, 2048)
	}
	if onlyN > 0 {
		sizes = []int{onlyN}
	}
	for _, n := range sizes {
		a, b := GenMatrix(n, 1), GenMatrix(n, 2)
		c := make([]float32, n*n)
		for _, al := range MatAlgos() {
			if n > al.MaxN {
				continue
			}
			ns, samples := measureMin(quick, 3, func() { al.F(n, a, b, c) })
			e := relError(n, a, b, c, min(n, 32))
			fmt.Printf("matmul,go,%s,%d,%.0f,%.3f,%.3e,%s,%d\n", al.Name, n, ns, 2*math.Pow(float64(n), 3)/ns, e, al.Mem, samples)
		}
	}
}

// measureMin is measure() with a smaller minimum sample count for slow runs.
func measureMin(quick bool, minS int, run func()) (float64, int) {
	maxT, maxS := 400e6, 21
	if quick {
		maxT, maxS = 60e6, 9
	}
	run()
	var ts []float64
	spent := 0.0
	for len(ts) < maxS && (len(ts) < minS || spent < maxT) {
		ns := timeNs(run)
		spent += ns
		ts = append(ts, ns)
	}
	return median(ts), len(ts)
}

func timeNs(f func()) float64 {
	t := nowFn()
	f()
	return float64(sinceFn(t).Nanoseconds())
}
