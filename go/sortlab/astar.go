package main

import (
	"encoding/binary"
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"time"
)

// GridMap is a map dumped by `lab dump-maps`: cells 0 = wall, 1..9 = cost of entering.
type GridMap struct {
	W, H    int
	Cell    []byte
	Queries [][3]uint32 // start, goal, expected optimal cost (from Rust Dijkstra)
}

func loadMap(path string) (*GridMap, error) {
	b, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}
	if len(b) < 16 || string(b[:4]) != "ALGM" {
		return nil, fmt.Errorf("%s: not an ALGM map", path)
	}
	w := int(binary.LittleEndian.Uint32(b[4:]))
	h := int(binary.LittleEndian.Uint32(b[8:]))
	off := 12 + w*h
	if w <= 0 || h <= 0 || len(b) < off+4 {
		return nil, fmt.Errorf("%s: truncated", path)
	}
	m := &GridMap{W: w, H: h, Cell: b[12:off]}
	k := int(binary.LittleEndian.Uint32(b[off:]))
	off += 4
	if len(b) < off+12*k {
		return nil, fmt.Errorf("%s: truncated queries", path)
	}
	for q := 0; q < k; q++ {
		var e [3]uint32
		for j := range e {
			e[j] = binary.LittleEndian.Uint32(b[off:])
			off += 4
		}
		if int(e[0]) >= w*h || int(e[1]) >= w*h {
			return nil, fmt.Errorf("%s: query out of range", path)
		}
		m.Queries = append(m.Queries, e)
	}
	return m, nil
}

// AStar keeps its arrays between queries; a generation stamp makes reset O(1).
type AStar struct {
	g, stamp, closed []uint32
	cur              uint32
	heap             []uint64
	// BottomUp selects the bottom-up pop (AL-9: one comparison per level, as Rust's BinaryHeap).
	BottomUp bool
}

var dx8 = [8]int{1, -1, 0, 0, 1, 1, -1, -1}
var dy8 = [8]int{0, 0, 1, -1, 1, -1, 1, -1}
var step8 = [8]uint32{10, 10, 10, 10, 14, 14, 14, 14}

func (m *GridMap) free(x, y int) bool {
	return x >= 0 && y >= 0 && x < m.W && y < m.H && m.Cell[y*m.W+x] != 0
}

func octile(ax, ay, bx, by int) uint32 {
	dx, dy := ax-bx, ay-by
	if dx < 0 {
		dx = -dx
	}
	if dy < 0 {
		dy = -dy
	}
	lo, hi := dx, dy
	if lo > hi {
		lo, hi = hi, lo
	}
	return uint32(14*lo + 10*(hi-lo))
}

func (a *AStar) push(v uint64) {
	if v>>63 != 0 {
		panic("astar: heap key must be < 2^63")
	}
	a.heap = append(a.heap, v)
	i := len(a.heap) - 1
	for i > 0 {
		p := (i - 1) / 2
		if a.heap[p] <= v {
			break
		}
		a.heap[i] = a.heap[p]
		i = p
	}
	a.heap[i] = v
}

func (a *AStar) pop() uint64 {
	h := a.heap
	top, last := h[0], h[len(h)-1]
	h = h[:len(h)-1]
	i, n := 0, len(h)
	for {
		c := 2*i + 1
		if c >= n {
			break
		}
		if c+1 < n && h[c+1] < h[c] {
			c++
		}
		if h[c] >= last {
			break
		}
		h[i] = h[c]
		i = c
	}
	if n > 0 {
		h[i] = last
	}
	a.heap = h
	return top
}

// popBottomUp walks the hole to a leaf along the smaller child (one comparison per level), then sifts the
// last element up; it usually moves 0–2 levels because it came from the bottom.
func (a *AStar) popBottomUp() uint64 {
	h := a.heap
	top, last := h[0], h[len(h)-1]
	h = h[:len(h)-1]
	a.heap = h
	n := len(h)
	if n == 0 {
		return top
	}
	i, c := 0, 1
	for c+1 < n {
		// Branch-free "pick the smaller child": keys are < 2^63 (f < 2^31 in the high half), so the wrapped
		// difference has its top bit set exactly when h[c+1] < h[c]. An `if` here compiled to a branch that
		// mispredicts half the time and ate the whole gain (measured).
		c += int((h[c+1] - h[c]) >> 63)
		h[i] = h[c]
		i, c = c, 2*c+1
	}
	if c < n {
		h[i] = h[c]
		i = c
	}
	for i > 0 {
		p := (i - 1) / 2
		if h[p] <= last {
			break
		}
		h[i] = h[p]
		i = p
	}
	h[i] = last
	return top
}

// Search returns the optimal cost (or MaxUint32) and the number of expanded nodes.
func (a *AStar) Search(m *GridMap, s, t uint32) (uint32, int) {
	n := m.W * m.H
	if len(a.g) != n {
		a.g, a.stamp, a.closed, a.cur = make([]uint32, n), make([]uint32, n), make([]uint32, n), 0
	}
	a.cur++
	cur := a.cur
	a.heap = a.heap[:0]
	tx, ty := int(t)%m.W, int(t)/m.W
	a.stamp[s], a.g[s] = cur, 0
	a.push(uint64(octile(int(s)%m.W, int(s)/m.W, tx, ty))<<32 | uint64(s))
	expanded := 0
	for len(a.heap) > 0 {
		var i uint32
		if a.BottomUp {
			i = uint32(a.popBottomUp())
		} else {
			i = uint32(a.pop())
		}
		if a.closed[i] == cur {
			continue
		}
		a.closed[i] = cur
		expanded++
		gi := a.g[i]
		if i == t {
			return gi, expanded
		}
		x, y := int(i)%m.W, int(i)/m.W
		for d := 0; d < 8; d++ {
			nx, ny := x+dx8[d], y+dy8[d]
			if !m.free(nx, ny) || (d >= 4 && !(m.free(nx, y) && m.free(x, ny))) {
				continue
			}
			j := uint32(ny*m.W + nx)
			ng := gi + step8[d]*uint32(m.Cell[j])
			gj := ^uint32(0)
			if a.stamp[j] == cur {
				gj = a.g[j]
			}
			if ng < gj && a.closed[j] != cur {
				a.stamp[j], a.g[j] = cur, ng
				a.push(uint64(ng+octile(nx, ny, tx, ty))<<32 | uint64(j))
			}
		}
	}
	return ^uint32(0), expanded
}

// PaddedAStar (AL-20) is the AL-16 layout: the map copied with a one-cell wall border, so a neighbour is
// cell[i+off] with no x/y and no edge tests, and the state of a cell is one uint64 (stamp in the high 32
// bits, closed flag in bit 31, g in bits 0..30): 8 B per cell. Uses the bottom-up pop of AStar.
type PaddedAStar struct {
	AStar
	cell []uint8
	st   []uint64
	pcur uint32
}

func (a *PaddedAStar) Search(m *GridMap, s, t uint32) (uint32, int) {
	pw := m.W + 2
	n := pw * (m.H + 2)
	if n >= 1<<32-1 {
		panic("astar: map too large for u32 indices")
	}
	if len(a.cell) != n {
		a.cell, a.st, a.pcur = make([]uint8, n), make([]uint64, n), 0
	}
	cell, st := a.cell, a.st
	clear(cell[:pw])
	clear(cell[(m.H+1)*pw:])
	for y := 0; y < m.H; y++ {
		row := cell[(y+1)*pw : (y+2)*pw]
		row[0], row[pw-1] = 0, 0
		copy(row[1:pw-1], m.Cell[y*m.W:(y+1)*m.W])
	}
	a.pcur++
	if a.pcur == 0 {
		clear(st)
		a.pcur = 1
	}
	cur := a.pcur
	stamp := uint64(cur) << 32
	const closedBit, gmask = uint64(1) << 31, uint64(1)<<31 - 1
	ps := (int(s)/m.W+1)*pw + int(s)%m.W + 1
	pt := (int(t)/m.W+1)*pw + int(t)%m.W + 1
	tx, ty := pt%pw, pt/pw
	off := [8]int{1, -1, pw, -pw, 1 + pw, 1 - pw, -1 + pw, -1 - pw}
	ox := [8]int{0, 0, 0, 0, 1, 1, -1, -1}
	oy := [8]int{0, 0, 0, 0, pw, -pw, pw, -pw}
	a.heap = a.heap[:0]
	st[ps] = stamp
	a.push(uint64(octile(ps%pw, ps/pw, tx, ty))<<32 | uint64(ps))
	expanded := 0
	for len(a.heap) > 0 {
		i := int(uint32(a.popBottomUp()))
		si := st[i]
		if si&closedBit != 0 {
			continue
		}
		st[i] = si | closedBit
		expanded++
		gi := uint32(si & gmask)
		if i == pt {
			return gi, expanded
		}
		for d := 0; d < 8; d++ {
			j := i + off[d]
			cj := cell[j]
			if cj == 0 || (d >= 4 && (cell[i+ox[d]] == 0 || cell[i+oy[d]] == 0)) {
				continue
			}
			ng := gi + step8[d]*uint32(cj)
			sj := st[j]
			gj, closed := uint32(gmask), false
			if uint32(sj>>32) == cur {
				gj, closed = uint32(sj&gmask), sj&closedBit != 0
			}
			if ng < gj && !closed {
				st[j] = stamp | uint64(ng)
				a.push(uint64(ng+octile(j%pw, j/pw, tx, ty))<<32 | uint64(j))
			}
		}
	}
	return ^uint32(0), expanded
}

// benchGraphs prints the extended graphs CSV rows for every map file in dir (verifying every cost).
func benchGraphs(dir, only string) error {
	files, _ := filepath.Glob(filepath.Join(dir, "*.map"))
	sort.Strings(files)
	fmt.Println("task,lang,algo,map,size,ns_per_query,expanded_avg,peak_open_max,cost_ratio_max,mem,samples")
	type searcher interface {
		Search(m *GridMap, s, t uint32) (uint32, int)
	}
	for v := 0; v < 3; v++ {
		var a searcher = &AStar{BottomUp: v == 1}
		name, mem := "astar", "12 B/cell + heap"
		switch v {
		case 1:
			name = "astar_bu"
		case 2:
			a, name, mem = &PaddedAStar{}, "astar_padded", "8 B/cell + bordered map copy + heap"
		}
		for _, f := range files {
			base := strings.TrimSuffix(filepath.Base(f), ".map")
			kind, size, _ := strings.Cut(base, "-")
			if only != "" && kind != only {
				continue
			}
			m, err := loadMap(f)
			if err != nil {
				return err
			}
			exp := 0
			for _, q := range m.Queries {
				c, e := a.Search(m, q[0], q[1])
				if c != q[2] {
					return fmt.Errorf("%s: go A* cost %d, expected %d", base, c, q[2])
				}
				exp += e
			}
			var times []float64
			start := time.Now()
			for len(times) < 3 || (len(times) < 15 && time.Since(start) < 400*time.Millisecond) {
				t0 := time.Now()
				for _, q := range m.Queries {
					c, _ := a.Search(m, q[0], q[1])
					sink += uint64(c)
				}
				times = append(times, float64(time.Since(t0).Nanoseconds())/float64(len(m.Queries)))
			}
			fmt.Printf("graphs,go,%s,%s,%s,%.1f,%.1f,0,1.0000,%s,%d\n", name, kind, size, median(times), float64(exp)/float64(len(m.Queries)), mem, len(times))
		}
	}
	return nil
}
