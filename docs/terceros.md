# Componentes de terceros

La licencia de Filà se aplica a los materiales propios. Las dependencias se descargan por separado y mantienen sus condiciones. Los archivos [Cargo.lock](../Cargo.lock), [package-lock.json de la web](../web/package-lock.json) y [package-lock.json del servicio de notificaciones](../scripts/push/package-lock.json) fijan las versiones directas y transitivas.

| Componente | Licencia declarada por el paquete |
|---|---|
| Axum, jsonwebtoken 10.4.0, quick-xml 0.41.0, Tokio, totp-rs y Tower | MIT |
| Argon2, base64, chacha20poly1305, image, rand, reqwest 0.13.5, resvg, roxmltree, sepa 0.12.0, Serde, serde_json, sha2, SQLx, time, url y uuid | MIT o Apache-2.0 |
| webauthn-rs y sus módulos de autenticación, [web-push 3.6.7](https://github.com/web-push-libs/web-push/tree/v3.6.7) | MPL-2.0 |
| Next.js, React, React DOM, Papa Parse y read-excel-file | MIT |
| openssl 0.10.83 y jsQR | Apache-2.0 |
| qrcode.react | ISC |
| Lucide React | ISC, con partes de Feather bajo MIT |
| Manrope mediante Fontsource | OFL-1.1 |

Los [avisos de Lucide y Feather](../web/public/licencias/lucide.txt) y la [licencia de Manrope](../web/public/licencias/manrope.txt) acompañan a los recursos que recibe el navegador. El código de [webauthn-rs 0.5.5](https://crates.io/crates/webauthn-rs/0.5.5) se utiliza sin cambios. Al distribuir una compilación, revisa los avisos y obligaciones de todas las dependencias incluidas para la plataforma de destino.

## Paquete Linux x86-64

El paquete 0.15.43 incluye Node.js 24.23.0 de la imagen oficial Alpine 3.23, musl 1.2.5, las bibliotecas de ejecución de GCC 15.2 y OpenSSL 3.5.10 enlazado con el servidor Rust. Sus avisos se distribuyen en `Node-LICENSE.txt`, `musl-COPYRIGHT`, `GCC-COPYING3`, `GCC-COPYING.RUNTIME` y `OpenSSL-LICENSE.txt`. La carpeta `push/node_modules` contiene el código del servicio Web Push y las licencias de sus dependencias. Consulta también `Dependencias.txt` y los proyectos [Node.js](https://github.com/nodejs/node/tree/v24.23.0), [musl](https://musl.libc.org/), [GCC](https://gcc.gnu.org/releases.html) y [OpenSSL](https://github.com/openssl/openssl/tree/openssl-3.5.10). Los complementos nativos opcionales de optimización de imágenes de Next.js quedan fuera de la distribución.

El servidor Linux puede usar [Poppler](https://poppler.freedesktop.org/) y [Tesseract](https://github.com/tesseract-ocr/tesseract) para leer justificantes. El operador instala esos programas y los modelos de idioma desde su distribución. El instalador solo incluye el auxiliar propio de Filà.

## Paquete de Mac

El instalador incorpora los avisos de Node.js y OpenSSL en `Node-LICENSE.txt` y `OpenSSL-LICENSE.txt`. Los avisos recopilados durante la compilación se incluyen en `Dependencias.txt` y la licencia de Filà se incluye en `Licencia.txt`, dentro de `Fila.app/Contents/Resources`.
