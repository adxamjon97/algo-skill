---
title: "Дерево Ли Чао и Convex Hull Trick"
tags: [geometriya, dp, o-log-n]
aliases: ["Li Chao", "CHT"]
---

# Дерево Ли Чао и Convex Hull Trick

**Коротко.** Минимум из множества прямых $kx + b$ в точке x: добавление и запрос за O(log C). n = 4096 прямых и запросов —
25 мкс против 20 мс перебора (820×). Узлы создаются по мере надобности: память O(прямых), а не O(диапазона x).

Где применяется: ДП вида $dp_i = \min_j (k_j x_i + b_j)$ (раскрой, разбиение на группы, стоимость складирования) — из O(n²)
в O(n log C).

#geometriya #dp #o-log-n

## Связи

- [Выпуклая оболочка](../geometriya/vypuklaya-obolochka.md)
- [Дерево отрезков](../slozhnost/derevo-otrezkov.md)

## Источник

- [docs/13, раздел 8](../../docs/13-e-maxx-codeforces-np.md)
- [crates/classic/src/geometry.rs](../../crates/classic/src/geometry.rs)

[← Оглавление](../README.md)
