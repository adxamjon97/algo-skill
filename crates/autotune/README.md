# autotune

Этапы 7 и 10: автотюнер и кусочный выбор.

| модуль | что |
|---|---|
| `lib` | Халтон + Нелдер–Мид + мемоизация для целых параметров |
| `piecewise` | правило S(x) = min fᵢ(x): границы, гистерезис, сглаживание, сожаление, вывод в Rust и LaTeX |

**Главное по замеру (Ryzen 7 7840HS):** GEMM +9–14%; правила с сожалением ≤ 1.1.

**Подробно:** [docs/10-usloviya-i-kusochnyy-vybor.md](../../docs/10-usloviya-i-kusochnyy-vybor.md) · [база знаний](../../kb/README.md)

[← algo-skill](../../README.md)
