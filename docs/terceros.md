# Componentes de terceros

La licencia de Filà se aplica a los materiales propios. Las dependencias se descargan por separado y mantienen sus condiciones. Los archivos [Cargo.lock](../Cargo.lock) y [package-lock.json](../web/package-lock.json) fijan las versiones directas y transitivas.

| Componente | Licencia declarada por el paquete |
|---|---|
| Axum, quick-xml 0.41.0, Tokio, totp-rs y Tower | MIT |
| Argon2, base64, chacha20poly1305, image, rand, reqwest 0.13.5, resvg, roxmltree, sepa 0.12.0, Serde, serde_json, sha2, SQLx, time, url y uuid | MIT o Apache-2.0 |
| webauthn-rs y sus módulos de autenticación | MPL-2.0 |
| Next.js, React, React DOM, Papa Parse y read-excel-file | MIT |
| openssl 0.10.83 y jsQR | Apache-2.0 |
| qrcode.react | ISC |
| Lucide React | ISC, con partes de Feather bajo MIT |
| Manrope mediante Fontsource | OFL-1.1 |

Los [avisos de Lucide y Feather](../web/public/licencias/lucide.txt) y la [licencia de Manrope](../web/public/licencias/manrope.txt) acompañan a los recursos que recibe el navegador. El código de [webauthn-rs 0.5.5](https://crates.io/crates/webauthn-rs/0.5.5) se utiliza sin cambios. Al distribuir una compilación, revisa los avisos y obligaciones de todas las dependencias incluidas para la plataforma de destino.

## Paquete de Mac

El instalador incorpora los avisos de Node.js y OpenSSL en `Node-LICENSE.txt` y `OpenSSL-LICENSE.txt`. Los avisos recopilados durante la compilación se incluyen en `Dependencias.txt` y la licencia de Filà se incluye en `Licencia.txt`, dentro de `Fila.app/Contents/Resources`.
