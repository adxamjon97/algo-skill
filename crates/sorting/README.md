# sorting

Этап 1: сортировка u32 и гибрид по замеренным точкам пересечения.

| модуль | что |
|---|---|
| `rust` | insertion, merge, heap, quick, radix LSD |
| `ffi` | C `qsort`, C++ `std::sort`, asm sort3 — через безопасные обёртки |
| `tiny` | сортирующие сети для малых n |
| `hybrid` | `lab_sort`: проверка формы данных + выбор алгоритма |

**Главное по замеру (Ryzen 7 7840HS):** гибрид 1.16× от лучшего в среднем (std — 1.90×, худший 142×); radix выигрывает с n ≈ 407.

**Подробно:** [docs/01-sortirovka-poisk.md](../../docs/01-sortirovka-poisk.md) · [база знаний](../../kb/README.md)

[← algo-skill](../../README.md)
