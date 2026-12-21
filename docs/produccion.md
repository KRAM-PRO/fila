# Servicios de producción · Filà 0.15.5 Beta

[Despliegue en Linux](linux.md) · [Domiciliaciones, Caja Rural y conciliación](bancos.md)

Los servicios son opcionales. Empieza con el dominio HTTPS activo. Cada cábila puede trabajar con efectivo y domiciliaciones sin configurar una pasarela de pago. Los ajustes generales se guardan en `/etc/fila/fila.env`, propiedad de `root` con modo `0600`. Cambia las variables mediante `sudoedit` y reinicia el servicio con `sudo systemctl restart fila`.

## TPV de cuotas

El operador instala las credenciales del comercio. La administración de la cábila autoriza su uso y elige cuándo ofrecer TPV. Un comercio activo cubre **cuotas de esa cábila**, incluidos pagos parciales. Los cobros de barra, las recargas de invitados y el datáfono físico siguen circuitos separados.

### Preparar el comercio

1. Confirma la modalidad de integración, la identidad del comercio y quién recibe el importe. Si trabajas con Caja Rural, consulta con tu entidad qué pasarela incluye el contrato de TPV virtual. La cuenta de domiciliaciones y el contrato de comercio son independientes.
2. Crea una carpeta privada y genera un identificador de versión UUID v4 en minúsculas. Usa un UUID diferente por comercio y por cambio de claves.

```sh
sudo install -d -o fila -g fila -m 0700 /etc/fila/tpv
cat /proc/sys/kernel/random/uuid
```

Añade esta línea a `/etc/fila/fila.env` sin borrar `FILA_PUBLIC_ORIGIN`.

```ini
FILA_TPV_CUOTAS_DIR=/etc/fila/tpv
```

3. Crea un JSON por cábila en una ubicación privada, con el **identificador exacto** como nombre. Para `la-estrella` el destino será `/etc/fila/tpv/la-estrella.json`. Sustituye todos los campos entre ángulos. El origen debe coincidir con `FILA_PUBLIC_ORIGIN`. Elige una de las dos configuraciones siguientes.

### Redsys con tarjeta y Bizum

Para un TPV de redirección compatible con [Redsys](https://pagosonline.redsys.es/desarrolladores-inicio/documentacion-operativa/autorizacion/) utiliza el código de comercio de nueve cifras, el terminal y la clave de firma que facilite el banco. Conserva los ceros iniciales. Cambia `bizum` a `true` solo si el comercio tiene Bizum contratado y activo.

```json
{
  "org": "la-estrella",
  "config": {
    "adapter": "redsys-live",
    "endpoint": "<uuid-v4>",
    "origin": "https://fila.ejemplo.es",
    "fuc": "<codigo-de-comercio>",
    "terminal": "001",
    "key": "<clave-de-firma>",
    "bizum": false
  }
}
```

Filà genera una URL de notificación por pedido bajo `/api/payments/redsys/`. Mantén accesibles los POST del proveedor. La página de pago se abre en Redsys. El usuario introduce allí los datos de su tarjeta.

### Stripe Checkout con tarjeta

Registra en la cuenta del comercio el destino `https://fila.ejemplo.es/api/payments/stripe/<uuid-v4>` con el mismo UUID del JSON. Habilita los eventos `checkout.session.completed`, `checkout.session.expired`, `checkout.session.async_payment_succeeded` y `checkout.session.async_payment_failed`. Usa una clave con permisos suficientes para crear las sesiones de Checkout y el secreto de firma del destino correspondiente. Consulta las guías de [claves](https://docs.stripe.com/keys), [Checkout](https://docs.stripe.com/api/checkout/sessions/create) y [notificaciones](https://docs.stripe.com/webhooks).

```json
{
  "org": "la-estrella",
  "config": {
    "adapter": "stripe-live",
    "endpoint": "<uuid-v4>",
    "origin": "https://fila.ejemplo.es",
    "key": "<clave-rk_live_o_sk_live>",
    "webhook": "<secreto-whsec>"
  }
}
```

### Activar el TPV

Instala el fichero desde una ubicación segura de administración. Evita las claves en el historial, el repositorio, el correo o la interfaz web. La carpeta debe ser privada, sin enlaces simbólicos, y el fichero no puede superar 8 KiB.

```sh
sudo install -m 0600 -o fila -g fila /ruta/privada/la-estrella.json /etc/fila/tpv/la-estrella.json
sudo systemctl restart fila
```

1. En **Cobros y banco → Recibos → TPV de cuotas**, comprueba el proveedor y el dominio del comercio. Confirma la autorización y selecciona **Activar TPV de cuotas**.
2. En **Configuración** activa **TPV** entre los métodos de pago de la temporada. Conserva una alternativa disponible. En **Recibos → Reglas** elige la confirmación inmediata o la revisión manual tras la autorización del proveedor.
3. Al pagar, el pedido reserva el importe. La confirmación depende del aviso firmado del proveedor. Volver al navegador no acredita el pago. Si queda pendiente, revisa el pedido en el comercio antes de cobrar de nuevo. Los puntos de la cuota se liberan al completarla.
4. Para desconectar, deja activo otro método y usa **Desconectar el comercio**. Para rotar credenciales prepara otro UUID y, en Stripe, su nuevo destino de notificación. Conserva los avisos pendientes del anterior hasta conciliarlos. Filà conserva la configuración cifrada asociada a cada pedido. Las devoluciones de dinero se tramitan con el proveedor y se registran en Filà.

## Carnets en Apple Wallet y Google Wallet

Configura las credenciales de emisión en el servidor. El carnet usa un QR fijo. Las notificaciones a titulares requieren además el servicio de comunicaciones. Guarda los ficheros en un directorio privado, legible por el usuario `fila` y fuera del árbol de la web. Añade únicamente las variables de los emisores que utilices.

**Apple Wallet** requiere `openssl` y `zip` en el servidor. Configura el [certificado de pases de Apple](https://developer.apple.com/documentation/walletpasses/building-a-pass), su clave privada y el certificado intermedio WWDR correspondientes, en PEM. Si la clave está cifrada, añade `FILA_APPLE_PASSWORD` en el archivo privado.

```ini
FILA_APPLE_CERT=/etc/fila/wallet/emisor.pem
FILA_APPLE_KEY=/etc/fila/wallet/clave.pem
FILA_APPLE_WWDR=/etc/fila/wallet/wwdr.pem
FILA_APPLE_TEAM=<identificador-del-equipo>
FILA_APPLE_TYPE=<identificador-del-tipo-de-pase>
```

**Google Wallet** requiere una [cuenta de emisor de Google Wallet](https://developers.google.com/wallet/generic/getting-started/issuer-onboarding), acceso de publicación y una cuenta de servicio autorizada. Crea una clase genérica, introduce el número del emisor y usa solo la parte de la clase que sigue al punto del identificador.

```ini
FILA_GOOGLE_KEY_FILE=/etc/fila/wallet/servicio.json
FILA_GOOGLE_ISSUER=<numero-del-emisor>
FILA_GOOGLE_CLASS=<sufijo-de-la-clase>
```

Reinicia Filà. El titular puede solicitar el pase desde su carnet. El servidor aplica el estado y saldo actuales al leer el QR.

## Correo, SMS, WhatsApp y avisos de Wallet

El buzón de Filà es interno. Para los canales externos configura un relé HTTPS de tu organización que conozca los proveedores y pueda entregar el mensaje. La aceptación del relé queda registrada por separado de la entrega al destinatario.

1. Prepara dos archivos propiedad de `root` con permisos `0600`. En `/etc/fila/cola.env` guarda `FILA_RELAY_KEY`, una clave aleatoria de al menos 32 caracteres compartida por la API y el trabajador local. En `/etc/fila/canales.env` guarda `FILA_RELAY_URL` con la URL HTTPS del relé y `FILA_RELAY_TOKEN` con su token privado. Utiliza una asignación por línea.
2. El relé recibe POST JSON con `id`, `org`, `channel`, `to`, `title` y `body`. Admite los canales `email`, `sms`, `whatsapp` y `wallet`. En Wallet el destino es `cabila:numeroSocio`. El relé debe resolver el pase correspondiente. Autentica la cabecera `Authorization: Bearer` y evita reenvíos con `Idempotency-Key`. Responde con 2xx tras aceptar el mensaje de forma duradera.
3. Instala el trabajador y activa el temporizador **cuando estés listo para enviar los mensajes pendientes**.

```sh
sudo install -m 0644 /opt/fila/fila-canales.service /opt/fila/fila-canales.timer /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl restart fila
sudo systemctl enable --now fila-canales.timer
```

El trabajador consulta hasta 100 mensajes por ejecución. El temporizador programa otra ejecución un minuto después de terminar. Para detener los envíos usa `sudo systemctl stop fila-canales.timer fila-canales.service`. Para retirarlo de forma persistente, deshabilita también el temporizador.

## Lectores, tickets y justificantes

Los lectores que emulan teclado escriben en el campo QR. Para impresión ESC/POS exporta el JSON de **Terminales** en 58 u 80 mm y usa el agente en un equipo autorizado con acceso a la impresora. Por ejemplo, para enviar un trabajo a una impresora de red privada sustituye la IP y el puerto.

```sh
FILA_DEVICE_OUTPUT=tcp:192.168.1.40:9100 /opt/fila/fila dispositivo --send < ticket.json
```

También se admite un dispositivo de caracteres como `/dev/usb/lp0` con permisos de escritura. El cajón requiere autorización explícita mediante `--allow-drawer`. Usa los permisos mínimos necesarios. Para reconocimiento de justificantes instala Tesseract con el modelo español en el servidor y reinicia Filà. Revisa los importes antes de registrarlos.
