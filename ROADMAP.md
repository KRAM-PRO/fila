# Roadmap de Filà

[Descargar Filà 1.0.0](https://github.com/KRAM-PRO/fila/releases/tag/v1.0.0) · [Funciones disponibles](README.md) · [Guía de producción](docs/linux.md)

**La versión pública es la 1.0.0.** El instalador 1.1.0 para Linux x86-64 ya está preparado en local, pendiente de publicación. [Consulta las ocho mejoras del paquete](#qué-incluye-el-paquete-110).

## Qué falta por hacer

Las prioridades son completar las traducciones y adaptar el intercambio de remesas a los formatos de cada banco. Aún no hay fechas de entrega. Los números corresponden a las [45 decisiones de producto](docs/requisitos.md).

### 1. Completar el castellano, el valenciano y el inglés

**Decisiones 24, 26, 27 y 33.** Cada persona puede [elegir el idioma](docs/produccion.md#idiomas-y-textos) por cábila. El [trabajo en curso](#en-desarrollo-después-de-la-110) amplía los idiomas en los terminales, la administración, el historial de cobros y los pases de Wallet.

- [ ] Completar los textos que genera Filà en los documentos de gestión y los avisos de cobro. Conservar los nombres propios, las notas del personal y los conceptos que envía el banco.
- [ ] Ampliar el catálogo de mensajes de pago y seguridad que cada usuario recibe en su idioma y que el editor de la cábila mantiene protegidos.

### 2. Adaptar el intercambio directo a cada entidad bancaria

**Decisiones 10, 11, 12 y 43.** Filà prepara remesas SEPA, importa extractos y puede [recibir Norma 43 por cuenta](docs/bancos.md#recepción-automática-de-norma-43). En [Caja Rural](docs/bancos.md#caja-rural-y-ruralvía), el responsable presenta y firma la remesa en Ruralvía Empresas.

- [ ] Adaptar los [canales en desarrollo](#en-desarrollo-después-de-la-110) a las interfaces y convenios que ofrezcan las entidades. Para Caja Rural, la conexión directa requiere las especificaciones del servicio contratado con la caja.
- [ ] Leer los justificantes originales de cada proveedor sin que un programa externo tenga que convertirlos al formato de Filà. Mantener las firmas del banco y la revisión de los casos ambiguos por tesorería.

## Otras mejoras propuestas

| Área | Situación actual | Posible ampliación |
|---|---|---|
| Horario de la cábila · 09, 14 y 24 | Los [recordatorios](docs/produccion.md#recordatorios-por-temporada), los vencimientos y algunos límites diarios se calculan en UTC. | Elegir la zona horaria por entidad y aplicar los cambios de hora al cierre del día y a los avisos. |
| Servidores locales · 20 y 40 | Los terminales pueden [guardar canjes durante un corte](docs/produccion.md#canjes-sin-conexión) y comunicarlos al mismo servidor al reconectar. | Coordinar un servidor de la sede con otro central y resolver conflictos de saldo y existencias entre ambos. |

## En desarrollo después de la 1.1.0

Estas mejoras están en desarrollo local para una entrega posterior al instalador 1.1.0.

- **Terminales con PIN** · Cada persona puede elegir el idioma del puesto hasta que recargue la pestaña o cambie de turno. Se amplían los mensajes de barra, caja, cocina, reservas sin conexión, turnos y control de acceso.
- **Altas y familias** · Las tres plantillas de altas se pueden importar desde cualquier idioma de la interfaz. Antes de confirmar, la cábila puede revisar personas, cuotas y puntos por familia y localizar la fila de un correo repetido. También se traducen los avisos de invitaciones, solicitudes, renovaciones y reservas de eventos.
- **Almacén y compras** · La previsión semanal muestra el consumo, las existencias, el mínimo y las entregas pendientes por ubicación. Administración puede exportar la lista o preparar un pedido. La previsión excluye las ventas anuladas cuando se repone el producto. Las unidades y los movimientos se muestran en el idioma elegido y las notas del equipo se conservan.
- **Administración y plataforma** · El editor permite comparar y deshacer traducciones antes de guardarlas. Informa de los textos protegidos que omite al importar un archivo. Los tres idiomas cubren más mensajes del panel de servicios, la configuración de marca, los avisos de acceso y el historial de administración. Los títulos y motivos escritos por el equipo se conservan.
- **Historial de operaciones** · Administración puede buscar por referencia, cuenta, origen y fechas en todas las temporadas de la cábila. El historial incluye avisos automáticos, pagos de entradas e invitados sin cuenta. Distingue la autorización del TPV del abono de puntos y permite consultar el texto original junto con las traducciones al castellano, valenciano e inglés.
- **Wallet y avisos** · Los pases personales con actualizaciones de Apple Wallet y Google Wallet siguen el idioma de la cuenta. Las notificaciones del navegador ocultan el contenido salvo autorización de vista previa en el dispositivo. Antes de activar un recordatorio se pueden consultar ejemplos en los tres idiomas y el número de cuentas y avisos de cada uno.
- **Seguimiento de remesas** · Tesorería puede buscar por justificante, familia o recibo, consultar los abonos y las incidencias y exportar el desglose filtrado. Los avisos de grupo `pain.002` se registran aparte. La aceptación del fichero deja intactos los recibos y los puntos. La presentación y la firma siguen a cargo de la cábila.
- **Dominio propio por cábila · decisiones 25 y 33** · En una instalación compartida, cada cábila podrá conservar su dirección durante toda la sesión. Las invitaciones, los QR y la vuelta del TPV usarán ese dominio. Cada sitio tendrá sus propias sesiones y llaves de acceso. El operador asignará un dominio HTTPS a cada entidad. La administración central y los avisos del TPV seguirán en el dominio principal. La versión pública permite usar un [alias de entrada con redirección](docs/produccion.md#dominio-de-entrada-opcional).
- **Envío de remesas por canal** · Cada cuenta y temporada podrá usar una carpeta privada o WebDAV por HTTPS si dispone de un servicio compatible. Administración autoriza cada envío. La consulta de respuestas podrá ser manual o automática. El proveedor o su intermediario deberá usar el formato JSON de Filà para comunicar firmas pendientes, rechazos y justificantes. Si la entrega es incierta, Filà bloquea el reenvío. Tesorería revisa la presentación antes de aplicar la regla de cobro. La cábila mantiene la firma en el servicio contratado.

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

La actualización desde la 1.0.0 incluye nueve migraciones para SQLite y PostgreSQL. Requiere conservar una copia de la instalación antes del primer arranque. El traslado de puntos, los reintegros por TPV, la consulta delegada y las reservas de invitados requieren activación expresa.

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
