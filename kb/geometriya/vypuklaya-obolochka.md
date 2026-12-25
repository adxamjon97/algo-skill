---
title: "Выпуклая оболочка: Эндрю или Джарвис"
tags: [geometriya, o-n-log-n, bezopasnost]
aliases: ["convex hull", "monotone chain", "gift wrapping"]
---

# Выпуклая оболочка: Эндрю или Джарвис

**Коротко.** Эндрю (сортировка + две монотонные цепочки) O(n log n) — всегда. Джарвис O(n·h) на случайных точках почти не
уступает (1 млн точек: 75 против 48 мс), но когда все точки — вершины оболочки (окружность), становится O(n²): n = 724 —
0,69 мс против 9,4 мкс (73×). На чужих данных — только алгоритм с гарантией.

Векторное произведение в `i128` для координат `i64`: точно, без округления; коллинеарные точки отбрасываются.

#geometriya #o-n-log-n #bezopasnost

## Связи

- [Ли Чао](../geometriya/li-chao.md)
- [Big O](../metod/big-o.md)
- [Безопасность](../nizkiy-uroven/bezopasnost.md)

## Источник

- [docs/13, раздел 8](../../docs/13-e-maxx-codeforces-np.md)
- [crates/classic/src/geometry.rs](../../crates/classic/src/geometry.rs)

[← Оглавление](../README.md)
