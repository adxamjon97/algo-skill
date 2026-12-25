---
title: "Бинарный поиск и его провал на 2^k"
tags: [poisk, binarnyy-poisk, kesh]
aliases: ["partition_point", "lower bound"]
---

# Бинарный поиск и его провал на 2^k

**Коротко.** `partition_point` — лучший выбор для массивов до ~1 млн элементов. При $n \le 16$–32 линейный
SIMD-поиск только наравне.

**Провал на $n = 2^k$.** Шаги бинарного поиска попадают в адреса с одинаковыми младшими битами — один набор
кэша (set-associative), кэш вытесняет сам себя. Поэтому при $n = 2^k$ Eytzinger выгоден уже с $2^{16}$ (до 5.7×),
а при других $n$ — только с ~1 млн (2.4×).

Лечение без смены алгоритма — сделать длину не степенью двойки (упражнение docs/10).

#poisk #binarnyy-poisk #kesh

## Связи

- [Eytzinger](../sortirovka-poisk/eytzinger.md)
- [Интерполяционный поиск](../sortirovka-poisk/interpolyatsionnyy-poisk.md)
- [Кэш и раскладка памяти](../nizkiy-uroven/kesh-i-raskladka.md)

## Источник

- [docs/10, AL-23](../../docs/10-usloviya-i-kusochnyy-vybor.md)

[← Оглавление](../README.md)
