#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../.."
source scripts/local-env.sh
: "${FILA_NODE_DIR:?Carpeta de Node.js arm64 con bin/node y LICENSE}"
: "${OPENSSL_DIR:?Directorio de OpenSSL 3 con bibliotecas estaticas}"
out="${FILA_OUTPUT_DIR:-$PWD/target/distribucion}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
# Sign on a local volume. File Provider folders may add FinderInfo to the bundle.
stage="$(mktemp -d "${TMPDIR:-/private/tmp}/fila-build.XXXXXXXX")"
echo "$stage" > "$out/last-stage"
export OPENSSL_STATIC=1
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/build"
cargo build --locked --release --offline
bin="${CARGO_TARGET_DIR:-$PWD/target}/release"
web="${FILA_BUILT_WEB:-}"
if [[ -z "$web" ]]; then
    web="$stage/web"
    mkdir "$web"
    cp -R web/app web/lib web/public web/package*.json web/tsconfig.json web/next.config.mjs web/node_modules "$web/"
    (cd "$web" && FILA_BUNDLE=1 "$FILA_NODE_DIR/bin/node" node_modules/next/dist/bin/next build --webpack)
fi
app="$stage/root/Fila.app"
res="$app/Contents/Resources"
mkdir -p "$res/web" "$app/Contents/MacOS" "$stage/Fila.iconset"
cp packaging/macos/Info.plist "$app/Contents/"
cp "$bin/fila-api" "$bin/fila-device" "$FILA_NODE_DIR/bin/node" "$res/"
cp "$FILA_NODE_DIR/LICENSE" "$res/Node-LICENSE.txt"
cp "$OPENSSL_DIR/LICENSE.txt" "$res/OpenSSL-LICENSE.txt"
cp LICENSE "$res/Licencia.txt"
cp docs/guia-local.md "$res/Guia.txt"
cp -R "$web/.next/standalone/." "$res/web/"
cp -R "$web/.next/static" "$res/web/.next/"
cp -R "$web/public" "$res/web/"
python3 packaging/macos/notices.py "$res" "$web"
swiftc -O -module-cache-path "$out/swift-cache" -target arm64-apple-macosx14.0 packaging/macos/Fila.swift -o "$app/Contents/MacOS/Fila"
swiftc -O -module-cache-path "$out/swift-cache" -target arm64-apple-macosx14.0 scripts/ocr.swift -o "$res/fila-ocr"
swift -module-cache-path "$out/swift-cache" packaging/macos/icon.swift web/public/fila.svg "$stage/Fila.iconset" "$res/Fila.icns"
for file in "$res"/fila-* "$res/node" "$app/Contents/MacOS/Fila"; do
    if otool -L "$file" | tail -n +2 | grep -Eq '(/opt/homebrew|/usr/local|/Users/)'; then
        echo "Dependencia externa en $file" >&2
        exit 1
    fi
done
codesign --force --sign - "$res/fila-api" "$res/fila-device" "$res/fila-ocr"
codesign --force --sign - "$app"
codesign --verify --deep --strict --verbose=2 "$app"
pkgbuild --root "$stage/root" --install-location /Applications --identifier es.kram.fila --version 0.15.0 --ownership recommended "$stage/Fila-0.15.0-Mac-arm64.pkg"
cp "$stage/Fila-0.15.0-Mac-arm64.pkg" "$out/"
pkgutil --payload-files "$out/Fila-0.15.0-Mac-arm64.pkg" > "$stage/contenido.txt"
grep -q 'Contents/MacOS/Fila' "$stage/contenido.txt"
echo "$app"
