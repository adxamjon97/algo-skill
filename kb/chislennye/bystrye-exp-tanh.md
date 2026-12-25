---
title: "Быстрые exp и tanh"
tags: [chislennye, approksimatsiya, simd]
aliases: ["минимакс", "fast exp"]
---

# Быстрые exp и tanh

**Коротко.** Сведение аргумента $e^x = 2^k \cdot 2^r$, минимакс-полином для $2^r$ на $[0, 1)$, $2^k$ собирается
из битов. tanh через быстрый exp: **59× к std** при ошибке $2 \cdot 10^{-7}$.

| f32 | нс | ошибка |
|---|---|---|
| `std::exp` | 2.00 | 6e-8 |
| минимакс 5-й степени | 0.32 | 3.7e-7 |
| Тейлор 10 членов без сведения | 0.54 | **3e41** |
| `std::tanh` | 17.8 | 9e-8 |
| tanh через быстрый exp | 0.30 | 1.9e-7 |

Векторизацию ломали: `&dyn Fn` в замере, `f32::round()` (вызов libm — бери `round_ties_even`) и насыщающие
`as i32`. **Безопасность:** вход битового трюка ограничен $[-87, 87]$.

#chislennye #approksimatsiya #simd

## Связи

- [SIMD и встраивание](../nizkiy-uroven/simd-i-vstraivanie.md)
- [Интерполяция](../chislennye/interpolyatsiya.md)

## Источник

- [docs/05](../../docs/05-chislennye-metody.md)

[← Оглавление](../README.md)
