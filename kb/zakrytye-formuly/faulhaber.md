---
title: "Σ k^p: формула Фолхабера"
tags: [zakrytye-formuly, summy, bernulli]
aliases: ["сумма степеней", "Bernoulli"]
---

# Σ k^p: формула Фолхабера

**Коротко.** $\sum_{k=1}^{n} k^p$ — многочлен степени $p+1$; цикл $O(n)$ заменяется на $O(p)$. Выгодно с $n = 3$:
при $n = 1024$ — 11.3 мкс против 15 нс (750×).

$$\sum_{k=1}^{n} k^p = \frac{1}{p+1} \sum_{j=0}^{p} \binom{p+1}{j} B_j^{+} n^{p+1-j}, \qquad \sum k^3 = \left(\tfrac{n(n+1)}{2}\right)^2.$$

**Почему многочлен.** $\Delta S(n) = (n+1)^p$ — степень $p$; $\Delta$ понижает степень ровно на 1, значит $S$ —
степени $p+1$. $\square$

По модулю простого $m > p + 1$ — `PowerSumMod` (знаменатели Бернулли обратимы); иначе `None`.

```rust
let f = PowerSumMod::new(5, 998_244_353).unwrap();
let s = f.eval(n);              // Σ k⁵ mod p за O(p)
```

#zakrytye-formuly #summy #bernulli

## Связи

- [Алгоритм Госпера](../zakrytye-formuly/gosper.md)
- [Формула или цикл](../metod/formula-ili-kod.md)
- [Прогрессии](../teoriya-chisel/progressii.md)

## Источник

- [docs/12, раздел 1](../../docs/12-zakrytye-formuly-i-ugadyvanie.md)
- [crates/closedform/src/faulhaber.rs](../../crates/closedform/src/faulhaber.rs)

[← Оглавление](../README.md)
