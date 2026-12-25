---
title: "Матричная степень: Фибоначчи 2×2, тетраначчи 4×4"
tags: [stepeni, matritsy, rekurrenty]
aliases: ["Mat2", "MatN"]
---

# Матричная степень: Фибоначчи 2×2, тетраначчи 4×4

**Коротко.**

$$\begin{pmatrix} 1 & 1 \\ 1 & 0 \end{pmatrix}^n = \begin{pmatrix} F_{n+1} & F_n \\ F_n & F_{n-1} \end{pmatrix}$$

Рекуррента порядка $k$ — степень сопровождающей матрицы $k \times k$, $O(k^3 \log n)$. `MatN<4>` даёт тетраначчи
(OEIS A000078). Но для **одной** последовательности матрица всегда проигрывает: уже при $k = 2$
[Китамаса](kitamasa.md) быстрее (2.9 против 4.1 мкс), при $k = 91$ — в 62 раза.

Матрица остаётся правильным выбором для переходов, которые не рекуррента: число путей длины $n$ в графе
($A^n$), цепи Маркова.

#stepeni #matritsy #rekurrenty

## Связи

- [Китамаса](../stepeni/kitamasa.md)
- [Bostan–Mori](../stepeni/bostan-mori.md)
- [Фибоначчи](../stepeni/fibonachchi.md)

## Источник

- [docs/11, раздел 1](../../docs/11-teoriya-chisel-i-dlinnaya-arifmetika.md)

[← Оглавление](../README.md)
