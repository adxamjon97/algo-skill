#!/usr/bin/env bash
# Runs every benchmark (stages 1–11) on this machine and builds the report.
#   scripts/bench.sh [--quick]        everything in one go
#   scripts/bench.sh --step RUN STEP  one short step into results/RUN (for shells with a time limit per call);
#                                     STEP: init | tiny | sort:<dist> | sortgo:<dist> | search:<dist> | searchgo:<dist>
#                                           | maps | graphs:<map> | graphsgo:<map> | replan
#                                           | matrix:<n> | matrixgo:<n> | strassen[:N] | gemmtune
#                                           | linalg:<dense|poisson|newton|rsvd|sketch>
#                                           | numeric:<approx|interp|extrap|optim|integrate|highdim> | complexity | autotune:<gemm|sort> | reconstruct:<bool|bdd|powers|aaa|sampling>
#                                           | piecewise:<sort|search|fib|recur_n|recur_k>
#                                           | numtheory:<bigmul|modpow|rsa|sieve|isprime|gcd|fibbig> | findsort:<part> | report
set -euo pipefail
cd "$(dirname "$0")/.."
LAB=${LAB:-$( [ -x dist/lab ] && echo dist/lab || echo target/release/lab )}
GOLAB=${GOLAB:-$( [ -x dist/sortlab ] && echo dist/sortlab || echo go/sortlab/sortlab )}
SORT_DISTS="random sorted reversed nearly_sorted few_unique perlin"
SEARCH_DISTS="random perlin few_unique"

step() { # RUN STEP
    local run=$1 s=$2 d=${2#*:}
    mkdir -p "$run/parts"
    case $s in
        init) "$LAB" info > "$run/info.txt"; "$LAB" algos > "$run/algos.csv"; "$GOLAB" algos > "$run/algos_go.csv" ;;
        tiny) "$LAB" tiny --out "$run/tiny.csv" 2>/dev/null ;;
        sort:*) "$LAB" sort --dist "$d" --out "$run/parts/sort-$d.csv" 2>/dev/null ;;
        sortgo:*) "$GOLAB" sort --dist "$d" > "$run/parts/sortgo-$d.csv" ;;
        search:*) "$LAB" search --dist "$d" --out "$run/parts/search-$d.csv" 2>/dev/null ;;
        searchgo:*) "$GOLAB" search --dist "$d" > "$run/parts/searchgo-$d.csv" ;;
        maps) "$LAB" dump-maps "$run/maps" ;;
        graphs:*) "$LAB" graphs --map "$d" --out "$run/parts/graphs-$d.csv" 2>/dev/null ;;
        graphsgo:*) "$GOLAB" graphs --dist "$d" "$run/maps" > "$run/parts/graphsgo-$d.csv" ;;
        replan) "$LAB" replan --out "$run/replan.csv" 2>/dev/null ;;
        matrix:*) "$LAB" matrix --n "$d" --out "$run/parts/matrix-$d.csv" 2>/dev/null ;;
        matrixgo:*) "$GOLAB" matrix --n "$d" > "$run/parts/matrixgo-$d.csv" ;;
        strassen) "$LAB" strassen --out "$run/strassen.csv" 2>/dev/null ;;
        strassen:*) "$LAB" strassen --n "$d" --out "$run/parts/strassen-$d.csv" 2>/dev/null ;;
        gemmtune) "$LAB" gemm-tune --out "$run/gemm_tune.csv" 2>/dev/null ;;
        linalg:*) "$LAB" linalg "$d" --out "$run/parts/linalg-$d.csv" 2>/dev/null ;;
        numeric:*) "$LAB" numeric "$d" --out "$run/parts/numeric-$d.csv" 2>/dev/null ;;
        complexity) "$LAB" complexity --out "$run/complexity.csv" 2>/dev/null ;;
        reconstruct:*) "$LAB" reconstruct "$d" --out "$run/parts/reconstruct-$d.csv" 2>/dev/null ;;
        numtheory:*) "$LAB" numtheory "$d" --out "$run/parts/numtheory-$d.csv" 2>/dev/null ;;
        findsort:*) "$LAB" findsort "$d" --out "$run/parts/findsort-$d.csv" 2>/dev/null ;;
        piecewise:*) "$LAB" piecewise "$d" --out "$run/parts/piecewise-$d.csv" 2>/dev/null ;;
        autotune:*) "$LAB" autotune "$d" --out "$run/parts/autotune-$d.csv" 2>/dev/null ;;
        report)
            for kind in sort sortgo search searchgo graphs graphsgo matrix matrixgo strassen linalg numeric autotune reconstruct piecewise numtheory findsort; do
                out=$run/${kind/go/_go}.csv
                first=1
                for f in "$run"/parts/"$kind"-*.csv; do
                    [ -e "$f" ] || continue
                    if [ $first = 1 ]; then cat "$f" > "$out"; first=0; else tail -n +2 "$f" >> "$out"; fi
                done
            done
            python3 tools/report.py "$run"
            for k in piecewise numtheory findsort; do
                if [ -e "$run/$k.csv" ]; then python3 tools/piecewise_plot.py "$run/$k.csv" "$run/plots" >/dev/null; fi
            done ;;
        *) echo "unknown step $s" >&2; exit 2 ;;
    esac
}

if [ "${1:-}" = "--step" ]; then
    step "$2" "$3"
    exit 0
fi

RUN="results/$(date +%Y%m%d-%H%M)-$(hostname -s)${1:+-quick}"
if [ "${1:-}" = "--quick" ]; then
    mkdir -p "$RUN"
    step "$RUN" init; step "$RUN" tiny
    "$LAB" sort --quick --out "$RUN/sort.csv" 2>/dev/null
    "$GOLAB" sort --quick > "$RUN/sort_go.csv"
    "$LAB" search --quick --out "$RUN/search.csv" 2>/dev/null
    "$GOLAB" search --quick > "$RUN/search_go.csv"
    python3 tools/report.py "$RUN"
    exit 0
fi
step "$RUN" init; step "$RUN" tiny
for d in $SORT_DISTS; do step "$RUN" "sort:$d"; step "$RUN" "sortgo:$d"; done
for d in $SEARCH_DISTS; do step "$RUN" "search:$d"; step "$RUN" "searchgo:$d"; done
step "$RUN" maps
for m in open city maze terrain; do step "$RUN" "graphs:$m"; step "$RUN" "graphsgo:$m"; done
step "$RUN" replan
for n in 16 32 64 128 256 512 1024 2048 4096; do step "$RUN" "matrix:$n"; done
for n in 16 32 64 128 256 512 1024 2048; do step "$RUN" "matrixgo:$n"; done
for n in 1024 2048 4096; do step "$RUN" "strassen:$n"; done; step "$RUN" gemmtune
for p in dense poisson newton rsvd sketch; do step "$RUN" "linalg:$p"; done
for p in approx interp extrap optim integrate highdim; do step "$RUN" "numeric:$p"; done
step "$RUN" complexity
for p in gemm sort; do step "$RUN" "autotune:$p"; done
for p in bool bdd powers aaa sampling; do step "$RUN" "reconstruct:$p"; done
for p in sort search fib recur_n recur_k; do step "$RUN" "piecewise:$p"; done
for p in bigmul modpow rsa sieve isprime gcd fibbig; do step "$RUN" "numtheory:$p"; done
for p in rndprobe stree sortedq pivot pivotkill parsort treesorted treefind hash hashattack parcount field record; do step "$RUN" "findsort:$p"; done
step "$RUN" report
