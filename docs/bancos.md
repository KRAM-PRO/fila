# Cobros y conciliación bancaria en Filà

En **Cobros y banco** la administración prepara remesas de prueba, importa extractos y revisa respuestas del banco. Esta versión trabaja con ficheros locales y datos ficticios. El envío es simulado. No tiene acceso a la banca electrónica, no autentica el origen de un informe y no mueve dinero. Consulta el [recorrido de prueba](guia-local.md#cobros-y-banco).

## Qué formato elegir

| Operación | Formato admitido | Comportamiento |
|---|---|---|
| Preparar una remesa | SEPA CORE recurrente en euros, `pain.008.001.08` | La cuenta puede pedir apuntes individuales, un apunte agrupado o dejar la preferencia al convenio. Filà envía esa indicación al XML con `BtchBookg` a falso, verdadero u omitido, respectivamente. |
| Conciliar un extracto español | Norma 43 en euros, UTF-8 o Windows-1252 | Comprueba los saldos y totales de cada cuenta. El modo automático solo asocia referencias individuales únicas por el importe exacto. Los abonos agrupados requieren revisión expresa. |
| Revisar rechazos y devoluciones | `pain.002.001.10` | Procesa detalle de rechazos RJCT y devoluciones del perfil español DA con referencia, importe, moneda y motivo. Revisa los totales del DA. Una aceptación técnica no confirma ningún cobro. |
| Revisar un extracto o aviso contable | `camt.053.001.02`, `.06`, `.08` y `camt.054.001.02`, `.08` | Exige cuenta coincidente, apunte contabilizado BOOK, fecha, referencia de apunte del banco, euros y detalle con referencias Filà e importes que cuadren. Un cargo debe incluir motivo de devolución. |

La [guía de adeudos de AEB, CECA y UNACC](https://aebanca.es/wp-content/uploads/2026/03/Folleto.-Ordenes-en-formato-ISO-20022-para-emision-de-adeudos-directos-SEPA-Esquema-basico-version-octubre-2025.pdf) describe las opciones de agrupación y los avisos de rechazo y devolución en sus anexos 3 y 4. La aplicación implementa un subconjunto conservador. El XML debe estar en UTF-8, sin DTD, tener como máximo 1 MiB y hasta 500 recibos identificados. Los avisos agregados sin detalle suficiente, los retrocesos, las comisiones incluidas en el total y los abonos parciales precisan revisión. Los movimientos pendientes o ajenos a Filà se omiten.

## Cómo se protege el saldo

- Un apunte de 100 € puede liquidar dos recibos de 40 y 60 € únicamente si se identifica el desglose. Para Norma 43 debe aparecer la referencia completa de una sola remesa enviada junto con su cuenta, fecha de cobro e importe exactos. La pantalla muestra todas las familias antes de aplicar el abono. Si hay dos candidatos o un recibo ya abonado en otro apunte, la operación queda bloqueada.
- La vista previa XML ejecuta las mismas comprobaciones que la confirmación y revierte la transacción. La segunda petición incluye el fichero original, el motivo administrativo y una autorización válida diez minutos vinculada al contenido, sesión, cábila, cuenta, temporada, revisión y operaciones. Un cambio exige volver a revisar.
- Filà comprueba la referencia del recibo, cuenta de la remesa enviada, moneda e importe. Si el informe incluye mandato o cuenta deudora, los contrasta con los datos que se guardaron al generar la remesa. La cabecera DA puede recoger varias remesas. El recibo determina la familia afectada.
- El alta de las vinculaciones y los cambios de cuota y puntos forman una única transacción. Se respeta el periodo de espera. Un recibo pendiente rechazado se anula y una devolución de un recibo ya confirmado genera la compensación correspondiente. Una incidencia ya aplicada no descuenta dos veces al llegar el cargo. Los vínculos son únicos por recibo y signo. Dos extractos incompatibles del mismo apunte se detienen para revisión.
- El administrador puede desplegar los recibos de un apunte y consultar el motivo comunicado por el banco. Se conservan el movimiento, las vinculaciones y la auditoría. El XML de respuesta no se almacena como fichero. La remesa emitida sí se conserva cifrada y su descarga contiene datos de cuenta.

## Pruebas y alcance por entidad

Se probaron siete cuentas ficticias basadas en los [códigos de entidad publicados por el Banco de España](https://www.bde.es/f/webbde/EYC/billemone/ficheros/es/relacion_adheridas.pdf). El formulario reconoce esos códigos como ayuda y permite registrar otras entidades españolas. Las remesas de prueba pasaron la comprobación estructural de `pain.008.001.08`. Un extracto de siete cuentas dio siete coincidencias y al repetirlo se omitieron las siete. En otro ensayo los dos recibos agrupados se confirmaron juntos tras la revisión. Los ejemplos de [pruebas de integración](../api/tests/access/multibank.rs) son sintéticos. La [prueba del instalador](../packaging/macos/bank_files.py) reproduce el ejercicio con las siete cuentas y devuelve una sola cuota de la remesa. Ningún banco ha certificado estos ensayos.

| Entidad | Canales documentados | Primera comprobación con la entidad |
|---|---|---|
| [CaixaBank · 2100](https://www.caixabank.es/empresa/transferenciaficheros/recepcionficheros_es.html) | Adeudos SEPA XML y Cuaderno 43 con códigos propios | Consultar la referencia de la remesa en el apunte. |
| [BBVA · 0182](https://www.bbva.es/empresas/banca-online/cobros.html) | Remesas CORE e información de impagados | Pedir el formato descargable de los rechazos y devoluciones. |
| [Santander · 0049](https://www.bancosantander.es/empresas/banca-online/envio-remesas/) | Gestión, validación, envío y recepción de remesas | Probar el validador del banco con una remesa ficticia autorizada. |
| [Sabadell · 0081](https://www.bancsabadell.com/bsnacional/es/empresas/cobros-y-pagos/gestion-de-ficheros/) | Ficheros de cobro y códigos propios de Norma 43 | Contrastar abono agrupado, devolución y comisión. |
| [Bankinter · 0128](https://www.bankinter.com/empresas/gestion-ficheros) | Adeudos y gestión de ficheros, con [especificación de Norma 43](https://docs.bankinter.com/stf/plataformas/empresas/gestion/ficheros/formatos_fichero/norma_43_castellano.pdf) | Revisar los conceptos complementarios y la referencia de los recibos. |
| [Unicaja · 2103](https://www.unicajabanco.es/es/pymes-y-autonomos/tesoreria/gestion-de-cobros/adeudos-directos-sepa) | Adeudo CORE en formato XML | Confirmar versión de XML, forma de abono y respuesta de impagados. |
| [Cajamar · 3058](https://www.cajamar.es/es/empresas/productos-y-servicios/cobros-y-pagos/gestion-de-remesas/genesis/) | Herramientas de remesas, SEPA XML y Norma 43 | Verificar el canal de descarga y la conservación de referencias. |

Antes de una prueba con una cábila conviene contrastar un fichero anonimizado de su contrato en cada sentido. La disponibilidad de cada formato y la convención de referencias dependen de la entidad y el canal. Hay un [TPV de pruebas para cuotas con Redsys, Bizum o Stripe Checkout](tpv.md). La lectura automática de cuentas requiere un conector independiente con sus propias credenciales y autorizaciones.
