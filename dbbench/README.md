# dbbench

Этап 14: одни и те же данные и запросы на SQLite (C), Turso (SQLite на Rust), DuckDB, PostgreSQL 18/19 и ClickHouse (chDB).

Отдельный крейт **вне** основного workspace: DuckDB и SQLite собираются из C/C++ (около 12 минут), основной `lab` от них не зависит.

```bash
cargo build --release --target x86_64-unknown-linux-gnu   # --target: статическая сборка не мешает proc-macro
dbbench sqlite|turso|duckdb|duckdb_appender ROWS EMPTY_DIR
DBBENCH_PG=postgresql://user@host:port/db dbbench postgres|postgres_copy ROWS EMPTY_DIR
python chdb_bench.py ROWS EMPTY_DIR          # pip install chdb
python plot.py RESULTS.csv OUTDIR           # графики
```

**Главное по замеру (1 млн строк):** поиск по ключу — SQLite (3,5 мкс); `GROUP BY` — DuckDB 8 мс и ClickHouse 10 мс против 1 048 мс у SQLite; N+1 в PostgreSQL в 5–6 раз медленнее одного запроса, в ClickHouse — в 600; Turso: вставка в 6 раз медленнее SQLite.

**Подробно:** [docs/14](../docs/14-bazy-dannyh-i-zaprosy-1c.md) · [база знаний](../kb/bazy-dannyh/README.md)

[← algo-skill](../README.md)
