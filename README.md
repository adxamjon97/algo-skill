<p align="center"><img src="assets/icon-128.png" width="96" alt="algo-skill"></p>

<h1 align="center">algo-skill</h1>

<p align="center">A skill for Claude about algorithms, and the benchmark laboratory behind it.</p>

<p align="center">
<a href="https://github.com/adxamjon97/algo-skill/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/algo-skill/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="#license"><img src="https://img.shields.io/badge/license-MIT-blue" alt="License"></a>
</p>

<p align="center"><b>English</b> · <a href="README.ru.md">Русский</a> · <a href="README.uz.md">Oʻzbekcha</a></p>

The skill tells Claude how to choose, speed up and review an algorithm: by Big O, and then by measurement. Its numbers are not
quoted from books: the laboratory in this repository runs several algorithms per task (Rust, C, C++, Go, assembler) on the same
data and shows which one wins at which size.

## Install

In Claude Code:

```
/plugin marketplace add adxamjon97/algo-skill
/plugin install algo-skill@algo-skill
```

Then ask as usual, for example *"why is this query slow?"* or *"which structure fits here?"*. The skill loads by itself when code
is designed, optimized or reviewed.

## What is inside

| Part | What it is |
|---|---|
| [skills/algo-skill](skills/algo-skill/SKILL.md) | the skill: rules, choice tables, review checklist |
| [kb/](kb/README.md) | knowledge base the skill reads: short notes with formulas and measured numbers (Russian) |
| [docs/](docs/README.md) | every stage explained, with proofs and charts (Russian) |
| `crates/`, `go/`, `dbbench/` | the laboratory: the algorithms, their tests and benchmarks |
| [results/](results/README.md) | raw measurements |

## Some results

| Task | Winner | Gain |
|---|---|---|
| search in a large sorted array | Eytzinger layout with prefetch | up to 24× over binary search |
| matrix multiplication, f32 | packed 6×16 kernel, AVX2 and FMA | 100× over the textbook loop |
| `tanh` in a loop | range reduction and a minimax polynomial | 59× over std, error 2e-7 |
| linear recurrence, k = 1024 | Bostan–Mori with NTT | 49× over Kitamasa |
| 1,000 queries in a loop | one query | PostgreSQL 5×, ClickHouse 860× |

Measured on an AMD Ryzen 7 7840HS. Ideas that a measurement did **not** confirm are written down too. The whole table is in
[README.ru.md](README.ru.md).

## Run the laboratory

The skill works on every system. The laboratory needs x86-64 Linux with AVX2, Rust, a C/C++ compiler and Go 1.22 or newer.

```sh
scripts/test.sh             # all tests
scripts/bench.sh --quick    # a short measurement, about a minute
```

## Contributing

Work goes on in the open, in this repository. Start with [CONTRIBUTING.md](CONTRIBUTING.md): a claim about speed comes with its
measurement.

## License

[MIT](LICENSE)
