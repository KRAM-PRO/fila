# Filà 0.15.25 Beta · Despliegue en producción

Instala Filà en un servidor **Linux x86-64** (amd64). La aplicación se entrega con la web, el servidor Rust, SQLite, Node y el agente de tickets. Los socios acceden desde el navegador por HTTPS. El primer acceso se hace en privado para que solo el responsable del servidor pueda crear la cuenta administradora.

[Descargar el instalador](https://github.com/KRAM-PRO/fila/releases/download/v0.15.25/Fila-0.15.25-Linux-x86_64.run) · [SHA-256](https://github.com/KRAM-PRO/fila/releases/download/v0.15.25/Fila-0.15.25-Linux-x86_64.run.sha256) · [Configurar los servicios externos](produccion.md) · [Caja Rural y otros bancos](bancos.md)

| Componente | Ubicación |
|---|---|
| Web y API | `127.0.0.1:3275` y `127.0.0.1:4275` |
| Acceso de los usuarios | `https://fila.ejemplo.es`, sustituido por tu dominio |
| Programa | `/opt/fila` apunta a `/opt/fila-0.15.25` |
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
base=https://github.com/KRAM-PRO/fila/releases/download/v0.15.25
pkg=Fila-0.15.25-Linux-x86_64.run
curl -fLO "$base/$pkg"
curl -fLO "$base/$pkg.sha256"
sha256sum -c "$pkg.sha256" &&
  sudo sh "$pkg" --destino /opt/fila-0.15.25
sudo chown -R root:fila /opt/fila-0.15.25
sudo chmod -R g+rX,o-rwx /opt/fila-0.15.25
sudo ln -sT /opt/fila-0.15.25 /opt/fila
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
2. En **Cobros y banco** define las cuotas, plazos y puntos. Para domiciliaciones, registra la cuenta de cobro y los mandatos firmados. Consulta la [guía de banca y Ruralvía](bancos.md). Para un proveedor de extractos, configura la [recepción de Norma 43 por carpeta](bancos.md#recepción-automática-de-norma-43).
3. Prepara artículos, stock y turnos. Invita a los responsables de la cábila. Puedes habilitar el [acceso y las invitaciones por correo](produccion.md#acceso-e-invitaciones-por-correo) y el [inicio de sesión con Google y Apple](produccion.md#acceso-con-google-y-apple). Cuando una cuenta de la entidad asuma la administración, la cuenta central dejará de tener acceso directo a sus datos.
4. Para avisar a los socios puedes configurar [saldo y avisos en Apple Wallet](produccion.md#actualizaciones-de-apple-wallet), [saldo en Google Wallet](produccion.md#saldo-actualizado-en-google-wallet), [mensajes en Google Wallet](produccion.md#mensajes-directos-en-google-wallet), [Web Push en móviles y ordenadores](produccion.md#avisos-web-push), el [correo directo con Resend](produccion.md#correo-directo-con-resend), [SMS y WhatsApp Business con Twilio](produccion.md#sms-y-whatsapp-business-con-twilio) o un relé propio. Activa solo los servicios contratados siguiendo la [guía de TPV, Wallet, mensajería y dispositivos](produccion.md). La instalación inicial no envía comunicaciones externas ni inicia cobros por tarjeta. Para vender puntos sigue los pasos de [activación de recargas](produccion.md#recargas-por-tpv). Activa por separado los [pedidos por TPV](produccion.md#pedidos-por-tpv) en la carta móvil y en barra.

## Operación diaria

```sh
sudo systemctl status fila
sudo journalctl -u fila -n 80 --no-pager
sudo systemctl restart fila
```

Los dos primeros comandos muestran el estado y el registro. Usa el tercero tras modificar la configuración. Si el proxy devuelve 502, consulta el registro de Filà, los puertos y los permisos del directorio. Un rechazo al guardar cambios suele indicar que el origen público no coincide con la URL del navegador. Evita compartir registros que incluyan datos privados.

## Actualizar y recuperar

1. Planifica una ventana de mantenimiento. Si el relé está activo, detén `fila-canales.timer` y `fila-canales.service`. Detén Filà con `sudo systemctl stop fila`.
2. Conserva una copia cifrada de `/var/lib/fila` y `/etc/fila`, con permisos y propietarios. Incluye la base SQLite, los archivos auxiliares que existan y **`fila.key`**. Protege una copia separada de la clave. Para PostgreSQL conserva también una copia coherente hecha con las herramientas del motor. Guarda las copias fuera del servidor y mantén una política de recuperación.
3. Para migrar desde una instalación por usuario, conserva el perfil de producción completo. La ruta habitual es `~/.local/share/fila/local/`. Con el servicio detenido copia ese directorio al destino vacío `/var/lib/fila/local/`, conserva su clave y asigna `fila:fila` con directorios `0700` y archivos `0600`. Configura el mismo motor y crea el administrador en privado solo si la base está vacía.
4. Instala la nueva versión en una carpeta distinta de `/opt`, con los permisos del paso 2. Cambia el enlace `/opt/fila` con `sudo ln -sfnT /opt/fila-0.15.25 /opt/fila` para esta versión. Actualiza la unidad de systemd, revisa los cambios de Nginx y conserva la configuración privada.
5. Ejecuta `sudo systemctl daemon-reload` y `sudo systemctl start fila`. El arranque aplica las migraciones. Reactiva el temporizador si procede. Para retroceder, recupera juntos el programa, la base y la clave de la misma copia antes de reabrir el acceso.

## Otros supervisores de Linux

Puedes usar un supervisor que ejecute `/opt/fila/fila servicio` en primer plano como usuario `fila`, con `FILA_HOME=/var/lib/fila`, máscara `0077` y las variables privadas de los pasos 3 y 4. Configura el reinicio automático y la entrega de SIGTERM al detenerlo. El programa no lee por sí solo el archivo de systemd. El supervisor debe inyectar el entorno. En una instalación sin privilegios, `sh Fila-0.15.25-Linux-x86_64.run` extrae el programa en `~/.local/opt/fila-0.15.25` y `fila iniciar` arranca en la interfaz local.
