#!/usr/bin/env bash
# Runs the comparison on a COPY of a base: run.sh <copy folder> <results folder> "<copies ...>" [runs]
# Every variant of every run is a fresh ibsrv start; sizes go up, so the peak memory belongs to one variant.
set -euo pipefail
base=$(realpath "$1") out=$2 sizes=$3 runs=${4:-3}
case "$base" in */tmp/*) ;; *) echo "only a copy inside tmp/ is allowed: $base" >&2; exit 2 ;; esac
here=$(realpath "$(dirname "$0")") port=${PORT:-8362} user=${ONEC_USER:-WBT} box=${CONTAINER:-1c-ubuntu2204}
bin=/opt/1cv8/x86_64/${V8:-8.3.25.1394} work=$(dirname "$base")
mkdir -p "$out" "$work/ibcmd" "$work/data"
inside() { podman exec --user "$(id -un)" -w "$work" "$box" "$@"; }
if [ ! -f "$work/installed" ]; then
  for step in "load --extension=TemporaryTable_Http --force $here/../../dist/TemporaryTable_Http.cfe" "apply --extension=TemporaryTable_Http --force"; do
    # shellcheck disable=SC2086
    inside "$bin/ibcmd" config $step --db-path="$base" --data="$work/ibcmd" --user="$user" </dev/null
  done
  touch "$work/installed"
fi
cat > "$work/ibsrv.yml" <<YML
server: { address: 127.0.0.1, port: $port }
database: { path: "$base" }
infobase: { name: q62, schedule-jobs: deny }
http:
  base: /
  http-services:
    publish-extensions-by-default: yes
    service:
      - { name: tmptab, publish: yes }
YML
server() { pgrep -f "^$bin/ibsrv --config=$work/ibsrv.yml" | head -1 || true; }
echo "catalog,variant,rows,groups,ms,checksum,start_mb,peak_mb,copies,run" > "$out/runs.csv"
for run in $(seq "$runs"); do
  order="one temporary"; [ $((run % 2)) = 0 ] && order="temporary one"  # the first variant must not always be the same
  for variant in $order; do
    podman exec -d --user "$(id -un)" -w "$work" "$box" bash -c "exec $bin/ibsrv --config=$work/ibsrv.yml --data=$work/data > $work/ibsrv.log 2>&1" >/dev/null
    url="http://127.0.0.1:$port/hs/tmptab/run?variant=$variant"
    for _ in $(seq 60); do curl -s -o /dev/null "http://127.0.0.1:$port/" && break; sleep 0.5; done
    curl -sS -f -u "$user:" "$url&copies=1" -m 120 >/dev/null || { curl -s -u "$user:" "$url&copies=1" -m 60 | head -c 900; exit 1; }
    pid=$(server); start=$(awk '/VmHWM/{print int($2/1024)}' "/proc/$pid/status")
    for size in $sizes; do  # "15000" groups by item, "600d" groups by item and copy
      copies=${size%d} detail=0; [ "$size" = "$copies" ] || detail=1
      line=$(curl -sS -f -u "$user:" "$url&copies=$copies&detail=$detail" -m 600 | tr -d '\357\273\277')
      peak=$(awk '/VmHWM/{print int($2/1024)}' "/proc/$pid/status")
      echo "$line,$start,$peak,$size,$run" | tee -a "$out/runs.csv"
    done
    kill -INT "$pid"; for _ in $(seq 20); do [ -z "$(server)" ] && break; sleep 0.5; done
    [ -z "$(server)" ] || { kill -KILL "$pid"; sleep 1; rm -f "$work/data/lock.pid"; }
  done
done
