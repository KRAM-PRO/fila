# Distribución local de Filà 0.15.3

El [manual de uso](guia-local.md) explica el primer inicio. Este documento describe cómo reconstruir y probar el piloto. Consulta el [estado de las funcionalidades](validacion.md) antes de elegir una integración.

## Código y datos

- Ejecuta `./scripts/demo.sh check` con las dos aplicaciones detenidas. Comprueba las marcas de procedencia, Rust, los tipos de la web, las pruebas de front-end y la compilación optimizada. `cargo clippy --locked --all-targets -- -D warnings` revisa el código Rust.
- Elige solo `FILA_LOCAL=1` para el piloto o `FILA_DEMO=1` para la demo. Se usan SQLite y directorios distintos por defecto. Si personalizas `FILA_DATA_DIR`, dedica una carpeta privada distinta a cada instancia y conserva su clave. No cambies el modo de una base existente.
- En PostgreSQL, usa una base vacía y exclusiva por entorno. Configura `FILA_DATABASE_URL` para el piloto o `FILA_DEMO_DATABASE_URL` para la demostración. Elige un usuario con permisos de migración. No incluyas credenciales en el código ni en el historial del terminal. La aplicación empaquetada selecciona SQLite. Para usar PostgreSQL arranca desde el código.
- Para reproducir las pruebas usa `FILA_TEST_DATABASE_URL` con una base PostgreSQL **desechable** donde el usuario pueda crear esquemas y ejecuta `cargo test --locked -- --test-threads=3`. Cada preparación en memoria pasa a un esquema nuevo. No se eliminan automáticamente los esquemas del servidor de pruebas. Los casos que necesitan un archivo SQLite y los de arranque local permanecen en SQLite.
- Cambiar de URL no migra datos entre motores. En PostgreSQL hace falta una estrategia independiente de copias, restauración y disponibilidad. La copia de la web se limita a SQLite.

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

Verifica primero la copia cifrada en el panel central. El programa auxiliar `scripts/backup-s3.py` acepta un único archivo `copias/<instancia>/<identificador>.fila`. Por defecto solo prepara y muestra el destino. No lee la clave de Filà ni envía datos en este modo.

```sh
python3 scripts/backup-s3.py "$COPIA_VERIFICADA" "$DEPOSITO" --endpoint "$DESTINO_HTTPS"
```

Para una transferencia efectiva el operador debe proporcionar un destino privado compatible, el cliente AWS con credenciales de acceso restringido y la opción explícita `--send`. El comando usa una suma SHA-256 y una condición de creación sin sobrescritura. Comprueba que el proveedor admite ambas. Guarda la clave por separado. El script valida el nombre y la forma del archivo, pero solo el panel de Filà verifica su contenido cifrado. No se ha conectado ningún proveedor de almacenamiento.
