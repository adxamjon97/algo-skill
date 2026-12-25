---
title: "Быстрое возведение в степень"
tags: [stepeni, monoid, o-log-n]
aliases: ["binary exponentiation", "бинарное возведение"]
---

# Быстрое возведение в степень

**Коротко.** Один алгоритм для всего с ассоциативным умножением (числа по модулю, матрицы, многочлены, длинные):

$$x^e = \begin{cases} (x^{e/2})^2, & e \text{ чётное} \\ x \cdot (x^{(e-1)/2})^2, & e \text{ нечётное} \end{cases}
\qquad \text{умножений: } \lfloor\log_2 e\rfloor + \operatorname{popcount}(e) - 1.$$

- $e = 2^k$: ровно $k$ квадратов — минимум;
- основание $2^w$ (4, 8, 16): ~$\log_2 e + \frac{\log_2 e}{w} + 2^w - 2$; для $2^{64} - 1$: 89 вместо 126;
- скользящее окно для длинных $e$ (RSA 2048: $w = 5$–6, −15…20% умножений, но лишь 2–6% времени —
  дорого деление, а не число умножений).

```rust
let mut c = 0;
let r = pow(&ModNum { v: 3, m: 1_000_000_007 }, e, &mut c);       // двоичный
let r = pow_kary(&x, e, 4, &mut c);                                 // по основанию 16
```

#stepeni #monoid #o-log-n

## Связи

- [Цепочки сложений](../stepeni/tsepochki-slozheniy.md)
- [Матричная степень](../stepeni/matrichnaya-stepen.md)
- [Монтгомери](../stepeni/montgomeri.md)
- [Двоичные подъёмы](../slozhnost/dvoichnye-podyomy.md)

## Источник

- [docs/11, раздел 1](../../docs/11-teoriya-chisel-i-dlinnaya-arifmetika.md)
- [crates/numtheory/src/power.rs](../../crates/numtheory/src/power.rs)

[← Оглавление](../README.md)
