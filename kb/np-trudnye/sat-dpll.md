---
title: "SAT: перебор и DPLL"
tags: [np-trudnye, sat, logika, bezopasnost]
aliases: ["DPLL", "CDCL", "выполнимость"]
---

# SAT: перебор и DPLL

**Коротко.** Полиномиальный алгоритм для SAT неизвестен (P vs NP открыта). DPLL = ветвление + распространение
единичных дизъюнктов: на случайном 3-SAT ($m = 4{,}26n$) при n = 23 в 3 500 раз быстрее перебора (25 мкс против
86 мс), но остаётся экспоненциальным: n = 64 — 0,44 мс, n = 128 — 58 мс. На чужих данных — только с бюджетом.

Промышленные решатели (CDCL: Kissat, CaDiCaL) добавляют обучение на конфликтах, наблюдаемые литералы и рестарты.
Свой решатель писать стоит только для обучения; в работе — внешний решатель через формат DIMACS.

```rust
match dpll(n, &clauses, 1_000_000).0 {
    None => /* бюджет исчерпан: ответа нет, а не «невыполнимо» */,
    Some(None) => /* доказано: невыполнимо */,
    Some(Some(v)) => /* выполняющий набор */,
}
```

#np-trudnye #sat #logika #bezopasnost

## Связи

- [2-SAT](../grafy/topo-scc-2sat.md)
- [Таблица истинности](../logika/tablitsa-istinnosti.md)
- [BDD](../logika/bdd.md)
- [Рюкзак](../np-trudnye/rukzak.md)

## Источник

- [docs/13, раздел 5](../../docs/13-e-maxx-codeforces-np.md)
- [crates/classic/src/sat.rs](../../crates/classic/src/sat.rs)

[← Оглавление](../README.md)
