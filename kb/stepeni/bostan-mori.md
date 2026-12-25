---
title: "Bostan–Mori через NTT"
tags: [stepeni, rekurrenty, ntt]
aliases: ["Bostan-Mori"]
---

# Bostan–Mori через NTT

**Коротко.** $a_n = [x^n]\,P(x)/Q(x)$. Умножаем числитель и знаменатель на $Q(-x)$: знаменатель
$Q(x)Q(-x)$ чётный, $= V(x^2)$; оставляем чётные или нечётные коэффициенты числителя, $n \to \lfloor n/2 \rfloor$.
Каждый шаг — умножение многочленов через NTT, итого $O(k \log k \log n)$.

С $k = 17$ быстрее Китамасы: ×39 при $k = 724$ (7.8 против 306 мс), ×49 при $k = 1024$ (этап 9).
Нужен простой вида $c \cdot 2^m + 1$; любой модуль $< 2^{30}$ — 3 простых + КТО (~3× дороже).

#stepeni #rekurrenty #ntt

## Связи

- [Китамаса](../stepeni/kitamasa.md)
- [Свёртка: БПФ и NTT](../slozhnost/fft-ntt.md)

## Источник

- [docs/09](../../docs/09-astar-ntt-bdd.md)
- [docs/11, раздел 1](../../docs/11-teoriya-chisel-i-dlinnaya-arifmetika.md)

[← Оглавление](../README.md)
