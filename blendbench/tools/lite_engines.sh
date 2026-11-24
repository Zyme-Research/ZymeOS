#!/usr/bin/env bash
# Zyme Lite's two engines side by side on one blend: candle, then ONNX Runtime,
# each in its own process, same pictures, seed and prompt, each one load, one
# warm-up and --repeat timed runs (zyme-lite --bench). Prints load time, the
# median picture time and peak memory for each, then how far apart the two
# pictures are (zyme-lite --diff). Needs only the release binary, built with
# the ort engine, from the repository root:
#
#   cargo build --release -p zyme-lite --features ort
#   export ORT_DYLIB_PATH=$(ls blendbench/.venv-export/lib/python3.*/site-packages/onnxruntime/capi/libonnxruntime.so.1.*)
#   blendbench/tools/lite_engines.sh ~/Pictures/a.jpg ~/Pictures/b.png --threads 4
#
# Usage: lite_engines.sh <a> <b> [--seed N] [--repeat N] [--threads N]
#                        [--models DIR] [--onnx DIR] [--prompt TEXT]
# ZYME_LITE_BIN points at another binary. The two pictures and the timings
# are kept in a folder it names at the end.
set -euo pipefail

usage() { sed -n '13,14p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2; }
[[ $# -ge 2 ]] || usage
a=$1 b=$2
shift 2
seed=790363358 repeat=3 threads="" models=() onnx=() prompt=()
while [[ $# -gt 0 ]]; do
  [[ $# -ge 2 ]] || usage
  case $1 in
    --seed) seed=$2 ;;
    --repeat) repeat=$2 ;;
    --threads) threads=$2 ;;
    --models) models=(--models "$2") ;;
    --onnx) onnx=(--onnx "$2") ;;
    --prompt) prompt=(--prompt "$2") ;;
    *) usage ;;
  esac
  shift 2
done

root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${ZYME_LITE_BIN:-$root/target/release/zyme-lite}
[[ -x $bin ]] || { echo "no $bin: cargo build --release -p zyme-lite --features ort" >&2; exit 1; }
[[ -n $threads ]] && export RAYON_NUM_THREADS=$threads
out=$(mktemp -d "${TMPDIR:-/tmp}/lite_engines.XXXXXX")

engines=(candle)
if [[ -n ${ORT_DYLIB_PATH:-} ]]; then
  engines+=(ort)
else
  cat >&2 <<'EOF'
ORT_DYLIB_PATH isn't set, so the ort engine is skipped. Point it at ONNX Runtime's
library (1.17 or later), e.g. from a venv with `pip install onnxruntime`:
  export ORT_DYLIB_PATH=$(ls blendbench/.venv-export/lib/python3.*/site-packages/onnxruntime/capi/libonnxruntime.so.1.*)
EOF
fi

# One number from a --bench timings file (compact JSON, one line).
field() { grep -o "\"$2\":[^,}]*" "$1" | head -n1 | cut -d: -f2; }

for engine in "${engines[@]}"; do
  echo "== $engine (seed $seed, $repeat runs${threads:+, $threads threads})" >&2
  extra=()
  [[ $engine == ort ]] && extra=("${onnx[@]}")
  "$bin" --bench "$a" "$b" --engine "$engine" --out "$out/$engine.png" --timings "$out/$engine.json" \
    --seed "$seed" --repeat "$repeat" "${models[@]}" "${prompt[@]}" "${extra[@]}"
done

echo
printf '%-8s %8s %12s %14s\n' engine "load s" "picture s" "peak RSS GB"
for engine in "${engines[@]}"; do
  awk -v e="$engine" -v l="$(field "$out/$engine.json" load_s)" -v g="$(field "$out/$engine.json" gen_s)" \
    -v r="$(field "$out/$engine.json" peak_rss_bytes)" \
    'BEGIN { printf "%-8s %8.1f %12.1f %14s\n", e, l, g, r == "null" ? "n/a" : sprintf("%.2f", r / 1e9) }'
done
if [[ ${#engines[@]} -eq 2 ]]; then
  printf 'candle vs ort: '
  "$bin" --diff "$out/candle.png" "$out/ort.png"
fi
echo "pictures and timings in $out"
