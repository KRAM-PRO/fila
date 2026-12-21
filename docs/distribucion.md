# Construcción de Filà 0.15.43 Beta

Para instalar y administrar el servidor utiliza la [guía de producción de Linux](linux.md). Este documento describe el entorno de desarrollo y la construcción de los paquetes.

## Código y datos

- Ejecuta `./scripts/demo.sh check` con las dos aplicaciones detenidas. Comprueba las marcas de procedencia, Rust, los tipos de la web, las pruebas de front-end y la compilación optimizada. `cargo clippy --locked --all-targets -- -D warnings` revisa el código Rust.
- Elige solo `FILA_LOCAL=1` para el piloto o `FILA_DEMO=1` para la demo. Se usan SQLite y directorios distintos por defecto. Si personalizas `FILA_DATA_DIR`, dedica una carpeta privada distinta a cada instancia y conserva su clave. No cambies el modo de una base existente.
- En PostgreSQL, usa una base vacía y exclusiva por entorno. Configura `FILA_DATABASE_URL` para el piloto o `FILA_DEMO_DATABASE_URL` para la demostración. Elige un usuario con permisos de migración. No incluyas credenciales en el código ni en el historial del terminal. El paquete de macOS usa SQLite. En Linux el lanzador también admite las variables de PostgreSQL.
- Para reproducir las pruebas usa `FILA_TEST_DATABASE_URL` con una base PostgreSQL **desechable** donde el usuario pueda crear esquemas y ejecuta `cargo test --locked -- --test-threads=3`. Cada preparación en memoria pasa a un esquema nuevo. No se eliminan automáticamente los esquemas del servidor de pruebas. Los casos que necesitan un archivo SQLite y los de arranque local permanecen en SQLite.
- Cambiar de URL no migra datos entre motores. En PostgreSQL hace falta una estrategia independiente de copias, restauración y disponibilidad. La copia de la web se limita a SQLite.

## Construcción para Linux x86-64

La [guía de Linux](linux.md) explica el uso del paquete. Para reconstruirlo se necesitan Rust con el destino `x86_64-unknown-linux-musl`, un compilador C para musl, OpenSSL estático para esa arquitectura, Node 24, Python 3 y las dependencias fijadas por los tres archivos de bloqueo. En esta edición se usaron Rust 1.100.1, Zig 0.14.1 con `cc -target x86_64-linux-musl`, `zig ar` y el enlazador `rust-lld`. Los paquetes de cabeceras y bibliotecas estáticas de Alpine 3.23 para x86-64 fueron `openssl-dev` y `openssl-libs-static` 3.5.10-r0. En compilación cruzada, configura `CC_x86_64_unknown_linux_musl` y `AR_x86_64_unknown_linux_musl` con los programas para ese destino. En el adaptador de Zig elimina el argumento redundante `--target=x86_64-unknown-linux-musl` que envía Cargo.

1. Prepara la raíz de la imagen oficial `node:24-alpine3.23` de Linux amd64 con Node 24.23.0. El ensamblador lee `usr/local/bin/node`, `usr/local/LICENSE`, `lib/ld-musl-x86_64.so.1`, `usr/lib/libgcc_s.so.1` y `usr/lib/libstdc++.so.6.0.34`. Conserva las rutas y comprueba la arquitectura y el origen de cada componente antes de empaquetar.
2. Guarda en una carpeta los ficheros [musl-COPYRIGHT](https://git.musl-libc.org/cgit/musl/plain/COPYRIGHT?h=v1.2.5), [GCC-COPYING3](https://raw.githubusercontent.com/gcc-mirror/gcc/releases/gcc-15.2.0/COPYING3), [GCC-COPYING.RUNTIME](https://raw.githubusercontent.com/gcc-mirror/gcc/releases/gcc-15.2.0/COPYING.RUNTIME) y [OpenSSL-LICENSE.txt](https://raw.githubusercontent.com/openssl/openssl/openssl-3.5.10/LICENSE.txt). Adapta los avisos y la lista de bibliotecas si cambias versiones.
3. Desde el proyecto, configura las tres rutas y prepara la distribución.

```sh
export RUNTIME=/ruta/al/sistema-de-archivos-de-node
export AVISOS=/ruta/a/los/avisos
export X86_64_UNKNOWN_LINUX_MUSL_OPENSSL_DIR=/ruta/a/openssl/usr
export X86_64_UNKNOWN_LINUX_MUSL_OPENSSL_STATIC=1
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="--remap-path-prefix=$HOME=/build -C strip=symbols"
cargo build --target x86_64-unknown-linux-musl --release --locked
npm --prefix web ci --no-fund --no-audit
npm --prefix scripts/push ci --ignore-scripts --no-fund --no-audit
FILA_BUNDLE=1 NEXT_TELEMETRY_DISABLED=1 npm --prefix web run build
python3 packaging/linux/build.py --rust "${CARGO_TARGET_DIR:-target}/x86_64-unknown-linux-musl/release" \
  --runtime "$RUNTIME" --licenses "$AVISOS" --web web --out target/distribucion
```

El ensamblador copia la web autónoma de Next.js y excluye sus complementos opcionales nativos de procesamiento de imágenes. La aplicación normaliza los escudos en Rust. El cargador musl y las bibliotecas de ejecución de Node están dentro del programa. La API y el agente de tickets se enlazan estáticamente. El archivo comprimido incluye una copia de la licencia de Filà y avisos de terceros.

El modo opcional `--actualizar` necesita el [entorno de mantenimiento del servidor](linux.md#actualizar-con-copia-cifrada). El paquete incorpora `desplegar.py`, las plantillas opcionales `fila-copia.service` y `fila-copia.timer`, y la [herramienta de recuperación](linux.md#recuperar-en-un-equipo-aislado) `recuperar.py` para otro equipo Linux. Python, GNU tar, age y el cliente de PostgreSQL, si procede, provienen de la distribución. El archivo `packaging/linux/test_desplegar.py` contiene casos aislados del cambio de versión, fallos antes y después del arranque, avisos en curso y copia de PostgreSQL. `packaging/linux/test_recuperar.py` contiene casos de recuperación con datos temporales, rechazos de índices y rutas, compatibilidad del formato anterior y aislamiento del volcado.

La compilación también genera `fila-read`. El ensamblador lo instala como `bin/fila-ocr`. [Poppler y Tesseract](produccion.md#lectura-local-de-facturas-y-albaranes) se instalan de forma opcional en el servidor.

El mismo binario `fila-device` permite procesar un trabajo local o [atender una cola](produccion.md#impresión-directa-con-el-agente-local) por HTTPS. El paquete lleva la plantilla opcional de systemd para el terminal. Las credenciales y los destinos físicos se configuran después de instalarlo.

### Prueba aislada del instalador

Usa imágenes oficiales ya descargadas en arquitectura amd64. El comando siguiente ejecuta los flujos completos sobre Debian. Para Ubuntu 24.04 y Alpine 3.23 puedes sustituir la última línea por `ubuntu:24.04 sh /tests/linux/probar.sh` o `node:24-alpine3.23 sh /tests/linux/probar.sh`. Utiliza un directorio con una sola versión del instalador de Linux.

```sh
docker run --rm --platform linux/amd64 --network none --user 65534:65534 \
  --cap-drop=ALL --security-opt=no-new-privileges -e HOME=/tmp/user -w /tmp \
  -v "$PWD/target/distribucion:/release:ro" -v "$PWD/packaging:/tests:ro" \
  python:3.13-slim-bookworm python3 -u /tests/linux/smoke.py /release/Fila-0.15.43-Linux-x86_64.run
```

## Construcción para Mac

Usa un Mac Apple Silicon con herramientas de desarrollo de Apple, Swift, Python 3, Rust estable, OpenSSL 3 con bibliotecas estáticas y una distribución de Node 24 para macOS arm64 con su licencia. Comprueba el origen de los binarios y la suma del archivo de Node. La compilación de Rust del paquete se realiza sin conexión después de descargar las dependencias.

```sh
source scripts/local-env.sh
cargo fetch --locked
npm --prefix web ci --no-fund --no-audit
export FILA_NODE_DIR="/ruta/a/node-v24.24.0-darwin-arm64"
export OPENSSL_DIR="/opt/homebrew/opt/openssl@3"
packaging/macos/build.sh
python3 packaging/macos/smoke.py target/distribucion/Fila-0.15.3-Mac-arm64.pkg
```

El script usa una carpeta de preparación temporal. Guarda la ruta en `target/distribucion/last-stage`. El resultado es un paquete de macOS que instala `/Applications/Fila.app`. No incluye una base, claves de usuario, certificados de Wallet ni archivos de configuración privada. El lanzador inicia dos procesos en bucle local, espera el estado de la API a través de la web y los detiene al cerrar. La caché de páginas se mantiene en memoria para que Next.js no altere los recursos de la aplicación al servirlos. La firma de la aplicación es ad hoc. El paquete no lleva firma Developer ID Installer ni está notarizado.

La prueba abre el paquete sin instalarlo, verifica la firma local, crea dos directorios desechables, comprueba los recorridos y verifica que se liberen los puertos. El [ensayo del TPV](tpv.md) utiliza OpenSSL y un comercio sintético. Las notificaciones se entregan por bucle local. Para probar el proxy HTTPS sin exponer la red, ejecuta desde la raíz y con los servicios detenidos lo siguiente.

```sh
stage="$(cat target/distribucion/last-stage)"
python3 scripts/test-lan.py "$stage/root/Fila.app/Contents/Resources"
```

La prueba necesita el comando OpenSSL con soporte para `-addext`. Solo usa bucle local y un certificado temporal. La red de la cábila necesita su propio certificado de confianza y la configuración indicada en [arquitectura](arquitectura.md).

## Preparación de contenedores

`docker compose config --quiet` valida la configuración. Con un motor de Docker disponible, `docker compose up --build -d` construye la imagen y levanta el piloto. El puerto publicado se limita a `127.0.0.1:3275`. El servidor Rust solo es accesible dentro del contenedor. El volumen `piloto` conserva la base y la clave. Para detenerlo usa `docker compose down` conservando el volumen. No ejecutes a la vez el contenedor y el paquete de Mac. La imagen Linux no incluye Apple Vision.

Para actualizaciones, verifica la versión en un entorno desechable y guarda una copia verificable antes de volver a construir la imagen con el volumen existente. No hay un despliegue automático a producción.

## Copia externa opcional

### Copias completas en Linux

El instalador incorpora `archivo_s3.py` y las unidades opcionales `fila-s3.service` y `fila-s3.timer`. El cliente AWS CLI v2 se instala por separado. La [guía del servidor](linux.md#archivar-copias-completas-en-s3) explica la selección, el envío y la recuperación con el formato 3. `packaging/linux/test_archivo_s3.py` contiene casos con un almacén en memoria para el envío interrumpido, la descarga por huella y la recuperación del manifiesto sin red.

### Instantáneas de SQLite desde el código fuente

Verifica primero la copia cifrada en el panel central. El programa auxiliar `scripts/backup-s3.py` acepta un único archivo `copias/<instancia>/<identificador>.fila`. Por defecto solo prepara y muestra el destino. No lee la clave de Filà ni envía datos en este modo.

```sh
python3 scripts/backup-s3.py "$COPIA_VERIFICADA" "$DEPOSITO" --endpoint "$DESTINO_HTTPS"
```

Para una transferencia efectiva el operador debe proporcionar un destino privado compatible, el cliente AWS con credenciales de acceso restringido y la opción explícita `--send`. El comando usa una suma SHA-256 y una condición de creación sin sobrescritura. Comprueba que el proveedor admite ambas. Guarda la clave por separado. El script valida el nombre y la forma del archivo, pero solo el panel de Filà verifica su contenido cifrado. No se ha conectado ningún proveedor de almacenamiento.
