---
title: "Ньютон–Шульц и Muon"
tags: [lineynye-sistemy, gpu, llm]
aliases: ["Newton–Schulz"]
---

# Ньютон–Шульц и Muon

**Коротко.** Обратная или ортогонализация только умножениями матриц, квадратичная сходимость
(~$\log_2\kappa + 10$ шагов). На CPU в 14–28 раз медленнее Гаусса–Жордана, на GPU — выигрывает: так
ортогонализуют градиент в оптимизаторе Muon (5 шагов полинома 5-й степени, «примерно ортогонально» достаточно).

#lineynye-sistemy #gpu #llm

## Связи

- [Рандомизированный SVD](../lineynye-sistemy/rsvd.md)
- [Packed-ядро](../matritsy/gemm-packed.md)

## Источник

- [docs/04](../../docs/04-sistemy-i-priblizheniya.md)

[← Оглавление](../README.md)
