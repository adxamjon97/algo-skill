"""Bar charts for dbbench: minimum of the runs, log scale. python plot.py CSV OUTDIR"""
import collections
import csv
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt

ENGINES = [("sqlite", "SQLite (C)"), ("turso", "Turso (Rust)"), ("duckdb_appender", "DuckDB"),
           ("pg18", "PostgreSQL 18"), ("pg19", "PostgreSQL 19"), ("clickhouse", "ClickHouse")]
COLORS = ["#0072B2", "#56B4E9", "#E69F00", "#009E73", "#00785A", "#D55E00"]
CHARTS = {
    "oltp": ("Транзакционная нагрузка, 1 млн строк: меньше — лучше",
             [("point", "10 000 поисков\nпо ключу"), ("n_plus_1", "N+1: 1 000\nзапросов в цикле"), ("one_query", "то же\nодним запросом")]),
    "olap": ("Аналитика, 1 млн строк: меньше — лучше",
             [("group_all", "GROUP BY по всем\nстрокам"), ("filter", "фильтр без индекса\n(полный просмотр)"), ("index", "CREATE INDEX")]),
}


def main(path, outdir):
    d = collections.defaultdict(list)
    for r in csv.DictReader(open(path)):
        if r["rows"] == "1000000" and r["op"] != "insert":
            # pg18 and pg18_copy hold the same table (loaded two ways): pool their runs
            d[(r["engine"].replace("_copy", ""), r["op"])].append(float(r["value"]))
    for name, (title, ops) in CHARTS.items():
        engines = [(e, lbl, c) for (e, lbl), c in zip(ENGINES, COLORS) if any((e, o) in d for o, _ in ops)]
        fig, ax = plt.subplots(figsize=(11, 5.2), dpi=150)
        w = 0.8 / len(engines)
        for k, (e, lbl, c) in enumerate(engines):
            xs = [i + (k - (len(engines) - 1) / 2) * w for i in range(len(ops))]
            ys = [min(d[(e, o)]) if (e, o) in d else 0 for o, _ in ops]
            bars = ax.bar(xs, ys, w * 0.92, label=lbl, color=c)
            for b, y in zip(bars, ys):
                if y:
                    ax.text(b.get_x() + b.get_width() / 2, y * 1.08, f"{y:.0f}" if y >= 10 else f"{y:.1f}",
                            ha="center", va="bottom", fontsize=7, color="#333")
        ax.set_yscale("log")
        ax.set_ylabel("мс, логарифмическая шкала")
        ax.set_xticks(range(len(ops)), [lbl for _, lbl in ops])
        ax.set_title(title, loc="left", fontsize=12, fontweight="bold")
        ax.spines[["top", "right"]].set_visible(False)
        ax.grid(axis="y", color="#e5e5e5", linewidth=0.6)
        ax.set_axisbelow(True)
        ax.legend(frameon=False, fontsize=8, ncol=len(engines), loc="upper center", bbox_to_anchor=(0.5, -0.12))
        fig.tight_layout()
        fig.savefig(f"{outdir}/db-{name}.png")
        fig.savefig(f"{outdir}/db-{name}.svg")
        plt.close(fig)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
