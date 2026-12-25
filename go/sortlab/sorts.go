package main

import (
	"slices"
	"sort"
)

func insertion(a []uint32) {
	for i := 1; i < len(a); i++ {
		x := a[i]
		j := i
		for j > 0 && a[j-1] > x {
			a[j] = a[j-1]
			j--
		}
		a[j] = x
	}
}

// quicksort: median-of-3 Hoare, insertion below 16, recursion on the smaller side only.
func quicksort(a []uint32) {
	for len(a) > 16 {
		n := len(a)
		m := (n - 1) / 2
		if a[m] < a[0] {
			a[m], a[0] = a[0], a[m]
		}
		if a[n-1] < a[0] {
			a[n-1], a[0] = a[0], a[n-1]
		}
		if a[n-1] < a[m] {
			a[n-1], a[m] = a[m], a[n-1]
		}
		p := a[m]
		i, j := -1, n
		for {
			for i++; a[i] < p; i++ {
			}
			for j--; a[j] > p; j-- {
			}
			if i >= j {
				break
			}
			a[i], a[j] = a[j], a[i]
		}
		l, r := a[:j+1], a[j+1:]
		if len(l) < len(r) {
			quicksort(l)
			a = r
		} else {
			quicksort(r)
			a = l
		}
	}
	insertion(a)
}

func radixLSD(a []uint32) {
	n := len(a)
	if n < 2 {
		return
	}
	var cnt [4][256]int
	for _, x := range a {
		cnt[0][x&255]++
		cnt[1][(x>>8)&255]++
		cnt[2][(x>>16)&255]++
		cnt[3][x>>24]++
	}
	buf := make([]uint32, n)
	src, dst := a, buf
	for pass := 0; pass < 4; pass++ {
		c := &cnt[pass]
		shift := uint(pass * 8)
		if c[(src[0]>>shift)&255] == n {
			continue
		}
		sum := 0
		for d := 0; d < 256; d++ {
			t := c[d]
			c[d] = sum
			sum += t
		}
		for _, x := range src {
			d := (x >> shift) & 255
			dst[c[d]] = x
			c[d]++
		}
		src, dst = dst, src
	}
	if &src[0] != &a[0] {
		copy(a, src)
	}
}

type Algo struct {
	Name   string
	F      func([]uint32)
	MaxN   int
	Mem    string
	Stable bool
}

func Algos() []Algo {
	const big = 1 << 62
	return []Algo{
		{"insertion", insertion, 8192, "O(1)", true},
		{"quicksort_cutoff16", quicksort, big, "O(log n) stack", false},
		{"radix_lsd", radixLSD, big, "O(n) + 16 KB", true},
		{"slices_sort_pdq", func(a []uint32) { slices.Sort(a) }, big, "O(log n)", false},
		{"sort_slice_reflect", func(a []uint32) { sort.Slice(a, func(i, j int) bool { return a[i] < a[j] }) }, big, "O(log n) + closure", false},
	}
}
