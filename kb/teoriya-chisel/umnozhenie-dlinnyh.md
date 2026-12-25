---
title: "Умножение длинных чисел"
tags: [teoriya-chisel, dlinnaya-arifmetika, ntt, karatsuba]
aliases: ["bigint", "Карацуба"]
---

# Умножение длинных чисел

**Коротко.** Школьное $O(n^2)$ → Карацуба $O(n^{1.585})$ → NTT $O(n \log n)$. По замеру лучше всего брать:

$$S(n) = \begin{cases} \text{школьное}, & n < 13 \text{ лимбов} \\ \text{num-bigint (Toom-3)}, & 13 \le n < 24575 \\ \text{наше NTT}, & n \ge 24575 \end{cases}$$

| лимбов | Карацуба | наше NTT | num-bigint |
|---|---|---|---|
| 256 | 57 мкс | 179 мкс | **32 мкс** |
| 32 768 | 177 мс | **38.7 мс** | 59.5 мс |
| 131 072 (8.4 млн бит) | 1.10 с | **128 мс** | 278 мс |

**Карацуба:** $ab = z_0 + (z_1 - z_0 - z_2)B + z_2B^2$, $z_1 = (a_0 + a_1)(b_0 + b_1)$; $T(n) = 3T(n/2) + O(n)$.

**NTT точно**, потому что коэффициент $< L \cdot 2^{64} < p_0p_1p_2 \approx 2^{86}$ при $L < 2^{22}$ цифр по 32 бита.
Переход на 32-битные цифры ускорил NTT в 2.4 раза; Barrett — нет.

Честно: в середине num-bigint в 1.8–2.4 раза быстрее нашей Карацубы.

#teoriya-chisel #dlinnaya-arifmetika #ntt #karatsuba

## Связи

- [Свёртка: БПФ и NTT](../slozhnost/fft-ntt.md)
- [RSA и КТО](../teoriya-chisel/rsa-kto.md)
- [Big O](../metod/big-o.md)
- [Кусочный выбор S(x)](../metod/kusochnyy-vybor.md)

## Источник

- [docs/11, раздел 2](../../docs/11-teoriya-chisel-i-dlinnaya-arifmetika.md)
- [crates/numtheory/src/big.rs](../../crates/numtheory/src/big.rs)

[← Оглавление](../README.md)
