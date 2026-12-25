# graphs

Этап 2: поиск пути на сетках.

| модуль | что |
|---|---|
| `grid` | карты: рельеф Перлина, город, лабиринт, поле |
| `search` | BFS, Dijkstra, A*, weighted A*, двунаправленный |
| `jps` | Jump Point Search |
| `dstar` | D* Lite — перепланирование |
| `fast` | A* с рамкой из стен и упакованным состоянием |

Каждый ответ сверяется с Dijkstra. C-версия A* — `csrc/astar.c`.

**Главное по замеру (Ryzen 7 7840HS):** weighted A* (ε = 2) в 3–38 раз быстрее A*; D* Lite до 10.5× при изменениях карты.

**Подробно:** [docs/02-grafy.md](../../docs/02-grafy.md) · [база знаний](../../kb/README.md)

[← algo-skill](../../README.md)
