---
title: "Код без ветвлений"
tags: [nizkiy-uroven, branchless, vetvleniya]
aliases: ["branchless", "cmov"]
---

# Код без ветвлений

**Коротко.** Непредсказуемая ветка в горячем цикле дороже лишних сравнений.

- pop кучи bottom-up: одно сравнение на уровень, выбор ребёнка `c += a[c+1] < a[c]` — C A* на 13–16% быстрее Rust;
- в Go `if` не превращается в `cmov`: нужно `c += int((h[c+1]-h[c]) >> 63)` (ключи $< 2^{63}$, с `assert`);
- спуск Eytzinger `i = 2*i + (a[i] < x)`;
- условие как таблица истинности — один бит вместо цепочки if (4×).

Но сначала профиль: своя куча без ветвлений в Rust дала только ~2%, а рамка из стен — 12–26%.

#nizkiy-uroven #branchless #vetvleniya

## Связи

- [A*](../grafy/a-star.md)
- [Eytzinger](../sortirovka-poisk/eytzinger.md)
- [Таблица истинности](../logika/tablitsa-istinnosti.md)

## Источник

- [docs/07](../../docs/07-avtotyuner-i-dorabotki.md)
- [docs/09](../../docs/09-astar-ntt-bdd.md)

[← Оглавление](../README.md)
