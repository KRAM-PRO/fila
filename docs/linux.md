# Filà 1.0.0 · Despliegue en producción

Instala Filà en un servidor **Linux x86-64** (amd64). La aplicación se entrega con la web, el servidor Rust, SQLite, Node y el agente de tickets. Los socios acceden desde el navegador por HTTPS. El primer acceso se hace en privado para que solo el responsable del servidor pueda crear la cuenta administradora.

[Descargar el instalador](https://github.com/KRAM-PRO/fila/releases/download/v1.0.0/Fila-1.0.0-Linux-x86_64.run) · [SHA-256](https://github.com/KRAM-PRO/fila/releases/download/v1.0.0/Fila-1.0.0-Linux-x86_64.run.sha256) · [Configurar los servicios externos](produccion.md) · [Caja Rural y otros bancos](bancos.md)

| Componente | Ubicación |
|---|---|
| Web y API | `127.0.0.1:3275` y `127.0.0.1:4275` |
| Acceso de los usuarios | `https://fila.ejemplo.es`, sustituido por tu dominio |
| Programa | `/opt/fila` apunta a `/opt/fila-1.0.0` |
| Configuración privada | `/etc/fila/fila.env` |
| Datos y clave de cifrado | `/var/lib/fila/local/` |
| Arranque automático | `fila.service` |

**Si vienes de la versión 0.15.45**, conserva la base, la configuración privada y la clave de cifrado. Esta edición mantiene el esquema de datos de esa versión. Usa el [procedimiento de actualización](#actualizar-y-recuperar) y omite los pasos de instalación inicial. El fichero `/opt/fila/VERSION` identifica la versión instalada cuando usas el enlace de esta guía.

## 1. Preparar el servidor

Los comandos de esta guía usan Debian o Ubuntu con systemd, Nginx y una cuenta con sudo. Para otras distribuciones cambia el gestor de paquetes, las rutas de configuración y, si procede, el supervisor de procesos. El paquete requiere `sh`, `tar`, `gzip`, `mktemp`, `sha256sum`, `mv -T` y permiso para ejecutar programas en el destino. Reserva 500 MiB más espacio para datos y copias. Este binario es específico de x86 de 64 bits.

- Usa un sistema actualizado y de confianza, con el reloj sincronizado. Utiliza una cuenta de servicio exclusiva para Filà.
- Crea un registro DNS para un subdominio propio y obtén un certificado TLS con renovación automática. El ejemplo utiliza `fila.ejemplo.es`. Filà se sirve desde la raíz del dominio.
- Permite HTTPS en 443 y la redirección HTTP en 80. Restringe SSH a los administradores. Mantén 3275 y 4275 en la interfaz local y deja el proxy de Filà sin activar hasta completar el alta.
- Si ya tienes Filà, sigue el [procedimiento de actualización](#actualizar-y-recuperar) para conservar los datos.

```sh
sudo apt-get update
sudo apt-get install nginx ca-certificates curl coreutils tar gzip
sudo groupadd --system fila
sudo useradd --system --gid fila --home-dir /var/lib/fila --no-create-home --shell /usr/sbin/nologin fila
sudo install -d -o root -g fila -m 0750 /etc/fila
sudo install -d -o fila -g fila -m 0700 /var/lib/fila
```

## 2. Descargar e instalar

Usa un directorio de trabajo privado. La suma comprueba la integridad del archivo. Obtén ambos archivos de la publicación de KRAM-PRO. Si ya los tienes juntos, empieza en `sha256sum`. Detente si falla algún comando.

```sh
umask 077
base=https://github.com/KRAM-PRO/fila/releases/download/v1.0.0
pkg=Fila-1.0.0-Linux-x86_64.run
curl -fLO "$base/$pkg"
curl -fLO "$base/$pkg.sha256"
sha256sum -c "$pkg.sha256" &&
  sudo sh "$pkg" --destino /opt/fila-1.0.0
sudo chown -R root:fila /opt/fila-1.0.0
sudo chmod -R g+rX,o-rwx /opt/fila-1.0.0
sudo ln -sT /opt/fila-1.0.0 /opt/fila
sudo install -m 0644 /opt/fila/fila.service /etc/systemd/system/fila.service
sudo systemctl daemon-reload
```

El instalador exige una carpeta de programa nueva. El propietario del código es `root` y el servicio se ejecuta como `fila`. El directorio persistente se mantiene fuera del programa.

## 3. Crear la primera cuenta en privado

En una instalación nueva, crea el archivo privado de configuración **una sola vez**. La opción de primer acceso permite arrancar el servicio sin dominio durante el alta.

```sh
sudo install -m 0600 -o root -g root /dev/null /etc/fila/fila.env
printf '%s\n' 'FILA_PRIMER_ACCESO=1' | sudo tee /etc/fila/fila.env >/dev/null
```

**SQLite** se crea automáticamente en `/var/lib/fila/local/fila.sqlite`. Para usar **PostgreSQL**, antes del primer arranque prepara una base exclusiva, una cuenta con permisos de migración y el acceso a la base. Añade `FILA_DATABASE_URL` en `sudoedit /etc/fila/fila.env`. Por ejemplo, para un servidor PostgreSQL en el mismo equipo se puede usar `FILA_DATABASE_URL=postgresql://fila@127.0.0.1:5432/fila` con la autenticación correspondiente. Conserva `FILA_HOME` aunque uses PostgreSQL. Cambiar la URL selecciona otra base y no traslada las filas existentes.

```sh
sudo systemctl start fila
```

En tu ordenador abre este túnel y déjalo conectado durante el alta.

```sh
ssh -N -L 127.0.0.1:3275:127.0.0.1:3275 usuario@servidor
```

1. Abre [http://localhost:3275](http://localhost:3275) en tu navegador. Si trabajas en el propio servidor, abre esa dirección directamente.
2. En **Crea tu cuenta de administración**, indica nombre, correo y una contraseña única de al menos 12 caracteres. Vincula el autenticador del móvil y confirma el código.
3. Guarda los códigos de recuperación en un lugar privado separado del servidor. Cierra la sesión y el túnel SSH. Registra las llaves de acceso cuando ya uses el dominio definitivo.

## 4. Activar el dominio y HTTPS

Puedes utilizar [Let’s Encrypt](https://letsencrypt.org/es/) para el certificado HTTPS del sitio. La plantilla de Nginx usa las rutas habituales de Certbot. Sustituye el dominio y configura la renovación y la recarga de Nginx con tu cliente ACME. El certificado del sitio permite descargar los carnets por HTTPS. La [firma de los pases](produccion.md#certificados-para-los-pases) utiliza credenciales distintas.

Edita `/etc/fila/fila.env` con `sudoedit`. **Sustituye** la línea `FILA_PRIMER_ACCESO=1` por la siguiente, conservando el resto de ajustes. Escribe el origen HTTPS exacto, en minúsculas, sin ruta ni barra final.

```ini
FILA_PUBLIC_ORIGIN=https://fila.ejemplo.es
```

Con este origen Filà exige una cuenta administradora existente, restringe las operaciones del navegador a ese dominio y marca la cookie de sesión como segura.

```sh
sudo systemctl restart fila
sudo systemctl enable fila
sudo install -m 0644 /opt/fila/nginx.conf /etc/nginx/sites-available/fila
sudoedit /etc/nginx/sites-available/fila
```

Reemplaza **todas** las apariciones de `fila.ejemplo.es` y ajusta las rutas del certificado y de la clave. En un equipo sin IPv6 elimina las dos líneas `listen [::]`. La plantilla mantiene las notificaciones de pagos bajo `/api/payments/`, envía `/passes` a la web y reserva `/api/relay` para el proceso interno. Conserva las cabeceras originales de origen y firma.

```sh
sudo ln -sT /etc/nginx/sites-available/fila /etc/nginx/sites-enabled/fila
sudo nginx -t && sudo systemctl reload nginx
sudo systemctl enable nginx
```

En instalaciones que usen `/etc/nginx/conf.d/`, guarda allí el sitio como `fila.conf` en lugar de utilizar el directorio de sitios habilitados. Más información en [proxy de Nginx](https://nginx.org/en/docs/http/ngx_http_proxy_module.html), [HTTPS de Nginx](https://nginx.org/en/docs/http/configuring_https_servers.html) y [directorios de servicio de systemd](https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html).

## 5. Poner en marcha la cábila

Entra por tu dominio y abre **Nueva cábila**. Introduce el nombre, el identificador y las fechas de cobro. Guarda el identificador porque se usa para la configuración del TPV.

1. En **Configuración → Icono y color** sube el escudo y elige el color principal. En **Diseño y textos** ajusta el carnet y los documentos. Consulta la [guía de identidad y dominio](produccion.md#identidad-de-la-cábila). En **Cobros** elige los métodos de pago.
2. En **Cobros y banco** define las cuotas, plazos y puntos. Para remesas bancarias, registra la cuenta de cobro y los mandatos firmados. Si los socios van a autorizar cada plazo por Internet, configura la [domiciliación SEPA con Stripe](produccion.md#domiciliación-sepa-con-stripe). Consulta la [guía de banca y Ruralvía](bancos.md). Para un proveedor de extractos, configura la [recepción de Norma 43 por carpeta](bancos.md#recepción-automática-de-norma-43).
3. Prepara artículos, stock y turnos. Si vas a leer facturas o albaranes, instala los [componentes opcionales de lectura local](produccion.md#lectura-local-de-facturas-y-albaranes) en el servidor. Invita a los responsables de la cábila. Puedes habilitar el [acceso y las invitaciones por correo](produccion.md#acceso-e-invitaciones-por-correo) y el [inicio de sesión con Google y Apple](produccion.md#acceso-con-google-y-apple). Cuando una cuenta de la entidad asuma la administración, la cuenta central dejará de tener acceso directo a sus datos.
4. Para el buzón interno, la cábila puede configurar [recordatorios de plazos, puntos y turnos](produccion.md#recordatorios-por-temporada). Para avisar a los socios por otros canales puedes configurar [saldo y avisos en Apple Wallet](produccion.md#actualizaciones-de-apple-wallet), [saldo en Google Wallet](produccion.md#saldo-actualizado-en-google-wallet), [mensajes en Google Wallet](produccion.md#mensajes-directos-en-google-wallet), [Web Push en móviles y ordenadores](produccion.md#avisos-web-push), el [correo directo con Resend](produccion.md#correo-directo-con-resend), [SMS y WhatsApp Business con Twilio](produccion.md#sms-y-whatsapp-business-con-twilio) o un relé propio. Activa solo los servicios contratados siguiendo la [guía de TPV, Wallet, mensajería y dispositivos](produccion.md). La instalación inicial no envía comunicaciones externas ni inicia cobros por tarjeta. Para vender puntos sigue los pasos de [activación de recargas](produccion.md#recargas-por-tpv). Activa por separado los [pedidos por TPV](produccion.md#pedidos-por-tpv) en la carta móvil y en barra. Para cobrar en un lector físico, sigue la guía de [datáfonos Stripe Terminal](produccion.md#datáfonos-stripe-terminal).

## 6. Conectar los equipos de barra

Para impresoras de caja y cocina, tickets de invitados y visores, sigue la [guía del agente local](produccion.md#impresión-directa-con-el-agente-local). Es opcional. El instalador incluye el ejecutable `bin/fila-device` y la plantilla `fila-equipo@.service`. La conexión la inicia el agente desde el terminal. Cada cábila elige la barra, el papel y la zona de cocina.

## Operación diaria

Consulta [Estado de servicios y soporte](produccion.md#estado-de-servicios-y-soporte) para revisar las tareas periódicas y las colas de cada cábila. Si el panel no responde, comprueba los procesos directamente en el servidor.

```sh
sudo systemctl status fila
sudo journalctl -u fila -n 80 --no-pager
sudo systemctl restart fila
```

Los dos primeros comandos muestran el estado y el registro. Usa el tercero tras modificar la configuración. Si el proxy devuelve 502, consulta el registro de Filà, los puertos y los permisos del directorio. Un rechazo al guardar cambios suele indicar que el origen público no coincide con la URL del navegador. Evita compartir registros que incluyan datos privados.

## Actualizar y recuperar

### Actualizar con copia cifrada

En un servidor con la instalación de esta guía, `--actualizar` instala una **versión posterior**, guarda una copia cifrada y cambia `/opt/fila` al nuevo programa. La cuenta, el perfil, las unidades, la configuración privada y la carpeta de la versión anterior se conservan. Reserva una ventana de mantenimiento. Cierra las cajas, espera a que terminen los pagos y los envíos y pausa las entradas externas de archivos y cualquier otro escritor de la base. Durante el corte las notificaciones de un proveedor pueden fallar. Al terminar, concilia los cobros pendientes antes de repetirlos.

**Preparación única**

1. En un equipo seguro separado del servidor, genera una identidad de [age](https://manpages.debian.org/bookworm/age/age-keygen.1.en.html) y su clave pública. Custodia la identidad y otra copia de recuperación fuera del servidor. Si pierdes esa identidad, perderás el acceso a estas copias.

   ```sh
   umask 077
   age-keygen -o fila-recuperacion.agekey
   age-keygen -y fila-recuperacion.agekey > respaldo.age.pub
   ```

2. Transfiere **solo `respaldo.age.pub`** al servidor, por un canal de confianza. Comprueba que corresponde a la identidad que has guardado antes de instalarla. Necesitas Python 3.10 o posterior, GNU tar y age. Para PostgreSQL instala además un cliente compatible con la versión del servidor.

   ```sh
   sudo apt-get install python3 age tar
   sudo install -d -o root -g root -m 0700 /var/backups/fila
   sudo install -o root -g root -m 0600 respaldo.age.pub /etc/fila/respaldo.age.pub
   ```

3. La plantilla HTTPS de esta versión ya incluye la siguiente [regla de Nginx](https://nginx.org/en/docs/http/ngx_http_rewrite_module.html#if). En un sitio anterior añádela al bloque `server` de HTTPS, antes de las ubicaciones. Guarda y aplica el cambio con `sudo nginx -t && sudo systemctl reload nginx`. El instalador conserva el sitio que ya tengas configurado.

   ```nginx
   if (-f /etc/fila-mantenimiento) { return 503; }
   ```

4. Usa `fila.service` activo, el enlace absoluto `/opt/fila` y los archivos originales de systemd. En `fila.env` mantén el origen definitivo y, si usas PostgreSQL, la URL literal, con una asignación por línea, sin comillas ni continuación de línea en estos dos valores. Conserva `FILA_HOME` en la unidad. Reinicia el servicio si has modificado el entorno. Los datos y la configuración deben ser carpetas locales con archivos regulares.

   - **SQLite** utiliza la ruta predeterminada. Se incluye el directorio completo con [sus archivos auxiliares](https://www.sqlite.org/howtocorrupt.html) y la clave.
   - **PostgreSQL** admite la URL `postgresql://usuario@servidor:5432/base` con nombre de servidor o IPv4, contraseña opcional codificada en la URL y el parámetro opcional `sslmode`. El usuario debe poder leer toda la base. El actualizador llama a [pg_dump](https://www.postgresql.org/docs/current/app-pgdump.html) con la cuenta del servicio y utiliza un [archivo de contraseña](https://www.postgresql.org/docs/current/libpq-pgpass.html) temporal en `/run`. La copia de la base no incluye roles ni ajustes del clúster. Conserva esos elementos por separado.

**Instalar la nueva versión**

Descarga los dos archivos del paso 2 en una carpeta privada y usa este comando en lugar de la instalación inicial. Reserva espacio para ambas versiones y la copia completa. Si utilizas unidades personalizadas, enlaces dentro del perfil, otra ruta de SQLite o una conexión PostgreSQL distinta, sigue el [procedimiento manual](#actualización-manual).

```sh
sha256sum -c Fila-1.0.0-Linux-x86_64.run.sha256 &&
  sudo sh Fila-1.0.0-Linux-x86_64.run --actualizar
```

El actualizador suspende el temporizador si estaba en marcha. Si hay envíos en curso, espera a que terminen y vuelve a intentarlo. Con el servidor parado, el proceso cifra el perfil, la configuración y las unidades. Si hay PostgreSQL, cifra también el volcado. Solo después sustituye el enlace y arranca la aplicación. La API y la web deben responder en sus puertos locales antes de reabrir el acceso. El temporizador vuelve a su estado anterior.

Si el instalador ya extrajo la versión y se detuvo **antes de activarla**, corrige la causa y usa `sudo /usr/bin/python3 -I -B /opt/fila-1.0.0/desplegar.py activar`. Si aparece `/etc/fila-mantenimiento`, revisa antes [cómo recuperar el servicio](#recuperar-el-servicio). Nunca borres una carpeta de programa para repetir la extracción encima.

**Hacer una copia sin cambiar de versión**

Con esta versión activa y los mismos requisitos, utiliza `sudo /usr/bin/python3 -I -B /opt/fila/desplegar.py copia`. También implica una parada del servicio. Se puede programar en una ventana sin actividad.

Cada operación finalizada crea `/var/backups/fila/<fecha-e-identificador>/completa/`. Traslada esta carpeta a almacenamiento privado independiente. Conserva también el instalador original y una copia de las claves y archivos externos a `/etc/fila` y `/var/lib/fila`, como el sitio Nginx, los certificados TLS y posibles directorios de recepción bancaria. Define una retención según tu actividad y revisa el espacio libre. Filà no elimina copias antiguas. Si dispones de un depósito privado puedes [archivar las copias en S3](#archivar-copias-completas-en-s3).

Desde la versión 0.15.33, la carpeta incluye `perfil.tar.age`, `version.json`, `indice.age` y `SHA256SUMS`. Para PostgreSQL se añade `postgres.dump.age`. El perfil completo y el volcado se cifran por separado. El índice cifrado reúne sus sumas y la del manifiesto. El manifiesto de versión y las sumas se conservan en claro dentro de la carpeta restringida.

En **Plataforma → Copias de seguridad**, consulta el intento más reciente y la última copia completa. Pulsa **Ampliar huella** y guarda la huella SHA-256 de `SHA256SUMS`, la fecha, la versión y el UUID de origen fuera del servidor por un canal de confianza. También se imprime la huella al terminar la copia. El cifrado con una clave pública no identifica al autor. Conserva una referencia independiente.

La consola muestra el informe de creación y el identificador de la instalación actual. Si has cambiado de base, utiliza el identificador conservado al hacer la copia. El informe puede seguir visible después de mover o borrar los archivos. Un fallo durante la preparación puede impedir que se genere un informe. Revisa también los registros del sistema. **Crear copia de SQLite** genera una instantánea de la base desde la web. Para recuperar documentos, configuración y clave necesitas la copia completa del servidor.

### Programar la copia completa

El [temporizador de systemd](https://www.freedesktop.org/software/systemd/man/latest/systemd.timer.html) es opcional. **Cada copia detiene Filà y reanuda el servicio al terminar.** Actívalo solo si puedes reservar una ventana diaria sin caja, pagos, avisos ni escritores externos. En una cábila con actividad nocturna, mantén la programación desactivada durante las fiestas o ajusta la hora en `OnCalendar` antes de activar la unidad. La plantilla usa las **04:15 de la hora local del servidor**. Omite las ejecuciones perdidas mientras el servidor estaba apagado.

1. Prepara la clave pública, las herramientas y el entorno de la [copia cifrada](#actualizar-con-copia-cifrada). Revisa la hora local y el espacio disponible.
2. Instala las dos unidades de copia y activa solo su temporizador.

   ```sh
   sudo install -o root -g root -m 0644 /opt/fila/fila-copia.service /opt/fila/fila-copia.timer /etc/systemd/system/
   sudo systemctl daemon-reload
   sudo systemctl enable --now fila-copia.timer
   sudo systemctl list-timers fila-copia.timer
   ```

3. Revisa `sudo journalctl -u fila-copia.service -n 60 --no-pager` y traslada las copias a almacenamiento independiente. El temporizador no envía archivos ni aplica una política de borrado.
4. Antes de actualizar, recuperar o suspender la programación, ejecuta `sudo systemctl disable --now fila-copia.timer`. Si hay una copia en marcha, espera a que termine. Las unidades de copia son independientes de `fila-canales.timer`. Vuelve a instalarlas y actívalas por separado en un servidor recuperado.

### Archivar copias completas en S3

Puedes conservar otra copia en un depósito privado compatible con S3 que ya administres. Esta opción viene desactivada. **La transferencia no detiene Filà**. Se ejecuta por separado, después del mantenimiento. Si el proveedor interrumpe la conexión, conserva el lote local y repite el envío al mismo destino.

Utiliza copias **creadas con la herramienta 0.15.34 o posterior**. El índice cifrado del formato 3 incluye la versión original, incluso cuando la copia se hizo al actualizar una versión anterior. Los datos del perfil, la clave de Filà, las unidades y el volcado solo salen cifrados. El proveedor puede ver el prefijo, la huella, los nombres de los componentes, el uso de PostgreSQL, las sumas, los tamaños y las fechas. Elige un prefijo sin datos personales y guarda la huella, el UUID, la versión y los ajustes del destino en un registro independiente. Mantén la identidad privada de age fuera del servidor y del depósito.

**Preparar el destino**

1. Reserva un prefijo exclusivo por instalación en un depósito con [acceso público bloqueado](https://docs.aws.amazon.com/AmazonS3/latest/userguide/access-control-block-public-access.html). Define la retención del conjunto completo de objetos. Protege las copias frente a borrados según las prestaciones del proveedor. El programa no crea depósitos, no establece retenciones y no elimina objetos ni archivos locales.
2. En el servidor, habilita una identidad con `s3:PutObject` y `s3:GetObject` solo para `<prefijo>/v1/*`. La lectura permite [consultar las sumas](https://docs.aws.amazon.com/cli/latest/reference/s3api/head-object.html). Para descargar usa otra identidad con solo lectura. No se necesitan permisos para enumerar el depósito ni borrar objetos. Si el destino usa una clave KMS propia, configura también los permisos de la clave según el proveedor.
3. Utiliza Python 3.10 o posterior y una versión de AWS CLI v2 que admita [cargas condicionales con SHA-256](https://docs.aws.amazon.com/cli/latest/reference/s3api/put-object.html). El cliente debe estar en `/usr/local/bin/aws` o `/usr/bin/aws`. El destino debe admitir HTTPS con certificado de confianza, direccionamiento por ruta, `If-None-Match: *` y `ChecksumSHA256` en `HeadObject` con `ChecksumMode=ENABLED`. Los servicios que solo devuelven un ETag no bastan. Reserva espacio para un bloque de 32 MiB y los archivos temporales en `/run`.
4. En la primera configuración, crea una cuenta de sistema independiente para el cliente de red y una carpeta privada fuera del perfil de Filà.

   ```sh
   sudo groupadd --system fila-s3
   sudo useradd --system --gid fila-s3 --no-create-home --home-dir /nonexistent --shell /usr/sbin/nologin fila-s3
   sudo install -d -o root -g root -m 0700 /etc/fila-s3
   sudo touch /etc/fila-s3/destino.json /etc/fila-s3/credenciales
   sudo chmod 0600 /etc/fila-s3/destino.json /etc/fila-s3/credenciales
   date -u +%Y%m%dT%H%M%SZ
   ```

5. Edita `sudoedit /etc/fila-s3/destino.json`. Sustituye el ejemplo por tu depósito, la región, el prefijo y el [endpoint HTTPS](https://docs.aws.amazon.com/cli/latest/userguide/cli-configure-endpoints.html) exacto del proveedor. Solo se admite el nombre del servidor en minúsculas con puerto opcional. Para `desde_utc` usa la fecha UTC del paso anterior si quieres enviar únicamente las copias nuevas. Una fecha anterior incorpora a la cola los lotes locales desde ese instante, inclusive.

   ```json
   {
     "bucket": "copias-privadas",
     "region": "eu-west-1",
     "prefix": "servidor-01",
     "endpoint": "https://s3.eu-west-1.amazonaws.com",
     "desde_utc": "20261222T000000Z"
   }
   ```

6. Abre `sudoedit /etc/fila-s3/credenciales`. Utiliza un [perfil de credenciales](https://docs.aws.amazon.com/cli/latest/userguide/cli-configure-files.html) exclusivo. Reemplaza ambos valores dentro del editor y añade `aws_session_token` si son credenciales temporales. Renovarlas corresponde al operador. No guardes este archivo en el repositorio ni en `/etc/fila`.

   ```ini
   [default]
   aws_access_key_id = IDENTIFICADOR
   aws_secret_access_key = SECRETO
   ```

**Seleccionar y enviar**

Para preparar la selección local sin contactar con el proveedor, ejecuta `sudo /usr/bin/python3 -I -B /opt/fila/archivo_s3.py pendientes`. Se muestran hasta tres lotes, empezando por los más recientes. El comando siguiente autoriza un envío de la cola disponible en ese momento. Para seleccionar explícitamente un lote, sustituye `pendientes` por `subir FECHA-IDENTIFICADOR` con el nombre exacto de la carpeta de `/var/backups/fila`. La selección manual es independiente de `desde_utc` y permite volver a contrastar una copia ya enviada.

```sh
sudo /usr/bin/python3 -I -B /opt/fila/archivo_s3.py pendientes --enviar
```

El comando reutiliza los bloques que ya tengan la misma suma y tamaño. Si una clave existe con otro contenido se detiene el envío del lote. La confirmación `completa.json` se publica al final. El recibo local `archivo-s3.json` queda junto a la carpeta `completa` y evita repetir envíos confirmados en el mismo destino. Si cambias de proveedor, fija una fecha nueva y selecciona a mano las copias históricas que quieras transferir.

Para **automatizar los envíos**, instala y habilita el temporizador siguiente. Revisa la cola a los minutos 10 y 40 de cada hora local. Se omite la ejecución durante el mantenimiento. El temporizador de archivo es independiente del de creación de copias.

```sh
sudo install -o root -g root -m 0644 /opt/fila/fila-s3.service /opt/fila/fila-s3.timer /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now fila-s3.timer
```

En **Plataforma → Copias de seguridad**, el estado del archivo externo solo corresponde a la huella de la última copia local. Indica el resultado del envío en ese momento. Revisa `sudo journalctl -u fila-s3.service -n 60 --no-pager` para consultar los demás lotes y errores. Para suspender nuevos envíos usa `sudo systemctl disable --now fila-s3.timer` y espera a que termine el proceso activo antes de modificar el destino. Un envío puede generar costes de almacenamiento y operaciones según el proveedor.

### Descargar una copia externa

En un equipo Linux de transferencia, utiliza una cuenta **sin privilegios** con AWS CLI v2 y Python 3.10 o posterior. Copia `archivo_s3.py` desde el instalador de confianza. Prepara una carpeta propia `ajustes` con permisos `0700` y los archivos `destino.json` y `credenciales` con permisos `0600`. Usa los ajustes originales y la identidad de solo lectura. No necesitas la clave de age en este equipo.

En un directorio propio con permisos `0700`, ejecuta los comandos siguientes. Usa la huella de 64 caracteres guardada al crear la copia. El límite de descarga predeterminado es de 32 GiB. Puedes cambiarlo mediante `--max-gib`.

```sh
umask 077
read -r -p 'Huella de la copia: ' huella
/usr/bin/python3 -I -B ./archivo_s3.py descargar --ajustes ./ajustes \
  --huella "$huella" --destino ./lote-descargado
```

La descarga comprueba los bloques, recompone los archivos cifrados y contrasta sus sumas con la huella externa. Usa un destino nuevo. Transfiere únicamente `lote-descargado/completa` al equipo aislado. Contiene `SHA256SUMS` y los archivos `.age`. El recuperador lee los datos de `version.json` dentro del índice cifrado y exige la huella. Continúa con el procedimiento siguiente.

### Recuperar en un equipo aislado

Trabaja en **otro equipo Linux**, sin acceso a los servicios externos ni a la base activa. Necesitas una cuenta sin privilegios, Python 3.10 o posterior, SQLite 3.31 o posterior para perfiles SQLite y [age](https://manpages.debian.org/bookworm/age/age.1.en.html). Utiliza solo material de procedencia conocida. Un [volcado de PostgreSQL](https://www.postgresql.org/docs/current/app-pgrestore.html) puede ejecutar instrucciones elegidas por el origen.

- Obtén `recuperar.py` de un instalador de confianza de Filà 0.15.34 o posterior. En el equipo aislado, el administrador puede instalar la herramienta con `sudo install -o root -g root -m 0755 /opt/fila-1.0.0/recuperar.py /usr/local/bin/fila-recuperar.py`.
- Prepara un volumen privado con espacio para el perfil descifrado y, si usas PostgreSQL, también para el volcado y la base nueva. En el ejemplo, la cuenta de recuperación es propietaria de `/srv/recuperacion` y de la copia `/srv/recuperacion/completa`, ambas con permisos `0700`. Conserva solo los archivos originales en `completa` y usa permisos `0600`. La identidad privada de age debe pertenecer a esa cuenta, con permisos `0600`, en otra carpeta segura. Evita enlaces.
- Usa la huella externa y el UUID guardados en el momento de la copia. Los siguientes comandos solicitan esos valores. Ejecuta las operaciones como la cuenta de recuperación, sin sudo.

```sh
umask 077
cd /srv/recuperacion
read -r -p 'SHA-256 de SHA256SUMS guardado por separado: ' huella
read -r -p 'UUID de la instalación de origen: ' instancia
/usr/bin/python3 -I -B /usr/local/bin/fila-recuperar.py completa \
  --destino lote-01 --identidad /ruta/segura/fila-recuperacion.agekey \
  --huella "$huella" --instancia "$instancia"
```

El programa exige un destino nuevo. Contrasta las sumas y el índice cifrado, rechaza enlaces y rutas ajenas al perfil, y solo publica `lote-01/recuperada/` al terminar. Para una copia creada antes de 0.15.33 añade `--formato-anterior`. En ese formato las sumas no incluyen `version.json` y falta el índice cifrado. Confirma los datos del manifiesto por separado.

- **Con SQLite** se recupera el directorio con los archivos auxiliares de la base. Se comprueban [integridad y claves foráneas](https://www.sqlite.org/pragma.html), el modo local y el identificador esperado. Conserva juntos los archivos del perfil recuperado.
- **Con PostgreSQL** el comando anterior deja `postgres.dump` con estado `volcado_pendiente`. La base, el modo y el identificador quedan pendientes de comprobar hasta importar el volcado. Si quieres crear una base durante la recuperación, usa el siguiente comando en lugar del anterior, o elige otro destino nuevo.

Prepara un clúster **exclusivo para recuperación** con un servidor y clientes compatibles. Configura acceso local por socket y autenticación de la cuenta del sistema con un rol del mismo nombre. Necesita acceso a `postgres` y permiso `CREATEDB` sin ser superusuario. Indica el directorio real del socket, sin enlaces, y el puerto. Se requieren la huella y el UUID.

```sh
/usr/bin/python3 -I -B /usr/local/bin/fila-recuperar.py completa \
  --destino lote-02 --identidad /ruta/segura/fila-recuperacion.agekey \
  --huella "$huella" --instancia "$instancia" \
  --postgres-local /run/postgresql --puerto 5432
```

Se crea una base `fila_recuperada_…` con acceso público revocado. La herramienta llama a `pg_restore` en una sola transacción, sin aplicar propietarios ni permisos del origen, y contrasta el modo y la instalación. Si falla después de crear la base, conserva el nombre que muestra la consola y mantenla aislada. El operador decide qué hacer con ella.

En `recuperada/` encontrarás `recuperacion.json` con los datos del lote y `permisos.json` con los propietarios y permisos originales. Al extraer, los archivos pertenecen a la cuenta de recuperación. Revisa los permisos antes de transferirlos. La herramienta no activa unidades ni cambia la configuración del servidor.

### Recuperar el servicio

Ante un fallo anterior al primer arranque, el actualizador intenta recuperar el servicio anterior. Si la nueva versión pudo iniciar migraciones, mantiene la ventana de mantenimiento y solicita intervención. El archivo `/etc/fila-mantenimiento` identifica la copia, las versiones, el motor y el estado del temporizador. Consúltalo con `sudo cat /etc/fila-mantenimiento` y revisa `sudo journalctl -u fila -n 80 --no-pager`. Una carpeta sin `completa` es una copia inacabada.

1. Mantén cerrado el acceso. Confirma que el actualizador ya ha salido. Detén el temporizador si existe y espera a que termine cualquier envío antes de detener Filà. Conserva el estado actual por separado para investigar posibles movimientos posteriores.
2. Utiliza el [equipo de recuperación aislado](#recuperar-en-un-equipo-aislado). Si sigues un procedimiento manual, trabaja en una copia de confianza y un directorio vacío, comprueba la huella externa y las sumas, y descifra con [age](https://manpages.debian.org/bookworm/age/age.1.en.html). No extraigas sobre un perfil existente. Detente ante cualquier error.

   ```sh
   umask 077
   sha256sum -c SHA256SUMS &&
     mkdir restauracion &&
     age -d -i /ruta/segura/fila-recuperacion.agekey -o restauracion/perfil.tar perfil.tar.age &&
     tar -tf restauracion/perfil.tar
   ```

3. Transfiere el perfil recuperado por un canal privado, con Filà detenido y un destino vacío. Revisa los permisos originales y sus equivalencias en destino. En la instalación estándar, `/var/lib/fila` pertenece a `fila:fila` con directorios `0700` y archivos `0600`. Conserva `/etc/fila` con `root:fila` y `0750`, los archivos de entorno con `root:root` y `0600` y las credenciales de los proveedores con los permisos mínimos descritos en sus guías. Instala las unidades desde la versión de confianza. Para SQLite conserva el perfil completo. Para PostgreSQL provisiona los roles, importa el volcado de confianza en una base **nueva y vacía** del destino y ajusta la URL. Este ejemplo presupone que `postgres.dump` ya se ha descifrado en el equipo aislado y que se ha elegido el usuario del destino.

   ```sh
   pg_restore --exit-on-error --single-transaction --no-owner --no-acl --dbname=fila_recuperada postgres.dump
   ```

4. Restablece el enlace al programa que figura como `version` en `recuperacion.json` o como `anterior` en el manifiesto local `version.json`, con su base y su `fila.key` del mismo instante. Revisa la validez de credenciales, sesiones, accesos de soporte, códigos temporales y colas que puedan haber recuperado un estado antiguo. Mantén bloqueadas las salidas a proveedores y el acceso público. Ejecuta `sudo systemctl daemon-reload` y `sudo systemctl start fila`. Comprueba que `http://127.0.0.1:4275/api/health` y `http://127.0.0.1:3275/api/health` muestran `status=ok` y `mode=local`.
5. Concilia las operaciones externas que hayan podido completarse durante el corte. Cuando sea seguro reabrir el acceso y reanudar las tareas, retira la marca con `sudo unlink /etc/fila-mantenimiento` si existe. Activa `sudo systemctl start fila-canales.timer` solo si estaba en marcha. Reanuda las entradas externas y guarda el material de recuperación con acceso restringido.

### Actualización manual

1. Planifica una ventana de mantenimiento. Si el relé está activo, detén `fila-canales.timer` y espera a que termine `fila-canales.service`. Detén Filà con `sudo systemctl stop fila`.
2. Conserva una copia cifrada de `/var/lib/fila` y `/etc/fila`, con permisos y propietarios. Incluye la base SQLite, los archivos auxiliares que existan y **`fila.key`**. Protege una copia separada de la clave. Para PostgreSQL conserva también una copia coherente hecha con las herramientas del motor. Guarda las copias fuera del servidor y mantén una política de recuperación.
3. Para migrar desde una instalación por usuario, conserva el perfil de producción completo. La ruta habitual es `~/.local/share/fila/local/`. Con el servicio detenido copia ese directorio al destino vacío `/var/lib/fila/local/`, conserva su clave y asigna `fila:fila` con directorios `0700` y archivos `0600`. Configura el mismo motor y crea el administrador en privado solo si la base está vacía.
4. Instala la nueva versión en una carpeta distinta de `/opt`, con los permisos del paso 2. Cambia el enlace `/opt/fila` con `sudo ln -sfnT /opt/fila-1.0.0 /opt/fila` para esta versión. Actualiza la unidad de systemd, revisa los cambios de Nginx y conserva la configuración privada.
5. Ejecuta `sudo systemctl daemon-reload` y `sudo systemctl start fila`. El arranque aplica las migraciones. Reactiva el temporizador si procede. Para retroceder, recupera juntos el programa, la base y la clave de la misma copia antes de reabrir el acceso.

## Otros supervisores de Linux

Puedes usar un supervisor que ejecute `/opt/fila/fila servicio` en primer plano como usuario `fila`, con `FILA_HOME=/var/lib/fila`, máscara `0077` y las variables privadas de los pasos 3 y 4. Configura el reinicio automático y la entrega de SIGTERM al detenerlo. El programa no lee por sí solo el archivo de systemd. El supervisor debe inyectar el entorno. En una instalación sin privilegios, `sh Fila-1.0.0-Linux-x86_64.run` extrae el programa en `~/.local/opt/fila-1.0.0` y `fila iniciar` arranca en la interfaz local.
