# Filà 0.15.32 Beta · Despliegue en producción

Instala Filà en un servidor **Linux x86-64** (amd64). La aplicación se entrega con la web, el servidor Rust, SQLite, Node y el agente de tickets. Los socios acceden desde el navegador por HTTPS. El primer acceso se hace en privado para que solo el responsable del servidor pueda crear la cuenta administradora.

[Descargar el instalador](https://github.com/KRAM-PRO/fila/releases/download/v0.15.32/Fila-0.15.32-Linux-x86_64.run) · [SHA-256](https://github.com/KRAM-PRO/fila/releases/download/v0.15.32/Fila-0.15.32-Linux-x86_64.run.sha256) · [Configurar los servicios externos](produccion.md) · [Caja Rural y otros bancos](bancos.md)

| Componente | Ubicación |
|---|---|
| Web y API | `127.0.0.1:3275` y `127.0.0.1:4275` |
| Acceso de los usuarios | `https://fila.ejemplo.es`, sustituido por tu dominio |
| Programa | `/opt/fila` apunta a `/opt/fila-0.15.32` |
| Configuración privada | `/etc/fila/fila.env` |
| Datos y clave de cifrado | `/var/lib/fila/local/` |
| Arranque automático | `fila.service` |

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
base=https://github.com/KRAM-PRO/fila/releases/download/v0.15.32
pkg=Fila-0.15.32-Linux-x86_64.run
curl -fLO "$base/$pkg"
curl -fLO "$base/$pkg.sha256"
sha256sum -c "$pkg.sha256" &&
  sudo sh "$pkg" --destino /opt/fila-0.15.32
sudo chown -R root:fila /opt/fila-0.15.32
sudo chmod -R g+rX,o-rwx /opt/fila-0.15.32
sudo ln -sT /opt/fila-0.15.32 /opt/fila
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
3. Prepara artículos, stock y turnos. Invita a los responsables de la cábila. Puedes habilitar el [acceso y las invitaciones por correo](produccion.md#acceso-e-invitaciones-por-correo) y el [inicio de sesión con Google y Apple](produccion.md#acceso-con-google-y-apple). Cuando una cuenta de la entidad asuma la administración, la cuenta central dejará de tener acceso directo a sus datos.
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
sha256sum -c Fila-0.15.32-Linux-x86_64.run.sha256 &&
  sudo sh Fila-0.15.32-Linux-x86_64.run --actualizar
```

El actualizador suspende el temporizador si estaba en marcha. Si hay envíos en curso, espera a que terminen y vuelve a intentarlo. Con el servidor parado, el proceso cifra el perfil, la configuración y las unidades. Si hay PostgreSQL, cifra también el volcado. Solo después sustituye el enlace y arranca la aplicación. La API y la web deben responder en sus puertos locales antes de reabrir el acceso. El temporizador vuelve a su estado anterior.

Si el instalador ya extrajo la versión y se detuvo **antes de activarla**, corrige la causa y usa `sudo /usr/bin/python3 -I -B /opt/fila-0.15.32/desplegar.py activar`. Si aparece `/etc/fila-mantenimiento`, revisa antes [cómo recuperar el servicio](#recuperar-el-servicio). Nunca borres una carpeta de programa para repetir la extracción encima.

**Hacer una copia sin cambiar de versión**

Con esta versión activa y los mismos requisitos, utiliza `sudo /usr/bin/python3 -I -B /opt/fila/desplegar.py copia`. También implica una parada del servicio. Se puede programar en una ventana sin actividad.

Cada operación finalizada crea `/var/backups/fila/<fecha-e-identificador>/completa/`. Traslada esta carpeta a almacenamiento privado independiente. Conserva también el instalador original y una copia de las claves y archivos externos a `/etc/fila` y `/var/lib/fila`, como el sitio Nginx, los certificados TLS y posibles directorios de recepción bancaria. Define una retención según tu actividad y revisa el espacio libre. Filà no elimina copias antiguas.

### Recuperar el servicio

Ante un fallo anterior al primer arranque, el actualizador intenta recuperar el servicio anterior. Si la nueva versión pudo iniciar migraciones, mantiene la ventana de mantenimiento y solicita intervención. El archivo `/etc/fila-mantenimiento` identifica la copia, las versiones, el motor y el estado del temporizador. Consúltalo con `sudo cat /etc/fila-mantenimiento` y revisa `sudo journalctl -u fila -n 80 --no-pager`. Una carpeta sin `completa` es una copia inacabada.

1. Mantén cerrado el acceso. Confirma que el actualizador ya ha salido. Detén el temporizador si existe y espera a que termine cualquier envío antes de detener Filà. Conserva el estado actual por separado para investigar posibles movimientos posteriores.
2. En un equipo de recuperación aislado, dentro de la copia de confianza, usa un directorio privado vacío. Comprueba las sumas y descifra con [age](https://manpages.debian.org/bookworm/age/age.1.en.html). No extraigas sobre un perfil existente. Detente ante cualquier error.

   ```sh
   umask 077
   sha256sum -c SHA256SUMS &&
     mkdir restauracion &&
     age -d -i /ruta/segura/fila-recuperacion.agekey -o restauracion/perfil.tar perfil.tar.age &&
     tar -tf restauracion/perfil.tar
   ```

3. Recupera las rutas `var/lib/fila` y `etc/fila` del archivo junto a las unidades de `etc/systemd/system` en un directorio vacío, conserva propietarios y permisos y revisa que los identificadores de usuario y grupo del sistema destino correspondan a `fila`. Protege los archivos descifrados y transfiérelos solo por un canal privado. Para SQLite recupera el directorio entero en conjunto. Para PostgreSQL, con los roles necesarios ya creados y una base **nueva y vacía**, utiliza [pg_restore](https://www.postgresql.org/docs/current/app-pgrestore.html) y ajusta la URL de Filà al destino restaurado.

   ```sh
   age -d -i /ruta/segura/fila-recuperacion.agekey -o restauracion/postgres.dump postgres.dump.age &&
     pg_restore --exit-on-error --single-transaction --no-owner --no-acl --dbname=fila_recuperada restauracion/postgres.dump
   ```

4. Restablece el enlace al programa que figura como `anterior` en `version.json`, con su base y su `fila.key` del mismo instante. Revisa los permisos y las credenciales de los servicios externos. Ejecuta `sudo systemctl daemon-reload` y `sudo systemctl start fila`. Comprueba que `http://127.0.0.1:4275/api/health` y `http://127.0.0.1:3275/api/health` muestran `status=ok` y `mode=local`.
5. Concilia las operaciones externas que hayan podido completarse durante el corte. Cuando sea seguro reabrir el acceso y reanudar las tareas, retira la marca con `sudo unlink /etc/fila-mantenimiento` si existe. Activa `sudo systemctl start fila-canales.timer` solo si estaba en marcha. Reanuda las entradas externas y guarda el material de recuperación con acceso restringido.

### Actualización manual

1. Planifica una ventana de mantenimiento. Si el relé está activo, detén `fila-canales.timer` y espera a que termine `fila-canales.service`. Detén Filà con `sudo systemctl stop fila`.
2. Conserva una copia cifrada de `/var/lib/fila` y `/etc/fila`, con permisos y propietarios. Incluye la base SQLite, los archivos auxiliares que existan y **`fila.key`**. Protege una copia separada de la clave. Para PostgreSQL conserva también una copia coherente hecha con las herramientas del motor. Guarda las copias fuera del servidor y mantén una política de recuperación.
3. Para migrar desde una instalación por usuario, conserva el perfil de producción completo. La ruta habitual es `~/.local/share/fila/local/`. Con el servicio detenido copia ese directorio al destino vacío `/var/lib/fila/local/`, conserva su clave y asigna `fila:fila` con directorios `0700` y archivos `0600`. Configura el mismo motor y crea el administrador en privado solo si la base está vacía.
4. Instala la nueva versión en una carpeta distinta de `/opt`, con los permisos del paso 2. Cambia el enlace `/opt/fila` con `sudo ln -sfnT /opt/fila-0.15.32 /opt/fila` para esta versión. Actualiza la unidad de systemd, revisa los cambios de Nginx y conserva la configuración privada.
5. Ejecuta `sudo systemctl daemon-reload` y `sudo systemctl start fila`. El arranque aplica las migraciones. Reactiva el temporizador si procede. Para retroceder, recupera juntos el programa, la base y la clave de la misma copia antes de reabrir el acceso.

## Otros supervisores de Linux

Puedes usar un supervisor que ejecute `/opt/fila/fila servicio` en primer plano como usuario `fila`, con `FILA_HOME=/var/lib/fila`, máscara `0077` y las variables privadas de los pasos 3 y 4. Configura el reinicio automático y la entrega de SIGTERM al detenerlo. El programa no lee por sí solo el archivo de systemd. El supervisor debe inyectar el entorno. En una instalación sin privilegios, `sh Fila-0.15.32-Linux-x86_64.run` extrae el programa en `~/.local/opt/fila-0.15.32` y `fila iniciar` arranca en la interfaz local.
