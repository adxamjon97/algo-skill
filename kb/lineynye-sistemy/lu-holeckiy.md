---
title: "LU и Холецкий"
tags: [lineynye-sistemy, tochnye-metody]
aliases: ["Гаусс"]
---

# LU и Холецкий

**Коротко.** Точное решение плотной $Ax = b$ за $O(n^3)$, не зависит от обусловленности. Холецкий (только SPD)
вдвое дешевле LU. При $n = 1000$: LU 45–69 мс, Холецкий 35–38 мс.

Брать, когда $\kappa$ большое (итерационные методы не сходятся) или систем с одной матрицей много (разложение
один раз, каждое решение $O(n^2)$).

#lineynye-sistemy #tochnye-metody

## Связи

- [Сопряжённые градиенты](../lineynye-sistemy/cg.md)
- [Многосеточный метод](../lineynye-sistemy/mnogosetochnyy.md)

## Источник

- [docs/04](../../docs/04-sistemy-i-priblizheniya.md)

[← Оглавление](../README.md)
