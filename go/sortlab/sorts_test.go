package main

import (
	"math"
	"slices"
	"testing"
)

func TestAllAlgosSortAllShapes(t *testing.T) {
	for _, a := range Algos() {
		for _, d := range Dists {
			for _, n := range []int{0, 1, 2, 3, 16, 17, 100, 1000, 4097, 20000} {
				if n > a.MaxN {
					continue
				}
				in := Gen(d, n, 3)
				want := slices.Clone(in)
				slices.Sort(want)
				got := slices.Clone(in)
				a.F(got)
				if !slices.Equal(got, want) {
					t.Fatalf("%s on %s n=%d: not sorted", a.Name, d, n)
				}
			}
		}
	}
}

func TestSplitMixMatchesRust(t *testing.T) {
	r := &SplitMix64{1}
	if got := r.Next(); got != 0x910A2DEC89025CC1 {
		t.Fatalf("splitmix64(1) = %x", got)
	}
}

func TestAStarSmallMap(t *testing.T) {
	// 3x3, wall in the middle: corner cutting forbidden, so (0,0)->(2,2) goes around: 4 straight moves.
	m := &GridMap{W: 3, H: 3, Cell: []byte{1, 1, 1, 1, 0, 1, 1, 1, 1}}
	for _, bu := range []bool{false, true} {
		m.Cell[1], m.Cell[3] = 1, 1
		a := AStar{BottomUp: bu}
		if c, _ := a.Search(m, 0, 8); c != 40 {
			t.Fatalf("bottomUp=%v: cost %d, want 40", bu, c)
		}
		m.Cell[1], m.Cell[3] = 0, 0
		if c, _ := a.Search(m, 0, 8); c != ^uint32(0) {
			t.Fatalf("bottomUp=%v: expected unreachable, got %d", bu, c)
		}
	}
}

func TestHeapPopsAgree(t *testing.T) {
	r := &SplitMix64{7}
	for _, n := range []int{1, 2, 3, 10, 1000} {
		var x, y AStar
		for i := 0; i < n; i++ {
			v := r.Next() % 50 // many duplicates
			x.push(v)
			y.push(v)
		}
		prev := uint64(0)
		for k := 0; k < n; k++ {
			a, b := x.pop(), y.popBottomUp()
			if a != b || a < prev {
				t.Fatalf("n=%d step %d: textbook %d, bottom-up %d, prev %d", n, k, a, b, prev)
			}
			prev = a
		}
	}
}

func TestMatrixMatchesReference(t *testing.T) {
	if got := (&SplitMix64{1}).Next(); got != 0x910A2DEC89025CC1 {
		t.Fatalf("rng drift: %x", got)
	}
	for _, n := range []int{1, 3, 17, 64, 100, 300} {
		a, b := GenMatrix(n, 1), GenMatrix(n, 2)
		for _, al := range MatAlgos() {
			c := make([]float32, n*n)
			for i := range c {
				c[i] = float32(math.NaN())
			}
			al.F(n, a, b, c)
			if e := relError(n, a, b, c, n); !(e < 2e-6) {
				t.Errorf("%s n=%d: rel error %g", al.Name, n, e)
			}
		}
	}
}
