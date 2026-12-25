---
title: "НОД, НОК, расширенный Евклид, КТО"
tags: [teoriya-chisel, nod, ekub]
aliases: ["gcd", "lcm", "EKUB", "EKUK"]
---

# НОД, НОК, расширенный Евклид, КТО

**Коротко.** Бинарный НОД Стейна в 1.6 раза быстрее Евклида (64 бита: 57 против 89 нс): вместо деления
(10–18 тактов) — сдвиги и вычитания, `trailing_zeros` за одну инструкцию.

- Евклид: $\gcd(a, b) = \gcd(b, a \bmod b)$; по Ламе шагов $\le 5 \times$ цифр меньшего, худший случай — соседние
  числа Фибоначчи.
- Стейн: $\gcd(2a, 2b) = 2\gcd(a, b)$; $\gcd(2a, b) = \gcd(a, b)$ ($b$ нечётное); $\gcd(a, b) = \gcd(|a - b|, \min)$.
- НОК $= a / \gcd(a, b) \cdot b$ — сначала деление; переполнение → `None`.
- расширенный Евклид: $ax + by = \gcd$ → обратный по модулю → КТО (`crt2`, взаимно простые модули).

#teoriya-chisel #nod #ekub

## Связи

- [RSA и КТО](../teoriya-chisel/rsa-kto.md)
- [Фибоначчи](../stepeni/fibonachchi.md)

## Источник

- [docs/11, раздел 6](../../docs/11-teoriya-chisel-i-dlinnaya-arifmetika.md)
- [crates/numtheory/src/gcd.rs](../../crates/numtheory/src/gcd.rs)

[← Оглавление](../README.md)
