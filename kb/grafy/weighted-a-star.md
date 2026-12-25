---
title: "Weighted A* (ε-приближение)"
tags: [grafy, a-star, priblizhenie]
aliases: ["взвешенный A*"]
---

# Weighted A* (ε-приближение)

**Коротко.** $f = g + \varepsilon h$. Гарантия: путь $\le \varepsilon \cdot$ оптимум. При $\varepsilon = 2$ в 3–38 раз
быстрее A*, путь на практике длиннее на 4–28%.

| 1024² | поле | город | лабиринт | рельеф |
|---|---|---|---|---|
| время к A* | ×0.03 | ×0.28 | ×0.41 | ×0.31 |
| путь к оптимуму | +7% | +19% | +4% | +28% |

**Доказательство границы (набросок).** Пусть $h$ допустима. Когда цель извлечена, любой узел $n$ на оптимальном
пути в очереди имеет $f(n) = g(n) + \varepsilon h(n) \le \varepsilon (g(n) + h(n)) \le \varepsilon C^*$, и
$g(\text{цель}) \le f(n)$. $\square$

Где: игры, навигаторы, склад, beam-поиск в LLM (тот же компромисс $g + \varepsilon h$).

#grafy #a-star #priblizhenie

## Связи

- [A*](../grafy/a-star.md)
- [D* Lite](../grafy/d-star-lite.md)

## Источник

- [docs/02](../../docs/02-grafy.md)

[← Оглавление](../README.md)
