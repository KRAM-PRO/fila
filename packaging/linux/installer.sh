#!/bin/sh
# Filà, instalador por usuario para Linux de 64 bits.
set -eu
umask 077
version='@VERSION@'
fail() { printf '%s\n' "$*" >&2; exit 1; }
usage() {
    printf '%s\n' "Filà $version · Linux x86-64" \
      "  sh $0                         Instalar en ~/.local/opt/fila-$version" \
      "  sh $0 --destino DIRECTORIO    Elegir una carpeta nueva" \
      "  sh $0 --comprobar             Validar sin instalar"
}
dest="${HOME:-}/.local/opt/fila-$version"
check=0
case "${1:-}" in
    --ayuda|--help|-h) usage; exit 0 ;;
    --comprobar) check=1; [ "$#" = 1 ] || fail "Revisa las opciones." ;;
    --destino) [ "$#" = 2 ] && [ -n "$2" ] || fail "Indica una carpeta nueva."; dest=$2 ;;
    '') [ -n "${HOME:-}" ] || fail "Indica una ruta con --destino." ;;
    *) usage; exit 1 ;;
esac
[ "$(uname -s)/$(uname -m)" = Linux/x86_64 ] || fail 'Se requiere Linux x86-64 (amd64).'
for bin in tail tar gzip sha256sum mktemp; do
    command -v "$bin" >/dev/null || fail "Falta la herramienta $bin."
done
case "$dest" in /*) ;; *) dest="$PWD/$dest" ;; esac
if [ "$check" = 1 ]; then
    parent=${TMPDIR:-/tmp}
else
    [ ! -e "$dest" ] && [ ! -L "$dest" ] || fail 'El destino existe. Elige otra ruta para conservar la instalación anterior.'
    parent=$(dirname "$dest")
    mkdir -p "$parent"
fi
stage=$(mktemp -d "$parent/.fila.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
trap 'exit 1' INT TERM HUP
tail -n +@LINE@ "$0" > "$stage/paquete.tar.gz"
hash=$(sha256sum "$stage/paquete.tar.gz")
[ "${hash%% *}" = '@SHA256@' ] || fail 'La descarga no está íntegra.'
mkdir "$stage/programa"
gzip -dc "$stage/paquete.tar.gz" | tar -xf - -C "$stage/programa"
"$stage/programa/fila" comprobar
if [ "$check" = 1 ]; then
    echo "Filà $version · Paquete verificado, sin instalación."
    exit 0
fi
mv -T "$stage/programa" "$dest"
printf '\nFilà %s instalado en %s\n\n' "$version" "$dest"
printf '  Piloto vacío     "%s/fila" iniciar\n  Demostración     "%s/fila" demo\n\n' "$dest" "$dest"
echo 'Abre http://localhost:3275 cuando el servidor esté listo. Pulsa Ctrl+C para salir.'
exit 0
# Inicio del archivo comprimido
