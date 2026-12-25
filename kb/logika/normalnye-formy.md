---
title: "СДНФ, СКНФ, МДНФ, МКНФ"
tags: [logika, bulevy-funktsii, vosstanovlenie]
aliases: ["DNSH", "KNSH", "MDNSH", "MKNSH", "Куайн–Мак-Класки"]
---

# СДНФ, СКНФ, МДНФ, МКНФ

**Коротко.** Условие по известным результатам:

- **СДНФ** — дизъюнкция строк таблицы, где 1; **СКНФ** — конъюнкция по строкам, где 0;
- **МДНФ** — Куайн–Мак-Класки + существенные импликанты + жадное покрытие: правило доступа 1488 → 15 литералов;
- **МКНФ** — двойственностью: МДНФ отрицания, затем де Морган;
- `best_form` берёт самую короткую.

Точная минимизация экспоненциальна (~$3^n/n$; 1 с при 12 входах, 100 с при 14) — дальше Espresso, BDD или
SAT/Z3.

#logika #bulevy-funktsii #vosstanovlenie

## Связи

- [Законы логики](../logika/zakony-logiki.md)
- [Жегалкин](../logika/zhegalkin.md)
- [BDD](../logika/bdd.md)
- [Таблица истинности](../logika/tablitsa-istinnosti.md)

## Источник

- [docs/10, раздел 3](../../docs/10-usloviya-i-kusochnyy-vybor.md)
- [docs/08](../../docs/08-vosstanovlenie-funktsiy-i-stepeni.md)

[← Оглавление](../README.md)
