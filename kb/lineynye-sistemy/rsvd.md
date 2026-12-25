---
title: "Рандомизированный SVD"
tags: [lineynye-sistemy, szhatie, nizkiy-rang]
aliases: ["rSVD"]
---

# Рандомизированный SVD

**Коротко.** Умножить $A$ на $l$ случайных векторов, 1–2 степенные итерации, ортонормировать — почти оптимальное
приближение ранга $l$: 1.01–1.04 от теоремы Эккарта–Янга при $q = 2$. Матрица 1000×800 при $l = 20$ — 4.5%
памяти. $O(mnl)$ вместо $O(mn \min(m,n))$.

Где: сжатие весов нейросетей (SVD/LoRA), рекомендательные системы.

#lineynye-sistemy #szhatie #nizkiy-rang

## Связи

- [Ньютон–Шульц](../lineynye-sistemy/nyuton-shults.md)

## Источник

- [docs/04](../../docs/04-sistemy-i-priblizheniya.md)

[← Оглавление](../README.md)
