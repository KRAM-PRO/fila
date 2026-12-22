# Roadmap de Filà

[Descargar Filà 1.0.0](https://github.com/KRAM-PRO/fila/releases/tag/v1.0.0) · [Funciones disponibles](README.md) · [Guía de producción](docs/linux.md)

| Estado | Alcance |
|---|---|
| **Disponible** | [Filà 1.0.0 para Linux x86-64](https://github.com/KRAM-PRO/fila/releases/tag/v1.0.0) |
| **Preparada en local** | [Filà 1.5.1](#qué-incluye-el-paquete-151) con seguimiento de cobros, tickets y pedidos en tres idiomas |
| **Incluidas en la 1.5.1** | [Filà 1.5.0](#qué-incluye-el-paquete-150), [1.4.0](#qué-incluye-el-paquete-140), [1.3.0](#qué-incluye-el-paquete-130), [1.2.0](#qué-incluye-el-paquete-120) y [1.1.0](#qué-incluye-el-paquete-110) |
| **Pendiente** | [Publicación del paquete](#publicar-la-siguiente-versión) y [conexión directa con los servicios de cada banco](#conectar-con-el-servicio-de-cada-banco) |
| **Propuestas** | [Zona horaria por cábila y coordinación entre servidores](#otras-mejoras-propuestas) |

## Qué falta por hacer

| Próximo paso | Qué falta para completarlo |
|---|---|
| [Publicar la 1.5.1](#publicar-la-siguiente-versión) | Subir el código y el instalador a GitHub y actualizar la descarga de la portada. |
| [Conectar con cada banco](#conectar-con-el-servicio-de-cada-banco) | Obtener la especificación del canal contratado y adaptar el envío, los estados de firma y los códigos de remesa. |

La conexión bancaria es la prioridad de desarrollo. Los [servicios que ya se pueden configurar](#servicios-que-ya-se-pueden-configurar) dependen de las cuentas, los contratos y los equipos de cada cábila. Los números de las secciones remiten a las [45 decisiones de producto](docs/requisitos.md). Aún no hay fechas de entrega.

### Publicar la siguiente versión

- [ ] Publicar el código y el instalador de producción 1.5.1 para Linux x86-64 con su suma SHA-256 y la guía de actualización desde la 1.0.0.
- [ ] Actualizar la descarga de la portada y las notas de versión.

### Conectar con el servicio de cada banco

**Primer paso para Caja Rural** · Identificar la caja concreta y el servicio de intercambio de ficheros que tiene contratado la cábila. Solicitar a la entidad su guía técnica y ejemplos anonimizados de acuse, firma pendiente, aceptación y rechazo. Si solo se dispone de acceso al portal, tesorería puede seguir presentando las remesas en Ruralvía.

**Decisiones 10, 11, 12 y 43.** [Filà 1.0.0](https://github.com/KRAM-PRO/fila/releases/tag/v1.0.0) genera remesas SEPA e importa extractos [Norma 43 por cuenta](docs/bancos.md#recepción-automática-de-norma-43). Con [Caja Rural](docs/bancos.md#caja-rural-y-ruralvía), tesorería presenta y firma el fichero en Ruralvía Empresas. La versión local permite el intercambio por carpeta privada o WebDAV. Para conectar directamente con el servicio de una entidad se necesita su especificación técnica.

| Trabajo pendiente | Qué necesita Filà del banco | Qué podrá hacer tesorería |
|---|---|---|
| Conectar el servicio contratado | Protocolo de intercambio, método de identificación y permisos de la cuenta. | Enviar el fichero por el canal habilitado y distinguir la recepción de la firma. |
| Interpretar la respuesta del proveedor | Formato de los acuses, códigos de estado y justificante de presentación. | Saber si falta una firma y recuperar la referencia de presentación. |
| Leer directamente el código asignado por cada banco | Especificación del fichero o de la respuesta en la que el servicio relaciona ambos identificadores. | Recuperar el código desde el formato del banco sin preparar un documento de correspondencia aparte. |

El [archivo de originales de la 1.2.0](#cuotas-banco-y-tesorería) admite acuses de grupo, respuestas JSON de Filà y justificantes PDF de carga manual. La [versión 1.3.0](#qué-incluye-el-paquete-130) también permite enlazar dos identificadores mediante un JSON de Filà, preparado por el programa de intercambio o por tesorería. La firma de la remesa, el justificante de presentación y el cobro de cada recibo se gestionan por separado.

La [guía de otras entidades](docs/bancos.md#otras-entidades) recoge los canales de CaixaBank, BBVA, Santander, Sabadell, Bankinter, Unicaja y Cajamar. El alcance de la conexión directa dependerá del servicio contratado por cada cábila.

## Otras mejoras propuestas

| Área | Situación actual | Posible ampliación |
|---|---|---|
| Horario de la cábila · 09, 14 y 24 | Los [recordatorios](docs/produccion.md#recordatorios-por-temporada), los vencimientos y algunos límites diarios se calculan en UTC. | Elegir la zona horaria por entidad y aplicar los cambios de hora al cierre del día y a los avisos. |
| Servidores locales · 20 y 40 | Los terminales pueden [guardar canjes durante un corte](docs/produccion.md#canjes-sin-conexión) y comunicarlos al mismo servidor al reconectar. | Coordinar un servidor de la sede con otro central y resolver conflictos de saldo y existencias entre ambos. |

## Qué incluye el paquete 1.5.1

**Instalador local de producción para Linux x86-64, 71,5 MiB.** Incluye la [1.5.0](#qué-incluye-el-paquete-150). Mantiene el esquema 0080 de SQLite y PostgreSQL. Desde la [versión pública 1.0.0](https://github.com/KRAM-PRO/fila/releases/tag/v1.0.0) se aplican 24 migraciones.

| Área | Qué cambia para la cábila |
|---|---|
| Cobros de cuota · 08, 10 y 43 | Buscar el registro inicial por recibo, cuenta o pedido. Los cobros nuevos indican la temporada, el método y si el pago se aplicó en ese momento o quedó pendiente. |
| Ventas y pedidos de barra · 16, 18 y 30 | Localizar el ticket de una venta directa. Seguir un pedido por TPV desde la reserva hasta la respuesta o la caducidad. Ver el número de ticket si llegó a emitirse. |
| Historial en tres idiomas · 26 y 33 | Leer en castellano, valenciano o inglés las acciones de cuota, barra, catálogo y configuración y los formatos anteriores de Norma 43, informes XML, pedidos y solicitudes de supresión. Se conservan las notas y las referencias originales. |

La [preferencia de idioma](docs/produccion.md#idiomas-y-textos) se guarda por persona y cábila. Si un registro antiguo solo dice «Venta de barra», se traduce ese rótulo y se conservan la fecha y la cuenta de origen. Si una anotación antigua con «Entrada» puede corresponder tanto a una emisión como a un acceso, se conserva el texto que sigue al rótulo.

## Qué incluye el paquete 1.5.0

**Instalador local de producción para Linux x86-64, 71,5 MiB.** Incluye la [1.4.0](#qué-incluye-el-paquete-140) y mantiene el esquema 0080 de SQLite y PostgreSQL. Desde la [versión pública 1.0.0](https://github.com/KRAM-PRO/fila/releases/tag/v1.0.0) se aplican 24 migraciones.

| Área | Qué cambia para la cábila |
|---|---|
| Actividad bancaria · 11, 26 y 37 | Filtrar las respuestas del canal, las incidencias de la serie y los acuses o informes revisados. Distinguir el número de fichero (`000003`) de un estado como la aceptación parcial (`PART`). Si el historial antiguo solo guarda el número, el estado queda sin atribuir. |
| Índice de originales · 11 y 26 | Exportar el tipo de documento, los códigos y las descripciones del grupo, el bloque de pago y el canal. El CSV conserva las 14 primeras columnas y añade ocho al final. Las plantillas que exijan un número fijo de columnas deben admitir 22. |
| Equipo y permisos · 18 y 26 | Leer los permisos de las invitaciones y los cambios de rol en el idioma de la pantalla. |
| Informes · 02, 11, 19, 22, 23, 24, 26 y 28 | Elegir castellano, valenciano o inglés para cada CSV sin cambiar de idioma en pantalla. El selector cubre once informes de tesorería, temporadas, remesas bancarias, turnos, compras, comunicaciones e impresión. |
| Banco y tesorería · 11, 23 y 26 | Traducir las descripciones de estado, la agrupación de apuntes SEPA y los conceptos automáticos. Conservar los códigos XML, las referencias, las cuentas propias, las notas y los importes originales. |
| Instalación web · 25, 26 y 35 | Ver el título y la descripción generales de Filà en el idioma seleccionado. La cábila conserva su propio nombre, icono, colores y dirección de inicio. |
| Administración del servidor · 25, 26 y 37 | Consultar en el idioma del operador los avisos de configuración de dominios y de cábilas inexistentes. |

## Qué incluye el paquete 1.4.0

**Instalador local de producción para Linux x86-64, 71,4 MiB.** Incluye la [1.3.0](#qué-incluye-el-paquete-130) y las guías de instalación, actualización y recuperación. La [descarga de GitHub](https://github.com/KRAM-PRO/fila/releases/tag/v1.0.0) sigue siendo la 1.0.0.

La actualización es directa en SQLite y PostgreSQL. Aplica 24 migraciones desde la 1.0.0, 15 desde la 1.1.0, 5 desde la 1.2.0 o 2 desde la 1.3.0. Las cuotas ya asignadas conservan sus condiciones y las devoluciones abiertas parten del saldo que tenga la familia al actualizar. La tarifa de invitado para cuotas pendientes requiere activación expresa.

| Área | Qué cambia para la cábila |
|---|---|
| Protección del perfil · 37, 39 y 45 | Antes de migrar, el servidor comprueba el entorno y, si ya existe un administrador, la clave de la instalación. El panel de superadministración muestra la versión de la API y la última migración aplicada. |
| Devoluciones de cuota · 06, 12 y 42 | El titular puede consultar el saldo tras la devolución y cuántos puntos recuperará al pagar. El saldo negativo de la cuota se compensa una sola vez por familia. Administración puede autorizar una excepción con motivo y consultar los ajustes. |
| Vencimientos y avisos · 09 y 24 | Cada tipo de cuota puede admitir pagos tardíos sin recargo, bloquearlos o aplicar un recargo fijo o porcentual. Administración puede ajustar los avisos antes y después del vencimiento y conceder prórrogas a una familia. |
| Precios con la cuota pendiente · 16, 30, 40 y 42 | La cábila puede aplicar los precios de invitado a la familia hasta confirmar la cuota completa. La barra y el móvil muestran la tarifa antes de cobrar. Al sincronizar una venta sin conexión, una diferencia de precio queda pendiente de revisión. |
| Informe de impresión · 26, 28 y 37 | Administración puede consultar las incidencias de las últimas 24 horas por equipo y estado, abrir los detalles y descargar los totales en CSV. El informe está disponible en castellano, valenciano e inglés. |
| Seguimiento de tickets · 17 y 28 | El personal puede seguir un envío aunque ya haya salido de la lista de 60 trabajos recientes. Si se pierde la respuesta, Filà consulta la referencia original y evita repetir la impresión automáticamente. |
| Facturas y albaranes · 22 y 26 | Los avisos de lectura y configuración del lector se muestran en el idioma de la pantalla. Las páginas, los importes y el texto del proveedor conservan su contenido original. |

## Qué incluye el paquete 1.3.0

**Instalador local de producción para Linux x86-64.** Integra las mejoras de la [1.2.0](#qué-incluye-el-paquete-120). La descarga disponible en GitHub sigue siendo la [1.0.0](https://github.com/KRAM-PRO/fila/releases/tag/v1.0.0).

La actualización es directa. El primer arranque aplica 22 migraciones desde la 1.0.0, 13 desde la 1.1.0 o 3 desde la 1.2.0. Conserva una copia de la instalación, la base de datos, la configuración privada y la clave de cifrado. Los nuevos nombres de fichero y la correspondencia de códigos requieren configuración por cuenta.

| Área | Qué cambia para la cábila |
|---|---|
| Código de remesa del proveedor | Localizar las respuestas aunque el proveedor cambie la referencia en el nombre del archivo o en el XML. La correspondencia llega por el canal privado de la cuenta. Filà conserva el original cifrado y permite buscar y exportar ambos códigos. |
| Nombres de fichero por proveedor | Configurar el nombre de salida y de las respuestas con la referencia de la remesa, la fecha de cobro y la numeración del proveedor. Varias remesas de una cuenta pueden compartir la bandeja de entrada. |
| Informes mixtos | Revisar en una sola respuesta los recibos rechazados, pendientes, aceptados y sin detalle. Exportar el desglose filtrado y conservar el XML cifrado. Solo los rechazos pueden modificar recibos tras la revisión. |
| Avisos en tres idiomas | Recibir errores de acceso, permisos, mantenimiento y emisión de pases en el idioma de la pantalla. Elegir por separado el idioma de los avisos del servidor y del agente de impresión sin cambiar el del ticket. |
| Seguimiento de originales | Comprobar el nombre antes de autorizar el envío, buscar por fichero y exportar el índice CSV con las huellas, la fecha de recepción y las referencias. |
| Acuses XML individuales | Si llega una aceptación parcial o un rechazo, registrar la presentación mantiene pendientes de conciliación todos los recibos, incluso tras una aceptación técnica posterior. |

## Qué incluye el paquete 1.2.0

**Instalador local de producción para Linux x86-64.** Incluye las ocho mejoras del [paquete 1.1.0](#qué-incluye-el-paquete-110). Una instalación 1.0.0 puede pasar directamente a la 1.2.0. El primer arranque aplica 19 migraciones desde la 1.0.0 o 10 desde la 1.1.0. Antes de actualizar, guarda una copia completa con la configuración y la clave de cifrado.

Los cambios de idioma respetan la [preferencia personal por cábila](docs/produccion.md#idiomas-y-textos).

### Cuotas, banco y tesorería

| Área | Qué permite hacer la versión 1.2.0 |
|---|---|
| **Avisos de compras** | Elegir por separado los avisos de recargas, entradas y pedidos móviles por TPV. El comprador puede consultar los reintegros y distinguir el pago de la entrega de puntos, la emisión de la entrada o el registro del pedido. El navegador oculta los detalles. |
| **Avisos de cuota** | El titular adulto puede activar avisos de pago, espera, devolución, anulación y revisión para cada temporada. Puede elegir el buzón, el navegador o ambos. El navegador muestra un aviso genérico. Dentro de Filà puede abrir el estado actualizado de su cuota en castellano, valenciano o inglés. |
| **Documentos de tesorería** | El titular adulto y el equipo de administración pueden imprimir el estado de la cuota con los pagos en trámite, las devoluciones y el neto confirmado. Tesorería puede comparar temporadas y exportar a CSV el balance y el presupuesto de la asamblea. Ambos documentos ofrecen castellano, valenciano e inglés. |
| **Respuestas numeradas** | Conservar varios avisos de la misma remesa en orden. Localizar los rechazos individuales por familia, recibo, importe y motivo. Revisar el original antes de aplicar una incidencia. |
| **Originales bancarios** | Recibir acuses de grupo `pain.002.001.10` directamente por carpeta privada o WebDAV y archivar el XML cifrado. Adjuntar el PDF del banco a una presentación ya registrada. Buscar y descargar cada original por su huella SHA-256. El acuse por sí solo deja intactos los cobros y los puntos. |
| **Seguimiento de remesas** | Buscar por justificante, familia o recibo y exportar abonos e incidencias. Los avisos de grupo `pain.002` se registran aparte. La aceptación del fichero mantiene intactos los recibos y los puntos. |
| **Envío de remesas por canal** | Autorizar cada entrega por carpeta privada o WebDAV y consultar la respuesta manual o automáticamente. Se puede elegir entre acuses XML de grupo y respuestas JSON de Filà. Si hay dudas sobre el envío, se bloquea la repetición. La firma sigue en el servicio contratado y tesorería revisa la presentación. |
| **Historial de operaciones** | Buscar en todas las temporadas por referencia, cuenta, origen o fechas. Consultar el texto original y su traducción, e identificar por separado la autorización del TPV y el abono de puntos. |

### Socios y operativa diaria

| Área | Qué permite hacer la versión 1.2.0 |
|---|---|
| **Seguridad de la cuenta · decisiones 26 y 33** | Ver cuántos códigos de recuperación quedan y consultar el método de acceso, la fecha y el dominio de cada sesión nueva. Los avisos de acceso, recuperación y permisos usarán los textos protegidos de Filà en castellano, valenciano e inglés. |
| **Altas y familias** | Importar las plantillas en cualquiera de los tres idiomas. Revisar personas, cuotas y puntos por familia y localizar la fila de un correo repetido antes de confirmar. |
| **Wallet y avisos** | Adaptar los pases de Apple y Google al idioma de la cuenta. Ocultar el contenido de los avisos salvo autorización en el dispositivo y consultar ejemplos de recordatorios por idioma. |
| **Terminales con PIN** | Elegir el idioma del puesto hasta que cambie el turno o se recargue la pestaña. Se amplían las traducciones de barra, caja, cocina, reservas sin conexión, turnos y control de acceso. |
| **Almacén y compras** | Consultar la previsión semanal por ubicación, exportar la lista o preparar un pedido con las existencias, el consumo y las entregas pendientes. Las ventas anuladas con reposición quedan fuera de la previsión. |
| **Administración y plataforma** | Comparar y deshacer traducciones antes de guardarlas. Identificar qué textos protegidos se omiten al importar. Se amplían las traducciones de servicios, marca y accesos. |
| **Dominio propio por cábila · decisiones 25 y 33** | Mantener el dominio HTTPS asignado a cada entidad durante la sesión, en invitaciones, en QR y al regresar del TPV. Cada dominio tiene sus sesiones y llaves de acceso. La administración central y los avisos del TPV siguen en el dominio principal. La versión pública permite un [alias de entrada con redirección](docs/produccion.md#dominio-de-entrada-opcional). |

## Qué incluye el paquete 1.1.0

| Área | Cambio para la cábila |
|---|---|
| Renovación de cuotas | Elegir qué puntos se conservan según su origen, revisar el reparto por familia y mantener la fecha de caducidad tanto en renovaciones individuales como conjuntas. |
| Idiomas | Ampliar el castellano, el valenciano y el inglés en cobros, recibos, fechas, importes, avisos de Wallet, correos e impresión, informes y exportaciones. |
| Reintegros por TPV | Solicitar devoluciones totales o parciales de cuotas, ventas, entradas sin usar y recargas. El operador autoriza cada comercio y canal de Stripe, Redsys o Bizum por separado. |
| Avisos bancarios | Recibir rechazos `pain.002` y devoluciones `camt.054` en la carpeta de cada cuenta. Tesorería revisa cada aviso antes de aplicarlo. |
| Permisos por campo | Compartir una respuesta con una función del equipo durante el turno o por rol fijo. El titular decide, puede ver las lecturas y puede retirar el permiso. |
| Plantillas | Ordenar y traducir bloques en tickets, correos e informes de asamblea. Previsualizar el ticket web y los formatos térmicos de 58 y 80 mm. |
| Invitados sin conexión | Reservar puntos para una venta por terminal y evento, usar la tarifa de invitado sin alcohol y devolver el sobrante al sincronizar. |
| Actualizaciones en Linux | Programar el inicio del cambio de versión con copia cifrada, cancelar una operación pendiente y consultar el historial del servidor. |

El paso de la 1.0.0 a la 1.1.0 incluye nueve migraciones para SQLite y PostgreSQL. Requiere conservar una copia de la instalación antes del primer arranque. El traslado de puntos, los reintegros por TPV, la consulta delegada y las reservas de invitados requieren activación expresa.

## Servicios que ya se pueden configurar

Cada cábila decide qué servicios activa. Estas opciones ya tienen configuración en la versión pública 1.0.0 y requieren recursos de la propia instalación o del proveedor.

| Para utilizar | Configuración necesaria |
|---|---|
| [Caja Rural y Ruralvía](docs/bancos.md#caja-rural-y-ruralvía) | Cuenta de cobro, identificador de acreedor, mandatos y presentación de la remesa en Ruralvía Empresas. |
| [Acceso con Google y Apple](docs/produccion.md#acceso-con-google-y-apple) | Registrar la aplicación con el proveedor y configurar el dominio y la dirección de retorno. |
| [Redsys, Bizum o Stripe](docs/produccion.md#tpv-de-cuotas) | Comercio habilitado, credenciales y dirección de notificaciones. Cada temporada tiene sus propios permisos de cobro. |
| [Apple Wallet y Google Wallet](docs/produccion.md#certificados-para-los-pases) | Certificado de pases de Apple o cuenta de servicio autorizada por el emisor de Google Wallet, según el canal. |
| [Correo, SMS, WhatsApp y avisos](docs/produccion.md#correo-sms-whatsapp-y-avisos-de-wallet) | Remitentes, canales, preferencias de los destinatarios y servicio de envíos. |
| [Impresoras y visores](docs/produccion.md#impresión-directa-con-el-agente-local) y [datáfonos](docs/produccion.md#datáfonos-stripe-terminal) | Vinculación de equipos por ubicación y configuración del agente local o del proveedor de cobros. |
| [Copias externas en S3](docs/linux.md#archivar-copias-completas-en-s3) | Destino privado compatible, permisos de almacenamiento y claves de recuperación custodiadas por separado. |

[Volver a la portada](README.md) · [Versiones publicadas](https://github.com/KRAM-PRO/fila/releases)
