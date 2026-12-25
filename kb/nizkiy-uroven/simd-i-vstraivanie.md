---
title: "SIMD и встраивание"
tags: [nizkiy-uroven, simd, rust]
aliases: ["векторизация", "FMA", "AVX"]
---

# SIMD и встраивание

**Коротко.** Проверь, что горячий цикл векторизовался (< 0.5 нс на элемент — признак; при сомнении — asm).

- векторизацию ломают `&dyn Fn` (бери дженерики), вызовы libm (`round` → `round_ties_even`), насыщающие касты;
- Rust сам не сливает `a*b + c` в FMA (GCC — да): пиши `mul_add` под `cfg(target_feature = "fma")`;
- ручной asm мешает встраиванию: сеть сортировки 0.29 нс против asm 1.6 нс;
- шире SIMD — только при широких исполнительных блоках: AVX-512 +5% на Zen 4, +38% на Xeon;
  выбирай во время работы (`is_x86_feature_detected!`), путь AVX2 оставляй.

#nizkiy-uroven #simd #rust

## Связи

- [Сортирующие сети](../sortirovka-poisk/sortiruyushchie-seti.md)
- [Быстрые exp и tanh](../chislennye/bystrye-exp-tanh.md)
- [Packed-ядро](../matritsy/gemm-packed.md)

## Источник

- [docs/05](../../docs/05-chislennye-metody.md)
- [docs/07](../../docs/07-avtotyuner-i-dorabotki.md)

[← Оглавление](../README.md)
