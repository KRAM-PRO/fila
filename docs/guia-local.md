# Guía local de Filà

**Solo para datos ficticios.** El servidor comprueba la cuenta, la cábila y los permisos en cada operación. La aplicación escucha en la dirección local de este equipo. Los registros de efectivo, TPV y domiciliación simulan pagos confirmados. No se conectan con bancos.

## Abrir la demostración

Si los terminales de Filà están activos, abre [el panel local](http://localhost:3275). El servidor de la API tiene un [indicador de estado](http://127.0.0.1:4275/api/health).

Para arrancar de nuevo, abre un terminal en la raíz del proyecto y ejecuta lo siguiente.

```sh
./scripts/demo.sh
```

También puedes utilizar dos terminales, uno con `./scripts/demo.sh api` y otro con `./scripts/demo.sh web`. Para detener los servicios pulsa Ctrl+C en los terminales correspondientes.

Necesitas Rust estable con Cargo y Node.js con npm. La compilación de WebAuthn puede requerir herramientas de compilación y OpenSSL. El script instala las dependencias de la web si faltan. La primera compilación requiere acceso a los registros de paquetes.

## Primera cuenta y equipo

1. En un equipo de confianza, abre [Filà en local](http://localhost:3275). La primera persona que completa el alta se convierte en superadministradora y obtiene acceso de administración a las cábilas de esta demo. Utiliza datos de prueba y una contraseña exclusiva de al menos 12 caracteres. No hay contraseñas predeterminadas.
2. Escanea el QR con una aplicación de autenticación, introduce el código temporal y guarda los seis códigos de recuperación fuera del repositorio. Cada uno sirve una vez junto con la contraseña. Si acabas de usar un código temporal, espera a que cambie antes de volver a entrar.
3. En **Gestión de cábilas** crea una organización o elige una de las tres de ejemplo y pulsa **Entrar**. En **Equipo y roles** crea un enlace de invitación, asigna uno o varios roles y, para un socio, selecciona su ficha. El enlace caduca en 48 horas y solo se muestra al crearlo. La demo no envía correos.
4. Abre el enlace en una ventana privada del mismo equipo para probar otra cuenta. Usa la dirección invitada. Si la cuenta ya existe, inicia sesión y confirma la invitación. El enlace otorga acceso a quien pueda usarlo, así que trátalo como una credencial. Un administrador puede anularlo, cambiar permisos o retirar el acceso a su cábila.
5. En **Mi cuenta** puedes cerrar otras sesiones, cambiar la contraseña, activar el segundo factor o registrar una llave de acceso en un navegador compatible en `localhost:3275`. El origen `127.0.0.1` usa otra sesión y no permite registrar esas llaves.

Los permisos adicionales de catálogo, configuración o alta en caja se asignan por cábila. Para un terminal compartido, asigna el rol explícito de cajero o camarero a la cuenta operativa y configura su PIN en **Mi cuenta**. Pulsa **Cambiar turno** en el terminal. Al entrar con correo y PIN solo se habilitan las funciones de caja o barra de esa cábila. Para salir del modo terminal, cierra la sesión. La programación de turnos por fecha corresponde a la fase 11.

## Gestión de la plataforma

La cuenta central entra al [panel de plataforma](http://localhost:3275/). Al abrir una cábila verás sus menús locales. Puedes regresar con **Plataforma**. Si creas una cábila vacía solo tendrá una temporada. La casilla de demostración añade 45 socios ficticios, tres temporadas y un catálogo con códigos independientes.

- **Delegación**. Cuando se incorpora el primer administrador local, la cuenta central pierde su pertenencia a esa cábila y se cancelan las invitaciones pendientes que emitió. Conviene invitar primero al administrador local para que organice su propio equipo. El cambio también se aplica al actualizar instalaciones con administradores locales existentes.
- **Soporte**. Elige la cábila delegada y escribe el motivo. El administrador local dispone de 24 horas para aprobar en **Equipo y roles**. Durante 30 minutos, la plataforma puede consultar fechas y métodos de cobro y los totales de cuentas, invitaciones y productos agotados. Ambas partes pueden cancelar el acceso en cualquier momento. Cada operación queda registrada.
- **Configuración**. El botón de ajustes permite habilitar seis módulos, TPV y domiciliación simulados. También puedes cambiar el idioma de la navegación y seis etiquetas propias de la entidad. Guardar la configuración cierra los turnos con PIN de esa cábila.
- **Suspensión**. Indica un motivo. La suspensión cancela turnos con PIN, soporte e invitaciones pendientes. Se conservan las pertenencias y los datos. Tras reactivar, crea nuevas invitaciones si hacen falta.
- **Comunicados**. Publica durante 1 a 90 días para una cábila o para todas. Los avisos se muestran dentro de la aplicación al cargar o actualizar la cábila. Puedes retirarlos antes de la fecha de vencimiento.
- **Estado del sistema**. Consulta los errores de la API desde el último inicio, la actividad por cábila y el estado del servidor. Las sesiones con una versión anterior siguen pendientes hasta que vuelvan a cargar la temporada actual. La sincronización con servidores remotos está pendiente.
- **Registro de actividad**. El panel muestra las 60 operaciones de plataforma más recientes. En **Equipo y roles** se pueden revisar las operaciones de cada cábila.

## Recorrido de prueba con administración

1. En **Resumen** elige la cábila y la temporada. Las dos temporadas anteriores se pueden consultar. Una familia de tres integrantes cuenta como tres socios y una cuota.
2. En **Socios y cuotas** abre **Alta de socio**. Añade un segundo integrante para crear una familia. Prueba con 300 € y 150 puntos.
3. Pulsa **Cobrar**. Registra 100 € y consulta el carnet pulsando el nombre del socio. Verás los puntos bloqueados. Completa los 200 € restantes para habilitarlos.
4. En **Mi carnet** cambia de integrante. Comprueba el saldo común y el QR propio de cada persona. Copia el código para la barra.
5. En **Terminal de barra** añade un producto y pega el código. También puedes usar un carnet de prueba. El botón de cámara solicita permiso únicamente al pulsarlo. Una compra de alcohol se bloquea para un menor.
6. Comprueba en **Movimientos**, **Productos** y **Mi carnet** el registro de la venta, el stock y el saldo. Si abres más de una pestaña, actualiza la otra para consultar los cambios.
7. En **Configuración** cambia el color, el emblema, el periodo de cobro y los métodos activos. El color y el emblema pertenecen a la cábila. El periodo y los métodos pertenecen a una temporada.

La primera familia de La Lluna incluye a Marina, Pau e Irene. En una demo recién generada ha pagado 200 € de 300 €. Puedes completar la cuota, comprar un artículo de 1 punto y comprobar que quedan 149 puntos.

## Personalizar la identidad

En **Configuración → Identidad visual**, arrastra un archivo o pulsa la zona de carga. El editor permite comparar el carnet, el icono de la aplicación y la pestaña del navegador antes de confirmar. Puedes probar con el [escudo SVG de La Lluna](../web/public/ejemplos/la-lluna.svg). Para recuperar el estado anterior a la edición pulsa **Deshacer**. Para retirar una imagen guardada, selecciona un icono de la galería y pulsa **Guardar cambios**.

Se admiten PNG, JPEG, WebP y SVG estáticos de hasta 2 MB. Las imágenes de mapa de bits pueden medir hasta 4096 píxeles por lado. Para un SVG, convierte el texto a trazados y evita filtros, scripts, patrones e imágenes incrustadas. Si el diseño los necesita, exporta a PNG transparente. El servidor centra la imagen sin recortarla y conserva un PNG de 512 × 512. Guarda tu original editable por separado.

El color y el icono se aplican por cábila. El modo claro u oscuro se elige con el sol o la luna de la cabecera y se recuerda en el navegador. Las fechas y los métodos de pago se editan en **Configuración → Cobros**.

## Datos de prueba y recuperación

SQLite persiste en `data/fila-demo.sqlite`, excluido de Git. La carga inicial crea tres cábilas, tres temporadas y 500 socios ficticios en total. Las cuotas familiares de esta versión comparten saldo. El inicio de la temporada de muestra es el 1 de septiembre y las fechas se comparan en UTC.

El directorio de datos se puede separar del código con `FILA_DATA_DIR`. Usa un directorio dedicado a Filà. El servidor limita sus permisos al usuario en sistemas Unix. Si omites la variable se utiliza `data/`. Por ejemplo, para probar una instalación independiente desde la raíz del proyecto puedes usar `FILA_DATA_DIR=data/prueba ./scripts/demo.sh`. Así se mantienen los datos fuera de los archivos que se reemplazarán al actualizar el futuro instalable.

En **Copias de seguridad** la cuenta central puede crear y verificar copias de toda la base SQLite de esta instalación, hasta 128 MiB por base. El listado identifica la carpeta `copias/<instancia>/` dentro del directorio de datos. Son archivos cifrados `.fila`. Para protegerte de averías, guarda otra copia en un medio independiente. El botón **Restaurar** requiere la contraseña y crea `restaurada-<identificador>.sqlite` en la carpeta de datos. La base actual sigue activa. El archivo restaurado es una base SQLite sin cifrado de archivo y contiene los datos de la fecha de la copia. Protege su acceso. Se eliminan sesiones, invitaciones, códigos de recuperación, autorizaciones de soporte y solicitudes de autenticación pendientes. Conserva el autenticador vinculado a la fecha de la copia y revisa las cuentas y permisos antes de usar esa base. Tras iniciar sesión en la base recuperada, usa **Mi cuenta → Renovar códigos de recuperación** y guarda el nuevo juego en un lugar seguro.

Para probar la restauración, detén los servicios y utiliza `FILA_DEMO_DATABASE_URL="sqlite://data/restaurada-<identificador>.sqlite?mode=rw" ./scripts/demo.sh`, sustituyendo el nombre por el que se muestra tras restaurar. Si usas un directorio de datos personalizado, ajusta la ruta y conserva el mismo `FILA_DATA_DIR`. Para volver a la base anterior basta con detener los servicios y arrancar sin la variable de conexión.

La clave local `data/fila.key` permite descifrar las copias y los secretos del autenticador. Protege tanto la base como la clave y guarda copias de seguridad separadas, con la API detenida. No las subas al repositorio. La pérdida de la clave impide validar los códigos temporales ya configurados.

Si ya hay cuentas, el reinicio automático queda bloqueado. Puedes arrancar otra demo independiente eligiendo un nombre de archivo que aún no exista con los servicios detenidos.

```sh
FILA_DEMO_DATABASE_URL="sqlite://data/otra-demo.sqlite?mode=rwc" ./scripts/demo.sh
```

Antes de crear cuentas, también puedes regenerar los datos predeterminados con estos comandos desde la raíz de Filà.

```sh
./scripts/reset-demo.sh
./scripts/demo.sh
```

El primer comando mueve la base predeterminada a una copia con fecha, sin borrar los registros previos. El arranque siguiente genera carnets nuevos. El script no actúa sobre bases externas.

## Procedencia y licencia

La [licencia de Filà](../LICENSE) reserva la explotación comercial a **Kram Sistemas e Integraciones SL**. Las dependencias mantienen sus propias licencias. Consulta [los componentes de terceros](terceros.md).

El código original incorpora seis referencias estáticas de procedencia en la cabecera de la API, los metadatos de la página y cuatro gráficos originales. No aparecen en la interfaz, no identifican a usuarios ni instalaciones, no añaden solicitudes de red y no se insertan en las imágenes aportadas por usuarios. Para comprobar los archivos originales sin conexión, ejecuta `./scripts/verificar-procedencia.sh`. El resultado indica presencia o ausencia. Las marcas pueden copiarse o eliminarse y por sí solas no acreditan titularidad ni impiden usos indebidos. Conserva el historial Git para comparar versiones.

## Verificación y alcance

- Con la web detenida, `./scripts/demo.sh check` ejecuta las pruebas de integración sobre SQLite en memoria y en archivos temporales, revisa los tipos y compila Next.js.
- La API se inicia exclusivamente con `FILA_DEMO=1`. Los scripts lo activan para el proceso local.
- El controlador PostgreSQL está incluido. Para probarlo utiliza una base nueva y exclusiva de demostración en `FILA_DEMO_DATABASE_URL`. Al arrancar se aplican migraciones y se cargan datos ficticios. No apuntes a información real. Cambiar la conexión no copia los datos de SQLite.
- La web tiene manifiesto e icono. Quedan pendientes el funcionamiento desconectado, la sincronización entre puestos, los accesos con Google y Apple, el envío de enlaces de inicio de sesión, los proveedores de pagos, Norma 43, los pases Wallet y las comunicaciones externas.

Consulta [las 45 decisiones](requisitos.md) y [el diseño técnico](arquitectura.md) para distinguir la versión ejecutable del alcance completo.
