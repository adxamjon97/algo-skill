#!/usr/bin/env python3
"""algo-skill report: reads the CSVs of one run directory and writes report.html + summary.json.

Usage: python3 tools/report.py results/<run>

Only the standard library is used, so it runs anywhere python3 exists. Charts are inline SVG.
"""
import csv
import html
import json
import math
import sys
from collections import defaultdict
from pathlib import Path

PALETTE = ["#2563eb", "#dc2626", "#16a34a", "#d97706", "#7c3aed", "#0891b2", "#db2777", "#65a30d",
           "#ea580c", "#4f46e5", "#0d9488", "#b91c1c", "#a16207", "#9333ea", "#0284c7", "#15803d",
           "#be185d", "#525252", "#854d0e", "#1d4ed8"]

DIST_RU = {
    "random": "случайные", "sorted": "отсортированные", "reversed": "обратный порядок", "nearly_sorted": "почти отсортированные",
    "few_unique": "16 различных значений", "perlin": "Перлин (гладкие, похожи на реальные данные)",
}


def read_rows(run: Path, names):
    rows = []
    for name in names:
        p = run / name
        if p.exists():
            with p.open() as f:
                for r in csv.DictReader(f):
                    r["n"] = int(r["n"])
                    r["ns_per_op"] = float(r["ns_per_op"])
                    r["key"] = f'{r["lang"]}/{r["algo"]}'
                    rows.append(r)
    return rows


def fmt_n(n):
    for unit, k in (("M", 1 << 20), ("K", 1 << 10)):
        if n >= k and n % k == 0:
            return f"{n // k}{unit}"
    return str(n)


def svg_chart(series, title, ylabel, highlight):
    """series: {key: [(n, y), ...]}; log2 x, log10 y."""
    W, H, L, R, T, B = 860, 420, 64, 230, 30, 44
    pts = [p for s in series.values() for p in s if p[1] > 0]
    if not pts:
        return ""
    xs = [math.log2(n) for n, _ in pts]
    ys = [math.log10(y) for _, y in pts]
    x0, x1 = min(xs), max(xs)
    y0, y1 = math.floor(min(ys) * 2) / 2, math.ceil(max(ys) * 2) / 2
    if x1 == x0:
        x1 += 1
    if y1 == y0:
        y1 += 0.5
    sx = lambda v: L + (math.log2(v) - x0) / (x1 - x0) * (W - L - R)
    sy = lambda v: T + (1 - (math.log10(v) - y0) / (y1 - y0)) * (H - T - B)
    out = [f'<svg viewBox="0 0 {W} {H}" class="chart" role="img" aria-label="{html.escape(title)}">',
           f'<text x="{L}" y="18" class="ct">{html.escape(title)}</text>']
    # grid
    yv = y0
    while yv <= y1 + 1e-9:
        y = T + (1 - (yv - y0) / (y1 - y0)) * (H - T - B)
        val = 10 ** yv
        lab = f"{val:.3g}"
        out.append(f'<line x1="{L}" x2="{W - R}" y1="{y:.1f}" y2="{y:.1f}" class="grid"/>'
                   f'<text x="{L - 6}" y="{y + 4:.1f}" class="ax" text-anchor="end">{lab}</text>')
        yv += 0.5
    ns = sorted({n for s in series.values() for n, _ in s})
    for n in ns:
        x = sx(n)
        out.append(f'<line x1="{x:.1f}" x2="{x:.1f}" y1="{T}" y2="{H - B}" class="grid"/>'
                   f'<text x="{x:.1f}" y="{H - B + 16}" class="ax" text-anchor="middle">{fmt_n(n)}</text>')
    out.append(f'<text x="{(L + W - R) / 2}" y="{H - 6}" class="ax" text-anchor="middle">n (log₂)</text>')
    out.append(f'<text x="14" y="{(T + H - B) / 2}" class="ax" transform="rotate(-90 14 {(T + H - B) / 2})" '
               f'text-anchor="middle">{html.escape(ylabel)} (log)</text>')
    for i, (key, s) in enumerate(sorted(series.items())):
        c = PALETTE[i % len(PALETTE)]
        hot = key in highlight
        d = " ".join(f'{"M" if j == 0 else "L"}{sx(n):.1f},{sy(y):.1f}' for j, (n, y) in enumerate(sorted(s)) if y > 0)
        out.append(f'<path d="{d}" fill="none" stroke="{c}" stroke-width="{2.6 if hot else 1.1}" '
                   f'opacity="{1 if hot else 0.45}"><title>{html.escape(key)}</title></path>')
        ly = T + 12 + i * 15
        weight = ' font-weight="600"' if hot else ""
        out.append(f'<line x1="{W - R + 12}" x2="{W - R + 32}" y1="{ly - 4}" y2="{ly - 4}" stroke="{c}" '
                   f'stroke-width="{3 if hot else 1.5}"/><text x="{W - R + 37}" y="{ly}" class="lg"'
                   f'{weight}>{html.escape(key)}</text>')
    out.append("</svg>")
    return "\n".join(out)


def winners(rows):
    """{n: sorted [(ns, key)]}"""
    by_n = defaultdict(list)
    for r in rows:
        by_n[r["n"]].append((r["ns_per_op"], r["key"]))
    return {n: sorted(v) for n, v in sorted(by_n.items())}


def crossovers(win, tie=1.05):
    """Where the winner changes. A previous winner within `tie` (5%) of the best is kept: such gaps are noise."""
    out, prev = [], None
    for n, v in win.items():
        best_ns, best = v[0]
        prev_ns = next((ns for ns, k in v if k == prev), None)
        if prev_ns is not None and prev_ns <= best_ns * tie:
            continue
        out.append((n, best))
        prev = best
    return out


def section_task(rows, task, unit, mem):
    parts, summary = [], {}
    dists = sorted({r["dist"] for r in rows}, key=lambda d: list(DIST_RU).index(d) if d in DIST_RU else 99)
    for d in dists:
        rs = [r for r in rows if r["dist"] == d]
        win = winners(rs)
        cx = crossovers(win)
        hl = {k for _, k in cx}
        if task == "sort":
            hl.add("rust/lab_hybrid")
        series = defaultdict(list)
        for r in rs:
            series[r["key"]].append((r["n"], r["ns_per_op"]))
        parts.append(f'<h3>{html.escape(DIST_RU.get(d, d))} <small>({d})</small></h3>')
        parts.append(svg_chart(series, f"{task}: {d}", unit, hl))
        parts.append("<p><b>Точки пересечения</b> (n, где меняется лидер): " +
                     ", ".join(f"n ≥ {fmt_n(n)}: <code>{html.escape(k)}</code>" for n, k in cx) + "</p>")
        trs = []
        for n, v in win.items():
            best_ns, best = v[0]
            second = f"{html.escape(v[1][1])} (×{v[1][0] / best_ns:.2f})" if len(v) > 1 else ""
            hyb = ""
            if task == "sort":
                h = next((ns for ns, k in v if k == "rust/lab_hybrid"), None)
                if h is not None:
                    ratio = h / best_ns
                    cls = "ok" if ratio <= 1.15 else ("warn" if ratio <= 1.5 else "bad")
                    hyb = f'<td class="{cls}">×{ratio:.2f}</td>'
            trs.append(f"<tr><td>{fmt_n(n)}</td><td><code>{html.escape(best)}</code></td><td>{best_ns:.3f}</td>"
                       f"<td>{mem.get(best, '')}</td><td>{second}</td>{hyb}</tr>")
        hyb_h = "<th>lab_hybrid / лидер</th>" if task == "sort" else ""
        parts.append(f'<table><tr><th>n</th><th>лидер</th><th>{unit}</th><th>доп. память</th>'
                     f'<th>2-е место</th>{hyb_h}</tr>{"".join(trs)}</table>')
        summary[d] = {"crossovers": [{"from_n": n, "best": k} for n, k in cx],
                      "best": {str(n): {"algo": v[0][1], task + "_ns": v[0][0]} for n, v in win.items()}}
    return "\n".join(parts), summary


MAP_RU = {"open": "открытое поле (10% препятствий)", "city": "город (здания, 35% препятствий)",
          "maze": "лабиринт", "terrain": "рельеф Перлина (цена 1..9, вода = препятствие)"}


def read_ext(run, names):
    rows = []
    for name in names:
        p = run / name
        if p.exists():
            with p.open() as f:
                rows.extend(csv.DictReader(f))
    return rows


def section_graphs(rows):
    parts, summary = [], {}
    for m in [k for k in MAP_RU if any(r["map"] == k for r in rows)]:
        rs = [r for r in rows if r["map"] == m]
        series = defaultdict(list)
        for r in rs:
            series[f'{r["lang"]}/{r["algo"]}'].append((int(r["size"]), float(r["ns_per_query"]) / 1000))
        big = max(int(r["size"]) for r in rs)
        last = sorted((r for r in rs if int(r["size"]) == big), key=lambda r: float(r["ns_per_query"]))
        astar = next((float(r["ns_per_query"]) for r in last if r["lang"] == "rust" and r["algo"] == "astar"), None)
        hl = {f'{last[0]["lang"]}/{last[0]["algo"]}', "rust/astar"}
        parts.append(f"<h3>{html.escape(MAP_RU[m])} <small>({m})</small></h3>")
        parts.append(svg_chart(series, f"graphs: {m}", "мкс/запрос", hl).replace("n (log₂)", "сторона карты (log₂)"))
        trs = []
        for r in last:
            ns = float(r["ns_per_query"])
            rel = f"×{ns / astar:.2f}" if astar else ""
            ratio = float(r["cost_ratio_max"])
            rcls = "ok" if ratio <= 1.0001 else "warn"
            trs.append(f'<tr><td><code>{html.escape(r["lang"])}/{html.escape(r["algo"])}</code></td><td>{ns / 1000:.1f}</td>'
                       f'<td>{rel}</td><td>{float(r["expanded_avg"]):.0f}</td><td>{r["peak_open_max"]}</td>'
                       f'<td class="{rcls}">{ratio:.3f}</td><td>{html.escape(r["mem"])}</td></tr>')
        parts.append(f"<p>Карта {big}×{big}, 16 запросов:</p><table><tr><th>алгоритм</th><th>мкс/запрос</th>"
                     f"<th>относительно A*</th><th>раскрыто узлов</th><th>пик очереди</th><th>цена / оптимум</th>"
                     f"<th>память</th></tr>{''.join(trs)}</table>")
        summary[m] = [{k: r[k] for k in ("lang", "algo", "size", "ns_per_query", "expanded_avg", "cost_ratio_max")} for r in rs]
    return "\n".join(parts), summary


def section_replan(rows):
    trs = []
    for r in rows:
        trs.append(f'<tr><td>{html.escape(MAP_RU.get(r["map"], r["map"]))}</td><td>{r["size"]}</td>'
                   f'<td><code>{html.escape(r["algo"])}</code></td><td>{float(r["ns_per_op"]) / 1000:.1f}</td>'
                   f'<td>{float(r["expanded_avg"]):.0f}</td></tr>')
    return ("<table><tr><th>карта</th><th>размер</th><th>метод</th><th>мкс</th><th>раскрыто узлов</th></tr>"
            + "".join(trs) + "</table>")


def section_matrix(rows, strassen_rows, tune_rows):
    parts, summary = [], {}
    mm = [r for r in rows if r["task"] == "matmul"]
    series = defaultdict(list)
    for r in mm:
        series[f'{r["lang"]}/{r["algo"]}'].append((int(r["n"]), float(r["gflops"])))
    parts.append(svg_chart(series, "matmul: ГФЛОП/с (выше — лучше)", "ГФЛОП/с",
                           {"rust/packed_6x16", "rust/packed_12x32_avx512", "rust/packed_threads", "rust/strassen", "rust/winograd", "rust/matrixmultiply"}))
    sizes = sorted({int(r["n"]) for r in mm})
    for n in [x for x in sizes if x in (64, 512, 1024, 2048, 4096)]:
        rs = sorted((r for r in mm if int(r["n"]) == n), key=lambda r: -float(r["gflops"]))
        base = next((float(r["gflops"]) for r in rs if r["lang"] == "rust" and r["algo"] == "packed_6x16"), None)
        trs = []
        for r in rs:
            g = float(r["gflops"])
            err = float(r["rel_err"])
            ecls = "ok" if err < 1e-6 else ("warn" if err < 1e-5 else "bad")
            trs.append(f'<tr><td><code>{html.escape(r["lang"])}/{html.escape(r["algo"])}</code></td><td>{g:.1f}</td>'
                       f'<td>{float(r["ns"]) / 1e6:.2f}</td><td>{"×%.2f" % (g / base) if base else ""}</td>'
                       f'<td class="{ecls}">{err:.1e}</td><td>{html.escape(r["mem"])}</td></tr>')
        parts.append(f"<h3>n = {n}</h3><table><tr><th>алгоритм</th><th>ГФЛОП/с</th><th>мс</th>"
                     f"<th>относительно packed_6x16</th><th>отн. ошибка</th><th>доп. память</th></tr>{''.join(trs)}</table>")
        summary[str(n)] = [{"key": f'{r["lang"]}/{r["algo"]}', "gflops": float(r["gflops"]), "rel_err": float(r["rel_err"])} for r in rs]
    ver = [r for r in rows if r["task"] == "verify"]
    if ver:
        trs = []
        for n in sorted({int(r["n"]) for r in ver}):
            prod = next((float(r["ns"]) for r in mm if int(r["n"]) == n and r["algo"] == "packed_6x16"), None)
            for r in (x for x in ver if int(x["n"]) == n):
                ns = float(r["ns"])
                trs.append(f'<tr><td>{n}</td><td><code>{html.escape(r["algo"])}</code></td><td>{ns / 1000:.1f}</td>'
                           f'<td>{"в %.0f раз" % (prod / ns) if prod else ""}</td><td>{float(r["rel_err"]):.1e}</td></tr>')
        parts.append("<h3>Проверка Фрейвалдса: C = A·B за O(n²)</h3><p>Случайный вектор r из ±1: сравниваем A(Br) и Cr. "
                     "Одна неверная ячейка видна уже за один раунд.</p><table><tr><th>n</th><th>раунды</th><th>мкс</th>"
                     f"<th>быстрее, чем само умножение</th><th>невязка</th></tr>{''.join(trs)}</table>")
    if strassen_rows:
        trs = "".join(f'<tr><td>{r["n"]}</td><td><code>{html.escape(r["algo"])}</code></td><td>{float(r["gflops"]):.1f}</td>'
                      f'<td>{float(r["ns"]) / 1e6:.1f}</td><td>{float(r["rel_err"]):.1e}</td></tr>' for r in strassen_rows)
        parts.append("<h3>Штрассен: порог перехода на обычное умножение</h3><p>ГФЛОП/с считаются по 2n³, "
                     "как у обычного умножения, поэтому выигрыш Штрассена виден как рост ГФЛОП/с.</p>"
                     f"<table><tr><th>n</th><th>порог / уровни</th><th>«ГФЛОП/с»</th><th>мс</th><th>отн. ошибка</th></tr>{trs}</table>")
    if tune_rows:
        best = sorted(tune_rows, key=lambda r: -float(r["gflops"]))
        top = best[:6] + [r for r in best if r["algo"] == "kc256_mc96_nc4096"][:1]
        trs = "".join(f'<tr><td><code>{html.escape(r["algo"])}</code></td><td>{float(r["gflops"]):.1f}</td>'
                      f'<td>{html.escape(r["mem"])}</td></tr>' for r in top)
        parts.append(f"<h3>Подбор размеров блоков (KC, MC, NC), n = {best[0]['n']}</h3><p>Сетка 5×5×2; "
                     f"худший вариант: {float(best[-1]['gflops']):.1f} ГФЛОП/с.</p>"
                     f"<table><tr><th>блоки</th><th>ГФЛОП/с</th><th>блок A</th></tr>{trs}</table>")
        summary["tune_best"] = best[0]["algo"]
    return "\n".join(parts), summary


ALGO_RU = {"lu": "LU (Гаусс с выбором)", "cholesky": "Холецкий", "cg": "сопряжённые градиенты (CG)",
           "pcg_jacobi": "CG + диагональный предобуславливатель", "gauss_seidel": "Гаусс–Зейдель",
           "jacobi": "Якоби", "kaczmarz": "рандомизированный Качмаж", "sor_opt": "SOR (оптимальный ω)",
           "multigrid": "многосеточный (V-цикл)", "newton_schulz": "Ньютон–Шульц", "gauss_jordan": "Гаусс–Жордан",
           "cubic": "Ньютон–Шульц, кубический (точно)", "muon_quintic5": "Muon: 5 шагов пятой степени"}


def section_linalg(rows):
    parts, summary = [], {}
    fnum = lambda r, k: float(r[k])
    dense = [r for r in rows if r["task"] == "dense"]
    if dense:
        parts.append("<h3>Плотная SPD-система Ax = b, ε = 1e-8</h3><p>κ — число обусловленности. "
                     "«итераций» для Якоби/Гаусса–Зейделя/Качмажа — полные проходы по n строкам; 0 = не сошёлся.</p>")
        for case in sorted({r["case"] for r in dense}, key=lambda c: (len(c), c)):
            sizes = sorted({int(r["n"]) for r in dense if r["case"] == case})
            algos = list(dict.fromkeys(r["algo"] for r in dense if r["case"] == case))
            head = "".join(f"<th>n={n}: мс</th><th>итер.</th>" for n in sizes)
            trs = []
            for a in algos:
                cells = []
                for n in sizes:
                    r = next((x for x in dense if x["case"] == case and x["algo"] == a and int(x["n"]) == n), None)
                    if r is None:
                        cells.append("<td></td><td></td>")
                        continue
                    ok = int(r["iters"]) > 0
                    cls = "" if ok else ' class="bad"'
                    it = r["iters"] if ok else f"нет ({fnum(r, 'error'):.0e})"
                    cells.append(f"<td{cls}>{fnum(r, 'ns') / 1e6:.2f}</td><td{cls}>{it}</td>")
                trs.append(f"<tr><td>{html.escape(ALGO_RU.get(a, a))}</td>{''.join(cells)}</tr>")
            parts.append(f"<p><b>{html.escape(case.replace('kappa', 'κ ≈ '))}</b></p><table><tr><th>метод</th>{head}</tr>{''.join(trs)}</table>")
        summary["dense"] = [{k: r[k] for k in ("algo", "case", "n", "ns", "iters", "error")} for r in dense]
    po = [r for r in rows if r["task"] == "poisson"]
    if po:
        sides = sorted({int(r["case"][4:]) for r in po})
        algos = list(dict.fromkeys(r["algo"] for r in po))
        series = defaultdict(list)
        for r in po:
            if int(r["iters"]) > 0:
                series[ALGO_RU.get(r["algo"], r["algo"])].append((int(r["n"]), fnum(r, "ns") / 1e6))
        parts.append("<h3>Уравнение Пуассона −Δu = f на сетке N×N (n = N² неизвестных), ε = 1e-8</h3>")
        parts.append(svg_chart(series, "Пуассон: время до ε", "мс", {ALGO_RU["multigrid"], ALGO_RU["cg"]}).replace("n (log₂)", "неизвестных n (log₂)"))
        head = "".join(f"<th>{s}²</th>" for s in sides)
        trs = []
        for a in algos:
            cells = []
            for s_ in sides:
                r = next((x for x in po if x["algo"] == a and x["case"] == f"grid{s_}"), None)
                cells.append("<td></td>" if r is None else
                             f"<td>{r['iters'] if int(r['iters']) > 0 else 'нет'} / {fnum(r, 'ns') / 1e6:.1f} мс</td>")
            trs.append(f"<tr><td>{html.escape(ALGO_RU.get(a, a))}</td>{''.join(cells)}</tr>")
        parts.append(f"<p>Итераций / время:</p><table><tr><th>метод</th>{head}</tr>{''.join(trs)}</table>")
        summary["poisson"] = [{k: r[k] for k in ("algo", "case", "ns", "iters")} for r in po]
    inv = [r for r in rows if r["task"] in ("inverse", "orthogonalize")]
    if inv:
        trs = "".join(f'<tr><td>{html.escape(ALGO_RU.get(r["algo"], r["algo"]))}</td><td>{html.escape(r["case"].replace("kappa", "κ≈"))}</td>'
                      f'<td>{r["n"]}</td><td>{fnum(r, "ns") / 1e6:.2f}</td><td>{r["iters"]}</td><td>{fnum(r, "error"):.1e}</td></tr>' for r in inv)
        parts.append("<h3>Обратная матрица и ортогонализация через Ньютона–Шульца</h3><p>Ошибка: ‖I − AX‖_F для обратной, "
                     "‖XᵀX − I‖_F/√n для ортогонализации.</p><table><tr><th>метод</th><th>случай</th><th>n</th><th>мс</th>"
                     f"<th>шагов</th><th>ошибка</th></tr>{trs}</table>")
    rs = [r for r in rows if r["task"] == "rsvd"]
    if rs:
        trs = "".join(f'<tr><td>{html.escape(r["case"])}</td><td>{r["algo"].split("_")[0][1:]}</td><td>{r["iters"]}</td>'
                      f'<td>{fnum(r, "ns") / 1e6:.1f}</td><td>{fnum(r, "error"):.3f}</td><td>{html.escape(r["mem"])}</td></tr>' for r in rs)
        parts.append("<h3>Рандомизированное низкоранговое приближение</h3><p>Ошибка относительно лучшей возможной "
                     "(теорема Эккарта–Янга): 1.000 = оптимум. Память — доля от исходной матрицы.</p>"
                     "<table><tr><th>спектр</th><th>ранг l</th><th>степенные итерации q</th><th>мс</th><th>ошибка / оптимум</th>"
                     f"<th>память</th></tr>{trs}</table>")
        summary["rsvd"] = [{k: r[k] for k in ("algo", "case", "ns", "error", "mem")} for r in rs]
    sk = [r for r in rows if r["task"] in ("count_distinct", "membership")]
    if sk:
        trs = "".join(f'<tr><td>{html.escape(r["algo"])}</td><td>{html.escape(r["case"].replace("theory_", "теория "))}</td><td>{int(r["n"]):,}</td>'
                      f'<td>{fnum(r, "ns"):.1f}</td><td>{fnum(r, "error") * 100:.2f}%</td><td>{html.escape(r["mem"])}</td></tr>'.replace(",", " ")
                      for r in sk)
        parts.append("<h3>Вероятностные структуры: HyperLogLog и фильтр Блума</h3><p>Ошибка: для подсчёта — "
                     "относительная ошибка числа различных; для Блума — доля ложных срабатываний.</p>"
                     "<table><tr><th>структура</th><th>случай</th><th>элементов</th><th>нс/вставку</th><th>ошибка</th>"
                     f"<th>память</th></tr>{trs}</table>")
        summary["sketch"] = [{k: r[k] for k in ("task", "algo", "n", "ns", "error", "mem")} for r in sk]
    return "\n".join(parts), summary


NUM_TASK_RU = {
    "approx": "Аппроксимация exp и tanh (1 элемент, нс; ошибка: exp — макс. относительная, tanh — макс. абсолютная)",
    "runge": "Интерполяция функции Рунге 1/(1+25x²): макс. ошибка на [−1, 1]",
    "table": "Таблица tanh на [−10, 10]: линейная против кубической Эрмита (память против ошибки)",
    "derivative": "Производная sin в точке 1: центральная разность и экстраполяция Ричардсона",
    "integral_1d": "Одномерный интеграл до ошибки 1e-10: сколько вызовов функции",
    "series": "Медленный ряд Лейбница для π: ускорение сходимости",
    "min_1d": "Минимум функции одной переменной: вызовов до точности 1e-8",
    "min_nd": "Минимум в n-мерном пространстве (бюджет вызовов; «вызовов до цели» = 0 — цель 1e-6 не достигнута)",
    "integral_nd": "Интеграл Π(π/2)·sin(πxᵢ) по d-мерному кубу (точное значение 1): RMS-ошибка",
    "contrast": "Концентрация расстояний: (макс − мин)/мин расстояния до 1000 случайных точек",
    "jl": "Случайная проекция (Джонсон–Линденштраус): худшее искажение расстояния",
    "nearest": "Ближайший сосед: k-d дерево против перебора (нс на запрос; «ошибка» = доля просмотренных точек)",
}


def section_numeric(rows):
    parts = []
    for task in [t for t in NUM_TASK_RU if any(r["task"] == t for r in rows)]:
        rs = [r for r in rows if r["task"] == task]
        trs = []
        for r in rs:
            ns = float(r["ns"])
            err = float(r["error"]) if r["error"] not in ("NaN", "nan") else float("nan")
            trs.append(f'<tr><td><code>{html.escape(r["algo"])}</code></td><td>{html.escape(r["case"])}</td><td>{r["n"]}</td>'
                       f'<td>{"" if ns == 0 else (f"{ns:.3g}")}</td><td>{r["evals"]}</td>'
                       f'<td>{"—" if err != err else f"{err:.2e}"}</td><td>{html.escape(r["mem"])}</td></tr>')
        parts.append(f"<h3>{html.escape(NUM_TASK_RU[task])}</h3><table><tr><th>метод</th><th>случай</th><th>n / d / k</th>"
                     f"<th>нс</th><th>вызовов</th><th>ошибка</th><th>память</th></tr>{''.join(trs)}</table>")
    return "\n".join(parts)


CX_TASK_RU = {
    "range_sum": "Сумма на отрезке (100 000 запросов)", "range_min": "Минимум на отрезке",
    "two_sum": "Число пар с суммой = цель", "window_max_k1000": "Максимум в скользящем окне k = 1000",
    "next_greater": "Следующий больший элемент", "max_subarray": "Максимальная сумма подмассива",
    "inversions": "Число инверсий", "convolution": "Свёртка двух последовательностей длины n",
    "lis": "Наибольшая возрастающая подпоследовательность", "update_and_prefix": "Изменение элемента + сумма префикса",
    "kth_ancestor": "k-й предок в дереве", "connectivity": "Связность: добавить ребро + проверить пару",
    "fibonacci_mod_p": "Число Фибоначчи F(n) mod p", "power_mod_p": "3ⁿ mod p",
}


def fmt_ns(ns):
    for unit, k in (("с", 1e9), ("мс", 1e6), ("мкс", 1e3)):
        if ns >= k:
            return f"{ns / k:.3g} {unit}"
    return f"{ns:.3g} нс"


def section_complexity(rows):
    parts, summary = [], {}
    for task in [t for t in CX_TASK_RU if any(r["task"] == t for r in rows)]:
        rs = [r for r in rows if r["task"] == task and not r["algo"].endswith("_build")]
        builds = [r for r in rows if r["task"] == task and r["algo"].endswith("_build")]
        sizes = sorted({int(r["n"]) for r in rs})
        algos = list(dict.fromkeys(r["algo"] for r in rs))
        unit = rs[0]["unit"]
        trs = []
        for a in algos:
            big_o = next(r["big_o"] for r in rs if r["algo"] == a)
            cells = "".join(
                f'<td>{fmt_ns(float(r["ns"]))}</td>' if (r := next((x for x in rs if x["algo"] == a and int(x["n"]) == n), None)) else "<td>—</td>"
                for n in sizes)
            trs.append(f"<tr><td><code>{html.escape(a)}</code></td><td>{html.escape(big_o)}</td>{cells}</tr>")
        common = [n for n in sizes if all(any(x["algo"] == a and int(x["n"]) == n for x in rs) for a in algos)]
        note = ""
        if common and len(algos) >= 2:
            n = max(common)
            t = {a: float(next(x["ns"] for x in rs if x["algo"] == a and int(x["n"]) == n)) for a in algos}
            note = f"<p>При n = {n:,}: {html.escape(algos[0])} / лучший = ×{t[algos[0]] / min(t.values()):.0f}.</p>".replace(",", " ")
            summary[task] = {"n": n, "speedup": t[algos[0]] / min(t.values())}
        if builds:
            note += "<p>Предподсчёт: " + ", ".join(f'n={b["n"]}: {fmt_ns(float(b["ns"]))} ({html.escape(b["big_o"])})' for b in builds) + "</p>"
        head = "".join(f"<th>n = {n:,}</th>".replace(",", " ") for n in sizes)
        parts.append(f"<h3>{html.escape(CX_TASK_RU[task])} <small>({html.escape(unit)})</small></h3>"
                     f"<table><tr><th>метод</th><th>сложность</th>{head}</tr>{''.join(trs)}</table>{note}")
        # checksums must agree between methods
        for n in sizes:
            sums = {x["checksum"] for x in rs if int(x["n"]) == n}
            if len(sums) > 1:
                parts.append(f'<p class="bad">Разные ответы при n = {n}: {html.escape(str(sums))}</p>')
    return "\n".join(parts), summary


def section_autotune(rows):
    """Search trace of `lab autotune`: best point after k measurements, and the fair re-measurement."""
    parts, summary = [], {}
    for task in dict.fromkeys(r["task"] for r in rows):
        rs = [r for r in rows if r["task"] == task]
        trace = [r for r in rs if not r["phase"].startswith("verify")]
        unit = rs[0]["unit"]
        best, trs = float("inf"), []
        for r in trace:
            c = float(r["cost"])
            mark = ""
            if c < best:
                best, mark = c, ' class="ok"'
            trs.append(f'<tr{mark}><td>{r["eval"]}</td><td>{html.escape(r["phase"])}</td><td><code>{html.escape(r["params"])}</code></td><td>{c:.4g}</td></tr>')
        ver = {r["phase"]: r for r in rs if r["phase"].startswith("verify")}
        note = ""
        if "verify_default" in ver and "verify_best" in ver:
            d, b = float(ver["verify_default"]["cost"]), float(ver["verify_best"]["cost"])
            gain = (d / b) if unit == "ns" else math.exp(d - b)
            per = "" if unit == "ns" else " (среднее геометрическое по всем случаям)"
            note = (f'<p>Повторный замер (медиана из 5, вперемешку): по умолчанию <code>{html.escape(ver["verify_default"]["params"])}</code> = {d:.4g}, '
                    f'найдено <code>{html.escape(ver["verify_best"]["params"])}</code> = {b:.4g}; выигрыш ×{gain:.3f}{per}.</p>')
            summary[task] = {"default": d, "best": b, "gain": gain, "best_params": ver["verify_best"]["params"], "measurements": len(trace)}
        parts.append(f"<h3>{html.escape(task)} <small>({html.escape(unit)}, {len(trace)} замеров)</small></h3>{note}"
                     f"<table><tr><th>#</th><th>фаза</th><th>параметры</th><th>стоимость</th></tr>{''.join(trs)}</table>")
    return "\n".join(parts), summary


RC_TASK_RU = {
    "bool_form": "Булева функция: размер разных форм одного правила доступа (8 входов)",
    "bool_eval": "Булева функция: нс на одно вычисление",
    "bool_minimize": "Минимизация Куайна–Мак-Класки: время (нс) и литералы «после / СДНФ»",
    "zhegalkin": "Полином Жегалкина: преобразование Мёбиуса против перебора подмножеств (нс)",
    "fibonacci": "Фибоначчи mod p (нс)",
    "pow_mod": "x^e mod m, 64-битный показатель (нс на одно возведение)",
    "recurrence": "Линейная рекуррента порядка k, n = 10^18 (нс)",
    "recurrence_ntt": "Рекуррента большого порядка k: Китамаса O(k² log n) против Bostan–Mori + NTT (mod 998244353) и NTT по 3 простым + КТО (mod 10^9+7), нс",
    "bdd": "BDD: число узлов для функций с 16–128 входами (порядок переменных: чередование a/b или сначала все a)",
    "bdd_eval": "BDD: нс на одно вычисление против таблицы истинности",
    "aaa": "Восстановление функции по 2000 отсчётам: рациональная AAA против полинома Чебышёва (n — число узлов, нс — одно вычисление)",
    "bandlimited": "Сигнал с частотами до 20 по N отсчётам: тригонометрическая интерполяция против сплайна",
    "compressed_sensing": "Compressed sensing (OMP), N = 256, k ненулевых DCT-коэффициентов: доля неудач (error) при m отсчётах",
}


def section_reconstruct(rows):
    parts = []
    for task in dict.fromkeys(r["task"] for r in rows):
        rs = [r for r in rows if r["task"] == task]
        trs = "".join(f'<tr><td><code>{html.escape(r["algo"])}</code></td><td>{html.escape(r["case"])}</td><td>{html.escape(r["n"])}</td>'
                      f'<td>{html.escape(r["ns"])}</td><td>{html.escape(r["size"])}</td><td>{html.escape(r["error"])}</td></tr>' for r in rs)
        parts.append(f"<h3>{html.escape(RC_TASK_RU.get(task, task))}</h3><table><tr><th>метод</th><th>случай</th><th>n</th><th>нс</th>"
                     f"<th>размер / сложность</th><th>ошибка / значение</th></tr>{trs}</table>")
    return "\n".join(parts)


def main():
    run = Path(sys.argv[1] if len(sys.argv) > 1 else ".")
    info = (run / "info.txt").read_text() if (run / "info.txt").exists() else ""
    mem = {}
    for name in ("algos.csv", "algos_go.csv"):
        p = run / name
        if p.exists():
            with p.open() as f:
                for r in csv.DictReader(f):
                    mem[f'{r["lang"]}/{r["algo"]}'] = html.escape(r["extra_memory"]) + (" · устойчивая" if r["stable"] == "true" else "")
    sort_rows = read_rows(run, ["sort.csv", "sort_go.csv"])
    search_rows = read_rows(run, ["search.csv", "search_go.csv"])
    tiny_rows = read_rows(run, ["tiny.csv"])
    body, summary = [], {"run": run.name, "info": info}
    if sort_rows:
        h, s = section_task(sort_rows, "sort", "ns/element", mem)
        body.append("<h2>1. Сортировка</h2><p>Каждая точка: медиана времени на одних и тех же данных, наносекунды на элемент. "
                    "Жирные линии: лидеры на каком-либо диапазоне и <code>lab_hybrid</code>.</p>" + h)
        summary["sort"] = s
    if tiny_rows:
        trs = []
        for w in sorted({r["n"] for r in tiny_rows}):
            rs = sorted((r for r in tiny_rows if r["n"] == w), key=lambda r: r["ns_per_op"])
            base = rs[0]["ns_per_op"]
            for r in rs:
                trs.append(f'<tr><td>{w}</td><td><code>{html.escape(r["key"])}</code></td>'
                           f'<td>{r["ns_per_op"]:.2f}</td><td>×{r["ns_per_op"] / base:.1f}</td></tr>')
        body.append("<h2>2. Маленькие массивы (3, 4, 5, 8 элементов)</h2><p>Сортировка множества маленьких массивов: "
                    "последний шаг quicksort, слияние top-k. ns на один массив.</p>"
                    f"<table><tr><th>размер</th><th>алгоритм</th><th>ns/массив</th><th>относительно лидера</th></tr>{''.join(trs)}</table>")
        summary["tiny"] = [{k: r[k] for k in ("key", "n", "ns_per_op")} for r in tiny_rows]
    if search_rows:
        h, s = section_task(search_rows, "search", "ns/запрос", {})
        body.append("<h2>3. Поиск в отсортированном массиве (lower bound)</h2><p>8192 запроса: половина — существующие "
                    "значения, половина — случайные. ns на один запрос.</p>" + h)
        summary["search"] = s
    graph_rows = read_ext(run, ["graphs.csv", "graphs_go.csv"])
    if graph_rows:
        h, sm = section_graphs(graph_rows)
        body.append("<h2>4. Графы: поиск пути</h2><p>Сетка с 8 направлениями, срезать углы запрещено. Прямой шаг "
                    "10·цена, диагональ 14·цена. Цена/оптимум: 1.000 = найден кратчайший путь.</p>" + h)
        summary["graphs"] = sm
    replan_rows = read_ext(run, ["replan.csv"])
    if replan_rows:
        body.append("<h2>5. Перепланирование: D* Lite и A*</h2><p>После нахождения пути в его середину ставится препятствие 3×3 "
                    "и путь пересчитывается (3 раза). D* Lite чинит прошлый поиск, A* начинает с нуля.</p>"
                    + section_replan(replan_rows))
    matrix_rows = read_ext(run, ["matrix.csv", "matrix_go.csv"])
    if matrix_rows:
        h, sm = section_matrix(matrix_rows, read_ext(run, ["strassen.csv"]), read_ext(run, ["gemm_tune.csv"]))
        body.append("<h2>6. Умножение матриц</h2><p>C = A·B, float32, n×n, элементы равномерно в [−1, 1). "
                    "ГФЛОП/с = 2n³ / время. Ошибка — относительная норма Фробениуса против точного расчёта в f64.</p>" + h)
        summary["matrix"] = sm
    linalg_rows = read_ext(run, ["linalg.csv"])
    if linalg_rows:
        h, sm = section_linalg(linalg_rows)
        body.append("<h2>7. Ax = b и приближённые методы</h2><p>Точные (прямые) методы против итерационных, "
                    "которые останавливаются на погрешности ε; вероятностные методы с известной ошибкой.</p>" + h)
        summary["linalg"] = sm
    numeric_rows = read_ext(run, ["numeric.csv"])
    if numeric_rows:
        body.append("<h2>8. Численные методы: точность против скорости и памяти</h2>" + section_numeric(numeric_rows))
    cx_rows = read_ext(run, ["complexity.csv"])
    if cx_rows:
        h, sm = section_complexity(cx_rows)
        body.append("<h2>9. От O(n²) к O(n log n), O(n), O(log n), O(1)</h2><p>Одна и та же задача, один и тот же ответ "
                    "(контрольная сумма совпадает), разная сложность. Наивные O(n²) не запускаются при n > 30 000.</p>" + h)
        summary["complexity"] = sm
    at_rows = read_ext(run, ["autotune.csv"])
    if at_rows:
        h, sm = section_autotune(at_rows)
        body.append("<h2>10. Автотюнер: Халтон + Нелдер–Мид</h2><p>Зелёным отмечены замеры, улучшившие лучший результат. "
                    "Выигрыш считается по повторному замеру, а не по минимуму поиска (минимум шумных значений смещён вниз).</p>" + h)
        summary["autotune"] = sm
    rc_rows = read_ext(run, ["reconstruct.csv"])
    if rc_rows:
        body.append("<h2>11. Восстановление функций; степени и Фибоначчи</h2>" + section_reconstruct(rc_rows))
    css = """body{font:15px/1.5 system-ui,sans-serif;max-width:1100px;margin:24px auto;padding:0 16px;color:#111}
h2{margin-top:40px;border-bottom:2px solid #e5e7eb}h3{margin-bottom:4px}small{color:#6b7280;font-weight:400}
table{border-collapse:collapse;margin:8px 0 24px;font-size:13px}td,th{border:1px solid #e5e7eb;padding:3px 8px;text-align:left}
th{background:#f9fafb}.ok{background:#dcfce7}.warn{background:#fef9c3}.bad{background:#fee2e2}
.chart{width:100%;height:auto;background:#fff}.grid{stroke:#eef0f3}.ax{font-size:11px;fill:#6b7280}.ct{font-size:13px;font-weight:600}
.lg{font-size:11px;fill:#111}pre{background:#f3f4f6;padding:8px;font-size:12px}code{font-size:12px}"""
    page = (f'<!DOCTYPE html><html lang="ru"><head><meta charset="utf-8"><title>algo-skill: {html.escape(run.name)}</title>'
            f'<style>{css}</style></head><body><h1>algo-skill — результаты</h1>'
            f'<p>Прогон: <code>{html.escape(run.name)}</code></p><pre>{html.escape(info)}</pre>' + "\n".join(body) + "</body></html>")
    (run / "report.html").write_text(page)
    (run / "summary.json").write_text(json.dumps(summary, indent=1, ensure_ascii=False))
    print(run / "report.html")


if __name__ == "__main__":
    main()
