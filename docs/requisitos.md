# Filà · Especificación inicial

**Estado** · 45 decisiones de producto y arquitectura. Las entregas de las fases 6 a 15 se complementan con el [despliegue en producción](linux.md), la [gestión de Caja Rural y conciliación bancaria](bancos.md) y el [TPV para cuotas y recargas](produccion.md). El [README](../README.md) resume las características de la aplicación. El [roadmap](../ROADMAP.md) recoge las mejoras pendientes a partir de la versión 1.0.0. La [guía local](guia-local.md) explica cómo probarlas.

Filà permitirá a varias cábilas, comparsas y asociaciones gestionar socios y familias, cobrar cuotas y utilizar puntos en barras y eventos. Cada organización tendrá sus propios datos, permisos e identidad visual. El equipo central de Filà administrará la plataforma.

**Cómo leer el documento** · Los números remiten a las preguntas originales. Cuando una decisión permite varias políticas, la cábila podrá elegir entre ellas. Los valores propuestos al final sirven para las primeras pruebas y podrán revisarse.

## El recorrido de una familia

1. Una familia se inscribe en una temporada. La cábila calcula el importe y los puntos de su cuota según las reglas vigentes.
2. La familia abona la cuota en uno o varios pagos, dentro de las fechas configuradas. Puede combinar métodos si la cábila lo permite.
3. Los puntos incluidos permanecen bloqueados hasta completar el pago según las reglas de confirmación. El sistema distingue los puntos de cuota de los adquiridos o promocionales.
4. Cada integrante se identifica con su QR. Según la configuración familiar, usa un saldo común, uno individual o una combinación de ambos.
5. El camarero selecciona productos y escanea el QR. El terminal comprueba permisos, edad y saldo. Al cobrar, registra la venta, el consumo de puntos y la salida de stock.
6. La familia consulta los movimientos. La administración puede reconstruir el cobro, los productos vendidos y cualquier corrección posterior.

## Organización, socios y familias

| Decisión | Alcance acordado |
|---|---|
| 01 · Plataforma | Servicio SaaS para múltiples cábilas con administración central. La comercialización se mantiene desactivada al inicio. |
| 02 · Temporadas | Fechas configurables y eventos independientes dentro de cada temporada. Histórico y comparaciones de socios, ingresos, gastos y consumos. |
| 03 · Identidad | Una cuenta puede pertenecer a varias cábilas. Roles, cuotas, saldos y consumos independientes en cada una. |
| 04 · Altas | Alta manual, invitación por correo, enlace o QR, solicitud con aprobación e importación mediante Excel o CSV. Cada cábila decide qué vías admite. |
| 05 · Cuotas | Tipos personalizables para una o varias personas. Nombre, importe, puntos, integrantes, edades, descuentos, suplementos y reglas de cálculo. |
| 06 · Familias | Cada integrante tiene un QR. El tipo de cuota determina si el saldo es común, individual o mixto. El responsable puede asignar puntos y fijar límites cuando el modelo lo permita. |
| 07 · Menores | Gestión por el responsable o cuenta propia supervisada según la edad. Control de consumos y restricciones por producto o categoría. El terminal bloquea la venta de alcohol a menores. |

## Cuotas, cobros y conciliación

| Decisión | Alcance acordado |
|---|---|
| 08 · Calendario | Fechas de inicio y fin configurables. Pago único, plazos fijos, aportaciones libres o elección de plan. Posibilidad de combinar efectivo, domiciliación y TPV. |
| 09 · Vencimientos | Configuración por tipo de cuota de bloqueos, pagos tardíos, periodos de gracia, recargos fijos o porcentuales, excepciones individuales y avisos. |
| 10 · Pasarelas | Integraciones modulares para Stripe, Redsys, Bizum y futuros proveedores. Cada cábila configura sus cobros de manera independiente de la facturación de Filà. |
| 11 · Banco | Registro manual, remesas SEPA XML y proveedores automáticos. IBAN, mandatos, firma, reintentos, gastos de devolución e historial. Importación de extractos **Norma 43**, detección de duplicados y conciliación manual o automática en varias cuentas. |
| 12 · Devoluciones | Política por cábila para bloquear puntos restantes, revertir puntos con posible saldo negativo o registrar deuda y bloquear consumiciones. Conservar movimientos y excepciones autorizadas. |
| 42 · Cuota pendiente | La cábila podrá impedir las recargas, permitir el consumo de puntos comprados o aplicar la tarifa de invitado. Los puntos incluidos en la cuota siguen bloqueados. |
| 43 · Confirmación | Desbloqueo configurable por cábila y método de pago. Para domiciliaciones se podrá tomar como referencia el envío, la confirmación bancaria o un periodo posterior. Las excepciones manuales registrarán responsable, fecha y motivo. |

## Puntos, invitados y compras

| Decisión | Alcance acordado |
|---|---|
| 13 · Recargas | Posibilidad de desactivarlas, aplicar una equivalencia fija o vender paquetes con bonificación. Promociones y límites por cábila, temporada y evento. Recargas online y presenciales. |
| 14 · Caducidad | Reglas por origen, temporada y evento, con opción de no caducar. Posibilidad de consumir antes los puntos más próximos a vencer y enviar avisos. |
| 15 · Transferencias | Desactivadas, limitadas a la familia o habilitadas entre socios de la misma cábila. Límites, restricciones por edad y origen, envío por QR o búsqueda, solicitudes, confirmación e historial. Mantener el vencimiento original. |
| 16 · Barra | Puntos, efectivo, tarjeta y pagos mixtos, configurables por cábila, evento y barra. Precios independientes en puntos y euros, con tarifas para socios e invitados. |
| 17 · Invitados | Compra de puntos sin cuota mediante web o caja. QR digital o impreso en ticket térmico. Ambos soportes pueden representar el mismo monedero. Se admiten monederos anónimos, con contacto o registrados, y vinculación posterior a una cuenta. |
| 41 · Pagos mixtos | Conversión fija, proporcional o prohibición de mezclar medios en un mismo producto. Configuración de equivalencia y redondeo por cábila, categoría y producto. |
| 44 · Edad de invitados | Bloqueo de alcohol, verificación presencial en cada compra o comprobación previa en caja, con posibilidad de pulseras y nuevas comprobaciones. Se podrá registrar la verificación sin conservar el DNI. |

## Personas, cajas y eventos

| Decisión | Alcance acordado |
|---|---|
| 18 · Permisos | Roles acumulables y permisos personalizados. Un administrador puede ejercer de cajero o camarero en fechas concretas y mantener sus permisos de administración. La caja admite apertura, fondo inicial, cierre, arqueo, descuadres, reimpresión, invalidaciones y devoluciones autorizadas. |
| 19 · Turnos | Calendario por día, horario, evento, barra o caja. Disponibilidad, inscripción voluntaria, intercambios, aprobación, detección de solapamientos, fichajes, avisos e informes de horas. Activación y retirada de permisos temporales. |
| 31 · Accesos | QR, cuota al corriente cuando se exija, invitaciones, entradas gratuitas o de pago, venta anticipada, horarios, aforo, entradas, salidas y reentradas. Control de reutilización, estadísticas y soporte del servidor local. |

### Funciones principales de los ocho roles

| Rol | Función |
|---|---|
| Superadministrador | Gestionar Filà y prestar soporte autorizado a las organizaciones. |
| Administrador | Configurar la cábila y gestionar socios, cuotas, personal, productos, stock e informes. |
| Socio | Consultar su cuota, pagar por TPV, ver puntos disponibles y bloqueados, presentar el QR y consultar consumos. |
| Invitado | Comprar y recargar puntos, consultar su saldo y consumir sin adquirir una cuota. |
| Camarero | Preparar la venta en el terminal, escanear el QR y cobrar. |
| Cajero | Vender y recargar puntos, emitir tickets QR y gestionar la caja asignada. |
| Cocina | Consultar y actualizar las comandas correspondientes a su zona. |
| Control de acceso | Validar credenciales y registrar entradas, salidas y aforo. |

## Productos, cocina y gestión económica

| Decisión | Alcance acordado |
|---|---|
| 21 · Stock | Alimentos, bebidas y bebidas alcohólicas. Unidades, cajas, botellas, barriles y medidas de volumen o peso. Recetas, descuentos de ingredientes, costes y márgenes. Almacenes, barras, traspasos, inventarios, mermas, caducidades y alertas. Control opcional por producto. |
| 22 · Proveedores | Pedidos, entradas, albaranes, facturas, adjuntos, OCR, comparación de precios y previsión de compras. Liquidación de depósitos, sobrantes, envases, fianzas, descuentos, transporte, impuestos y pagos pendientes. |
| 23 · Finanzas | Modo simplificado y contabilidad por partida doble. Tesorería, bancos, cajas, presupuestos, desviaciones, plan contable, asientos, cierres y exportaciones. Aprobaciones, reembolsos, subvenciones, patrocinios, donaciones e informes para asambleas. |
| 29 · Comandas | Venta directa, impresión o pantallas de cocina por zona. Estados, tiempos, modificaciones, alérgenos, numeración, avisos de recogida y pantalla pública. |
| 30 · Móvil | Carta con fotos, precios, disponibilidad y alérgenos. Pedidos para socios e invitados por móvil o QR de mesa, recogida o servicio a mesa, puntos o TPV, seguimiento y control de saturación. Configurable por cábila, evento, establecimiento y horario. |

## Experiencia, comunicación y seguridad

| Decisión | Alcance acordado |
|---|---|
| 24 · Comunicación | Comunicados internos, correo, notificaciones web, actualizaciones de pases, WhatsApp Business y SMS. Segmentación, plantillas, automatizaciones, programación, preferencias, consentimientos y estadísticas según las capacidades del canal. |
| 25 · Marca blanca | Dominio, logotipo, colores, icono de la aplicación, tipografías, fondos, bienvenida, carnets, tickets, correos e informes personalizables. Editor visual con previsualización. |
| 26 · Idiomas | Castellano, valenciano e inglés de inicio. Idiomas adicionales, preferencia del usuario, valores por cábila, edición de traducciones y terminología propia. |
| 27 · Carnets | Apple Wallet, Google Wallet, web y soportes impresos. QR fijo revocable o dinámico según soporte. Fotografía, comprobaciones, PIN para operaciones configuradas, bloqueo y reemisión sin pérdida de saldo. |
| 33 · Acceso | Correo y contraseña, Google, Apple, enlaces de acceso, códigos temporales, passkeys, doble factor y PIN personal para terminales compartidos. Sesiones, dispositivos, cierre remoto, inactividad y registro de actividad. |
| 34 · Privacidad | Fichas y campos configurables, documentos, autorizaciones de menores, firma electrónica, consentimientos, conservación, cifrado, permisos por campo, exportación y solicitudes de supresión. Herramientas de apoyo al cumplimiento del RGPD. |
| 35 · Interfaz | PWA adaptable, modos claro y oscuro y vistas por función. Gestión y estadísticas en administración, monedero en móvil, botones grandes en barra, cobro rápido en caja, comandas legibles y validación visual en accesos. |
| 36 · Nombre | Filà es la marca central elegida. No se ha comprobado la disponibilidad de dominios ni de marca comercial. |

## Administración y funcionamiento técnico

| Decisión | Alcance acordado |
|---|---|
| 20 · Conectividad | Funcionamiento online, con servidor local en la red de la cábila o con terminales aislados. Sincronización posterior. Los cobros bancarios dependerán de la conectividad y del proveedor. |
| 28 · Equipos | Móviles, tabletas, ordenadores, TPV, lectores USB o Bluetooth, impresoras térmicas de 58 y 80 mm, red y cocina, cajones, visores, pantallas y datáfonos compatibles. Agente local en Rust para periféricos que lo requieran. |
| 32 · Comercialización | **Sin cobros por el uso de Filà al inicio.** Preparar planes, módulos, licencias por evento, criterios por número de socios, descuentos y comisiones para activación futura. Los pagos de socios e invitados pertenecen a la operativa de cada cábila. |
| 37 · Superadministración | Altas, suspensión y reactivación, módulos, integraciones, soporte autorizado y auditado, estadísticas anonimizadas, supervisión de sincronizaciones, copias, restauraciones, errores, traducciones, comunicados y demostración. |
| 38 · Desarrollo | Definir la arquitectura y avanzar módulo a módulo. Cada fase incluirá datos, backend, interfaz y pruebas funcionales, con una versión ejecutable para probar los avances. |
| 39 · Infraestructura | Mac y red local, Git, Rust con Axum y SQLx, Next.js con TypeScript, SQLite de inicio y compatibilidad prevista con PostgreSQL. Servidor local Rust con SQLite. Preparación para Docker, entornos separados, despliegues automatizados, almacenamiento compatible con S3 y copias cifradas. Sin contratar servicios externos en esta fase. |
| 40 · Aislamiento | Si un terminal pierde tanto Internet como la conexión local, aplicar la política de la cábila y del evento. Podrá bloquear canjes, asumir un riesgo limitado o usar saldo reservado previamente para uso exclusivo. Conciliar operaciones y detectar conflictos al reconectar. |
| 45 · Demostración | Entorno ficticio independiente y regenerable. El selector de roles de prueba se limitará a la demo. Los datos reales permanecerán separados. |

## Primera demostración

Se han incluido **3 cábilas, 3 temporadas y 500 socios ficticios en total**. Ya hay familias, cobros parciales, stock, ventas, eventos con reservas y estadísticas. Las pruebas incluyen devoluciones y extractos bancarios simulados. Hay soporte para recetas y proveedores. El operador puede crear turnos e invitados con saldo. Quien administra una cábila de ejemplo puede [probar sus roles](guia-local.md#probar-roles-en-una-cábila-ficticia) sin modificar las asignaciones del equipo. El piloto local empieza vacío. El [informe de validación](validacion.md) detalla lo probado y las integraciones pendientes.

### Valores iniciales propuestos para las pruebas

- Liberar puntos tras confirmar el pago completo. En las domiciliaciones, esperar la confirmación bancaria.
- Consumir primero los puntos que caducan antes.
- Calcular proporcionalmente los pagos mixtos, con redondeo monetario configurable.
- Bloquear el gasto de puntos en terminales completamente aislados mientras no se habilite otra política.
- Bloquear el alcohol ante una edad sin verificar. Mantener el bloqueo para menores.
- Exigir doble factor al superadministrador.

### Pruebas que deben poder repetirse

| Prueba | Resultado esperado |
|---|---|
| Pagar una cuota de 300 € con 50 € en efectivo, 100 € domiciliados y 150 € por TPV | Si falta confirmar la domiciliación, los puntos de cuota permanecen bloqueados con la política propuesta. Tras confirmarla, se acreditan una sola vez. |
| Importar dos veces el mismo extracto Norma 43 | No se duplican pagos ni puntos. Una devolución posterior aplica la política elegida y conserva el historial. |
| Abrir el QR web y el ticket impreso de un mismo invitado | Los dos identifican el mismo monedero. El saldo refleja las compras hechas con cualquiera de ellos. |
| Intentar vender alcohol con el QR de un menor que comparte saldo familiar | El terminal bloquea la venta aunque haya saldo suficiente. |
| Cobrar un producto de 5 puntos o 7 € con 3 puntos | Con la política proporcional, el importe pendiente es 2,80 €. |
| Vender un combinado | Se descuentan los ingredientes de la receta en la barra correcta. Una resincronización no repite la venta. |
| Finalizar el turno de caja de un administrador | Termina la asignación temporal y se conservan los permisos administrativos. |
| Desconectar Internet y mantener la red local | Las barras conectadas al servidor local comparten saldo actualizado. Al aislar también una barra de la red local, se aplica su política de aislamiento. |
| Cambiar de cábila y regenerar la demo | Las cuotas, roles y puntos de cada organización permanecen separados. El reinicio de la demo deja intacto el entorno real. |

## Orden de desarrollo acordado

1. Arquitectura, base de datos e infraestructura.
2. Identidad visual y sistema de diseño de Filà.
3. Autenticación, organizaciones, roles y permisos.
4. Superadministración.
5. Socios, familias, temporadas y eventos.
6. Cuotas, pagos y conciliación bancaria.
7. Monederos, puntos, QR y carnets digitales.
8. Productos, almacenes, stock y proveedores.
9. TPV, cajas, camareros y cocina.
10. Invitados, entradas y control de acceso.
11. Turnos y personal.
12. Contabilidad e informes.
13. Comunicaciones y notificaciones.
14. Servidor local, sincronización y periféricos.
15. Pruebas integrales, seguridad y despliegue.

La primera fase deberá tener en cuenta el aislamiento de datos, el trabajo sin conexión y el cambio de motor de base de datos. Cada integración externa se comprobará con su proveedor o dispositivo antes de considerarla operativa.
