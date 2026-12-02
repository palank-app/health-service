#!/bin/sh
# Builds the Worker, locally and on Workers Builds, whose image has no Rust.
set -eu

# A new shell of the build image does not load the cargo environment.
if [ -f "$HOME/.cargo/env" ]; then
  . "$HOME/.cargo/env"
fi

if ! command -v rustup >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs |
    sh -s -- -y --profile minimal --default-toolchain none
  . "$HOME/.cargo/env"
fi

# Installs the version and the wasm target that rust-toolchain.toml names.
rustup toolchain install

if ! command -v worker-build >/dev/null 2>&1; then
  # openssl-sys looks for OpenSSL through pkg-config, which the image does not list.
  if ! command -v pkg-config >/dev/null 2>&1 && [ -f /usr/include/openssl/ssl.h ]; then
    OPENSSL_INCLUDE_DIR=/usr/include
    OPENSSL_LIB_DIR="/usr/lib/$(gcc -dumpmachine)"
    export OPENSSL_INCLUDE_DIR OPENSSL_LIB_DIR
  fi

  cargo install worker-build --version 0.8.5 --locked
fi

worker-build --release
