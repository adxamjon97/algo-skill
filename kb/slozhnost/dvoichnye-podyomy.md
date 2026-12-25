---
title: "Двоичные подъёмы"
tags: [slozhnost, derevya, o-log-n]
aliases: ["binary lifting", "LCA"]
---

# Двоичные подъёмы

**Коротко.** $up_{k}(v) = up_{k-1}(up_{k-1}(v))$ — предок на $2^k$ уровней выше; $k$-й предок и LCA за
$O(\log n)$. ×1070 к подъёму по одному при $n = 10^5$. То же удвоение, что в [быстрой степени](../stepeni/dvoichnaya-stepen.md).

#slozhnost #derevya #o-log-n

## Связи

- [DSU](../slozhnost/dsu.md)
- [Двоичная степень](../stepeni/dvoichnaya-stepen.md)

## Источник

- [docs/06: каталог снижения сложности](../../docs/06-slozhnost.md)

[← Оглавление](../README.md)
