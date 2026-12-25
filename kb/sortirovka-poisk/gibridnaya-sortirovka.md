---
title: "Гибридная сортировка lab_sort"
tags: [sortirovka, gibrid, rust]
aliases: ["lab_hybrid", "сортировка"]
---

# Гибридная сортировка lab_sort

**Коротко.** Дешёвая проверка формы данных + выбор алгоритма. В среднем 1.16× от лучшего на 114 точках
(Rust `sort_unstable` — 1.90×, худший 142×); при $n \ge 65536$ в 4 раза быстрее std.

```
n < 64                          → sort_unstable (внутри маленькая сеть)
≥90% из 32 пар в одну сторону   → (убывает — развернуть) → готово / insertion (n ≤ 512) / radix
≤16 различных из 32 образцов    → sort_unstable (O(n log k))
остальное, n ≥ 1024             → radix (буфер переиспользуется, ≤ 16 MiB)
```

## Уроки

- проверка формы при $n < 64$ дороже самой сортировки — её нет;
- `sort_unstable` разворачивает только **строго** убывающие серии: одна пара равных (при $n \approx 65536$
  вероятность ~50%, парадокс дней рождения) — и он в 12–15 раз медленнее; гибрид разворачивает сам (100×);
- выделение памяти — часть алгоритма: переиспользуемый буфер radix дал 3.0× → 1.04× от лучшего.

#sortirovka #gibrid #rust

## Связи

- [Radix sort](../sortirovka-poisk/radix-sort.md)
- [Сортирующие сети](../sortirovka-poisk/sortiruyushchie-seti.md)
- [Кусочный выбор S(x)](../metod/kusochnyy-vybor.md)
- [Выделение памяти](../nizkiy-uroven/vydelenie-pamyati.md)

## Источник

- [docs/01](../../docs/01-sortirovka-poisk.md)
- [crates/sorting/src/hybrid.rs](../../crates/sorting/src/hybrid.rs)

[← Оглавление](../README.md)
