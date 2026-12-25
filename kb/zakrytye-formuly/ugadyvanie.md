---
title: "Формула по первым членам последовательности"
tags: [zakrytye-formuly, vosstanovlenie, oeis]
aliases: ["OEIS", "FindSequenceFunction", "Берлекэмп–Мэсси", "конечные разности"]
---

# Формула по первым членам последовательности

**Коротко.** Локальная замена OEIS/Wolfram:

| признак | метод | ответ |
|---|---|---|
| $d$-е разности постоянны | Ньютон: $a_{s+t} = \sum_j \Delta^j a_s \binom tj$ | многочлен |
| есть линейная рекуррента | Берлекэмп–Мэсси, $O(NL)$ | $a_n = \sum c_i a_{n-i}$ |
| $a_n/a_{n-1}\cdot n^j$ — многочлен | разности по отношениям | $n!$, $q^n$, $\binom{2n}{n}$ |

**Запас членов обязателен.** Многочлен — пока постоянную строку разностей подтверждают ≥ 2 значения; рекуррента
порядка $L$ — при ≥ $2L + 2$ членах ($L$ неизвестных требуют $L$ уравнений после первых $L$ членов). Иначе `None`.

Берлекэмп–Мэсси против системы Ганкеля (Гаусс, $O(L^3)$, и $L$ надо знать): с $L = 7$ быстрее, при $L = 256$ —
0.44 против 40.7 мс (93×).

Найденную рекурренту дальше считают [Китамасой или Bostan–Mori](../stepeni/kitamasa.md).

#zakrytye-formuly #vosstanovlenie #oeis

## Связи

- [Китамаса](../stepeni/kitamasa.md)
- [Нормальные формы (восстановление условий)](../logika/normalnye-formy.md)
- [AAA](../chislennye/aaa.md)
- [Произведения Π](../zakrytye-formuly/proizvedeniya.md)

## Источник

- [docs/12, раздел 3](../../docs/12-zakrytye-formuly-i-ugadyvanie.md)
- [crates/closedform/src/guess.rs](../../crates/closedform/src/guess.rs)

[← Оглавление](../README.md)
