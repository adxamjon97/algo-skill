---
title: "Параллельная сортировка: выборка или слияние"
tags: [sortirovka, potoki, veroyatnostnyy]
aliases: ["sample sort", "rayon", "parallel sort"]
---

# Параллельная сортировка: выборка или слияние

**Коротко.** С ~220 тыс. элементов — `sample_sort`: случайная выборка задаёт корзины, корзины сортируются независимо. 16,8 млн u32: 30 мс против 211 у std (7,1×) на 16 потоках.

| 16,8 млн u32 | мс |
|---|---|
| `sort_unstable` | 211 |
| `lab_sort` | 191 |
| части + слияние | 59 |
| **`sample_sort`** | **30** |

Разовая сверка: `rayon::par_sort_unstable` — 58 мс; на 262 тыс. `rayon` быстрее.

**Почему выборка лучше слияния.** Слияние перечитывает все данные $\log_2 p$ раз; здесь ключ один раз едет в свою корзину
(512 КБ, помещается в L2). 32 случайных ключа на границу делают корзины почти равными. Память: ещё один массив.

**Меньше 220 тыс.** потоки не окупаются: `lab_sort`.

#sortirovka #potoki #veroyatnostnyy

## Связи

- [Гибридная сортировка](../sortirovka-poisk/gibridnaya-sortirovka.md)
- [Radix sort](../sortirovka-poisk/radix-sort.md)
- [Случайный корень](../sortirovka-poisk/sluchaynyy-koren.md)

## Источник

- [docs/16](../../docs/16-poisk-i-sortirovka-2.md)
- [crates/sorting/src/parallel.rs](../../crates/sorting/src/parallel.rs)

[← Оглавление](../README.md)
