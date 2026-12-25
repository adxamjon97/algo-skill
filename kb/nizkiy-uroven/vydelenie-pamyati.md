---
title: "Выделение памяти"
tags: [nizkiy-uroven, pamyat, ram]
aliases: ["allocation", "page fault"]
---

# Выделение памяти

**Коротко.** Выделение — часть алгоритма. Rust radix брал новые страницы у ОС на каждом вызове (page fault) и
проигрывал Go, где GC переиспользует память. Переиспользуемый буфер: 3.0× → 1.04× от лучшего.

Ограничивай буферы (radix — до 16 MiB), считай память вместе со временем (приоритет 3 — RAM).

#nizkiy-uroven #pamyat #ram

## Связи

- [Radix sort](../sortirovka-poisk/radix-sort.md)
- [Кэш и раскладка памяти](../nizkiy-uroven/kesh-i-raskladka.md)

## Источник

- [docs/01](../../docs/01-sortirovka-poisk.md)

[← Оглавление](../README.md)
