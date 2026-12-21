#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
source scripts/local-env.sh
if ! command -v cargo >/dev/null || ! command -v npm >/dev/null; then
    echo "Filà requiere Rust con Cargo y Node.js con npm." >&2
    exit 1
fi
if [ "${1:-all}" != api ] && { [ ! -d web/node_modules/read-excel-file ] || [ ! -d web/node_modules/papaparse ] || [ ! -x web/node_modules/.bin/next ]; }; then
    npm --prefix web ci --no-fund --no-audit
fi
case "${1:-all}" in
  api) export FILA_DEMO=1; exec cargo run --locked ;;
  web) npm --prefix web run build && exec npm --prefix web run start ;;
  check) ./scripts/verificar-procedencia.sh && cargo test --locked && npm --prefix web run check && npm --prefix web run test:imports && npm --prefix web run build ;;
  all)
    if curl -sf --max-time 1 http://127.0.0.1:4275/api/health >/dev/null; then
      echo "La API ya está activa. Abre http://127.0.0.1:3275 o ejecuta ./scripts/demo.sh web si falta la web."
      exit 0
    fi
    cargo build --locked
    FILA_DEMO=1 "${CARGO_TARGET_DIR:-target}/debug/fila-api" &
    pid=$!
    trap 'kill "$pid" 2>/dev/null || true' EXIT
    for _ in {1..100}; do
       kill -0 "$pid"
       if curl -sf --max-time 1 http://127.0.0.1:4275/api/health >/dev/null; then break; fi
       sleep .15
    done
    curl -sf --max-time 1 http://127.0.0.1:4275/api/health >/dev/null
    npm --prefix web run build
    echo "Abre http://127.0.0.1:3275 en tu navegador"
    npm --prefix web run start
    ;;
  *) echo "Usa ./scripts/demo.sh [api|web|check|all]" >&2; exit 1 ;;
esac
