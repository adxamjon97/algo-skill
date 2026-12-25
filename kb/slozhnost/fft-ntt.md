---
title: "Свёртка: БПФ и NTT"
tags: [slozhnost, fft, ntt, svertka]
aliases: ["FFT", "NTT", "быстрое преобразование Фурье"]
---

# Свёртка: БПФ и NTT

**Коротко.** Свёртка $c_k = \sum a_i b_{k-i}$ за $O(n \log n)$ вместо $O(n^2)$: ×12 при $n = 10^4$, при $n = 10^3$
лишь 2×.

- БПФ в комплексных числах — погрешность округления;
- **NTT** — то же в поле $\mathbb Z_p$, $p = c \cdot 2^m + 1$ ($998244353 = 119 \cdot 2^{23} + 1$, корень 3), точно;
- любой модуль: 3 простых NTT + КТО (Гарнер), ~3× к одному простому;
- в NTT `%` оказался не медленнее Barrett (A/B на Ryzen), оставлен `%`.

Используется в: [Bostan–Mori](../stepeni/bostan-mori.md), [умножении длинных чисел](../teoriya-chisel/umnozhenie-dlinnyh.md).

#slozhnost #fft #ntt #svertka

## Связи

- [Bostan–Mori](../stepeni/bostan-mori.md)
- [Умножение длинных чисел](../teoriya-chisel/umnozhenie-dlinnyh.md)

## Источник

- [docs/06: каталог снижения сложности](../../docs/06-slozhnost.md)
- [docs/09](../../docs/09-astar-ntt-bdd.md)
- [crates/complexity/src/ntt.rs](../../crates/complexity/src/ntt.rs)

[← Оглавление](../README.md)
