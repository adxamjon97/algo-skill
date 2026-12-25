#!/usr/bin/env python3
"""Draw S(x) = min_i f_i(x) from `lab piecewise` CSV: every candidate as a thin line, the chosen envelope as a
thick line, the intervals of the rule as shaded bands with their boundaries. One SVG (and PNG if cairosvg is
installed) per task. Log-log axes: costs of algorithms are close to power laws, so crossings are visible.

usage: tools/piecewise_plot.py piecewise.csv OUT_DIR
       tools/piecewise_plot.py --model OUT_DIR   (the textbook picture: three model cost curves)
"""

import csv
import math
import re
import sys
from html import escape
from pathlib import Path

# Okabe–Ito: distinguishable with colour-blindness, readable on white
COLORS = ["#0072B2", "#E69F00", "#009E73", "#CC79A7", "#D55E00"]
TITLES = {
    "model": "Модель: f(x) = x², g(x) = 8x·log₂x + 40, h(x) = 30x + 2000",
    "sort": "Сортировка случайных u32: время на массив от n",
    "fib": "F(n) mod p: время от n",
    "search": "Поиск в отсортированном массиве u32, n не степень двойки",
    "search_pow2": "Поиск в отсортированном массиве u32, n = 2^k",
    "bigmul": "Умножение двух n-лимбовых чисел (лимб = 64 бита)",
    "modpow": "bᵉ mod n, все числа одного размера",
    "rsa": "Расшифровка RSA: обычная и через КТО",
    "sieve": "Количество простых ≤ N",
    "isprime": "Проверка простоты одного числа (на простых — худший случай)",
    "gcd": "НОД случайных пар",
    "fibbig": "F(n) точно, длинное число",
    "modlazy": "Σ aᵢbᵢ mod p: % на каждом шаге или один раз на 16",
    "powsum": "Σ k⁵ mod p: цикл или формула Фолхабера",
    "ksum": "Σ k·2ᵏ mod p: цикл или формула Госпера",
    "recguess": "Рекуррента по 2L членам: Гаусс или Берлекэмп–Мэсси",
    "strworst": "Поиск подстроки, худший случай (a…a, образец a…ab длины n/2)",
    "strrand": "Поиск подстроки, случайный текст из 4 букв, образец 64 байта",
    "rangesum": "Сумма на отрезке + обновление: цена одной операции",
    "mst": "Минимальное остовное дерево полного графа: Крускал или Прим",
    "sat": "Случайный 3-SAT, m = 4.26·n: перебор 2ⁿ или DPLL",
    "knapsack": "Рюкзак 0/1: перебор, ДП O(n·W), ветви и границы",
    "multipat": "k образцов по 8 байт в 1 МБ: k проходов или Ахо–Корасик",
    "saquery": "q запросов «сколько раз встречается» в 1 МБ: КМП на каждый или суффиксный массив",
    "apsp": "Кратчайшие пути между всеми парами: V × Беллман–Форд или Флойд",
    "matching": "Паросочетание в двудольном графе, 8 рёбер на вершину",
    "hull": "Выпуклая оболочка, точки в квадрате (мало вершин оболочки)",
    "hullcircle": "Выпуклая оболочка, точки на окружности (все — вершины)",
    "lichao": "n прямых и n запросов минимума: перебор прямых или дерево Ли Чао",
    "cdcl": "Случайный 3-SAT, m = 4.26·n: DPLL или CDCL",
    "rndprobe": "Бинарный поиск: середина или случайная проба",
    "stree": "Поиск в отсортированном массиве u32: время на запрос",
    "sortedq": "q отсортированных запросов к массиву из 1 млн",
    "pivot": "Быстрая сортировка отсортированного массива: выбор опорного",
    "pivotkill": "Быстрая сортировка: вход, подобранный против среднего опорного",
    "parsort": "Сортировка случайных u32: один поток и все потоки",
    "treesorted": "Вставка n ключей по возрастанию",
    "treefind": "Поиск случайного ключа в упорядоченном множестве",
    "hash": "Поиск по ключу u32: время на запрос, половина промахов",
    "hashattack": "Вставка n ключей, подобранных против простого хеша",
    "parcount": "GROUP BY: 4 млн строк, все потоки",
    "field": "Взять поле sum из каждой строки",
    "record": "Найти запись по ИНН в тексте 200 тыс. строк, q запросов",
    "recur_n": "Линейная рекуррента порядка k = 16: время от n",
    "recur_k": "Рекуррента при n = 10¹⁸: время от порядка k",
}
XLABEL = {"model": "x", "search": "n (элементов)", "search_pow2": "n (элементов)", "bigmul": "лимбов по 64 бита", "modpow": "бит", "rsa": "бит в n", "sieve": "N", "isprime": "бит в n", "gcd": "бит", "fibbig": "n", "sort": "n (элементов)", "fib": "n", "recur_n": "n", "recur_k": "k (порядок)", "modlazy": "членов", "powsum": "n", "ksum": "n", "recguess": "L (порядок)", "strworst": "n (байт текста)", "strrand": "n (байт текста)", "rangesum": "n (элементов)", "mst": "V (вершин)", "sat": "n (переменных)", "knapsack": "n (предметов)", "multipat": "k (образцов)", "saquery": "q (запросов)", "apsp": "V (вершин)", "matching": "n (вершин в доле)", "hull": "n (точек)", "hullcircle": "n (точек)", "lichao": "n (прямых и запросов)", "cdcl": "n (переменных)", "rndprobe": "n (элементов)", "stree": "n (элементов)", "sortedq": "q (запросов)", "pivot": "n (элементов)", "pivotkill": "n (элементов)", "parsort": "n (элементов)", "treesorted": "n (ключей)", "treefind": "n (ключей)", "hash": "n (ключей)", "hashattack": "n (ключей)", "parcount": "различных ключей", "field": "n (строк)", "record": "q (запросов)"}

W, H = 960, 560
L, R, T, B = 90, 230, 60, 70


def load(path):
    data = {}
    for line in open(path, encoding="utf-8"):
        m = re.match(r"# (\w+) rule: (.*)", line)
        if m:
            data.setdefault(m.group(1), {"cand": {}, "S": []})["bounds"] = [int(b) for b in re.findall(r"x < (\d+)", m.group(2))]
    for row in csv.reader(open(path, encoding="utf-8")):
        if not row or row[0].startswith("#") or row[0] == "task":
            continue
        task, algo, x, ns, pick = row
        data.setdefault(task, {"cand": {}, "S": []})
        if algo == "S":
            data[task]["S"].append((int(x), float(ns), pick))
        else:
            data[task]["cand"].setdefault(algo, []).append((int(x), float(ns)))
    return data


def model():
    """f = x², g = 8x·log2 x + 40, h = 30x + 2000 (the same model as autotune::piecewise tests), exact S."""
    fs = {"f(x)": lambda x: x * x, "g(x)": lambda x: 8 * x * max(math.log2(x), 1) + 40, "h(x)": lambda x: 30 * x + 2000}
    xs = sorted({round(2 ** (i / 8)) for i in range(8, 8 * 16 + 1)})
    d = {"cand": {n: [(x, f(x)) for x in xs] for n, f in fs.items()}, "S": []}
    for x in xs:
        n = min(fs, key=lambda k: fs[k](x))
        d["S"].append((x, fs[n](x), n))
    # exact crossings by scanning integers
    d["bounds"] = []
    for x in range(2, 1 << 16):
        if min(fs, key=lambda k: fs[k](x)) != min(fs, key=lambda k: fs[k](x - 1)):
            d["bounds"].append(x)
    return {"model": d}


def fmt_ns(v):
    for unit, k in (("с", 1e9), ("мс", 1e6), ("мкс", 1e3)):
        if v >= k:
            return f"{v / k:g} {unit}"
    return f"{v:g} нс"


def fmt_x(v):
    if v >= 1 << 10 and (v & (v - 1)) == 0:
        return f"2^{v.bit_length() - 1}"
    return f"{v:g}"


def svg_task(task, d):
    xs = [x for pts in d["cand"].values() for x, _ in pts]
    ys = [y for pts in d["cand"].values() for _, y in pts]
    x0, x1 = math.log10(min(xs)), math.log10(max(xs))
    y0, y1 = math.floor(math.log10(min(ys))), math.ceil(math.log10(max(ys)))
    px = lambda x: L + (math.log10(x) - x0) / (x1 - x0) * (W - L - R)
    py = lambda y: H - B - (math.log10(y) - y0) / (y1 - y0) * (H - T - B)
    names = list(d["cand"])
    color = {n: COLORS[i % len(COLORS)] for i, n in enumerate(names)}
    o = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" font-family="DejaVu Sans, sans-serif" font-size="13">',
         f'<rect width="{W}" height="{H}" fill="#ffffff"/>']
    # intervals of the rule: bands between boundaries
    S = d["S"]
    runs = []
    for x, _, pick in S:
        if runs and runs[-1][2] == pick:
            runs[-1][1] = x
        else:
            runs.append([x, x, pick])
    rb = d.get("bounds") or [math.sqrt(runs[i - 1][1] * runs[i][0]) for i in range(1, len(runs))]
    bounds = []
    for i, (a, b, pick) in enumerate(runs):
        left = px(a) if i == 0 else px(rb[i - 1])
        right = px(b) if i == len(runs) - 1 else px(rb[i])
        o.append(f'<rect x="{left:.1f}" y="{T}" width="{right - left:.1f}" height="{H - T - B}" fill="{color[pick]}" fill-opacity="0.10"/>')
        o.append(f'<text x="{(left + right) / 2:.1f}" y="{T + 18}" text-anchor="middle" fill="{color[pick]}" font-weight="bold">{escape(pick)}</text>')
        if i > 0:
            bounds.append(left)
    # grid
    for e in range(y0, y1 + 1):
        y = py(10 ** e)
        o.append(f'<line x1="{L}" x2="{W - R}" y1="{y:.1f}" y2="{y:.1f}" stroke="#e5e5e5"/>')
        label = f"10^{e}" if task == "model" else fmt_ns(10 ** e)
        o.append(f'<text x="{L - 8}" y="{y + 4:.1f}" text-anchor="end" fill="#555">{label}</text>')
    e = math.floor(x0 / math.log10(2))
    while 2 ** e <= 10 ** x1 * 1.0001:
        if 2 ** e >= 10 ** x0 * 0.9999 and e % (2 if x1 - x0 > 3 else 1) == 0:
            x = px(2 ** e)
            o.append(f'<line x1="{x:.1f}" x2="{x:.1f}" y1="{T}" y2="{H - B}" stroke="#f0f0f0"/>')
            o.append(f'<text x="{x:.1f}" y="{H - B + 18}" text-anchor="middle" fill="#555">{fmt_x(2 ** e)}</text>')
        e += 1
    # boundaries
    for b in bounds:
        o.append(f'<line x1="{b:.1f}" x2="{b:.1f}" y1="{T}" y2="{H - B}" stroke="#333" stroke-dasharray="5,4"/>')
    # candidates
    for n in names:
        pts = " ".join(f"{px(x):.1f},{py(y):.1f}" for x, y in d["cand"][n])
        o.append(f'<polyline points="{pts}" fill="none" stroke="{color[n]}" stroke-width="1.8"/>')
    # envelope S(x)
    pts = " ".join(f"{px(x):.1f},{py(y):.1f}" for x, y, _ in S)
    o.append(f'<polyline points="{pts}" fill="none" stroke="#111" stroke-width="4" stroke-opacity="0.55"/>')
    # axes and labels
    o.append(f'<rect x="{L}" y="{T}" width="{W - L - R}" height="{H - T - B}" fill="none" stroke="#999"/>')
    o.append(f'<text x="{L}" y="{T - 22}" font-size="17" font-weight="bold" fill="#111">{escape(TITLES.get(task, task))}</text>')
    o.append(f'<text x="{(L + W - R) / 2}" y="{H - 22}" text-anchor="middle" fill="#333">{escape(XLABEL.get(task, "x"))}, логарифмическая шкала</text>')
    o.append(f'<text transform="translate(22,{(T + H - B) / 2}) rotate(-90)" text-anchor="middle" fill="#333">{"стоимость (операций)" if task == "model" else "время на вызов"}</text>')
    # legend
    ly = T + 10
    for n in names:
        o.append(f'<line x1="{W - R + 18}" x2="{W - R + 46}" y1="{ly}" y2="{ly}" stroke="{color[n]}" stroke-width="2.5"/>')
        o.append(f'<text x="{W - R + 54}" y="{ly + 4}" fill="#222">{escape(n)}</text>')
        ly += 24
    o.append(f'<line x1="{W - R + 18}" x2="{W - R + 46}" y1="{ly}" y2="{ly}" stroke="#111" stroke-width="4" stroke-opacity="0.55"/>')
    o.append(f'<text x="{W - R + 54}" y="{ly + 4}" fill="#222">S(x) = min</text>')
    ly += 34
    for i, (a, b, pick) in enumerate(runs):
        if not rb:
            lo = "всегда"
        elif i == 0:
            lo = f"x < {rb[0]}"
        elif i == len(runs) - 1:
            lo = f"x ≥ {rb[i - 1]}"
        else:
            lo = f"{rb[i - 1]} ≤ x < {rb[i]}"
        o.append(f'<text x="{W - R + 18}" y="{ly}" fill="{color[pick]}">{escape(pick)} {escape(lo)}</text>')
        ly += 20
    o.append("</svg>")
    return "\n".join(o)


def main():
    if len(sys.argv) != 3:
        print(__doc__)
        sys.exit(2)
    data = model() if sys.argv[1] == "--model" else load(sys.argv[1])
    out = Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    try:
        import cairosvg
    except ImportError:
        cairosvg = None
    for task, d in data.items():
        svg = svg_task(task, d)
        (out / f"piecewise-{task}.svg").write_text(svg, encoding="utf-8")
        if cairosvg:
            cairosvg.svg2png(bytestring=svg.encode(), write_to=str(out / f"piecewise-{task}.png"), output_width=W * 2)
        print(out / f"piecewise-{task}.svg")


if __name__ == "__main__":
    main()
