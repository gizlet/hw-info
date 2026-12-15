#!/usr/bin/env bash
# scripts/shots.sh: captures the Store screenshots (1024x768), cover (1920x1080)
# and icon (1024x1024) in hidden windows, reading fixtures/r36max2 (a copy of an
# R36MAX2's /proc and /sys) because hw-info only runs on Gizlet OS handhelds.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release
scale=1
if [[ $(uname) == Darwin ]] && system_profiler SPDisplaysDataType 2>/dev/null | grep -q Retina; then scale=2; fi
save=$(mktemp -d)
shot() { # file width height [env...]
  local file=$1 w=$2 h=$3
  shift 3
  env HW_INFO_ROOT="$PWD/fixtures/r36max2" GIZLET_SAVE_DIR="$save" GIZLET_LANG="${SHOT_LANG:-zh-CN}" \
    HW_INFO_WINDOW="$((w / scale))x$((h / scale))" HW_INFO_CAPTURE="$PWD/store/$file" "$@" \
    perl -e 'alarm 60; exec @ARGV' ./target/release/hw-info
  echo "store/$file"
}
shot system.png 1024 768 HW_INFO_TAB=0
shot cpu.png 1024 768 HW_INFO_TAB=1
shot gpu.png 1024 768 HW_INFO_TAB=2
shot controls.png 1024 768 HW_INFO_TAB=3
shot storage.png 1024 768 HW_INFO_TAB=4
shot cover.png 1920 1080 HW_INFO_ART=cover
shot icon.png 1024 1024 HW_INFO_ART=icon
rm -rf "$save"
