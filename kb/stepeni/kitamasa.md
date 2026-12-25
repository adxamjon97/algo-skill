---
title: "Китамаса: n-й член рекурренты"
tags: [stepeni, rekurrenty, mnogochleny]
aliases: ["Kitamasa"]
---

# Китамаса: n-й член рекурренты

**Коротко.** $a_n$ для $a_n = \sum_{i=1}^{k} c_i a_{n-i}$: считаем $x^n \bmod P(x)$, где
$P(x) = x^k - \sum c_i x^{k-i}$, двоичным возведением многочленов. $O(k^2 \log n)$ вместо $O(k^3 \log n)$ у матрицы.

**Почему.** $x^n \equiv \sum_{j<k} r_j x^j \pmod P$ означает, что $a_n = \sum r_j a_j$: сдвиг последовательности
— умножение на $x$, а $P(x)$ «зануляет» рекурренту. $\square$

| $k$ | матрица | Китамаса | Bostan–Mori |
|---|---|---|---|
| 2 | 4.1 мкс | **2.9 мкс** | 32 мкс |
| 16 | 1.21 мс | **0.15 мс** | 0.16 мс |
| 91 | 297 мс | 4.8 мс | **0.73 мс** |

Правило: Китамаса при $k < 17$, дальше [Bostan–Mori](bostan-mori.md). При малом $n$ (у $k = 16$ до $n < 228$)
простой цикл $O(nk)$ быстрее.

#stepeni #rekurrenty #mnogochleny

## Связи

- [Bostan–Mori](../stepeni/bostan-mori.md)
- [Матричная степень](../stepeni/matrichnaya-stepen.md)
- [Кусочный выбор S(x)](../metod/kusochnyy-vybor.md)

## Источник

- [docs/08](../../docs/08-vosstanovlenie-funktsiy-i-stepeni.md)
- [docs/11, раздел 1](../../docs/11-teoriya-chisel-i-dlinnaya-arifmetika.md)

[← Оглавление](../README.md)
