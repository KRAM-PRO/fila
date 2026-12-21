# Guía local de Filà

**Solo para datos ficticios.** El servidor comprueba la cuenta, la cábila y los permisos en cada operación. La aplicación escucha en la dirección local de este equipo. El simulador local funciona sin conectarse a un banco. En la demo puedes configurar el TPV de pruebas para cuotas. Solo se abre la pasarela externa al pulsar su botón.

## Despliegue en Linux x86-64

La [guía de producción de Linux](linux.md) contiene el procedimiento de instalación, alta privada y activación de HTTPS.

## Empezar con el instalador de Mac

1. Necesitas un Mac con Apple Silicon y macOS 14 o posterior. El paquete `Fila-0.15.3-Mac-arm64.pkg` contiene la aplicación, la web y el servidor. No necesitas instalar Rust, Node.js ni una base de datos. La distribución es para pruebas internas. La aplicación lleva firma ad hoc y el paquete carece de firma Developer ID y notarización. macOS puede impedir la apertura. Si ocurre, usa la versión desde código en un entorno de desarrollo de confianza.
2. Cierra cualquier servidor de Filà que utilice los puertos 3275 o 4275. Abre el paquete y sigue el instalador. Al terminar, abre **Fila** en Aplicaciones. La instalación no inicia servicios permanentes.
3. Elige **Explorar demo** para recorrer las tres cábilas y los 500 socios ficticios. Elige **Abrir piloto** para crear una cábila desde cero. El piloto no admite datos de ejemplo ni TPV simulado. Registra efectivo y domiciliaciones únicamente como pruebas. Ningún modo mueve dinero real.
4. Mantén abierta la ventana de Filà mientras trabajas. La aplicación abre el navegador en `http://localhost:3275`. Completa la primera alta como se explica más abajo. Cada entorno necesita su propia alta. No hay cuentas ni contraseñas de fábrica.
5. Pulsa **Salir** para detener los servicios. Antes de cambiar de entorno, sincroniza cualquier operación pendiente, cierra las pestañas anteriores y vuelve a abrir la aplicación. La primera vez que se inicia cada entorno se crea una base nueva.
6. **Carpeta de datos** abre `~/Library/Application Support/Filà/`. Dentro de `Demo` y `Piloto` encontrarás por separado la base SQLite, la clave local y el registro `inicio.log`. Las bases se llaman `fila-demo.sqlite` y `fila.sqlite`. Las copias cifradas requieren la clave correspondiente. Protege las claves y guárdalas separadas de las copias. Instalar la aplicación no importa los datos de una demo iniciada desde el código.

La opción **Guía de uso** abre este mismo texto. Los ejemplos de terminal y los enlaces a archivos del proyecto se refieren al directorio del código fuente. Para probar las funciones de cobro con tarjeta, venta de invitado por web y recarga por TPV selecciona la demo. Las integraciones que requieren certificados, claves, red o un agente externo se configuran aparte desde el código.

## Abrir la demostración desde el código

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
3. En **Gestión de cábilas** crea una organización o elige una de las tres de ejemplo y pulsa **Entrar**. En **Equipo y roles** crea un enlace de invitación, asigna uno o varios roles y, para un socio, selecciona su ficha. El enlace caduca en 48 horas y solo se muestra al crearlo. Puedes copiarlo, mostrar el QR o abrir un borrador en tu cliente de correo. Crear el enlace no envía mensajes. En producción puedes habilitar el [envío de invitaciones desde Filà y el acceso por correo](produccion.md#acceso-e-invitaciones-por-correo).
4. Abre el enlace en una ventana privada del mismo equipo para probar otra cuenta. Usa la dirección invitada. Si la cuenta ya existe, inicia sesión y confirma la invitación. El enlace otorga acceso a quien pueda usarlo, así que trátalo como una credencial. Un administrador puede anularlo, cambiar permisos o retirar el acceso a su cábila.
5. En **Mi cuenta** puedes cerrar otras sesiones, cambiar la contraseña, activar el segundo factor o registrar una llave de acceso en un navegador compatible en `localhost:3275`. El origen `127.0.0.1` usa otra sesión y no permite registrar esas llaves.

Los permisos adicionales de catálogo, configuración o alta en caja se asignan por cábila. Para un terminal compartido, asigna el rol explícito de cajero o camarero a la cuenta operativa y configura su PIN en **Mi cuenta**. Pulsa **Cambiar turno** en el terminal. Al entrar con correo y PIN solo se habilitan las funciones de caja o barra de esa cábila. Para salir del modo terminal, cierra la sesión. El calendario permite limitar estos permisos al horario asignado.

## Probar roles en una cábila ficticia

El selector está disponible en la demostración arrancada desde el código de esta versión. Solo lo ve quien ya administra una cábila de ejemplo. La base de producción, las cábilas sin datos de ejemplo y los terminales compartidos quedan fuera del selector.

1. Entra en una cábila de ejemplo y pulsa **Cambiar rol** encima del título de la pantalla.
2. Elige socio, camarero, cajero, cocina, acceso o invitado. Si eliges socio, selecciona un titular adulto activo. La lista muestra el número, el nombre, las cuotas pendientes y el tamaño de la familia. Se excluyen hogares vinculados a otras cuentas.
3. Pulsa **Entrar como…**. La sesión queda limitada a esa cábila y al rol seleccionado, sin los permisos adicionales ni los turnos de la cuenta administradora. Los módulos desactivados de la cábila siguen desactivados. La barra superior identifica el rol en uso.
4. Si quieres explorar una venta, imprime el carnet con QR fijo de una ficha de ejemplo con puntos y cambia a **Camarero**. Abre la caja si corresponde, marca los productos y cobra con ese código. Vuelve a **Socio**, elige la misma ficha y consulta los movimientos.
5. Pulsa **Volver a administración** para recuperar las funciones habituales. El cambio afecta a las pestañas que comparten la sesión. Al cerrar sesión se borra la vista elegida.

Las operaciones modifican la base ficticia. La identidad de las comunicaciones y el registro de actividad siguen siendo los de la cuenta que ha iniciado sesión. Los cambios de vista quedan registrados. Para ensayar el acceso de dos personas a la vez, asignar turnos o prestar el equipo a otra persona, utiliza cuentas independientes y sus permisos habituales.

## Mi cuenta y privacidad

- El selector de la pantalla de acceso también está disponible en la tienda de invitados, el pedido por QR y la recogida de comandas. La preferencia pública se guarda en el navegador.
- **Mi cuenta → Idioma** guarda una preferencia por cuenta y cábila. En [Idiomas y textos](produccion.md#idiomas-y-textos) la administración puede añadir idiomas y adaptar el vocabulario de la interfaz.
- En **Mi carnet**, toca el QR para ampliarlo. Vuelve a tocarlo o pulsa Escape para cerrarlo.
- Dentro de una cábila, abre **Mi cuenta → Privacidad y documentos**. En **Administrar**, el administrador puede pedir texto, PDF de hasta 512 KiB, consentimiento o autorización de un menor. Cada campo tiene un plazo de 1 a 3650 días y visibilidad privada o compartida con administración. Cerrar el campo impide nuevas respuestas.
- En **Mi ficha** responde con datos ficticios. Las declaraciones requieren aceptación y el nombre de la cuenta. Las autorizaciones de menores exigen la ficha del titular adulto de la familia. La cábila puede exigir además una [confirmación con llave de acceso](produccion.md#aceptar-con-una-llave-de-acceso). Filà registra la declaración dentro de la sesión. La identidad civil y la tutela requieren comprobación aparte.
- En **Registros** puedes consultar o retirar una respuesta. Los contenidos se cifran con la clave local. Pasado el plazo dejan de estar disponibles y el servidor los elimina en su revisión horaria. Las copias antiguas siguen teniendo su propio ciclo de conservación. No uses documentos reales ni abras adjuntos de origen desconocido.
- La [descarga JSON](produccion.md#descargar-mis-datos) incluye datos de la cuenta y la ficha, recibos y compras propios, saldos y movimientos, accesos, turnos, avisos y respuestas de esta sección, incluidos los PDF en base64. El archivo queda sin cifrar. La exportación incluye también las solicitudes de supresión y sus resoluciones disponibles.
- En **Supresión** puedes pedir que se eliminen campos y documentos, el correo de la ficha, la foto o los datos de avisos externos. Para otros datos indica qué debe revisar la cábila. En **Solicitudes de la cábila**, la administración elige las medidas, justifica su decisión y fija cuánto tiempo se conservará la respuesta. Consulta [el alcance de cada categoría](produccion.md#solicitudes-de-supresión).
- La configuración de la plataforma incluye un borrador de plan por temporada, evento o socio. Los importes, umbrales, descuentos y comisiones sirven para planificación. El programa no factura por el uso de Filà.

## Gestión de la plataforma

La cuenta central entra al [panel de plataforma](http://localhost:3275/). Al abrir una cábila verás sus menús locales. Puedes regresar con **Plataforma**. Si creas una cábila vacía solo tendrá una temporada. En la demo, la casilla de demostración añade 45 socios ficticios, tres temporadas y un catálogo con códigos independientes.

- **Delegación**. Cuando se incorpora el primer administrador local, la cuenta central pierde su pertenencia a esa cábila y se cancelan las invitaciones pendientes que emitió. Conviene invitar primero al administrador local para que organice su propio equipo. El cambio también se aplica al actualizar instalaciones con administradores locales existentes.
- **Soporte**. Elige la cábila delegada y escribe el motivo. El administrador local dispone de 24 horas para aprobar en **Equipo y roles**. Durante 30 minutos, la plataforma puede consultar fechas y métodos de cobro y los totales de cuentas, invitaciones y productos agotados. La cábila puede incluir el [estado de servicios](produccion.md#estado-de-servicios-y-soporte) al aprobar. Ambas partes pueden cancelar el acceso en cualquier momento. Cada operación queda registrada.
- **Configuración**. El botón de ajustes permite habilitar seis módulos, TPV y domiciliación simulados. También puedes cambiar el idioma de la navegación y las etiquetas propias de la entidad. Guardar la configuración cierra los turnos con PIN de esa cábila.
- **Suspensión**. Indica un motivo. La suspensión cancela turnos con PIN, soporte e invitaciones pendientes. Se conservan las pertenencias y los datos. Tras reactivar, crea nuevas invitaciones si hacen falta.
- **Comunicados**. Publica durante 1 a 90 días para una cábila o para todas. Los avisos se muestran dentro de la aplicación al cargar o actualizar la cábila. Puedes retirarlos antes de la fecha de vencimiento.
- **Estado del sistema**. Consulta los errores de la API desde el último inicio, los ciclos del servidor, las tareas con retraso y la actividad por cábila. Las sesiones con una versión anterior siguen pendientes hasta que vuelvan a cargar la temporada actual. La sincronización con servidores remotos está pendiente.
- **Registro de actividad**. El panel muestra las 60 operaciones de plataforma más recientes. En **Equipo y roles** se pueden revisar las operaciones de cada cábila.

## Cobros y banco

1. Crea una familia con cuota de 300 € y 150 puntos. En **Cobros y banco → Recibos → Reglas** deja la domiciliación con confirmación bancaria, el efectivo y TPV inmediatos y la combinación de métodos permitida.
2. Cobra 50 € en efectivo, 100 € por domiciliación y 150 € por TPV. El carnet mostrará 200 € confirmados y 100 € en trámite. No se puede cobrar por segunda vez el importe pendiente.
3. En **Recibos** filtra **Por confirmar**, abre la domiciliación y confírmala con un motivo. La familia recibe 150 puntos. Al devolver el recibo se retira el saldo de cuota, se conserva lo consumido y se puede reintentar. Al pagar de nuevo solo se restituye lo que quedaba.
4. En **Tipos de cuota** define la tarifa antes de registrar el primer pago. Los [tramos de edad](produccion.md#cuotas-por-edad-y-descuentos) pueden sustituir el suplemento general y añadir puntos. Elige la familia, calcula la cuota y confirma el desglose antes de cobrar. Escoge el plan inicial y añade las opciones que podrá elegir el titular en **Mi carnet** antes del primer recibo. Puedes configurar aportaciones libres, pago único o hasta 24 plazos. La administración puede cambiar el plan a petición del titular y registrar una prórroga motivada.
5. Para ensayar una remesa, añade una cuenta española en **Domiciliaciones** y registra una referencia de mandato recurrente con fecha de firma y justificante externo. Utiliza datos ficticios. Elige recibos sin confirmar, genera el XML y comprueba la suma. El envío es simulado. No presentes los archivos al banco. Contienen datos de cuenta sin enmascarar.
6. La [recepción programada desde el proveedor](bancos.md#recepción-automática-de-norma-43) solo se habilita en producción. En **Banco y XML → Importar Norma 43** importa un extracto ficticio en euros de una cuenta registrada. Activa la conciliación automática para vincular referencias inequívocas de Filà que coincidan en importe. Repite el archivo y comprueba el contador de duplicados. Para el resto elige el recibo y escribe el motivo. Los ficheros de prueba se generan en [las pruebas de cobros](../api/tests/access/billing.rs).

7. En **Domiciliaciones → Cambiar apunte** selecciona el tipo de apunte para futuras remesas. Puedes pedir un apunte por recibo, uno por remesa o dejarlo al convenio con la entidad. La elección no cambia ficheros anteriores. El nombre sugerido según el código de entidad del IBAN es orientativo.
8. Para una remesa agrupada prueba dos recibos de 40 y 60 € y un apunte de 100 €. Incluye en el concepto complementario la referencia completa de la remesa que muestra Filà. Tras simular el envío, importa el extracto. En **Revisar remesa** coteja el total, el día, las familias y los recibos. Indica el motivo y confirma. Si hay discrepancias o dos apuntes posibles, compruébalo con tesorería.
9. En **Banco y XML → Revisar XML** selecciona la cuenta y un informe ficticio UTF-8 de hasta 1 MiB. Usa camt.053 para un extracto, camt.054 para un aviso contable o pain.002 para un rechazo o devolución. Solo se proponen movimientos identificables. Comprueba los importes, los códigos y el efecto por familia. Para aplicar los cambios indica el motivo y confirma en diez minutos. Si la cábila ha cambiado, actualiza y vuelve a revisar.
10. Despliega un apunte conciliado para consultar el desglose. Revisa los avisos pain.002 y los recibos anulados o devueltos en la temporada. La aceptación técnica de un fichero no libera puntos. Filà no autentica al remitente ni envía los ficheros al banco.

En **Reglas** los ajustes Stripe, Redsys y Bizum identifican perfiles del simulador local. La conexión de prueba para las cuotas se configura por separado. El mandato se firma fuera de Filà. Puedes registrar la referencia del justificante o seguir la [entrega de documentos con llave de acceso](produccion.md#mandatos-sepa-en-pdf) con una cuenta de socio vinculada y PDF ficticios. El programa permite revocar el mandato activo. Los vencimientos usan UTC. Los recibos en espera se revisan cada minuto con el servidor en marcha. Actualiza la pantalla para ver los cambios.

### Probar el TPV de cuotas

1. En una cábila de la demo con el módulo TPV activo, abre **Cobros y banco → Recibos → TPV de cuotas**. Si no tienes un comercio de pruebas, conserva el simulador local. No uses claves de producción.
2. Para utilizar el entorno de pruebas de Redsys introduce el código de comercio, terminal, clave de firma de pruebas y origen HTTPS del servicio de notificaciones. El origen solo incluye esquema, dominio y puerto opcional. Para ofrecer Bizum marca la opción si tu terminal lo admite. La guía técnica del proyecto explica la ruta de notificación. El instalador solo escucha en este Mac y no publica ningún servicio en Internet.
3. Para usar Stripe en su lugar, elige **Stripe Checkout · Tarjeta** e indica el origen HTTPS. Mantén abierto el formulario y registra la dirección que aparece en el panel de pruebas de Stripe. Selecciona los eventos `checkout.session.completed`, `checkout.session.expired`, `checkout.session.async_payment_succeeded` y `checkout.session.async_payment_failed`. Introduce el secreto de firma del destino y la clave de API de pruebas. Cada cambio genera una dirección nueva. Conserva los destinos de pedidos pendientes.
4. En **Registrar cobro** elige la persona, el importe y **TPV**. Selecciona tarjeta o Bizum si está disponible y pulsa **Preparar pago**. Filà reserva el importe en la cuota y muestra el número de pedido. Al pulsar **Abrir TPV de pruebas** el navegador enviará el formulario firmado a Redsys. Con Stripe, pulsa **Obtener enlace de prueba** para solicitar la sesión al proveedor y después **Abrir Stripe de pruebas**. Usa exclusivamente datos de prueba.
5. Vuelve a Filà y pulsa **Cerrar y consultar el estado** o **Actualizar**. Si se interrumpió el proceso, **Retomar pago** recupera el mismo pedido. La confirmación inmediata exige una autorización firmada. Si elegiste confirmación manual, abre el recibo autorizado y confirma con un motivo. La cuota debe estar pagada por completo para liberar los puntos.
6. Una denegación libera el importe reservado. Si no llega el aviso, revisa el pedido en el terminal antes de anular el recibo en Filà. Una autorización tardía queda para revisión. Las anulaciones y devoluciones que registres en el panel solo afectan a los datos locales. Para desactivar la integración abre el TPV activo y elige **Volver al simulador local**.

## Recorrido de prueba con administración

1. En **Resumen** elige la cábila y la temporada. Las dos temporadas anteriores se pueden consultar. Una familia de tres integrantes cuenta como tres socios y una cuota.
2. En **Socios y cuotas** abre **Alta de socio**. Añade un segundo integrante para crear una familia. Prueba con 300 € y 150 puntos.
3. Pulsa **Cobrar**. Registra 100 € y pulsa el nombre del socio y abre **Carnet** en su ficha. Verás los puntos bloqueados. Completa los 200 € restantes para habilitarlos.
4. En **Mi carnet** cambia de integrante. Comprueba el saldo común y el QR propio de cada persona. Copia el código para la barra.
5. En **Terminal de barra** añade un producto y pega el código. También puedes usar un carnet de prueba. El botón de cámara solicita permiso únicamente al pulsarlo. Una compra de alcohol se bloquea para un menor.
6. Comprueba en **Movimientos**, **Productos** y **Mi carnet** el registro de la venta, el stock y el saldo. Si abres más de una pestaña, actualiza la otra para consultar los cambios.
7. En **Configuración** cambia el color, el emblema, el periodo de cobro y los métodos activos. El color y el emblema pertenecen a la cábila. El periodo y los métodos pertenecen a una temporada.

La primera familia de La Lluna incluye a Marina, Pau e Irene. En una demo recién generada ha pagado 200 € de 300 €. Puedes completar la cuota, comprar un artículo de 1 punto y comprobar que quedan 149 puntos.

## Socios y familias

- En **Socios y cuotas**, pulsa sobre un nombre. La ficha permite cambiar nombres, añadir familiares, identificar a los menores, indicar el correo del adulto responsable y desactivar o reactivar integrantes. Admite hasta doce personas por cuota. El primer integrante debe ser adulto. La baja del responsable requiere dar de baja también a sus familiares.
- En **Equipo y roles → Acceso de menores** configura la gestión por el titular o [cuentas supervisadas](produccion.md#cuentas-supervisadas). El titular gestiona cada autorización durante la temporada en **Mi cuenta → Acceso familiar**. Cuando retira un acceso se renueva el QR y se conservan los puntos.
- Abre **Vías de alta** para habilitar o deshabilitar cada canal. Si activas las solicitudes, guarda y vuelve a entrar en esa opción para copiar el enlace o mostrar el QR. En la demo local, ábrelo en una ventana privada del mismo equipo. Revisa las solicitudes en **Socios y cuotas**, asigna el importe y los puntos, y confirma el alta o recházala. Un correo solo puede tener una solicitud pendiente por temporada. No se verifica su titularidad al solicitar el alta.
- Una ficha con correo guardado permite crear una invitación personal para su responsable. Envía el enlace solo al destinatario después de comprobar su identidad. Desde **Equipo y roles** puedes gestionar las cuentas de los demás integrantes. Las invitaciones para socios caducan en 48 horas y se invalidan al cerrar la temporada.
- En **Importar**, descarga la plantilla y usa un CSV UTF-8 o la primera hoja de un Excel `.xlsx`. El límite es de 2 MB y 500 personas. Se aceptan las columnas Familia, Nombre, Menor, Cuota, Puntos y Correo, en ese orden. Escribe una referencia estable en Familia y repítela para cada integrante. En Menor usa Sí o No. Introduce el importe en euros, los puntos enteros y el correo opcional solo en la fila del responsable, que debe ir primero. Revisa la vista previa antes de confirmar. Si se repite una referencia ya importada en la temporada, se cancela todo el lote.

## Temporadas y eventos

1. Abre **Temporadas y eventos**. Puedes elegir otro ejercicio para comparar las cifras o usar el selector de la cabecera para consultar su histórico. En la versión del código posterior a 0.15.4, **Actividad** muestra socios, cuotas, importes cobrados y consumo de puntos de socios e invitados, descontando los tickets anulados. **Tesorería** compara ingresos, gastos y resultado del diario de cada temporada. La raya indica que no hay asientos registrados. Un resultado cero indica que existe un diario con saldo equilibrado. Los cobros operativos pendientes de integrar se consultan en Tesorería. El botón **CSV** descarga todas las temporadas abiertas o archivadas y deja en blanco los importes contables de ejercicios sin asientos.
2. Pulsa **Nuevo evento**. Establece el nombre, el lugar, la fecha y las horas de inicio y fin dentro de la temporada. El aforo 0 significa sin límite. Abre **Inscripciones** y busca por nombre o número para reservar o liberar plazas. Un adulto con cuenta de socio puede reservar su plaza y, si es responsable, las de los menores de su familia. La hora se interpreta según el equipo que ejecuta la API.
3. En **Editar fechas** ajusta el calendario sin solaparlo con otros ejercicios ni dejar eventos vigentes fuera. El plazo de cobro se gestiona por separado en **Configuración**.
4. Usa **Preparar siguiente** para crear un borrador y planificar su agenda. La temporada actual seguirá abierta. Antes de abrir la nueva, resuelve las solicitudes pendientes y comprueba la selección de renovación y catálogo. El cierre es definitivo. La apertura comienza con pagos y saldos a cero. Si copias el catálogo, sus existencias empiezan a cero. El periodo de cobro inicial coincide con el calendario de la nueva temporada.
5. Puedes renovar a todos los socios activos en la apertura o desmarcar la renovación y después elegir cuotas concretas en **Socios y cuotas → Renovar**. Se recuperan los integrantes activos de la temporada inmediatamente anterior. El enlace de solicitudes debe volver a habilitarse al cambiar de temporada.

## Personalizar la identidad

En **Configuración → Icono y color**, arrastra un archivo o pulsa la zona de carga. El editor permite comparar el carnet, el icono de la aplicación y la pestaña del navegador antes de confirmar. Puedes probar con el [escudo SVG de La Lluna](../web/public/ejemplos/la-lluna.svg). Para recuperar el estado anterior a la edición pulsa **Deshacer**. Para retirar una imagen guardada, selecciona un icono de la galería y pulsa **Guardar cambios**.

Se admiten PNG, JPEG, WebP y SVG estáticos de hasta 2 MB. Las imágenes de mapa de bits pueden medir hasta 4096 píxeles por lado. Para un SVG, convierte el texto a trazados y evita filtros, scripts, patrones e imágenes incrustadas. Si el diseño los necesita, exporta a PNG transparente. El servidor centra la imagen sin recortarla y conserva un PNG de 512 × 512. Guarda tu original editable por separado.

En **Configuración → Diseño y textos** elige la tipografía, el fondo, la bienvenida y el diseño del carnet. Puedes [personalizar los tickets, correos e informes](produccion.md#identidad-de-la-cábila) y previsualizar cada documento. El color y el icono se aplican por cábila. El modo claro u oscuro se elige con el sol o la luna de la cabecera y se recuerda en el navegador. Las fechas y los métodos de pago se editan en **Configuración → Cobros**.

## Datos de prueba y recuperación

SQLite persiste en `data/fila-demo.sqlite`, excluido de Git. La carga inicial crea tres cábilas, tres temporadas y 500 socios ficticios en total. Las cuotas familiares comparten saldo por defecto. El inicio de la temporada de muestra es el 1 de septiembre y las fechas de cobro se comparan en UTC.

El directorio de datos se puede separar del código con `FILA_DATA_DIR`. Usa un directorio dedicado a Filà. El servidor limita sus permisos al usuario en sistemas Unix. Si omites la variable se utiliza `data/`. Por ejemplo, para probar una instalación independiente desde la raíz del proyecto puedes usar `FILA_DATA_DIR=data/prueba ./scripts/demo.sh`. Así se mantienen los datos fuera de los archivos que se reemplazarán al actualizar el instalable.

En **Copias de seguridad** la cuenta central puede crear y verificar copias de toda la base SQLite de esta instalación, hasta 128 MiB por base. El listado identifica la carpeta `copias/<instancia>/` dentro del directorio de datos. Son archivos cifrados `.fila`. Para protegerte de averías, guarda otra copia en un medio independiente. El botón **Restaurar** requiere la contraseña y crea `restaurada-<identificador>.sqlite` en la carpeta de datos. La base actual sigue activa. El archivo restaurado es una base SQLite sin cifrado de archivo y contiene los datos de la fecha de la copia. Protege su acceso. Se eliminan sesiones, invitaciones, enlaces de solicitud, códigos de recuperación, autorizaciones de soporte y solicitudes de autenticación pendientes. Conserva el autenticador vinculado a la fecha de la copia y revisa las cuentas y permisos antes de usar esa base. Tras iniciar sesión en la base recuperada, usa **Mi cuenta → Renovar códigos de recuperación** y guarda el nuevo juego en un lugar seguro.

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

- Con la web detenida, `./scripts/demo.sh check` ejecuta las pruebas de integración sobre SQLite en memoria y en archivos temporales, prueba la lectura de las importaciones, revisa los tipos y compila Next.js.
- La API requiere exactamente una modalidad. El script de demostración utiliza `FILA_DEMO=1`. Para el piloto vacío usa `FILA_LOCAL=1 cargo run --locked` y, en otra terminal, `./scripts/demo.sh web`. La carpeta predeterminada del piloto es `data/local`.
- El controlador PostgreSQL está incluido. Para probarlo utiliza una base nueva y exclusiva de demostración en `FILA_DEMO_DATABASE_URL`. Al arrancar se aplican migraciones y se cargan datos ficticios. No apuntes a información real. Cambiar la conexión no copia los datos de SQLite.
- La web tiene manifiesto e icono. El canje sin conexión requiere una pantalla previamente cargada o una carta preparada y la política correspondiente. La sincronización concilia las ventas del terminal con su servidor. Las instalaciones independientes mantienen bases de datos separadas. La guía de producción explica cómo configurar el [acceso con Google y Apple](produccion.md#acceso-con-google-y-apple), los [enlaces por correo](produccion.md#acceso-e-invitaciones-por-correo), el [TPV](produccion.md#tpv-de-cuotas), los [pases digitales](produccion.md#carnets-en-apple-wallet-y-google-wallet) y los [canales externos](produccion.md#correo-sms-whatsapp-y-avisos-de-wallet). Consulta las próximas mejoras en el [roadmap](../ROADMAP.md).

Consulta [las 45 decisiones](requisitos.md) y [el diseño técnico](arquitectura.md) para distinguir la versión ejecutable del alcance completo.

## Monederos

1. En **Mi carnet**, elige una ficha de prueba. En **Reglas de puntos** activa las recargas en euros enteros o añade paquetes con bonificación. Define los límites de temporada y de evento. Configura si se permite usar puntos comprados antes de pagar la cuota. De forma inicial no se puede recargar ni transferir.
2. En **Tipo de saldo** revisa el modelo de la cuota y la caducidad. En modo individual el titular conserva el remanente. En mixto se utiliza primero la reserva del integrante. Desde **Límites** se puede reservar una parte de los puntos de cuota y bloquear consumos por día, categoría y producto. En modo común se liberan las reservas individuales.
3. En **Recargar** ensaya la compra en caja o con el TPV simulado. Las recargas se confirman inmediatamente y se guardan en la ficha personal. El socio ve el origen, los avisos de vencimiento y el historial de puntos. En **Transferir** elige si quieres enviar o solicitar puntos. Selecciona a un familiar o usa el QR o número de ficha. Si habilitas las transferencias entre socios de toda la cábila, los adultos también pueden buscar por alias voluntario. Usa dos cuentas distintas para proponer y aceptar. El [desglose de puntos](produccion.md#transferencias-de-puntos) permite revisar la caducidad antes de confirmar.
4. Pulsa **QR fijo** para generar un código válido 60 segundos. Se renueva cada 45 segundos con la pantalla activa. El QR fijo sigue disponible para el carnet impreso y los pases. **Carnet → Bloquear** invalida los dos formatos. Vuelve a emitir para reemplazar el código conservando el saldo.
5. En **Carnet** añade una foto de prueba o configura un PIN de seis cifras para pagar en barra. Es independiente del PIN de cambio de turno. **Guardar en el móvil o imprimir** permite imprimir el carnet desde el navegador. Utiliza únicamente datos de prueba.

### Emisores de pases

El servidor web recoge el QR de la ficha autorizada en Rust. No se incluyen credenciales en el repositorio. Antes de iniciar la web, configura las variables solo en el servidor si dispones de un emisor de pruebas. Utiliza rutas absolutas y permisos privados. Sin esa configuración la emisión se detiene.

- Para [Apple Wallet](https://developer.apple.com/documentation/walletpasses/building-a-pass) se necesitan `FILA_APPLE_TYPE`, `FILA_APPLE_TEAM`, `FILA_APPLE_CERT`, `FILA_APPLE_KEY`, `FILA_APPLE_WWDR` y la contraseña de clave `FILA_APPLE_PASSWORD` si procede. El servidor usa certificados PEM, OpenSSL y zip.
- Para [Google Wallet](https://developers.google.com/wallet/generic/web) se necesitan `FILA_GOOGLE_KEY_FILE` con la ruta al JSON de servicio, `FILA_GOOGLE_ISSUER` con el número del emisor y `FILA_GOOGLE_CLASS` con el sufijo de una clase genérica existente. Al continuar se abre el enlace firmado de Google.

Las pruebas usan certificados y claves temporales. No acreditan la aceptación por Apple o Google, la impresión física ni las actualizaciones automáticas. Los pases incluyen el identificador de socio y el QR fijo. El saldo actualizado se consulta en la web.

## Almacén y compras

1. Crea artículos de venta en **Productos**. En **Almacén y compras** añade una ubicación para cada barra y crea los ingredientes que no se vendan por separado. Utiliza unidades, mililitros o gramos. Una caja de 24 latas se registra con 24 unidades por envase. Una botella de 70 cl corresponde a 700 ml.
2. En **Recetas y costes** abre la ficha de un producto. Indica el precio en euros y el coste por envase. Para un combinado, anota por ejemplo 50 ml de ginebra y una unidad de refresco por ración. Marca como alcohólicos los ingredientes que lo sean. Las recetas se preparan en el momento de la venta y no admiten subrecetas. Si ya tenías unidades del producto terminado, revisa su recuento antes de convertirlo en receta.
3. En **Existencias** registra entradas, traspasos y mermas. El recuento sustituye el total físico, incluidos los lotes caducados. El saldo disponible para venta excluye esos lotes. La pestaña **Lotes** indica los que caducan en los próximos siete días. La estimación semanal redondea a envases completos e incluye el mínimo configurado.
4. En **Proveedores**, añade un proveedor y registra un pedido por referencia. Introduce los impuestos, descuentos, transporte y fianza como importes totales. Registra cada albarán por lote e indica cuántos envases has recibido. En el [historial de compras](produccion.md#compras-y-devoluciones-a-proveedores) se distinguen los pagos, los sobrantes, los retornables y los reintegros. La previsión de administración descuenta los pedidos en camino para la ubicación seleccionada.
5. Adjunta una imagen PNG, JPEG o un PDF de prueba de hasta 1,4 MB. Se pueden adjuntar diez documentos por pedido. En **Desglose y documentos**, descarga el original o pulsa **Leer texto**. En Linux, [elige la página y coteja los campos propuestos con el original](produccion.md#lectura-local-de-facturas-y-albaranes). Indica los envases e importes manualmente. El reconocimiento local en macOS revisa como máximo diez páginas y devuelve hasta 10.000 caracteres.

Para habilitar el reconocimiento desde el código fuente en macOS, con las herramientas de desarrollo de Apple instaladas, ejecuta `mkdir -p target` y `swiftc scripts/ocr.swift -o target/fila-ocr`. Reinicia la API con el script de la demo. También se puede indicar la ruta del ejecutable en `FILA_OCR`. El resto de funciones de almacén no depende del reconocimiento.

## Terminal, caja y cocina

1. En **Almacén y compras → Recetas y costes** asigna la zona de preparación, alérgenos y precio en euros. El precio en puntos se edita en **Productos**. Activa los métodos de pago y las comandas en **Caja y tickets → Configuración**. Selecciona la ubicación y el evento antes de cambiar las reglas. Las conversiones por producto tienen prioridad sobre la categoría.
2. En **Caja y tickets** abre una caja con el fondo inicial para cada barra que necesite cobrar en euros. En **Terminal de barra** elige la ubicación, añade artículos y selecciona el método. En efectivo o TPV, indica por línea cuántos puntos se aplican. Un producto de 5 puntos o 7 € con 3 puntos aplicados deja 2,80 € al usar la regla proporcional.
3. Identifica al socio mediante el QR, su código o la lista de prueba de administración. Si tiene PIN de compra debe introducirlo. El importe final se recalcula al cobrar. El TPV es simulado.
4. Si activas los pedidos móviles, el socio puede abrir **Pedir desde el móvil** o utilizar el enlace generado en **QR de mesa**. Elige recogida o mesa según las opciones habilitadas. El servicio local se limita al equipo de la demo. Los pedidos por móvil siempre generan comanda. Las fotos y los horarios son opcionales.
5. En **Cocina**, filtra por zona, revisa las notas o imprímelas y cambia el estado de recibida a preparación, lista y entregada. La **Pantalla de recogida** agrupa las zonas de un pedido y se actualiza cada cinco segundos. Una sola zona pendiente mantiene el pedido en preparación. Para [corregir un artículo o una zona](produccion.md#corregir-una-comanda-en-marcha), pulsa **Corregir**. Desde cocina, revisa los cambios y confirma la versión antes de avanzar. Abre **Finalizadas** para consultar las comandas anteriores.
6. La pestaña **Tickets** permite imprimir copias. Solo administración puede devolver un ticket completo y decidir si se repone stock. Las ventas en euros se devuelven antes de cerrar su caja. Para el arqueo, cuenta el fondo y el efectivo de barra. Si hay descuadre explica el motivo.
7. Si la cábila utiliza la misma caja para cuotas, recargas y entradas, activa **Caja y tickets → Cajas → Configurar arqueo → Arqueo integrado**. Elige la apertura correspondiente en cada cobro en efectivo. Incluye estos importes al contar. Toca el importe previsto para ver e imprimir el desglose. Consulta el [ejemplo de cierre](produccion.md#arqueo-integrado).

## Invitados y entradas

En **Invitados y entradas → Reglas** elige la equivalencia, el límite acumulado de recargas por monedero y la política de alcohol. Activa la tienda para probar la compra web sin cuenta. Pulsa **Abrir tienda de invitados** en el mismo ordenador y usa cantidades en euros enteros. Todos los cobros son simulados. Para la venta en caja deja vacío el campo de código si quieres un monedero nuevo. Pega el código para recargar.

Guarda el enlace privado después de comprar. El primer QR del ticket identifica el monedero en la barra y el segundo permite ver y recargar su saldo. Cualquiera con el código puede usarlo. Puedes bloquearlo y vincularlo una vez desde una cuenta con el rol de invitado. Si eliges comprobación presencial de edad, indica el resultado en caja sin guardar el documento. Una marca de menor impide comprar alcohol. Al imprimir, selecciona el ancho y la impresora desde el navegador.

Para usar el comercio de la cábila, sigue la [guía de entradas por TPV](produccion.md#entradas-por-tpv). En **Entradas** configura el tipo de pase y la venta anticipada de un evento. Emite una entrada y prueba el QR en **Control de acceso → Control de aforo** dentro del horario. Registra la salida antes de volver a entrar si se admite reentrada. La anulación de una entrada sin usar invalida su QR y no mueve dinero real.

## Planificar el equipo

En **Turnos y fichajes → Permisos**, selecciona una persona y una función. Usa **Solo en turnos aprobados** si ya tiene ese permiso y quieres limitarlo al horario de trabajo. Los permisos habituales de administración no cambian. Para deshacer la restricción elige **Según el rol habitual**.

En **Disponibilidad** marca tus horas libres u ocupadas. En **Calendario** la administración puede asignar el turno directamente o dejarlo vacante. Una persona puede apuntarse y otra puede pedir un relevo. La solicitud necesita aprobación. El relevo solo se hace efectivo al aprobarlo. Los horarios no disponibles impiden la asignación y el sistema vuelve a comprobar los solapamientos al aprobar.

Abre el calendario al empezar y ficha la entrada. Cierra la caja antes de fichar la salida. Los permisos temporales se extinguen al salir o al terminar el horario, lo que suceda antes. Un fichaje olvidado puede cerrarse desde administración y debe quedar resuelto antes de cambiar de temporada. En **Horas**, descarga el CSV para comparar el tiempo previsto con el registrado. Usa la misma zona horaria en el servidor y los equipos.

## Tesorería e informes

En **Tesorería → Resumen**, despliega los importes pendientes antes de pulsar **Integrar movimientos**. Filà calculará los cambios desde la última integración. Por ejemplo, si cobras un ticket de 2,50 € y tres puntos, la barra ingresa 2,50 €. La parte en puntos no genera otro ingreso.

En modo simplificado, registra ingresos y gastos externos por caja o banco. En **Cuentas** puedes activar la partida doble y crear cuentas. Las cuentas que empiezan por 6 son gastos y las que empiezan por 7 son ingresos. Los saldos del plan se muestran como debe menos haber. El resumen presenta los ingresos en positivo. El presupuesto muestra la diferencia entre el importe real y el previsto.

Una persona socia adulta puede [solicitar un reembolso](produccion.md#reembolsos-de-gastos) y adjuntar una foto o PDF. Otra cuenta administradora lo aprueba o lo rechaza con un motivo. La aprobación registra un gasto pendiente de pago. **Registrar pago** permite anotar entregas parciales en banco o efectivo. Si se usa arqueo integrado, selecciona una caja abierta. Para corregir la entrega, abre el detalle y pulsa **Rectificar pago**. El original se conserva. El CSV del diario usa céntimos enteros y fechas UTC.

Cierra las cajas, resuelve los reembolsos y cierra el diario. Este cierre conserva el informe y bloquea cambios del diario hasta una reapertura justificada. La operativa puede continuar. Integra los cambios posteriores antes de pasar de temporada. En **Asamblea**, imprime o guarda en PDF el informe y compáralo con el diario anterior, que aparecerá a cero si no se registraron asientos entonces.

## Comunicaciones

En **Comunicaciones → Preferencias** elige tus canales por cábila. El buzón interno está habilitado al principio. Para probar avisos de navegador activa ese canal y autorízalo en el dispositivo. Funcionan con la página abierta y un navegador compatible. Desactivar un canal retira las entregas pendientes. En los perfiles de menores solo se utilizan mensajes internos.

La administración puede redactar un aviso o partir de una plantilla, elegir canales, segmento y fecha. Para un evento puedes filtrar por reservas, entradas o turnos. Usa **Calcular destinatarios** para revisar el [alcance](produccion.md#alcance-de-los-comunicados) antes de publicar. Pulsa las cuentas únicas del comunicado para abrir su informe. Los avisos automáticos comprueban si la cuota sigue pendiente, si caducan puntos durante los siete días siguientes o si empieza un turno en las próximas 24 horas. Cada automatización genera una sola entrega por persona y canal mientras esté activa. Para otro ciclo crea una nueva campaña. Retirar un aviso lo quita del buzón y cancela las entregas que sigan en cola.

Las estadísticas distinguen los avisos disponibles en la aplicación, la lectura marcada por el usuario y la aceptación del proveedor. El [correo directo con Resend](produccion.md#correo-directo-con-resend) se habilita por cábila en una instalación de producción. Los canales externos de la demo quedan en cola sin contactar con terceros. Usa datos ficticios.

## Terminales y red local

En **Terminales y red** selecciona el evento, la barra y **Configurar**. El modo inicial bloquea canjes. **Riesgo limitado** admite un máximo por operador y evento en 24 horas. Puede haber conflictos si dos equipos están desconectados. **Reserva exclusiva** separa saldo para una venta en el dispositivo y operador que la prepararon. Debes escanear el carnet mientras aún hay conexión para constituir la reserva.

Mantén abierta la pantalla del terminal al desconectar o prepara una [carta para reabrir la barra sin red](produccion.md#reabrir-la-barra-durante-un-corte) en el mismo navegador. Con el servidor de producción, guarda el enlace a `/sin-red/barra` en favoritos mientras haya conexión. Usa un solo navegador por terminal, sin navegación privada. Solo se admiten artículos sin alcohol y socios adultos con QR fijo sin PIN. Al guardar, la venta queda pendiente en el navegador. Los pagos bancarios no se procesan aislados. No borres los datos locales antes de reconectar. Si se cierra la página puedes abrir el favorito con la clave local hasta la hora indicada. Para confirmar las ventas vuelve con conexión, la misma cuenta, el mismo navegador y la misma temporada.

En **Pendientes** pulsa **Sincronizar todo** o elige una venta. Puedes activar el envío al abrir el panel o recuperar la conexión. Una confirmación recuperada mantiene el número de ticket. En **Incidencias** revisa los conflictos antes de reintentar desde el terminal original. Administración puede cerrar sin venta con un motivo y, en su caso, liberar el saldo reservado. Consulta el [procedimiento de conciliación](produccion.md#canjes-sin-conexión) antes del cierre de turno.

### Equipos

Los lectores que emulan teclado USB o Bluetooth pueden escribir en el campo QR. **Equipos** descarga trabajos para el agente. Desde el código, genera una vista previa binaria con `cargo run --bin fila-device --locked < fila-ticket.json > ticket.bin`. La interfaz admite papel de 58 y 80 mm. La impresión desde el navegador sigue disponible. El agente de ejemplo usa texto ASCII en tickets y UTF-8 en el visor. No hemos comprobado la compatibilidad con dispositivos físicos.

Para utilizar el agente con un equipo autorizado, configura localmente `FILA_DEVICE_OUTPUT` con una ruta de dispositivo de caracteres o `tcp:IP:puerto` de la red privada. El argumento `--send` activa la salida. El pulso de cajón requiere además `--allow-drawer`. Los trabajos no pueden modificar la dirección de salida. El datáfono requiere una integración con su proveedor.
