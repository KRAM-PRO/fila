<p align="center">
  <img src="docs/imagenes/portada.svg" alt="Filà · Gestión de cábilas, comparsas y asociaciones" width="100%">
</p>

<p align="center">
  <a href="https://github.com/KRAM-PRO/fila/releases/download/v1.0.0/Fila-1.0.0-Linux-x86_64.run"><img src="docs/imagenes/descargar.svg" alt="Descargar Filà para Linux x86-64" width="302"></a>
  <br>
  <strong>Filà 1.0.0 · Producción · Linux x86-64</strong>
  <br>
  <sub>69,3 MiB &nbsp;·&nbsp; <a href="docs/linux.md">Instalar en producción</a> &nbsp;·&nbsp; <a href="https://github.com/KRAM-PRO/fila/releases/download/v1.0.0/Fila-1.0.0-Linux-x86_64.run.sha256">SHA-256</a> &nbsp;·&nbsp; <a href="https://github.com/KRAM-PRO/fila/releases/tag/v1.0.0">Notas de versión</a></sub>
</p>

<p align="center">
  <a href="#despliegue-en-producción">Instalación</a> ·
  <a href="#cuotas-y-puntos">Cuotas y puntos</a> ·
  <a href="#barra-y-cocina">Barra y cocina</a> ·
  <a href="#banco-y-tesorería">Banco y tesorería</a> ·
  <a href="#la-vida-de-la-cábila">La vida de la cábila</a> ·
  <a href="ROADMAP.md"><strong>Roadmap</strong></a>
</p>

**Filà** reúne el censo, las cuotas familiares, el carnet digital y las ventas de barra. Cada cábila tiene su propio escudo, colores, equipo, calendario y tesorería. Una persona puede pertenecer a varias entidades y mantener saldos y permisos independientes.

La cábila gestiona su propia instalación. Socios y personal acceden desde el móvil o el ordenador con el navegador. El acceso, la tienda de invitados, el pago de pedidos y la pantalla de recogida ofrecen castellano, valenciano e inglés. Cada persona puede [elegir su idioma](docs/produccion.md#idiomas-y-textos) por cábila. La administración puede añadir idiomas y adaptar términos como «Socios» o «Mi carnet».

## Despliegue en producción

[**Instalar Filà en Linux x86-64**](docs/linux.md) · [Configurar TPV, Wallet y avisos](docs/produccion.md) · [Trabajar con Caja Rural](docs/bancos.md#caja-rural-y-ruralvía)

1. **Instala el paquete** en el servidor. Incluye la aplicación web, el servidor Rust, SQLite y las plantillas para systemd y Nginx. Puedes elegir PostgreSQL antes del primer arranque.
2. **Crea la cuenta administradora** por acceso local o túnel SSH. Activa el segundo factor y guarda los códigos de recuperación.
3. **Publica tu dominio** con HTTPS, crea la primera cábila y configura cuotas, medios de pago y responsables.

La [guía paso a paso](docs/linux.md) incluye comandos, rutas y permisos. En servidores con systemd puedes [actualizar con copia cifrada](docs/linux.md#actualizar-con-copia-cifrada) y conservar la versión anterior.

## Cuotas y puntos

La cábila puede configurar [tramos de edad, suplementos y descuentos](docs/produccion.md#cuotas-por-edad-y-descuentos). Antes del primer cobro, la administración revisa el importe y los puntos que aporta cada tramo. El titular puede consultar el desglose y [elegir un plan](docs/produccion.md#planes-de-pago-a-elección-del-titular) entre los que ofrezca la cábila. Puede comparar el pago único, las aportaciones libres y los calendarios de hasta 24 plazos.

Una familia comparte una cuota de **300 €** que incluye **150 puntos**. Cada integrante tiene su propio QR. La cábila admite varios métodos de pago y exige confirmación bancaria para las domiciliaciones.

| Movimiento | Pagado y confirmado | Puntos disponibles |
|---|---:|---:|
| La familia entrega 50 € en efectivo | 50 € | 0 |
| Se envía un recibo de 100 € al banco | 50 € | 0 |
| Se confirma un pago de 150 € con tarjeta | 200 € | 0 |
| El banco confirma los 100 € del recibo | **300 €** | **150** |

La administración fija los importes por adulto y menor, descuentos, plazos, prórrogas y recargos. El titular puede compartir los puntos, repartirlos o combinar ambas opciones. También puede limitar consumos por día o producto y consultar los movimientos de cada carnet.

**[Transferir puntos](docs/produccion.md#transferencias-de-puntos)** permite enviarlos o pedirlos por QR, número de socio o alias voluntario. Al abrir una propuesta, la cifra se amplía y muestra el desglose por origen y caducidad. La otra persona confirma desde su cuenta. Cada cábila decide quién puede transferir y fija los límites diarios.

**[Acceso familiar](docs/produccion.md#cuentas-supervisadas)** permite que el titular gestione los carnets de menores o autorice una cuenta propia a partir de la edad que fije la cábila. Puede retirar la autorización y renovar el QR sin perder el saldo.

**Para enseñar el carnet en la barra**, toca el QR. Se amplía sobre el fondo desenfocado y, si usas un código temporal, sigue renovándose mientras está abierto. Toca otra vez para volver al carnet. También puedes [ampliar los QR](docs/produccion.md#navegación-y-lectura-del-carnet) de invitados, entradas, invitaciones, mesas y pagos.

## Barra y cocina

En la carta móvil, toca la foto para ampliar el producto y consultar los alérgenos registrados sin modificar el pedido.

El camarero prepara el pedido y lee el QR. Filà comprueba el saldo, la edad y las existencias. Al cobrar, descuenta los ingredientes y envía la comanda a cocina. El cliente puede seguir su pedido desde el móvil o consultar su número en la pantalla de recogida.

En **[Cocina](docs/produccion.md#comandas-y-recogida)** puedes buscar por número o mesa y corregir las indicaciones de un artículo. La zona afectada recibe el cambio en pantalla y en su impresora automática. El personal confirma la última versión antes de marcar la comanda como lista.

<p align="center">
  <a href="docs/imagenes/barra.png"><img src="docs/imagenes/barra.png" width="69%" alt="Terminal de barra con carta de productos y cobro mixto"></a>
  &nbsp;
  <a href="docs/imagenes/cocina.png"><img src="docs/imagenes/cocina.png" width="26.4%" alt="Comandas, notas y alérgenos en el móvil de cocina"></a>
</p>

- **Caja** admite puntos, efectivo y [pagos mixtos por TPV](docs/produccion.md#pedidos-por-tpv). El [arqueo integrado](docs/produccion.md#arqueo-integrado) reúne el efectivo de barra, cuotas, recargas y entradas. Toca el importe previsto para ver e imprimir el desglose.
- **[Canjes sin conexión](docs/produccion.md#canjes-sin-conexión)** permiten trabajar con saldo reservado o con un límite de riesgo. El camarero puede [guardar una carta cifrada](docs/produccion.md#reabrir-la-barra-durante-un-corte) para reabrirla durante un corte. Al reconectar puede sincronizar las ventas en bloque y recuperar los tickets. Administración revisa las incidencias.
- **Invitados** pueden [comprar y recargar puntos](docs/produccion.md#recargas-por-tpv) en la web sin crear cuenta o acudir a caja. Un enlace privado recupera el QR. El móvil y el ticket térmico de 58 u 80 mm comparten el mismo saldo.
- **[Impresión directa](docs/produccion.md#impresión-directa-con-el-agente-local)** envía tickets a impresoras de 58 u 80 mm, separa comandas por zona y muestra importes en el visor. El cajero puede imprimir el QR privado de una entrada o un monedero desde la ficha.
- **Almacén** controla recetas, costes, lotes, caducidades, mínimos, traspasos y mermas por ubicación. Permite comparar proveedores y [recibir un pedido por lotes](docs/produccion.md#compras-y-devoluciones-a-proveedores). [Lee facturas y albaranes en el servidor](docs/produccion.md#lectura-local-de-facturas-y-albaranes), amplía cada página y revisa referencias, lotes y fechas antes de guardarlos. Consulta vencimientos y sigue la devolución de envases y fianzas.
- **Pedidos móviles** permiten consultar la carta y los alérgenos, identificar la mesa por QR y seguir la preparación. La venta de alcohol a menores está bloqueada.

## Banco y tesorería

La tesorería puede conciliar un único abono de **100 €** con dos recibos de **40 € y 60 €**. Si el banco devuelve el primero, Filà conserva el segundo y registra el ajuste en el historial de la familia afectada.

<p align="center">
  <a href="docs/imagenes/banco.png"><img src="docs/imagenes/banco.png" width="69%" alt="Extractos de varias entidades y revisión de una remesa"></a>
  &nbsp;
  <a href="docs/imagenes/temporadas.png"><img src="docs/imagenes/temporadas.png" width="26.4%" alt="Comparativa entre temporadas y agenda de eventos"></a>
</p>

| Función | Qué permite hacer |
|---|---|
| [Domiciliación SEPA online](docs/produccion.md#domiciliación-sepa-con-stripe) | El socio autoriza en Stripe cada pago de su cuota. Filà muestra si el cargo está en trámite, se ha cobrado o se ha devuelto y aplica la regla de puntos de la cábila. |
| [Domiciliaciones y extractos](docs/bancos.md) | Solicitar y revisar mandatos firmados en PDF, preparar remesas SEPA Core, guardar la referencia de presentación, importar Norma 43 por cuenta o en conjunto y revisar avisos XML camt.053, camt.054 y pain.002. |
| [Recepción automática de Norma 43](docs/bancos.md#recepción-automática-de-norma-43) | Recibir extractos que el proveedor deposita en una carpeta por cuenta. Elegir entre importar para revisión o conciliar abonos individuales de remesas presentadas. Consultar el historial de ficheros. |
| [Caja Rural y Ruralvía](docs/bancos.md#caja-rural-y-ruralvía) | Reconocer las 30 cajas del grupo por el IBAN, preparar el XML para N19 y conciliar el extracto de la cuenta elegida. El responsable firma la remesa en Ruralvía Empresas. |
| [TPV de cuotas](docs/produccion.md#tpv-de-cuotas) | Cobrar cuotas completas o parciales con Redsys, Bizum si está contratado o Stripe Checkout. Cada cábila activa su propio comercio. Las autorizaciones llegan por notificación firmada. |
| [Pedidos por TPV](docs/produccion.md#pedidos-por-tpv) | Pagar desde la carta móvil, escanear el QR de la barra o usar un [datáfono Stripe Terminal](docs/produccion.md#datáfonos-stripe-terminal). Filà reserva los productos y los puntos, y envía el pedido a cocina cuando llega la confirmación del comercio. |
| [Entradas por TPV](docs/produccion.md#entradas-por-tpv) | Abrir la venta anticipada por evento, reservar aforo durante el pago y emitir el QR de acceso tras la confirmación del comercio. |
| [Recargas por TPV](docs/produccion.md#recargas-por-tpv) | Autorizar las ventas de puntos a socios e invitados por separado en cada temporada. Consultar pedidos, revisar incidencias y acreditar puntos tras la confirmación del proveedor. |
| [Reembolsos de gastos](docs/produccion.md#reembolsos-de-gastos) | Presentar justificantes, revisar solicitudes, registrar pagos parciales por banco o caja, consultar el saldo pendiente y exportar las solicitudes a CSV. |
| Contabilidad | Llevar un diario simplificado o por partida doble, controlar presupuestos y deudas, registrar subvenciones y patrocinios y preparar el informe de la asamblea. |
| Temporadas | Renovar familias, conservar carnets y comparar socios, cuotas, puntos, ingresos y gastos entre temporadas. Exportar el diario a CSV. |

## La vida de la cábila

<details>
<summary><strong>Socios, carnets y privacidad</strong></summary>

Altas manuales, invitaciones por correo, enlace o QR, solicitudes con aprobación e importación de Excel o CSV. El carnet admite fotografía, PIN, QR fijo o temporal, bloqueo, reemisión e impresión. Los socios pueden comprar puntos por importe o paquete, consultar su saldo y revisar los movimientos. Las recargas se contabilizan por separado de los puntos de cuota. Los pases de Apple Wallet y Google Wallet se configuran con las [credenciales de cada emisor](docs/produccion.md#certificados-para-los-pases). Cada socio adulto puede guardar su carnet con saldo actualizado en [Apple Wallet](docs/produccion.md#actualizaciones-de-apple-wallet) y [Google Wallet](docs/produccion.md#saldo-actualizado-en-google-wallet). Los avisos en el pase se autorizan por separado desde Comunicaciones. El panel de plataforma muestra el estado de Wallet y avisa cuando quedan 30 días o menos para renovar los certificados de Apple.

Cada entidad gestiona campos privados, documentos y plazos de conservación. Puede exigir una [llave de acceso para consentimientos y autorizaciones de menores](docs/produccion.md#autorizaciones-y-privacidad). Los titulares pueden descargar justificantes, retirar sus respuestas y [exportar sus datos personales](docs/produccion.md#descargar-mis-datos) por cábila. También pueden [solicitar la supresión de datos](docs/produccion.md#solicitudes-de-supresión), seguir la revisión y guardar la respuesta incluso después de una baja.

Cada titular puede entrar con contraseña, una llave compatible o un [enlace o código de un solo uso por correo](docs/produccion.md#acceso-e-invitaciones-por-correo). En **Mi cuenta** también puede [vincular Google o Apple](docs/produccion.md#acceso-con-google-y-apple) y utilizar esa identidad en su siguiente acceso. El segundo factor se mantiene en las cuentas que lo han activado. El titular puede consultar las sesiones y cerrarlas a distancia.

</details>

<details>
<summary><strong>Equipo, turnos y eventos</strong></summary>

Los perfiles de administración central, administración de cábila, socio, invitado, camarero, cajero, cocina y acceso se pueden combinar. Un administrador puede trabajar en caja solo los días asignados. El calendario gestiona disponibilidad, vacantes, relevos, fichajes y horas realizadas.

En [Estado de servicios](docs/produccion.md#estado-de-servicios-y-soporte) la cábila consulta las incidencias de cobro, banco, comunicaciones, impresión y sincronización. Puede compartir estos recuentos con soporte durante 30 minutos. El panel central muestra la actividad de las tareas del servidor.

La agenda incluye reservas, entradas, invitaciones, control de aforo, horarios y reentradas. El socio o invitado registrado puede comprar su entrada desde su cuenta. En caja puede pagar con el móvil y recoger el ticket impreso. El personal de acceso comprueba el estado del carnet y la cuota sin ver el saldo.

</details>

<details>
<summary><strong>Identidad, avisos y dispositivos</strong></summary>

El [editor de identidad](docs/produccion.md#identidad-de-la-cábila) permite subir un escudo en imagen o SVG y elegir tipografía, fondos, colores y diseño del carnet. Cada cábila puede personalizar su bienvenida, los tickets, la firma de correo y los informes de asamblea con vista previa. También puede usar su propio dominio de entrada y adaptar los nombres del menú. Hay modos claro y oscuro y menús en castellano, valenciano e inglés. Algunos formularios, informes y avisos siguen en castellano. El [roadmap](ROADMAP.md) detalla las traducciones pendientes.

El buzón incluye plantillas, programación y preferencias por canal. Los [recordatorios por temporada](docs/produccion.md#recordatorios-por-temporada) avisan antes de cada vencimiento, cuando un plazo queda pendiente, al acercarse la caducidad de puntos y antes de cada turno. La cábila puede calcular el alcance antes de activarlos y cada persona elige qué avisos silenciar. Con [Web Push](docs/produccion.md#avisos-web-push), cada persona puede recibir avisos con Filà cerrada, elegir si muestra el contenido en la pantalla bloqueada y desvincular un dispositivo a distancia.

En **Comunicaciones** puedes [calcular el alcance de un comunicado](docs/produccion.md#alcance-de-los-comunicados) antes de publicarlo. Selecciona reservas, entradas o personal de un evento. Consulta las lecturas confirmadas por cuenta y exporta el informe por canal a CSV.

Para las campañas de correo puedes elegir [Resend o un relé HTTPS](docs/produccion.md#correo-directo-con-resend). El administrador consulta el estado de los envíos, las referencias del proveedor y las incidencias. Para [SMS y WhatsApp Business](docs/produccion.md#sms-y-whatsapp-business-con-twilio), cada cábila puede elegir Twilio o su propio relé. El formulario muestra una vista previa del mensaje y el panel distingue envío, entrega y lectura cuando el proveedor los confirma. En una pantalla previamente abierta se pueden reservar puntos para canjes sin conexión y conciliar las ventas al recuperar la red. Los lectores USB o Bluetooth pueden escribir el QR como un teclado. La apertura de cajón requiere autorización local.

</details>

<details>
<summary><strong>Administración central y copias</strong></summary>

El equipo central activa módulos, supervisa sesiones e indicadores agregados y presta soporte temporal con autorización y registro de actividad. Las copias locales de SQLite se cifran y se pueden verificar y restaurar en un archivo separado. En Linux puedes [programar copias completas](docs/linux.md#programar-la-copia-completa) con parada del servicio, consultar el último resultado y [recuperar el perfil y la base en otro equipo](docs/linux.md#recuperar-en-un-equipo-aislado) con SQLite o PostgreSQL. Si administras un depósito [compatible con S3](docs/linux.md#archivar-copias-completas-en-s3), puedes enviar las copias cifradas, consultar la confirmación y [descargar una copia por su huella](docs/linux.md#descargar-una-copia-externa).

Se pueden preparar planes por temporada, socio o evento. La facturación de Filà permanece desactivada.

</details>
