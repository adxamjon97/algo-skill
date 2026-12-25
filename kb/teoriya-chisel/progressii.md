---
title: "Прогрессии"
tags: [teoriya-chisel, progressii, zakrytaya-forma]
aliases: ["арифметическая прогрессия", "геометрическая прогрессия"]
---

# Прогрессии

**Коротко.** Цикл $O(n)$ → закрытая формула $O(1)$.

$$\sum_{k=0}^{n-1}(a + kd) = na + d\,\frac{n(n-1)}{2}, \qquad \sum_{k=0}^{n-1} aq^k = a\,\frac{q^n - 1}{q - 1}.$$

**Гаусс:** сложим сумму с обратной, каждая пара $= 2a + (n-1)d$, пар $n$. $\square$

**Геометрическая по любому модулю** (у $q - 1$ может не быть обратного, например $q = 7$, $m = 12$) — удвоением:
$G(2k) = G(k)(1 + q^k)$, $G(k+1) = 1 + qG(k)$, $O(\log n)$.

Все точные суммы проверяют переполнение и возвращают `None`. `recognize` узнаёт прогрессию по членам.
Сумма произвольного $\sum f(k)$ в закрытой форме — этап 12.

#teoriya-chisel #progressii #zakrytaya-forma

## Связи

- [Быстрое возведение в степень](../stepeni/dvoichnaya-stepen.md)
- [Префиксные суммы](../slozhnost/prefiksnye-summy.md)

## Источник

- [docs/11, раздел 7](../../docs/11-teoriya-chisel-i-dlinnaya-arifmetika.md)
- [crates/numtheory/src/progression.rs](../../crates/numtheory/src/progression.rs)

[← Оглавление](../README.md)
