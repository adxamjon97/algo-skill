---
title: "Eytzinger + prefetch"
tags: [poisk, kesh, raskladka]
aliases: ["BFS-раскладка"]
---

# Eytzinger + prefetch

**Коротко.** Отсортированный массив перекладывается в порядок обхода дерева в ширину: корень в 1, дети $i$ — в
$2i$ и $2i+1$. Первые уровни поиска лежат в одной кэш-линии, а следующий уровень подгружается заранее
(`prefetch` на $16i$). $O(\log n)$, но с почти без промахов кэша.

| 16M элементов | std binary | Eytzinger |
|---|---|---|
| значения Перлина | 1573 нс | **64 нс (24×)** |
| равномерные | 2476 нс | 407 нс |

Спуск без ветвлений: `i = 2*i + (a[i] < x)`; ответ — по младшим нулевым битам $i$.

#poisk #kesh #raskladka

## Связи

- [Бинарный поиск](../sortirovka-poisk/binarnyy-poisk.md)
- [Кэш и раскладка памяти](../nizkiy-uroven/kesh-i-raskladka.md)
- [Без ветвлений](../nizkiy-uroven/bez-vetvleniy.md)

## Источник

- [docs/01](../../docs/01-sortirovka-poisk.md)

[← Оглавление](../README.md)
