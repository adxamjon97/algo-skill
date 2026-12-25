package main

import (
	"math"
	"slices"
)

// SplitMix64 — the same generator as lab-core/src/rng.rs, so inputs have the same shape in every language.
type SplitMix64 struct{ s uint64 }

func (r *SplitMix64) Next() uint64 {
	r.s += 0x9E3779B97F4A7C15
	z := r.s
	z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9
	z = (z ^ (z >> 27)) * 0x94D049BB133111EB
	return z ^ (z >> 31)
}

func (r *SplitMix64) U32() uint32 { return uint32(r.Next() >> 32) }

func (r *SplitMix64) Below(b uint32) uint32 { return uint32((uint64(r.U32()) * uint64(b)) >> 32) }

var Dists = []string{"random", "sorted", "reversed", "nearly_sorted", "few_unique", "perlin"}

func Gen(dist string, n int, seed uint64) []uint32 {
	r := &SplitMix64{seed}
	v := make([]uint32, n)
	switch dist {
	case "few_unique":
		for i := range v {
			v[i] = r.Below(16) * 0x0F0F0F0F
		}
		return v
	case "perlin":
		p := newPerlin(seed)
		scale := 16.0 / math.Max(float64(n), 1)
		for i := range v {
			y := p.fbm(float64(i)*scale, 4)
			jitter := r.Below(1 << 12)
			v[i] = uint32(math.Min(math.Max(y*0.5+0.5, 0), 1)*float64(math.MaxUint32>>13))*4096 + jitter
		}
		return v
	}
	for i := range v {
		v[i] = r.U32()
	}
	switch dist {
	case "sorted":
		slices.Sort(v)
	case "reversed":
		slices.Sort(v)
		slices.Reverse(v)
	case "nearly_sorted":
		slices.Sort(v)
		if n >= 2 {
			swaps := max(n/100, 1)
			for k := 0; k < swaps; k++ {
				i, j := r.Below(uint32(n)), r.Below(uint32(n))
				v[i], v[j] = v[j], v[i]
			}
		}
	}
	return v
}

type perlin struct{ perm [512]uint8 }

func newPerlin(seed uint64) *perlin {
	var p [256]uint8
	for i := range p {
		p[i] = uint8(i)
	}
	r := &SplitMix64{seed ^ 0xA5A55A5A}
	for i := 255; i >= 1; i-- {
		j := r.Below(uint32(i + 1))
		p[i], p[j] = p[j], p[i]
	}
	pl := &perlin{}
	for i := range pl.perm {
		pl.perm[i] = p[i&255]
	}
	return pl
}

func fade(t float64) float64 { return t * t * t * (t*(t*6-15) + 10) }

func grad(h uint8, x float64) float64 {
	g := (float64(h&7) + 1) / 8
	if h&8 == 0 {
		return g * x
	}
	return -g * x
}

func (p *perlin) noise(x float64) float64 {
	xi := math.Floor(x)
	xf := x - xi
	i := int(int64(xi) & 255)
	ga := grad(p.perm[i], xf)
	gb := grad(p.perm[i+1], xf-1)
	return ga + fade(xf)*(gb-ga)
}

func (p *perlin) fbm(x float64, oct int) float64 {
	sum, amp, freq := 0.0, 1.0, 1.0
	for k := 0; k < oct; k++ {
		sum += amp * p.noise(x*freq)
		amp *= 0.5
		freq *= 2
	}
	return sum
}
