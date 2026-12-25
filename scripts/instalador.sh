#!/usr/bin/env bash
# Compila la web y el programa de escritorio y deja el instalador en dist/Instalar-CaseFlow.exe.
# Desde la carpeta del proyecto: bash scripts/instalador.sh
set -euo pipefail
cd "$(dirname "$0")/.."
if [ -d /c/Users/Public/mingw64 ]; then source scripts/entorno.sh; fi
# El ejecutable que se reparte no debe llevar dentro la ruta de la carpeta de usuario.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$(cygpath -w "$HOME")=~"

npm --prefix web run build
(cd escritorio && node ../node_modules/@tauri-apps/cli/tauri.js build)

destino="${CARGO_TARGET_DIR:-escritorio/target}/release/bundle/nsis"
mkdir -p dist
cp "$(ls -t "$destino"/CaseFlow_*-setup.exe | head -1)" dist/Instalar-CaseFlow.exe
ls -l dist/Instalar-CaseFlow.exe
