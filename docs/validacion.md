# Filà 0.15.4 · Informe de validación local

**Resultado** · El [instalador de Linux x86-64 de la versión 0.15.4](https://github.com/KRAM-PRO/fila/releases/tag/v0.15.4) se probó en tres distribuciones. También se conserva la edición 0.15.3 para macOS 14 o posterior en Apple Silicon. Los diez módulos de las fases 6 a 15 pueden probarse en local. Este informe separa las pruebas ejecutadas de las dependencias externas y los requisitos que siguen parcialmente cubiertos. Usa datos ficticios. El piloto comienza vacío y no habilita cobros reales.

**Alcance histórico** · Las siguientes tablas corresponden a la edición indicada en el título. Las incorporaciones posteriores se documentan en las guías de [banca](bancos.md) y [servicios de producción](produccion.md), que incluyen las tarifas por edad, la elección de plazos por el titular, el TPV de cuotas, las recargas de socios e invitados, el editor de identidad, las campañas por correo, SMS y WhatsApp, el acceso por correo y las vinculaciones con Google y Apple.

## Qué se comprobó

- El instalador autocontenido `Fila-0.15.4-Linux-x86_64.run` arrancó en Ubuntu 24.04, Debian 12 y Alpine 3.23 con arquitectura amd64 en contenedores emulados sobre Apple Silicon. Se usó un usuario sin privilegios, sin salida de red y con las entradas del ensayo montadas en solo lectura. En Ubuntu y Alpine se comprobó el arranque del piloto, la API, la portada, la creación de SQLite y el cierre. En Debian se comprobó la integridad del instalador, el rechazo de un archivo truncado y de un destino ocupado, ambos modos, el alta, los flujos de la tabla, la persistencia tras reiniciar y la liberación de puertos. No se verificaron todas las distribuciones ni un equipo físico x86-64. El reconocimiento opcional con Tesseract requiere una prueba con el modelo instalado.
- El paquete de macOS se extrajo y se comparó con la aplicación original. Los archivos coincidieron y `codesign --verify --deep --strict` validó la firma ad hoc de la aplicación. El empaquetador mostró avisos de escritura al generar el archivo. Se ejecutaron los dos modos desde el contenido extraído, sin instalar en Aplicaciones. Tras servir las páginas y los iconos y detener los dos procesos, se volvió a verificar la firma con éxito. Falta validar la instalación interactiva y la política de confianza en un Mac distinto. El paquete no lleva firma Developer ID ni notarización.
- Se ejecutaron 81 pruebas de Rust con SQLite. Se repitió la batería con la ruta de pruebas para PostgreSQL 17.12 en esquemas independientes. Las pruebas específicas de archivos SQLite, arranque local y codificación de equipos mantienen su ámbito. Los resultados corresponden a los mismos casos, sin sumar las repeticiones. Pasaron 13 pruebas web, TypeScript, la compilación optimizada y Clippy sin advertencias.
- La actualización de la demo conservó 3 cábilas, 9 temporadas, 500 socios, 1.161 cuotas y 1.126 movimientos. Se compararon las filas de las tablas de negocio anteriores en ambas direcciones. Las comprobaciones de integridad y claves foráneas de SQLite pasaron. No se creó ninguna cuenta en esa base. Una copia en memoria con una conciliación anterior conservó el vínculo, el signo y la cuenta al migrar a 0020.
- En perfiles desechables se comprobaron el primer acceso con segundo factor, la separación de claves, el piloto vacío y la demo. Se creó una copia cifrada, se verificó y se restauró como archivo independiente. Se comprobó el cierre de los dos servicios. En la web se revisaron las pantallas de administración y terminales, y se probó la creación y consulta de una respuesta privada.
- El proxy HTTPS se probó sobre la interfaz de bucle local con un certificado temporal. Se rechazaron el anfitrión y origen incorrectos, el alta inicial desde la red y el acceso al relé. Queda la prueba entre varios equipos físicos.

## Recorridos de aceptación

| Caso | Resultado |
|---|---|
| Cuota de 300 € | Tras 50 € de efectivo, 100 € de domiciliación pendiente y 150 € de tarjeta simulada, el saldo de cuota fue cero. Al confirmar el recibo se liberaron 150 puntos una vez. |
| TPV de cuotas | En el paquete se creó un pedido de Bizum de 79 € sin enviar el formulario al proveedor. Se verificó la firma de salida por separado. Un aviso de autenticación en curso dejó el saldo a cero. La autorización local firmada liberó 150 puntos una sola vez. Se probaron también avisos simultáneos y rotación de claves con Rust. |
| Stripe Checkout | Se comprobó el formulario generado para el proveedor con un transporte de prueba y la recuperación del enlace cifrado. En la API se verificaron los avisos firmados localmente de pago pendiente, confirmado, caducado o fallido y los reintentos en paralelo. En el paquete se reservó la cuota sin pedir una sesión al proveedor. |
| Banco | La segunda importación de Norma 43 no duplicó abonos. Se ensayaron devoluciones, reintentos y conciliación. Se contrastaron siete XML de prueba con el esquema pain.008.001.08. Se conciliaron 40 y 60 € con un único abono de 100 €. Se comprobó el rechazo de ambigüedades, la caducidad por cambio de datos y la deduplicación entre extractos y avisos. |
| Invitado | El QR de consulta y el código de cobro se vincularon al mismo saldo. Una venta de un punto redujo el monedero de 20 a 19. La impresión física queda pendiente. |
| Edad y stock | Se bloqueó el alcohol para un menor de la familia. En la segunda barra se comprobó el descuento atómico de los ingredientes y la repetición sin duplicar la venta. |
| Pago mixto | En las pruebas de caja se aplicaron 3 de 5 puntos a un producto de 7 € y quedaron 2,80 €. En el recorrido del instalador se cobró otra cesta con 3 puntos y 2,50 €. |
| Permisos | El administrador mantuvo la configuración al terminar su permiso de caja. Se verificaron disponibilidad, relevo, solapamientos y fichajes. |
| Desconexión | Se reservaron 6 puntos y se consumieron 2. El segundo envío recuperó el resultado sin duplicar el cobro. Se probaron también bloqueo, límites y conflictos. |
| Aislamiento | Se verificó el alcance por cábila y familia, la prohibición de cambiar de modo una base ya identificada y la ausencia de muestras en el piloto. |

## Cobertura de las 45 decisiones

Los números corresponden a [los requisitos acordados](requisitos.md). Las pruebas locales se describen por capacidad. Una función configurada con datos sintéticos aún necesita validación en el entorno de la cábila.

| Nº | Función disponible y límites |
|---|---|
| 01 | Administración central y varias cábilas en una instalación. Sin SaaS público ni facturación activa. |
| 02 | Temporadas, renovación, eventos, reservas e indicadores de socios, cuotas y puntos. En el código posterior a 0.15.4 se comparan ingresos, gastos y resultado de los asientos registrados por ejercicio. El CSV separa ejercicios sin asientos de resultados cero. Los consumos de invitados cuentan y las anulaciones se excluyen. |
| 03 | Una cuenta puede trabajar en varias cábilas con funciones y saldos separados. |
| 04 | Altas, enlaces y QR de invitación, solicitudes, CSV y Excel. El correo de invitación se prepara en el cliente del operador. |
| 05 | Cuotas individuales y familiares, base, suplementos por adulto y menor, descuento y puntos. Sin un motor de fórmulas arbitrarias o tramos de edad adicionales. |
| 06 | QR individual, saldo común, individual o mixto, reparto y límites de consumo. |
| 07 | Supervisión por titular, restricciones de categoría y producto, alcohol bloqueado para menores y autorizaciones de la familia. La edad depende de la ficha declarada. La Beta 0.15.37 añade [acceso propio por edad con autorización del titular](produccion.md#cuentas-supervisadas) después de este informe. |
| 08 | Fechas, pago único, plazos fijos, aportaciones y combinación de métodos. La administración puede asignar el plan elegido. |
| 09 | Vencimientos, gracia, recargos, prórroga individual y aviso de pendiente. Los plazos usan UTC. |
| 10 | Adaptador de [Redsys, Bizum y Stripe Checkout para cuotas](tpv.md) con pedidos y comprobación de firmas en la demo. Se ensayó la notificación de forma local. Pendientes las pruebas con un comercio externo, el circuito de devoluciones del proveedor, y los pagos fuera de cuotas. |
| 11 | Registro manual, IBAN, mandatos con justificante de firma externa, reintentos, remesa SEPA Core de prueba con agrupación configurable, Norma 43 multicuenta y revisión de ficheros [ISO 20022](bancos.md) compatibles en euros. Sin presentación bancaria ni proveedor automático durante esta validación. La Beta 0.15.38 añade [entrega y revisión de PDF](produccion.md#mandatos-sepa-en-pdf) después de este informe. |
| 12 | Rechazos y devoluciones por fichero o manuales con bloqueo, reversión o deuda e historial compensatorio. |
| 13 | Recargas por equivalencia o paquetes, bonificaciones y límites. La venta por tarjeta se simula. |
| 14 | Caducidad de saldos, consumo por vencimiento y avisos. La nueva temporada arranca con saldo cero. |
| 15 | Transferencias por carnet o número con destinatario, confirmación, límites y conservación del vencimiento. La Beta 0.15.45 incorpora [alias voluntario, revisión de lotes, plazos y aceptación desde otra cuenta](produccion.md#transferencias-de-puntos) después de este informe. |
| 16 | Tarifas propias, ubicaciones, eventos, puntos, efectivo, tarjeta simulada y cobro mixto. |
| 17 | Invitado sin cuota, recarga, QR digital, ticket imprimible, contacto y vinculación. La tienda web está disponible con TPV simulado en la demo. |
| 18 | Roles acumulables, permisos específicos, fondo, arqueo, descuadres y devoluciones. En la versión de este informe el arqueo de barra excluía recargas y cuotas. La Beta 0.15.36 añade el [arqueo integrado opcional](produccion.md#arqueo-integrado) después de este informe. |
| 19 | Disponibilidad, vacantes, relevos, horarios, permisos por turno, avisos internos y exportación de horas. |
| 20 | Servidor local para varios puestos, HTTPS opcional y cola de canjes. No se replican bases entre una nube y otra instalación. |
| 21 | Catálogo, unidades, recetas, costes, lotes, existencias por punto de venta, traslados, recuentos, caducidad y mermas. |
| 22 | Proveedores, pedidos, albaranes, documentos, precios, previsión y liquidación. Apple Vision leyó una factura sintética. El operador revisa el resultado. La Beta 0.15.40 incorpora [entregas parciales, devoluciones por lote y reintegros](produccion.md#compras-y-devoluciones-a-proveedores) con posterioridad a este informe. La Beta 0.15.43 añade [lectura por página y revisión de campos en Linux](produccion.md#lectura-local-de-facturas-y-albaranes). |
| 23 | Diario simplificado y por partida doble, presupuestos, patrocinios, reembolsos, cierres e informes. Sin presentación fiscal. La Beta 0.15.41 separa la [aprobación del registro de los pagos](produccion.md#reembolsos-de-gastos) después de este informe. |
| 24 | Buzón interno, preferencias, avisos con la web abierta, campañas, segmentación y cola. En esta validación, los canales externos dependían de un relé. Versiones posteriores añaden conectores directos. La Beta 0.15.42 incorpora la [vista previa de destinatarios y el informe de alcance](produccion.md#alcance-de-los-comunicados). |
| 25 | Color, imagen o SVG, previsualización, iconos, nombres de menú y manifiesto por entidad. Pendientes dominio propio, editor completo de diseño y personalización de todos los documentos. |
| 26 | Menús y títulos en castellano, valenciano e inglés, preferencia personal y etiquetas por cábila. Las Betas 0.15.21 y 0.15.22 amplían el catálogo de la interfaz, el acceso y la compra sin cuenta, con [idiomas por cábila](produccion.md#idiomas-y-textos). |
| 27 | QR fijo o temporal, foto, PIN, impresión, bloqueo y reemisión. Se ensayó la firma de Apple y Google con material de prueba. Faltan emisores y dispositivos reales. |
| 28 | Lectores como teclado, formatos de 58 y 80 mm y agente Rust para ESC/POS, cajón y visor. Se probaron bytes de salida. Faltan equipos concretos y datáfonos. |
| 29 | Comandas por zona y número, notas, alérgenos, preparación, estados y pantalla de recogida. La Beta 0.15.44 añade [correcciones confirmadas por zona, historial y seguimiento de recogida](produccion.md#comandas-y-recogida). |
| 30 | Carta, pedidos de socio e invitado vinculado, QR de mesa, entrega, seguimiento y capacidad. El cobro de tarjeta es simulado. |
| 31 | Entradas, invitación, anticipada, horarios, cuota, aforo, salida, reentrada y protección contra reutilización. La Beta 0.15.39 incorpora [reservas y cobros por TPV](produccion.md#entradas-por-tpv) después de este informe. |
| 32 | Borrador interno por cábila con unidad de licencia, número de socios, importes, descuentos y comisiones. No genera cobros por Filà. |
| 33 | Contraseña, segundo factor, recuperación, passkeys, PIN, inactividad, cierre y registro. Faltan Google, Apple y enlaces de acceso por correo. Las llaves requieren navegador y dispositivo compatibles. |
| 34 | Campos privados o compartidos, PDF cifrado, consentimiento, declaración nominal del titular, caducidad, exportación y supresión de esos campos. La Beta 0.15.29 incorpora [confirmación con llave y exportación ampliada](produccion.md#autorizaciones-y-privacidad) después de este informe. La Beta 0.15.35 incorpora [solicitudes por categorías y respuesta al titular](produccion.md#solicitudes-de-supresión). Quedan fuera el borrado automático de la cuenta y todo su historial, la firma certificada y una revisión de cumplimiento. |
| 35 | Diseño adaptable, manifiesto, modos claro y oscuro y vistas por función. Hace falta red para arrancar desde cero. |
| 36 | Marca Filà. Sin estudio de disponibilidad de marcas o dominios. |
| 37 | Gestión central de cábilas y módulos, diagnóstico autorizado y auditado, totales, sesiones, errores, avisos, copias y restauración en otro archivo SQLite. La Beta 0.15.30 añade [tareas programadas y diagnóstico opcional de colas](produccion.md#estado-de-servicios-y-soporte) después de este informe. |
| 38 | Datos, API, interfaz, pruebas y documentación por fase, con historial Git. |
| 39 | Instaladores para Linux x86-64 y Mac Apple Silicon. SQLite y pruebas con PostgreSQL 17. Configuración de Compose validada. Se ensayó el instalador dentro de contenedores Linux, sin desplegar la pila de Compose. Preparación de carga S3 en seco, sin conectar ningún depósito. Sin despliegue automático a producción. |
| 40 | Bloqueo, riesgo limitado o reserva exclusiva con conciliación. Solo socios adultos con QR fijo sin PIN y artículos sin alcohol en una pantalla abierta. Las incidencias requieren revisión. |
| 41 | Conversión fija o proporcional, restricciones de mezcla y redondeo por categoría o producto. |
| 42 | Restricciones de recarga y consumo con cuota pendiente y tarifa alternativa de invitado. El saldo de cuota permanece bloqueado. |
| 43 | Confirmación por método, envío o espera para domiciliación y justificación manual. Los estados bancarios se ensayan sin conexión al banco. |
| 44 | Bloqueo o verificación de edad de invitados en caja o en cada venta con registro del resultado. No se almacena el DNI para esta comprobación. |
| 45 | Demo independiente con datos sintéticos, piloto vacío, claves separadas y regeneración protegida desde el código. Los accesos dependen de cuentas y roles. |

Consulta la [guía local](guia-local.md) para probar la aplicación y las [instrucciones de distribución](distribucion.md) para repetir las comprobaciones.
