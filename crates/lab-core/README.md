# lab-core

Общие части: генератор SplitMix64, входные данные, замер.

| модуль | что |
|---|---|
| `rng` | детерминированный SplitMix64 — одинаковые входы на любой машине |
| `gen` | формы данных: random, sorted, reversed, nearly_sorted, few_unique, perlin (1D, fBm) |
| `timing` | медиана замеров, строки CSV |

Без внешних зависимостей.

[← algo-skill](../../README.md)
