#!/bin/sh
# scripts/package.sh [OUT]: builds HW Info for Gizlet OS and packs its .gzl.
# Adapted from gizlet/gpu-bench, gizlet/hop-relay and gizlet/overeaten (MIT).
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-$root/dist/hw-info}
target=${2:-aarch64-unknown-linux-gnu}
python=${PYTHON:-python3}
cd "$root"
version=$("$python" -c 'import tomllib; print(tomllib.load(open("gizlet.toml", "rb"))["version"])')
export GIZLET_APP_VERSION="$version"
: "${GIZLET_RAYLIB_LIB:?set GIZLET_RAYLIB_LIB to the folder holding runtime 1 libraylib.so}"
[ -f "$GIZLET_RAYLIB_LIB/libraylib.so" ] || { echo "no libraylib.so in $GIZLET_RAYLIB_LIB" >&2; exit 1; }
zig_lib=$(zig env | sed -n -e 's/.*\.lib_dir = "\(.*\)".*/\1/p' -e 's/.*"lib_dir": *"\([^"]*\)".*/\1/p')
inc=$zig_lib/libc/include
[ -d "$inc/generic-glibc" ] || { echo "zig's glibc headers are missing under $inc" >&2; exit 1; }
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$root/scripts/zig-cc"
export CC_aarch64_unknown_linux_gnu="$root/scripts/zig-cc"
export BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_gnu="-isystem $inc/aarch64-linux-gnu -isystem $inc/generic-glibc -isystem $inc/any-linux-any"
cargo build --release --locked --target "$target" --features gizlet-os
rm -rf "$out"
mkdir -p "$out/bin" "$out/licenses"
cp "target/$target/release/hw-info" "$out/bin/hw-info"
cp LICENSE "$out/licenses/hw-info-MIT.txt"
"$python" scripts/pack.py "$out" "$target"
