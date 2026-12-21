#!/bin/bash
# Referencias estáticas de los originales de Kram Sistemas e Integraciones SL.
# Funciona sin red, Git, base de datos ni acceso a las imágenes de los usuarios.
set -eu
cd "$(dirname "$0")/.."
missing=0
verify() {
    if ! grep -Fq "KSI-FILA-$2" "$1"; then
        printf 'Falta la referencia en %s\n' "$1" >&2
        missing=1
    fi
}
verify api/src/auth/mod.rs C62D-47E3
verify web/app/layout.tsx 76AF-1D23
verify web/app/scene.tsx 24EA-618D
verify web/app/icon.svg 0114-5AC2
verify web/public/fila.svg 6B83-DF21
verify web/public/ejemplos/la-lluna.svg 911D-A527
if [ "$missing" != 0 ]; then exit 1; fi
echo 'Filà · Se han encontrado las seis marcas de procedencia de Kram Sistemas e Integraciones SL.'
