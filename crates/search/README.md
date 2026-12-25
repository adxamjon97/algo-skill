# search

Этап 1: поиск в отсортированном массиве (lower bound).

Линейный (SIMD), бинарный, без ветвлений (Rust, C), Eytzinger + prefetch, интерполяционный. Все возвращают первый `i` с `a[i] >= x` и сверяются друг с другом.

**Главное по замеру (Ryzen 7 7840HS):** Eytzinger до 5.7× при n = 2^k с 2¹⁶; на данных Перлина 24× к std.

**Подробно:** [docs/01-sortirovka-poisk.md](../../docs/01-sortirovka-poisk.md) · [база знаний](../../kb/README.md)

[← algo-skill](../../README.md)
