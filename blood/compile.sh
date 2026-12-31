#!/bin/bash
set -euo pipefail
dir=$(cd "$(dirname "$0")" && pwd)
out=${1:-"$dir/build-native"}
mkdir -p "$out"
if [[ -f "$HOME/.local/opt/vig-blood/env" ]]; then source "$HOME/.local/opt/vig-blood/env";fi
bloodc=${BLOODC:-"$HOME/.local/opt/vig-blood/source/bootstrap/seed"}
cd "$out"
cat "$dir"/{engine,slicer,route,motion,split,digest,plan,shape,mend,paint,neck,pose}.blood > engine.blood
"$bloodc" build --no-cache --emit llvm-ir engine.blood
python3 "$dir/normalize.py" < build/debug/engine.ll > vig.ll
llvm-extract -recursive -rfunc='^vig_' -S vig.ll -o core.ll
clang -fPIC -O3 -Wno-override-module -c core.ll -o core.o
ar rcs libvigblood.a core.o
