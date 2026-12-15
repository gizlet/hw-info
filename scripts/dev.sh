#!/usr/bin/env bash
# The project's commands; README.md describes each. Adapted from gizlet/gpu-bench (MIT).
set -euo pipefail
cd "$(dirname "$0")/.."
command=${1:-run}
if (($#)); then shift; fi
case "$command" in
  # The desktop build is for development: it reads fixtures/r36max2 unless HW_INFO_ROOT says otherwise.
  run) HW_INFO_ROOT=${HW_INFO_ROOT:-$PWD/fixtures/r36max2} exec cargo run --locked --release -- "$@" ;;
  test) exec cargo test --locked "$@" ;;
  build) exec cargo build --locked --release "$@" ;;
  package)
    if (($# == 0)); then set -- aarch64-unknown-linux-gnu; fi
    for target in "$@"; do
      [[ $target == aarch64-unknown-linux-gnu ]] || { echo "hw-info only ships for Gizlet OS (aarch64-unknown-linux-gnu)" >&2; exit 2; }
      ./scripts/package.sh "$PWD/dist/$target" "$target"
    done ;;
  web) echo "hw-info reads the handheld's own hardware, so it has no browser version" >&2; exit 2 ;;
  shots) exec bash scripts/shots.sh "$@" ;;
  *) echo "Unknown command: $command (run, test, build, package, shots)" >&2; exit 2 ;;
esac
