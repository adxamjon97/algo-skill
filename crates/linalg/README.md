# linalg

Этап 4: Ax = b и приближённые методы.

| модуль | что |
|---|---|
| `dense` | LU с выбором главного, Холецкий |
| `iterative` | Якоби, Гаусс–Зейдель, SOR, CG/PCG, Качмаж |
| `poisson` | многосеточный V-цикл |
| `newton` | Ньютон–Шульц, Muon |
| `rsvd` | рандомизированный SVD |
| `sketch` | HyperLogLog, фильтр Блума |

**Главное по замеру (Ryzen 7 7840HS):** многосеточный — 7 циклов при любом размере; CG в 11 раз быстрее LU при κ ≈ 14.

**Подробно:** [docs/04-sistemy-i-priblizheniya.md](../../docs/04-sistemy-i-priblizheniya.md) · [база знаний](../../kb/README.md)

[← algo-skill](../../README.md)
