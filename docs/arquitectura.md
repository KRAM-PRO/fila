# Arquitectura de Filà

## Versión local de la fase 15

El navegador utiliza un único origen local. Next.js sirve la interfaz y reenvía las peticiones de `/api` al proceso Axum. El backend controla precios en puntos, estado de la cuota, permisos de venta por edad y disponibilidad. SQLx ejecuta migraciones versionadas. La demo utiliza SQLite con claves foráneas activas y una conexión para serializar escrituras. La ruta de PostgreSQL emplea el mismo esquema, marcadores de parámetros numerados y tipos comunes.

| Componente | Responsabilidad |
|---|---|
| `api/migrations` | Tablas de demostración, relaciones por cábila y temporada, y condiciones de saldo y stock |
| `api/src/seed.rs` | Generación transaccional de cábilas, socios, familias, cuotas, pagos y artículos |
| `api/src/lib.rs` | Inicio del almacén, rutas de lectura y tratamiento de errores |
| `api/src/brand.rs` | Validar archivos, normalizar iconos a PNG y crear el manifiesto de cada cábila |
| `api/src/auth` | Identidad, sesiones, llaves, organizaciones, invitaciones, roles y permisos |
| `api/src/auth/billing` | Tarifas, calendario de cuotas, recibos, remesas y conciliación de extractos |
| `api/src/auth/club` | Inscripciones por temporada, familias, vías de alta, renovaciones, eventos y reservas |
| `api/src/auth/platform` | Políticas por cábila, soporte temporal, avisos, estado, auditoría y recuperación SQLite |
| `api/src/write.rs` | Operaciones de cobro, venta, alta, catálogo y configuración |
| `web/app` | Interfaz, validación de formularios, selección de contexto, generación de QR y lectura local de cámara |
| `api/tests` | Pruebas sobre bases de datos temporales |

### Contrato de la demo

| Operación | Resultado |
|---|---|
| `POST /api/billing/{org}/{yr}` | Cambios administrativos de cobros con revisión de datos, permisos y auditoría |
| `GET /api/auth/status` | Estado del alta y sesión. La consulta no prolonga su vigencia |
| `POST /api/auth/{start,register,login,logout,pin,key}` | Alta, acceso, cierre, PIN de terminal y WebAuthn |
| `GET/POST /api/auth/account` | Sesiones, actividad, contraseña y segundo factor |
| `POST /api/organizations` | Crear una cábila y su primera temporada como superadministrador |
| `GET/POST /api/team/{org}` | Consultar el equipo, invitar y administrar permisos |
| `POST /api/invitations` | Aceptar una invitación con una cuenta existente |
| `POST /api/apply/preview` | Identificar la cábila y la temporada de un enlace de solicitud válido |
| `POST /api/apply` | Enviar una solicitud con el código del enlace sin crear una cuenta ni asignar permisos |
| `POST /api/club/{org}/{yr}` | Gestionar la temporada, las altas, las fichas y las reservas con `revision` y `change` |
| `POST /api/check/{org}` | Comprobar un carnet de la temporada actual sin devolver saldo |
| `GET/POST /api/languages/{org}` | Catálogo de traducciones y selección de idioma de la cábila |
| `GET/POST /api/platform` | Panel global, módulos, idiomas, estado de las cábilas y comunicados |
| `POST /api/platform/support/{org}` | Solicitar, aprobar, consultar o cerrar el diagnóstico de una cábila delegada |
| `POST /api/platform/backup` | Crear, verificar o restaurar una copia local en otro archivo |
| `POST /api/sync/{org}` | Confirmar la versión recibida por la sesión de la cábila actual |
| `GET /api/health` | Estado del proceso y modalidad local o de demostración |
| `GET /api/demo` | Cuenta, cábilas asignadas, permisos y temporadas por organización |
| `GET /api/demo/{org}/{yr}` | Datos de la temporada filtrados por rol y familia |
| `POST /api/demo/icon/preview` | Recibe bytes y devuelve una previsualización PNG en Base64 sin escribir en la base de datos |
| `GET /api/demo/{org}/icon/{rev}/{side}` | Iconos para navegador y aplicación en 64, 180, 192 o 512 píxeles |
| `GET /api/demo/{org}/manifest.webmanifest` | Nombre, color, iconos e inicio de la aplicación en la cábila elegida |
| `POST /api/demo/{org}/{yr}` | JSON con una acción entre `payment`, `sale`, `settings`, `product` y `enrol` |

La acción `settings` admite el atributo `logo`. Omitirlo conserva la imagen, una cadena vacía recupera el icono predefinido y una cadena Base64 válida reemplaza el icono. El servidor valida y normaliza la imagen antes de abrir la transacción. La tabla `demo_icon` guarda una versión por organización y el índice solo transmite su revisión. La migración 0002 se aplica sin regenerar las cuotas de la demo. Las referencias SVG a archivos del equipo y las imágenes incrustadas están deshabilitadas. El navegador recibe PNG.

Los identificadores numéricos de socio se pueden repetir en cábilas distintas. La clave de la cuota combina organización, ejercicio y grupo familiar. El QR contiene una referencia aleatoria del integrante. El servidor resuelve la familia dentro de la organización solicitada. Los importes se expresan en céntimos y los puntos son enteros.

Cada cobro o venta incluye un identificador de operación. Al recibir una repetición con el mismo contenido se devuelve éxito sin repetir sus efectos. Reutilizar la misma clave para otro contenido produce un error. Tanto la confirmación final de la cuota como la asignación del saldo ocurren en una transacción. En la venta se validan los artículos y se actualizan inventario, saldo y movimiento de forma conjunta. Cualquier error revierte la operación completa.

## Registro de socios y calendario

La migración 0007 añade `club` con la temporada activa de cada cábila. El primer arranque reconstruye en una transacción los datos de las temporadas que ya existían. El calendario inicial va de septiembre a agosto. Los periodos de pago existentes se mantienen. Cada organización tiene como máximo un borrador posterior al año activo. Solo la administración puede verlo. La apertura se confirma manualmente, incluso si termina el calendario previsto.

`demo_member` mantiene el identificador de socio y el QR. `roster` conserva la composición de cada cuota, el nombre, la condición de menor y el estado de cada integrante para ese ejercicio. Solo la administración recibe los correos de contacto de las familias. La baja inhabilita el carnet, bloquea nuevas operaciones con esa ficha y libera las reservas pendientes. No revoca otros roles que la cuenta pudiera tener. Al renovar, se vuelve a crear la cuota con el importe y los puntos previstos, sin saldo ni pagos. La estadística de cobros utiliza todas las cuotas del ejercicio, incluso si un integrante se da de baja.

La web lee el CSV o la primera hoja XLSX localmente. El servidor recibe los datos agrupados y valida de nuevo la familia, el importe y los puntos. La clave de importación combina referencia de familia, cábila y temporada. Al reutilizar esa clave falla el lote entero. Una referencia distinta representa otra cuota, por lo que conviene renovar las fichas anteriores antes de importar altas. La lista de solicitudes admite un envío pendiente por correo y temporada. La aprobación crea la ficha y la cuota, y el acceso requiere después una invitación personal.

La escritura bloquea la fila de la cábila antes de consultar el ejercicio activo. Las modificaciones administrativas de fichas y calendario comprueban la revisión leída. Una reserva se valida con el aforo y las inscripciones actuales en la misma transacción, incluso si dos clientes compiten por una plaza. Solo la administración recibe la lista de asistentes. Cada socio ve el contador, su inscripción y las de sus menores a cargo. El límite de plazas corresponde a reservas. Las entradas y el control físico del aforo corresponden a la fase 10.

### Cuentas supervisadas

La migración 0049 conserva la política de cada cábila en `minor_policy`. El valor 18 reserva las fichas al titular y los valores del 1 al 17 indican el mínimo declarado. Las cábilas existentes sin política mantienen las vinculaciones anteriores. La creación, edición y aceptación de nuevas vinculaciones de menores exige una política de supervisión, ficha activa, rol exclusivo `socio` y ausencia de permisos adicionales.

En `POST /api/club/{org}/{yr}`, `minor_policy` se reserva a administración. `approve_minor` y `withdraw_minor` requieren una sesión personal del adulto titular. El servidor verifica la cuenta y la composición de la familia en la temporada activa. La autorización se liga a las dos cuentas y a la ficha en `minor_approval`. Los años declarados se usan dentro de la solicitud y el registro de acceso conserva el umbral. La exportación personal incluye la aprobación vigente.

La vista `minor_hold` identifica los vínculos pendientes o restringidos. La consultan los permisos por petición, el selector de cábilas, la revisión de sesión y los destinatarios de campañas y recordatorios. Las cuentas supervisadas solo consultan la temporada activa en el espacio de trabajo. El detalle de movimientos se limita al socio. Las bajas, sustituciones, cambios de política y aperturas de temporada retiran la autorización bajo el bloqueo de la cábila. El cambio de QR elimina los códigos temporales y conserva los saldos. Los dispositivos sin conexión dependen de la actualización de su copia.

## Identidad y aislamiento

Las migraciones 0003 y 0004 añaden cuentas y permisos sin regenerar las tablas de demostración. Cada cuenta tiene un correo único. Cada pertenencia enlaza una cuenta con una sola cábila y, para un socio, con una ficha de esa cábila. El servidor obtiene los permisos de esa pertenencia en cada solicitud. Las operaciones de escritura comprueban los permisos dentro de la transacción.

| Rol | Acceso actual en la demo |
|---|---|
| Superadministrador | Alta inicial con segundo factor obligatorio. Crea, suspende y reactiva cábilas. Gestiona las que todavía no tienen administrador propio. |
| Administrador | Resumen, equipo, configuración, cuotas, catálogo, carnets y operaciones. |
| Socio | Cuota y movimientos familiares. QR propio y de menores a cargo del titular. El adulto puede abrir un pedido de cuota o de recarga autorizado por la cábila. |
| Cajero | Consultar las cuotas y registrar cobros. Este rol por sí solo no da acceso a los QR. |
| Camarero | Ver productos, leer el QR y cobrar en puntos. Sin listado de socios. |
| Control de acceso | Validar nombre, minoría de edad y estado de la cuota por QR. |
| Cocina | Consultar y actualizar comandas por zona y revisar disponibilidad y alérgenos. |
| Invitado | Comprar y recargar puntos, consultar el saldo y la carta, guardar o imprimir el QR y vincularlo a una cuenta. |

Se pueden combinar roles y delegar la edición de productos, los ajustes de la cábila y el alta de socios desde caja. Las sesiones de PIN están limitadas al terminal bloqueado y a los roles expresos de caja o barra. Los permisos adicionales y la administración quedan excluidos. La disponibilidad, los relevos y los fichajes se gestionan por temporada.

Las contraseñas y PIN se guardan mediante Argon2id y los secretos TOTP se cifran con ChaCha20-Poly1305. La cookie de sesión es opaca, HttpOnly y SameSite Strict. La sesión caduca tras 30 minutos sin actividad en la API o 12 horas en total. El servidor guarda resúmenes de los tokens de sesión, recuperación e invitación. Los enlaces de invitación llevan el secreto en el fragmento de la URL y se canjean una vez. Los cambios de cuenta se comunican a las otras pestañas del navegador sin enviar credenciales. Las páginas consultan periódicamente la vigencia de la sesión y los cambios de permisos.

El estado inicial, la salud de la API, los iconos y manifiestos son consultables sin sesión. Solo debe atender en la interfaz local de un equipo de confianza. La primera persona con acceso local puede completar el alta inicial. La demo no verifica correos externamente. El acceso con llaves está limitado al origen `http://localhost:3275` y requiere un navegador y autenticador compatibles.

## Superadministración

Las migraciones 0005 y 0006 separan los ajustes de plataforma de los datos de las temporadas. Cada alta crea una política de organización. La administración central dispone de acceso local durante el alta. La primera asignación de un administrador propio retira esa pertenencia central e invalida las invitaciones pendientes emitidas por la cuenta central. En instalaciones que venían de la fase 3 también se aplica al arrancar. La administración central sigue funcionando aunque se suspendan o deleguen todas las cábilas.

El servidor comprueba la pertenencia y la suspensión antes de servir los datos locales. Cada política tiene una versión que impide que una edición antigua sobrescriba cambios posteriores. Al suspender una organización se invalidan sus invitaciones, soporte y turnos de terminal. El estado de la sesión incorpora la versión de sus políticas. El servidor aplica las restricciones desde la siguiente solicitud aunque la pestaña aún muestre datos anteriores.

Los módulos regulan el acceso a caja, barra, carnets, cocina, invitados y control de acceso. El operador provisiona el comercio y los administradores habilitan cuotas y recargas según la [guía del servidor](produccion.md). En la demo se puede activar el [TPV de pruebas de Redsys o Stripe para cuotas](tpv.md). El servidor limita los métodos de cada temporada a los habilitados en la plataforma, protege la última opción disponible y conserva las preferencias locales. La cábila puede seguir contabilizando sus ingresos sin pagar una suscripción a Filà.

La cuenta central puede pedir un diagnóstico durante 24 horas. Otro usuario con administración en la entidad debe aprobarlo. Autoriza 30 minutos de lectura de parámetros y recuentos concretos. Se comprueba el identificador de solicitud en cada operación, se impide la autoaprobación y se invalida el acceso al retirar los permisos del aprobador. La auditoría registra el actor, la entidad, la fecha y la acción. La sesión de soporte no permite suplantar usuarios ni leer fichas, QR o movimientos.

La migración 0044 añade `support_request.operations` con valor inicial cero. Las autorizaciones anteriores y los clientes que omitan el permiso conservan el diagnóstico básico. Al renovar una solicitud vencida se reinicia el permiso. En `POST /api/platform/support/{org}`, la acción `overview` comprueba la pertenencia como administrador y registra la consulta local. La acción `inspect` vuelve a comprobar emisor, plazo, aprobador y rol. Solo incluye el estado de servicios si se autorizó expresamente. La consulta SQL de `platform/operations.rs` agrega doce categorías con un instante de referencia por consulta, restringe la temporada activa y separa los permisos de cobro del estado real del proveedor. La API no devuelve las filas subyacentes.

El monitor en memoria de `platform/monitor.rs` se comparte entre la API y las tareas programadas de Rust. Registra el inicio y fin, el último éxito y los contadores por tarea sin copiar errores, parámetros ni credenciales. En el canal externo solo se cuentan las consultas autenticadas para retirar trabajo. El estado se calcula al solicitar el panel de plataforma. El recuento de ventas utiliza los tickets vigentes de cada temporada activa y añade únicamente los canjes históricos que no tienen un ticket asociado.

El panel de estado agrupa los errores HTTP desde el último inicio y presenta los totales de la instalación sin listar personas. El cliente confirma la revisión de la temporada actual después de cargar los datos. El contador de revisiones avanza junto a los cambios de negocio. La aplicación distingue sesiones al día de sesiones pendientes, excluye las caducadas y elimina la confirmación al cerrar sesión. Una pestaña con datos antiguos no puede reducir una revisión ya confirmada. La cola de canjes aislados se describe en el apartado de red local. La replicación entre servidores independientes sigue pendiente.

### Copias y preparación del instalable

El ejecutable admite una ruta de datos independiente mediante `FILA_DATA_DIR`. El instalador de Mac mantiene los componentes en Aplicaciones y los datos en la carpeta de soporte del usuario. La actualización es manual. Consulta [la guía local](guia-local.md) para probar la aplicación desde el código fuente.

En SQLite, [VACUUM INTO](https://www.sqlite.org/lang_vacuum.html) genera una instantánea en el directorio privado de la instalación. La API comprueba la integridad y las claves foráneas, cifra el contenido con la clave local y lo guarda en un archivo `.fila`. El límite de 128 MiB corresponde al tamaño de la base antes del cifrado. El cliente solo puede elegir identificadores de copia. El servidor comprueba que la instantánea pertenezca a esta instalación. Se requiere la contraseña para restaurar a un archivo nuevo y se eliminan sesiones, códigos de recuperación, soporte e invitaciones de esa copia. El nuevo archivo tiene su propio identificador de instalación. El administrador del equipo debe proteger el directorio de datos, la clave y los archivos recuperados. La copia contiene datos de todas las cábilas y es independiente del permiso de diagnóstico. Esta función no está habilitada para PostgreSQL.

### Actualización del servidor Linux

El [instalador de producción](linux.md#actualizar-con-copia-cifrada) incluye un modo opcional para systemd. `desplegar.py` requiere ejecución aislada de Python como administrador y un bloqueo exclusivo en `/run`. Compara el enlace y el directorio de trabajo, el entorno activo y los valores declarados de perfil, base y origen. Las unidades locales deben coincidir con las plantillas de ambas versiones. No sobrescribe personalizaciones.

La marca persistente `/etc/fila-mantenimiento` cierra la entrada de Nginx. El lanzador Linux la comunica a la API, que deja disponible la ruta de salud y aplaza las tareas periódicas. El relé conserva la programación anterior y omite las ejecuciones en mantenimiento. La copia requiere parada. GNU tar y, si procede, [pg_dump](https://www.postgresql.org/docs/current/app-pgdump.html) envían sus flujos directamente a [age](https://github.com/FiloSottile/age). El volcado se ejecuta con el usuario del servicio y sin la URL en la línea de comandos. Las sumas SHA-256 cubren los ficheros cifrados. El manifiesto de versiones, motor y estado del temporizador queda en el directorio privado de la copia.

Únicamente una copia completa habilita la sustitución atómica del enlace. Si el primer arranque pudo iniciar migraciones, la recuperación requiere la intervención del operador y el conjunto consistente de clave, datos y versión. No se repiten cobros ni envíos desde el actualizador.

El [temporizador opcional](linux.md#programar-la-copia-completa) invoca la misma operación de copia con bloqueo exclusivo. En el formato 2, `indice.age` reúne las sumas del perfil cifrado, el volcado cifrado si existe y `version.json`. La huella que el operador guarda fuera del servidor es el SHA-256 de `SHA256SUMS`, que también incluye el índice cifrado. El cifrado del índice no sustituye la autenticación del origen.

En el perfil Linux estándar, el proceso de mantenimiento publica `intento.json` y `ultima.json` por sustitución atómica individual en `/var/lib/fila-respaldo`. La API solo muestra a superadministración los campos de los informes válidos de root, sin acceso a los archivos de copia. Los intentos fallidos no sustituyen el último resultado correcto. Los estados de creación, arranque y disponibilidad de la copia en el almacén son independientes.

La [recuperación](linux.md#recuperar-en-un-equipo-aislado) trabaja sin privilegios en un árbol privado y exige un destino nuevo. Acepta directorios y archivos regulares de las rutas previstas. Guarda permisos de referencia sin aplicarlos. SQLite se abre con esquema no confiable y consultas de solo lectura para comprobar integridad, relaciones y modo. El identificador se compara cuando se proporciona. La importación PostgreSQL solo se habilita con socket local explícito, huella e instancia. Crea una base distinta, restringe el acceso público antes de aceptar conexiones y evita usar la URL y credenciales del perfil recuperado.

### Archivo externo de copias completas

En el formato 3, `indice.age` incluye el contenido exacto del manifiesto de versión y las sumas del perfil cifrado, el posible volcado y el manifiesto. El índice y los datos se cifran con la misma clave pública durante la copia. La recuperación sigue admitiendo los formatos anteriores en local. El manifiesto de versión en claro se queda en el servidor cuando se envía la copia a S3.

El [operador de archivo](linux.md#archivar-copias-completas-en-s3) usa un bloqueo de proceso separado, una fecha de inicio explícita para la cola y un perfil de credenciales independiente de los servicios web. En el servidor, AWS CLI v2 se ejecuta con el usuario y el grupo dedicados `fila-s3`, sin grupos secundarios. El cliente recibe un bloque de 32 MiB como máximo, un perfil temporal de acceso restringido y la dirección HTTPS del almacenamiento. El envío no depende de la conexión de un usuario de la web.

Las claves de objeto tienen la forma `<prefijo>/v1/<huella>/<componente>/<número>`. Se comprueba tamaño y SHA-256 con [HeadObject](https://docs.aws.amazon.com/cli/latest/reference/s3api/head-object.html). La creación usa [If-None-Match](https://docs.aws.amazon.com/AmazonS3/latest/userguide/conditional-writes.html). La marca `completa.json` incluye tamaños y la lista de sumas. Se publica después de confirmar todos los bloques. La descarga exige la huella externa y una lista cerrada de nombres, limita espacio y número de bytes, comprueba los objetos y vuelve a calcular las sumas de cada componente antes de publicar el directorio. La identidad privada de age interviene en la recuperación aislada.

El recibo privado de cada lote registra la huella, la fecha y un resumen del destino. La API solo lee el informe reducido `externa.json` y lo asocia al último lote por huella exacta. Este estado histórico no implica que el proveedor conserve los objetos tras aplicar sus políticas de retención.

## Despliegue de prueba

Consulta [el procedimiento de distribución](distribucion.md) y [el informe de validación](validacion.md). Antes de usar datos reales quedan por revisar el aprovisionamiento inicial, la protección de los puestos, la conservación de datos y copias, la zona horaria por entidad, el acceso público, la carga concurrente y la recuperación ante pérdida del equipo. Las pruebas de integración locales utilizan datos ficticios.

## Recibos y movimientos bancarios

La migración 0008 conserva los cobros existentes como recibos confirmados. En los nuevos, el estado pendiente reserva el importe cobrable sin incrementar el pagado. Cada recibo conserva la regla de confirmación elegida al crearlo. Una devolución genera un apunte compensatorio y registra la política de recuperación. Los gastos se suman a la deuda y se excluyen al renovar. No se permite cerrar una temporada con recibos en curso.

La importación sigue el [formato de la Norma 43](https://docs.bankinter.com/stf/plataformas/empresas/gestion/ficheros/formatos_fichero/norma_43_castellano.pdf). El cliente lee UTF-8 o Windows-1252 y el servidor verifica registros de 80 caracteres, cuenta, divisa, totales y saldos. Se admiten extractos de hasta 1 MiB. La huella por cábila impide repetir un apunte y cada recibo admite una vinculación por signo. Un ingreso requiere importe y referencia únicos para la conciliación automática. Conviene revisar las coincidencias que el banco no identifique de forma inequívoca.

El XML de prueba usa adeudos recurrentes CORE en euros. Referencias de diseño y validación estructural en la [guía del EPC](https://www.europeanpaymentscouncil.eu/document-library/implementation-guidelines/sepa-direct-debit-core-customer-psp-implementation-1) y el [esquema pain.008.001.08](https://app.unpkg.com/sepa%402.0.0/files/schema/pain.008.001.08.xsd). El servidor cifra los datos sensibles de cuenta, las remesas y los conceptos de los movimientos bancarios. La exportación XML requiere administración y contiene los datos completos. La validación del esquema no comprueba su aceptación por una entidad financiera. Quedan pendientes el conector de envío, la validación con las pasarelas externas, la validación del mandato con el proveedor y los avisos bancarios del proveedor.

La migración 0020 copia las conciliaciones anteriores de `match_receipt` a `bank_allocation`. Un apunte puede vincularse a varios recibos y cada recibo admite una sola asignación por signo. `debit_snapshot` conserva la referencia de mandato y huella de la cuenta deudora al emitir cada remesa nueva. Los informes con datos de mandato o deudor que no pueden contrastarse en remesas antiguas se rechazan. La tabla `bank_incident` identifica cada incidencia por entidad, temporada y recibo. La [guía de intercambio bancario](bancos.md) describe la revisión, el tratamiento de duplicados y las variantes admitidas.

### Recepción programada de extractos

La migración 0040 añade `bank_inbox` por cábila, temporada y cuenta y `bank_delivery` para el resultado de cada entrega. En producción, el operador define `FILA_N43_DIR` en la API y administración habilita la recepción mediante `POST /api/billing/{org}/{yr}` con la acción `inbox`. Se exige revisión actual, cuenta de la cábila, permiso, temporada activa y motivo. Cada cambio rota el UUID de carpeta. La acción `check_inbox` adelanta una lectura siguiendo la misma autorización.

El proceso realiza una pasada cada minuto, con hasta ocho ficheros nuevos por cuenta. La lectura se ejecuta fuera de la transacción SQL. El directorio y sus hijos se abren mediante [descriptores relativos](https://docs.rs/rustix/latest/rustix/fs/fn.openat.html) y [sin seguir enlaces](https://docs.rs/rustix/latest/rustix/fs/struct.OFlags.html#associatedconstant.NOFOLLOW). Se limita el tamaño y se revisan de nuevo los metadatos después de leer. El nombre del fichero forma parte de una huella de metadatos. El historial conserva esa huella, la suma SHA-256 del contenido, la modalidad, la hora, los contadores y el motivo de un rechazo. La carpeta de entrega conserva los originales. Las copias de la base de datos no incluyen estos ficheros.

Tras bloquear la cábila, Filà vuelve a comprobar la suspensión, el entorno, el canal, la modalidad y la temporada. Un fichero válido se importa como una unidad con su auditoría. Un error de validación revierte los apuntes y sus efectos mediante un punto de guardado y deja constancia del rechazo. Un fallo de base de datos aborta el fichero completo para su reintento. Los reenvíos con la misma suma se reconocen por cuenta y temporada. Los periodos solapados utilizan el identificador de apunte del importador común.

La modalidad `read` conserva los apuntes sin aplicarlos. En `credits`, la asociación positiva requiere presentación documentada y coincidencia de referencia individual, cuenta, día e importe. La detección de ambigüedad incluye el extracto entrante y los conceptos aún pendientes de esa cuenta. Las devoluciones y los abonos agrupados siguen bajo revisión. La interfaz XML mantiene el paso de aprobación vinculado a la sesión.

## Monederos y carnets

La migración 0009 conserva el saldo de cuota en `demo_fee`. Las reservas de `purse_person` son parte de ese saldo. Nunca se suman dos veces. Las compras y los envíos se contabilizan aparte en lotes personales. Las operaciones de barra, las salidas de stock, el detalle de los lotes consumidos y el movimiento de cuota se confirman en la misma transacción. Las transferencias requieren contrapartida y vuelven a comprobar las reglas al aceptarse. Los lotes conservan origen y vencimiento. Los topes diarios se calculan en UTC y los importes se expresan en céntimos. La modalidad sin caducidad mantiene los puntos hasta el cierre de la temporada. La renovación comienza sin saldo.

`POST /api/wallet/{org}/{yr}` exige la revisión y los permisos del ámbito activo. La generación de QR temporal añade el número de socio a esa ruta y guarda una huella con caducidad. El terminal y el control de acceso comparten la comprobación de credenciales. La fotografía se normaliza y cifra y el PIN se guarda mediante Argon2. Los pagos de barra conservan una huella de la operación sin el PIN.

`POST /passes` verifica el origen y pide a Rust la ficha mediante `POST /api/pass/{org}/{yr}/{member}`. La sesión debe ser válida y la persona debe poder ver el QR. Las claves de emisor se configuran en el proceso web. Se comprueban localmente la estructura y la firma de prueba de ambos formatos. Falta validar la cadena del emisor y los dispositivos. Para ejecutar la batería web completa se requieren OpenSSL, zip y unzip.

## Inventario y proveedores

La migración 0010 separa la configuración y los lotes por organización, temporada y módulo en `season_document`. Los ajustes pasan por `POST /api/inventory/{org}/{yr}` y requieren rol de catálogo, revisión de datos y bloqueo de la cábila. Los proveedores, pedidos y documentos requieren administración. Los adjuntos cifrados se descargan mediante una solicitud autorizada por identificador. El proceso de lectura de texto usa la entrada estándar y libera la conexión de base de datos antes de invocar el auxiliar local.

Cada movimiento tiene una fila de `warehouse_event`, con ubicación, cantidades, lotes afectados y operación de origen. Las ventas agrupan todos los ingredientes repetidos antes de descontarlos, se consumen primero los que caducan antes y se comprueba la edad también para recetas. La escritura comparte la transacción con el monedero. El precio y el coste del último envase se expresan en céntimos. La comparación de precios normaliza el tamaño del envase y excluye impuestos y transporte. El margen mostrado es el precio de venta menos el coste de sus ingredientes.

La migración 0052 incorpora `supply_activity` por organización, temporada, pedido y operación. Guarda el detalle cifrado de las recepciones, ajustes, adjuntos y cancelaciones con la revisión de la cábila. Un índice único parcial bloquea repeticiones de albarán y lote o de referencia de liquidación dentro del pedido. En clientes antiguos sin referencia se conserva el control de revisión. Una colisión revierte también el movimiento de almacén. Administración obtiene la secuencia mediante `POST /api/inventory/{org}/{yr}/{pedido}` con `{"history":true}`. Los identificadores de pedido y entrada acompañan al lote en traspasos y anulaciones. Se ocultan en las respuestas de catálogo sin permiso de administración.

El valor acumulado de las entregas se calcula en céntimos, repartiendo proporcionalmente el importe sin fianza y la fianza por separado. La deuda se reduce por los abonos, los pagos y los sobrantes. El reintegro del proveedor disminuye el pago neto sin mover el stock. El diario sincroniza diferencias entre 600/400 y 400/572. El pedido anterior a la migración conserva sus importes y solo puede devolver de partidas sin vínculo. Las compras nuevas asignan lote de origen incluso si la etiqueta del proveedor se deja vacía.

La carga de catálogos anteriores crea lotes iniciales sin fecha de caducidad en la ubicación principal. Al renovar el catálogo se conservan las recetas, proveedores y ubicaciones. Los pedidos y movimientos permanecen en su temporada y el nuevo inventario comienza vacío.

## Terminal, cajas y cocina

La migración 0011 añade cajas, tickets con las líneas y precios aplicados, fotografías y comandas por zona. Los parámetros de venta se guardan por cábila, temporada y destino. La resolución sigue el orden de ubicación con evento, evento, ubicación y regla general. La equivalencia de un producto prevalece sobre su categoría. Los importes se expresan en céntimos. En la modalidad proporcional, para una unidad de precio en puntos P y precio en céntimos C, aplicar A puntos deja C × (P − A) / P céntimos antes de redondear. Cuando hay varias unidades se cubren primero las unidades completas.

La acción de venta de `POST /api/demo/{org}/{yr}` verifica el importe esperado por el cliente, el QR, las restricciones de consumo, el estado de la caja y la capacidad de cocina. Los cobros inmediatos actualizan stock, puntos, ticket y comanda en una sola transacción. El pedido móvil se vincula a la ficha de la sesión. La demostración utiliza la confirmación simulada de tarjeta.

La migración 0032 asocia la autorización de los canales de [pedidos por TPV](produccion.md#pedidos-por-tpv) a la versión del comercio y la temporada. La operación inicial reserva las existencias, los puntos y la capacidad de cocina junto a la cesta valorada por el servidor. El QR de barra lleva en el fragmento una autorización aleatoria para un pedido. La aplicación la retira de la URL y usa `POST /api/pedido` para consultar el estado o solicitar la sesión de Stripe. La base guarda la autorización cifrada para reanudar el pago y elimina la copia al cerrar la reserva. Se retiene la huella para consultas de estado de duración limitada.

La notificación firmada vuelve a consultar la reserva bajo el bloqueo de la cábila. Si está vigente y el cobro se aprueba, genera el ticket y las comandas en la misma transacción. En caso de rechazo, cierre o caducidad, la operación de compensación repone los lotes originales. Las respuestas contradictorias y los cobros tardíos quedan en revisión. La devolución compensa los puntos en sus lotes originales y permite decidir si se recuperan los ingredientes. La aplicación conserva el ticket original con el motivo de la operación.

La migración 0042 añade el permiso de cobro presencial y las tablas `sale_reader` y `reader_event`. El permiso empieza desactivado. Los índices parciales reservan el lector para un único pedido activo y vinculan cada pago a un único pedido. El identificador de la ubicación determina el lector en el archivo privado del comercio. La interfaz solo recibe su nombre. Ni la URL de pago ni la clave de consulta de un QR habilitan el envío al dispositivo.

La acción `reader` de `POST /api/pedido` exige sesión y separa envío, consulta y cancelación. Una reserva de operación de 75 segundos evita envíos simultáneos sin mantener abierta una transacción durante las llamadas HTTPS. La creación del pago usa una [clave de idempotencia](https://docs.stripe.com/api/idempotent_requests) estable. Antes del envío se vuelven a comprobar los permisos y se persisten la referencia del pago y el número de intento. Los reintentos de presentación usan el mismo pago.

Los eventos firmados y la consulta al proveedor comprueban comercio, referencia, modalidad presencial, moneda e importe antes de pasar por la transacción de cierre. La caducidad automática omite operaciones en curso y pagos vinculados. Un pago confirmado fuera de plazo libera la reserva y queda en revisión. El operador debe [resolver el cobro pendiente](produccion.md#datáfonos-stripe-terminal) antes de cerrar manualmente.

`POST /api/pos/{org}/{yr}` administra la caja y los cambios de estado de la cocina. Las transiciones de una zona se registran con usuario y hora. La consulta pública `GET /api/board/{org}` solo devuelve número y estado agregado. El modo de cocina oculta los importes de los tickets. No se puede cerrar una temporada con una caja abierta o una comanda pendiente.

### Efectivo de otros módulos

La migración 0048 incorpora `till_cash`. La acción `integration` de `POST /api/pos/{org}/{yr}` guarda `integrated` en la configuración de temporada. Su valor inicial es falso. Al activarla, la cuota, la recarga de socio o invitado y la entrada de pago en efectivo requieren `till` con el identificador de una apertura. Se comprueban cábila, temporada, titular o administrador, turno de caja, ubicación y evento cuando corresponda.

El cobro y su apunte se escriben en la misma transacción bajo el bloqueo de la cábila. La clave combina cábila, temporada, concepto, documento y sentido. Para cuota se usa la referencia del recibo, para recargas la operación de puntos o movimiento de invitado y para entradas el identificador de la entrada. La confirmación posterior de un recibo conserva el apunte inicial. La devolución de cuota o la anulación de entrada sin uso toma el importe del asiento positivo y crea una salida en una apertura vigente. Una operación anterior sin apunte queda fuera del arqueo.

El resumen por apertura y el cierre usan la misma agrupación de importes firmados y tickets de barra en efectivo vigentes. Las cajas cerradas mantienen el total previsto guardado. La consulta limita las referencias de recibos y entradas con devolución pendiente de registrar a administración. El diario conserva sus fuentes originales para evitar duplicidades.

## Invitados y acceso por evento

La migración 0012 incorpora monederos de invitado, movimientos, compras web, entradas y accesos. Las claves de presentación son aleatorias. Se localizan por huella y se cifran para su recuperación autorizada. El enlace de recarga lleva el secreto en el fragmento y se trata como un título al portador. El contacto opcional se cifra. El registro de edad guarda el resultado y la hora. El terminal móvil exige un monedero vinculado a la propia cuenta y no puede dar por hecha una comprobación presencial.

La compra pública de demostración en `/api/visitor/{org}` exige habilitar invitados y TPV y deduplica la clave de petición. En producción esa ruta solo permite la consulta. La compra se crea en `/api/topups/{org}` y se acredita tras la confirmación firmada. El resto de acciones de caja y puerta usa `/api/visitors/{org}/{yr}` y la revisión de la cábila. Un QR de entrada y un monedero son credenciales distintas. La validación en puerta registra el paso y comprueba horario, aforo y reutilización en una misma transacción. Los cajeros pueden imprimir por navegador o exportar el trabajo de ticket ESC/POS con los dos QR.

## Identidades externas

`POST /api/auth/identity` tramita el inicio, el retorno, la confirmación y la retirada de una identidad. La migración 0028 añade `linked_identity` y la marca del proveedor en la sesión. La clave lógica se obtiene a partir del proveedor, cliente y sujeto verificado. Existen restricciones de unicidad por proveedor y sujeto y por cuenta y proveedor. No se asignan permisos ni se vinculan perfiles por coincidencia de correo.

El navegador guarda una referencia aleatoria en la sesión de la pestaña. La API cifra el estado de la autorización en `auth_flow`, exige el mismo navegador y utiliza un nonce por solicitud. La autorización de [Google](https://developers.google.com/identity/openid-connect/openid-connect) usa PKCE S256 y el alcance `openid`. [Apple](https://appleid.apple.com/.well-known/openid-configuration) devuelve el código mediante la ruta propia sin solicitar correo ni nombre. La API genera el secreto de cliente de corta duración con la clave de Sign in with Apple.

La API intercambia el código por HTTPS sin redirecciones y obtiene las claves públicas de la dirección fija del proveedor. Se comprueban firma, emisor, audiencia, cliente, tiempo y nonce. El acceso se confirma en Filà con un permiso de un solo uso vinculado a la cuenta y a la configuración vigente. La sesión nueva y el uso del segundo factor comparten transacción. Los tokens del proveedor no se guardan. La retirada de la identidad sigue disponible aunque se quite la configuración del proveedor.

## Acceso e invitaciones por correo

La migración 0027 añade la activación individual en `account.mail_access`, el origen de la sesión en `access_session.via_mail` y la referencia de aceptación en `invitation.provider_ref`. Con el servidor configurado, `POST /api/auth/mail` permite iniciar y confirmar la activación, deshabilitarla y solicitar o completar el acceso. La activación exige contraseña, confirmación en el mismo contexto de sesión y el segundo factor si existe. El acceso mediante enlace solicita la dirección original. El código queda vinculado al identificador aleatorio entregado al navegador solicitante.

Los retos se guardan en `auth_flow` durante diez minutos con resúmenes de los secretos. Solo se conserva en memoria el texto del correo que se va a enviar. La solicitud pública devuelve un identificador aleatorio antes de conocer el resultado del envío. La confirmación bloquea la cuenta, comprueba los intentos y el método configurado y consume el reto, el segundo factor y la nueva sesión en una única transacción. Los cambios de contraseña y la activación de segundo factor invalidan los retos pendientes. La restauración elimina los retos y las sesiones. El navegador retira el fragmento de acceso al leerlo. Estas medidas siguen las recomendaciones de [OWASP sobre identificadores de un solo uso](https://cheatsheetseries.owasp.org/cheatsheets/Forgot_Password_Cheat_Sheet.html).

`POST /api/invitations/{org}/send` requiere la invitación original, su creador con permisos vigentes de administración y un remitente de la entidad. La API solo acepta el código de invitación, nunca un destinatario o URL propuestos por el cliente. Se usa una clave de idempotencia por invitación. La clave de envío de acceso se limita al servidor y se excluye del entorno del lector de documentos. El [despliegue de producción](produccion.md#acceso-e-invitaciones-por-correo) explica cómo separar estas funciones del envío de campañas.

## Identidad por cábila

La migración 0025 añade `org_policy.brand_kit` con un objeto JSON inicial vacío. Rust completa los valores predeterminados y comprueba la edición bajo el bloqueo de la cábila. El cambio de textos y estilos usa la transacción y el permiso de configuración existentes. Los valores visuales se eligen de listas cerradas, los colores usan seis dígitos hexadecimales y los textos se limitan a una línea. La tienda solo recibe el color, la ruta del icono, la tipografía, el fondo, la bienvenida y el pie de ticket.

Los documentos se generan con el diseño vigente. El relé añade la firma a las entregas de correo al recogerlas. La solicitud de Wallet toma el color de carnet o el principal y utiliza el título junto a la identidad del emisor. Los dominios de entrada opcionales redirigen al origen público de la instalación. La aplicación mantiene una única autoridad para sesiones, llaves y pagos.

## Adeudos SEPA en Checkout

La migración 0045 separa en `sepa_access` la aprobación de cada temporada, vinculada a la versión inmutable del comercio, y en `stripe_debit` el resultado del proveedor. El campo privado `config.sepa` solo se admite en `stripe-live`. La regla de domiciliación queda fijada en el recibo. El canal `stripe_live_sepa` exige un socio mayor de edad con cartera activa y su propia ficha. Los abonos, ventas y remesas utilizan otros canales.

El servidor comprueba la firma del destino, el entorno, la sesión exacta, el pedido, el método y el importe en euros. Guarda una huella del identificador de pago ligada al destino, sin el cuerpo del aviso ni datos bancarios. Los avisos de disputa que se adelanten a la identificación de una sesión compatible se retienen en `stripe_debit_notice` un máximo de 90 días. El procesamiento se serializa con los demás movimientos de la entidad. Los identificadores de evento y la fase del pedido evitan la doble contabilización. Una confirmación tardía tras una devolución no vuelve a entregar puntos. Un resultado contradictorio o de una temporada cerrada pasa a revisión. El [procedimiento de administración](produccion.md#domiciliación-sepa-con-stripe) describe las activaciones, la espera y las devoluciones.

## Pedidos de recarga

La migración 0024 separa la venta de puntos de `receipt` y de los pagos de cuota. `topup_access` vincula los permisos de venta a una cábila, al ejercicio activo y a la versión inmutable del comercio. El campo privado `config.topups` autoriza al operador a ofrecer esta posibilidad. Su valor por omisión es falso. La activación o sustitución de un TPV borra los permisos de recarga anteriores.

Los pedidos de `POST /api/topups/{org}` admiten las acciones `guest`, `member`, `status` y `stripe`. En una solicitud de compra se vincula la huella de la clave privada del navegador al contenido de la solicitud. Una repetición con el mismo contenido recupera el estado del pedido. El servidor calcula los puntos, el precio de los paquetes y sus límites. Una recarga abierta reserva capacidad para evitar que un cobro simultáneo en caja rebase los límites. Los pedidos de invitado se recuperan mediante una clave privada en el fragmento del enlace. El navegador la envía en el cuerpo de la solicitud. La consulta del pedido de un socio requiere la sesión de su comprador y sus permisos.

Las referencias de recarga poseen once caracteres y las de cuota doce. Redsys identifica la operación con la URL única del pedido. Stripe usa el identificador de versión del comercio y la sesión cifrada guardada en `topup_stripe`. El servidor no retiene bloqueos de base de datos durante la llamada a Checkout. Una autorización firmada se resuelve bajo el bloqueo de la cábila. La acreditación y el movimiento contable de origen se guardan en la misma transacción. En caso de firma inválida, incoherencia de importe o discrepancia de comercio, se rechaza la notificación. Las respuestas tardías o contradictorias pasan a revisión, sin segunda acreditación.

La referencia de pago y los puntos acreditados quedan ligados al diario del invitado o a los lotes de compra y promoción del socio. El importe de las cuotas se mantiene separado. Un cambio de ejercicio exige resolver los pedidos abiertos o en revisión. Las operaciones de cierre manual registran el motivo, sin ordenar devoluciones al proveedor.

## Permisos por horario

La migración 0013 añade el cuadrante, las limitaciones de rol y la disponibilidad. El horario se guarda en segundos Unix. Las fechas de temporada y evento se validan en la zona del servidor. `POST /api/shifts/{org}/{yr}` serializa los cambios por revisión. Una vacante o un relevo tiene una candidatura a la vez. Aceptarla requiere administración y vuelve a comprobar la disponibilidad de quien se incorpora. Los invitados sin otra función y las fichas de menor no participan en turnos.

Cada consulta de permisos evalúa la temporada activa y el intervalo de comienzo incluido y fin excluido. No depende de una tarea periódica. Una salida anticipada retira el acceso temporal. El horario de caja o barra no condiciona la configuración de administración. La venta en barra comprueba ubicación y evento, la apertura y cierre de caja comprueban ubicación y el registro en puerta comprueba el evento. Al quitar a una persona del equipo se cancelan sus asignaciones vigentes y se cierran los fichajes. Los voluntarios ven sus propios horarios y las plazas abiertas sin los nombres de otras personas. Los avisos del calendario son internos.

## Diario y tesorería

La migración 0053 relaciona cada solicitud con su asiento mediante `expense_claim`. La vista `expense_progress` reúne pago neto, aprobación y rectificaciones en SQLite y PostgreSQL. Un asiento con origen `claim` carga 6291 al aprobar y abona la cuenta de reembolsos pendientes, creada en la primera aprobación. La migración conserva la fecha de solicitud original y el diario registra el gasto en el momento de la aprobación. Los pagos con origen `payout` reducen esa deuda contra 570 o 572. El integrador de documentos operativos solo interpreta orígenes con dos cuentas separadas por una barra. Las solicitudes históricas aprobadas conservan el asiento directo de banco y las manuales de la cuenta 6291 quedan fuera de las solicitudes.

La operación escribe el asiento y el movimiento con su signo en `expense_payment` dentro de la misma transacción de la revisión de cábila. La referencia se cifra y su huella evita duplicados por temporada. Los pagos de caja integrada llevan la apertura que entrega el dinero. Una rectificación registra otra fila de signo opuesto y referencia el asiento original. El desglose de caja suma esos movimientos sin nombres, referencias ni justificantes y mantiene el saldo fijado al cerrar. La lectura del PDF o foto usa `POST /api/finance/{org}/{yr}/{id}`, exige autoría o administración y queda auditada. El fichero cifrado se excluye del resumen de sesión y de la exportación personal. La exportación recoge solicitudes y pagos propios sin las referencias privadas de administración.

La migración 0014 añade asientos y cierres. Cada asiento tiene una cuenta de debe y otra de haber con el mismo importe positivo en céntimos. La presentación simplificada utiliza el mismo diario. Cada rectificación manual tiene un enlace único al asiento original. La aprobación de reembolsos requiere un administrador distinto del solicitante. El cierre conserva cuentas, importes e identificadores de los asientos. El registro de auditoría y el motivo de reapertura se conservan.

La integración calcula diferencias agrupadas por pareja de cuentas frente a la operativa neta. Los recibos pendientes, las ventas anuladas y las entradas revocadas quedan fuera. Los importes de consumo en puntos no se suman de nuevo a las recargas. Una devolución posterior produce una diferencia de signo contrario. Los albaranes recibidos generan deuda por la compra neta de devoluciones y abonos. Se supone que sus pagos se hacen por banco. Se agrupan TPV y domiciliaciones en banco y el efectivo en caja. Los saldos de extractos y arqueos se muestran como referencias independientes. No se contabilizan automáticamente como otro ingreso.

La clasificación de cuentas es orientativa para la demo. No incluye liquidaciones tributarias ni presentación de libros oficiales.

## Comunicaciones y consentimiento

La migración 0015 crea preferencias por pertenencia, campañas por temporada y entregas únicas. La tarea del servidor revisa cada 30 segundos las campañas activas y calcula la audiencia al ejecutarlas. Una regla automática vuelve a evaluar altas y cambios. Cada entrega se deduplica por campaña, usuario y canal. Las preferencias se vuelven a comprobar al retirar trabajos de la cola. Las acciones quedan en auditoría y el número de teléfono se cifra. El sondeo de mensajes no prolonga una sesión inactiva y se excluye de terminales compartidos.

La migración 0054 añade el evento de la campaña, el resumen de alcance inicial y el historial de elecciones personales de canal. La acción `preview_campaign` usa las mismas reglas de selección y autorización que `publish`, y revierte su transacción. La interfaz devuelve al publicar una huella de la selección, el mensaje, las rutas y los destinatarios ordenados. Se rechaza una confirmación obsoleta. La API sigue admitiendo clientes anteriores que publican sin vista previa. El cálculo previo es orientativo en campañas programadas y automáticas. El primer reparto guarda solo contadores en `campaign_reach`. El listado agrupa por campaña las cuentas distintas y las que tienen lectura registrada, sin sumar una persona por canal.

Las vistas `event_audience` y `message_event_scope` consultan reservas, entradas con titular y turnos dentro de la cábila y temporada. La comprobación de existencia evita duplicados. Se excluyen eventos cancelados y entradas revocadas o con devolución pendiente. `message_current` permite comprobar la elegibilidad del evento justo antes de entregar un trabajo o servir un aviso de Apple Wallet. La retirada de un permiso y el cambio de teléfono bloquean el reintento pendiente de un aviso ya cedido al trabajador. El historial `channel_choice` conserva la revisión y los canales elegidos sin datos del teléfono. La supresión de contacto externo retira ese historial.

La migración 0046 añade [recordatorios recurrentes](produccion.md#recordatorios-por-temporada). Cada regla se activa por cábila y temporada, mientras que las exclusiones personales se aplican por pertenencia. El programador adquiere el bloqueo de la cábila y reserva la revisión de cada regla durante cinco minutos. Usa el cálculo de plazos del libro de cobros, el reparto del monedero o las asignaciones del cuadrante. La vista previa calcula los destinatarios y revierte su transacción.

La clave de `reminder_hit` combina cábila, temporada, tipo, cuenta y una huella de la ocurrencia. El vencimiento identifica la fecha efectiva del primer plazo descubierto. La caducidad se agrupa por socio y último día de uso. El turno incluye el identificador de la asignación y su hora de inicio. Guardar la regla genera otra versión de campaña y conserva las ocurrencias anteriores. La campaña, la marca de la ocurrencia y sus entregas se crean juntas. Los mensajes internos y web sin leer se retiran al desaparecer la condición. El trabajador de Resend y Web Push vuelve a evaluar el destinatario antes de conceder cada envío. Los recordatorios y el estado de las preferencias se incluyen en la exportación personal.

La migración 0026 distingue el correo directo por el campo `campaign.sender`. La cadena vacía conserva la ruta de relé de las campañas anteriores. En una instalación de producción la API consulta los remitentes autorizados de `FILA_RESEND_SENDERS` y exige que el administrador haya elegido ese remitente en la campaña. El trabajador es el único que recibe `FILA_RESEND_KEY`. Los dos tipos de envío comparten la cola y se reservan por separado. Las reservas directas vuelven a consultar preferencias, pertenencia, temporada y estado de la ficha.

Para Resend, el trabajador usa una clave de idempotencia por entrega y la API conserva un resumen de la petición. Un cambio de destinatario, firma o remitente durante el reintento lleva el mensaje a revisión. Las respuestas se vinculan al intento y a la entrega. La API utiliza `mail_pause` para conservar las pausas de la cuenta entre ejecuciones. Los reintentos se interrumpen tras 12 reservas o 23 horas. La referencia de aceptación y el cierre de una incidencia son estados diferentes. El cierre exige permiso de administración y queda registrado sin iniciar otro envío.

La migración 0029 separa la ruta de SMS y WhatsApp por comunicado y conserva el relé para registros anteriores. El identificador de ruta depende de cuenta, remitente, prefijos y, para WhatsApp, plantilla. La cola de teléfono exige el permiso del destinatario, la temporada activa y la autorización del administrador. Un cambio de teléfono retira entregas en cola. Solo `scripts/twilio.mjs` necesita las claves de Twilio. El proceso de envío reserva la entrega antes de enviar el formulario a la API de mensajes. Si expira la reserva, registra una incidencia en lugar de repetir el cargo. Las consultas de estado recuperan el identificador de proveedor y la cuenta originales sin pedir el teléfono. El número de consulta y la reserva de respuesta descartan respuestas duplicadas o atrasadas. Los datos brutos del proveedor se descartan.

La migración 0033 separa la entrega web en el buzón y los trabajos por dispositivo. La dirección del navegador y las claves de la suscripción se conservan cifradas. Una misma cuenta puede asociar sus dispositivos a varias cábilas. Cada asociación define si el usuario permite vistas previas en la pantalla bloqueada. Para cada entrega nueva se crean trabajos únicamente para los dispositivos vinculados. El proceso de envío revisa los permisos antes de solicitar el aviso cifrado a un servicio de navegador admitido. Las reservas caducan y las respuestas se asocian al intento. El trabajador del navegador `fila-push.js` escucha los avisos y abre el buzón sin guardar respuestas HTTP en caché.

La migración 0034 vincula el permiso de envío directo de Google Wallet a la cuenta, la cábila, la clase y la huella del QR. El agente de comunicaciones usa la cuenta de servicio para consultar el objeto individual y compararlo con la huella que se autorizó. El envío se limita a ese pase y comprueba la capacidad de su historial. Tanto la entrega aceptada como la publicación incierta ocupan un lugar en el límite de notificaciones. Una respuesta incierta requiere revisión. El canal `wallet` conserva la integración por relé y `google_wallet` identifica la publicación directa.

El agente opcional `scripts/channels.mjs` procesa hasta cien trabajos por ejecución. Para la vía de relé HTTPS sigue el contrato original. Usa `FILA_RELAY_KEY` de al menos 32 caracteres compartida localmente con la API y dos variables privadas del agente, `FILA_RELAY_URL` y `FILA_RELAY_TOKEN`. La URL será la de un relé HTTPS del operador. El agente envía JSON con los campos `id, org, channel, to, title, body` y cabecera `Idempotency-Key`. Para pases, el destino es la referencia de cábila y socio. El operador debe vincularla al pase real y adaptar cada canal a su proveedor. Una reserva caduca en dos minutos, un error explícito permite un reintento tras cinco minutos y una respuesta HTTP de éxito representa aceptación por el relé. El proveedor debe deduplicar por identificador. No se conectó un relé real ni se verificó la entrega a dispositivos. No se debe configurar con destinatarios reales en la demo.

## LAN, trabajo aislado y equipos

La API y Next siguen en la interfaz de bucle local. El proxy opcional `node scripts/lan.mjs` admite una dirección IPv4 local o privada en `FILA_LAN_IP`, el origen exacto `https://nombre:puerto` en `FILA_LAN_ORIGIN`, la clave del servidor en `FILA_LAN_KEY` y la cadena de certificados en `FILA_LAN_CERT`. Configura también el origen en Rust. Usa un certificado de confianza para los equipos y crea la primera cuenta local antes de abrir acceso en la LAN. El proxy valida anfitrión y origen, limita las cabeceras enviadas a la web, añade Secure a las cookies y excluye el relé. No publiques la demo en Internet. Las passkeys locales están vinculadas a la identidad del sitio original.

La migración 0016 asocia las reservas y los tickets sincronizados a la cábila, temporada, cuenta, navegador, ubicación y evento. El navegador mantiene un registro por UUID con cesta, puntos esperados y huella del QR en su almacenamiento local. No conserva el QR en claro ni el PIN en la cola. Utiliza dispositivos controlados y protege su perfil. Las operaciones sin conexión no tienen confirmación definitiva. La cuota y los lotes se debitan al reservar. Al sincronizar se libera la reserva y se ejecuta la venta en una misma transacción, con los controles de permisos, QR, restricciones, precio y existencias del servidor. Si falla, se conserva la reserva y la cesta permanece en el dispositivo. Las reservas abiertas y las incidencias pendientes impiden cerrar la temporada. La repetición de una venta ya confirmada recupera el número de ticket si coincide su contenido.

La migración 0039 incorpora las incidencias de conciliación. La acción `reconcile` de `POST /api/offline/{org}/{yr}` acepta entre 1 y 25 ventas del mismo dispositivo y operador. Bloquea la fila de la cábila y evalúa cada venta con la situación actual. Admite una revisión inicial antigua para esta operación. Las modificaciones de políticas, las reservas y el cierre administrativo mantienen el control de revisión habitual.

Cada cesta tiene un punto de guardado SQL. Un conflicto de negocio revierte solo ese canje antes de registrar la incidencia. Un fallo de base de datos aborta el lote. El registro conserva las cantidades, el importe en puntos, los intentos, el motivo y el resumen del contenido, sin guardar el QR ni la huella de cobro. El operador ve sus incidencias y administración puede resolverlas mediante `resolve`. La respuesta distingue los tickets nuevos y recuperados, los conflictos, las entradas inválidas y los cierres sin venta. El navegador exige la correspondencia de todos los identificadores antes de retirar una cesta confirmada o cerrada.

Las nuevas ventas incluyen el precio en puntos por artículo y la hora declarada por el dispositivo. Se utiliza el reloj del servidor para el límite de riesgo, los turnos y los eventos. Con una política habilitada, el terminal de barra recibe en memoria una lista de huellas de admisión con un valor aleatorio por lectura distinto de la prueba de canje. El navegador protege las escrituras locales entre pestañas mediante Web Locks cuando está disponible.

El límite de riesgo se verifica al guardar y en el servidor al sincronizar. Dos navegadores aislados pueden superar la previsión conjunta y generar incidencias. No existe replicación entre dos bases independientes. La LAN comparte una sola autoridad de saldo. La cola persiste al cerrar la página. La aplicación completa se carga con conexión. La ruta de barra se puede preparar por separado. El agente Rust acepta un JSON local de hasta 64 KiB, genera datos ESC/POS y separa el destino físico del contenido del trabajo.

### Impresión desde la barra

La migración 0041 separa el registro de equipos y la cola en `print_device` y `print_job`. El operador habilita la función mediante `FILA_EQUIPOS=1` en el servidor local con origen HTTPS. El alta desde `/api/devices/{org}/{yr}` requiere administración. La API entrega una credencial por equipo una sola vez y guarda su huella. Las peticiones del [agente local](produccion.md#impresión-directa-con-el-agente-local) a `POST /api/device` utilizan [Authorization Bearer](https://www.rfc-editor.org/rfc/rfc6750.html#section-2.1) por HTTPS, sin cookies. El [cliente HTTP](https://docs.rs/reqwest/latest/reqwest/struct.ClientBuilder.html) excluye redirecciones y proxies. El servidor solo elige el documento. La salida física y las capacidades se limitan localmente.

La venta y sus referencias automáticas se escriben en la misma transacción. Las solicitudes manuales comprueban permisos, turno, ubicación, temporada, documento y clave de petición. Cada agente recoge trabajos de su propia cola. Al conceder el trabajo se comprueban otra vez la temporada activa, la suspensión de la cábila, la credencial y el documento. Los QR privados se reconstruyen con la clave de la instalación. La cola conserva referencias internas durante siete días y por separado se registra la operación administrativa.

La transición de pendiente a recogido termina antes de contestar al agente. El agente puede repetir la confirmación final sin repetir la escritura. Un corte deja el resultado incierto. Una segunda emisión requiere petición expresa. La cancelación de trabajos pendientes y la retirada del equipo se ordenan con la entrega mediante la fila de la cábila. El canal remoto carece de órdenes de apertura de cajón.

### Reapertura de una barra

La acción `prepare` de `POST /api/offline/{org}/{yr}` exige la revisión vigente, el operador de la sesión, la temporada activa, una política habilitada, permiso de camarero y puntos admitidos en esa barra. Filà registra la preparación en auditoría. El plazo se recorta al final del turno que confiere permiso, del evento o de la temporada y se limita a cuatro horas. Si va a cambiar el desfase horario del servidor, también se limita a ese cambio.

La vista de la barra contiene productos sin alcohol, alérgenos, precios, disponibilidad, límite y consumo reciente de riesgo o reservas del dispositivo. Las huellas de admisión llevan un valor aleatorio propio de esa vista. En modo reserva solo se incluyen los carnets con una reserva local vigente. Se omiten el identificador de socio, el QR original y la prueba de canje. La cola usa el mismo formato y el mismo bloqueo de navegador en ambas pantallas. La lectura del carnet sigue siendo necesaria para construir la prueba de canje.

El navegador deriva una clave local mediante [Web Crypto](https://developer.mozilla.org/en-US/docs/Web/API/SubtleCrypto/deriveKey) con PBKDF2 y SHA-256, [600 000 iteraciones](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html#pbkdf2) y sal aleatoria de 16 bytes. La carta se guarda con AES-GCM de 256 bits y un [vector aleatorio de 12 bytes](https://developer.mozilla.org/en-US/docs/Web/API/AesGcmParams). Se asocian al cifrado el origen, el dispositivo, la referencia y la caducidad. La clave permanece fuera del almacenamiento. El reloj local y la copia son ayudas para operar durante el corte. El servidor vuelve a autorizar y valorar la venta a la recepción.

El [ámbito del trabajador](https://developer.mozilla.org/en-US/docs/Web/API/ServiceWorkerContainer/register) de reapertura es `/sin-red/`. Solo responde desde la caché a la navegación exacta `/sin-red/barra` y a sus recursos estáticos locales. La preparación descarga el HTML genérico y sus recursos sin credenciales. Se guardan primero los recursos y después el HTML. Las rutas de sesión, API, Wallet y pagos quedan fuera de esta caché. Los avisos web mantienen su trabajador de ámbito raíz.

## Separación de entornos, privacidad y preferencias

La migración 0017 identifica el modo de cada base. La actualización trata los datos previos como demostración. La API comprueba la modalidad antes de crear datos de prueba. En producción bloquea la carga de muestras, limita el listado general de QR y mantiene desactivados los métodos de pago simulados. El alta inicial de una cuenta central solo se admite desde el equipo local con doble factor. Tras el alta se configura `FILA_PUBLIC_ORIGIN` y se publica el dominio mediante un proxy HTTPS. Rust y la web escuchan en la interfaz de bucle local.

La migración 0018 separa las definiciones de campo, las respuestas cifradas y las solicitudes de supresión. La ruta `POST /api/privacy/{org}` exige pertenencia y sesión personal. Los terminales con PIN no pueden usarla. La consulta de un registro comprueba propietario o permiso del campo y vencimiento, y queda auditada. La persona responsable de un menor debe ser titular adulta activa de su misma cuota. Los PDF tienen un límite de 512 KiB y se descargan sin ejecutarse en la aplicación. La cabecera de un PDF no permite descartar contenido peligroso. El servidor admite hasta 8 MiB de contenido cifrado por cuenta y cábila.

La migración 0043 permite incluir una declaración extensa y exigir otra verificación de usuario en los consentimientos y las autorizaciones de menores. Los campos anteriores conservan su política. La acción `save` con `prepare` devuelve una copia del texto a revisar y las opciones de [WebAuthn](https://www.w3.org/TR/webauthn-3/). El servidor conserva el estado de autenticación de `webauthn-rs` cifrado en `privacy_approval`, con un identificador de un solo uso, caducidad de tres minutos y una vinculación a la declaración, la respuesta sustituida y el contexto personal. La llave autentica el desafío generado por la biblioteca. Filà vincula ese desafío con los datos aceptados en el servidor.

La confirmación repite la autorización de la cuenta y comprueba la familia activa bajo el mismo bloqueo de organización que una modificación del censo. El servidor reconstruye la declaración, consume el desafío y exige verificación de usuario, una llave vigente y el mismo estado de la credencial. La actualización de la llave y la escritura del registro comparten transacción. Un nuevo desafío para ese campo en la misma sesión sustituye al anterior. La baja de la sesión elimina los desafíos asociados. El justificante excluye credenciales y respuestas WebAuthn.

`privacy/export.rs` amplía el archivo personal con proyecciones explícitas por cábila, ficha y titular. El valor cero no permite recuperar tickets ajenos. El exportador busca los monederos de invitado por propietario y los turnos por persona asignada. Mantiene los campos del primer formato e incluye identificador de formato y fecha de exportación. La exportación y la consulta de respuestas dejan constancia en el registro de actividad.

La confirmación con nombre y sesión conserva el texto, el momento y el identificador de registro. Sustituir o retirar la respuesta elimina su contenido anterior de la tabla activa. La purga horaria no altera las copias anteriores. El registro de actividad conserva referencias de operación. La descarga personal no exporta las credenciales de acceso. La supresión de este módulo no borra el resto del expediente.

La migración 0047 conserva los identificadores y las fechas de las peticiones existentes y les asigna únicamente la categoría de documentos. `privacy_case` admite una solicitud abierta por pareja de cábila y cuenta. La titularidad de la respuesta es independiente de la pertenencia actual. Una baja separa las peticiones abiertas de la ficha anterior. El cambio de ficha invalida la referencia original incluso si esa ficha se vuelve a vincular.

`POST /api/privacy-cases` requiere una sesión personal activa. Cada consulta del titular se limita a su propia identidad. La administración requiere pertenencia y permisos actuales en la cábila para revisar o resolver. Se cifran las notas, explicaciones y medidas con la clave local. Los identificadores, las categorías solicitadas, las fechas y el estado permiten filtrar sin abrir el contenido. El registro de actividad conserva la referencia sin texto libre. Los justificantes no incluyen la autorización temporal para resolver.

La revisión habilita durante quince minutos una decisión ligada a la sesión, la solicitud y los datos afectados. Se comparan las referencias de respuestas, los contactos e invitaciones, la fotografía y los permisos de envío según las categorías seleccionadas por el titular. El cierre vuelve a comprobar la vinculación y el estado bajo el bloqueo de la cábila. Las operaciones de borrado y la respuesta se confirman en una sola transacción. Los envíos externos en curso, las copias anteriores y la cuenta global requieren gestión independiente. La purga horaria elimina los expedientes cerrados cuyo plazo ha vencido. Consulta [el procedimiento para el titular y la cábila](produccion.md#solicitudes-de-supresión).

El catálogo compartido `web/lib/catalog.json` contiene una entrada por texto original, con las formas valenciana e inglesa y una sección. Un cuarto valor `system` reserva el texto a la aplicación. Rust incorpora el catálogo en la compilación, valida las claves del editor y omite personalizaciones antiguas de textos protegidos. La web consume el mismo catálogo. Distribuye juntos el servidor y la interfaz de la misma versión.

La selección de idioma en las páginas públicas se guarda en `fila.public.language` en el navegador. El valor se limita a `es`, `va` o `en`. Cada pertenencia conserva su propia preferencia, con prioridad sobre el idioma de la cábila. La migración 0038 incorpora las traducciones por entidad y permite elegir un idioma de referencia. La edición utiliza la versión de la política para evitar sobrescribir cambios simultáneos.

La migración 0019 permite elegir idioma del menú por pertenencia con `POST /api/menu/{org}` y conservar la configuración de un plan en `org_policy.plan_draft`. El servidor valida los importes en céntimos y los porcentajes en puntos básicos. Solo la administración central puede consultar y guardar estos borradores. Se mantienen separados de los cobros de los socios y no se generan facturas ni cargos.

## Entrega de mandatos SEPA

La migración 0050 separa la solicitud documental de la autorización operativa. La API de mandatos exige una sesión personal de la cábila y la temporada activa. El titular adulto se resuelve por la cuenta de usuario y la ficha familiar habilitada. La carpeta de administración muestra metadatos. Los PDF y los datos bancarios completos se cifran con la clave de la instalación y los archivos se sirven bajo petición autenticada.

- **Solicitud**. La referencia queda reservada y el índice parcial impide dos solicitudes abiertas para la misma familia. Una solicitud abierta impide sustituir el mandato por la vía manual.
- **Entrega**. La confirmación WebAuthn comparte el verificador de declaraciones. El servidor vincula el reto de 180 segundos con sesión, usuario, familia, temporada, cuenta, referencia, huellas del modelo y del PDF, datos de cargo y fecha. Una entrega aceptada consume el reto y deja el documento pendiente de revisión.
- **Activación**. Administración confirma la huella del archivo recibido y vuelve a introducir el IBAN. La actualización del mandato y la revisión se guardan en la misma transacción. El generador de remesas comprueba la cuenta y el estado. Los mandatos con justificante externo anterior conservan su tratamiento.
- **Cierre**. Las solicitudes pendientes se cierran al cambiar de temporada o al retirar la vinculación original. Se vacían los documentos, datos bancarios y huellas de esa solicitud. Los archivos aprobados siguen disponibles al revocar el mandato. La gestión de originales y copias de seguridad corresponde a la cábila.

La confirmación de usuario no interpreta el PDF ni verifica su firma. El registro de acceso recoge el tipo de operación y la ficha familiar, sin IBAN ni contenido del fichero.

## Reservas de entradas por TPV

La migración 0051 separa el permiso por evento y versión del comercio, el pedido, la sesión alojada y los eventos de Stripe. Las referencias de entradas tienen nueve caracteres. Las rutas de pago y de retorno de barra y entradas comparten el diálogo web y seleccionan controladores distintos. El secreto de consulta viaja en el fragmento del enlace, se retira de la dirección y solo autoriza a pagar y consultar el pedido. La credencial de acceso queda cifrada en event_pass y se recupera mediante sesión.

La fila de la cábila serializa reserva, caducidad, emisión, control de puerta y bloqueo por devolución. Una reserva activa y una entrada que aún no se ha usado protegen una plaza frente a nuevas ventas y accesos sin entrada. La emisión sustituye la reserva en la transacción que procesa la respuesta firmada. Solo las entradas emitidas y vigentes alimentan la cuenta de ingresos 703. Las confirmaciones tardías quedan en revisión y las respuestas repetidas no vuelven a emitir el QR.

La integración de devoluciones registra la referencia del proveedor tras un bloqueo administrativo. La ejecución del reembolso ocurre en el comercio. El QR queda inhabilitado durante el bloqueo, incluso si hay copias impresas. El acceso a la venta en caja respeta los turnos de cajero del evento. Los dispositivos comprueban además la ubicación.
