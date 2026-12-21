#!/bin/bash
set -eu
umask 077
fila-api &
rust_pid=$!
HOSTNAME=0.0.0.0 PORT=3275 node server.js &
web_pid=$!
stop_services() {
    kill "$rust_pid" "$web_pid" 2>/dev/null || true
    wait "$rust_pid" "$web_pid" 2>/dev/null || true
}
trap stop_services EXIT
trap 'exit 0' TERM INT
wait -n "$rust_pid" "$web_pid"
