# Cobros y conciliación bancaria en Filà

[Despliegue en Linux](linux.md) · [Configurar el TPV de cuotas](produccion.md)

En **Cobros y banco** la administración prepara remesas de adeudos, registra su presentación e importa extractos e informes. La firma de la remesa se realiza en la banca electrónica. Descarga los ficheros de una fuente de confianza y comprueba su procedencia antes de importarlos.

## Dos formas de domiciliar cuotas

- **Por remesa**. La cábila conserva el justificante del mandato, prepara el XML de los recibos y lo presenta en la banca electrónica. Puede usar la Norma 43 y los informes XML para conciliar.
- **Por Internet**. Con [SEPA en Stripe Checkout](produccion.md#domiciliación-sepa-con-stripe), cada socio adulto autoriza el importe de su cuota o plazo. Stripe recoge el mandato y comunica el resultado a Filà. El recibo queda excluido de las remesas, los reintentos de tesorería y la conciliación por extracto. Para revisar una liquidación agrupada de Stripe, utiliza el desglose de operaciones del comercio.

## Caja Rural y Ruralvía

Filà identifica por IBAN las 30 cajas del [directorio del Grupo Caja Rural](https://www.grupocajarural.es/es/banca-proximidad) mediante los [códigos de entidad del Banco de España](https://www.bde.es/f/webbde/EYC/billemone/ficheros/es/relacion_adheridas.pdf). Por ejemplo, **3005** identifica a Caja Rural Central, **3008** a Caja Rural de Navarra, **3159** a Caixa Popular y **3187** a Caja Rural del Sur. La ayuda de Ruralvía depende de la cuenta de cobro de la cábila. Un socio puede domiciliar su cuota desde otra entidad.

### 1. Registrar cuenta y mandatos

En **Domiciliaciones → Añadir cuenta** introduce el alias, titular, IBAN e identificador de acreedor SEPA. Comprueba el nombre de la caja propuesto. Filà muestra a administración el código de entidad y las cuatro últimas cifras de la cuenta guardada. Elige la modalidad de apunte del contrato. Si el banco decide la agrupación, elige la opción del convenio.

Registra los mandatos firmados y conserva los originales. Solicita a tu caja la emisión de adeudos SEPA Core recurrentes, la versión XML que acepta, el plazo de presentación, los formatos de devolución y la disponibilidad de Norma 43. En **Recibos → Reglas** elige la confirmación bancaria para esperar al abono antes de aplicar el cobro.

#### Revisar un mandato recurrente

Para recibir el documento en Filà, sigue el [procedimiento de entrega y revisión](produccion.md#mandatos-sepa-en-pdf). La [guía de mandatos de SEPA España](https://www.sepaesp.es/sepa/es/faqs/elmandato/) detalla la información de la orden de domiciliación. Revisa estos puntos en el PDF firmado antes de activarlo.

- La orden corresponde a **SEPA Core recurrente**. El acreedor y su identificador coinciden con la cuenta de cobro y la referencia es la misma que en Filà.
- El titular de la cuenta de cargo está identificado con su nombre y domicilio. Verifica el IBAN, el BIC cuando proceda, la fecha y la firma de la persona autorizada.
- Confirma con la entidad qué método de firma admite y qué original necesitas custodiar. Consulta las [aclaraciones del Consejo Europeo de Pagos sobre mandatos electrónicos](https://www.europeanpaymentscouncil.eu/sites/default/files/kb/file/2025-10/EPC132-17%20v5.0%20Clarification%20Paper%20SDD%20Core%20and%20SDD%20B2B%20scheme%20rulebooks.pdf#page=16) para la prueba de la autorización.
- Examina las descargas en un entorno seguro. Filà limita el tamaño y revisa el comienzo y el final del fichero. El contenido y la firma requieren revisión externa.

Una solicitud pendiente queda fuera de las remesas. El mandato activado mediante entrega en PDF solo sirve para la cuenta de cobro elegida. Los mandatos registrados con justificante externo conservan su funcionamiento anterior. El cobro individual por Stripe sigue su propio procedimiento.

### 2. Presentar una remesa de recibos

1. En Filà pulsa **Preparar remesa**, elige la cuenta y la fecha y marca los recibos pendientes. Descarga y protege el XML `pain.008.001.08` generado. Contiene datos bancarios.
2. En Ruralvía Empresas busca **Cobros y pagos → Cobros → Remesas de recibos (N19)** y elige enviar un fichero ya creado. Adjunta el XML y utiliza su referencia `FILA-…` en la descripción. Consulta el [manual de remesas N19 de Ruralvía](https://cajarural.ruralvia.com/sites/default/files/campanas/2023/044-cierre-web-clasica/gestion-ficheros/fichero-19.pdf).
3. Revisa cuenta, número de recibos, importe total y fecha. Completa las firmas requeridas y conserva el justificante. Si se interrumpe el proceso, consulta las remesas enviadas antes de repetirlo.
4. En Filà elige **Registrar presentación** e introduce la referencia del justificante. La aplicación guarda la referencia cifrada y evita reutilizarla en otra remesa de la misma cuenta y temporada. La regla de confirmación al envío puede aplicar el importe en ese momento.

### 3. Conciliar con el extracto

Descarga el [extracto normalizado de Ruralvía en Norma 43](https://cajarural.ruralvia.com/sites/default/files/2019-09/Pestaxa_de_ficheros_31-03-2011.pdf) para la cuenta y el periodo. En **Banco y XML → Importar Norma 43** selecciona la cuenta enmascarada y adjunta el archivo original. Si cualquier cabecera pertenece a otra cuenta, se rechaza el fichero completo. Para un extracto conjunto elige **Multicuenta** y registra antes todas las cuentas de los movimientos en la misma cábila.

Revisa los abonos, comisiones y devoluciones por separado. Si falta una referencia inequívoca, contrasta el desglose con Ruralvía. La carga de un extracto se realiza por fichero. Filà no solicita credenciales personales de banca electrónica ni inicia sesión en Ruralvía.

### Tarjeta y Bizum

Consulta con tu caja las condiciones de su [TPV virtual](https://www.ruralcentral.es/autonomos/tpv-virtual). Si el contrato incluye Redsys por redirección, sigue la [configuración de cuotas](produccion.md#tpv-de-cuotas). Activa Bizum únicamente si está habilitado para ese comercio.

## Recepción automática de Norma 43

Si tu banco o proveedor deposita extractos en una carpeta privada del servidor, Filà puede incorporarlos por cuenta y temporada. Por ejemplo, [Ibercaja describe la descarga de N43 mediante Editran y otros canales](https://www.ibercaja.es/empresas/banca-digital-empresas/servicios/sistemas-comunicaciones-empresas/). El [formato publicado por Bankinter](https://docs.bankinter.com/stf/plataformas/empresas/gestion/ficheros/formatos_fichero/norma_43_castellano.pdf) contempla el acuerdo de intercambio entre entidad y cliente. Confirma la disponibilidad y el canal de entrega con tu entidad.

El banco o el programa de intercambio realiza la descarga y deposita el fichero. Filà se ocupa de la recepción local. Para Caja Rural, la descarga desde Ruralvía sigue disponible con la importación manual. La recepción por carpeta depende del servicio contratado. La entidad y sus personas autorizadas conservan el acceso a la banca electrónica, la firma de las remesas y la orden de transferencias.

### Configurar la entrega en Linux

1. **Operador del servidor.** Prepara una carpeta independiente y accesible en lectura para el servicio. Este ejemplo usa una cuenta existente llamada `entrega` para el programa que deposita los extractos. Sustitúyela por la cuenta de tu proveedor. Reserva al grupo `fila` el acceso de lectura.

   ```sh
   sudo install -d -o root -g fila -m 0750 /srv/fila-n43
   ```

   Añade `FILA_N43_DIR=/srv/fila-n43` al archivo privado `/etc/fila/fila.env` y reinicia el servicio con `sudo systemctl restart fila.service`. Elige una ruta absoluta sin enlaces simbólicos. Mantén esta carpeta fuera de la raíz web.

2. **Administración de la cábila.** En **Cobros y banco → Banco y XML → Recepción automática de Norma 43**, elige la cuenta y pulsa **Configurar recepción**. Para empezar, selecciona **Solo importar**, indica el motivo y guarda. Comunica al operador el **Identificador de carpeta** que aparece en el panel. El identificador se genera en Filà. El navegador no elige la ruta del servidor.

3. **Operador del servidor.** Sustituye el valor de ejemplo por el identificador de esa cuenta. Configura al proveedor para que deposite en ese directorio únicamente los extractos en euros de la cuenta seleccionada. Dale acceso al directorio de entrega mediante el mecanismo local acordado con el proveedor. En este ejemplo, `entrega` debe poder atravesar el directorio padre mediante un permiso de ejecución específico.

   ```sh
   canal=00000000-0000-4000-8000-000000000000
   sudo setfacl -m u:entrega:--x /srv/fila-n43
   sudo install -d -o entrega -g fila -m 2750 "/srv/fila-n43/$canal"
   ```

   El ejemplo usa [`setfacl`](https://man7.org/linux/man-pages/man1/setfacl.1.html) y requiere la herramienta de ACL del sistema. Con el [bit de grupo heredado](https://man7.org/linux/man-pages/man7/inode.7.html), los archivos creados en la subcarpeta pueden conservar el grupo `fila`. El agente de entrega debe publicar ficheros completos con permisos `0640`. Usa un nombre temporal con sufijo `.part` y renómbralo a un nombre único acabado en `.n43` dentro del mismo directorio al finalizar. Filà ignora los archivos temporales. Descarta los enlaces, los ficheros sin contenido o mayores de 1 MiB y los accesibles para otros usuarios fuera del grupo.

4. **Administración de la cábila.** Consulta **Última consulta** e **Historial de recepción**. El proceso se repite aproximadamente cada minuto. **Recibir ahora** ejecuta una recepción con la modalidad ya autorizada. Puede modificar los recibos si se ha activado la conciliación. Se procesan hasta ocho ficheros nuevos por cuenta y ciclo.

### Qué se aplica automáticamente

| Modalidad | Tratamiento |
|---|---|
| Desactivada | Se conservan el historial y los apuntes previos. Se detiene la entrada de extractos. |
| Solo importar | Los movimientos nuevos quedan pendientes de conciliación. Los recibos y los puntos conservan su estado. |
| Importar y conciliar abonos exactos | Exige autorización de administración. Solo vincula abonos individuales de una remesa presentada con justificante, cuenta, referencia, día de cobro e importe coincidentes. Respeta las reglas de confirmación y espera de cada recibo. |

Cada cambio de modalidad requiere preparar una carpeta nueva. Deja de enviar ficheros a la anterior. Al cambiar de temporada, autoriza la cuenta en la nueva y conserva los históricos por separado. Los movimientos ya importados con la modalidad de revisión manual siguen pendientes hasta que se concilien.

- Un extracto con otra cuenta, una fecha de apunte futura o fuera de la temporada, totales incorrectos o datos incompatibles se rechaza completo. Corrige el origen y deposita el fichero de nuevo con otro nombre.
- Los cargos, comisiones, devoluciones, abonos de remesa agrupados y referencias ambiguas se revisan manualmente. El envío automático de ficheros no cambia la revisión obligatoria de los XML.
- El historial identifica cada fichero leído por su SHA-256. Para contrastarlo con el original, usa `sha256sum nombre.n43`. La cifra **Para revisar** corresponde a las entradas nuevas que quedaron pendientes al recibir ese fichero.
- Filà deja los originales en la carpeta. El responsable del servidor debe archivarlos de forma protegida después de revisar el historial y aplicar su política de conservación. Mantén menos de mil entradas en cada carpeta. Si la carpeta se llena o llega un archivo con permisos incorrectos, el panel muestra la incidencia.
- Si se interrumpe el proceso, la siguiente consulta retoma la recepción. El historial y los apuntes se guardan en la misma transacción por fichero. La repetición de un fichero aceptado o de un movimiento del mismo extracto mantiene los pagos anteriores.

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

## Otras entidades

El nombre sugerido según el IBAN es orientativo. La versión de los ficheros, los plazos, los servicios disponibles y las referencias de cada movimiento dependen del contrato con la entidad.

| Entidad | Canales documentados | Primera comprobación con la entidad |
|---|---|---|
| [CaixaBank · 2100](https://www.caixabank.es/empresa/transferenciaficheros/recepcionficheros_es.html) | Adeudos SEPA XML y Cuaderno 43 con códigos propios | Consultar la referencia de la remesa en el apunte. |
| [BBVA · 0182](https://www.bbva.es/empresas/banca-online/cobros.html) | Remesas CORE e información de impagados | Pedir el formato descargable de los rechazos y devoluciones. |
| [Santander · 0049](https://www.bancosantander.es/empresas/banca-online/envio-remesas/) | Gestión, validación, envío y recepción de remesas | Revisar el resultado del validador del banco antes de firmar. |
| [Sabadell · 0081](https://www.bancsabadell.com/bsnacional/es/empresas/cobros-y-pagos/gestion-de-ficheros/) | Ficheros de cobro y códigos propios de Norma 43 | Contrastar abono agrupado, devolución y comisión. |
| [Bankinter · 0128](https://www.bankinter.com/empresas/gestion-ficheros) | Adeudos y gestión de ficheros, con [especificación de Norma 43](https://docs.bankinter.com/stf/plataformas/empresas/gestion/ficheros/formatos_fichero/norma_43_castellano.pdf) | Revisar los conceptos complementarios y la referencia de los recibos. |
| [Unicaja · 2103](https://www.unicajabanco.es/es/pymes-y-autonomos/tesoreria/gestion-de-cobros/adeudos-directos-sepa) | Adeudo CORE en formato XML | Confirmar versión de XML, forma de abono y respuesta de impagados. |
| [Cajamar · 3058](https://www.cajamar.es/es/empresas/productos-y-servicios/cobros-y-pagos/gestion-de-remesas/genesis/) | Herramientas de remesas, SEPA XML y Norma 43 | Verificar el canal de descarga y la conservación de referencias. |
