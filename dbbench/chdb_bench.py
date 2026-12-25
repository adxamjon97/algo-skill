"""ClickHouse (embedded, chDB) on the same data and queries as dbbench.

    python chdb_bench.py ROWS EMPTY_DIR

Prints CSV rows engine,op,rows,value like dbbench. Rows come from the same SplitMix64 generator (seed 42),
so the checksums match the other engines. Loading goes through a CSV file — ClickHouse's normal bulk path;
row-by-row INSERT is not how ClickHouse is meant to be used, and the numbers below show why.
"""
import os
import resource
import sys
import time

import chdb.session as chs

M = (1 << 64) - 1
CUSTOMERS = 10_000


class Gen:
    def __init__(self, seed):
        self.s = seed

    def next(self):
        self.s = (self.s + 0x9E3779B97F4A7C15) & M
        z = self.s
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & M
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & M
        return z ^ (z >> 31)

    def row(self, i):
        return i, self.next() % CUSTOMERS, self.next() % 100_000, self.next() % 3650


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: chdb_bench.py ROWS EMPTY_DIR")
    n = int(sys.argv[1])
    if not 1000 <= n <= 100_000_000:
        sys.exit("ROWS must be 1000..=100000000")
    d = sys.argv[2]
    if os.path.exists(d) and os.listdir(d):
        sys.exit(f"{d} must be empty or absent")
    os.makedirs(d, exist_ok=True)
    csv = os.path.join(d, "orders.csv")
    g = Gen(42)
    with open(csv, "w") as f:
        for i in range(n):
            f.write("%d,%d,%d,%d\n" % g.row(i))
    os.chmod(csv, 0o600)

    s = chs.Session(os.path.join(d, "ch"))
    out = []

    def q(sql):
        return s.query(sql, "CSV").bytes().decode()

    def timed(op, f):
        t = time.perf_counter()
        r = f()
        out.append((op, (time.perf_counter() - t) * 1e3))
        return r

    q("CREATE TABLE orders (id Int64, customer_id Int64, amount Int64, day Int64) ENGINE = MergeTree ORDER BY id")
    timed("insert", lambda: q(f"INSERT INTO orders SELECT * FROM file('{csv}', CSV, 'id Int64, customer_id Int64, amount Int64, day Int64')"))
    # ClickHouse has no B-tree secondary index; the closest is a data-skipping index.
    timed("index", lambda: (q("ALTER TABLE orders ADD INDEX ic customer_id TYPE minmax GRANULARITY 1"),
                            q("ALTER TABLE orders MATERIALIZE INDEX ic SETTINGS mutations_sync = 1")))
    g = Gen(7)
    keys = [g.next() % n for _ in range(10_000)]
    c1 = timed("point", lambda: sum(int(q(f"SELECT amount FROM orders WHERE id = {k}") or 0) for k in keys))
    a = timed("n_plus_1", lambda: sum(int(q(f"SELECT sum(amount) FROM orders WHERE customer_id = {c}")) for c in range(1000)))
    b = timed("one_query", lambda: sum(int(x) for x in q(
        "SELECT sum(amount) FROM orders WHERE customer_id < 1000 GROUP BY customer_id").split()))
    if a != b:
        sys.exit(f"N+1 checksum {a} != one query {b}")
    timed("group_all", lambda: q("SELECT customer_id, sum(amount), count() FROM orders GROUP BY customer_id"))
    timed("filter", lambda: q("SELECT count(), avg(amount) FROM orders WHERE amount > 50000 AND day BETWEEN 1000 AND 2000"))
    print(f"clickhouse: checksum point {c1}", file=sys.stderr)
    s.close()
    os.remove(csv)
    size = sum(os.path.getsize(os.path.join(r, f)) for r, _, fs in os.walk(d) for f in fs)
    out.append(("file_mb", size / 1048576))
    out.append(("peak_rss_mb", resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024))
    for op, v in out:
        print(f"clickhouse,{op},{n},{v:.3f}")


if __name__ == "__main__":
    main()
