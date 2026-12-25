---
title: "Сортирующие сети для малых n"
tags: [sortirovka, simd, branchless]
aliases: ["sorting network", "min/max"]
---

# Сортирующие сети для малых n

**Коротко.** Для 2–8 элементов фиксированная последовательность `min/max` без ветвлений. 3 элемента: сеть 0.29 нс,
insertion 6.1 нс, ручной asm с `cmov` 1.6 нс.

Почему asm проиграл: сеть **встраивается** и компилятор векторизует её сразу для многих массивов, а вызов asm
это ломает. Ассемблер полезен, только если не мешает встраиванию и SIMD. Успех AlphaDev держится на том же —
код встраивается в libc++.

#sortirovka #simd #branchless

## Связи

- [SIMD и встраивание](../nizkiy-uroven/simd-i-vstraivanie.md)
- [Без ветвлений](../nizkiy-uroven/bez-vetvleniy.md)
- [Гибридная сортировка](../sortirovka-poisk/gibridnaya-sortirovka.md)

## Источник

- [docs/01](../../docs/01-sortirovka-poisk.md)

[← Оглавление](../README.md)
