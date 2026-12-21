<p align="center">
  <img src="docs/imagenes/portada.svg" alt="Filà · Gestión de cábilas, comparsas y asociaciones" width="100%">
</p>

<p align="center">
  <a href="https://github.com/KRAM-PRO/fila/releases/download/v0.15.4/Fila-0.15.4-Linux-x86_64.run"><img src="docs/imagenes/descargar.svg" alt="Descargar Filà para Linux x86-64" width="302"></a>
  <br>
  <sub><strong>0.15.4 · Versión de prueba</strong> &nbsp;·&nbsp; 62 MiB &nbsp;·&nbsp; <a href="docs/linux.md">Guía de Linux</a> &nbsp;·&nbsp; <a href="https://github.com/KRAM-PRO/fila/releases/download/v0.15.4/Fila-0.15.4-Linux-x86_64.run.sha256">SHA-256</a> &nbsp;·&nbsp; <a href="https://github.com/KRAM-PRO/fila/releases/tag/v0.15.4">Notas de versión</a></sub>
</p>

<p align="center">
  <a href="#cuotas-y-puntos">Cuotas y puntos</a> ·
  <a href="#barra-y-cocina">Barra y cocina</a> ·
  <a href="#banco-y-tesorería">Banco y tesorería</a> ·
  <a href="#la-vida-de-la-cábila">La vida de la cábila</a> ·
  <a href="#licencia">Licencia</a>
</p>

**Filà** reúne el censo, las cuotas familiares, el carnet digital y las ventas de barra. Cada cábila tiene su propio escudo, colores, equipo, calendario y tesorería. Una persona puede pertenecer a varias entidades y mantener saldos y permisos independientes.

La aplicación funciona en móvil y escritorio. Incluye una **demo con 500 socios ficticios** repartidos en tres cábilas y un **piloto vacío** con datos y claves independientes. Hay instaladores para [Linux x86-64](docs/linux.md) y [macOS con Apple Silicon](docs/guia-local.md#empezar-con-el-instalador-de-mac).

## Cuotas y puntos

Una familia comparte una cuota de **300 €** que incluye **150 puntos**. Cada integrante tiene su propio QR. La cábila admite varios métodos de pago y exige confirmación bancaria para las domiciliaciones.

| Movimiento | Pagado y confirmado | Puntos disponibles |
|---|---:|---:|
| La familia entrega 50 € en efectivo | 50 € | 0 |
| Se envía un recibo de 100 € al banco | 50 € | 0 |
| Se confirma un pago de 150 € con tarjeta | 200 € | 0 |
| El banco confirma los 100 € del recibo | **300 €** | **150** |

La administración fija los importes por adulto y menor, descuentos, plazos, prórrogas y recargos. El titular puede compartir los puntos, repartirlos o combinar ambas opciones. También puede limitar consumos por día o producto y consultar los movimientos de cada carnet.

## Barra y cocina

El camarero prepara el pedido y lee el QR. Filà comprueba el saldo, la edad y las existencias. Al cobrar, descuenta los ingredientes y envía la comanda a cocina. El cliente puede seguir su número de pedido en la pantalla de recogida.

<p align="center">
  <a href="docs/imagenes/barra.png"><img src="docs/imagenes/barra.png" width="69%" alt="Terminal de barra con carta de productos y cobro mixto"></a>
  &nbsp;
  <a href="docs/imagenes/cocina.png"><img src="docs/imagenes/cocina.png" width="26.4%" alt="Comandas, notas y alérgenos en el móvil de cocina"></a>
</p>

- **Caja** admite puntos, efectivo, tarjeta simulada y pagos mixtos. Incluye apertura, arqueo, tickets, devoluciones y reposición de existencias.
- **Invitados** pueden adquirir puntos en la web de prueba o en caja y usar el QR en el móvil o en un ticket de 58 u 80 mm.
- **Almacén** controla recetas, costes, lotes, caducidades, mínimos, traspasos y mermas por ubicación. Permite comparar proveedores y registrar pedidos, albaranes y fianzas.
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
| [Domiciliaciones y extractos](docs/bancos.md) | Registrar mandatos, preparar remesas SEPA Core de prueba, importar Norma 43 y revisar avisos XML camt.053, camt.054 y pain.002. |
| [TPV de cuotas](docs/tpv.md) | Elegir Redsys con tarjeta y Bizum o Stripe Checkout con tarjeta, retomar pedidos y comprobar la autorización firmada en el entorno de pruebas. |
| Contabilidad | Llevar un diario simplificado o por partida doble, controlar presupuestos y deudas, registrar subvenciones y patrocinios y preparar el informe de la asamblea. |
| Temporadas | Renovar familias, conservar carnets, comparar socios, cuotas, importes cobrados y consumo de puntos y empezar el ejercicio con saldo nuevo. |

## La vida de la cábila

<details>
<summary><strong>Socios, carnets y privacidad</strong></summary>

Altas manuales, invitaciones por enlace o QR, solicitudes con aprobación e importación de Excel o CSV. El carnet admite fotografía, PIN, QR fijo o temporal, bloqueo, reemisión e impresión. Los usuarios pueden consultar el origen y la caducidad de sus puntos, recargar y solicitar transferencias.

Cada entidad gestiona campos privados, documentos, autorizaciones de menores y plazos de conservación. Los titulares pueden consultar, exportar o retirar sus respuestas. El acceso admite segundo factor, llaves de acceso compatibles y cierre remoto de sesiones.

</details>

<details>
<summary><strong>Equipo, turnos y eventos</strong></summary>

Los perfiles de administración central, administración de cábila, socio, invitado, camarero, cajero, cocina y acceso se pueden combinar. Un administrador puede trabajar en caja solo los días asignados. El calendario gestiona disponibilidad, vacantes, relevos, fichajes y horas realizadas.

La agenda incluye reservas, entradas, invitaciones, control de aforo, horarios y reentradas. El personal de acceso comprueba el estado del carnet y la cuota sin ver el saldo.

</details>

<details>
<summary><strong>Identidad, avisos y dispositivos</strong></summary>

Cada cábila elige su paleta, sube un escudo en imagen o SVG y adapta los nombres del menú. Hay modos claro y oscuro y menús en castellano, valenciano e inglés. Los formularios siguen en castellano.

El buzón incluye plantillas, avisos de cuota y turnos, programación y preferencias por canal. En una pantalla previamente abierta se pueden reservar puntos para canjes sin conexión y conciliar las ventas al recuperar la red. Se admiten lectores de teclado y un programa local para tickets ESC/POS, visores y cajones.

</details>

<details>
<summary><strong>Administración central y copias</strong></summary>

El equipo central activa módulos, supervisa sesiones e indicadores agregados y presta soporte temporal con autorización y registro de actividad. Las copias locales de SQLite se cifran y se pueden verificar y restaurar en un archivo separado. Se pueden preparar planes por temporada, socio o evento. La facturación de Filà permanece desactivada.

</details>

### Alcance de la versión de prueba

El [informe de validación](docs/validacion.md) recoge los recorridos comprobados. Los ficheros bancarios se procesan localmente y la presentación de remesas es simulada. La demo incluye TPV de cuotas de prueba. Las recargas y los pagos con tarjeta en barra se simulan. El piloto mantiene el TPV desactivado. Apple Wallet, Google Wallet, los envíos externos y los periféricos requieren credenciales o equipos compatibles y validación con cada proveedor.

## Licencia

Filà se publica con una [licencia de código visible y uso no comercial](LICENSE). Puedes consultar, modificar, utilizar y compartir gratuitamente el programa, incluidos los forks, respetando las condiciones de la licencia y conservando los avisos de titularidad y procedencia.

**Solo Kram Sistemas e Integraciones SL puede cobrar por Filà**, por sus versiones derivadas o por servicios específicos como alojamiento, instalación, personalización, mantenimiento y soporte. Esta reserva se mantiene aunque la empresa ofrezca Filà gratuitamente.

Las cábilas y asociaciones pueden gestionar sus propios ingresos, incluidas cuotas, entradas y consumiciones. Los [componentes de terceros](docs/terceros.md) conservan sus respectivas licencias.
