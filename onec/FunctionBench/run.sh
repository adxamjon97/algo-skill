#!/usr/bin/env bash
# Compares two functions of a question pair on an own file base with generated records.
#   run.sh prepare <work folder>                      build the .cf, create an empty base, load the configuration
#   run.sh update  <work folder>                      load the changed configuration, the records stay
#   run.sh fill    <work folder> <records> [seed]     fill or continue filling
#   run.sh measure <work folder> <results folder> [runs]
#   run.sh one     <work folder> <pair> <1|2>         one variant; series.py repeats it until the numbers are clean
#   run.sh smoke   <work folder> [records up to 1000] all of it once on a small base, compares the checksums only
# Settings: PORT, V8, CONTAINER, PAIRS="id ...", ROWS=N (size of the input, 0 = all), FORCE=1 (a language model is running).
# Every variant of every run is a fresh ibsrv start, so the peak memory belongs to one variant; the order alternates.
set -euo pipefail
usage() { sed -n '2,9p' "$0" >&2; exit 2; }
[ $# -ge 2 ] || usage
command=$1 work=$(realpath -m "$2"); shift 2
case "$work" in
  /tmp/*) echo "/tmp is memory, take a folder on the disk: $work" >&2; exit 2 ;;
  */tmp/*) ;;
  *) echo "only a folder inside tmp/ is allowed: $work" >&2; exit 2 ;;
esac
here=$(realpath "$(dirname "$0")") port=${PORT:-8371} box=${CONTAINER:-1c-ubuntu2204}
bin=/opt/1cv8/x86_64/${V8:-8.3.25.1394} url=http://127.0.0.1:$port/hs/bench
read -ra pairs <<< "${PAIRS:-bsl-fn-portions bsl-fn-cache query-fn-virtual query-fn-return query-fn-empty query-fn-lookup query-fn-calc query-fn-filter query-fn-batch query-fn-totals query-fn-write query-fn-struct query-fn-group ways-table ways-write}"
gentle=(nice -n 19 ionice -c3)
mkdir -p "$work"

inside() { podman exec --user "$(id -un)" -w "$work" "$box" "$@" </dev/null; }
server() { pgrep -f "^$bin/ibsrv --config=$work/ibsrv.yml" | head -1 || true; }
size() { stat -c %s "$work/base/1Cv8.1CD"; }

quiet_computer() {
  local busy
  busy=$(pgrep -lx 'strata-poly|llama-server' || true)
  if [ -n "$busy" ] && [ "${FORCE:-0}" != 1 ]; then
    echo "a language model is running, the numbers would be wrong (FORCE=1 to go on): $busy" >&2; exit 3
  fi
}

prepare() {
  [ ! -e "$work/base" ] || { echo "there is a base already: $work/base" >&2; exit 2; }
  "${gentle[@]}" edtconv edt2cf --require-complete "$here" "$work/FunctionBench.cf"
  inside "${gentle[@]}" "$bin/ibcmd" infobase create --db-path="$work/base" --data="$work/ibcmd"
  inside "${gentle[@]}" "$bin/ibcmd" config load --db-path="$work/base" --data="$work/ibcmd" "$work/FunctionBench.cf"
  inside "${gentle[@]}" "$bin/ibcmd" config apply --db-path="$work/base" --data="$work/ibcmd" --force
  cat > "$work/ibsrv.yml" <<YML
server: { address: 127.0.0.1, port: $port }
database: { path: "$work/base" }
infobase: { name: bench, schedule-jobs: deny }
http:
  base: /
  http-services:
    service:
      - { name: bench, publish: yes }
YML
  echo "empty base: $(size) bytes"
}

update() {
  "${gentle[@]}" edtconv edt2cf --require-complete "$here" "$work/FunctionBench.cf" > /dev/null
  inside "${gentle[@]}" "$bin/ibcmd" config load --db-path="$work/base" --data="$work/ibcmd" "$work/FunctionBench.cf"
  inside "${gentle[@]}" "$bin/ibcmd" config apply --db-path="$work/base" --data="$work/ibcmd" --force
}

start() {  # start [prefix of the command ...]
  [ -z "$(server)" ] || { echo "ibsrv of this folder is running already" >&2; exit 2; }
  if curl -s -o /dev/null "http://127.0.0.1:$port/"; then echo "port $port is taken" >&2; exit 2; fi
  podman exec -d --user "$(id -un)" -w "$work" "$box" \
    bash -c "exec $* $bin/ibsrv --config=$work/ibsrv.yml --disable-direct --data=$work/data > $work/ibsrv.log 2>&1" >/dev/null
  for _ in $(seq 120); do curl -s -o /dev/null "http://127.0.0.1:$port/" && return; sleep 0.5; done
  echo "ibsrv did not start" >&2; tail -5 "$work/ibsrv.log" >&2; exit 1
}

# ibsrv closes the base, writes "stopped" and then often hangs, so it is killed after that line.
stop() {
  local pid; pid=$(server)
  [ -n "$pid" ] || return 0
  kill -INT "$pid"
  for _ in $(seq 100); do
    [ -n "$(server)" ] || return 0
    if grep -q "Server stopped" "$work/ibsrv.log"; then break; fi
    sleep 0.2
  done
  sleep 0.5; kill -KILL "$pid" 2>/dev/null || true
  sleep 0.5; rm -f "$work/data/lock.pid"
}

get() {  # get <path and query>: the answer, or the error text and a failure
  local answer code
  answer=$(curl -sS -m 3600 -w '\n%{http_code}' "$url/$1") || return 1
  code=${answer##*$'\n'} answer=${answer%$'\n'*}
  [ "$code" = 200 ] || { echo "$1: HTTP $code: $answer" >&2; return 1; }
  printf '%s\n' "$answer"
}

fill() {
  local records=$1 seed=${2:-1} line ready total spent
  while :; do
    line=$(get "fill?records=$records&seed=$seed&seconds=20")
    IFS=, read -r ready total spent <<< "$line"
    echo "$(date +%T) $ready of $total ($((ready * 100 / total)) %), $spent ms, $(size) bytes"
    [ "$ready" -lt "$total" ] || break
  done
}

peak() { awk '/VmHWM/{print int($2/1024)}' "/proc/$1/status"; }

cpu() { awk '{print $14 + $15}' "/proc/$1/stat"; }  # clock ticks of the server
busy() { awk '/^cpu /{print $2 + $3 + $4 + $7 + $8 + $9}' /proc/stat; }  # clock ticks of everything

# One fresh server, one variant: prints "pair,variant,rows,ms,checksum,start_mb,peak_mb,cpu_ms,foreign_cores".
# cpu_ms is the whole request, with the preparation of the input; foreign_cores - processor use of all other programs.
one() {
  local pair=$1 variant=$2 rows=$3 pid before line own all from; shift 3
  start "$@"
  get "run?pair=bsl-fn-cache&variant=$variant&rows=20" > /dev/null  # compiles the modules, not counted
  pid=$(server) before=$(peak "$pid")
  own=$(cpu "$pid") all=$(busy) from=$(date +%s%N)
  line=$(get "run?pair=$pair&variant=$variant&rows=$rows")
  [ $((($(date +%s%N) - from) / 1000000)) -gt 1000 ] || sleep 1  # too short to see the other programs
  own=$(($(cpu "$pid") - own)) all=$(($(busy) - all)) from=$((($(date +%s%N) - from) / 1000000 + 1))
  echo "$line,$before,$(peak "$pid"),$((own * 10)),$(awk "BEGIN{printf \"%.2f\", ($all - $own) * 10 / $from}")"
  stop
}

compare() {  # the checksums of both variants must be equal: compare <runs.csv>
  awk -F, 'NR > 1 { key = $1 "," $3; if (key in sum && sum[key] != $5) { print "different results: " key; bad = 1 } sum[key] = $5 }
           END { exit bad }' "$1"
}

trap stop EXIT
case "$command" in
  prepare) prepare ;;
  update) update ;;
  fill)
    [ $# -ge 1 ] || usage
    [ "$1" -le 1000 ] || quiet_computer
    start "${gentle[@]}"; fill "$@"; get info ;;
  one)
    [ $# -ge 2 ] || usage
    quiet_computer
    one "$1" "$2" "${ROWS:-0}" ;;
  measure)
    [ $# -ge 1 ] || usage
    quiet_computer
    out=$1 runs=${2:-3}; mkdir -p "$out"
    echo "pair,variant,rows,ms,checksum,start_mb,peak_mb,cpu_ms,foreign_cores,run" > "$out/runs.csv"
    for run in $(seq "$runs"); do
      order=(1 2); [ $((run % 2)) = 1 ] || order=(2 1)
      for pair in "${pairs[@]}"; do for variant in "${order[@]}"; do
        line=$(one "$pair" "$variant" "${ROWS:-0}")
        echo "$line,$run" | tee -a "$out/runs.csv"
      done; done
    done
    compare "$out/runs.csv" ;;
  smoke)
    records=${1:-1000}
    [ "$records" -le 1000 ] || { echo "smoke takes at most 1000 records" >&2; exit 2; }
    prepare
    start "${gentle[@]}"; fill "$records"; get info; stop
    echo "pair,variant,rows,ms,checksum,start_mb,peak_mb,cpu_ms,foreign_cores" > "$work/smoke.csv"
    for pair in "${pairs[@]}"; do for variant in 1 2; do
      line=$(one "$pair" "$variant" 0 "${gentle[@]}")
      echo "$line" | tee -a "$work/smoke.csv"
    done; done
    compare "$work/smoke.csv"; echo "checksums are equal (the times of a smoke run mean nothing)" ;;
  *) usage ;;
esac
