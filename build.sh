#!/usr/bin/env bash
set -e
cd "$(dirname "$0")"
source env.sh
link=(-C "linker=$_tc/gcc-ld/ld.lld.exe" -C linker-flavor=ld)
# usage: build.sh [dist|fast|test|sign], JOBS=n to limit cores
case "${1:-dist}" in
  fast) cargo rustc ${JOBS:+-j $JOBS} --bin apptime --profile fast -- "${link[@]}" ;;
  test) rustc --edition 2021 --test tests/all.rs -o "$CARGO_TARGET_DIR/tools/tests.exe"; "$CARGO_TARGET_DIR/tools/tests.exe" ;;
  sign) cargo rustc ${JOBS:+-j $JOBS} --bin sign --release -- "${link[@]}" ;;
  dist) cargo rustc ${JOBS:+-j $JOBS} --bin apptime --release -- "${link[@]}"; mkdir -p dist; cp "$CARGO_TARGET_DIR/release/apptime.exe" dist/AppTime.exe; ls -l dist ;;
esac
