---
title: "Сопряжённые градиенты (CG)"
tags: [lineynye-sistemy, iteratsionnye, spd]
aliases: ["conjugate gradient"]
---

# Сопряжённые градиенты (CG)

**Коротко.** Для SPD-матриц, итераций $\sim \sqrt\kappa$, каждая $O(n^2)$ (или $O(\text{nnz})$ для разреженной).
При $\kappa \approx 14$: 35 итераций при любом $n$, в 11 раз быстрее LU. При $\kappa \approx 1300$: 333 итерации,
уже медленнее LU.

Главное в итерационных методах — **предобуславливатель**, уменьшающий $\kappa$. Гаусс–Зейдель: $\sim\kappa$
итераций, сходится для любой SPD; Якоби — только при диагональном преобладании (на нашей SPD расходился).

Ловушка теста: правая часть из собственных векторов матрицы даёт «сходимость за 2 итерации». Данные для
проверки должны быть «грязными».

#lineynye-sistemy #iteratsionnye #spd

## Связи

- [LU и Холецкий](../lineynye-sistemy/lu-holeckiy.md)
- [Многосеточный метод](../lineynye-sistemy/mnogosetochnyy.md)
- [Качмаж](../lineynye-sistemy/kachmazh.md)

## Источник

- [docs/04](../../docs/04-sistemy-i-priblizheniya.md)

[← Оглавление](../README.md)
