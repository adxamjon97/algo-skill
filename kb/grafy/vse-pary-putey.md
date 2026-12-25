---
title: "Отрицательные веса и все пары: Беллман–Форд, Флойд"
tags: [grafy, kratchayshie-puti]
aliases: ["Bellman-Ford", "Floyd-Warshall"]
---

# Отрицательные веса и все пары: Беллман–Форд, Флойд

**Коротко.** Отрицательные веса — Беллман–Форд O(V·E), он же находит отрицательный цикл (релаксация после V − 1 раундов).
Все пары на плотном графе — Флойд O(V³): быстрее V запусков Беллмана–Форда при любом V (V = 512: 57 против 212 мс).
Без отрицательных весов на разреженном графе — V запусков Дейкстры O(V·E log V).

Флойд: $d_{ij} \leftarrow \min(d_{ij}, d_{ik} + d_{kj})$ по k снаружи; строка k читается подряд — дружественно кэшу.

#grafy #kratchayshie-puti

## Связи

- [BFS и Дейкстра](../grafy/bfs-dijkstra.md)
- [Кэш и раскладка](../nizkiy-uroven/kesh-i-raskladka.md)

## Источник

- [docs/13, раздел 8](../../docs/13-e-maxx-codeforces-np.md)
- [crates/classic/src/paths.rs](../../crates/classic/src/paths.rs)

[← Оглавление](../README.md)
