---
title: "Кусочный выбор S(x) = min fᵢ(x)"
tags: [metod, piecewise, zamer, avtotyuner]
aliases: ["гибрид", "piecewise", "нижняя огибающая"]
---

# Кусочный выбор S(x) = min fᵢ(x)

**Коротко.** Есть несколько реализаций одной задачи, каждая быстрее на своём участке. Меряем все на сетке $x$,
берём нижнюю огибающую и превращаем её в правило из 2–3 участков:

$$S(x) = \min_i f_i(x) \;\Rightarrow\; S(x) = \begin{cases} f_1(x), & x < a \\ f_2(x), & a \le x < b \\ f_3(x), & x \ge b \end{cases}$$

## Как строится правило

- граница — пересечение соседних кривых на шкале log–log;
- гистерезис 5%: участок меняется, только если новый лидер быстрее на 5%;
- сглаживание: участок уже чем ×2.83 по $x$ сливается с соседом, если потеря ≤ 15%;
- **сожаление** (regret) — во сколько раз правило медленнее идеального минимума; цель ≤ 1.1;
- выбор во время работы — $O(\log k)$, правило печатается как Rust-код и как LaTeX.

## Правила из замеров (Ryzen 7840HS)

| задача | правило |
|---|---|
| сортировка u32 | insertion $< 6$ ≤ `sort_unstable` $< 407$ ≤ radix |
| поиск, $n = 2^k$ | `partition_point` $< 2^{16}$ ≤ Eytzinger (до 5.7×) |
| рекуррента порядка $k$ | Китамаса $< 17$ ≤ Bostan–Mori |
| умножение длинных | школьное $< 13$ ≤ num-bigint $< 24575$ ≤ NTT |
| простое ли $n$ | пробное $< 2^{18}$ ≤ Миллер–Рабин $< 4.76 \cdot 10^9$ ≤ BPSW |

```rust
let rule = Piecewise::fit(&xs, &costs).smooth(&xs, &costs, 2.83, 1.15);
let algo = rule.choose(n);           // O(log k)
println!("{}", rule.to_rust());
```

#metod #piecewise #zamer #avtotyuner

## Связи

- [Как мерить](../metod/izmerenie.md)
- [Автотюнер](../metod/avtotyuner.md)
- [Гибридная сортировка](../sortirovka-poisk/gibridnaya-sortirovka.md)
- [Проверка простоты](../teoriya-chisel/prostota.md)
- [Умножение длинных чисел](../teoriya-chisel/umnozhenie-dlinnyh.md)

## Источник

- [docs/10, раздел 4](../../docs/10-usloviya-i-kusochnyy-vybor.md)
- [crates/autotune/src/piecewise.rs](../../crates/autotune/src/piecewise.rs)

[← Оглавление](../README.md)
