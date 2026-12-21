# Cargar desde la raíz de Filà. En el Mac de desarrollo la instalación es privada.
local_toolchain="$(cd ../.. && pwd)/work/toolchain"
if [ -x "$local_toolchain/cargo/bin/rustc" ] && [ -d "$local_toolchain/rustup" ]; then
    export CARGO_HOME="$local_toolchain/cargo"
    export RUSTUP_HOME="$local_toolchain/rustup"
    export CARGO_TARGET_DIR="$(cd ../.. && pwd)/work/target"
    export PATH="$CARGO_HOME/bin:$PATH"
fi
if [ -z "${FILA_OCR:-}" ] && [ -x ./target/fila-ocr ]; then
    export FILA_OCR="$PWD/target/fila-ocr"
fi
export NEXT_TELEMETRY_DISABLED=1
