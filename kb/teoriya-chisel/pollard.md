---
title: "Разложение: ρ-метод Полларда"
tags: [teoriya-chisel, faktorizatsiya]
aliases: ["Pollard rho", "Brent"]
---

# Разложение: ρ-метод Полларда

**Коротко.** $x \leftarrow x^2 + c \bmod n$ зацикливается по модулю делителя $p$ через $O(\sqrt p)$ шагов
(парадокс дней рождения) — $O(n^{1/4})$ для u64. Брент: произведение 128 разностей и один НОД на пачку.
`factorize` = BPSW + ρ рекурсивно.

#teoriya-chisel #faktorizatsiya

## Связи

- [Проверка простоты](../teoriya-chisel/prostota.md)
- [НОД, НОК, КТО](../teoriya-chisel/nod-nok.md)

## Источник

- [docs/11, раздел 4](../../docs/11-teoriya-chisel-i-dlinnaya-arifmetika.md)

[← Оглавление](../README.md)
