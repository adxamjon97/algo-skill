---
name: "algo-skill"
description: "Use when designing, writing, optimizing or reviewing code (Rust, C, Go, 1C/BSL, Python) or logic circuits: algorithms by Big O and measurement, gates and minimization, numerical methods, SIMD/cache, solvers, Clean Architecture."
---

# Algorithms, Big O, patterns and Clean Architecture

Checkable engineering rules distilled from *Grokking Algorithms* (Bhargava), *Introduction to Algorithms* (CLRS),
*The Algorithm Design Manual* (Skiena), *Design Patterns* (GoF), *Refactoring* (Fowler), *Clean Code* and
*Clean Architecture* (R. Martin), *Domain-Driven Design* (Evans), Hexagonal / Ports & Adapters (Cockburn).

Algorithm reference: **e-maxx.ru/algo** (Russian original) and its maintained English translation
**cp-algorithms.com** (sections: algebra, data structures, DP, strings, linear algebra, combinatorics, numerical
methods, geometry, graphs, misc). When explaining or implementing a classic algorithm, cite the matching
cp-algorithms page and check the implementation against it.

Use it in three modes:

- **Design**: before code, write the problem as input → output, sizes (n, m) and limits (time, memory, latency),
  then pick structure + algorithm from sections 2–4 and layering from section 7.
- **Optimize**: follow the loop in section 5. Never optimize without a measurement.
- **Review**: walk the checklist in section 9; report each finding as `rule id → where → why → fix`.

**Knowledge base first.** Measured numbers, intervals, formulas, proofs and code live in small linked notes in
the `kb/` folder of this plugin, `../../kb/` from this file (Russian, one topic per file, tags, LaTeX, Mermaid). Do not load all of them: find the task
in section 16, read only that note and the notes it links. This file keeps the rules.

Rules are ranked **MUST** (correctness or order-of-magnitude cost), **SHOULD** (default unless a reason is written
down), **MAY** (good practice).

---

## 1. Big O: how to analyse

| Rule | What to do |
|------|------------|
| O1 MUST | State n (and m, k…) explicitly: "n = rows in the document, m = catalog items". Big O without named variables is meaningless. |
| O2 MUST | Count the worst case by default; say "amortized" (Vec push, hash insert) or "expected" (hash lookup, quicksort) when that is what you mean. |
| O3 MUST | Nested loops multiply, sequential steps add, keep the dominant term: O(n) + O(n log n) = O(n log n). |
| O4 MUST | A call inside a loop costs its own Big O times the loop: `list.contains()` in a loop is O(n·m), a DB query in a loop is n round trips. |
| O5 SHOULD | Recursion: write the recurrence. T(n)=2T(n/2)+O(n) → O(n log n); T(n)=T(n-1)+O(1) → O(n) with O(n) stack; T(n)=2T(n-1) → O(2ⁿ). Master theorem for a·T(n/b)+f(n). |
| O6 SHOULD | Count space too: extra arrays, recursion depth, cloned strings, materialized query results. |
| O7 SHOULD | Constants matter at small n and in hot loops: cache misses, allocation, I/O and network dominate CPU. O(n) over a Vec usually beats O(log n) over a pointer tree for n < ~100. |
| O8 MAY | Know the scale: at ~10⁸ simple ops/s, n=10⁶ allows O(n log n), n=10⁴ allows O(n²), n≤20 allows O(2ⁿ), n≤10 allows O(n!). |
| O9 MUST | No measurement, no optimization (section 5). |
| O10 MUST | Find the crossover, not just the winner: the "better" Big O loses at small n (measured: at n = 1000 a monotonic deque was 12× slower than rescanning, merge-sort inversions barely beat O(n²)). Precompute only when queries amortize it (sparse table pays off after ~500 queries). |
| O11 SHOULD | Sequential memory beats random memory: sort + two pointers O(n log n) was 2–3× faster than a hash set O(n) at every n; O(log n) structures (Fenwick, DSU, binary lifting) slow 5–13× from n = 10³ to 10⁶ once they leave L2/L3. |

Growth ladder (best → worst): O(1) < O(log n) < O(√n) < O(n) < O(n log n) < O(n²) < O(n³) < O(2ⁿ) < O(n!).

## 2. Data structure choice

| Need | Use | Cost | Avoid |
|------|-----|------|-------|
| Index by position, iterate | Array / `Vec` / 1C `Массив` | get O(1), push O(1) amortized, insert middle O(n) | linked list (cache-hostile) |
| Membership / lookup by key | Hash map/set (`HashMap`, `HashSet`, 1C `Соответствие`) | O(1) expected | linear search in a loop |
| Ordered keys, range queries, min/max | B-tree / `BTreeMap`, sorted array + binary search | O(log n) | re-sorting after every insert |
| Always take the smallest/largest | Binary heap (`BinaryHeap`) | push/pop O(log n), peek O(1) | sorting the whole list each time |
| FIFO / BFS frontier | Queue / `VecDeque` | O(1) both ends | `Vec::remove(0)` (O(n)) |
| LIFO / undo / DFS | Stack / `Vec` | O(1) | recursion deeper than ~10⁴ |
| Relations between entities | Graph as adjacency list (`Vec<Vec<usize>>`, map of lists) | O(V+E) space | adjacency matrix for sparse graphs |
| Connected groups, merge sets | Union-Find (DSU) with path compression | ~O(1) amortized | repeated BFS |
| Prefix search, autocomplete | Trie / sorted array + binary search | O(len) | scanning all strings |
| Range sums, sliding stats | Prefix sums, Fenwick / segment tree | O(1) / O(log n) | recomputing each window |
| Range min/max/gcd, static data | Sparse table | O(1) query, O(n log n) memory | rescanning; sparse table when n log n words do not fit RAM |
| Sliding-window max, next greater | Monotonic deque / stack | O(n) total | O(n·k) rescans |
| Nearest neighbour, d ≤ 10 | kd-tree / R-tree / BVH | ~O(log n) | brute force at d=2 (1800× slower) |
| Nearest neighbour, d > 10 (embeddings) | Random projection (JL) or quantization + SIMD brute force, HNSW | — | kd-tree: 12× slower than brute force at d=16 |
| Count distinct / membership at scale | HyperLogLog (~1% error), Bloom filter | O(1), KB of memory | HashSet when an estimate is enough (9000× more RAM) |
| Recent / bounded cache | LRU (hash map + list) | O(1) | unbounded maps |

MUST: in 1C, use `Соответствие` / `ТаблицаЗначений.Индексы` / `Найти` on an indexed column, or a query with a
temporary table and `ИНДЕКСИРОВАТЬ ПО`, instead of a loop with comparisons.

## 3. Algorithm toolbox (Grokking + standard)

| Problem shape | Algorithm | Complexity | Notes |
|---------------|-----------|-----------|-------|
| Find in sorted data, "smallest x such that…" | Binary search (also on the answer) | O(log n) | MUST write the loop invariant; `mid = lo + (hi-lo)/2`. |
| Sort | Built-in sort (pdqsort / Timsort) | O(n log n) | MUST NOT hand-write sort in production. Counting/radix sort when keys are small ints: O(n+k). |
| Split, solve halves, combine | Divide & conquer (merge sort, quicksort, quickselect) | O(n log n) / O(n) avg | Base case first (Grokking ch. 4). |
| Shortest path, unweighted | BFS | O(V+E) | Mark visited on enqueue, not on dequeue. |
| Explore all, cycles, topological order | DFS, Kahn's algorithm | O(V+E) | Dependency order of modules/migrations/build steps. |
| Shortest path, non-negative weights | Dijkstra with a heap | O((V+E) log V) | Negative weights → Bellman-Ford O(VE). All pairs, small V → Floyd–Warshall O(V³). |
| Minimum connection cost | Kruskal (sort + DSU) / Prim | O(E log E) | |
| Local best choice is globally best | Greedy (interval scheduling, Huffman) | usually O(n log n) | MUST argue why greedy is correct (exchange argument) or treat as approximation (set cover). |
| Overlapping subproblems + optimal substructure | Dynamic programming (knapsack, LCS, edit distance, coin change) | states × transitions | Write: state, transition, base, order, answer. Memoize first, then tabulate, then compress memory. |
| Pairs/ranges in an array | Two pointers, sliding window | O(n) | Replaces O(n²) double loops. |
| Count / dedupe / group | Hashing, frequency maps | O(n) | |
| Top-k | Heap of size k / quickselect | O(n log k) / O(n) | Not full sort. |
| Similar items, recommendations | k-NN with a feature distance | O(n·d) per query | Normalize features; index (KD-tree, ANN) for big n. |
| NP-hard (TSP, set cover, scheduling) | Constraint solver (section 3a) for exact answers at moderate size; heuristic / approximation / bounded search for huge size | — | Say it is NP-hard; give the ratio or the time cap. |
| Text search | KMP / Z / Aho-Corasick; regex for patterns | O(n+m) | |

### 3a. Constraint and optimization solvers (Z3 and friends)

When a problem is "find values that satisfy these rules" or "best values under these rules", describe it
declaratively and let a solver search, instead of hand-writing backtracking. Pick by the shape of the constraints:

| Shape | Solver | Use for |
|-------|--------|---------|
| Logic + integer/real arithmetic, bit-vectors, arrays, uninterpreted functions | **SMT: Z3** (`z3-solver` Python, `z3` Rust crate, C/C++ API), cvc5 | proving properties for **all** inputs, equivalence of a fast vs a reference function on bit-vectors, finding counterexamples, small puzzles, symbolic checks of formulas (e.g. a new matrix-multiplication scheme) |
| Pure boolean CNF, millions of clauses | **SAT**: CaDiCaL, Kissat (Rust: `varisat`, `splr`) | configuration, dependency resolution, bounded model checking |
| Integer variables with domains, all-different, intervals, no-overlap, cumulative | **CP-SAT (Google OR-Tools)** | scheduling, shift rosters, timetables, routing with side rules, packing |
| Linear objective + linear constraints, some integers | **MILP**: HiGHS (open, Rust `good_lp`), CBC, SCIP; commercial Gurobi/CPLEX | production planning, transport, assignment, budget allocation, cutting stock |
| Continuous, linear | LP (HiGHS, simplex / interior point) | flows, blending, relaxations and bounds |
| Nonlinear continuous | section 14 (N4) or IPOPT | fitting, engineering design |

- S1 MUST: first check whether a polynomial algorithm exists (shortest path, matching, max-flow, assignment via
  Hungarian, 2-SAT, interval scheduling). A solver on a problem with an O(n log n) answer is a smell.
- S2 MUST: always set a time limit and report status: optimal / feasible with gap / infeasible / unknown. Treat
  `unknown` (Z3 on nonlinear integer arithmetic is undecidable in general) as "no answer", never as "no solution".
- S3 SHOULD: model so propagation helps: tight variable bounds, global constraints (AllDifferent, NoOverlap,
  Cumulative) instead of pairwise inequalities, symmetry breaking (order identical items), no big-M when an
  indicator or interval variable exists. Scheduling: CP-SAT usually beats MILP; pure linear: MILP.
- S4 SHOULD: verify a solver's answer with a plain checker function in code (cheap, O(size)), and log the model size
  (variables, constraints) and solve time next to the result (O9).
- S5 SHOULD: use Z3 as a test oracle for optimized code: encode `fast(x) == reference(x)` over bit-vectors and ask
  for a counterexample; `unsat` is a proof for all inputs of that width (covers bit tricks like the magic-number
  exp/round of section 15, overflow, branch-free min/max).
- S6 MAY: incremental solving (push/pop, assumptions) when many similar queries share a model; warm starts (hints)
  from the previous plan in re-planning.
- S7 SHOULD: when the exact solver times out at the real size, fall back in order: solver with a gap limit →
  large-neighbourhood search (fix part, re-solve the rest) → metaheuristic (ES/GA/simulated annealing, section 14)
  → greedy; say which one produced the answer.
- 1C use: schedules, warehouse slotting, delivery routes and production plans are computed outside 1C (Python/Rust
  service with OR-Tools/HiGHS behind an HTTP service), 1C sends data and stores the plan; the checker of S4 runs on
  the 1C side too.

## 4. Recursion and correctness

- R1 MUST: every recursion has a base case that is reached; depth is bounded (convert to an explicit stack past ~10⁴).
- R2 MUST: loops state an invariant for binary search, two pointers, DP tables; check off-by-one at both ends.
- R3 SHOULD: test edge cases: empty, one element, two, all equal, sorted, reverse sorted, max size, negative/zero,
  Unicode, duplicates, overflow (use `checked_*`/`saturating_*` in Rust, `Окр` and explicit types in 1C money).
- R4 SHOULD: property-based tests (`proptest`) or a brute-force oracle for optimized algorithms.

## 5. Optimization loop

1. **Measure**: profile on realistic data (`cargo bench`/criterion, `perf`, flamegraph; 1C: Замер производительности,
   технологический журнал, план запроса). No numbers → no optimization (O9).
2. **Find the dominant cost**: usually I/O, queries, allocation, or one O(n²) loop. Amdahl: speeding up 10% of time
   gives at most 10%.
3. **Fix the algorithm first** (O(n²) → O(n log n)), then data layout, then micro-tuning.
4. **Typical wins**, in this order:
   - N+1 queries → one batched query / join / temp table (1C: query in a loop is a MUST-fix).
   - Linear lookups in a loop → hash map built once.
   - Repeated work → cache / memoize / precompute (prefix sums, indices).
   - Allocation in hot loops → reuse buffers, `with_capacity`, borrow instead of clone, `&str` over `String`.
   - Serial independent work → batch, stream, parallelize (`rayon`), but only CPU-bound work and after the above.
   - Read only what is needed: select columns, filter in the query, paginate, stream.
5. **Re-measure**, keep the benchmark, and write the before/after numbers in the PR or commit message.

MUST NOT: trade readability for a speed-up nobody measured; obscure code needs a comment with the measured gain.

## 6. Design patterns: when, and when not

| Pattern | Use when | Smell it fixes | Rust / 1C form |
|---------|----------|----------------|----------------|
| Strategy | Algorithm varies at runtime | `if type == …` chains | trait object / generic; 1C: common module per variant + dispatch map |
| Factory / Builder | Complex or validated construction | constructors with 6+ args | `Builder` + `build() -> Result`; 1C: `Новый Структура` with defaults |
| Adapter | Wrap an external API / legacy | external types leak into domain | trait impl over the client |
| Facade | Simplify a subsystem | callers know too many modules | one public module |
| Observer / events | Many reactions to one change | hard-coded callbacks | channels, event bus; 1C: подписки на события |
| Command | Undo, queue, log actions | actions tangled with UI | enum `Command` + `apply/undo` |
| State | Behaviour depends on a lifecycle state | boolean flag soup | enum + `match` (typestate in Rust) |
| Repository | Data access behind an interface | SQL in business logic | trait `Repo` + impls (DB, mock) |
| Decorator / middleware | Add logging, caching, retry | duplicated cross-cutting code | wrapper type implementing same trait |
| Template method | Fixed steps, variable parts | copy-pasted procedures | trait with default methods |

- P1 MUST: a pattern needs a current, concrete reason (two+ real variants, a test seam, an external boundary).
  No pattern "for the future" (YAGNI).
- P2 SHOULD: prefer composition over inheritance; prefer an enum + `match` over a trait object when the set of
  variants is closed.
- P3 SHOULD: name the pattern in the type or a comment so the reader recognizes it.

**SOLID as rules**: S — one reason to change per module; O — add variants by adding code, not editing switches;
L — implementations honour the contract (no surprise panics/exceptions); I — small traits/interfaces;
D — high-level policy depends on abstractions it owns. Plus DRY (after the third copy), KISS, YAGNI,
law of Demeter (no `a.b().c().d()` chains across modules).

- P4 MUST (priorities beat principles): security is never deferred by YAGNI (input checks, a budget on exponential
  search, a memory cap on pseudo-polynomial DP are written at once); an abstraction never goes into a hot loop
  (`dyn Trait` per element → generic or closed `enum` + `match`).
- P5 SHOULD (checkable signs): YAGNI — a parameter with one value at every call site, an interface with one impl and
  no test double, a dead branch; DRY — copies that must change together (reuse with `pub use`, extend the original;
  do not merge code that only looks alike and changes for different reasons); S — two reasons to edit one module;
  O — a `match`/`Выбор` on type edited for every new type; L — run the same test over every implementation
  (algo-skill dbbench compares checksums of all engines); I — `unimplemented!()` or empty methods; D — a rule that
  opens the DB, reads the clock or calls HTTP itself instead of taking data as a parameter.
- P6 SHOULD (KISS by measurement): prefer the standard library (`str::find` beat a hand KMP 2–3×; naive search
  equals KMP on random text) and keep the simpler code when an A/B shows no gain (Barrett lost to `%` in NTT).
  KISS never means keeping O(n²) on data that grows.

## 7. Clean Architecture

```
  [ Frameworks & drivers: UI (egui/QML/Weft, 1C forms), DB, HTTP, files, Telegram ]
        ↓ depends on
  [ Interface adapters: controllers, presenters, repositories impl, DTO mapping ]
        ↓ depends on
  [ Use cases / application: one operation each, orchestrates entities via ports ]
        ↓ depends on
  [ Entities / domain: rules and types, no I/O, no framework ]
```

- A1 MUST (dependency rule): source dependencies point inward only. Domain imports nothing from UI, DB, HTTP or
  framework crates. Check: `cargo tree` / `use` lines of the domain crate contain no `egui`, `sqlx`, `reqwest`.
- A2 MUST: ports (traits) are defined by the inner layer that needs them; adapters implement them outside.
- A3 MUST: business rules are testable without DB, network, UI or clock (inject `Clock`, `Repo`, `Http` traits).
- A4 SHOULD: one use case = one public function/struct with input and output types; UI calls use cases, never the DB.
- A5 SHOULD: map at boundaries: DB rows / JSON DTOs → domain types; do not pass framework types inward.
- A6 SHOULD: Rust workspace layout: `crates/<app>-core` (domain + use cases + ports), `crates/<app>-infra`
  (adapters), `apps/<app>` (UI, wiring/`main`), `crates/<app>-mock` (test doubles). 
- A7 SHOULD: 1C layout: domain logic in common modules (server, no forms), form modules only call them; HTTP
  services and external integrations isolated in their own modules; extensions keep overrides thin.
- A8 MAY: don't over-layer small tools: a 300-line script needs functions, not four layers. Scale the architecture
  with the lifetime and team size of the code.

Architecture smells: domain imports a framework; a "utils"/"common" module everyone depends on; circular module
dependencies; UI code running queries; a change in one feature edits five layers for no reason (missing use case).

## 8. Code quality rules (Clean Code, Refactoring)

- C1 SHOULD: functions do one thing, ≤ ~40 lines, ≤ 3–4 parameters (else a struct), one level of abstraction.
- C2 MUST: names say intent in domain words; no `data2`, `tmp`, `flag`.
- C3 MUST: errors are values (`Result`, typed errors with `thiserror`); no `unwrap()` outside tests and proven
  invariants; 1C: `Попытка` only around external calls, with logging, never swallowing.
- C4 SHOULD: make illegal states unrepresentable (enums, newtypes, `NonZero`, typestate).
- C6 SHOULD (conditions, stage 10): put checks that stop the work first and in sequence (guard clauses:
  invert the condition, return early; `if c {A} else {B}` ≡ `if !c {B} else {A}`), never nest them. Shorten a
  condition by laws: De Morgan, double negation, absorption a ∨ (a ∧ b) = a, Poretsky a ∨ (¬a ∧ b) = a ∨ b
  (a check the path already implies), factoring (a ∧ b) ∨ (a ∧ c) = a ∧ (b ∨ c). Measure cognitive complexity
  (+1 per change of && / || in reading order). When only results are known, rebuild the condition from the
  truth table: СДНФ/СКНФ → МДНФ (Quine–McCluskey) and МКНФ = ¬МДНФ(¬f) by De Morgan; Zhegalkin by the Pascal
  triangle (by hand) or Möbius (in code); pick the shortest by literals. algo-skill: `lab cond "<condition>"`
  prints all forms, the LaTeX derivation and the truth-table check (`reconstruct::logic`).
- C5 SHOULD: refactor with tests green at each step: extract function, introduce parameter object, replace
  conditional with polymorphism/enum, move function to the data it uses.

## 9. Review checklist

For each changed function or module, answer:

1. What are n and the Big O (time, space) of each hot path? Any O(n²) or worse on data that can grow? (O1–O4)
2. Any query, HTTP call, file read or allocation inside a loop? (section 5) In 1C also: dot-access to a reference
   in a loop and a common-module function with a query called per row (all three are N+1; measured: N+1 costs
   5–6× one query in PostgreSQL, 200× in DuckDB, 600× in ClickHouse, ≈1× only in in-process SQLite).
3. Is the data structure right for the dominant operation? (section 2)
4. Edge cases and invariants covered by tests? (R1–R4)
5. Does any dependency point outward (domain → UI/DB/framework)? (A1–A3)
6. Is each pattern justified by a present need? (P1)
7. Errors handled, not swallowed or unwrapped? (C3)
8. Was the optimization measured, with numbers recorded? (O9)

Report format: `O4 → sales.rs:142 → items.contains() inside order loop, O(n·m) → build HashSet once, O(n+m)`.

## 10. Learning path (stages)

Work through these in order; each stage ends with a short quiz and one task on the user's real code.

1. **Foundations**: Big O analysis (section 1), arrays, hash maps, stacks/queues, binary search, sorting, recursion.
2. **Algorithm catalogue** (e-maxx / cp-algorithms): graphs (BFS, DFS, Dijkstra, MST, topological sort),
   dynamic programming, strings (prefix function, Z, hashing), number theory, data structures (heap, DSU,
   Fenwick, segment tree).
3. **Code optimization in practice**: profiling, N+1 queries, allocation, caching; Rust (criterion, flamegraph)
   and 1C (замер производительности, план запроса) on real projects.
4. **Patterns and Clean Code**: GoF patterns, SOLID, refactoring steps (sections 6, 8).
5. **Clean Architecture**: layers, ports and adapters, dependency rule (section 7), applied to
   Rust workspaces and 1C extensions.
6. **Review practice**: run the checklist (section 9) on real project code and fix the findings.

The lab for all of this is the root of this repository (Rust workspace with C/C++/asm/Go sides, `lab <task>` benchmarks,
Russian lessons in `docs/`, notes in `kb/`). Its numbers come from a Ryzen 7 7840HS
(Zen 4): look them up before recommending an algorithm, re-measure on the target machine, and add a benchmark when a question has none.

## 11. Teaching / discussion mode

When the user wants to learn or discuss (in Uzbek or Russian): explain with a small concrete example first, then
the general rule, then its Big O, then one exercise. Use the Grokking style: pictures in words, step-by-step traces
of the algorithm on a 5–8 element input, and compare the naive and the better approach with numbers
(e.g. n = 1 000 000: linear 1 000 000 steps vs binary 20 steps).

## 12. Use proven discoveries, old and new

- D1 MUST: before writing a classic algorithm, check whether a better proven result exists: e-maxx/cp-algorithms,
  the standard library, and recent research (AI-found results included). Cite the source in a comment.
- D2 MUST: separate **practical** from **galactic** results. A better exponent with huge constants (e.g. the
  sub-n·log n integer multiplication of 2026, Coppersmith–Winograd-type matrix bounds) is not used in code;
  benchmark against the practical one.
- D3 SHOULD: known practical wins to reach for:
  - Sorting: hybrid sorts (pdqsort, introsort, Timsort, ipnsort in Rust std), sorting networks for tiny fixed n
    (AlphaDev 2023 sort3/sort5, merged into LLVM libc++), radix sort for integer keys.
  - Matrix multiply: blocked/tiled + SIMD kernels (BLIS/OpenBLAS style) first; Strassen-type only for large n;
    AlphaTensor (2022) and AlphaEvolve (2025, 4×4 complex with 48 multiplications) show such schemes are found by
    search, verify any formula by algebra and tests before use.
  - Linear systems Ax=b: LU/Cholesky O(n³) for dense small-medium n; CG/GMRES with a preconditioner for sparse
    or large; randomized methods (randomized Kaczmarz, sketch-and-project, sketched preconditioners, Derezinski
    et al. 2024–2025) for very large or approximate problems; Monte Carlo only when an estimate of a few entries
    is enough.
  - Integers: Karatsuba → Toom-Cook → FFT/NTT by size (GMP thresholds as reference).
- D5 SHOULD (piecewise choice, stage 10): when several implementations do the same job, use
  S(x) = min_i f_i(x) as a rule of 2–4 intervals fitted from measurements on a log grid: boundary where
  ln f − ln g crosses (interpolated on ln x), hysteresis ~5 % so noise makes no one-point intervals, report the
  regret max S/min (≤ 1.1 is good). Build the rule from the minimum of 3 runs and merge intervals narrower than
  ×2.83 when the loss is ≤ 15 %. algo-skill `autotune::piecewise`, `lab piecewise`, `lab piecewise-min`. Current
  Ryzen 7840HS rules are in kb/metod/kusochnyy-vybor.md (never copy old numbers from memory). Write derivations
  in LaTeX and decision graphs in Mermaid.
- D6 MUST (absorb what you meet): when other work (a new technology, library, paper, spec) shows an algorithm better
  than the one here: note the source, Big O and winning conditions; measure it against the current choice (same input,
  same checksum); if it wins, update the note in `kb/` and propose a pull request to this skill; if it loses, record that in one line. Unmeasured is marked
  "unmeasured". Take the idea, not the code, unless the licence allows copying.
- D4 SHOULD: for a hybrid, find crossover points by benchmark on the target machine and store them as named
  constants with the measured data next to them.
- D5 SHOULD: tune integer knobs (block sizes, thresholds) with an autotuner, not a hand grid: map each knob to
  [0, 1] (log scale for sizes), start from the default + ~8 Halton points, run Nelder–Mead, memoize points that
  round to the same integers, cap at ~40 real measurements, then re-measure default vs best interleaved ≥ 5 times
  (the minimum of noisy samples is biased low). A grid only searches where you put it: on Zen 4 the tuner found
  GEMM blocks KC 512 / MC 24 (+9–14%) outside the KC ≤ 512, MC ≥ 48 grid. If several runs give different
  "best" points with ≤ 2% gain, the surface is flat: keep the defaults.

## 13. Complexity-reduction catalogue (O(n²) → O(n log n) → O(n) → O(1))

Measured pairs (Ryzen 7840HS, algo-skill `docs/06-slozhnost.md`); each fast version must return the same checksum.

| Slow | Fast | Measured |
|------|------|----------|
| range sum by scan O(n) | prefix sums O(1) (2-D too; difference array for bulk adds) | ×1250 at 10⁵ |
| range min by scan | sparse table (idempotent ops) | ×2400 at 10⁵ |
| all pairs for a target sum O(n²) | sort + two pointers / hash | ×39 at 10⁴ |
| window max by rescan O(nk) | monotonic deque | ×20 at 10⁶, k=1000 |
| next greater by scan O(n²) | monotonic stack | ×950 at 10⁴ |
| max subarray over all starts | Kadane (use saturating add) | ×4860 at 10⁴ |
| inversions by pairs | merge-sort count | ×5 at 10⁴ |
| direct convolution O(n²) | FFT/NTT (pack a+ib, take Im(F²)/2) | ×12 at 10⁴; only ×2 at 10³ |
| LIS by DP O(n²) | patience + binary search | ×436 at 10⁴ |
| update + prefix by rescan | Fenwick tree | ×16 at 10⁴ |
| k-th ancestor by walking | binary lifting | ×1070 at 10⁵ |
| connectivity by BFS per query | DSU (path compression + rank) | ×2270 at 10⁴ |
| Fibonacci / linear recurrence by loop | fast doubling / matrix power | 20 ns vs 240 ms at 10⁸ |
| x^n by n multiplications | binary exponentiation | 140 ns vs 422 ms at 10⁸ |

The moves behind them: precompute; drop elements that can never be the answer (monotonic structures); two
pointers after sorting; hashing; count while merging; power-of-two trees (Fenwick, sparse table, lifting); DSU;
change of basis (FFT); DP + binary search; halving the exponent; probabilistic sketches. In 1C the same move is
"one query with a join or a temp table instead of a query per row".

## 14. Numerical methods that make programs faster

From algo-skill stage 5 (`docs/05-chislennye-metody.md`), Ryzen 7840HS, f32 unless noted.

- N1 SHOULD (expensive function in a hot loop): range reduction + minimax polynomial + build 2^k in the float
  bits. exp: 0.32 ns vs std 2.0 ns at 4e-7 error (degree 5; degree 3 gives 7.5e-5); tanh via fast exp 59×
  faster than std. Taylor without range reduction is useless (error 10⁴¹ at the edges). Lookup tables lost to the
  polynomial by 7–15× (gather does not vectorize); use tables only for > 50 ns functions or without FMA.
- N2 MUST (interpolation): never fit a high-degree polynomial on equispaced nodes (Runge: error 10⁵ at 41
  nodes). Use Chebyshev nodes + barycentric formula for smooth functions, cubic splines for measured data,
  Hermite tables (values + derivatives) for compact replacements of a function: 300× more accurate than linear
  at the same memory.
- N3 SHOULD (slow convergence): extrapolate instead of iterating more. Richardson: derivative to 3e-16 with step
  0.1. Romberg: 33 evaluations vs 65 537 for the trapezoid rule. Wynn ε / Aitken: 15 digits of π from 20 terms of
  a 1/n series.
- N4 SHOULD (minimum): with a gradient use it (Adam / CG / L-BFGS; Adam 24× fewer evaluations than Nelder–Mead
  on a κ = 10⁶ ellipsoid). Without a gradient: Brent in 1-D (15 evaluations vs golden 43), Nelder–Mead for
  d ≤ 10. Many local minima: ES/CMA-ES or restarts. Plain ES without a covariance fails on narrow valleys.
- N5 SHOULD (integrals, d ≥ 4): quasi-Monte Carlo (R-sequence or Halton) is 10–50× more accurate than plain
  Monte Carlo at the same cost; grids die at d ≥ 8. Antithetic pairs gave nothing on a symmetric integrand:
  measure.
- N6 MUST (high dimensions): distance contrast falls from 303 at d=2 to 0.08 at d=2048. Trees stop working
  above d ≈ 10. JL random ±1 projection keeps distances within ~1/√k (k=256: 15% distortion at 12.5% memory).
- N7 SHOULD (Ax = b): CG/PCG for SPD sparse or well-conditioned systems (11× faster than LU at n=1000, κ=14);
  multigrid for PDE grids (7 V-cycles at any size, 1M unknowns in 0.27 s); Newton–Schulz / Muon quintic for
  approximate inverses and orthogonalization; randomized SVD for low rank; Freivalds O(n²) to verify a product.

## 15. Low-level performance rules (measured)

- L1 MUST: check that the hot loop vectorized (time per element < 0.5 ns is a hint; read the asm when in doubt).
  Three things blocked vectorization of fast exp (1.3 ns → 0.2 ns once fixed): `&dyn Fn` in the benchmark (use
  generics), `f32::round()` (a libm call; use `round_ties_even`), and saturating `as i32` casts (build the bits
  with a safe magic-number trick instead).
- L2 SHOULD: write FMA explicitly (`mul_add` under `cfg(target_feature = "fma")`). Rust did not fuse a*b+c on its
  own; GCC did.
- L3 MUST: unpredictable branches in a hot loop cost more than extra comparisons. Heap pop with "bottom-up"
  sift (one comparison per level, branch-free child pick `c += a[c+1] < a[c]`, then sift the last element up)
  made C A* 13–16% faster than Rust. In Go the same code with `if` gave nothing: it needed
  `c += int((h[c+1]-h[c]) >> 63)` (keys < 2⁶³, asserted).
- L4 SHOULD: before blaming a language, compare the hot loops. A "C/Go is 1.3× slower than Rust" gap was the
  heap pop (above) plus pointer reloads: workspace pointers in a thread-local struct alias the stored data
  (uint64 vs size_t), so copy them into locals + `restrict` (5–10%).
- L5 SHOULD: GEMM-like kernels: pack panels, register-tile microkernel (6×16 AVX2 reached ~80% of Zen 4 peak, on
  par with `matrixmultiply`), tune cache blocks per CPU (D5), threads only above a size where spawn cost is
  noise (n ≥ 256), cache `available_parallelism()` once.
- L6 SHOULD: wider SIMD helps only with wider execution units. AVX-512 12×32 kernel: +5% on Zen 4
  (double-pumped 256-bit units), +38% on Intel Xeon. Dispatch at run time (`is_x86_feature_detected!`) and keep
  the AVX2 path.
- L7 SHOULD: Strassen-type schemes pay only when written without copies: Winograd's 15-addition variant, quadrants
  read in place through row strides, C quadrants as workspace (Boyer–Dumas–Pernet–Zhou schedule) gave +18% over
  plain GEMM at n = 4096 (old copying Strassen: −16%). Gate it by size (n ≥ 2048 on Zen 4) and accept ~20× larger
  relative error (4e-7 → 7.5e-6).
- L8 MUST (security first): every `unsafe` block sits behind asserts that make its pointer accesses in bounds,
  with a SAFETY comment; runtime-detected target features are asserted at the call. Clamp inputs of bit tricks
  (fast exp clamps to [-87, 87]). Thread-local scratch buffers instead of globals (a global C workspace raced
  under parallel tests). Priorities: security, then speed, then RAM, then code size and clarity.
- L9 SHOULD: VM benchmarks drift ±10% between runs. Compare variants inside one run, interleave them, take
  medians, and state the noise level next to small gains.

## 16. Knowledge base index (`../../kb/`)

Read the note for the task; each note has: short answer, when to use, Big O, measured intervals (Ryzen 7840HS),
formula/proof, code path, links. `kb/README.md` is the full table of contents with tags.

| Task | Note |
|------|------|
| how to measure, A/B two builds, noise | metod/izmerenie.md |
| choose an implementation by size, S(x) = min fᵢ | metod/kusochnyy-vybor.md |
| closed formula or loop, readability vs speed | metod/formula-ili-kod.md |
| Big O, master theorem | metod/big-o.md |
| tune 2–6 integer knobs | metod/avtotyuner.md |
| sort integers / hybrid sort / tiny arrays | sortirovka-poisk/{gibridnaya-sortirovka,radix-sort,sortiruyushchie-seti}.md |
| search sorted array (2^k trap, Eytzinger, interpolation) | sortirovka-poisk/{binarnyy-poisk,eytzinger,interpolyatsionnyy-poisk}.md |
| path finding: exact, ε-approximate, replanning | grafy/{a-star,weighted-a-star,jps,d-star-lite,bfs-dijkstra}.md |
| matrix multiply, Strassen, verify AB = C | matritsy/{gemm-packed,shtrassen-vinograd,freyvalds}.md |
| Ax = b: LU, CG, multigrid, Kaczmarz; rSVD, Newton–Schulz; HLL/Bloom | lineynye-sistemy/*.md |
| fast exp/tanh, interpolation, AAA, extrapolation, minimum, QMC, nearest neighbour | chislennye/*.md |
| range queries, window max, convolution, DSU, ancestors | slozhnost/*.md |
| x^e, base 2^w, addition chains, matrix power, Kitamasa, Bostan–Mori, Fibonacci, Montgomery | stepeni/*.md |
| big-integer multiply, RSA-CRT, primality (is_prime), sieves, Pollard, gcd/lcm/CRT, progressions | teoriya-chisel/*.md |
| where to put % m (lazy reduction 2.3–3.5×, negative remainder trap) | teoriya-chisel/modulnaya-arifmetika.md |
| simplify conditions, guard clauses, DNF/CNF, Zhegalkin, truth table, BDD | logika/*.md |
| substring search: KMP, Z, Rabin–Karp, std (hash collisions, quadratic DoS) | stroki/poisk-podstroki.md |
| segment tree, MST (Kruskal/Prim), toposort, SCC, 2-SAT | slozhnost/derevo-otrezkov.md, grafy/{ostovnoe-derevo,topo-scc-2sat}.md |
| NP-hard in practice: SAT/DPLL, knapsack DP vs branch-and-bound, budgets; AI-math news 2026 | np-trudnye/*.md |
| Codeforces tricks (binary search on answer, meet-in-the-middle, complement, small n → formula) | metod/priyomy-codeforces.md |
| which DB: PostgreSQL / SQLite / Turso / DuckDB / ClickHouse (measured) | bazy-dannyh/vybor-bazy.md |
| N+1, query in a loop, 1C virtual-table parameters, indexes, query formatting, cognitive complexity | bazy-dannyh/*.md |
| SOLID, KISS, DRY, YAGNI as checkable signs, Rust and 1C examples | printsipy/*.md |
| which bound blocks compression; entropy, H_k, MDL, δ/γ/b/z/g, what is proven | informatsiya/granitsy-szhatiya.md |
| build or improve a compressor: context mixing, range coder, SSE, dictionaries | informatsiya/kontekstnoe-smeshivanie.md |
| cache and layout, SIMD/inlining, branch-free, allocation, unsafe/security | nizkiy-uroven/*.md |

When a stage adds a result, add or update the note and its links, and keep this table in step.

## 17. Reconstructing functions; powers and recurrences (measured, algo-skill stage 8)

Boolean functions from a truth table (2ⁿ bits):
- F1 SHOULD: to **evaluate** a rule of n ≤ ~20 flags, store the truth table / bit mask and test one bit: 1.2 ns
  vs 4.7 ns for the nested-if chain (no unpredictable branches). 8 inputs = 32 bytes, 16 inputs = 8 KiB.
- F2 SHOULD: to **read or review** a rule, minimize it (Quine–McCluskey + essential primes + greedy cover):
  an access rule went from 1488 literals (canonical DNF) to 15. Exact minimization is exponential (1 s at 12
  random inputs, 100 s at 14); past that use Espresso, BDDs or SAT/Z3 (section 3a).
- F3 MAY: Zhegalkin polynomial (ANF) by the fast Möbius transform on 64-bit words, O(n·2ⁿ/64): 5300×
  faster than summing over subsets at n = 16, 20 inputs in 80 µs. Use for algebraic degree (crypto), XOR
  forms, branch-free circuits.

Powers and Fibonacci:
- F4 SHOULD: F(n) mod p by fast doubling (3 multiplications per bit), 2× faster than the 2×2 matrix power.
  Binet's float formula is exact only up to n = 70 (53-bit mantissa): never for exact values.
- F5 SHOULD: in modular exponentiation the cost is the division in `% m`, not the multiplication count.
  Montgomery form: 1.5–2× faster; choosing the Mersenne prime 2⁶¹−1 (reduce by shift + add): 2.9×.
  Sliding window saves 15% multiplications but only 2–6% time. Use 2⁶¹−1 for string/MinHash hashing.
- F6 SHOULD: n-th term of an order-k linear recurrence: Kitamasa (xⁿ mod the characteristic polynomial),
  O(k² log n), instead of the k×k matrix power O(k³ log n): 3.4× at k = 8, 55× at k = 128; with NTT
  polynomial multiplication O(k log k log n) for k ≥ ~500. The matrix power stays right for non-recurrence
  transitions (paths in a graph, Markov chains).

A numeric function from points:
- F7 SHOULD: functions with nearby poles, steep fronts, kinks or roots: rational approximation by AAA
  (Nakatsukasa–Sète–Trefethen 2018, greedy support points + SVD of the Loewner matrix): 6–13× fewer
  parameters than a Chebyshev polynomial at 1e-10 (Runge: 3 terms vs 119 nodes); |x| and √x reach
  1e-8 / 2e-10 with 30–64 terms where a 4096-node polynomial stops at 1e-4. Cluster the samples near the
  singularity (equispaced samples left |x| at 2.4e-4). For smooth functions (exp) a polynomial is simpler.
- F8 MUST: barycentric weights as products of node differences under/overflow past n ≈ 500 and return NaN;
  for Chebyshev nodes use the closed form wⱼ = (−1)ʲ·sin((2j+1)π/2n). When measuring max error, treat NaN as
  infinite (`f64::max` silently drops NaN).
- F9 SHOULD: a signal with no frequency above B is rebuilt **exactly** from 2B+1 equispaced samples by
  trigonometric interpolation / FFT (8e-15), where a cubic spline on the same samples is off by 0.12.
- F10 MAY: a signal with only k non-zero coefficients in some basis (DCT, wavelets): compressed sensing
  (OMP greedy + least squares, or LASSO) recovers it from ~6k random samples (k = 10, N = 256: 60 samples,
  0% failures; 4k samples: 80% failures). Uses: fewer sensor reads, filling gaps in data, faster MRI.

### 17a. Measured in algo-skill stage 9 (Ryzen 7840HS)

- **Grid algorithms: pad the grid with a wall border** instead of bounds checks in the hot loop. Neighbours become a fixed offset array `[1, -1, w, -w, w+1, ...]`, with no x/y and no edge tests. A* on Rust: -12...-26% against the old version and 6-17% faster than the best C, even when the padded copy (1 MB) is rebuilt on every call. A custom branch-free heap alone gave only about 2%: profile before you replace `BinaryHeap`. Packing the per-cell state into one u64 (search stamp, g, closed flag) gives -6...-15% and half the memory.
- **Never key a cache on a memory address** (pointer plus length). Freed memory is reused, and a new object of the same size gets the old cache. A test caught A* searching a stale map. Key on content, a version number, or do not cache.
- **Order-k linear recurrence at huge n:** Kitamasa O(k² log n) for k < 17 (already faster than the matrix power at k = 2), Bostan–Mori with NTT, O(k log k log n), from k = 17 (stage 11 re-measure); the companion matrix wins only for non-recurrence transitions. Bostan–Mori: a[n] = [x^n] P/Q; multiply P and Q by Q(-x), keep the even or odd coefficients, halve n. Measured ×3.9 at k = 64 and ×49 at k = 1024 (14 ms against 687 ms). NTT needs a prime of the form c·2^m + 1 (998244353). Any other modulus needs 3 NTT primes plus CRT (about ×3 the cost).
- **Boolean functions with more than 20 inputs: ROBDD** (unique table plus memoised apply). Variable order decides everything. Adders and comparators are O(n) nodes with interleaved bits (a < b over 128 inputs: 193 nodes) and O(2^n) with all of a before all of b (32 inputs: 131 072 nodes). The middle bit of a multiplier is exponential in every order, so use SAT/SMT (section 3a) instead. A walk costs about 4 ns against 0.6 ns for a truth table: at 20 inputs or fewer keep the table. Give the node store a budget and return an error, never grow without limit. Uses: equivalence of two rules (same node), counting allowed combinations (sat_count).

## 18. Logic gates, circuits and their optimization

For FPGA/ASIC, and for software that runs a circuit on 64–512 bits at once. Conditions and truth tables: C6, F1–F3,
17a (ROBDD). *Checked* = proved by Z3, Yosys SAT or exhaustive test. Timings: cloud Xeon, re-measure on the Ryzen.

- G1 MUST: name the cost model first. ASIC: area, delay, power (transistors: NOT 2, NAND2/NOR2 4, AND2/OR2 6, XOR2
  ~8–12; NAND or NOR alone is universal). FPGA: LUT count and depth (a 6-input LUT holds any function of 6 inputs).
  Software: instructions and dependency depth. MPC/FHE: AND gates (XOR is free).
- G2 SHOULD: identities (*checked*, 64-bit): MUX `b ^ ((b ^ c) & a)`; majority `(a&b) | (c & (a|b))`;
  `a + b = (a^b) + ((a&b) << 1)`; average without overflow `(a&b) + ((a^b) >> 1)`.
- G3 SHOULD (method by size): ≤ 4 inputs by hand: Karnaugh; ≤ ~12: Quine–McCluskey; more, two-level: Espresso; real
  circuits: multi-level And-Inverter Graph rewriting (ABC in Yosys); a tiny hot block: SAT exact synthesis (fewer
  gates until UNSAT, ~10–12 gates); a large finished circuit: window replacement (Simplifier, arXiv 2503.19103:
  about −4% on AIGs after `resyn2`, −30% with XOR in the basis).
- G4 MUST: do not stop at two levels, and allow XOR for parity, CRC, arithmetic. Parity of n: 2^(n−1) DNF products or
  n−1 XORs; for n = 8 Yosys gave 7 XOR cells vs 73 AND/NOT (*checked*).
- G5 SHOULD: use don't-cares (assert they cannot happen); share gates between outputs. Try the tool before hand work:
  "≥ 4 of 8" was 24 gates by hand, 23 cells from plain `sum >= 4`.

| Block | Practical form | Cost |
|-------|----------------|------|
| Full adder | p=a⊕b, q=b⊕c, s=p⊕c, carry=(p∨q)⊕s | 5 gates (*checked*) |
| Adder | ripple / Kogge–Stone prefix | 64 bits: 317 gates, depth ~128 / 1091, depth 14 |
| Sum of many, popcount | carry-save tree (Wallace, Dadda) + one fast adder | popcount ≤ 5n gates |
| Multiplier | Booth radix-4 + Dadda + prefix adder | O(n²) gates, O(log n) depth |
| Comparator / shifter | prefix tree / log₂ n MUX stages | O(n) / n·log₂ n |

- G6 MUST (timing): period ≥ clk-to-q + longest path + setup; hold must pass on the shortest path. Only the critical
  path limits speed: better algorithm → pipeline → retiming → duplicate high fan-out drivers → sizing. Power
  ≈ α·C·V²·f: clock gating and lower voltage first.
- G7 MUST: clock-domain crossing by a two-flip-flop synchronizer (one bit), Gray pointers (FIFO) or handshake (bus). No
  combinational loops or accidental latches. FSM: minimize states (Hopcroft); one-hot on FPGA.
- G8 SHOULD (bit slicing): one rule over millions of rows: keep each flag as a bit column and run the circuit on whole
  words. "≥ 4 of 8 flags", 2^20 rows: branches 26 ns/row, table 0.37, bit-sliced 0.013 (columns already transposed).
  AVX-512 `vpternlog` = any 3-input function. Uses: filters, bitmap indexes, automata, constant-time crypto.
- G9 MUST: prove the optimized circuit equal to the plain one: exhaustive to ~20 inputs, else a SAT miter.
  `pip install yowasp-yosys z3-solver`; gate count: `read_verilog t.v; synth -flatten -top m; abc -g AND,OR,XOR;
  opt_clean; stat` (FPGA: `abc -lut 6`); equality: `read_verilog t.v; proc; opt; miter -equiv -make_assert -flatten
  ref fast mt; hierarchy -top mt; sat -verify -prove-asserts mt`.

## 19. Information theory: name the bound before promising a gain (measured, Entropa)

Compression and "reduce the entropy" tasks have **four independent bounds**, and they constrain different things.
Before any work, say which one blocks the task: that decides whether a gain exists at all. Full notes with proofs
and measurements: `kb/informatsiya/granitsy-szhatiya.md`, `kb/informatsiya/kontekstnoe-smeshivanie.md`.

| Rule | What to do |
|------|------------|
| I1 MUST | Name the blocking bound first: counting argument (any reversible coder), Shannon H (coder with a known source), H_k (one model of fixed order k), or δ ≤ γ ≤ b ≤ z, g (dictionary and grammar methods). No measurement until the bound is named. |
| I2 MUST | Counting argument closes a whole class of ideas without any measurement: at most a 2^−k fraction of n-bit strings shrinks by k bits. So **recursive compression**, **seed search**, **hash-table inversion** and **changing the number base** cannot work. Measured: hash bits + index bits equalled the block size exactly; 256 XOR seeds never lowered entropy; Zeckendorf costs exactly 1/log₂φ = 1.4404× and is exactly that much more redundant. |
| I3 MUST | Kolmogorov complexity is non-computable: there is no "optimal archiver", and optimality of an output cannot even be checked. Never promise one. |
| I4 SHOULD | For a statistical bound, measure empirical H_k and the MDL curve nH_k + (p_k/2)·log₂n (Rissanen). The k where MDL bottoms out is the model's optimal maximum order. |
| I5 MUST | Rissanen's (p/2)·log₂n charges only for parameter **values**, not for the **structure** (which contexts exist). For variable-order models add the structure cost ≈ log₂C(n,|C_k|); without it the bound collapses to nonsense at large k, because the model memorizes the file. Degeneracy sign: fewer than ~3 occurrences per context. |
| I6 SHOULD | H_k bounds **one** model of order k, not a mixture. Measured on 1C XML: context mixing with a match model came out 2.1× below the best finite-order MDL bound. So "we are at the entropy limit" is false whenever only one order was tried. |
| I7 SHOULD | δ (substring complexity) is computable in linear time and lower-bounds every dictionary method. Measure it before building one: on 1C XML δ·log₂n sat 1.9–2.6× below xz, so the headroom was real. |
| I8 MAY | Proven but unused: optimal LZ-End and the smallest grammar are NP-hard; best poly ratio O(log n), with Ω(log n/log log n) lower bounds for RePair and (2026, Hucke, verified in Lean 4) for GREEDY. LZRR is Θ(log n) better than LZ77 on Fibonacci words and Θ(log n) worse on bit-reversal words — "better than LZ77" is a property of the data, not of the algorithm. |
| I9 MAY | Block length needed to hit a rate is governed by Rényi divergence of order 1/2, not Shannon: n* ≍ log(1/ε)/D_{1/2}(P‖U), and D_{1/2} ≤ D, so Shannon-based estimates are optimistic. For an unknown source in a family the price is a factor √m. Polar codes reach the entropy provably but need a frozen set per source. Slepian–Wolf gives H(X|Y) without side information at the encoder, but constructive schemes exist only for special cases. |
| I10 SHOULD | Build a compressor as: binary range coder + many simple bit models + a learned mixer + SSE/APM + a match model. Measured ladder on 1C XML: order-0 0.597 → order-2 0.173 → mixing 0.0343 → structure contexts 0.0310 → autotuner 0.0262; cache-line counter layout gave +44% speed for +0.28% size; dictionary priming gave −88% on files under 2 KB. |
| I11 MUST | A model added to a mixer must be measured, not assumed: a word model cost +0.3% and half the speed; a printable-ASCII profile heuristic misclassified tar and Russian UTF-8 twice; `zstd --train` dictionaries were the **worst** input for our own coder. Revert what does not pay. |
