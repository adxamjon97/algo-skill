#!/usr/bin/env python3
"""Repeats the pairs of run.sh until every one has enough undisturbed rounds.

    series.py <work folder> <results folder> [--minutes 90] [--rounds 3] [--foreign 1.5] [--pairs ID ...]

Before a variant it waits until other programs use little of the processor. A round counts only if they stayed quiet
during both variants. query-fn-empty runs the same query twice: it shows how far equal code differs in this series.
Everything goes to runs.csv, also the disturbed runs (clean = 0). The result is the smallest clean time.
"""

import argparse
import csv
import os
import subprocess
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
CHECK = "query-fn-empty"
PAIRS = (
    f"{CHECK} query-fn-virtual query-fn-return query-fn-lookup query-fn-calc query-fn-filter query-fn-batch "
    "query-fn-write query-fn-struct query-fn-group query-fn-totals bsl-fn-cache bsl-fn-portions ways-table ways-write"
).split()
FIELDS = "pair variant rows ms checksum start_mb peak_mb cpu_ms foreign_cores round clean".split()
TICKS = os.sysconf("SC_CLK_TCK")
WAIT_SECONDS = 180
SLOW_MS = 60_000  # so slow a variant is repeated only twice


def busy() -> int:
    values = [int(v) for v in Path("/proc/stat").read_text().split("\n", 1)[0].split()[1:9]]
    return sum(values) - values[3] - values[4]


def foreign_now(seconds: float = 2.0) -> float:
    before, start = busy(), time.monotonic()
    time.sleep(seconds)
    return (busy() - before) / TICKS / (time.monotonic() - start)


def wait_quiet(limit: float) -> None:
    end = time.monotonic() + WAIT_SECONDS
    while foreign_now() > limit and time.monotonic() < end:
        time.sleep(3)


def one(work: str, pair: str, variant: int) -> dict[str, str]:
    done = subprocess.run([HERE / "run.sh", "one", work, pair, str(variant)], capture_output=True, text=True)
    if done.returncode:
        raise SystemExit(f"{pair} {variant}: {done.stderr[-500:]}")
    return dict(zip(FIELDS, done.stdout.strip().split("\n")[-1].split(","), strict=False))


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("work")
    parser.add_argument("out", type=Path)
    parser.add_argument("--pairs", nargs="+", default=PAIRS)
    parser.add_argument("--minutes", type=float, default=90)
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--foreign", type=float, default=1.5)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    end = time.monotonic() + args.minutes * 60
    clean = dict.fromkeys(args.pairs, 0)
    need = dict.fromkeys(args.pairs, args.rounds)
    sums: dict[str, str] = {}
    with (args.out / "runs.csv").open("w", newline="") as file:
        table = csv.DictWriter(file, FIELDS)
        table.writeheader()
        number = 0
        while time.monotonic() < end and any(clean[p] < need[p] for p in args.pairs):
            number += 1
            for pair in [p for p in args.pairs if clean[p] < need[p]]:
                if time.monotonic() > end:
                    break
                rows = []
                for variant in (1, 2) if number % 2 else (2, 1):
                    wait_quiet(args.foreign)
                    rows.append(one(args.work, pair, variant))
                    if sums.setdefault(pair, rows[-1]["checksum"]) != rows[-1]["checksum"]:
                        raise SystemExit(f"different results: {pair}")
                good = all(float(row["foreign_cores"]) <= args.foreign for row in rows)
                clean[pair] += good
                if good and max(int(row["ms"]) for row in rows) > SLOW_MS:
                    need[pair] = min(need[pair], 2)
                for row in rows:
                    table.writerow({**row, "round": number, "clean": int(good)})
                    print(*row.values(), number, int(good), sep=",", flush=True)
                file.flush()
    print("without enough clean rounds:", [p for p in args.pairs if clean[p] < need[p]] or "none")


if __name__ == "__main__":
    main()
