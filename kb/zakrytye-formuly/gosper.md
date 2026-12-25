---
title: "Алгоритм Госпера: закрытая форма Σ или доказательство, что её нет"
tags: [zakrytye-formuly, summy, gipergeometricheskie]
aliases: ["Gosper", "A=B"]
---

# Алгоритм Госпера: закрытая форма Σ или доказательство, что её нет

**Коротко.** Для слагаемого с рациональным отношением $t_{k+1}/t_k = A(k)/B(k)$ ($k$, $2^k$, $k!$, $\binom nk$ и их
произведения) находит $z_k = R(k)\,t_k$ с $z_{k+1} - z_k = t_k$, то есть $\sum_{k=m}^{n-1} t_k = z_n - z_m$, —
или **доказывает**, что такой формулы нет.

1. $\frac{A}{B} = \frac{a(k)}{b(k)}\frac{c(k+1)}{c(k)}$, $\gcd(a(k), b(k+h)) = 1$ для $h \ge 0$;
2. многочлен $x$: $a(k)x(k+1) - b(k-1)x(k) = c(k)$ (линейная система, степень ограничена);
3. $R(k) = b(k-1)x(k)/c(k)$.

| сумма | ответ |
|---|---|
| $\sum_{k=1}^{n} k\,2^k$ | $(n-1)2^{n+1} + 2$ |
| $\sum_{k=1}^{n} k \cdot k!$ | $(n+1)! - 1$ |
| $\sum 1/k$, $\sum k!$, частичные $\sum \binom{10}{k}$ | **нет формулы** (доказано) |

Замер $\sum k\,2^k \bmod p$: формула с $n = 3$, при $n = 1024$ 170× к циклу.
Результат: `Sum` / `NotSummable` / `Err` (переполнение или предел — вывода нет).

#zakrytye-formuly #summy #gipergeometricheskie

## Связи

- [Фолхабер](../zakrytye-formuly/faulhaber.md)
- [Произведения Π](../zakrytye-formuly/proizvedeniya.md)
- [Формула или цикл](../metod/formula-ili-kod.md)

## Источник

- [docs/12, раздел 2](../../docs/12-zakrytye-formuly-i-ugadyvanie.md)
- [crates/closedform/src/gosper.rs](../../crates/closedform/src/gosper.rs)

[← Оглавление](../README.md)
