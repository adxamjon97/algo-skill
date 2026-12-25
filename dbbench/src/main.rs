//! `dbbench <engine> <rows> <dir>` — one engine per process, so peak memory (VmHWM) belongs to that engine alone.
//! Engines: sqlite (C, rusqlite), turso (SQLite rewritten in Rust), duckdb.
//! Prints CSV rows: engine,op,rows,ms. The same data (same seed) and the same SQL for every engine.
//!
//! Operations:
//! * insert     — N rows, one transaction, one prepared statement (row by row: the OLTP way);
//! * index      — CREATE INDEX on customer_id;
//! * point      — 10 000 lookups by primary key;
//! * n_plus_1   — 1 000 customers, one query per customer in a loop (the N+1 anti-pattern);
//! * one_query  — the same answer with one GROUP BY query;
//! * group_all  — SUM/COUNT over all rows grouped by customer (analytics);
//! * filter     — COUNT/AVG with a range condition and no index on it (full scan);
//! * file_mb, peak_rss_mb — size on disk and peak memory of the process.

use std::time::Instant;

const CUSTOMERS: i64 = 10_000;
const POINT_LOOKUPS: i64 = 10_000;
const N1_CUSTOMERS: i64 = 1_000;

/// Deterministic row generator (SplitMix64), so every engine stores exactly the same data.
struct Gen(u64);

impl Gen {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// (id, customer_id, amount in cents, day)
    fn row(&mut self, id: i64) -> (i64, i64, i64, i64) {
        (id, (self.next() % CUSTOMERS as u64) as i64, (self.next() % 100_000) as i64, (self.next() % 3650) as i64)
    }
}

const DDL: &str = "CREATE TABLE orders (id BIGINT PRIMARY KEY, customer_id BIGINT NOT NULL, amount BIGINT NOT NULL, day BIGINT NOT NULL)";
const INSERT: &str = "INSERT INTO orders VALUES (?, ?, ?, ?)";
const INDEX: &str = "CREATE INDEX orders_customer ON orders (customer_id)";
const POINT: &str = "SELECT amount FROM orders WHERE id = ?";
const PER_CUSTOMER: &str = "SELECT SUM(amount) FROM orders WHERE customer_id = ?";
const ONE_QUERY: &str = "SELECT SUM(amount) FROM orders WHERE customer_id < 1000 GROUP BY customer_id";
const GROUP_ALL: &str = "SELECT customer_id, SUM(amount), COUNT(*) FROM orders GROUP BY customer_id";
const FILTER: &str = "SELECT COUNT(*), AVG(amount) FROM orders WHERE amount > 50000 AND day BETWEEN 1000 AND 2000";

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

fn peak_rss_mb() -> f64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:")).map(|l| l.to_string()))
        .and_then(|l| l.split_whitespace().nth(1).and_then(|k| k.parse::<f64>().ok()))
        .map_or(f64::NAN, |kb| kb / 1024.0)
}

fn dir_mb(dir: &std::path::Path) -> f64 {
    std::fs::read_dir(dir)
        .map(|it| it.filter_map(|e| e.ok()?.metadata().ok()).map(|m| m.len()).sum::<u64>())
        .unwrap_or(0) as f64
        / 1048576.0
}

/// One engine behind one interface, so the measurement loop is written once (DRY) and every
/// engine is measured by the same code.
trait Engine {
    fn exec(&mut self, sql: &str) -> Result<(), String>;
    fn insert_all(&mut self, n: i64) -> Result<(), String>;
    /// Run `sql` with one integer parameter for each value; returns a checksum of the results.
    fn query_each(&mut self, sql: &str, params: &mut dyn Iterator<Item = i64>) -> Result<i64, String>;
    /// Run `sql` without parameters; returns a checksum (sum of the integer columns of every row).
    fn query_sum(&mut self, sql: &str) -> Result<i64, String>;
    /// (size on disk in MB, peak memory in MB) when the engine lives outside this process (a server);
    /// None for embedded engines, which are measured from this process.
    fn server_footprint(&mut self) -> Option<(f64, f64)> {
        None
    }
}

fn e<E: std::fmt::Display>(x: E) -> String {
    x.to_string()
}

struct Sqlite(rusqlite::Connection);

impl Engine for Sqlite {
    fn exec(&mut self, sql: &str) -> Result<(), String> {
        self.0.execute_batch(sql).map_err(e)
    }
    fn insert_all(&mut self, n: i64) -> Result<(), String> {
        let tx = self.0.transaction().map_err(e)?;
        {
            let mut st = tx.prepare(INSERT).map_err(e)?;
            let mut g = Gen(42);
            for id in 0..n {
                let (a, b, c, d) = g.row(id);
                st.execute((a, b, c, d)).map_err(e)?;
            }
        }
        tx.commit().map_err(e)
    }
    fn query_each(&mut self, sql: &str, params: &mut dyn Iterator<Item = i64>) -> Result<i64, String> {
        let mut st = self.0.prepare_cached(sql).map_err(e)?;
        let mut acc = 0i64;
        for p in params {
            let v: Option<i64> = st.query_row([p], |r| r.get(0)).map_err(e)?;
            acc = acc.wrapping_add(v.unwrap_or(0));
        }
        Ok(acc)
    }
    fn query_sum(&mut self, sql: &str) -> Result<i64, String> {
        let mut st = self.0.prepare(sql).map_err(e)?;
        let cols = st.column_count();
        let mut rows = st.query([]).map_err(e)?;
        let mut acc = 0i64;
        while let Some(r) = rows.next().map_err(e)? {
            for c in 0..cols {
                // AVG is REAL in SQLite: fall back to f64 and keep the integer part, like the other engines.
                let v = match r.get::<_, Option<i64>>(c) {
                    Ok(v) => v,
                    Err(_) => r.get::<_, Option<f64>>(c).ok().flatten().map(|f| f as i64),
                };
                acc = acc.wrapping_add(v.unwrap_or(0));
            }
        }
        Ok(acc)
    }
}

struct Duck(duckdb::Connection);

impl Engine for Duck {
    fn exec(&mut self, sql: &str) -> Result<(), String> {
        self.0.execute_batch(sql).map_err(e)
    }
    fn insert_all(&mut self, n: i64) -> Result<(), String> {
        let tx = self.0.transaction().map_err(e)?;
        {
            let mut st = tx.prepare(INSERT).map_err(e)?;
            let mut g = Gen(42);
            for id in 0..n {
                let (a, b, c, d) = g.row(id);
                st.execute(duckdb::params![a, b, c, d]).map_err(e)?;
            }
        }
        tx.commit().map_err(e)
    }
    fn query_each(&mut self, sql: &str, params: &mut dyn Iterator<Item = i64>) -> Result<i64, String> {
        let mut st = self.0.prepare_cached(sql).map_err(e)?;
        let mut acc = 0i64;
        for p in params {
            let v: Option<i64> = st.query_row([p], |r| r.get(0)).map_err(e)?;
            acc = acc.wrapping_add(v.unwrap_or(0));
        }
        Ok(acc)
    }
    fn query_sum(&mut self, sql: &str) -> Result<i64, String> {
        let mut st = self.0.prepare(sql).map_err(e)?;
        let mut rows = st.query([]).map_err(e)?;
        let mut acc = 0i64;
        while let Some(r) = rows.next().map_err(e)? {
            let cols = r.as_ref().column_count();
            for c in 0..cols {
                if let Ok(Some(v)) = r.get::<_, Option<i64>>(c) {
                    acc = acc.wrapping_add(v);
                }
            }
        }
        Ok(acc)
    }
}

/// DuckDB's bulk path: the Appender writes column chunks directly, no SQL per row.
struct DuckAppender(Duck);

impl Engine for DuckAppender {
    fn exec(&mut self, sql: &str) -> Result<(), String> {
        self.0.exec(sql)
    }
    fn insert_all(&mut self, n: i64) -> Result<(), String> {
        let mut ap = self.0 .0.appender("orders").map_err(e)?;
        let mut g = Gen(42);
        for id in 0..n {
            let (a, b, c, d) = g.row(id);
            ap.append_row(duckdb::params![a, b, c, d]).map_err(e)?;
        }
        ap.flush().map_err(e)
    }
    fn query_each(&mut self, sql: &str, params: &mut dyn Iterator<Item = i64>) -> Result<i64, String> {
        self.0.query_each(sql, params)
    }
    fn query_sum(&mut self, sql: &str) -> Result<i64, String> {
        self.0.query_sum(sql)
    }
}

struct Turso {
    rt: tokio::runtime::Runtime,
    conn: turso::Connection,
    _db: turso::Database,
}

fn turso_int(v: turso::Value) -> i64 {
    match v {
        turso::Value::Integer(i) => i,
        turso::Value::Real(f) => f as i64,
        _ => 0,
    }
}

impl Engine for Turso {
    fn exec(&mut self, sql: &str) -> Result<(), String> {
        let c = &self.conn;
        self.rt.block_on(async { c.execute_batch(sql).await.map_err(e) })
    }
    fn insert_all(&mut self, n: i64) -> Result<(), String> {
        let c = &self.conn;
        self.rt.block_on(async {
            c.execute("BEGIN", ()).await.map_err(e)?;
            let mut st = c.prepare(INSERT).await.map_err(e)?;
            let mut g = Gen(42);
            for id in 0..n {
                let (a, b, cc, d) = g.row(id);
                st.execute((a, b, cc, d)).await.map_err(e)?;
                st.reset().map_err(e)?;
            }
            c.execute("COMMIT", ()).await.map_err(e)?;
            Ok(())
        })
    }
    fn query_each(&mut self, sql: &str, params: &mut dyn Iterator<Item = i64>) -> Result<i64, String> {
        let c = &self.conn;
        self.rt.block_on(async {
            let mut st = c.prepare(sql).await.map_err(e)?;
            let mut acc = 0i64;
            for p in params {
                let mut rows = st.query([p]).await.map_err(e)?;
                if let Some(r) = rows.next().await.map_err(e)? {
                    acc = acc.wrapping_add(turso_int(r.get_value(0).map_err(e)?));
                }
                drop(rows);
                st.reset().map_err(e)?;
            }
            Ok(acc)
        })
    }
    fn query_sum(&mut self, sql: &str) -> Result<i64, String> {
        let c = &self.conn;
        self.rt.block_on(async {
            let mut rows = c.query(sql, ()).await.map_err(e)?;
            let mut acc = 0i64;
            while let Some(r) = rows.next().await.map_err(e)? {
                for i in 0..r.column_count() {
                    acc = acc.wrapping_add(turso_int(r.get_value(i).map_err(e)?));
                }
            }
            Ok(acc)
        })
    }
}

/// PostgreSQL over TCP (the `postgres` crate, synchronous). The URL comes from the DBBENCH_PG environment
/// variable, so no credentials live in the code. `?` placeholders are rewritten to `$1..$n`.
struct Pg {
    c: postgres::Client,
    backend_pid: i32,
    copy: bool,
}

fn pg_sql(sql: &str) -> String {
    // SUM(bigint) and AVG are `numeric` in PostgreSQL: cast to text, `pg_int` keeps the integer part.
    let sql = sql.replace("SUM(amount)", "SUM(amount)::text").replace("AVG(amount)", "AVG(amount)::text");
    let mut out = String::with_capacity(sql.len() + 8);
    let mut k = 0;
    for ch in sql.chars() {
        if ch == '?' {
            k += 1;
            out.push_str(&format!("${k}"));
        } else {
            out.push(ch);
        }
    }
    out
}

fn pg_int(r: &postgres::Row, i: usize) -> i64 {
    if let Ok(Some(v)) = r.try_get::<_, Option<i64>>(i) {
        return v;
    }
    if let Ok(Some(v)) = r.try_get::<_, Option<String>>(i) {
        return v.split('.').next().and_then(|x| x.parse().ok()).unwrap_or(0);
    }
    0
}

fn vm_hwm_mb(pid: i32) -> f64 {
    std::fs::read_to_string(format!("/proc/{pid}/status"))
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:")).map(|l| l.to_string()))
        .and_then(|l| l.split_whitespace().nth(1).and_then(|k| k.parse::<f64>().ok()))
        .map_or(f64::NAN, |kb| kb / 1024.0)
}

impl Engine for Pg {
    fn exec(&mut self, sql: &str) -> Result<(), String> {
        self.c.batch_execute(sql).map_err(e)
    }
    fn insert_all(&mut self, n: i64) -> Result<(), String> {
        if self.copy {
            // COPY ... FROM STDIN (BINARY): PostgreSQL's bulk path, no statement per row.
            use postgres::binary_copy::BinaryCopyInWriter;
            use postgres::types::Type;
            let mut tx = self.c.transaction().map_err(e)?;
            let sink = tx.copy_in("COPY orders FROM STDIN (FORMAT BINARY)").map_err(e)?;
            let mut w = BinaryCopyInWriter::new(sink, &[Type::INT8, Type::INT8, Type::INT8, Type::INT8]);
            let mut g = Gen(42);
            for id in 0..n {
                let (a, b, c, d) = g.row(id);
                w.write(&[&a, &b, &c, &d]).map_err(e)?;
            }
            w.finish().map_err(e)?;
            return tx.commit().map_err(e);
        }
        let mut tx = self.c.transaction().map_err(e)?;
        let st = tx.prepare(&pg_sql(INSERT)).map_err(e)?;
        let mut g = Gen(42);
        for id in 0..n {
            let (a, b, c, d) = g.row(id);
            tx.execute(&st, &[&a, &b, &c, &d]).map_err(e)?;
        }
        tx.commit().map_err(e)
    }
    fn query_each(&mut self, sql: &str, params: &mut dyn Iterator<Item = i64>) -> Result<i64, String> {
        let st = self.c.prepare(&pg_sql(sql)).map_err(e)?;
        let mut acc = 0i64;
        for p in params {
            for r in self.c.query(&st, &[&p]).map_err(e)? {
                acc = acc.wrapping_add(pg_int(&r, 0));
            }
        }
        Ok(acc)
    }
    fn query_sum(&mut self, sql: &str) -> Result<i64, String> {
        let mut acc = 0i64;
        for r in self.c.query(pg_sql(sql).as_str(), &[]).map_err(e)? {
            for i in 0..r.len() {
                acc = acc.wrapping_add(pg_int(&r, i));
            }
        }
        Ok(acc)
    }
    fn server_footprint(&mut self) -> Option<(f64, f64)> {
        // Table + indexes on disk; peak memory of this connection's backend process (same machine only).
        let bytes: i64 = self.c.query_one("SELECT pg_total_relation_size('orders')", &[]).ok()?.get(0);
        Some((bytes as f64 / 1048576.0, vm_hwm_mb(self.backend_pid)))
    }
}

fn open(engine: &str, dir: &std::path::Path) -> Result<Box<dyn Engine>, String> {
    std::fs::create_dir_all(dir).map_err(e)?;
    match engine {
        "sqlite" => {
            let c = rusqlite::Connection::open(dir.join("db.sqlite")).map_err(e)?;
            c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;").map_err(e)?;
            Ok(Box::new(Sqlite(c)))
        }
        "turso" => {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(e)?;
            let path = dir.join("db.turso");
            let path = path.to_str().ok_or("path is not UTF-8")?.to_string();
            let db = rt.block_on(async { turso::Builder::new_local(&path).build().await }).map_err(e)?;
            let conn = db.connect().map_err(e)?;
            Ok(Box::new(Turso { rt, conn, _db: db }))
        }
        "duckdb" => Ok(Box::new(Duck(duckdb::Connection::open(dir.join("db.duckdb")).map_err(e)?))),
        "duckdb_appender" => {
            Ok(Box::new(DuckAppender(Duck(duckdb::Connection::open(dir.join("db.duckdb")).map_err(e)?))))
        }
        "postgres" | "postgres_copy" => {
            let url = std::env::var("DBBENCH_PG").map_err(|_| "set DBBENCH_PG=postgresql://user@host:port/db")?;
            let mut c = postgres::Client::connect(&url, postgres::NoTls).map_err(e)?;
            c.batch_execute("DROP TABLE IF EXISTS orders").map_err(e)?;
            let backend_pid: i32 = c.query_one("SELECT pg_backend_pid()", &[]).map_err(e)?.get(0);
            Ok(Box::new(Pg { c, backend_pid, copy: engine == "postgres_copy" }))
        }
        _ => Err(format!("unknown engine {engine}: sqlite | turso | duckdb | duckdb_appender | postgres | postgres_copy")),
    }
}

fn run(engine: &str, n: i64, dir: &std::path::Path) -> Result<Vec<(String, f64)>, String> {
    let mut db = open(engine, dir)?;
    let mut out = Vec::new();
    db.exec(DDL)?;
    let t = Instant::now();
    db.insert_all(n)?;
    out.push(("insert".into(), ms(t)));
    let t = Instant::now();
    db.exec(INDEX)?;
    out.push(("index".into(), ms(t)));

    let mut g = Gen(7);
    let keys: Vec<i64> = (0..POINT_LOOKUPS).map(|_| (g.next() % n as u64) as i64).collect();
    let t = Instant::now();
    let c1 = db.query_each(POINT, &mut keys.iter().copied())?;
    out.push(("point".into(), ms(t)));

    let t = Instant::now();
    let a = db.query_each(PER_CUSTOMER, &mut (0..N1_CUSTOMERS))?;
    out.push(("n_plus_1".into(), ms(t)));
    let t = Instant::now();
    let b = db.query_sum(ONE_QUERY)?;
    out.push(("one_query".into(), ms(t)));
    if a != b {
        return Err(format!("{engine}: N+1 checksum {a} != one query {b}"));
    }

    let t = Instant::now();
    let c2 = db.query_sum(GROUP_ALL)?;
    out.push(("group_all".into(), ms(t)));
    let t = Instant::now();
    let c3 = db.query_sum(FILTER)?;
    out.push(("filter".into(), ms(t)));
    eprintln!("{engine}: checksums point {c1} group {c2} filter {c3}");
    match db.server_footprint() {
        Some((disk, rss)) => {
            out.push(("file_mb".into(), disk));
            out.push(("peak_rss_mb".into(), rss));
            out.push(("client_rss_mb".into(), peak_rss_mb()));
        }
        None => {
            drop(db);
            out.push(("file_mb".into(), dir_mb(dir)));
            out.push(("peak_rss_mb".into(), peak_rss_mb()));
        }
    }
    Ok(out)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 4 {
        eprintln!("usage: dbbench sqlite|turso|duckdb|duckdb_appender|postgres|postgres_copy ROWS EMPTY_DIR");
        std::process::exit(2);
    }
    let n: i64 = match a[2].parse() {
        Ok(n) if (1_000..=100_000_000).contains(&n) => n,
        _ => {
            eprintln!("ROWS must be 1000..=100000000");
            std::process::exit(2);
        }
    };
    let dir = std::path::Path::new(&a[3]);
    if dir.exists() && std::fs::read_dir(dir).map(|mut d| d.next().is_some()).unwrap_or(true) {
        eprintln!("{} must be empty or absent (refusing to touch existing files)", dir.display());
        std::process::exit(2);
    }
    match run(&a[1], n, dir) {
        Ok(rows) => {
            for (op, v) in rows {
                println!("{},{},{},{:.3}", a[1], op, n, v);
            }
        }
        Err(msg) => {
            eprintln!("error: {msg}");
            std::process::exit(1);
        }
    }
}
