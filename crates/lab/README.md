# lab

Программа `lab`: запуск всех замеров (CSV).

```
lab sort|tiny|search|graphs|replan|matrix|strassen|gemm-tune|linalg|numeric|complexity
lab autotune|reconstruct|piecewise <задача>|numtheory <часть>|closedform <часть> [--quick] [--out FILE]
lab piecewise-min a.csv,b.csv,c.csv --out merged.csv
lab cond "<условие Rust>"
lab algos | lab info
```

Каждый `*_bench.rs` — замер одного этапа.

[← algo-skill](../../README.md)
