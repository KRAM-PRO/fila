#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
if [ -n "${FILA_DEMO_DATABASE_URL:-}" ] || [ -n "${FILA_DATA_DIR:-}" ]; then
    echo "La regeneración solo admite la base de demostración SQLite predeterminada." >&2
    exit 1
fi
db="data/fila-demo.sqlite"
if [ ! -f "$db" ]; then echo "La base se generará al iniciar la demo."; exit 0; fi
if curl -sf --max-time 1 http://127.0.0.1:4275/api/health >/dev/null || lsof -t "$db" >/dev/null 2>&1; then
    echo "Detén primero la API de Filà." >&2
    exit 1
fi
if ! command -v sqlite3 >/dev/null; then
    echo "Se necesita sqlite3 para comprobar que la demo no tiene cuentas." >&2
    exit 1
fi
accounts=$(sqlite3 -readonly "$db" "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='account'")
if [ "$accounts" != 0 ]; then
    users=$(sqlite3 -readonly "$db" "SELECT count(*) FROM account")
    if [ "$users" != 0 ]; then
        echo "La demo contiene cuentas. Para otra prueba usa FILA_DEMO_DATABASE_URL con un archivo nuevo." >&2
        exit 1
    fi
fi
dest="data/copia-demo-$(date +%Y%m%d-%H%M%S)"
mkdir "$dest"
for file in "$db" "$db-wal" "$db-shm" "$db-journal"; do
    if [ -f "$file" ]; then mv "$file" "$dest/"; fi
done
echo "Copia guardada en $dest. Al iniciar Filà se generarán datos de prueba nuevos."
