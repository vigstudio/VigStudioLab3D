#!/bin/bash
set -eu
cd "$(dirname "$0")"
export PATH="$PWD/target/build-deps/cmake/data/bin:$PATH"
export CMAKE_BUILD_PARALLEL_LEVEL=4
source "$HOME/.cargo/env"
export PKG_CONFIG_PATH="$PWD/target/gtk/pc${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
export LIBRARY_PATH="$PWD/target/gtk/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
cargo build --release -j 5 "$@"
