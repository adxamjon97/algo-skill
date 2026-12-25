---
title: "Автотюнер параметров"
tags: [metod, avtotyuner, optimizatsiya]
aliases: ["tune", "Нелдер–Мид"]
---

# Автотюнер параметров

**Коротко.** Для 2–6 целых параметров (размеры блоков GEMM, пороги) — старт по последовательности Халтона,
потом Нелдер–Мид, мемоизация уже измеренных точек и честный повторный замер лучшей. 20–40 замеров вместо
полного перебора.

| где | выигрыш |
|---|---|
| блоки KC/MC/NC для GEMM на Zen 4 | +9–14% |
| пороги `lab_hybrid` | подтвердил текущие (≤ 2%, шум) |
| LLM_Engine `arena tune` | threads, prompt-batch, vram-reserve под ограничениями |

Не тюнь то, что меньше шума: сначала оцени шум повторным замером одной точки.

#metod #avtotyuner #optimizatsiya

## Связи

- [Кусочный выбор S(x)](../metod/kusochnyy-vybor.md)
- [Умножение матриц (packed)](../matritsy/gemm-packed.md)
- [Оптимизация без градиента](../chislennye/optimizatsiya.md)

## Источник

- [docs/07](../../docs/07-avtotyuner-i-dorabotki.md)
- [crates/autotune/src/lib.rs](../../crates/autotune/src/lib.rs)

[← Оглавление](../README.md)
