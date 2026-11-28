#!/usr/bin/env bash
# Activate the project venv and run the harness. Extra args pass through,
# e.g.  ./run_bench.sh --rounds 1 --chains A,B
set -euo pipefail
cd "$(dirname "$0")"
source .venv/bin/activate
export OMP_NUM_THREADS=4
exec python run_bench.py "$@"
