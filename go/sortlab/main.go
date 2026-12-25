// sortlab — the Go side of algo-skill. Prints the same CSV columns as the Rust `lab` runner.
//
//	sortlab sort [--quick]
//	sortlab search [--quick]
//	sortlab graphs [--dist MAP] DIR   (maps from `lab dump-maps DIR`)
//	sortlab matrix [--quick] [--n N]
package main

import (
	"flag"
	"fmt"
	"os"
	"slices"
	"sort"
	"time"
)

func median(v []float64) float64 {
	slices.Sort(v)
	m := len(v) / 2
	if len(v)%2 == 1 {
		return v[m]
	}
	return (v[m-1] + v[m]) / 2
}

func measure(quick bool, prepare, run func()) (float64, int) {
	maxT, minS, maxS := 300*time.Millisecond, 5, 41
	if quick {
		maxT, minS, maxS = 60*time.Millisecond, 3, 9
	}
	prepare()
	run()
	var ts []float64
	var spent time.Duration
	for len(ts) < maxS && (len(ts) < minS || spent < maxT) {
		prepare()
		t := time.Now()
		run()
		dt := time.Since(t)
		spent += dt
		ts = append(ts, float64(dt.Nanoseconds()))
	}
	return median(ts), len(ts)
}

var sink uint64

var (
	nowFn   = time.Now
	sinceFn = time.Since
)

func main() {
	if len(os.Args) < 2 {
		fmt.Fprintln(os.Stderr, "usage: sortlab sort|search [--quick]")
		os.Exit(2)
	}
	cmd := os.Args[1]
	if cmd == "algos" {
		fmt.Println("lang,algo,extra_memory,stable")
		for _, a := range Algos() {
			fmt.Printf("go,%s,%s,%v\n", a.Name, a.Mem, a.Stable)
		}
		return
	}
	fs := flag.NewFlagSet(cmd, flag.ExitOnError)
	quick := fs.Bool("quick", false, "short run")
	only := fs.String("dist", "", "only this data shape (or map kind for graphs)")
	onlyN := fs.Int("n", 0, "only this matrix size")
	_ = fs.Parse(os.Args[2:])
	if cmd != "graphs" && cmd != "matrix" {
		fmt.Println("task,lang,algo,dist,n,ns_per_op,samples")
	}
	switch cmd {
	case "sort":
		benchSort(*quick, *only)
	case "search":
		benchSearch(*quick, *only)
	case "matrix":
		benchMatrix(*quick, *onlyN)
	case "graphs":
		if err := benchGraphs(fs.Arg(0), *only); err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
	default:
		os.Exit(2)
	}
}

func benchSort(quick bool, only string) {
	sizes := []int{8, 16, 24, 32, 48, 64, 96, 128, 256, 512, 1024, 2048, 4096, 8192, 16384, 65536, 262144}
	dists := Dists
	if quick {
		dists = []string{"random", "nearly_sorted"}
	} else {
		sizes = append(sizes, 1<<20, 1<<22)
	}
	if only != "" {
		dists = []string{only}
	}
	for _, d := range dists {
		for _, n := range sizes {
			k := max((1<<15)/n, 1)
			tmpl := make([]uint32, 0, k*n)
			for s := 0; s < k; s++ {
				tmpl = append(tmpl, Gen(d, n, uint64(1000+s))...)
			}
			work := make([]uint32, len(tmpl))
			for _, a := range Algos() {
				if n > a.MaxN {
					continue
				}
				ns, samples := measure(quick, func() { copy(work, tmpl) }, func() {
					for off := 0; off < len(work); off += n {
						a.F(work[off : off+n])
					}
				})
				fmt.Printf("sort,go,%s,%s,%d,%.4f,%d\n", a.Name, d, n, ns/float64(k*n), samples)
			}
		}
	}
}

func benchSearch(quick bool, only string) {
	sizes := []int{8, 16, 32, 64, 128, 256, 1024, 4096, 16384, 65536, 262144, 1 << 20}
	if !quick {
		sizes = append(sizes, 1<<22, 1<<24)
	}
	const Q = 8192
	sdists := []string{"random", "perlin", "few_unique"}
	if only != "" {
		sdists = []string{only}
	}
	for _, d := range sdists {
		for _, n := range sizes {
			a := Gen(d, n, 5)
			slices.Sort(a)
			r := &SplitMix64{9}
			qs := make([]uint32, Q)
			for i := range qs {
				if i%2 == 0 {
					qs[i] = a[r.Below(uint32(n))]
				} else {
					qs[i] = r.U32()
				}
			}
			run := func(name string, f func(uint32) int) {
				ns, samples := measure(quick, func() {}, func() {
					acc := 0
					for _, x := range qs {
						acc += f(x)
					}
					sink += uint64(acc)
				})
				fmt.Printf("search,go,%s,%s,%d,%.4f,%d\n", name, d, n, ns/Q, samples)
			}
			run("slices_binary", func(x uint32) int { i, _ := slices.BinarySearch(a, x); return i })
			run("sort_search_closure", func(x uint32) int { return sort.Search(len(a), func(i int) bool { return a[i] >= x }) })
		}
	}
}
