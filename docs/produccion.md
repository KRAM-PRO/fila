# Servicios de producción · Filà 0.15.45 Beta

[Despliegue en Linux](linux.md) · [Domiciliaciones, Caja Rural y conciliación](bancos.md)

Los servicios son opcionales. Empieza con el dominio HTTPS activo. Cada cábila puede trabajar con efectivo y domiciliaciones sin configurar una pasarela de pago. Los ajustes generales se guardan en `/etc/fila/fila.env`, propiedad de `root` con modo `0600`. Cambia las variables mediante `sudoedit` y reinicia el servicio con `sudo systemctl restart fila`.

## Identidad de la cábila

Abre **Configuración** en la temporada activa con una cuenta que pueda modificar los ajustes. El diseño se comparte entre las temporadas de esa cábila. Cada entidad conserva sus propios textos, colores y emblema.

1. En **Icono y color** selecciona un símbolo o sube un PNG, JPEG, WebP o SVG estático de hasta 2 MB. Para los SVG, convierte los textos a trazados y evita filtros, scripts e imágenes incrustadas. Filà conserva una copia en PNG de 512 × 512. Guarda el original por separado.
2. En **Diseño y textos** elige la tipografía, el fondo y un mensaje breve. La bienvenida aparece en la vista inicial al entrar en la cábila y en la tienda de invitados. Es un texto público. Evita datos privados.
3. En **Carnet de socio** elige el motivo del carnet web, el título y un color. **Vincular al principal** permite que el carnet adopte los futuros cambios de color de la cábila. El título y el color se incluyen en los nuevos pases de Apple y Google Wallet. Los pases que ya se guardaron en el teléfono pueden necesitar una nueva emisión.
4. En **Documentos y comunicaciones**, selecciona **Ticket**, **Correo** o **Informe** en la vista previa. El pie del ticket se imprime en ventas, monederos de invitados y entradas, tanto en el navegador como al exportar a ESC/POS. El texto se añade a la impresión actual, también al reimprimir un ticket antiguo. El encabezado del informe se muestra en **Asamblea**.
5. La firma de correo se incorpora al cuerpo del mensaje cuando el proceso de envíos recoge una campaña de correo. Para evitar firmas duplicadas, retira primero la firma de las plantillas existentes. Los demás canales conservan el mensaje original.
6. Pulsa **Guardar cambios** para aplicar los ajustes de todas las pestañas. **Deshacer** recupera los últimos valores guardados. Si otra persona ha modificado la configuración mientras editabas, recarga la página y vuelve a aplicar tus cambios.

### Dominio de entrada opcional

En una instalación dedicada, usa el dominio de la cábila en [la configuración de HTTPS](linux.md#4-activar-el-dominio-y-https). En una compartida, puedes dar a cada cábila una dirección de entrada, por ejemplo `https://la-estrella.ejemplo.es/`, que redirige al dominio principal con la cábila seleccionada. El cambio de dominio se ve en el navegador. El usuario sigue necesitando una cuenta con acceso a la entidad.

- Crea el registro DNS y el certificado para el dominio de entrada. Copia `/opt/fila/cabila.conf` a un fichero propio de Nginx junto al sitio principal. Sustituye ambos dominios, el identificador de cábila y las rutas del certificado. Repite con otro fichero para cada alias.
- Revisa la configuración con `sudo nginx -t` antes de recargar Nginx. La plantilla solo redirige la raíz por HTTPS a una dirección fija. No reenvía parámetros ni rutas adicionales.
- Conserva `FILA_PUBLIC_ORIGIN`, la configuración de las llaves de acceso, los avisos del TPV, las invitaciones y los enlaces privados en el dominio principal. Utiliza el alias solo para anunciar la entrada pública.

## Compras y devoluciones a proveedores

Abre **Almacén y compras → Proveedores** con una cuenta de administración. La ubicación elegida es el destino de los pedidos nuevos. El resumen reúne las compras de toda la temporada. Puedes buscar por proveedor, producto, ubicación, factura o último albarán y pulsar una tarjeta de importe para filtrar los pedidos.

1. Añade un proveedor y pulsa **Pedido**. Indica el número de envases y el precio de cada uno. Introduce la fianza, el descuento, el transporte y los impuestos como importes totales. El vencimiento es opcional. **Por recibir** muestra el valor pendiente de entrega.
2. Pulsa **Recibir** y anota la referencia del albarán, los envases de esta entrega, el lote y su caducidad. Indica también cuántas cajas, barriles u otros envases retornables tendrás que devolver. Un albarán puede tener varios lotes. Usa una entrada por lote y una combinación distinta de albarán y lote dentro de cada pedido. Solo la cantidad recibida entra en existencias.
3. Si el proveedor descarta el resto, pulsa **Cancelar lo pendiente** y escribe el motivo. Se conservan las entregas y los pagos anteriores. En **Existencias** la previsión semanal usa el consumo de los últimos 30 días en esa ubicación, el mínimo y las unidades disponibles. Para administración también descuenta las unidades en camino. Cuenta con toda la mercancía pendiente, incluso cuando aún se desconoce la fecha de entrega.
4. Abre **Liquidar** para indicar la factura, el vencimiento o un pago parcial. Usa una referencia diferente para cada operación. La referencia de factura puede repetirse. El filtro **Vencidos** recoge los importes por pagar al terminar el día señalado en UTC. El saldo corresponde a lo recibido. Filà prorratea los importes por envases acumulados y redondea la fianza por separado. La última entrega completa ajusta los céntimos al total original. Si el proveedor aplica un reparto diferente, revisa la diferencia antes de contabilizarla.
5. Para devolver producto, abre **Devolver sobrantes** y selecciona la ubicación y el lote. Indica envases completos y el abono acordado. Si dejas el importe vacío, se usa el precio original por envase. Para un descuento, consigna el importe real. La salida de stock se limita a ese lote del pedido, incluso si se trasladó a otra barra. Para devolver varios lotes, registra cada uno por separado.
6. Registra los retornables devueltos o perdidos y, por separado, la fianza que el proveedor abona o retiene definitivamente. Un abono reduce la deuda. Si la factura ya estaba pagada, aparece un saldo **A recuperar**. Cuando recibas el dinero, anota el **Reintegro recibido**. En una compra liquidada puedes usar **Registrar abono** para una devolución posterior.
7. Toca **Historial** para consultar cada operación, la persona que la registró y el saldo resultante. En **Desglose y documentos** puedes descargar los originales. Pulsa **Ampliar imagen** en una foto PNG o JPEG y toca el punto que quieras leer. Vuelve a tocar para ajustar la imagen. Los PDF se descargan. Admite diez documentos por pedido de hasta 1,4 MB cada uno.

Por ejemplo, un pedido de diez cajas a 10 € con 10 € de fianza suma 110 €. Cuando recibes cuatro, hay 44 € por pagar y 66 € por recibir. Si recibes el resto y pagas los 110 €, la devolución de dos cajas por 20 € y el abono de la fianza dejan 30 € a recuperar. El saldo vuelve a cero al registrar ese reintegro.

El pedido queda liquidado cuando se han recibido o cancelado todos los envases, consta una factura y están resueltos el saldo, los retornables y la fianza. La sincronización contable usa las entregas y los pagos netos de abonos y reintegros. Los pagos y reintegros se registran en Filà después de efectuarlos por el medio acordado. Filà no envía órdenes bancarias desde esta pantalla.

En los pedidos recibidos antes de la actualización, el historial recoge las nuevas operaciones. Los lotes antiguos no conservan una relación inequívoca con el albarán. Revisa las existencias antes de devolver mercancía de esos pedidos. Los lotes vinculados a nuevos pedidos quedan excluidos de esas devoluciones.

### Lectura local de facturas y albaranes

Una cuenta de administración puede abrir **Almacén y compras → Proveedores**, localizar el pedido y adjuntar hasta diez documentos en PDF, JPEG o PNG de hasta 1,4 MB cada uno. Los originales se conservan cifrados. Filà puede leerlos en el propio servidor, sin una cuenta de OCR externa.

#### Activar el lector en Linux

El instalador incluye el lector de Filà. Instala por separado [Poppler](https://packages.debian.org/trixie/poppler-utils) para los PDF y [Tesseract con el modelo español](https://packages.debian.org/trixie/tesseract-ocr-spa) para fotos y páginas escaneadas. Con Debian o Ubuntu y el servicio ya instalado, ejecuta estos comandos durante una pausa de la actividad.

```sh
sudo apt-get update
sudo apt-get install poppler-utils tesseract-ocr tesseract-ocr-spa
sudo systemctl restart fila.service
```

En otras distribuciones instala los paquetes que proporcionan `pdfinfo`, `pdftotext`, `pdftocairo` y `tesseract` con los datos del idioma. El lector los busca en `/usr/local/bin`, `/usr/bin` y `/bin`. Mantén actualizados estos componentes. El resto del almacén se puede usar sin ellos.

Por defecto se reconoce el castellano. Para combinarlo con catalán e inglés, instala también los modelos `cat` y `eng` y añade `FILA_OCR_LANG=spa+cat+eng` a `/etc/fila/fila.env` antes de reiniciar. Esta opción solo afecta al reconocimiento de imágenes. Deja `FILA_OCR` sin definir para usar el lector incluido. Si ya tenías un auxiliar propio configurado, conserva el protocolo de texto simple sin navegación por página.

#### Revisar antes de guardar

1. Abre **Desglose y documentos → Leer texto** junto al adjunto. Si aparece **Lectura local desactivada**, revisa la instalación de los programas del servidor y el reinicio del servicio. Siempre puedes descargar el documento con su número.
2. En un PDF, usa las flechas o escribe el número de página y pulsa Intro. Se lee una página cada vez. Si contiene texto, se extrae directamente. Si es un escaneo, se reconoce la imagen. Si el PDF solo trae texto en el encabezado, pulsa **Leer como imagen** para leer también el cuerpo. **Lectura automática** vuelve al modo inicial.
3. Pulsa **Ver original** para cotejar el resultado. En un PDF se muestra una imagen en escala de grises de la página elegida. Toca la imagen para ampliar una zona o volver a ajustarla. En pantallas estrechas el texto aparece debajo. Al cambiar de pestaña del navegador se cierra la vista.
4. Filà busca etiquetas de factura, albarán, lote, vencimiento y caducidad en castellano, valenciano e inglés. Reconoce, por ejemplo, `Factura Nº F-104` y `Vencimiento 31/01/2027` en líneas distintas. Utiliza día, mes y año o el formato `2027-01-31`. Comprueba los campos propuestos con el original, especialmente las fechas.
5. Con envases pendientes, **Preparar albarán** abre una entrada editable. Indica los envases recibidos y los retornables. Con mercancía recibida, **Preparar factura** propone la referencia o el vencimiento cuando faltan. Se conservan los valores ya registrados. El pago empieza en cero. Introduce los importes y la referencia de la operación por separado.
6. Revisa y pulsa **Guardar** en el formulario correspondiente. Leer o ampliar un adjunto no modifica existencias, pagos ni vencimientos. También puedes cerrar la lectura y rellenar el formulario a mano.

Se muestran hasta 10 000 caracteres por página. Si se recorta el texto no se proponen campos. Si aparecen dos lotes distintos, se omiten el lote y la caducidad. Las fotografías admiten hasta 25 megapíxeles y 10 000 píxeles por lado, con límites adicionales para la memoria de descodificación. Si una página es demasiado compleja, aporta una imagen más pequeña y legible. La API admite dos lecturas simultáneas y cada cuenta tiene un máximo de 80 solicitudes en cinco minutos, incluidas las vistas previas de PDF. El lector de Linux dispone de hasta 24 segundos por solicitud.

## Idiomas y textos

En la pantalla de acceso, la tienda de invitados, el pago de pedidos por QR y la pantalla de recogida puedes elegir castellano, valenciano o inglés sin iniciar sesión. El navegador recuerda la selección para estas páginas cuando permite el almacenamiento local. En un equipo compartido, el selector permanece accesible para la siguiente persona. Al cambiar de idioma se conserva el pedido abierto.

En **Mi cuenta → Idioma**, cada persona puede elegir el idioma de la cábila o guardar una preferencia para esa entidad. La instalación incluye castellano, valenciano e inglés. La preferencia se conserva al cambiar de temporada.

1. Abre **Configuración → Idiomas y textos** como administrador de la cábila. Si has cambiado los colores o las fechas, guarda o deshaz esos cambios primero. En el panel central, utiliza el icono de idiomas junto a la configuración de cada entidad.
2. Elige un idioma, busca una frase y escribe la forma que prefieres. Por ejemplo, sustituye «Mi carnet» por «Mi tarjeta». Borra el valor para recuperar el texto de referencia. Los títulos comunes de **Plataforma → Navegación** prevalecen para todos los idiomas.
3. Para incorporar otro idioma pulsa **Añadir**, indica un código como `fr` o `pt-br`, un nombre y uno de los tres idiomas de referencia. Cuando falte una traducción se usará la referencia.
4. Si necesitas traducir fuera de Filà, pulsa **Exportar JSON**. Conserva las claves en castellano y edita los valores. Al importar, las claves omitidas mantienen su traducción. Un valor vacío o idéntico al de referencia recupera el original. La importación se puede revisar antes de guardar.
5. Marca **Usar por defecto en esta cábila** si procede y pulsa **Guardar idioma**. Hay espacio para 12 idiomas adicionales por cábila. Para retirar uno, selecciona antes otro predeterminado. Las personas que usaban el idioma retirado volverán al de la cábila.

El catálogo incluye textos de familias, cuotas, carnet, recargas, barra y cocina, banco, tesorería, almacén, eventos, turnos, privacidad, comunicaciones y terminales. En las instrucciones de Ruralvía se conservan los nombres de las opciones que aparecen en la banca electrónica. Algunos mensajes del servidor, informes, herramientas de administración y textos dinámicos permanecen en castellano. Los nombres, las comunicaciones redactadas por la cábila y los datos de las operaciones conservan su contenido original.

Los avisos de seguridad y las confirmaciones de pago protegidos utilizan el texto de Filà en el idioma de referencia. Se omiten en la exportación del catálogo editable. Si importas una traducción de una versión anterior, el editor descarta estos campos. La configuración de un idioma propio se aplica dentro de la cábila, una vez iniciada la sesión.

### Navegación y lectura del carnet

En navegadores compatibles, las secciones y las pestañas de cobros, almacén, turnos, tesorería, comunicaciones, invitados, caja y terminales cambian con un fundido. El indicador se desplaza a la pestaña elegida. El nombre del socio acompaña el paso del listado o el historial al carnet. Al abrir un recibo o el historial de un pedido a proveedor, el importe pasa de la fila al detalle y se amplía. La referencia de un mandato acompaña la apertura del documento en Mi cuenta y en Domiciliaciones. En el monedero, la cifra de puntos pasa de la solicitud a la vista de revisión. Al pulsar **Transferir** se amplía el formulario desde el botón. Al abrir una ventana se desenfoca el fondo. Filà respeta las preferencias del dispositivo para reducir movimiento y transparencia.

En el catálogo y la carta móvil, pulsa la foto con la lupa. La miniatura se amplía y muestra el precio, la disponibilidad y los alérgenos registrados. Vuelve a tocar la imagen o pulsa Escape para cerrar. Abrir la foto mantiene el pedido sin cambios. En la carta, toca el resto de la ficha para añadir una unidad. En la barra, toda la ficha sigue siendo un botón de venta.

En **Plataforma → Copias de seguridad**, usa **Ampliar huella** para ver y copiar los 64 caracteres de la huella SHA-256 de la última [copia completa de Linux](linux.md#programar-la-copia-completa). Si el operador configura el [archivo externo en S3](linux.md#archivar-copias-completas-en-s3), la misma pantalla muestra el estado de envío de esa copia. Guarda su huella para [localizarla y descargarla](linux.md#descargar-una-copia-externa).

Pulsa el QR fijo o temporal del carnet para ampliarlo. El código temporal sigue renovándose. Puedes volver a pulsar el QR, usar el botón de cierre o pulsar Escape. La vista ampliada se cierra al ocultar la pestaña. Los carnets bloqueados no muestran un código para ampliar.

El mismo gesto amplía los QR de entradas y monederos de invitado, consulta de saldo, compra de puntos, invitaciones de alta, mesas y pagos de pedidos en el móvil. La ampliación del pago muestra el importe y el pedido. Al cerrarse el pedido desaparece su QR. Usa el enlace de compra para difundir la tienda. Reserva el código personal de cada invitado para su titular.

## Cuentas supervisadas

Cada cábila decide cómo acceden los menores. El titular de la familia es el primer integrante adulto de la cuota. Para gestionar las autorizaciones debe tener su propia cuenta de socio vinculada a esa ficha activa.

### Configuración de administración

En **Equipo y roles → Acceso de menores → Configurar acceso**, selecciona una opción.

| Opción | Acceso |
|---|---|
| **Solo el titular** | El adulto muestra y gestiona los carnets de la familia. Los menores carecen de acceso propio a la cábila. Es la opción inicial para cábilas nuevas. |
| **Cuenta propia supervisada** | Elige la edad mínima en años cumplidos, entre 1 y 17. El titular debe confirmar la edad y autorizar cada cuenta durante la temporada activa. |

**Al actualizar una instalación**, las cábilas anteriores conservan sus vinculaciones hasta que el administrador elige una política. Las nuevas vinculaciones de menores requieren activar la supervisión. Revisa las cuentas existentes y retira cualquier vínculo de menor con funciones de equipo antes de guardar. La primera configuración renueva los QR de los menores que ya tenían cuenta vinculada. Guarda y sustituye los carnets impresos afectados.

Cada cambio de política cancela las invitaciones pendientes de menores y retira las autorizaciones vigentes. La elección se conserva para las próximas temporadas. El cambio de temporada exige que el titular vuelva a autorizar a cada menor.

### Vinculación y autorización

1. **Administración** comprueba que la ficha del menor está activa y forma parte de la cuota del titular. En **Socios y cuotas → Vías de alta**, habilita las invitaciones. En **Equipo y roles → Invitar**, utiliza un correo propio del menor, elige únicamente **Socio** y selecciona su ficha sin permisos adicionales.
2. **El menor** acepta la invitación con la cuenta del correo indicado. La cábila queda pendiente de autorización familiar. Si utiliza Filà en otras cábilas, conserva el acceso que tenga en ellas.
3. **El titular** entra en la temporada activa y abre **Mi cuenta → Acceso familiar**. Si la invitación se acaba de aceptar, pulsa **Actualizar**. Busca al menor, pulsa **Autorizar**, escribe el correo completo de la cuenta y los años cumplidos. Revisa la cábila y la temporada y confirma.
4. **El menor** actualiza su pantalla. Puede consultar su carnet y sus propios movimientos de la temporada activa. En el móvil puede pedir con puntos si la cábila lo permite. Siguen vigentes los límites de la familia, las reglas de saldo y el bloqueo de alcohol.

La edad procede de la declaración del titular. El servidor comprueba que alcanza el mínimo y es inferior a 18 años. Conserva el mínimo autorizado, la relación entre cuentas, la ficha, la temporada y la fecha de aprobación. Descarta los años exactos y no solicita una fecha de nacimiento. Esta autorización de acceso se gestiona por separado de las [autorizaciones y documentos](#autorizaciones-y-privacidad).

### Retirar el acceso

En **Mi cuenta → Acceso familiar**, pulsa **Retirar acceso** junto al menor y confirma. El servidor deja de admitir solicitudes de esa cuenta para la cábila, renueva el QR fijo e invalida sus códigos temporales. Se mantienen los puntos y el titular puede seguir usando el nuevo carnet. Sustituye las copias impresas. Si hay barras desconectadas, vuelve a conectarlas y actualiza sus datos antes de admitir el carnet.

Dar de baja la ficha, retirar la vinculación de cualquiera de las dos cuentas o cambiar el responsable invalida la autorización. Si el integrante pasa a ser adulto, retira primero el acceso en **Equipo y roles**, actualiza su ficha y vuelve a invitarlo como socio adulto.

## Cuotas por edad y descuentos

En **Cobros y banco → Tipos de cuota → Nuevo tipo** define la base por familia, los puntos incluidos, el suplemento por adulto y por menor y el número de integrantes. Puedes combinar descuentos y tramos de edad en una misma tarifa.

1. Pulsa **Añadir tramo** y elige sus dos edades límite. Ambas cuentan. Por ejemplo, después de un tramo de 0 a 5 años, el siguiente puede comenzar a los 6. Se admiten hasta 24 tramos sin solapamientos, entre 0 y 130 años.
2. Fija el importe por persona y los puntos extra. Para quien esté en el tramo, el importe sustituye el suplemento general por adulto o menor. Puedes poner 0 €. Los demás integrantes conservan su suplemento general.
3. Indica el descuento fijo en euros y, si procede, el porcentaje adicional. Filà suma los suplementos a la base, resta el descuento fijo y calcula el porcentaje sobre el resto. Redondea el descuento porcentual al céntimo más cercano y las mitades hacia arriba. Debe quedar al menos un céntimo por plazo y un importe total positivo.
4. Guarda el tipo y pulsa **Asignar**. Elige una familia de la temporada activa sin recibos. Indica los años cumplidos en la fecha de asignación de los integrantes que puedan acogerse a un tramo. Si la edad contradice la condición de mayor o menor, revisa la ficha. La tarifa mantiene separadas las restricciones de consumo.
5. Pulsa **Calcular cuota** y revisa el desglose. **Confirmar cuota** guarda el resultado y aplica el nuevo calendario y el reparto de saldo. No realiza ningún cargo. Si hay cambios simultáneos, actualiza la pantalla y calcula de nuevo.

### Ejemplo de cuota familiar

| Concepto | Importe | Puntos |
|---|---:|---:|
| Base de la familia | 100 € | 80 |
| Una persona adulta | 50 € | 0 |
| Un menor de 5 años, tramo de 0 a 5 | 0 € | 2 |
| Un menor de 6 años, tramo de 6 a 12 | 10 € | 5 |
| Descuento fijo | −10 € | |
| Descuento del 10 % sobre 150 € | −15 € | |
| **Cuota inicial** | **135 €** | **87** |

Los 87 puntos de cuota siguen bloqueados hasta completar el pago según las reglas de confirmación. Los recargos y devoluciones posteriores se registran aparte.

La administración y el titular pueden consultar **Cómo se calculó la cuota** en el detalle del pago. Se guardan los importes y las cantidades agrupadas por tramo. Las edades introducidas para calcularla se descartan. Las asignaciones antiguas conservan el importe original. Al renovar familias, revisa la edad y vuelve a asignar la tarifa de la nueva temporada antes de cobrar si quieres actualizar el cálculo.

## Planes de pago a elección del titular

**Administración**. En **Cobros y banco → Tipos de cuota → Nuevo tipo** selecciona el plan inicial. Puedes ofrecer aportaciones libres, pago único o de 2 a 24 plazos. Para habilitar una alternativa, elígela y pulsa **Añadir**. Puedes quitarla antes de guardar. Sin alternativas, la cuota conserva un solo calendario. Los tipos ya existentes conservan sus condiciones.

**Titular**. En **Mi carnet**, selecciona tu propio carnet y pulsa **Elegir plan de pago**. Podrás comparar las fechas y los importes antes de guardar. El plan afecta a toda la familia. En una cuota de 100 €, por ejemplo, tres plazos reparten el importe en 33,33 €, 33,33 € y 33,34 €. En aportaciones libres eliges el importe en cada pago. Con pago único abonas todo el saldo pendiente.

**Guardar plan** conserva la cuota y los puntos. El pago es una acción independiente. Al pagar por TPV, revisa el importe y continúa en la pasarela del comercio. La cábila también puede atender al titular desde **Cobros y banco → Tipos de cuota → Vencimientos**. El historial identifica a quien realizó el cambio.

La elección queda disponible durante la temporada activa hasta el final del plazo, incluida una prórroga y los días de gracia configurados, siempre que todavía no haya recibos. El primer recibo fija el calendario, incluso si queda pendiente, se anula o se devuelve. La elección del plan no cambia los métodos de pago admitidos ni la regla de confirmación de los puntos.

## Mandatos SEPA en PDF

La cábila puede pedir al titular el documento firmado desde **Cobros y banco → Domiciliaciones → Firma de mandatos**. Para un original ya custodiado fuera de la aplicación, sigue disponible **Registrar mandato** con la referencia del justificante.

1. **Prepara el modelo**. Registra la cuenta de cobro, habilita la domiciliación y vincula la cuenta personal del titular adulto a su ficha de socio. Pide a la entidad su modelo de adeudo SEPA Core recurrente. Incluye la referencia única y los datos del acreedor en el documento antes de adjuntarlo.
2. **Solicita la firma**. Elige el titular, la cuenta de cobro y la misma referencia del modelo. Usa hasta 35 letras mayúsculas sin acentos, cifras, guiones o puntos. Adjunta el PDF de hasta 512 KiB. La solicitud aparece en la cuenta del titular al actualizar la página.
3. **Entrega como titular**. Registra una llave de acceso en **Mi cuenta** desde el dominio HTTPS de Filà. Abre **Mis domiciliaciones**, descarga el modelo, contrasta los datos y fírmalo con el procedimiento acordado con tu entidad. Indica el nombre del titular de la cuenta bancaria, su IBAN y la fecha de firma. Adjunta el PDF firmado de hasta 512 KiB y confirma la entrega con la llave.
4. **Revisa como administrador**. Abre la solicitud pendiente de revisión y descarga ambos archivos. Comprueba los datos, la firma y la autorización siguiendo la [guía bancaria](bancos.md#revisar-un-mandato-recurrente). Introduce de nuevo el IBAN que figura en el documento firmado. Activa el mandato solo después de comprobarlo. Se sustituye el anterior de la misma familia. Si hay una remesa en preparación, resuélvela antes de cambiar el mandato.
5. **Conserva el original**. En **Documentos archivados** se puede recuperar el modelo y el documento entregado, con su huella SHA-256. El titular vinculado y administración acceden a ellos desde su sesión personal. Protege las copias descargadas y sigue el plazo de conservación acordado con la entidad.

Una solicitud pendiente deja vigente el mandato anterior. **Cerrar solicitud sin activar** descarta los archivos de la solicitud en la base de datos operativa y reserva la referencia. Usa otra referencia para una nueva solicitud. Las solicitudes abiertas también se cierran al cambiar la temporada, desvincular la ficha o retirar la cuenta de la cábila. Para dejar de utilizar un mandato ya activo, usa **Mandatos → Revocar** y revisa por separado los recibos ya presentados.

La [verificación con llave de acceso](https://www.w3.org/TR/webauthn-3/#sctn-verifying-assertion) confirma la entrega en la sesión personal. La firma del PDF y la aceptación del banco se gestionan por separado. Filà no valida firmas electrónicas del PDF ni envía una remesa por activar el mandato.

## Recepción bancaria por cuenta

Para recibir extractos depositados por un proveedor, configura `FILA_N43_DIR` en la API y autoriza cada cuenta desde **Cobros y banco → Banco y XML**. La [guía de recepción de Norma 43](bancos.md#recepción-automática-de-norma-43) detalla las carpetas privadas, los permisos, la preparación de la entrega y los dos niveles de automatización. La recepción se mantiene desactivada hasta configurar ambos extremos.

## TPV de cuotas

El operador instala las credenciales del comercio. La administración de la cábila autoriza su uso y elige cuándo ofrecer TPV. El comercio admite el pago completo o parcial de cuotas. También puede autorizarse para [recargas de puntos](#recargas-por-tpv), [entradas](#entradas-por-tpv) y [pedidos por TPV](#pedidos-por-tpv). Para cobros presenciales de barra, consulta [Datáfonos Stripe Terminal](#datáfonos-stripe-terminal).

### Preparar el comercio

1. Confirma la modalidad de integración, la identidad del comercio y quién recibe el importe. Si trabajas con Caja Rural, consulta con tu entidad qué pasarela incluye el contrato de TPV virtual. La cuenta de domiciliaciones y el contrato de comercio son independientes.
2. Crea una carpeta privada y genera un identificador de versión UUID v4 en minúsculas. Usa un UUID diferente por comercio y por cambio de claves.

```sh
sudo install -d -o fila -g fila -m 0700 /etc/fila/tpv
cat /proc/sys/kernel/random/uuid
```

Añade esta línea a `/etc/fila/fila.env` sin borrar `FILA_PUBLIC_ORIGIN`.

```ini
FILA_TPV_CUOTAS_DIR=/etc/fila/tpv
```

3. Crea un JSON por cábila en una ubicación privada, con el **identificador exacto** como nombre. Para `la-estrella` el destino será `/etc/fila/tpv/la-estrella.json`. Sustituye todos los campos entre ángulos. El origen debe coincidir con `FILA_PUBLIC_ORIGIN`. Elige una de las dos configuraciones siguientes.

### Redsys con tarjeta y Bizum

Para un TPV de redirección compatible con [Redsys](https://pagosonline.redsys.es/desarrolladores-inicio/documentacion-operativa/autorizacion/) utiliza el código de comercio de nueve cifras, el terminal y la clave de firma que facilite el banco. Conserva los ceros iniciales. Cambia `bizum` a `true` solo si el comercio tiene Bizum contratado y activo.

```json
{
  "org": "la-estrella",
  "config": {
    "adapter": "redsys-live",
    "endpoint": "<uuid-v4>",
    "origin": "https://fila.ejemplo.es",
    "topups": false,
    "orders": false,
    "entries": false,
    "fuc": "<codigo-de-comercio>",
    "terminal": "001",
    "key": "<clave-de-firma>",
    "bizum": false
  }
}
```

Filà genera una URL de notificación por pedido bajo `/api/payments/redsys/`. Mantén accesibles los POST del proveedor. La página de pago se abre en Redsys. El usuario introduce allí los datos de su tarjeta.

### Stripe Checkout con tarjeta

Registra en la cuenta del comercio el destino `https://fila.ejemplo.es/api/payments/stripe/<uuid-v4>` con el mismo UUID del JSON. Habilita los eventos `checkout.session.completed`, `checkout.session.expired`, `checkout.session.async_payment_succeeded` y `checkout.session.async_payment_failed`. Usa una clave con permisos suficientes para crear las sesiones de Checkout y el secreto de firma del destino correspondiente. Consulta las guías de [claves](https://docs.stripe.com/keys), [Checkout](https://docs.stripe.com/api/checkout/sessions/create) y [notificaciones](https://docs.stripe.com/webhooks).

```json
{
  "org": "la-estrella",
  "config": {
    "adapter": "stripe-live",
    "endpoint": "<uuid-v4>",
    "origin": "https://fila.ejemplo.es",
    "topups": false,
    "orders": false,
    "entries": false,
    "sepa": false,
    "key": "<clave-rk_live_o_sk_live>",
    "webhook": "<secreto-whsec>"
  }
}
```

### Activar el TPV

Instala el fichero desde una ubicación segura de administración. Evita las claves en el historial, el repositorio, el correo o la interfaz web. La carpeta debe ser privada, sin enlaces simbólicos, y el fichero no puede superar 8 KiB.

```sh
sudo install -m 0600 -o fila -g fila /ruta/privada/la-estrella.json /etc/fila/tpv/la-estrella.json
sudo systemctl restart fila
```

1. En **Cobros y banco → Recibos → TPV de cuotas**, comprueba el proveedor y el dominio del comercio. Confirma la autorización y selecciona **Activar TPV de cuotas**.
2. En **Configuración** activa **TPV** entre los métodos de pago de la temporada. Conserva una alternativa disponible. En **Recibos → Reglas** elige la confirmación inmediata o la revisión manual tras la autorización del proveedor.
3. Al pagar, el pedido reserva el importe. La confirmación depende del aviso firmado del proveedor. Volver al navegador no acredita el pago. Si queda pendiente, revisa el pedido en el comercio antes de cobrar de nuevo. Los puntos de la cuota se liberan al completarla.
4. Para desconectar, deja activo otro método y usa **Desconectar el comercio**. Para rotar credenciales prepara otro UUID y, en Stripe, su nuevo destino de notificación. Conserva los avisos pendientes del anterior hasta conciliarlos. Filà conserva la configuración cifrada asociada a cada pedido. Las devoluciones de dinero se tramitan con el proveedor y se registran en Filà.

## Domiciliación SEPA con Stripe

Cada socio adulto puede autorizar **un único cargo** para su cuota individual o familiar. Puede pagarla completa o elegir el importe o plazo permitido por la cábila. En el siguiente pago volverá a autorizar el cargo. La opción sale desactivada en instalaciones nuevas y actualizaciones.

### Preparar el comercio y la temporada

1. Confirma la disponibilidad de [adeudos directos SEPA](https://docs.stripe.com/payments/sepa-debit) en la cuenta de Stripe. Revisa el identificador de acreedor, el nombre que verá el socio en su extracto, los límites del comercio y los [avisos de adeudo de Stripe](https://docs.stripe.com/payments/sepa-debit#debit-notification-emails). Mantén sus avisos activados.
2. En la configuración privada de [Stripe Checkout](#stripe-checkout-con-tarjeta) cambia `"sepa": false` a `"sepa": true`. Si el comercio ya estaba activo, prepara un UUID nuevo, registra su destino en Stripe y actualiza el secreto de firma. Mantén el destino anterior para recibir devoluciones de pedidos anteriores.
3. Suscribe el destino a los cuatro eventos de Checkout indicados arriba y a [`charge.dispute.created`](https://docs.stripe.com/api/events/types#event_types-charge.dispute.created). Usa eventos completos. Cuando cambies de proveedor, revisa qué otros canales requieren autorización de nuevo.
4. [Activa el comercio](#activar-el-tpv) en la cábila. En **Configuración** habilita **Domiciliación**. Puedes mantener desactivado **TPV** entre los métodos de cuota si solo ofreces domiciliación. En **Cobros y banco → Recibos → Reglas** elige la confirmación de los adeudos.
5. En **Recibos** abre el comercio de producción, confirma la autorización y pulsa **Activar SEPA online**. Repite la autorización en cada temporada y tras cambiar el comercio. La desactivación bloquea las nuevas solicitudes. Los enlaces ya emitidos pueden seguir usándose hasta que Stripe los cierre o caduquen.

### Autorizar y seguir un cargo

En **Mi carnet → Pagar cuota**, selecciona **Domiciliación SEPA · Stripe**. Filà admite importes entre 0,50 € y 10.000 € dentro de la deuda disponible. Revisa el importe y abre el enlace de Stripe. El socio introduce allí sus datos bancarios y acepta el mandato. El IBAN de este pago se queda en Stripe. Esta opción requiere la cuenta del socio, incluso si también es cajero. Queda fuera de las recargas, pedidos de barra y cuentas de invitado.

En **Pagos de cuota**, pulsa **Actualizar** para ver el estado. Antes de autorizar puedes retomar el mismo pedido. Las reservas sin enlace se liberan al cabo de 24 horas en la temporada activa. Si ya hay sesión de Stripe, Filà espera la [notificación firmada](https://docs.stripe.com/webhooks). La vuelta al navegador no confirma el cobro.

| Estado | Qué hacer |
|---|---|
| Pendiente de autorizar | Retoma la misma sesión de pago. Si caducó, espera el aviso de cierre antes de crear otro pedido. |
| En trámite | Espera al banco. La [respuesta puede tardar varios días](https://docs.stripe.com/payments/sepa-debit#timing). Evita repetir el pago o incluirlo en una remesa. |
| Cobrado | Filà aplica la regla de la cábila. Si has elegido un periodo de espera, se cuenta desde la recepción del aviso de éxito. |
| Fallido o devuelto | Revisa la deuda, los puntos y los gastos de devolución. Para pagar de nuevo, el socio crea una autorización nueva. |
| Revisar con el proveedor | Comprueba los eventos del pedido en Stripe y el historial de Filà antes de realizar ajustes. También puede deberse a un aviso de otra temporada. |

La confirmación **al enviar** adelanta el importe desde la notificación de inicio del cargo. Con **confirmación bancaria**, Filà espera el aviso de éxito. En todos los casos los puntos incluidos dependen de completar la cuota. Un fallo o una devolución bancaria íntegra comunicada por Stripe aplica la política de devolución. La caducidad de un enlace sin cargo no genera gastos.

Los reembolsos voluntarios se gestionan con Stripe. Tras comprobar el resultado definitivo de un reembolso total, regístralo en el recibo de Filà. Evita duplicar el abono si ya hay una disputa. Un reembolso parcial requiere conciliación aparte y no debe registrarse como devolución total. Consulta el [procedimiento de Stripe](https://docs.stripe.com/payments/sepa-debit#refunds).

## Transferencias de puntos

### Configurar la temporada

En **Mi carnet → Reglas de puntos**, elige el alcance de **Transferencias**. Empiezan desactivadas. Puedes permitirlas dentro de cada familia o entre socios de la misma cábila. Selecciona los orígenes permitidos entre cuota, compra y promoción. Los menores quedan excluidos salvo que los autorices expresamente. Siguen vigentes los requisitos de las cuentas supervisadas y el bloqueo de los carnets.

| Ajuste | Cómo se aplica |
|---|---|
| Límite diario por socio | Total que puede enviar cada persona. Si la ficha tiene un máximo diario de gasto, los envíos también consumen ese límite. |
| Máximo por transferencia | Tope opcional para cada envío o petición. Debe ser igual o inferior al máximo diario de envío. |
| Máximo recibido por día | Suma de las transferencias aceptadas por el destinatario. Las recargas quedan fuera de este cálculo. |
| Vigencia de la solicitud | Las propuestas nuevas tienen 48 horas de plazo por defecto. Puedes dar hasta 720 horas. |

El valor **0** desactiva cada tope opcional o el plazo de respuesta. Los límites diarios se reinician a las **00:00 UTC**. La caducidad de los puntos siempre se mantiene.

### Enviar o pedir puntos

1. Abre **Mi carnet → Transferir** y elige **Enviar** o **Solicitar**. Puedes seleccionar un familiar, escribir el número de socio o leer su QR.
2. Si se permiten transferencias entre socios de la cábila, los adultos también pueden buscar por **alias**. Cada adulto decide si publica el suyo desde **Alias para transferencias**. La búsqueda muestra hasta ocho coincidencias a partir de tres caracteres, solo con alias y número de ficha. El alias pertenece a la temporada y se puede retirar.
3. Indica los puntos y pulsa **Revisar transferencia**. Comprueba los números de origen y destino. Al proponer un envío verás los lotes que lo financiarán. Al pedir puntos a otra persona, su saldo permanece privado.
4. La persona que autoriza la salida introduce el PIN de su carnet si lo tiene configurado. En un envío lo hace al proponerlo. Cuando le piden puntos, lo hace al aceptar.
5. La otra parte abre **Revisar** y confirma o rechaza. En las operaciones nuevas, la aceptación requiere una cuenta distinta de la que inició la solicitud, también cuando ayuda administración. Hasta ese momento puedes retirar tu solicitud.

**Ejemplo.** Ofreces 6 puntos y 2 de ellos caducan dentro de dos horas. Aunque el plazo general sea de 48 horas, la propuesta vence en dos horas. Si se acepta, los 2 puntos mantienen su fecha original y los otros 4 conservan la suya.

La propuesta deja el saldo disponible para otros usos. Al aceptar, Filà vuelve a comprobar los límites, los carnets y los puntos. Si hay que sustituir los lotes ofrecidos o se ha reemitido un carnet de la propuesta, retírala y prepara otra. El **Historial de transferencias** distingue envíos aceptados, retirados, rechazados y caducados. Solo los aceptados mueven saldo.

Al actualizar la instalación, las solicitudes antiguas conservan su vigencia sin plazo de respuesta. Si una propuesta anterior a la actualización intenta gastar puntos de un carnet protegido con PIN, retírala y envía una nueva con el PIN.

## Recargas por TPV

La venta de puntos por Internet se habilita expresamente. La actualización conserva los comercios de cuotas y mantiene las ventas de puntos desactivadas hasta que las autorices.

### Autorizar las ventas

1. Confirma con el proveedor que el contrato del comercio cubre las recargas. En su JSON privado cambia `"topups": false` a `"topups": true` dentro de `config`. Si el comercio ya se había activado, asígnale un **UUID nuevo**. En Stripe registra el nuevo destino con su secreto y conserva el anterior para pedidos pendientes.
2. En **Cobros y banco → Recibos → TPV de cuotas** activa la versión correspondiente al comercio. La cábila puede habilitar solo cuotas. La autorización del servidor por sí sola no abre la tienda.
3. En **Recibos → Recargas por TPV**, marca **Socios**, **Invitados** o ambos y guarda los permisos. Se aplican a la temporada activa y a esa versión del comercio. Al cambiar de comercio o temporada se deberán conceder de nuevo.
4. Si necesitas parar la venta, desmarca los permisos y guarda. Revisa los pedidos ya iniciados en el comercio antes de cerrar o sustituir un terminal. Los enlaces emitidos por el proveedor pueden seguir siendo válidos hasta que caduquen.

### Socios

Habilita el módulo de monedero, selecciona TPV en los métodos de la temporada y configura **Reglas de puntos**. Puedes elegir una equivalencia fija o paquetes con bonificación, fecha final y límite por evento. El socio abre su monedero, elige **Recargar** y revisa el pedido antes de autorizar el pago. Si lo cierra, puede consultar la recarga pendiente desde su ficha. Activa el [arqueo integrado](#arqueo-integrado) para incluir las recargas en efectivo en el cierre de caja.

Los puntos comprados y promocionales se guardan por separado y mantienen sus propios vencimientos. Una recarga no reduce la deuda familiar ni libera los puntos incluidos en una cuota pendiente. Las reglas de la cábila determinan si se admiten recargas con deuda, si se aplica la tarifa de invitado y qué saldo puede consumirse.

### Invitados sin cuenta

En **Invitados → Reglas** fija los puntos por euro, el límite de recarga y la comprobación de edad. Habilita el módulo de invitados y comparte únicamente el QR de **Compra sin cuenta**. La dirección pública tiene la forma `https://fila.ejemplo.es/invitado?cabila=la-estrella`.

1. El invitado elige euros enteros y el método ofrecido por el comercio. El correo es opcional. Para ampliar un saldo existente debe abrir el enlace de ese monedero o el segundo QR de su ticket.
2. Al preparar el pago aparece el número de pedido y la opción **Copiar enlace de recuperación**. Guarda ese enlace en privado. Quien tenga el enlace podrá acceder al saldo. La página de retorno del proveedor no sustituye al enlace privado.
3. Tras el aviso firmado se crea el nuevo monedero o se abonan los puntos en el existente. El primer QR permite consumir y el segundo consultar el saldo y volver a recargar. Se puede vincular el monedero a una cuenta desde **Invitados**. La compra no acredita la mayoría de edad.

### Seguimiento y cierre

En **Recibos → Recargas por TPV** se muestran hasta 100 pedidos, con prioridad para incidencias y pendientes. El número, importe y fecha permiten contrastarlos con la ficha del proveedor. Durante el pago se reserva el importe dentro de los límites de recarga. Una denegación o caducidad libera la reserva. El pedido permanece abierto como máximo 24 horas.

- Si el pago ya aparece en el banco, revisa el pedido antes de repetirlo. La confirmación válida se aplica una sola vez. Una autorización tardía o contradictoria, o un destinatario bloqueado, requieren revisión.
- Para cerrar una incidencia, contrasta el estado del comercio y los movimientos del monedero. Resuelve primero con el proveedor cualquier cobro pendiente de devolución. **Revisar cierre** exige una justificación y conserva el saldo. El cierre administrativo no ejecuta una devolución ni desactiva el enlace externo.
- Resuelve los pedidos abiertos o en revisión antes de cambiar de temporada. En el diario se contabilizan las recargas acreditadas, separadas de las cuotas.

## Entradas por TPV

La venta de entradas tiene su propia autorización. Puedes mantener el TPV desactivado y seguir usando invitaciones, entradas gratuitas y venta en efectivo. Para cobrar por Internet necesitas el comercio de la cábila y una conexión al proveedor.

### Abrir la venta

1. **Operador**. Confirma con la entidad que el comercio admite la venta de entradas. En el [archivo privado del TPV](#preparar-el-comercio), dentro de `config`, cambia `"entries": false` a `"entries": true`. Si el comercio estaba activo, utiliza un UUID nuevo. En Stripe registra el nuevo destino y su secreto. Conserva los destinos anteriores para las notificaciones pendientes.
2. **Administración**. Activa la versión del comercio en **Cobros y banco → Recibos → TPV de cuotas**. Al cambiar o desconectar el comercio se retiran los permisos de entradas. Revisa antes los pedidos pendientes y vuelve a autorizar los servicios necesarios.
3. En **Invitados y entradas → Entradas**, selecciona el evento y abre **Configurar acceso**. Fija el precio en euros, elige si admites venta anticipada y marca **Autorizar el TPV para las entradas de este evento**. Deja un precio de al menos 0,50 € con Stripe. El permiso solo cubre este evento, temporada y versión del comercio.
4. Si necesitas que cada asistente presente una entrada, marca **Solo con entrada**. Si admites carnets, revisa también las opciones de cuota al día y reentrada. El control de puerta y la inscripción en la agenda tienen funciones distintas. Inscribirse en la agenda no emite una entrada de pago.

### Comprar o cobrar

- **Desde una cuenta de socio adulto o invitado registrado**, abre **Entradas → Comprar entrada**. Escribe un nombre o referencia y elige tarjeta o Bizum cuando esté habilitado. Al recibir la confirmación, cierra la ventana de pago y pulsa **Ver QR** en la entrada. El QR se puede ampliar para enseñarlo en la puerta.
- **Desde caja**, abre **Entradas → Cobrar con QR**. El asistente escanea el código de pago con su móvil y paga sin iniciar sesión. Tras la confirmación, abre **Ver QR** en caja y entrega la entrada impresa. El enlace de pago sirve para pagar y consultar el estado. El código de acceso se entrega por separado.
- Hay una reserva pendiente por cuenta y evento. Si cierras la ventana, usa **Continuar pago** o **Ver el pago**. Antes de repetir un cobro, pulsa **Actualizar estado** y contrasta el número del pedido con el comercio.

| Pasarela | Reserva de Filà | Cómo usarla |
|---|---|---|
| Redsys o Bizum | 15 minutos | Abre la página de pago durante la reserva. El resultado se comunica a Filà mediante la [notificación del comercio](https://pagosonline.redsys.es/desarrolladores-inicio/integrate-con-nosotros/parametros-de-entrada-y-salida/). |
| Stripe Checkout | 40 minutos | Abre la sesión en los primeros 7 minutos. Una sesión creada se puede recuperar hasta el minuto 38. El margen permite recibir la confirmación antes de liberar la plaza. Consulta los [plazos de Checkout](https://docs.stripe.com/api/checkout/sessions/create). |

Los plazos de reserva los fija Filà. Si queda menos tiempo de evento, la venta por TPV se cierra. La plaza reservada cuenta para el aforo y queda libre si se deniega el cobro o caduca el plazo. Cerrar el navegador conserva la reserva. La vuelta desde el banco nunca emite el QR por sí sola. Filà espera la confirmación firmada y tramita las [notificaciones de Stripe](https://docs.stripe.com/webhooks) sin duplicar la entrada.

### Incidencias y devoluciones

**Pagos de entradas** reúne los pedidos pendientes y en revisión. Una autorización tardía o una respuesta contradictoria requiere comprobar el cobro, la emisión de la entrada y el resultado del proveedor. Anota el motivo y la referencia al cerrar la incidencia. El cierre de un pedido pendiente libera su plaza. El cierre de una incidencia conserva la entrada que ya se hubiera emitido. Ambas acciones dejan los movimientos del banco en manos del comercio.

Para devolver una entrada de TPV sin usar, realiza los siguientes pasos como administrador.

1. Pulsa **Preparar devolución** y confirma el bloqueo. Durante el trámite se conserva la plaza. El lector de acceso rechaza el QR y la cola de impresión deja de entregar nuevas copias.
2. Tramita la devolución en el comercio. Cuando se complete la devolución total, pulsa **Registrar devolución** e indica su referencia única. Filà anula la entrada, libera la plaza y deja de contar el ingreso. Si el proveedor descarta el reembolso, utiliza **Desbloquear entrada**.
3. Mantén el bloqueo mientras haya dudas. Antes de cancelar un evento, resuelve los pedidos pendientes y las entradas de TPV sin usar. Comprueba también las incidencias y las devoluciones pendientes antes de cambiar de temporada.

## Reembolsos de gastos

Abre **Tesorería → Reembolsos**. En las cuentas de socio, Tesorería abre directamente las solicitudes propias. Una persona socia adulta y activa o una cuenta de administración puede solicitar un reembolso. Se requiere una sesión personal. La solicitud y los pagos que se registran en Filà no ordenan transferencias bancarias.

1. Pulsa **Solicitar**. Escribe el concepto y el importe. Si tienes un justificante, adjunta un PDF o una foto PNG o JPEG de hasta 1,4 MB. Solo la persona solicitante y administración pueden descargarlo. Una foto se puede ampliar sin descargar el archivo. Usa un concepto breve que se pueda incluir en el diario. Evita poner datos bancarios o personales en el concepto.
2. Mientras figure **Por revisar**, el solicitante puede retirar la petición. Otra persona con permisos de administración abre el detalle desde el importe y elige **Aprobar** o **Rechazar**. Un rechazo requiere un motivo visible para el solicitante. La aprobación registra el gasto y deja el importe a pagar.
3. Al entregar el dinero, una cuenta administradora distinta de la solicitante pulsa **Registrar pago**. Puede ser quien aprobó el gasto. Escoge **Banco** o **Efectivo**, introduce el importe entregado y una referencia única en la temporada. Si divides una entrega, usa referencias distintas para cada parte. La referencia se conserva para administración y no se puede reutilizar tras una rectificación.
4. Si el [arqueo integrado](#arqueo-integrado) está activo, un pago en efectivo requiere una caja abierta y permiso de cajero para esa ubicación y turno. La salida se descuenta del efectivo previsto. El importe debe caber en el saldo previsto de la apertura. Con el arqueo integrado desactivado se registra la salida en el diario sin modificar una caja de barra.
5. Pulsa el importe para consultar las fechas y los pagos parciales. **Por pagar** suma únicamente los importes aprobados que aún se deben. El resumen de Tesorería y el informe de Asamblea indican también cuántas solicitudes esperan revisión. El informe de Asamblea muestra totales sin listar los nombres ni las fotos. En Reembolsos, administración puede filtrar, buscar y descargar el CSV de las solicitudes visibles. Los importes se expresan en céntimos y las fechas en UTC. El CSV indica el tipo de justificante y omite el archivo, las referencias de pago y las observaciones.
6. Si un pago vuelve a la cábila o se anotó por error, usa **Rectificar pago** en el detalle. Confirma la recuperación del importe completo e indica el motivo. El pago conserva el registro original y el importe vuelve a quedar pendiente. Si el pago salió de una caja integrada, registra la entrada en una caja abierta autorizada, aunque la de origen esté cerrada o haya cambiado la configuración. Para corregir solo una parte, rectifica el apunte y registra el importe correcto con una referencia nueva.
7. Si la aprobación era incorrecta, usa **Anular aprobación** cuando el importe neto pagado sea cero. Para continuar con el gasto correcto, presenta otra solicitud. Antes de cerrar el diario o cambiar de temporada, resuelve las peticiones pendientes de revisión y pago.

**Ejemplo.** Un socio presenta una factura de 45 €. La aprobación anota 45 € de gasto y 45 € por pagar. Se entregan 15 € en efectivo y se registran 30 € por banco. El socio ve dos pagos y saldo pendiente cero. El gasto total sigue siendo de 45 €.

El diario utiliza la cuenta 6291 para el gasto y crea una cuenta de reembolsos pendientes al aprobar por primera vez. Si el código 410 ya estaba en uso, se conserva esa cuenta y se elige un código derivado libre. Cada pago reduce la deuda contra banco (572) o caja (570). En la actualización, las solicitudes antiguas ya aprobadas mantienen el pago bancario registrado con la versión anterior. Las solicitudes que aún esperan revisión pasan al procedimiento nuevo.

## Arqueo integrado

Por defecto, cada apertura cuenta su fondo inicial y el efectivo de barra una vez descontados los tickets devueltos. Cuando la misma caja recibe dinero de cuotas, recargas de socios o invitados y entradas, administración puede incluir también esos cobros durante la temporada. Los [reembolsos de gastos](#reembolsos-de-gastos) pagados en efectivo se descuentan al registrar el pago.

1. En **Caja y tickets → Cajas → Configurar arqueo**, marca **Arqueo integrado** y guarda. Hazlo antes de empezar a cobrar. La opción afecta a los nuevos cobros y pagos de la temporada y conserva los cierres anteriores.
2. En **Abrir caja**, elige la ubicación y escribe el fondo. Solo puede haber una apertura activa por ubicación. El cajero utiliza sus propias aperturas. Un administrador con permiso de caja también puede usar la de otro cajero dentro de su turno y ámbito autorizados.
3. En cada cuota, recarga o entrada pagada en **Efectivo**, elige **Caja del cobro** y guarda al recibir el dinero. Si el recibo de una cuota requiere confirmación manual, el efectivo figura en la caja desde ese momento. La confirmación posterior aplica las reglas de la cuota sin volver a sumar el efectivo. Los puntos, TPV, domiciliaciones e invitaciones quedan fuera del recuento.
4. Toca el **importe previsto** para ver el desglose por concepto e imprimirlo. En **Arquear**, introduce el efectivo que has contado, incluido el fondo. Si falta o sobra dinero, explica la diferencia antes de cerrar. Los pedidos de barra pendientes de pago deben resolverse primero.

**Ejemplo de cierre**. Con 50 € de fondo, 85 € de barra tras devoluciones, 40 € de cuotas, 20 € de recargas de socios, 10 € de recargas de invitados y 15 € de entradas, el previsto es de **220 €**. Si devuelves 5 € de una entrada desde esa caja, pasa a **215 €**. Si cuentas 213 €, faltan 2 €.

### Devoluciones en efectivo

Para devolver un recibo o anular una entrada sin uso que se cobró con el arqueo integrado, administración selecciona **Caja de la devolución** y confirma la entrega del efectivo. Filà registra la salida completa en la caja abierta que entrega el dinero. Si la caja de origen ya cerró, su cierre permanece intacto. Los tickets de barra en euros se devuelven antes de cerrar su propia caja.

Al desactivar el arqueo integrado se mantienen los movimientos anteriores y sigue siendo necesaria una caja para devolverlos. Los cobros registrados fuera de caja se devuelven por separado. El desglose de caja sirve para contar el efectivo y la tesorería utiliza los documentos originales para contabilizar los ingresos.

## Comandas y recogida

En **Almacén y compras → Recetas y costes** asigna la zona de preparación y los alérgenos de cada producto. Desde **Caja y tickets → Configuración**, selecciona la ubicación y el evento. Activa las comandas para mandar las ventas de barra a cocina. Una venta directa sin comanda queda fuera de esta pantalla. Los pedidos de la carta móvil generan comanda. Si usas varias zonas, cada una recibe los productos que le corresponden con el mismo número de pedido.

### Corregir una comanda en marcha

1. Abre **Cocina**, elige barra y zona y busca el número o la mesa. Las tarjetas muestran el tiempo desde el pedido y el que lleva cada zona en su estado actual. Las correcciones pendientes se colocan al principio de la lista.
2. Pulsa **Corregir** en la zona afectada. En **Aplicar a** elige la zona completa o un artículo. Por ejemplo, selecciona **Bocadillo** y escribe *Tostar el pan*. Para retirar una indicación previa, selecciona el mismo destino y vacía el campo. La nota de origen se conserva bajo **Pedido original**.
3. Pulsa **Enviar corrección**. Si la zona estaba lista, vuelve a preparación. Una zona todavía sin empezar sigue como recibida. El resto de zonas conserva su estado. Las comandas entregadas o anuladas quedan cerradas.
4. En cocina, pulsa **Por confirmar → Revisar cambios**. Comprueba los valores anteriores, las nuevas indicaciones y la lista vigente. Marca la casilla de revisión y pulsa **Confirmar en cocina**. La confirmación cubre los cambios de esa zona hasta la versión mostrada. Si alguien ha enviado otra modificación, actualiza la pantalla y revisa la nueva versión.
5. Con las correcciones confirmadas, cocina puede iniciar o terminar la preparación. El personal de barra puede marcar **Entregada** una zona lista. Si hay que volver a preparar una zona lista sin cambiar las notas, cocina puede pulsar **Volver a preparar**.
6. Pulsa **Ver historial** para consultar la hora y el tiempo desde la recepción de cada cambio. Las comandas entregadas y anuladas se consultan en **Finalizadas**. Administración puede identificar al responsable de cada paso cuando su cuenta sigue asociada a la cábila.

**Quién puede intervenir.** El personal de barra y cocina puede corregir las indicaciones dentro de su ubicación y evento autorizados. Cocina o administración confirman los cambios. La recepción de una copia impresa no confirma que se haya leído. Prevé una persona con acceso a la pantalla de cocina cuando utilices esta función, incluso si trabajas con papel.

**Qué se conserva.** La corrección afecta a la preparación. Se mantiene la venta original, incluidos productos, cantidades, precios, puntos, existencias y alérgenos registrados. Si hay que sustituir un producto o modificar la cantidad después del cobro, administración debe tramitar la devolución del ticket y registrar la venta correcta. En un cobro externo, gestiona primero el reintegro en la pasarela.

### Avisos de recogida

- **Cocina** actualiza las tarjetas cada doce segundos mientras está visible y no hay una operación abierta. Usa **Actualizar** para pedir los datos inmediatamente.
- En **Pedir desde el móvil**, la cuenta que hizo el pedido ve el estado de cada zona activa. La vista agrega las zonas para anunciar **Tu pedido está listo**. Si se reabre una zona tras mostrar ese aviso, aparece **Volvemos a preparar tu pedido**. El pedido desaparece de la lista activa al completar la entrega o anular la venta.
- El enlace privado de un pedido de barra con TPV muestra el estado general cuando el cobro ya tiene ticket con comanda. Mantén abierta la pestaña del pedido. Esta consulta está limitada a la vigencia del enlace privado. No se muestran las instrucciones internas.
- La carta móvil y la página del pedido consultan el estado cada ocho segundos con la página visible. Son avisos en pantalla, sin SMS ni envíos a dispositivos cerrados.
- La **Pantalla de recogida** se puede abrir en un monitor independiente. Muestra solo el número y el estado. Se actualiza cada cinco segundos y retira el número una vez entregadas todas las zonas. Si la consulta falla, oculta la última lista hasta recuperar la conexión.

**Ejemplo.** El pedido 48 tiene una bebida en Frío y un bocadillo en Plancha. Si se pide tostar el pan después de que ambas zonas hayan terminado, Plancha vuelve a preparación. Frío sigue lista. El número 48 volverá a aparecer entre los listos cuando Plancha confirme la corrección y termine la preparación.

### Copias corregidas en cocina

Con una [impresora automática de cocina](#impresión-directa-con-el-agente-local), cada corrección actualiza la copia pendiente de la misma barra y zona. Si el agente ya ha recogido la copia anterior, Filà prepara una nueva. La cabecera indica **CAMBIO** y la versión. Utiliza siempre la versión más reciente de esa zona. La copia contiene todas las indicaciones vigentes aunque se haya retirado una nota. Las impresoras manuales requieren solicitar la copia desde la pantalla. Las correcciones no generan otra impresión del justificante de venta ni modifican el visor del cliente.

## Pedidos por TPV

La cábila puede ofrecer pago desde la carta móvil, por QR en la barra y mediante [datáfono Stripe Terminal](#datáfonos-stripe-terminal). Cada canal requiere autorización propia. En los pagos web el cliente paga en la página del comercio con tarjeta o con Bizum si está disponible en su terminal Redsys.

### Activación por temporada

1. Confirma con el proveedor que el comercio puede cobrar pedidos. En el archivo privado de la cábila, dentro de `config`, cambia `"orders": false` a `"orders": true`. Conserva `topups` según corresponda. Si el TPV ya estaba activo, resuelve los cobros pendientes antes del cambio y usa un nuevo UUID en `endpoint`. En Stripe registra el nuevo destino y su secreto.
2. En **Cobros y banco → Recibos → TPV de cuotas**, activa esa versión del comercio. Al cambiar de comercio se retiran los permisos anteriores de pedidos, entradas y recargas.
3. En **Caja y tickets → Configuración → Pedidos por TPV → Configurar cobros**, elige los canales de pago. Puedes activar **Pedidos desde el móvil**, **QR de pago en la barra** y, si hay lectores configurados, **Datáfonos Stripe Terminal**. Confirma y guarda. Repite la autorización al empezar otra temporada.
4. Activa **TPV** en las reglas de venta de cada ubicación o evento, asigna precios en euros y configura la conversión si se admiten pagos mixtos. Para la carta móvil habilita también los pedidos, la entrega, el horario y la capacidad de cocina. En barra, abre la caja de la ubicación.

### Cobro y reservas

En los pagos web se aplican estas reglas.

- **Desde la carta** el socio o invitado con sesión selecciona su carnet, la entrega y los productos. Si elige TPV puede aplicar puntos y pagar la diferencia. Al pulsar **Reservar y pagar**, revisa el importe y accede al proveedor.
- **En barra** el camarero prepara la cesta y lee el carnet. Tras elegir TPV, pulsa **Mostrar QR de pago**. El cliente escanea este segundo QR en su móvil y abre la pasarela sin iniciar sesión. Mantén el QR a la vista solo del cliente. El enlace permite pagar ese pedido y consultar su estado hasta una hora después del límite de la reserva.
- Se admite una reserva abierta por carnet. Filà retiene existencias, puntos y, cuando corresponda, una plaza de cocina. El TPV requiere conexión. El pedido se convierte en ticket tras recibir la autorización firmada con la reserva vigente. Espera el número de ticket en Filà antes de servir.
- La reserva dura **15 minutos con Redsys** y **40 minutos con Stripe Checkout**. Con Stripe Checkout inicia la sesión de pago dentro de los primeros siete minutos. El enlace de pago vence dos minutos antes del fin de la reserva para dar margen a la notificación. Consulta los [plazos de Checkout](https://docs.stripe.com/api/checkout/sessions/create). Para recuperar el mismo pedido usa **Retomar pago** o **Mostrar QR** en el historial.
- Si el TPV rechaza el pago o vence la reserva, Filà libera las existencias y los puntos. Cerrar la ventana del navegador mantiene la reserva hasta recibir la respuesta o alcanzar el límite.

### Datáfonos Stripe Terminal

Esta opción permite cobrar **pedidos presenciales de barra en euros**. Funciona con un lector inteligente conectado a internet y registrado en la cuenta del comercio. La integración usa el servidor de Filà, sin instalar el agente de impresoras en el lector. Las cuotas, las recargas y la carta móvil mantienen sus propios pagos web.

#### Preparar los lectores

1. Activa Stripe Terminal para el comercio. Registra el lector en la ubicación de Stripe correspondiente, revisa su conectividad y copia su identificador `tmr_…`. Consulta la [disponibilidad por país y lector](https://docs.stripe.com/terminal/payments/regional?integration-country=ES) y el [cobro desde el servidor](https://docs.stripe.com/terminal/payments/collect-card-payment?terminal-sdk-platform=server-driven).
2. En **Caja y tickets → Configuración → Pedidos por TPV**, abre **Identificadores de ubicación para Stripe Terminal**. Copia el identificador de Filà de cada barra. La principal usa `main`. Los nombres visibles pueden cambiar.
3. En el [JSON privado del comercio Stripe](#stripe-checkout-con-tarjeta), sustituye `orders` por `true` y añade `readers` dentro de `config`. El siguiente fragmento muestra ambos campos. Sustituye el identificador del lector por el del comercio. Usa una entrada por ubicación y un lector distinto en cada una. Se admiten hasta 32 lectores dentro del límite de 8 KiB del archivo.

```json
{
  "orders": true,
  "readers": {
    "main": { "id": "tmr_SUSTITUIR", "label": "Barra principal" }
  }
}
```

4. La clave privada del servidor necesita permisos para consultar lectores, [enviarles el pago](https://docs.stripe.com/api/terminal/readers/process_payment_intent), crear, consultar y cancelar objetos `PaymentIntent`. Conserva los permisos de Checkout. En el [destino de notificaciones](https://docs.stripe.com/webhooks), añade los eventos `payment_intent.succeeded` y `payment_intent.canceled` a los de Checkout. Usa eventos con el objeto completo. Mantén las claves y el secreto de firma fuera de la web y de los repositorios.
5. Si cambias una configuración ya activa, resuelve primero los pedidos pendientes y usa un nuevo UUID, destino y secreto como se indica en [Activar el TPV](#activar-el-tpv). Activa el comercio en **Recibos**. En **Caja y tickets → Configuración → Pedidos por TPV → Configurar cobros**, marca **Datáfonos Stripe Terminal**, revisa la relación de barras y lectores y confirma la temporada. Puedes habilitar el QR web y la carta móvil por separado. Activa **TPV** en la regla de venta y abre la caja de la ubicación.

#### Cobrar y recuperar un pedido

- En barra, lee el carnet del socio o invitado, elige los productos y pulsa **TPV**. Si también hay QR de pago, elige el datáfono en **Cobro con tarjeta**. Pulsa **Reservar para datáfono**. Revisa el nombre del lector y el importe pendiente tras descontar los puntos. Solo **Enviar al datáfono** solicita la tarjeta.
- El lector queda reservado para un pedido. Espera el número de ticket en Filà antes de servir. La presentación de una tarjeta o la apertura del diálogo por sí solas no crean un ticket. La reserva dura 15 minutos. Los últimos 45 segundos se destinan a recibir el resultado.
- Si se corta la conexión, vuelve a **Pedidos por TPV → Consultar datáfono → Consultar pago**. Si Stripe sigue procesando el pago, espera. Cuando Filà indique que se puede volver a presentar la tarjeta, utiliza el mismo pedido. El responsable de la venta necesita permiso de camarero en esa barra y turno para enviarlo. Administración puede consultar y cancelar los pedidos de otros operadores desde **Caja y tickets → Cajas**.
- Para desistir usa **Cancelar cobro → Confirmar cancelación**. Si el lector sigue esperando una tarjeta, cancela en el propio equipo y repite la confirmación en Filà. [Cancelar un pago pendiente](https://docs.stripe.com/api/payment_intents/cancel) y devolver un cargo confirmado son operaciones distintas.
- Sin envío al lector, la reserva caduca automáticamente. Si ya hay un pago asociado, Filà retiene las existencias, los puntos y el lector hasta resolverlo. Una confirmación tardía pasa a revisión sin enviar la comanda. Antes de **Revisar y cerrar**, contrasta en Stripe el importe y la referencia `fila_order`, resuelve el cargo o cancela el pago pendiente y registra el motivo. El cierre administrativo por sí solo no detiene un cobro externo.

### Incidencias y devoluciones

Revisa **Caja y tickets → Cajas → Pedidos por TPV**. La lista muestra hasta 100 pedidos y da prioridad a incidencias y reservas abiertas. Contrasta la referencia, el importe y el estado en la pasarela. Una autorización tardía o una respuesta contradictoria queda en revisión. Si falta el ticket, no se envía la comanda. Si ya existe, se conserva para la revisión.

Resuelve el cobro con el proveedor antes de pulsar **Revisar y cerrar** e indica el motivo. El cierre administrativo libera la reserva pendiente. Un enlace externo ya emitido puede seguir activo. Para una devolución de ticket, tramita primero el reintegro en la pasarela y confírmalo después en **Tickets → Devolver**. Ninguna de estas acciones realiza el reintegro bancario. Completa las reservas antes del arqueo y resuelve las incidencias antes del cambio de temporada.

## Carnets en Apple Wallet y Google Wallet

### Certificados para los pases

**¿Sirve Let’s Encrypt?** Sí, para el HTTPS de la web y de la descarga del carnet. La firma de cada pase depende de su emisor.

| Uso | Credenciales | Dónde se configuran |
|---|---|---|
| Web y descarga por HTTPS | Certificado de [Let’s Encrypt](https://letsencrypt.org/es/) u otra autoridad TLS y su clave | Nginx, en `ssl_certificate` y `ssl_certificate_key` |
| Firma de un archivo `.pkpass` | [Pass Type ID Certificate de Apple](https://developer.apple.com/help/account/capabilities/create-wallet-identifiers-and-certificates/), clave del emisor e intermedio WWDR correspondiente | Variables `FILA_APPLE_CERT`, `FILA_APPLE_KEY` y `FILA_APPLE_WWDR` |
| Actualización de un pase de Apple Wallet | El certificado Pass Type ID y la misma clave del emisor | [Servicio de actualizaciones y APNs](#actualizaciones-de-apple-wallet) |
| Alta de un pase en Google Wallet | [Cuenta de servicio autorizada](https://developers.google.com/wallet/generic/getting-started/auth/rest) y clave JSON | Variables `FILA_GOOGLE_KEY_FILE`, `FILA_GOOGLE_ISSUER` y `FILA_GOOGLE_CLASS` |

No copies la clave privada de Nginx al directorio de Wallet. Renueva por separado el certificado de Apple cuando corresponda. Para el carnet web con QR y el ticket impreso puedes utilizar Filà sin configurar los emisores de Wallet.

### Preparar los archivos de Apple

1. En [Apple Developer](https://developer.apple.com/help/account/capabilities/create-wallet-identifiers-and-certificates/), registra un identificador de pase, por ejemplo `pass.es.ejemplo.fila`. Crea el certificado **Pass Type ID** con una solicitud de certificado (CSR) y conserva la clave privada usada para generarla.
2. Descarga el certificado del pase y el [intermedio de Apple](https://www.apple.com/certificateauthority/) correspondiente. La [tabla de Apple](https://developer.apple.com/help/account/certificates/wwdr-intermediate-certificates/) asigna **WWDR G4** a Pass Type ID. Usa el intermedio que corresponda a tu certificado.
3. Trabaja en un directorio privado. Si los dos archivos `.cer` están en formato DER, conviértelos por separado con [OpenSSL](https://docs.openssl.org/3.5/man1/openssl-x509/). Sustituye los nombres de entrada por los que hayas descargado.

```sh
umask 077
openssl x509 -inform DER -in pass.cer -outform PEM -out emisor.pem
openssl x509 -inform DER -in AppleWWDRCAG4.cer -outform PEM -out wwdr.pem
```

Si guardaste la clave de la solicitud en un PEM, úsalo como `clave.pem`. Si has exportado la identidad desde el llavero del Mac en un archivo `.p12`, [extrae su clave](https://docs.openssl.org/3.5/man1/openssl-pkcs12/) en el mismo directorio privado. OpenSSL te pedirá la contraseña del archivo y una nueva para el PEM. Guarda la del PEM en `FILA_APPLE_PASSWORD`.

```sh
umask 077
openssl pkcs12 -in pase.p12 -nocerts -out clave.pem
```

### Configurar emisores

Configura las credenciales de emisión en el servidor. El carnet usa un QR fijo. Las notificaciones a titulares requieren además el servicio de comunicaciones. Guarda los ficheros en un directorio privado, legible por el usuario `fila` y fuera del árbol de la web. Añade únicamente las variables de los emisores que utilices.

Usa rutas absolutas y permisos `0640` con propietario `root` y grupo `fila`. Filà rechaza una clave privada o un JSON si otros usuarios pueden leerlo o el grupo puede modificarlo. En Linux, copia solo los archivos del proveedor que vayas a utilizar desde el directorio privado del servidor.

```sh
sudo install -d -o root -g fila -m 0750 /etc/fila/wallet
# Apple Wallet
sudo install -o root -g fila -m 0640 emisor.pem clave.pem wwdr.pem /etc/fila/wallet/
# Google Wallet
sudo install -o root -g fila -m 0640 servicio.json /etc/fila/wallet/
```

**Apple Wallet** requiere `openssl` y `zip` en el servidor. Configura el [certificado de pases de Apple](https://developer.apple.com/documentation/walletpasses/building-a-pass), su clave privada y el certificado intermedio WWDR correspondientes, en PEM. Si la clave está cifrada, añade `FILA_APPLE_PASSWORD` en el archivo privado.

```ini
FILA_APPLE_CERT=/etc/fila/wallet/emisor.pem
FILA_APPLE_KEY=/etc/fila/wallet/clave.pem
FILA_APPLE_WWDR=/etc/fila/wallet/wwdr.pem
FILA_APPLE_TEAM=<identificador-del-equipo>
FILA_APPLE_TYPE=<identificador-del-tipo-de-pase>
```

**Google Wallet** requiere una [cuenta de emisor de Google Wallet](https://developers.google.com/wallet/generic/getting-started/issuer-onboarding), acceso de publicación y una cuenta de servicio autorizada. Crea una clase genérica, introduce el número del emisor y usa solo la parte de la clase que sigue al punto del identificador.

```ini
FILA_GOOGLE_KEY_FILE=/etc/fila/wallet/servicio.json
FILA_GOOGLE_ISSUER=<numero-del-emisor>
FILA_GOOGLE_CLASS=<sufijo-de-la-clase>
```

Reinicia Filà con `sudo systemctl restart fila`. El titular puede solicitar el pase desde su carnet. El servidor aplica el estado y saldo actuales al leer el QR.

Para mostrar los puntos en Android, consulta [Saldo actualizado en Google Wallet](#saldo-actualizado-en-google-wallet). Para enviar mensajes, consulta [Actualizaciones de Apple Wallet](#actualizaciones-de-apple-wallet) y [Mensajes directos en Google Wallet](#mensajes-directos-en-google-wallet). La emisión de un pase y el consentimiento para enviar mensajes son independientes.

### Estado y renovación de Wallet

Abre **Administración de plataforma → Estado del sistema → Pases de Wallet**. Pulsa **Actualizar** tras cambiar los archivos. Si cambias variables de entorno, reinicia primero el servicio.

- **Apple** muestra la caducidad de Pass Type ID y WWDR en la hora local del navegador. Aparece un aviso cuando quedan 30 días o menos. Filà compara equipo, tipo de pase y clave privada, comprueba la firma del certificado con el intermedio suministrado y busca `openssl` y `zip`. Si el certificado está caducado o aún no es válido, bloquea la emisión. Al renovar, instala el nuevo certificado y la clave correspondiente manteniendo el identificador de pase.
- **Google** revisa el formato de emisor y clase y la lectura de la clave RSA. Confirma la autorización de la cuenta y la publicación de la clase en la consola de Google Wallet.
- **Configurado** describe el estado de los archivos locales. El panel no emite pases, consulta revocaciones ni valida la cadena hasta una raíz de confianza. Obtén los certificados directamente de Apple. El navegador recibe el estado y las fechas, sin rutas ni claves.

## Autorizaciones y privacidad

Cada solicitud de datos pertenece a una cábila. Para gestionarla abre **Mi cuenta → Privacidad y documentos** desde una sesión personal. Los terminales de turno y las vistas de demostración por rol tienen este acceso bloqueado.

### Crear una declaración

1. En **Administrar**, escribe un título y elige **Consentimiento** o **Autorización de menor**. Puedes añadir hasta 6000 caracteres de texto común. El título y el texto son visibles para los miembros de la cábila. Evita poner nombres, datos particulares o enlaces privados en estas instrucciones.
2. Elige quién puede consultar la respuesta y fija entre 1 y 3650 días de conservación. Si eliges **Solo la persona titular**, la administración puede atender una petición de supresión sin consultar el contenido.
3. Para pedir una comprobación adicional, marca **Exigir confirmación con llave de acceso** y pulsa **Crear campo**. El resto de declaraciones mantienen la aceptación con el nombre de la cuenta. Las solicitudes de texto libre y de PDF se configuran por separado.
4. Si necesitas modificar la declaración, cierra el campo y crea otro. Las respuestas anteriores conservan el contenido y el plazo originales.

### Aceptar con una llave de acceso

El titular necesita una llave registrada en **Mi cuenta → Registrar llave de acceso** y un navegador compatible con [WebAuthn](https://www.w3.org/TR/webauthn-3/) y [la lectura de opciones de credencial](https://developer.mozilla.org/en-US/docs/Web/API/PublicKeyCredential/parseRequestOptionsFromJSON_static). Usa el dominio HTTPS principal de Filà al registrar la llave y al confirmar la declaración.

1. Abre **Mi ficha**. Para una autorización de menor selecciona a la persona a cargo. Filà permite hacerlo al titular adulto activo de la misma familia en la temporada vigente. La cábila debe comprobar la relación de tutela por separado.
2. Lee el texto, marca la aceptación y escribe el nombre exacto de tu cuenta. Pulsa **Revisar y firmar**. Comprueba en la pantalla de revisión el firmante, la cábila, la temporada, el menor si corresponde, el texto, la visibilidad y el plazo. Una nueva respuesta al mismo campo para la misma persona sustituye la anterior.
3. Pulsa **Confirmar con mi llave** y completa la comprobación en tu dispositivo. Dispones de tres minutos para terminar. Si la sesión cambia, se retira la llave o cambian los datos, vuelve a revisar la declaración. Si se pierde la conexión, consulta **Registros** antes de repetir la operación.

### Justificantes y conservación

En **Registros → Consultar** puedes recuperar el justificante de una nueva aceptación y descargarlo en JSON. Incluye la declaración, la persona que acepta, el menor cuando corresponda, el método, el número de registro y las fechas. Filà comprueba la cuenta y registra su aceptación. El justificante es una copia de ese registro interno. No incorpora un certificado personal de firma de documentos ni permite comprobar desde el archivo si hubo una retirada posterior.

**Retirar y borrar** elimina una respuesta concreta. El borrado no alcanza los archivos ya descargados ni las copias de seguridad antiguas.

### Solicitudes de supresión

**Para la persona titular**

Entra con tu cuenta personal en **Mi cuenta → Privacidad y documentos → Supresión**. En **Mis solicitudes** pulsa **Nueva solicitud de supresión** y comprueba el nombre de la cábila. Marca una o varias categorías y pulsa **Enviar solicitud**. Puedes mantener una solicitud abierta por cábila.

| Categoría | Qué puede hacer Filà si se aprueba |
|---|---|
| Campos y documentos | Borrar los campos adicionales, PDF, declaraciones y justificantes enviados desde esa cuenta en la cábila, incluidas las autorizaciones de menores. Los campos privados mantienen su visibilidad. Hasta la resolución o retirada no se admiten nuevas entregas de esa cuenta en la cábila. |
| Correo de la ficha | Vaciar la dirección de contacto vinculada a esa ficha en todas las temporadas y retirar sus invitaciones pendientes. El correo de acceso a la cuenta se mantiene. |
| Foto del carnet | Eliminar la imagen de la ficha vinculada. El QR, el PIN, los puntos y el estado del carnet se mantienen. |
| Avisos externos | Retirar el teléfono de avisos, las vinculaciones Web Push de la cábila y los permisos para avisos externos, incluidos los de Wallet. Los avisos ya enviados o en curso pueden llegar. Se mantiene la preferencia del buzón interno y la actualización de saldos en Wallet. |
| Otros datos | Pedir una revisión manual. Describe los datos o actuaciones en 10 a 2000 caracteres. Evita adjuntar claves, documentos, información bancaria o datos innecesarios de terceros. |

Solo se muestran el correo de la ficha y la foto si tu cuenta tiene una ficha vinculada. Las acciones automáticas conservan el nombre, la cuenta, los movimientos, las cuotas, los asientos, las trazas de actividad y los datos de otras personas. Los expedientes y datos que deban revisarse fuera de estas categorías corresponden al responsable de la cábila.

Al abrir **Privacidad y documentos**, el acceso **Respuestas disponibles** muestra cuántas resoluciones puedes consultar en tu cuenta. En administración, **Solicitudes pendientes de la cábila** abre directamente la cola de la entidad actual. Estos accesos aparecen cuando el recuento es mayor que cero.

En **Mis solicitudes** puedes abrir el detalle, retirar una petición pendiente o descargar un justificante JSON. La lista incluye tus solicitudes de otras cábilas. Si ya no perteneces a ninguna, entra en **Mis solicitudes de supresión** desde la pantalla de acceso sin cábila asignada. La cuenta debe seguir activa. El justificante descargado queda sin cifrar.

**Para la administración**

1. En **Supresión → Solicitudes de la cábila**, abre la solicitud por nombre o referencia. La primera consulta marca la petición como **En revisión**. Los campos de visibilidad privada siguen sin mostrarse.
2. Revisa la identidad y el alcance. Indica solo las medidas que vas a aplicar. Si la persona ha cambiado de ficha o ha dejado la cábila, las opciones que ya no pueden aplicarse a esa vinculación se desactivan. Para **Otros datos**, marca la confirmación solo después de completar las actuaciones manuales y descríbelas en la respuesta.
3. Explica las actuaciones y el motivo de cualquier conservación en 20 a 2000 caracteres. Fija el plazo de conservación de la solicitud y su respuesta, entre 1 y 3650 días desde el cierre. Los 90 días iniciales son un valor editable. Este plazo es independiente del tiempo para responder.
4. Confirma la revisión y pulsa **Resolver solicitud**. El borrado de las categorías seleccionadas es irreversible. Si pasan 15 minutos o cambia la información relevante, vuelve a abrir el expediente antes de resolverlo. La respuesta se publica en la cuenta del titular. No se envía por correo o SMS.
5. Activa **Mostrar las resueltas** para consultar los resultados. El estado distingue una actuación completa, una parcial o una respuesta sin medidas. Al vencer el plazo desaparecen la petición y la respuesta de las consultas y de la exportación personal. La limpieza periódica elimina el registro de la base activa. Las solicitudes abiertas siguen pendientes hasta que se retiren o resuelvan.

La cábila debe revisar los plazos, las excepciones, las comunicaciones a terceros y el tratamiento de los datos conservados en copias y sistemas externos. Antes de reabrir una copia restaurada, revisa las supresiones posteriores a su fecha. Consulta las [orientaciones de la AEPD sobre el ejercicio de derechos](https://www.aepd.es/derechos-y-deberes/conoce-tus-derechos) y los [artículos 12, 17 y 19 del RGPD](https://eur-lex.europa.eu/legal-content/ES/TXT/?uri=CELEX%3A32016R0679).

### Descargar mis datos

En **Mi ficha → Descargar mis datos en JSON**, el archivo `fila.personal.v2` abarca las temporadas de la cábila seleccionada. Incluye, cuando corresponda, los siguientes datos.

| Apartado | Información |
|---|---|
| Ficha y documentos | Datos de cuenta, roles, fichas por temporada, campos y autorizaciones vigentes y PDF en base64. |
| Solicitudes de supresión | Solicitudes abiertas y respuestas aún disponibles de esta cábila, con las fechas, categorías y actuaciones. |
| Cuotas y puntos | Cuotas a nombre del titular, recibos propios, movimientos, lotes con vencimiento, alias propios y solicitudes de transferencia con sus plazos y fechas de resolución, sin identificar a la contraparte. |
| Compras y monederos | Resumen de tickets personales, recargas y movimientos de monederos de invitado vinculados a la cuenta. |
| Eventos y turnos | Reservas, entradas asignadas, pasos por el control de acceso, disponibilidad, turnos y fichajes. |
| Comunicaciones | Canales autorizados, teléfono configurado, estados de entrega, dispositivos Web Push y datos de alta o actualización de Wallet. |

Los importes se expresan en céntimos. `yr` identifica la temporada. Las marcas de tiempo numéricas se expresan en segundos Unix. Las credenciales, los códigos QR, las claves de notificación, las notas internas de caja y los datos de otros familiares quedan fuera. Guarda las descargas en un lugar privado. **Los JSON se descargan sin cifrar.**

## Acceso con Google y Apple

Cada proveedor es opcional. **Vincula la identidad desde una cuenta de Filà que ya exista**. El proceso de vinculación conserva las cuotas, saldos y permisos existentes. No crea una cuenta nueva ni busca otra por su dirección de correo. El proveedor acredita la identidad y Filà comprueba la vinculación y el segundo factor.

Prepara el dominio HTTPS definitivo con `FILA_PUBLIC_ORIGIN`, asegura que el servidor tiene la hora correcta y permite la salida HTTPS hacia el proveedor. En los ejemplos, sustituye `fila.ejemplo.es` por el dominio principal. Registra la URL exacta de retorno, sin añadir barra final, parámetros ni fragmentos. Usa el dominio principal también en instalaciones con alias de cábila.

### Google

1. Crea un [cliente OAuth de aplicación web en Google](https://developers.google.com/identity/openid-connect/openid-connect) y configura la pantalla de consentimiento para los usuarios de la instalación.
2. Registra `https://fila.ejemplo.es/acceso/google` como URI de redirección autorizada.
3. En el archivo privado `/etc/fila/fila.env` añade las credenciales de ese cliente. El acceso solicita únicamente el identificador de OpenID Connect.

```ini
FILA_SIGNIN_GOOGLE_CLIENT=<identificador>.apps.googleusercontent.com
FILA_SIGNIN_GOOGLE_SECRET=<secreto-del-cliente>
```

### Apple

1. [Configura Sign in with Apple para la web](https://developer.apple.com/help/account/capabilities/configure-sign-in-with-apple-for-the-web/) con un Services ID asociado al App ID principal. Registra `fila.ejemplo.es` y la URL de retorno `https://fila.ejemplo.es/acceso/apple`.
2. [Crea una clave privada para Sign in with Apple](https://developer.apple.com/help/account/capabilities/create-a-sign-in-with-apple-private-key/). Conserva el archivo `.p8` fuera del repositorio. Anota el identificador de la clave y el del equipo.
3. Instala la clave en una ruta privada y absoluta. Sustituye la ruta de origen y utiliza un archivo ordinario sin enlaces simbólicos.

```sh
sudo install -d -o root -g fila -m 0750 /etc/fila/acceso
sudo install -o root -g fila -m 0640 /ruta/privada/AuthKey.p8 /etc/fila/acceso/apple.p8
```

4. Añade estos ajustes a `/etc/fila/fila.env`. Utiliza el Services ID como cliente y los identificadores de diez caracteres de tu equipo y tu clave.

```ini
FILA_SIGNIN_APPLE_CLIENT=<services-id>
FILA_SIGNIN_APPLE_TEAM=<team-id>
FILA_SIGNIN_APPLE_KEY_ID=<key-id>
FILA_SIGNIN_APPLE_KEY_FILE=/etc/fila/acceso/apple.p8
```

La clave de acceso de Apple, el certificado Pass Type ID de Wallet y el certificado TLS de la web tienen funciones distintas. Google también separa el cliente OAuth del acceso de la cuenta de servicio de Wallet. Consulta la [tabla de certificados](#certificados-para-los-pases).

### Vincular y retirar una identidad

- Reinicia con `sudo systemctl restart fila` después de configurar las credenciales. Mantén `/etc/fila/fila.env` con propietario `root` y modo `0600`. El servidor necesita los certificados raíz del sistema actualizados.
- Entra en Filà con un método que ya tengas. En **Mi cuenta** elige **Vincular Google** o **Vincular Apple**, confirma la contraseña de Filà y selecciona tu cuenta personal en la página del proveedor. Completa la vinculación en la misma pestaña y confirma el segundo factor si lo utilizas.
- Para entrar en adelante, pulsa **Continuar con Google** o **Continuar con Apple**. La autorización se inicia en una pestaña con almacenamiento de sesión disponible. Tras volver a Filà tienes cinco minutos para confirmar. Si interrumpes la operación, vuelve a empezar.
- Solo puedes vincular una identidad de cada proveedor por cuenta de Filà. Una identidad vinculada no se puede asociar a otra cuenta. Un cambio del identificador de cliente puede exigir retirar y volver a establecer el vínculo.
- Para desvincular, abre **Mi cuenta** y confirma tu contraseña y el segundo factor correspondiente. Se cierran las demás sesiones iniciadas con ese proveedor en Filà. Para gestionar además los permisos de la cuenta externa, utiliza los ajustes del propio proveedor.

## Acceso e invitaciones por correo

El inicio de sesión por correo y el envío de invitaciones son opcionales. Se configuran de forma independiente de las campañas. El buzón de acceso debe ser personal, estar protegido y permanecer bajo el control del titular. Si varias personas usan la misma dirección, mantén desactivado este método de acceso.

### Configurar el remitente

La instalación debe tener su dominio HTTPS definitivo en `FILA_PUBLIC_ORIGIN` y una cuenta administradora ya creada. Utiliza una [clave de envío de Resend](https://resend.com/docs/dashboard/api-keys/introduction) autorizada para los [dominios verificados](https://resend.com/docs/dashboard/domains/introduction) de los remitentes. Evita la reescritura y el seguimiento de enlaces en mensajes de acceso.

1. Edita `/etc/fila/fila.env` con `sudoedit`. Este archivo es privado, propiedad de `root` y de modo `0600`. Sustituye la clave y los correos de ejemplo.

```ini
FILA_ACCESS_RESEND_KEY=<clave-de-envio>
FILA_ACCESS_FROM=acceso@fila.ejemplo.es
FILA_INVITATION_SENDERS='{"la-estrella":"altas@estrella.ejemplo.es","la-torre":"altas@torre.ejemplo.es"}'
```

2. Conserva `FILA_ACCESS_FROM` para habilitar el acceso por correo en toda la instalación. Para permitir solo invitaciones, omítela. La lista `FILA_INVITATION_SENDERS` autoriza el envío de invitaciones únicamente para las cábilas indicadas. Puedes omitirla si solo necesitas el acceso.
3. Reinicia con `sudo systemctl restart fila`. La API envía estos mensajes directamente a Resend con la clave indicada. Este servicio es independiente del temporizador de campañas. Al solicitar un mensaje se puede consumir cuota de la cuenta del proveedor.

### Activar el acceso en Mi cuenta

Entra con tu contraseña o tu llave. Abre **Mi cuenta → Activar acceso por correo**, confirma la contraseña y pulsa **Enviar código**. Escribe las ocho cifras que recibirás en el correo asociado a tu cuenta. Si utilizas segundo factor, introduce también el código de tu autenticador o uno de recuperación. El acceso por correo se activa para la cuenta en todas sus cábilas.

En el siguiente inicio de sesión pulsa **Entrar por correo**, indica tu dirección y elige una de estas opciones cuando recibas el mensaje.

- **Código**. Introduce las ocho cifras en la misma pantalla donde las pediste. Si tienes una invitación en curso, este método permite continuar en esa pestaña.
- **Enlace**. Ábrelo en el navegador y confirma la dirección en la que lo recibiste. Puede ser otro dispositivo. Continúa únicamente si solicitaste el acceso.

El enlace y el código caducan a los diez minutos. Una vez dentro se invalidan las solicitudes de acceso pendientes de esa cuenta. Cinco fallos invalidan una solicitud. Se permiten hasta tres solicitudes por dirección en cinco minutos. El segundo factor sigue siendo obligatorio cuando está configurado. No compartas mensajes ni códigos.

Si no llega el correo, revisa el buzón no deseado, el remitente y las credenciales del servidor. La respuesta pública es la misma para una dirección desconocida, una cuenta con esta opción desactivada y una cuenta habilitada. La contraseña y las llaves siguen disponibles. **Mi cuenta → Desactivar acceso por correo** invalida los enlaces y códigos pendientes y cierra las demás sesiones iniciadas por correo. El PIN de turno de caja o barra se mantiene separado.

### Enviar una invitación

En **Equipo y roles** crea una invitación personal o utiliza **Crear invitación para el responsable** en la ficha familiar. Al mostrar el QR, revisa la dirección y pulsa **Enviar invitación desde Filà**. Solo puede enviarla la cuenta administradora que la creó. El servidor obtiene el correo de la invitación guardada. También puedes copiar el enlace o abrir un borrador en tu cliente de correo.

Crear el enlace no envía el mensaje. La aceptación del proveedor se muestra al remitente. El destinatario debe abrir el enlace y crear una cuenta o iniciar sesión con la dirección invitada. El enlace caduca a las 48 horas de crearse y se puede revocar desde **Equipo y roles**. Si cierras el diálogo antes de enviarlo, crea una nueva invitación para sustituir la anterior.

## Correo, SMS, WhatsApp y avisos de Wallet

El buzón de Filà es interno. Para recibir notificaciones con Filà cerrada activa [Web Push](#avisos-web-push). Para las campañas por correo puedes habilitar Resend, un relé HTTPS propio o ambos. Para SMS y WhatsApp Business puedes elegir Twilio o el relé. Para Wallet puedes enviar [mensajes directos a Google Wallet](#mensajes-directos-en-google-wallet) o utilizar la integración de tu relé. Para Apple puedes activar [actualizaciones directas del carnet y avisos](#actualizaciones-de-apple-wallet). Cada destinatario elige sus canales en **Comunicaciones → Preferencias**. El canal externo empieza desactivado para el usuario.

### Alcance de los comunicados

En **Comunicaciones → Comunicados → Redactar** o desde una plantilla, escribe el título y el cuerpo. Selecciona un grupo de cuentas, los canales y, si procede, la hora de publicación. La hora se introduce en la zona del navegador.

- Puedes elegir todas las cuentas, un rol de la cábila, cuotas pendientes, puntos que caducan en siete días o turnos de las próximas 24 horas. Las tres últimas condiciones admiten **Automatizar al cumplir la condición**. Una campaña automática avisa una sola vez por cuenta y canal. Para avisos de cada plazo o turno, configura los [recordatorios por temporada](#recordatorios-por-temporada).
- En **Por evento**, elige una actividad de la temporada. Puedes dirigirte a quienes tienen reserva, a titulares de entradas vigentes, a la unión de ambos grupos o al personal con turno asignado. Una reserva y dos entradas a nombre de la misma cuenta representan un destinatario. Quedan fuera las entradas sin cuenta titular, revocadas o retenidas para devolución. Una reserva de un familiar sin cuenta propia no se atribuye automáticamente al titular de la familia.
- Pulsa **Calcular destinatarios**. Esta operación consulta las cuentas y sus preferencias sin crear la campaña ni contactar con el proveedor. En el grupo figuran las cuentas elegibles que coinciden con la selección. Con algún canal cuenta cuántas tienen al menos uno disponible. Avisos previstos suma una copia por cuenta y canal. Los dispositivos Web Push vinculados se muestran aparte.
- **Avisos excluidos por canal** explica las exclusiones por preferencia, edad o pase no disponible. Las cuentas de menores solo pueden recibir el aviso en el buzón interno. El cálculo no comprueba si el teléfono acepta mensajes, si el servidor tiene saldo o si el operador entregará cada aviso.

**Ejemplo.** De 40 cuentas con reserva, 30 aceptan el buzón y 15 el correo. Si 10 utilizan ambos canales, se prevén 45 avisos para 35 cuentas distintas. Cinco cuentas se quedan sin canal disponible.

Revisa el texto, el grupo, los canales y la fecha. Pulsa **Editar** para corregirlos. Para publicar, marca la confirmación y pulsa **Publicar** o **Programar**. Twilio requiere además la autorización de coste. Si cambian los destinatarios entre la vista previa y la confirmación, vuelve a calcular. Las campañas programadas y automáticas calculan de nuevo el grupo al distribuirse. La cifra inicial puede cambiar. Un evento cancelado deja de admitir destinatarios. Los avisos ya publicados en el buzón se retiran desde la ficha de campaña.

#### Interpretar el informe

En **Comunicados** pulsa la cifra de cuentas únicas. Filà cuenta una sola vez cada cuenta con registros para esa campaña, incluidos los retirados y los pendientes. **Con lectura** reúne las cuentas que han marcado el aviso como leído en Filà o que tienen confirmación de lectura del proveedor. Una marca en Filà puede corresponder tanto al buzón como al navegador. Los estados de aceptación, envío y entrega se muestran por separado. Ninguno equivale por sí mismo a una lectura.

**Grupo al iniciar la distribución** conserva la estimación agregada al comenzar el reparto de los nuevos comunicados. Una campaña automática puede sumar otras cuentas con el tiempo. Los recordatorios recurrentes y las campañas ya distribuidas antes de actualizar conservan los datos disponibles. El CSV incluye todas las campañas del filtro, una fila de totales por campaña y filas separadas por canal y estado. No contiene teléfonos, direcciones ni el texto del mensaje. Los títulos sí se exportan.

En **Preferencias → Cambios en mis canales** se muestran los últimos 20 cambios personales desde la actualización. El historial anota los canales y si cambió el teléfono de avisos, sin guardar el número en el registro histórico. También se incluye en la exportación personal. Al retirar un canal o cambiar de teléfono se bloquean los reintentos afectados. Si el proveedor ya recibió un aviso, podría entregarlo igualmente.

### Recordatorios por temporada

Los recordatorios están desactivados de inicio. La administración puede activar una regla por tipo en **Comunicaciones → Recordatorios**. Los plazos de pago usan el calendario de la cuota, incluidas las prórrogas. Las fechas y las horas de los avisos se calculan en UTC.

| Regla | Cuándo se aplica | Destinatario |
|---|---|---|
| Vencimiento de cuota | Entre 1 y 30 días antes, incluido el día del vencimiento. Para aportaciones libres se usa la fecha final. | Titular adulto de la cuota individual o familiar. |
| Plazo pendiente | Entre 1 y 30 días después del vencimiento. En el último plazo se añaden los días de gracia. | Titular adulto mientras siga pendiente ese plazo. |
| Caducidad de puntos | Entre 1 y 30 días antes de caducar. Los saldos disponibles de cuota, compra y promoción se agrupan por el último día de uso. | Cada cuenta con puntos disponibles, según el reparto familiar. |
| Próximo turno | Entre 1 y 72 horas antes del inicio. Se excluyen los turnos iniciados o cancelados y los de eventos cancelados. | La persona que tiene el turno asignado. |

1. En la temporada activa pulsa **Configurar recordatorio**. Elige el plazo y al menos un canal. **Buzón interno** funciona sin proveedor. Para notificaciones con la aplicación cerrada prepara [Web Push](#avisos-web-push). El correo directo requiere un [remitente de Resend](#correo-directo-con-resend) autorizado y el proceso de envíos activo.
2. Pulsa **Calcular destinatarios**. La estimación indica cuántas cuentas cumplen la condición ahora, cuántos avisos nuevos corresponden y qué canales tienen autorizados. No genera mensajes. Una persona con dos turnos distintos puede recibir dos avisos. Una misma fecha de caducidad genera un único aviso aunque haya varios paquetes de puntos.
3. Revisa los canales y confirma **Guardar y activar**. Si seleccionas correo, confirma también los costes del proveedor. La primera revisión se realiza en el siguiente ciclo del servidor. Después, Filà revisa cada regla activa aproximadamente cada cinco minutos.
4. Usa **Actualizar** para consultar la última revisión y los totales. En **Comunicados**, filtra por **Recordatorios** o **Para revisar** para consultar el detalle por canal. El contador de avisos generados incluye los retirados después. El estado de una entrega y la lectura del contenido se muestran por separado.
5. Con **Editar o desactivar** puedes cambiar el plazo y los canales o retirar la regla. La desactivación retira los avisos pendientes y los que aún no se han leído. Los ya transferidos al proveedor pueden llegar a destino. Al cambiar de temporada, activa de nuevo las reglas que necesites.

**Ejemplo de cuota**. Para una cuota con plazos de 50 € los días 10 y 20, una domiciliación en trámite de 50 € cubre el primero. Filà calcula el siguiente aviso con la fecha del día 20. Si la domiciliación falla, el día 10 vuelve a ser el primer plazo descubierto. Cada regla recuerda una fecha una sola vez por cuenta, incluso tras una reactivación.

**Preferencias y privacidad**. Cada cuenta puede abrir **Comunicaciones → Preferencias → Silenciar recordatorios** y marcar los tipos que quiere silenciar en esa cábila, para todas las temporadas. Los menores solo reciben recordatorios internos. Los textos automáticos usan el idioma base de la cuenta o de la cábila. Incluyen la fecha y una indicación para consultar Filà. Se omiten el nombre, las cantidades, el IBAN y los códigos de acceso.

**Cambios de última hora**. Antes de pasar un recordatorio al proceso de correo o de Web Push se vuelve a consultar el pago, el saldo o la asignación del turno. Los avisos internos pendientes se actualizan en la revisión periódica. Si se cambia el remitente, vuelve a guardar la regla con el nuevo correo. Un aviso anterior no se reenvía desde otra dirección.

**Campañas existentes**. En **Comunicados → Redactar**, la opción **Automatizar al cumplir la condición** sigue ofreciendo un aviso por cuenta y canal para esa campaña. Revisa las campañas automáticas existentes antes de activar un recordatorio equivalente. Ambas configuraciones funcionan de manera independiente. Los envíos por SMS, WhatsApp y Wallet se gestionan desde **Comunicados**.

### Preparar el servidor de comunicaciones

Configura el dominio HTTPS y crea dos archivos privados propiedad de `root` con modo `0600`. Si ya existen, conserva su contenido y edítalos con `sudoedit`. Usa una variable por línea. Mantén todas las claves fuera del repositorio y de la aplicación web.

| Archivo | Qué contiene |
|---|---|
| `/etc/fila/cola.env` | `FILA_RELAY_KEY` con una clave aleatoria de al menos 32 caracteres compartida por el servidor y el proceso de envíos. Puede incluir la lista de remitentes autorizados. |
| `/etc/fila/canales.env` | Contacto y ruta de las claves de Web Push, credenciales de Resend, Twilio o del relé. Solo las necesita el proceso de envíos. |

Mantén la ruta `/api/relay` restringida a la interfaz local. La plantilla de Nginx la bloquea para los visitantes.

### Avisos Web Push

El canal **Aviso del navegador** permite recibir notificaciones incluso con Filà cerrada. Necesita HTTPS, permiso del navegador y conexión con el servicio de notificaciones del dispositivo. Puedes usar Let’s Encrypt en Nginx. Filà genera sus propias claves VAPID para [Web Push](https://developer.mozilla.org/en-US/docs/Web/API/Push_API). Las credenciales de Apple Wallet y Google Wallet son independientes.

**Preparar el servidor**

1. Sigue [Preparar el servidor de comunicaciones](#preparar-el-servidor-de-comunicaciones). Define `FILA_RELAY_KEY` en `/etc/fila/cola.env`. No necesitas contratar un relé externo para este canal.
2. Genera un único par de claves por instalación. Conserva el archivo en la copia de seguridad privada y reutilízalo al actualizar. El comando requiere un archivo nuevo y muestra solo la clave pública.

```sh
sudo install -d -o fila -g fila -m 0700 /etc/fila/push
sudo -u fila /opt/fila/fila claves-push /etc/fila/push/fila.push.json
```

3. En `/etc/fila/cola.env` añade la línea `FILA_PUSH_PUBLIC` que acaba de mostrar el comando y los identificadores de las cábilas autorizadas. Mantén la clave compartida anterior.

```ini
FILA_PUSH_PUBLIC=<clave-pública-generada>
FILA_PUSH_ORGS=la-estrella,la-torre
```

4. En `/etc/fila/canales.env` añade la ruta absoluta y sustituye la dirección por el correo del responsable técnico. El archivo de claves debe ser legible por el usuario `fila` y tener modo `0600`.

```ini
FILA_PUSH_FILE=/etc/fila/push/fila.push.json
FILA_PUSH_CONTACT=mailto:soporte@ejemplo.es
```

5. Permite HTTPS de salida hacia los proveedores de tus navegadores. Filà admite las rutas de suscripción de `fcm.googleapis.com`, `updates.push.services.mozilla.com`, `web.push.apple.com` y subdominios de `notify.windows.com`. Mantén publicado `/fila-push.js` en la raíz del dominio. Sigue [Activar los envíos](#activar-los-envíos). Al sustituir las claves VAPID, cada navegador deberá volver a vincularse en sus cábilas.

**En el dispositivo personal**

1. Abre Filà en el dominio principal. En [iPhone o iPad a partir de la versión 16.4](https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados/), añade la web a la pantalla de inicio y ábrela desde el icono.
2. En **Comunicaciones → Preferencias → Editar**, marca **Aviso del navegador** y guarda. En **Avisos con Filà cerrada** introduce un nombre que te permita reconocer el dispositivo, pulsa **Activar en este dispositivo** y acepta el permiso. Puedes autorizar hasta diez dispositivos por cábila. Usa un perfil de navegador personal.
3. Por defecto verás un aviso genérico. Si activas la vista previa, se incluirán el título y hasta 180 caracteres del mensaje, visibles según los ajustes del dispositivo. Al pulsar el aviso se abre el buzón de la cábila. Si la sesión ha caducado, inicia sesión para consultarlo.
4. Cerrar sesión mantiene el permiso. **Desvincular** retira el dispositivo de esta cábila incluso desde otro equipo. Desmarcar el canal en **Editar** retira todos los dispositivos vinculados para esa cábila. Para revocar el permiso del dominio completo utiliza los ajustes del navegador.

**Campañas y seguimiento**

En **Comunicaciones → Comunicados → Redactar** elige la audiencia y marca **Aviso del navegador**. La cola se crea para los dispositivos vinculados al distribuir la campaña. Se revisan de nuevo el permiso, la pertenencia a la cábila, la temporada y las restricciones por edad antes del envío. Los mensajes leídos o retirados dejan de enviarse. Una notificación ya entregada al proveedor puede seguir llegando.

La ficha de la campaña muestra el resultado por dispositivo por separado del recuento de lecturas. El envío cifrado usa [web-push](https://github.com/web-push-libs/web-push). Filà admite hasta cinco intentos por dispositivo en 24 horas ante fallos transitorios. Un destino caducado se retira de las cábilas vinculadas a esa suscripción. El comunicado sigue disponible en el buzón. Si falla la autorización, revisa el contacto, el archivo privado y la coincidencia entre las claves antes de renovar dispositivos.

### Correo directo con Resend

1. Utiliza una cuenta de [Resend con dominio verificado](https://resend.com/docs/dashboard/domains/introduction) y una [clave con permiso de envío](https://resend.com/docs/dashboard/api-keys/introduction). Elige un remitente que pertenezca al dominio autorizado. Los mensajes consumen la cuota de esa cuenta.
2. En `/etc/fila/cola.env` incluye el identificador de cada cábila autorizada y su dirección de salida. Sustituye la clave y los datos de ejemplo. Conserva las comillas simples alrededor del objeto JSON para systemd.

```ini
FILA_RELAY_KEY=<clave-aleatoria-compartida>
FILA_RESEND_SENDERS='{"la-estrella":"avisos@estrella.ejemplo.es","la-torre":"junta@torre.ejemplo.es"}'
```

3. En `/etc/fila/canales.env` añade `FILA_RESEND_KEY=<clave-de-envio>`. El proceso usa una cuenta para la instalación. La clave debe permitir enviar desde los dominios asignados. Si cada cábila necesita una cuenta independiente, utiliza un relé con selección de proveedor por entidad o instalaciones separadas.
4. Activa el proceso de envíos siguiendo los pasos de abajo. En **Comunicaciones → Comunicados → Redactar** elige la audiencia y selecciona **Resend** en **Correo electrónico**. La selección inicial es **Sin correo electrónico**. Los demás canales se eligen por separado. Publicar una campaña o activar el temporizador con mensajes en cola puede iniciar envíos reales.

Cada correo va a una única cuenta con el canal autorizado. Filà envía texto sin formato, añade la firma configurada y excluye las fichas de menores del envío externo. Una campaña conserva el remitente elegido. Los correos que estaban en cola para el relé siguen por el relé. Si vas a cambiar el remitente, revisa antes las campañas automáticas y programadas.

### SMS y WhatsApp Business con Twilio

La salida directa por teléfono es opcional. **Cada publicación puede generar cargos** en la cuenta que configure el operador. Los canales se habilitan por separado y las campañas que ya están en la cola conservan el proveedor elegido al publicarse.

1. Prepara la cuenta de [Twilio](https://www.twilio.com/docs/messaging/api/message-resource) y el remitente que corresponda a cada canal. Para SMS utiliza un número de salida habilitado. Para [WhatsApp Business](https://www.twilio.com/docs/whatsapp/api) registra el remitente y consigue la aprobación de una [plantilla de texto con dos variables](https://www.twilio.com/docs/content/send-templates-created-with-the-content-template-builder). Filà envía el título en `{{1}}` y el mensaje en `{{2}}`. El texto fijo debe identificar a la organización y explicar el aviso.
2. En `/etc/fila/cola.env` conserva `FILA_RELAY_KEY` y añade un mapa por identificador de cábila. Sustituye todos los campos entre ángulos. El ejemplo autoriza destinos que comienzan por `+34`. El número de salida debe incluir el prefijo internacional, sin espacios ni la palabra `whatsapp`.

```ini
FILA_TWILIO_ROUTES='{"la-estrella":{"account":"<Account SID AC>","prefixes":["+34"],"sms":"<numero-SMS>","whatsapp":"<numero-WhatsApp>","template":"<Content SID HX>","text":"La Estrella informa. Actividad {{1}}. Detalles del turno {{2}}. Gracias por participar."}}'
```

Copia en `text` el texto exacto de la plantilla aprobada para que la vista previa coincida con el mensaje. Si solo utilizas SMS, omite `whatsapp`, `template` y `text`. Para usar exclusivamente WhatsApp omite `sms`. Utiliza una lista de prefijos ajustada a tus destinatarios.

3. Genera una [clave de API de Twilio](https://www.twilio.com/docs/usage/requests-to-twilio) con permisos para crear y consultar mensajes. Introduce el SID de cuenta como clave del mapa y el SID de clave y su secreto como valores en `/etc/fila/canales.env`. Puedes añadir una entrada por cuenta. El secreto permanece en el proceso de envíos.

```ini
FILA_TWILIO_KEYS='{"<Account SID AC>":{"key":"<API Key SID SK>","secret":"<secreto-de-la-clave>"}}'
```

4. Sigue [Activar los envíos](#activar-los-envíos). Cada destinatario debe activar explícitamente SMS o WhatsApp Business para la cábila y guardar su número en **Comunicaciones → Preferencias**. El teléfono se conserva cifrado. Si cambia, se retiran los mensajes que estaban en cola para el anterior. La ficha de un menor solo admite el buzón interno.
5. En **Comunicaciones → Comunicados → Redactar** elige la audiencia y selecciona Twilio para el canal deseado. Pulsa **Calcular destinatarios** y revisa el alcance, la programación y la autorización de coste antes de publicar. El SMS incluye título y contenido, con un máximo conjunto de 1600 caracteres. Los mensajes largos pueden dividirse en segmentos facturables. WhatsApp usa una sola línea en cada variable y admite hasta 1024 caracteres con el texto de la plantilla.

**Seguimiento de SMS y WhatsApp** muestra el último estado comunicado por el proveedor. Un mensaje aceptado puede seguir en cola y un mensaje enviado al operador puede carecer de confirmación de entrega. Filà consulta cada referencia hasta diez veces durante las primeras 24 horas. La lectura depende de los ajustes del destinatario en WhatsApp. Consulta la [lista de estados de Twilio](https://www.twilio.com/docs/messaging/api/message-resource#message-status-values) para interpretar los acuses.

Si se interrumpe una petición de envío, busca el mensaje en la consola del proveedor antes de volver a publicarlo. Filà deja las respuestas ambiguas para revisión manual. **Cerrar incidencia** registra la resolución y conserva el historial sin reenviar. Revisa los avisos programados antes de cambiar de cuenta, remitente, plantilla o prefijos. Un cambio en esos datos detiene los envíos afectados para revisión.

### Actualizaciones de Apple Wallet

La instalación Linux permite actualizar el saldo y el estado de los carnets personales de socios adultos. El pase puede recibir además el último comunicado de la cábila si el titular lo autoriza. Los pases estáticos siguen disponibles. En un pase guardado antes de activar el servicio, vuelve a descargar el carnet desde Filà con la opción de actualizaciones.

#### Servidor y certificado

1. Activa el dominio HTTPS de Filà. Puedes usar [Let’s Encrypt](https://letsencrypt.org/es/) para Nginx. Sigue [Configurar emisores](#configurar-emisores) y [Preparar el servidor de comunicaciones](#preparar-el-servidor-de-comunicaciones). Para [actualizar los pases](https://developer.apple.com/documentation/walletpasses/adding-a-web-service-to-update-passes) se reutilizan el **Pass Type ID** y la misma clave privada que firman el pase.
2. En `/etc/fila/cola.env` conserva `FILA_RELAY_KEY`. Mueve a este archivo las variables `FILA_APPLE_CERT`, `FILA_APPLE_KEY`, `FILA_APPLE_WWDR`, `FILA_APPLE_TYPE`, `FILA_APPLE_TEAM` y, si corresponde, `FILA_APPLE_PASSWORD`. El firmante y el proceso de envíos necesitan la misma identidad. Usa archivos PEM regulares con rutas absolutas y permisos restringidos. Añade los identificadores de las cábilas autorizadas, separados por comas.

```ini
FILA_APPLE_UPDATE_ORGS=cabila-uno,cabila-dos
```

3. Activa el envío directo a Apple en `/etc/fila/canales.env`.

```ini
FILA_APPLE_APNS=1
```

4. Mantén `FILA_PUBLIC_ORIGIN` en `/etc/fila/fila.env`. Usa la plantilla de Nginx de esta versión. Publica `/apple-wallet/v1/` hacia la web en `127.0.0.1:3275` con GET, POST y DELETE y conserva la cabecera `Authorization`. Evita registrar las URL, las cabeceras y los cuerpos de estas peticiones. Bloquea el acceso público a `/api/apple-wallet` y `/api/relay`. El lanzador genera una clave interna nueva en cada arranque.
5. Permite conexiones HTTP/2 salientes por TLS a `api.push.apple.com` en el puerto 443. Sigue [Activar los envíos](#activar-los-envíos). Al renovar la identidad de Apple, conserva el tipo de pase y actualiza los archivos para ambos procesos. Mantén accesible el dominio original de los pases emitidos.

#### Uso del carnet

- El titular abre su carnet, elige **Guardar con actualizaciones** y lo añade a Apple Wallet. Debe mantener activadas las actualizaciones automáticas en Wallet. Para un pase solo con QR elige **Apple Wallet · Solo carnet**. Evita guardar dos copias distintas.
- Filà muestra el saldo según las reglas de la cuota, la familia y los puntos vigentes. La actualización puede tardar varios minutos. La autorización del cobro depende del saldo y los permisos vigentes en Filà.
- En **Comunicaciones → Preferencias → Editar**, el socio puede autorizar los avisos del pase una vez que el dispositivo se haya registrado. Al borrar el pase del último dispositivo y recibir la baja, Filà retira ese permiso. La aplicación admite hasta diez dispositivos por pase.
- En **Comunicaciones → Comunicados → Redactar** elige **Actualizar el aviso de Apple Wallet**. Limita el texto a cambios relacionados con el carnet. Evita publicidad y datos privados. El contenido puede verse en todos los dispositivos que guardan ese pase. El aviso nuevo sustituye al anterior. Se puede combinar con Google Wallet y el buzón. Si utilizas un relé para los pases, elige únicamente el relé.
- Si se cancela el aviso o se retira el permiso, se elimina del pase en la próxima actualización. Si el socio pierde el teléfono, bloquea el carnet y regenera el QR. El pase antiguo queda sin acceso al QR nuevo. Al cambiar de temporada o regenerar el QR, guarda el nuevo carnet y vuelve a autorizar los avisos.
- Filà envía a APNs un aviso vacío. Wallet recupera el pase firmado por HTTPS. **Disponibles para descargar** cuenta los avisos publicados para los socios. El panel de dispositivos muestra el último cambio de cada registro, incluidos los cambios de saldo. Una aceptación de Apple no acredita descarga ni lectura. El teléfono decide cómo mostrar los avisos según sus ajustes.
- Los [errores de APNs](https://developer.apple.com/documentation/usernotifications/handling-notification-responses-from-apns) por token inválido retiran el registro afectado. Los fallos temporales admiten hasta cinco intentos con espera. Si aparece **Para revisar**, comprueba el identificador de pase, la clave, la vigencia del certificado y la conexión. Un cambio posterior del carnet genera una nueva actualización.

### Saldo actualizado en Google Wallet

Cada socio adulto con cuenta propia puede guardar un nuevo carnet personal con saldo. Los carnets estáticos emitidos con anterioridad conservan el QR y quedan fuera de esta sincronización. El saldo se publica en un objeto independiente, asociado al titular, la cábila, la temporada y el QR original.

#### Activar la sincronización

1. Configura [el emisor de Google Wallet](#configurar-emisores) y [el servidor de comunicaciones](#preparar-el-servidor-de-comunicaciones). Habilita Google Wallet API y prepara una clase genérica aprobada. Para carnets personales recomendamos configurar [el uso de la clase](https://developers.google.com/wallet/reference/rest/v1/genericclass) con `multipleDevicesAndHoldersAllowedStatus=ONE_USER_ALL_DEVICES`. Así [solo la primera cuenta que guarda el pase](https://developers.google.com/wallet/reference/rest/v1/MultipleDevicesAndHoldersAllowedStatus) puede utilizarlo en sus dispositivos.
2. En `/etc/fila/fila.env` conserva `FILA_PUBLIC_ORIGIN` y `FILA_GOOGLE_KEY_FILE`. La cuenta de servicio del firmante necesita poder [crear](https://developers.google.com/wallet/reference/rest/v1/genericobject/insert), consultar y [actualizar objetos](https://developers.google.com/wallet/reference/rest/v1/genericobject/patch) de ese emisor.
3. En `/etc/fila/cola.env` conserva `FILA_RELAY_KEY` y añade los siguientes datos. Si ya hay un emisor y una clase para los avisos, utiliza los mismos. El permiso para gestionar el saldo es independiente de `FILA_GOOGLE_NOTIFY_ORGS`.

```ini
FILA_GOOGLE_ISSUER=<número-del-emisor>
FILA_GOOGLE_CLASS=<sufijo-de-la-clase>
FILA_GOOGLE_UPDATE_ORGS=la-estrella,la-torre
```

4. El proceso de envíos necesita permisos de lectura y actualización sobre los mismos objetos. En `/etc/fila/canales.env` indica el JSON privado de su cuenta de servicio. Puede ser la misma cuenta que la de avisos si dispone de ambos permisos. Usa una ruta absoluta, un archivo regular y acceso restringido al servicio.

```ini
FILA_GOOGLE_NOTIFY_KEY_FILE=/etc/fila/wallet/mensajes.json
```

5. Permite HTTPS saliente a `oauth2.googleapis.com` y `walletobjects.googleapis.com`. Sigue [Activar los envíos](#activar-los-envíos). Para retirar una cábila, quita su identificador de `FILA_GOOGLE_UPDATE_ORGS` y reinicia Filà. Si era la última, deja temporalmente `FILA_GOOGLE_UPDATE_ORGS=-`. Mantén el emisor, la clase, las claves y el temporizador hasta que Google haya procesado las bajas. Cambiar la clase antes de terminar impide actualizar los objetos anteriores.

#### Uso y baja

- Abre tu carnet y elige **Google Wallet · Guardar con actualizaciones**. El servidor envía a Google el QR, tu nombre, número de socio, cábila, temporada y saldo. El enlace firmado hace referencia al [objeto creado en Google](https://developers.google.com/wallet/generic/overview/how-classes-objects-work). Guárdalo con tu propia cuenta y evita compartir el enlace. Si prefieres un pase sin saldo, elige **Google Wallet · Solo carnet**.
- Filà vuelve a calcular los puntos siguiendo las reglas de la cuota, la familia y la caducidad. Cuando cambian los datos, el servicio actualiza el pase. Puede tardar varios minutos. La autorización del canje siempre se decide en Filà.
- En **Comunicaciones → Preferencias** verás la última actualización aceptada por Google. Para autorizar [comunicados](#mensajes-directos-en-google-wallet), pulsa **Editar** y elige el pase de destino. Al sustituir el pase, vuelve a autorizarlo. Cambiar de destino deja los avisos ya enviados en el pase anterior.
- Pulsa **Desactivar pase con saldo** para retirar el QR y el saldo de ese pase. Hazlo también si cancelaste el guardado en Google o borraste el pase del móvil. La baja no afecta al carnet web ni a tus puntos. Ante una pérdida, bloquea el carnet y regenera el QR de inmediato.
- Filà solicita la [inactivación](https://developers.google.com/wallet/reference/rest/v1/State) cuando detecta un bloqueo, un cambio de QR o temporada, una baja o la retirada del permiso de la cábila. Para volver a guardar el saldo después de la baja, solicita un pase nuevo.
- En **Comunicaciones → Comunicados**, la administración ve los totales y las incidencias. Si falla la conexión, el servicio vuelve a consultar el objeto antes de repetir una actualización. Tras solucionar un problema de permisos o configuración, pulsa **Reintentar actualizaciones**. Los mensajes ya enviados se conservan. Si el pase nunca se creó, el titular tendrá que volver a pulsar **Guardar con actualizaciones**.

### Mensajes directos en Google Wallet

La opción publica el comunicado en el pase genérico de cada socio que autorice el envío. Google puede mostrar una notificación en el móvil si el usuario la ha habilitado. **Todas las personas que hayan guardado el mismo pase pueden leer sus mensajes.** Utiliza solo contenido relacionado con el carnet y evita saldos, datos personales o información confidencial.

**Configuración del servidor**

1. Configura [la emisión de pases](#carnets-en-apple-wallet-y-google-wallet), habilita la API de Google Wallet y autoriza una [cuenta de servicio](https://developers.google.com/wallet/generic/getting-started/auth/rest) para el emisor. El proceso de envíos necesita acceso de lectura al pase y permiso para [añadir mensajes](https://developers.google.com/wallet/reference/rest/v1/genericobject/addmessage). Utiliza el alcance `https://www.googleapis.com/auth/wallet_object.issuer`.
2. Sigue [Preparar el servidor de comunicaciones](#preparar-el-servidor-de-comunicaciones). Conserva `FILA_RELAY_KEY`. Coloca `FILA_GOOGLE_ISSUER` y `FILA_GOOGLE_CLASS` en `/etc/fila/cola.env` para que los lean ambos servicios. Si ya están en `fila.env`, mueve esas dos variables y conserva allí `FILA_GOOGLE_KEY_FILE`. Autoriza expresamente las cábilas que usarán el envío directo.

```ini
FILA_GOOGLE_ISSUER=<número-del-emisor>
FILA_GOOGLE_CLASS=<sufijo-de-la-clase>
FILA_GOOGLE_NOTIFY_ORGS=la-estrella,la-torre
```

3. En `/etc/fila/canales.env` añade la ruta absoluta de la credencial de envío. Puede ser una cuenta de servicio independiente con permisos en el mismo emisor. Conserva el JSON fuera del programa, como archivo regular de usuario `fila` y modo `0600`. El proceso de envíos necesita poder leerlo.

```ini
FILA_GOOGLE_NOTIFY_KEY_FILE=/etc/fila/wallet/mensajes.json
```

4. Permite HTTPS de salida a `oauth2.googleapis.com` y `walletobjects.googleapis.com` y sigue [Activar los envíos](#activar-los-envíos). El proceso de envío solicita un [token de acceso de corta duración](https://developers.google.com/identity/protocols/oauth2/service-account). Las claves de Google Wallet y las del acceso con Google se configuran por separado.

**Uso en la cábila**

- El socio adulto guarda el pase y abre **Comunicaciones → Preferencias → Editar**. Marca **Autorizo mensajes en mi pase de Google Wallet**, elige el pase de destino si tienes uno con saldo y guarda. La autorización se vincula al carnet y a la clase del emisor. Si cambia el QR del carnet o la clase, guarda el nuevo pase y vuelve a autorizarlo. El permiso del antiguo relé no activa el envío directo.
- En **Comunicaciones → Comunicados → Redactar** elige la audiencia, escribe el texto y selecciona **Publicar en Google Wallet y solicitar notificación**. Puedes combinarlo con el buzón interno. Elige un único canal para el pase, directo o por relé.
- Filà comprueba la autorización y el estado del carnet. Después consulta en Google si el pase sigue activo, tiene usuarios y coincide con el identificador, la clase y el QR previstos. Solo se añade un mensaje al objeto individual. El administrador puede consultar el resultado en **Seguimiento de Google Wallet**.
- Google admite [hasta tres notificaciones por pase en 24 horas](https://developers.google.com/wallet/generic/use-cases/trigger-push-notifications) y [diez mensajes en cada objeto](https://developers.google.com/wallet/reference/rest/v1/genericobject). Filà cuenta sus propios envíos y reservas. Otros sistemas pueden haber consumido parte de ese límite. Si el historial está completo, revísalo con el emisor. Filà conserva los mensajes existentes.
- Si la respuesta de publicación se pierde, comprueba la referencia `fila_…` en el pase y registra la resolución en **Cerrar incidencia**. Filà evita repetir automáticamente esa publicación. Los fallos temporales anteriores a la publicación y las respuestas de límite de solicitudes admiten hasta cuatro intentos en 24 horas. Retirar el canal o cancelar la campaña detiene los trabajos en cola. Los mensajes ya añadidos permanecen en el pase.

### Relé HTTPS del operador

En `/etc/fila/canales.env` añade `FILA_RELAY_URL` con la URL HTTPS del relé y `FILA_RELAY_TOKEN` con su token privado. Omite las dos variables si solo usas los proveedores directos.

El relé recibe POST JSON con `id`, `org`, `channel`, `to`, `title` y `body`. Admite los canales `email`, `sms`, `whatsapp` y `wallet`. En Wallet el destino es `cabila:numeroSocio`. El relé debe resolver el pase correspondiente. Autentica la cabecera `Authorization: Bearer` y evita reenvíos con `Idempotency-Key`. Responde con 2xx tras aceptar el mensaje de forma duradera.

### Activar los envíos

Instala el servicio y activa el temporizador **cuando estés listo para enviar los mensajes pendientes**.

```sh
sudo install -m 0644 /opt/fila/fila-canales.service /opt/fila/fila-canales.timer /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl restart fila
sudo systemctl enable --now fila-canales.timer
```

El proceso atiende hasta 100 trabajos por ejecución, alternando envíos y consultas de estado. El temporizador programa otra ejecución un minuto después de terminar. Para detener los envíos usa `sudo systemctl stop fila-canales.timer fila-canales.service`. Para retirarlo de forma persistente, deshabilita también el temporizador.

### Revisar incidencias

En **Comunicaciones → Comunicados** los totales incluyen todos los destinatarios. **Seguimiento del correo** detalla hasta 150 registros de la temporada, dando prioridad a las incidencias. La aceptación de Resend incluye la referencia de la petición. Para saber si llegó al buzón, consulta el estado de ese correo en el proveedor.

- Un fallo de conexión o de servicio permite reintentos. Filà espera al menos cinco minutos y pausa el canal ante límites de la cuenta. Cada mensaje admite hasta 12 intentos dentro de 23 horas. Se utiliza la misma [clave de idempotencia de Resend](https://resend.com/docs/dashboard/emails/idempotency-keys) en todos ellos.
- Una dirección no admitida, un cambio en el contenido durante un reintento o una respuesta ambigua pueden exigir revisión manual. Revisa primero la referencia en el proveedor. En Filà pulsa **Cerrar incidencia** y escribe una justificación sin datos sensibles. El cierre deja constancia de la revisión y conserva el registro sin reenviar el mensaje.
- Cuando se retira una campaña se cancelan los envíos que siguen en cola. Los mensajes en curso o aceptados pueden llegar al destinatario.

Consulta la documentación del proveedor sobre [envío individual](https://resend.com/docs/api-reference/emails/send-email), [límites](https://resend.com/docs/api-reference/rate-limit) y [errores](https://resend.com/docs/api-reference/errors).

## Estado de servicios y soporte

### Consultar una cábila

En **Equipo y roles → Estado de servicios**, la administración puede consultar la temporada activa sin solicitar soporte. Cada consulta queda registrada. El resumen muestra el proveedor y los permisos de cobro guardados en Filà. El comercio necesita además una configuración vigente en el servidor y las reglas de venta de cada ubicación.

Marca **Solo con actividad** para ocultar los apartados sin pendientes ni incidencias. Abre una fila para ver la recomendación. **Servicios por revisar** cuenta apartados afectados. Una misma operación puede estar relacionada con varias colas. Pulsa **Actualizar** para volver a consultar el servidor.

| Apartado | Qué revisar |
|---|---|
| TPV de cuotas | Órdenes abiertas y cargos que requieren revisión en **Cobros y banco**. |
| Recargas por TPV | Recargas abiertas. Las que han superado 24 horas en espera o están en revisión se señalan aparte. |
| Pedidos por TPV | Pedidos abiertos, vencidos todavía sin cerrar o en revisión. En **Caja y tickets** recupera el pago antes de repetir un cobro. |
| Carpetas Norma 43 | Primera comprobación pendiente, fallos de lectura o cinco minutos sin lectura de una carpeta habilitada. |
| Extractos bancarios | Ficheros con incidencias registradas en las últimas 24 horas. Pueden seguir en el recuento después de atenderlos. |
| Impresoras y visores | Trabajos de las últimas 24 horas. Se indica si fallaron, superaron tres minutos sin recogida o llevan un minuto sin confirmación tras la recogida. Revisa el papel antes de reimprimir. |
| Canjes sin conexión | Reservas abiertas y conflictos pendientes de resolución en **Terminales y red**. Hasta que vuelve la conexión, las ventas guardadas únicamente en el terminal quedan fuera del recuento. |
| Envíos de campañas | Entregas en cola, en envío o en revisión de las campañas vigentes en **Comunicaciones**. |
| Avisos web | Avisos pendientes o fuera de plazo, y avisos fallidos o caducados registrados en las últimas 24 horas. |
| Apple Wallet | Actualizaciones pendientes o en revisión por registro de dispositivo. |
| Google Wallet | Actualizaciones pendientes o en revisión por pase. |
| Sesiones sin actualizar | Sesiones activas que confirmaron una versión anterior. Al recargar la temporada se actualiza esa confirmación. |

Una cola vacía puede corresponder a un servicio desactivado. Los recuentos se calculan con datos locales. Consultarlos no inicia cobros, envíos ni impresiones.

### Compartir el diagnóstico

1. Desde **Plataforma → Soporte**, el equipo central elige una cábila delegada e indica el motivo de la solicitud. Evita poner datos personales, claves o referencias bancarias en el motivo.
2. La administración local dispone de 24 horas para decidir en **Equipo y roles**. La autorización básica permite consultar las fechas y métodos de cobro y los totales de cuentas, invitaciones pendientes y productos agotados.
3. Para incluir el resumen anterior, marca **Compartir también el estado de servicios durante 30 minutos** antes de autorizar. La casilla empieza desmarcada. Se comparten el proveedor, los permisos de cobro y los recuentos, sin importes, fichas, claves, mensajes, referencias de pedidos ni direcciones de dispositivos.
4. El equipo central abre **Diagnóstico**. Cada consulta y actualización queda registrada. La ventana se cierra al ocultar la pestaña o vencer el permiso. Para impedir nuevas consultas, usa **Retirar acceso** en la cábila o **Cerrar solicitud** en la plataforma. Una nueva solicitud requiere otra aprobación.

### Supervisar el servidor

En **Plataforma → Estado del sistema → Tareas del servidor**, consulta la última ejecución correcta, el número de ciclos, los errores y los fallos consecutivos desde el arranque. Usa **Actualizar panel** para recuperar el estado actual. Si un ciclo falla, revisa el registro local de `fila.service`. Los contadores se reinician al arrancar de nuevo la API.

| Tarea | Frecuencia habitual | Se avisa tras este tiempo sin actividad |
|---|---|---|
| Programación de avisos | 30 segundos | 90 segundos |
| Cobros y reservas | 1 minuto | 2 minutos |
| Recepción de Norma 43 | 1 minuto con `FILA_N43_DIR` activo | 2 minutos |
| Plazos de conservación | 1 hora | 65 minutos |
| Servicio de comunicaciones | El temporizador espera un minuto tras terminar cada ejecución | 5 minutos |

El servicio de comunicaciones cuenta las consultas autenticadas a la cola cuando el servidor tiene configurada `FILA_RELAY_KEY`. Un ciclo correcto indica que la API atendió la consulta, incluso si estaba vacía. Para conocer el estado de cada entrega, consulta **Comunicaciones** en la cábila. Si faltan consultas, revisa `fila-canales.timer`, `fila-canales.service` y su configuración. La pantalla depende de que la API responda. Ante una caída completa, consulta la [operación diaria del servidor](linux.md#operación-diaria).

## Canjes sin conexión

Si el servidor local de la cábila sigue accesible, continúa en la barra habitual. Si también se pierde la red local, usa **Terminales y red**. Abre esa pantalla mientras tengas conexión. Puedes dejarla abierta o preparar una carta que se pueda volver a abrir durante un corte. El primer acceso, la preparación de la carta, la confirmación de canjes y los pagos por TPV necesitan conexión.

### Antes de abrir la barra

1. En **Terminal aislado** selecciona el evento y la barra. Administración elige la política en **Configurar**. La política general se aplica a los eventos sin configuración propia.
2. Deja **Bloqueado** si la cábila exige confirmar el saldo en el momento. Con **Reserva exclusiva**, lee el carnet conectado y pulsa **Reservar antes de desconectar**. El saldo queda apartado para una sola venta del mismo operador, dispositivo, evento y barra. La reserva sin usar se puede liberar en **Reservas**.
3. Usa **Riesgo limitado** solo si la cábila acepta posibles diferencias de saldo o existencias. El máximo se aplica a los puntos del operador en ese evento durante 24 horas. Dos equipos desconectados pueden afrontar la misma compra sin conocer el gasto del otro.
4. Utiliza un perfil de navegador protegido y sin navegación privada. En **Pendientes** puedes activar la sincronización al abrir el panel o recuperar la conexión. Esta preferencia es local y se configura por operador, cábila y temporada. Viene desactivada.

### Reabrir la barra durante un corte

Prepara el equipo con antelación si puede cerrarse la pestaña, reiniciarse la tableta o suspenderse el navegador.

1. Con la cuenta que atenderá la barra, abre **Terminales y red → Terminal aislado** desde el dominio HTTPS de Filà. Selecciona la barra y el evento. Si usas **Reserva exclusiva**, crea antes las reservas en este mismo navegador.
2. En **Reapertura sin red**, pulsa **Preparar la barra para poder reabrirla durante un corte**. Introduce dos veces una frase exclusiva de 12 a 128 caracteres y pulsa **Preparar carta**. Guarda la frase fuera del terminal. No se envía al servidor y no se puede recuperar desde Filà.
3. Cuando veas **Carta preparada**, abre **Abrir barra sin red** y guarda esa dirección en favoritos. Por ejemplo, `https://fila.ejemplo.es/sin-red/barra`. Usa siempre el mismo navegador y perfil. La página principal y el icono habitual de la aplicación requieren conexión.
4. Si necesitas volver a abrir la barra, entra desde ese favorito e introduce la clave local. Añade productos y lee el QR con la cámara o un lector de teclado. Cada venta se añade a la misma cola de **Pendientes**.
5. Pulsa **Bloquear** si te ausentas. La pantalla se bloquea al ocultarla y tras cinco minutos de inactividad. Al terminar el corte, pulsa **Volver a Filà con conexión** desde la carta desbloqueada. Sigue con la misma cuenta y comprueba la cábila y la temporada antes de sincronizar.

La copia corresponde a un único operador, dispositivo, evento y barra. Caduca como máximo a las cuatro horas, antes si finaliza el evento, la temporada o el turno que habilita al camarero. El terminal muestra la hora límite. Usa la fecha y la hora automáticas del dispositivo. Si se ha cambiado la política, hay reservas nuevas o el personal cambia, retira la carta anterior y prepárala de nuevo con conexión.

**Retirar carta** conserva las ventas en cola. El cierre de sesión, el cambio de cuenta, las modificaciones de reservas desde este navegador y la confirmación de canjes también retiran la carta. Si olvidas la frase, puedes retirar la copia y volver a prepararla con conexión.

La reapertura requiere un navegador con almacenamiento local, Service Workers, Cache Storage, Web Locks y Web Crypto. Evita la navegación privada y los equipos donde se limpian automáticamente los datos de sitios. Protege el perfil de usuario del dispositivo. La carta está cifrada. La cola de ventas se guarda por separado con los artículos, la hora, los puntos y una huella de cobro que debe tratarse como confidencial. El servidor desconoce los cambios mientras el equipo está aislado. Una revocación en otro dispositivo se aplica al conciliar.

### Mientras dure el corte

Comprueba la identidad del socio y lee su QR. Solo se admite el carnet fijo de un adulto habilitado sin PIN y artículos sin alcohol. Filà compara la huella con la última lista de carnets admitidos y resta del stock visible las unidades del mismo artículo pendientes en esta barra. Los cambios de saldo, permisos, ingredientes y existencias en otras barras se comprueban al sincronizar.

Pulsa **Guardar para sincronizar** una vez por venta. El canje queda pendiente en el navegador hasta recibir su resultado. Evita borrar los datos del sitio, reinstalar el navegador o cambiar de dispositivo. Si cierras la página, usa el favorito de la barra preparada. Sin una carta vigente tendrás que recuperar la conexión y volver con la misma cuenta, navegador, cábila y temporada.

### Al volver la conexión

En **Pendientes**, pulsa **Sincronizar todo** para enviar lotes de hasta 25 ventas o **Sincronizar** junto a una referencia. Con el envío automático activado, mantén el panel abierto y visible. Las incidencias pendientes que muestra el panel requieren reintento manual.

| Resultado | Qué hacer |
|---|---|
| Confirmado | Conserva el número de ticket. En una venta con reserva, el sobrante vuelve al saldo. |
| Ticket recuperado | La venta ya estaba registrada. Usa el ticket original aunque se haya perdido la respuesta anterior. |
| Requiere revisión | Consulta **Incidencias**. Revisa el turno, el evento, la tarifa, el saldo y el stock. Una vez corregida la causa, reintenta desde el mismo terminal. |
| Sin confirmar | Comprueba la referencia y el estado de la temporada. Conserva el registro local y consulta a administración antes de repetir la venta. |
| Cerrado sin venta | Administración ha cerrado la incidencia con un motivo. La sincronización retira el registro local sin generar un ticket. |

Si el envío se interrumpe, vuelve a pulsar **Sincronizar todo**. Evita volver a crear una venta con otra referencia. La cábila puede cerrar una incidencia en **Incidencias → Cerrar sin venta**. Escribe el motivo sin incluir datos personales y, si procede, libera la reserva vinculada. El cierre conserva el historial sin consumir puntos ni existencias.

Sincroniza cada equipo antes de terminar el turno o cerrar la temporada. El servidor impide el cierre con incidencias pendientes o reservas abiertas. Solo conoce las ventas que llegaron a enviarse.

## Lectores, tickets y justificantes

### Impresión directa con el agente local

Cada barra puede enviar tickets, comandas y totales a equipos conectados por USB o red local. Una caja puede imprimir también el QR de un monedero o de una entrada en una salida reservada para documentos privados. El agente Rust se conecta por HTTPS a Filà desde el equipo que tiene acceso a la impresora. Puede estar en otra red que el servidor. La dirección del periférico se configura en ese equipo. El servidor no necesita abrir conexiones hacia la barra.

**Preparar el servidor y vincular cada salida**

1. Mantén activo `FILA_PUBLIC_ORIGIN` con el dominio definitivo. En `/etc/fila/fila.env` añade `FILA_EQUIPOS=1` y reinicia el servicio. El proxy debe pasar `POST /api/device` a `127.0.0.1:4275`, conservar la cabecera `Authorization` y excluir cuerpos y credenciales de los registros.
2. Como administrador de la cábila, entra en **Terminales y red → Equipos → Añadir equipo**. Escribe un nombre reconocible, selecciona la barra, la función y el ancho. Cada credencial corresponde a una salida de una sola temporada. Puedes tener hasta 32 activas por cábila.
3. Deja desmarcado el envío automático si prefieres elegir cada trabajo. Cuando se activa, cada nueva venta confirmada en esa barra genera una salida por cada destino compatible. Una venta guardada sin conexión llega al equipo al confirmarse la sincronización. No repitas una impresión que ya hayas hecho por otro medio.
4. Pulsa **Crear credencial** y **Descargar credencial** antes de cambiar de pestaña. Es un archivo privado. Pásalo por un canal de confianza al equipo de la barra. Una vez instalado, retira todas las copias temporales. Si se pierde o queda expuesto, pulsa **Desvincular** y crea otra credencial.

| Uso | Contenido que recibe | Envío automático |
|---|---|---|
| Ticket de venta | Número, mesa, artículos, importes por línea, total y pie de la cábila | Opcional |
| Comanda por zona | Productos asignados a esa zona, alérgenos, mesa, notas del pedido y de cocina | Opcional, al crear o corregir una comanda de la zona |
| Visor | Dos líneas de hasta 20 caracteres. Un cobro mixto muestra puntos y euros por separado | Opcional |
| QR privado de invitado o entrada | El QR de consumo o acceso. El monedero añade el enlace privado de saldo cuando cabe en 180 caracteres | Siempre manual |

Usa una impresora térmica de 58 u 80 mm compatible con ESC/POS. Para imprimir QR necesita las [funciones nativas de código QR](https://download4.epson.biz/sec_pubs/pos/reference_en/escpos/gs_lparen_lk.html). La salida de texto simplifica caracteres a ASCII. El visor debe aceptar texto con salto de línea. El envío de red hacia la impresora usa TCP directo. Reserva una red privada de confianza y evita exponer el puerto de impresión a Internet. El cajón conserva la autorización local separada. El agente no ordena pagos ni opera un datáfono.

**Preparar un terminal Linux x86-64**

El terminal necesita certificados raíz actualizados, acceso HTTPS al dominio de Filà y acceso a la salida física. Solo necesita el binario `bin/fila-device` y, si usas systemd, la plantilla `fila-equipo@.service` del mismo instalador. Puedes extraer el paquete en una carpeta nueva con `--destino` sin arrancar el servidor en el terminal. En el siguiente ejemplo, ajusta `programa` a la carpeta extraída. Ejecuta los pasos de creación de cuenta una sola vez.

```sh
programa=/opt/fila-0.15.45
sudo groupadd --system fila-equipo
sudo useradd --system --gid fila-equipo --no-create-home --shell /usr/sbin/nologin fila-equipo
sudo install -d -o root -g fila-equipo -m 0750 /etc/fila-equipos
sudo install -o root -g root -m 0755 "$programa/bin/fila-device" /usr/local/bin/fila-device
sudo install -o root -g root -m 0644 "$programa/fila-equipo@.service" /etc/systemd/system/
sudo systemctl daemon-reload
```

En cada terminal asigna un nombre corto a cada instancia, por ejemplo `barra1`. Sustituye `credencial.json` por la descarga de ese equipo y la dirección del ejemplo por la IP y el puerto reales. Para USB sustituye el valor completo por `/dev/usb/lp0` o el dispositivo de caracteres correspondiente. Concede escritura al usuario del agente únicamente en el periférico autorizado.

```sh
sudo install -o fila-equipo -g fila-equipo -m 0600 credencial.json /etc/fila-equipos/barra1.json
sudo install -o root -g root -m 0600 /dev/null /etc/fila-equipos/barra1.env
printf '%s\n' 'FILA_DEVICE_OUTPUT=tcp:192.168.1.40:9100' | sudo tee /etc/fila-equipos/barra1.env >/dev/null
sudo systemctl enable --now fila-equipo@barra1.service
```

La [plantilla de systemd](https://www.freedesktop.org/software/systemd/man/latest/systemd.unit.html) utiliza el nombre de la instancia para localizar ambos archivos. Ejecuta una sola instancia por credencial. Si varias salidas comparten conexión física, utiliza un gestor de impresión que serialice los trabajos o dedica una impresora a cada salida. Evita mezclar los trabajos de cocina con documentos privados.

Para supervisores distintos de systemd, utiliza el siguiente comando bajo la cuenta dedicada, con permiso de lectura exclusivo sobre la credencial.

```sh
FILA_DEVICE_OUTPUT=tcp:192.168.1.40:9100 /usr/local/bin/fila-device --cola /etc/fila-equipos/barra1.json --send
```

**Operación y recuperación**

- En **Terminales y red → Equipos**, pulsa **Actualizar** para ver el último contacto y los trabajos recientes. **En línea** indica que el agente se ha comunicado en los últimos 45 segundos. El estado del papel y de la conexión entre el terminal y el periférico se comprueba en el propio equipo.
- Abre un ticket en **Caja y tickets**, una comanda en **Cocina** o el QR en **Invitados y entradas**. Pulsa **Enviar a equipo**, revisa el destino y confirma. Para un monedero o una entrada necesitas permiso de caja y debes recoger el papel personalmente.
- **En cola** permite cancelar el trabajo pendiente. Si pasan tres minutos sin recogerlo caduca. Al recoger una comanda se utiliza la nota vigente. Las [correcciones posteriores](#copias-corregidas-en-cocina) generan una sustitución en las impresoras automáticas de la zona. Un pedido anulado, una comanda entregada, un monedero bloqueado o una entrada revocada dejan de estar disponibles para su recogida.
- **En el agente** indica que Filà ha reservado el trabajo para una única entrega. **Enviado al dispositivo** significa que el agente terminó la escritura de los datos. **Error de escritura** y **Sin confirmación** requieren revisar la salida, incluso si se interrumpió la conexión. La segunda etiqueta aparece tras un minuto sin respuesta. Antes de solicitar otra copia, comprueba el papel. Evita volver a cobrar la venta.
- Para incidencias consulta `sudo journalctl -u fila-equipo@barra1.service -n 40 --no-pager`. Si has corregido la salida o has instalado una credencial nueva, usa `sudo systemctl restart fila-equipo@barra1.service`. Al retirar un equipo, detén su instancia con `sudo systemctl disable --now fila-equipo@barra1.service` y desvincúlalo en la web. Un trabajo ya recogido puede terminar.
- Las colas pertenecen a la temporada activa. Al cambiar de temporada, vuelve a vincular cada salida. Las credenciales y los archivos `.env` del terminal se gestionan por separado del respaldo del servidor. Después de recuperar una copia, mantén los agentes detenidos hasta revisar credenciales y trabajos anteriores. Los registros de la cola se retiran en la purga periódica pasados siete días.

### Exportación manual y lectores

En la pantalla del monedero de invitado, el cajero o administrador puede seleccionar el ancho y pulsar **Imprimir** o **Exportar ESC/POS**. El archivo `monedero.json` contiene el código privado de consumo. En un dominio HTTPS, el agente incluye también el QR de consulta si el enlace cabe en 180 caracteres. Elige una impresora con soporte nativo de QR. Custodia el archivo y retíralo después de utilizarlo.

Los lectores que emulan teclado escriben en el campo QR. Para impresión ESC/POS exporta el JSON de **Terminales** en 58 u 80 mm y usa el agente en un equipo autorizado con acceso a la impresora. Por ejemplo, para enviar un trabajo a una impresora de red privada sustituye la IP y el puerto.

```sh
FILA_DEVICE_OUTPUT=tcp:192.168.1.40:9100 /opt/fila/fila dispositivo --send < ticket.json
```

También se admite un dispositivo de caracteres como `/dev/usb/lp0` con permisos de escritura. El cajón requiere autorización explícita mediante `--allow-drawer`. Usa los permisos mínimos necesarios. Para leer justificantes, consulta la [configuración del lector de documentos](#lectura-local-de-facturas-y-albaranes).
