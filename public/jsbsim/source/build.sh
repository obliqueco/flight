#!/usr/bin/env bash
# Build from JSBSim v1.2.4 (e07a7d810d4f1048039d42545d008b8a998636fa).
set -euo pipefail
cd "$(dirname "$0")/.."
work=${1:-$(mktemp -d)}
mkdir -p "$work/source"
tar -xzf source/jsbsim-1.2.4.tar.gz -C "$work/source"
# Emscripten libc implements POSIX strerror_r despite defining _GNU_SOURCE.
patch -s -d "$work/source" -p1 < source/emscripten.patch
emcmake cmake -G Ninja -S "$work/source" -B "$work/build" \
  -DBUILD_DOCS=OFF -DBUILD_PYTHON_MODULE=OFF -DCMAKE_DISABLE_FIND_PACKAGE_CxxTest=ON \
  -DCMAKE_BUILD_TYPE=Release -DCMAKE_CXX_FLAGS="-fexceptions -include sys/select.h -include sys/socket.h -ffile-prefix-map=\"$work/source\"=jsbsim"
cmake --build "$work/build" --target libJSBSim
em++ -std=c++17 -O3 -fexceptions -ffile-prefix-map="$work/source"=jsbsim -I"$work/source/src" source/bridge.cpp "$work/build/src/libJSBSim.a" \
  -sMODULARIZE -sALLOW_MEMORY_GROWTH -sEXPORTED_RUNTIME_METHODS=HEAPF64 \
  --embed-file aircraft@/aircraft --embed-file engine@/engine -o fdm.mjs
