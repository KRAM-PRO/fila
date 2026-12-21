# Roadmap de Filà

[Filà 1.0.0](https://github.com/KRAM-PRO/fila/releases/tag/v1.0.0) · [Funciones disponibles](README.md) · [Guía de producción](docs/linux.md)

Las próximas prioridades son **conservar los puntos al renovar una cuota**, **completar las traducciones**, **gestionar los reintegros desde Filà** y **compartir documentos por función**. El orden es orientativo. Las fechas y las versiones de entrega quedan abiertas.

Los números remiten a las [45 decisiones de producto](docs/requisitos.md). Cada apartado distingue el funcionamiento de la versión 1.0.0 del cambio pendiente.

## En desarrollo después de la 1.0.0

Estas mejoras aún no forman parte del [instalador de producción](https://github.com/KRAM-PRO/fila/releases/tag/v1.0.0). Las casillas se marcarán cuando la mejora esté disponible en una versión publicada.

| Área | Trabajo en curso | Alcance pendiente |
|---|---|---|
| Puntos | Elección del saldo que se conserva al renovar, vista previa por familia y traslado por origen con su caducidad. | Incorporar las reglas de renovación individual y conjunta al instalador. |
| Idiomas | Fechas, importes, avisos de Wallet, correos de acceso, invitaciones, recordatorios, impresión, informes de asamblea y exportaciones en castellano, valenciano e inglés. | Completar los formularios, los mensajes del servidor y los documentos que siguen en castellano. |
| Reintegros | Devoluciones totales y parciales con Stripe, tarjeta de Redsys y Bizum para cuotas, ventas, entradas y recargas de puntos. | Incluir en el instalador la autorización por canal y la conciliación de respuestas pendientes. |
| Avisos bancarios | Recepción por cuenta de rechazos `pain.002` y devoluciones `camt.054` con revisión de tesorería. | Incorporar la cola al instalador. El intercambio directo con cada entidad dependerá de su canal de entrega. |
| Permisos por campo · 34 | La cábila elige la función y el horario. El titular decide qué respuesta comparte, ve cuántas veces se ha consultado y puede retirar el permiso. | Incluir en el instalador la gestión de permisos, la retirada de acceso y el recuento de lecturas por permiso vigente. |
| Documentos · 25 | Editor por bloques con traducciones y vista previa del ticket web y térmico, correo e informe de asamblea. | Incorporar las plantillas y la vista de campaña al instalador junto con la impresión de 58 y 80 mm. |
| Barra sin conexión · 16, 17, 20, 40 y 44 | Reservas de invitados por terminal y evento, con tarifa propia y saldo separado. | Incorporar al instalador la carta de invitados sin alcohol, la conciliación y la devolución del sobrante. |
| Instalaciones · 37 y 39 | Actualizaciones programadas para Linux x86-64 con una versión de producción elegida por el operador, copia cifrada e historial de cada servidor. | Incluir en el instalador el temporizador, la cancelación por identificador y el panel de seguimiento. |

## Próximas prioridades

### 1. Conservar puntos entre temporadas

**Decisiones 02, 06, 14 y 15.** En la versión 1.0.0 se puede dejar un saldo sin fecha de caducidad dentro de la temporada. Al [renovar una familia](docs/guia-local.md#temporadas-y-eventos), el nuevo ejercicio empieza con saldo cero.

- [ ] Permitir que cada cábila elija qué puntos conserva según su origen, ya sean de cuota, compra o promoción. Mantener el inicio a cero como opción.
- [ ] Mostrar antes del cierre cuánto conservaría cada familia, qué parte corresponde a cada integrante y qué puntos quedan fuera por caducidad, bloqueo o restricciones del evento.
- [ ] Aplicar la misma regla en la renovación conjunta y en la individual. Registrar el origen y el destino de cada lote, conservar su vencimiento y evitar que vuelva a abonarse al repetir la operación.

Por ejemplo, si una familia termina con 20 puntos comprados sin caducidad y 5 de una promoción ya vencida, una cábila que conserve las compras trasladaría **20 puntos**. Los puntos de la nueva cuota seguirían sujetos a la confirmación del pago.

### 2. Completar la interfaz en los tres idiomas

**Decisiones 24, 26, 28 y 35.** La versión 1.0.0 permite [elegir idioma y editar textos](docs/produccion.md#idiomas-y-textos). Quedan textos dinámicos, avisos del servidor, informes y partes de administración en castellano.

- [ ] Completar formularios, errores y estados de las operaciones en castellano, valenciano e inglés.
- [ ] Aplicar el idioma elegido a fechas, importes, plurales y documentos generados. Conservar los nombres propios y el contenido escrito por cada cábila.
- [ ] Mantener las confirmaciones de pago y los avisos de seguridad traducidos y protegidos frente a cambios desde el editor.

### 3. Tramitar devoluciones desde Filà

**Decisiones 10, 11, 12, 13, 17 y 18.** La versión 1.0.0 registra [devoluciones bancarias](docs/bancos.md#cómo-se-protege-el-saldo) y aplica la política de puntos. En los [pedidos por TPV](docs/produccion.md#pedidos-por-tpv) y las [entradas](docs/produccion.md#entradas-por-tpv), el responsable tramita el reintegro en la pasarela y registra el resultado en Filà.

**En desarrollo** · En las recargas de socios e invitados se reservan los puntos de la compra original mientras se tramita el abono. Si el TPV no ofrece un resultado concluyente, administración debe conciliar la solicitud con el comercio antes de repetir la operación.

- [ ] Permitir que una persona autorizada solicite el reintegro desde la operación original cuando el proveedor lo admita.
- [ ] Mostrar el importe pendiente, la referencia externa y el resultado. Diferenciar las devoluciones totales de las parciales y mantener una vía manual para incidencias.
- [ ] Aplicar una sola vez los ajustes que correspondan a cuota, puntos, existencias, aforo y tesorería, aunque el proveedor repita la notificación.
- [ ] Incorporar los avisos bancarios de rechazo y devolución a la recepción automática por cuenta. Dejar los movimientos con referencias ambiguas en la cola de conciliación manual.

### 4. Compartir documentos según la función y el turno

**Decisión 34.** En la versión 1.0.0, los [campos privados](docs/produccion.md#autorizaciones-y-privacidad) pueden limitarse al titular o compartirse con administración.

**En desarrollo** · Una cábila podrá ofrecer a cocina la consulta de las preferencias de menú durante un turno. Cada titular decidirá si comparte esa respuesta. El permiso se aplicará a todas las ubicaciones de la cábila durante la temporada.

- [ ] Permitir consultas de campos concretos en caja, barra, cocina y control de acceso. Mantener los campos exclusivos del titular fuera de la delegación.
- [ ] Mostrar al titular cuántas lecturas ha tenido cada respuesta y cuándo fue la última. Permitirle retirar el acceso.
- [ ] Pedir una nueva autorización si cambia la respuesta o la temporada. Suspender el acceso mientras se tramita la supresión del documento.

## Documentos y barra en desarrollo

**Plantillas de la cábila** · En la versión 1.0.0, el [editor de identidad](docs/produccion.md#identidad-de-la-cábila) permite cambiar el pie del ticket, la firma de correo y la cabecera de asamblea.

- [ ] Añadir y ordenar títulos, textos y separadores en tickets, correos e informes. Mantener fijos los importes, los QR y las cifras contables.
- [ ] Previsualizar cada versión por idioma, el texto de una campaña antes de publicarla y el ticket en formato web, de 58 mm o de 80 mm.

**Invitados sin conexión** · La [barra preparada](docs/produccion.md#canjes-sin-conexión) de la 1.0.0 admite canjes de socios adultos con carnet fijo sin PIN y artículos sin alcohol.

- [ ] Reservar puntos de invitados antes del corte, con límite por terminal y evento. Usar la tarifa de invitado y mantener el bloqueo de alcohol.
- [ ] Al volver la conexión, confirmar una sola venta por reserva, devolver el sobrante y remitir a revisión los cambios de precio, permisos o existencias.

Por ejemplo, de un monedero con 20 puntos se apartan 8 para una barra. Quedan 12 disponibles en otras barras. Si se confirma un canje de 3 puntos y no hay más compras, el saldo final es de 17.

## Actualizaciones programadas en Linux

La 1.0.0 permite iniciar una [actualización con copia cifrada](docs/linux.md#actualizar-con-copia-cifrada) y programar copias locales o externas. La próxima mejora permitirá al operador preparar un cambio de versión sin interrumpir el servicio en ese momento.

- [ ] Elegir una versión de producción posterior, la fecha, la hora y la duración de la ventana de inicio. Poder cancelar el cambio antes de que comience.
- [ ] Conservar la versión activa si la ventana ha vencido o si han cambiado los archivos preparados. Evitar repetir una migración interrumpida.
- [ ] Mostrar al superadministrador la versión en uso y el resultado de las cuatro últimas operaciones de ese servidor. Reservar la programación y la cancelación al operador del servidor.

Por ejemplo, con una ventana de 03:00 a 03:30, un servidor que vuelva a encenderse a las 04:00 mantendrá la versión anterior. Si la actualización comenzó a las 03:20, podrá terminar después de las 03:30.

## Siguientes mejoras

Estas propuestas amplían funciones existentes. Su alcance dependerá de las necesidades de las cábilas y, en el caso de la banca, de los servicios que ofrezca cada entidad.

| Área | Qué permite la 1.0.0 | Qué queda por hacer |
|---|---|---|
| **Dominio propio** · 25 y 33 | Una instalación dedicada usa su propio dominio. En una compartida, el [dominio de entrada](docs/produccion.md#dominio-de-entrada-opcional) redirige al principal. | Mantener el dominio de la cábila durante toda la sesión y asociar a ese dominio el acceso, las invitaciones y los enlaces de pago. |
| **Banca** · 11 | Se generan remesas SEPA y se importan extractos e informes. La [recepción de Norma 43](docs/bancos.md#recepción-automática-de-norma-43) puede automatizarse mediante una carpeta por cuenta. | Añadir intercambio directo de ficheros donde la entidad lo ofrezca. Mantener la autorización de firma que exija cada banco y la revisión de apuntes ambiguos. |

## Servicios que ya se pueden configurar

Cada cábila decide qué servicios activa. Los siguientes enlaces explican qué necesita el responsable de la instalación.

| Para utilizar | Configuración necesaria |
|---|---|
| [Caja Rural y Ruralvía](docs/bancos.md#caja-rural-y-ruralvía) | Cuenta de cobro, identificador de acreedor, mandatos y presentación de la remesa en Ruralvía Empresas. |
| [Redsys, Bizum o Stripe](docs/produccion.md#tpv-de-cuotas) | Comercio habilitado, credenciales y dirección de notificaciones. Cada temporada tiene sus propios permisos de cobro. |
| [Apple Wallet y Google Wallet](docs/produccion.md#certificados-para-los-pases) | Certificado de pases de Apple o cuenta de servicio autorizada por el emisor de Google Wallet, según el canal. |
| [Correo, SMS, WhatsApp y avisos](docs/produccion.md#correo-sms-whatsapp-y-avisos-de-wallet) | Remitentes, canales, preferencias de los destinatarios y servicio de envíos. |
| [Impresoras y visores](docs/produccion.md#impresión-directa-con-el-agente-local) y [datáfonos](docs/produccion.md#datáfonos-stripe-terminal) | Vinculación de equipos por ubicación y configuración del agente local o del proveedor de cobros. |

[Volver a la portada](README.md) · [Versiones publicadas](https://github.com/KRAM-PRO/fila/releases)
