#!/usr/bin/env bash
set -euo pipefail

if [[ $(uname -s) == Linux ]]; then
  tools=$(mktemp -d)
  arch=$(uname -m)
  case "$arch" in
    x86_64)
      rustup_sha=dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13
      bindgen_sha=98086fb6ceb07d67906c476c7d1ea86fa1a0c6b8ccf5d1023acdaf7088fec862
      ;;
    aarch64)
      rustup_sha=62688ed6e38d7331725d3d7d6029811188350be85d74f07f6edf22929a8a9125
      bindgen_sha=7fee020e871fe4dc66dbda572e7a12f3d7d8178e026f7f287802d0c44daf5b42
      ;;
    *) echo "Unsupported build architecture: $arch" >&2; exit 1 ;;
  esac
  if ! command -v rustup >/dev/null; then
    export CARGO_HOME="$tools/cargo" RUSTUP_HOME="$tools/rustup"
    curl -fsSL --retry 3 "https://static.rust-lang.org/rustup/archive/1.29.4/$arch-unknown-linux-gnu/rustup-init" -o "$tools/rustup-init"
    echo "$rustup_sha  $tools/rustup-init" | sha256sum --check
    chmod +x "$tools/rustup-init"
    "$tools/rustup-init" -y --no-modify-path --profile minimal --default-toolchain 1.100.1
    export PATH="$CARGO_HOME/bin:$PATH"
  fi
  rustup target add wasm32-unknown-unknown
  release="wasm-bindgen-0.2.131-$arch-unknown-linux-musl"
  curl -fsSL --retry 3 "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/0.2.131/$release.tar.gz" -o "$tools/bindgen.tar.gz"
  echo "$bindgen_sha  $tools/bindgen.tar.gz" | sha256sum --check
  tar -xzf "$tools/bindgen.tar.gz" -C "$tools" "$release/wasm-bindgen"
  export PATH="$tools/$release:$PATH"
fi

npm run build
