#!/bin/sh
# Filà, instalador de producción para Linux de 64 bits.
set -eu
umask 077
version='@VERSION@'
fail() { printf '%s\n' "$*" >&2; exit 1; }
usage() {
    printf '%s\n' "Filà $version Beta · Producción · Linux x86-64" \
      "  sh $0                         Instalar en ~/.local/opt/fila-$version" \
      "  sh $0 --destino DIRECTORIO    Elegir una carpeta nueva" \
      "  sh $0 --actualizar            Actualizar /opt/fila con copia cifrada en systemd" \
      "  sh $0 --comprobar             Validar sin instalar"
}
dest="${HOME:-}/.local/opt/fila-$version"
check=0
update=0
case "${1:-}" in
    --ayuda|--help|-h) usage; exit 0 ;;
    --actualizar)
        [ "$#" = 1 ] && [ "$(id -u)" = 0 ] || fail "La actualización requiere permisos de administrador."
        [ -L /opt/fila ] || fail "Se requiere una instalación existente en /opt/fila."
        [ -x /usr/bin/python3 ] || fail "La actualización necesita Python 3."
        dest="/opt/fila-$version"
        update=1 ;;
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
if [ "$update" = 1 ]; then
    /usr/bin/python3 -I -B "$dest/desplegar.py" activar
    exit 0
fi
printf '\nFilà %s Beta · Producción · Linux x86-64\n' "$version"
printf 'Programa instalado en %s\n' "$dest"
printf 'Guía de despliegue y primer acceso privado   %s/linux.md\n' "$dest"
printf 'TPV, Wallet y comunicaciones               %s/produccion.md\n' "$dest"
printf 'Plantillas de servicio y HTTPS             %s/fila.service y %s/nginx.conf\n' "$dest" "$dest"
echo 'Crea la cuenta administradora antes de activar el dominio público.'
if [ "$(id -u)" != 0 ]; then
    printf 'Inicio en primer plano   "%s/fila" iniciar\n' "$dest"
fi
exit 0
# Inicio del archivo comprimido
