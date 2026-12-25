---
title: "Какую базу брать: PostgreSQL, SQLite, Turso, DuckDB, ClickHouse"
tags: [bazy-dannyh, zamer]
aliases: ["СУБД", "OLTP", "OLAP"]
---

# Какую базу брать: PostgreSQL, SQLite, Turso, DuckDB, ClickHouse

**Коротко.** Точечные запросы внутри программы — SQLite (3,5 мкс на поиск по ключу, 18 МБ памяти); сервер и транзакции, 1С —
PostgreSQL; аналитика локально и по файлам — DuckDB (`GROUP BY` по 1 млн строк за 8 мс, в 130 раз быстрее SQLite); аналитика на
сервере — ClickHouse. Turso (SQLite на Rust) пока бета: вставка в 6 раз медленнее SQLite, памяти в 8 раз больше.

| | поиск по ключу | GROUP BY 1 млн | память |
|---|---|---|---|
| SQLite | **35 мс / 10 тыс.** | 1 048 мс | **18 МБ** |
| PostgreSQL 19 | 490 мс | 59 мс | 131 МБ |
| DuckDB | 5 042 мс | **8 мс** | 123 МБ |
| ClickHouse | 20 406 мс | 10 мс | 314 МБ |

Строковые (OLTP) базы читают строку целиком — быстро найти одну. Столбцовые (OLAP) читают только нужные столбцы пачками
и считают векторно — быстро по миллионам, но каждый отдельный запрос дорог.

#bazy-dannyh #zamer

## Связи

- [N+1 и запрос в цикле](../bazy-dannyh/n-plus-1.md)
- [Индексы](../bazy-dannyh/indeksy.md)
- [Как мерить](../metod/izmerenie.md)

## Источник

- [docs/14, разделы 1–3](../../docs/14-bazy-dannyh-i-zaprosy-1c.md)
- [dbbench/src/main.rs](../../dbbench/src/main.rs)

[← Оглавление](../README.md)
