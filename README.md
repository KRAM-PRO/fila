# Filà

Filà ayuda a cábilas, comparsas y asociaciones a gestionar socios, cuotas familiares y consumiciones en una misma aplicación. Cada entidad tiene su propio equipo, catálogo, calendario de cobros e identidad visual.

## Características

### Socios, familias y cuotas

La administración puede dar de alta a una familia, añadir integrantes y gestionar bajas sin perder el historial. Cada cábila elige si admite altas manuales, importaciones de Excel o CSV, invitaciones personales y solicitudes con aprobación. Los enlaces y códigos QR se pueden compartir desde la aplicación o mediante el cliente de correo del equipo.

Una cuota puede cubrir a una persona o a toda una familia. La cábila fija el importe, los puntos que concede, las fechas de cobro y los métodos de pago admitidos. Los socios pueden consultar lo que han pagado y cuánto les queda pendiente.

Los puntos se desbloquean cuando se confirma el pago completo. Por ejemplo, una familia con una cuota de 300 € y 150 puntos puede pagar en tres plazos de 100 €. Al completar el tercer pago, sus integrantes disponen de los 150 puntos compartidos y cada uno se identifica con su propio carnet.

### Cobros y banco

- Pago de cuotas con tarjeta en Stripe Checkout o con tarjeta y Bizum en Redsys, en entornos de pruebas. Cada cábila configura su terminal. El pedido se puede retomar y el recibo espera una autorización firmada antes de liberar puntos.
- Tipos de cuota con importes por adulto y menor, descuentos y puntos. Pago único, plazos fijos o aportaciones libres.
- Calendario de cobro con días de gracia, recargos y prórrogas individuales.
- Recibos con seguimiento de los importes por cobrar, pendientes de confirmación y confirmados. Las devoluciones conservan el historial y permiten reintentar el cobro.
- Cuentas de cobro, registro de mandatos firmados y descarga de remesas SEPA Core de prueba en XML. Cada cuenta puede solicitar apuntes individuales, agrupados o según convenio.
- Importación de extractos en euros con Norma 43, detección de duplicados y conciliación manual o automática por referencia e importe. Revisión de abonos agrupados con desglose por familia.
- Vista previa de extractos y avisos bancarios XML compatibles (camt.053, camt.054 y pain.002). Revisión de rechazos y devoluciones antes de aplicarlos a las cuotas y los puntos.

### Temporadas y eventos

Cada cábila define su calendario y prepara la siguiente temporada mientras la actual sigue abierta. Puede renovar a todos los socios activos o elegir las familias que continúan. Los números de socio y los carnets se conservan. Los pagos y el saldo de puntos empiezan a cero.

La agenda muestra la fecha, la hora, el lugar y las plazas disponibles de cada evento. Los socios adultos pueden reservar su plaza y los responsables pueden gestionar las de los menores a su cargo. La administración puede consultar las inscripciones y comparar socios activos, cuotas, importes cobrados y puntos consumidos entre temporadas.

### Carnet digital, barra y stock

- El carnet muestra el código QR, los puntos disponibles y los movimientos de la cuota.
- El camarero selecciona los artículos y escanea el QR con la cámara o un lector.
- La venta actualiza el saldo y las existencias en la misma operación. Filà impide cobrar si faltan puntos o stock y bloquea la venta de alcohol a menores.
- El personal de acceso puede validar el carnet y consultar el estado de la cuota sin ver el saldo.

### Equipo e identidad de cada cábila

Una persona puede pertenecer a varias cábilas y tener permisos diferentes en cada una. Filà distingue ocho perfiles de acceso, desde superadministración y administración hasta socio, invitado, camarero, cajero, cocina y control de acceso.

El equipo puede combinar roles, delegar funciones concretas e invitar a nuevos usuarios. Las cuentas admiten doble factor, llaves de acceso en navegadores compatibles y cierre remoto de sesiones. Los terminales compartidos permiten cambiar de turno con un PIN personal.

Cada entidad puede elegir colores, cargar su escudo como imagen o SVG y personalizar los nombres del menú. Cada usuario puede elegir castellano, valenciano o inglés para los menús de cada cábila. Los formularios y las instrucciones siguen en castellano. La interfaz se adapta al móvil y al escritorio y ofrece modo claro y oscuro.

### Privacidad y documentos

Cada cábila puede solicitar datos adicionales, PDF, consentimientos y autorizaciones de menores. Los campos tienen un plazo de conservación y pueden ser privados o compartirse con administración. El titular puede consultar sus respuestas, retirarlas, descargarlas o pedir su supresión.

### Monederos y pases

Una familia puede utilizar un fondo común, distribuirlo en saldos individuales o combinar las dos modalidades. El titular asigna puntos y fija límites diarios y restricciones por producto. La cábila decide si permite recargas con la cuota pendiente, cómo se aplican las bonificaciones y qué puntos pueden transferirse.

Cada socio puede consultar el origen y la caducidad de sus puntos, solicitar un envío y confirmar transferencias. El carnet admite fotografía, PIN de compra, QR fijo o temporal, bloqueo, reemisión e impresión. La emisión para Apple Wallet y Google Wallet requiere configurar las credenciales de cada proveedor.

### Almacenes y proveedores

Las barras y almacenes tienen existencias independientes. Filà permite registrar envases, unidades, mililitros y gramos, preparar recetas y calcular costes y márgenes. Cada venta descuenta los ingredientes disponibles en la ubicación elegida. El personal puede consultar lotes, caducidades, mínimos, recuentos, traspasos y mermas.

La administración puede comparar precios, preparar pedidos, registrar albaranes, adjuntar documentos, revisar el texto reconocido en macOS y liquidar fianzas, sobrantes y pagos. La previsión semanal se basa en los consumos registrados durante los últimos 30 días.

### Caja, comandas y pedidos móviles

El terminal admite puntos, efectivo, tarjeta simulada y pagos mixtos, con equivalencia y redondeo configurables. Cada ubicación puede abrir una caja, registrar un fondo inicial, consultar y reimprimir tickets y cerrar con un arqueo. La administración puede devolver una venta y decidir si repone las existencias.

Los socios pueden consultar la carta y los alérgenos, pedir desde el móvil o abrir el enlace QR de una mesa. La cocina recibe comandas por zona y puede modificar las indicaciones y actualizar el estado de cada preparación. La pantalla de recogida muestra los números de pedido sin identificar a los clientes.

### Invitados y control de accesos

- Venta simulada de puntos en caja y por web, con monedero anónimo, correo opcional o vinculación a una cuenta.
- Consulta, recarga y consumo con un mismo QR en pantalla o ticket de 58 u 80 mm. Tarifas propias y verificación de edad en caja, con pulsera o antes de cada venta.
- Entradas gratuitas, de pago e invitaciones con venta anticipada. Control de aforo, horarios, cuota, salidas y reentradas por evento.

### Turnos y fichajes

- Calendario por persona, día, horario, evento y ubicación. Disponibilidad, vacantes, inscripción voluntaria y relevos con aprobación y control de solapamientos.
- Asignación temporal de funciones de caja, barra, cocina y acceso. Un administrador puede limitar sus turnos de caja sin perder sus ajustes.
- Avisos en el calendario, fichajes e informe de horas previstas y realizadas con exportación CSV.

### Tesorería e informes

- Registro simplificado o por partida doble, plan de cuentas, caja, banco y deudas con proveedores. Integración de cobros confirmados, ventas, entradas, recargas y compras.
- Presupuestos y desviaciones, patrocinios, donaciones, subvenciones y solicitudes de reembolso con revisión por otra persona.
- Diario con rectificaciones, cierres y reapertura justificada. Exportaciones CSV e informe imprimible para la asamblea.

### Comunicaciones

- Buzón interno, avisos del navegador con la web abierta, plantillas y programación por cábila, grupo o función.
- Avisos automáticos de cuota pendiente, próxima caducidad de puntos y comienzo de turno. Preferencias personales, retirada de consentimiento y estadísticas por canal.
- Cola para correo, SMS, WhatsApp Business y actualizaciones de pases mediante un relé externo configurable. Estos canales necesitan proveedor y credenciales.

### Red local y terminales aislados

- Acceso local opcional por HTTPS. Canjes de puntos en una pantalla previamente abierta, con bloqueo inicial, riesgo limitado o saldo reservado por dispositivo.
- Cola local con confirmación en el servidor, detección de conflictos y protección frente a reenvíos.
- Entrada por lectores de teclado y agente local para tickets ESC/POS, comandas, visores de texto y cajones. La conexión física depende del equipo.

### Aplicación para Mac

El instalador para Mac con Apple Silicon reúne el servidor, la web y la base de datos local. Al abrir Filà puedes elegir una demo con tres cábilas y 500 socios ficticios o un piloto vacío para crear tu primera cábila. Cada entorno guarda sus datos y sus claves por separado. Ambos están destinados a pruebas.

### Administración de la plataforma

- Alta, suspensión y reactivación de cábilas, con módulos configurables por entidad.
- Indicadores globales de socios y cuotas sin mostrar datos personales.
- Soporte temporal autorizado por la cábila y registro de las consultas.
- Comunicados internos para una entidad o para todas, con fecha de caducidad.
- Seguimiento de sesiones pendientes de actualización, actividad y errores.
- Copias locales cifradas y restauración en un archivo independiente.
- Borradores de plan por temporada, socio o evento. La facturación de Filà permanece desactivada.

**Alcance de las pruebas.** La demo usa un simulador local por defecto. En cuotas se puede activar el TPV de pruebas de Redsys o Stripe. El envío de remesas, los pagos de barra y las recargas siguen siendo simulaciones. El piloto mantiene el TPV desactivado. Los cobros reales, la validación de pases con los emisores y la sincronización entre servidores están pendientes.

## Licencia

Filà se publica con una [licencia de código visible y uso no comercial](LICENSE). Puedes consultar, modificar, utilizar y compartir gratuitamente el programa, incluidos los forks, respetando las condiciones de la licencia y conservando los avisos de titularidad y procedencia.

**Solo Kram Sistemas e Integraciones SL puede cobrar por Filà**, por sus versiones derivadas o por servicios específicos como alojamiento, instalación, personalización, mantenimiento y soporte. Esta reserva se mantiene aunque la empresa ofrezca Filà gratuitamente.

Las cábilas y asociaciones pueden gestionar sus propios ingresos, incluidas cuotas, entradas y consumiciones. Los [componentes de terceros](docs/terceros.md) conservan sus respectivas licencias.
