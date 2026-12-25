# matrix

Этап 3: умножение матриц C = A·B (f32).

| модуль | что |
|---|---|
| `simple` | i-j-k, i-k-j, транспонирование, блочное, рекурсивное |
| `packed` | ядро 6×16 AVX2/FMA и 12×32 AVX-512, упаковка, потоки, `gemm_strided` |
| `strassen` | Штрассен и Виноград без копий |
| `freivalds` | проверка AB = C за O(n²) |

C-версии — `csrc/matmul.c`, эталон — `matrixmultiply`.

**Главное по замеру (Ryzen 7 7840HS):** packed в 100 раз быстрее учебного цикла (120–137 ГФЛОП/с на ядро).

**Подробно:** [docs/03-matritsy.md](../../docs/03-matritsy.md) · [база знаний](../../kb/README.md)

[← algo-skill](../../README.md)
