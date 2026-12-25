---
title: "Разреженная таблица (RMQ)"
tags: [slozhnost, zaprosy, o-1]
aliases: ["sparse table", "RMQ"]
---

# Разреженная таблица (RMQ)

**Коротко.** $t_{k,i} = \min(a_i..a_{i+2^k-1})$; минимум на $[l, r]$ — два перекрывающихся блока:
$\min(t_{k,l}, t_{k,r-2^k+1})$, $k = \lfloor\log_2(r-l+1)\rfloor$. $O(1)$ запрос, $O(n \log n)$ память.
×2400 при $n = 10^5$.

Работает для идемпотентных операций (min, max, gcd), но не для суммы. Окупается после ~500 запросов.

#slozhnost #zaprosy #o-1

## Связи

- [Префиксные суммы](../slozhnost/prefiksnye-summy.md)
- [Монотонная очередь](../slozhnost/monotonnaya-ochered.md)

## Источник

- [docs/06: каталог снижения сложности](../../docs/06-slozhnost.md)

[← Оглавление](../README.md)
