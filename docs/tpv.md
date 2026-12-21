# Entorno de desarrollo de cuotas con Redsys, Bizum y Stripe Checkout

Para el servidor de producción consulta las guías de [cuotas](produccion.md#tpv-de-cuotas), [recargas](produccion.md#recargas-por-tpv) y [pedidos de barra](produccion.md#pedidos-por-tpv). Las instrucciones siguientes son específicas del entorno de desarrollo.

El administrador de cada cábila puede elegir en la demo entre el simulador local, Redsys y Stripe Checkout. Se admite un terminal de **pruebas** activo por cábila. El adaptador solo afecta a las cuotas. Los cobros de barra, las compras de invitados y las recargas siguen en simulación. El piloto vacío mantiene el TPV desactivado. No se factura el uso de Filà.

## Tarjeta y Bizum con Redsys

1. En **Cobros y banco → Recibos → TPV de cuotas** introduce el código de comercio, terminal y clave de firma de un comercio de pruebas. Para ofrecer [Bizum](https://pagosonline.redsys.es/desarrolladores-inicio/documentacion-operativa/operativa-bizum/), verifica que esa opción esté habilitada en el terminal. No utilices claves ni tarjetas de producción.
2. El origen HTTPS debe incluir solo el esquema, el dominio y, en su caso, el puerto. La URL de notificación se construye con el origen y la ruta `/api/payments/redsys/{callback}`. El último componente es un UUID aleatorio distinto por pedido. En un entorno preparado para ello, el proxy del operador debe pasar al servidor Rust únicamente las solicitudes POST de esa ruta y conservar cuerpo, tipo de contenido y segmento final. No publiques los servicios completos ni la consola de administración. El instalador local y el proxy de la red privada no proporcionan un acceso desde Internet.
3. En **Registrar cobro** elige TPV y tarjeta o Bizum. **Preparar pago** reserva el importe pendiente. **Abrir TPV de pruebas** envía los tres campos firmados mediante el navegador a la [pasarela de pruebas por redirección](https://pagosonline.redsys.es/desarrolladores-inicio/documentacion-tipos-de-integracion/desarrolladores-redireccion/). Filà no pide el número de tarjeta, el código de seguridad ni el teléfono de Bizum.
4. Vuelve a Filà y actualiza la lista de pedidos. **Retomar pago** recupera el mismo pedido del usuario por su clave de solicitud mientras el terminal de emisión siga activo. Desactivar o cambiar el terminal impide reabrir pedidos antiguos desde la interfaz, aunque Filà conserva la versión necesaria para verificar sus respuestas.
5. Con la regla de confirmación inmediata, solo la autorización válida del servidor puede completar el recibo. Con la regla manual, la administración debe confirmar además el pago autorizado desde el recibo. En ambos casos los puntos de cuota dependen del pago completo.

## Registro y conciliación de Redsys

La migración 0021 añade `payment_terminal` y `payment_order`. Cada configuración es independiente y se cifra con la clave local de Filà. El pedido vincula esa versión, la cábila, la temporada, el recibo, el iniciador, el canal y el identificador de reintento. Los resúmenes para socios omiten la clave, el código de comercio, el terminal y el origen de notificaciones. El pedido contiene el canal solicitado. La autorización se comprueba por pedido y comercio, no acredita por sí sola el instrumento que utilizó el cliente.

La ruta de notificación usa el formulario del proveedor, admite hasta 32 KiB y no depende de la sesión de un usuario. Verifica la [firma HMAC_SHA512_V2](https://pagosonline.redsys.es/desarrolladores-inicio/documentacion-operativa/firmar-una-operacion/) sobre los parámetros recibidos y comprueba pedido, comercio, terminal, tipo de operación, importe en céntimos y moneda EUR. La vuelta del navegador no cambia ningún saldo. Un cambio de configuración de la cábila no reemplaza la clave de un pedido anterior.

| Situación | Qué hace Filà |
|---|---|
| Firma incorrecta u otro pedido, importe o comercio | Rechaza la notificación sin tocar la cuota. |
| Sin respuesta o estados 9997, 9998 y 9999 | Mantiene el importe reservado. Consulta el estado en el terminal antes de anular. |
| Autorización para operación 0, respuesta 0000 a 0099 | Autoriza el pedido. Confirma la cuota o deja el recibo en espera de revisión según la regla guardada. |
| Denegación | Anula el recibo pendiente y deja el importe disponible para un nuevo intento. |
| Notificaciones simultáneas o repetidas con la misma decisión | Aplica el cambio una sola vez. |
| Autorización tras anular o decisiones contradictorias | Marca la incidencia para revisión y conserva el saldo previo. Contrasta el pedido con el proveedor antes de regularizar el recibo. |
| Cábila suspendida | Devuelve un error temporal. Es necesario comprobar las notificaciones pendientes al reactivarla. |

Los [códigos de respuesta de Redsys](https://pagosonline.redsys.es/desarrolladores-inicio/integrate-con-nosotros/parametros-de-entrada-y-salida/) distinguen autorizaciones y operaciones en curso. El adaptador admite pagos de prueba en euros, tipo 0. Las devoluciones del panel solo registran una compensación local. No envían una orden al proveedor.

## Tarjeta con Stripe Checkout

1. En **TPV de cuotas** elige Stripe Checkout e indica un origen HTTPS. Cada formulario genera una dirección de notificación nueva. Antes de guardar, registra esa URL en el entorno de pruebas de Stripe y selecciona los cuatro eventos de la tabla. Introduce el secreto de firma del destino y una clave de API de pruebas con permiso de creación de sesiones. El adaptador solo acepta prefijos `rk_test_` o `sk_test_`. Las dos claves se cifran al guardar. Si el terminal cambia, conserva el anterior destino mientras queden pedidos abiertos.
2. En **Registrar cobro** prepara el pedido. La cuota queda reservada localmente. **Obtener enlace de prueba** inicia una [sesión de Checkout](https://docs.stripe.com/api/checkout/sessions/create). Solo puede solicitarla el iniciador con acceso vigente. Se usan el concepto genérico, una referencia de pedido, el importe en céntimos de euro, tarjeta y las direcciones de retorno. Filà omite los datos personales del socio.
3. **Abrir Stripe de pruebas** lleva al formulario alojado por el proveedor. Los retornos por éxito y cancelación abren el mismo origen y no confirman ningún pago. El proxy del operador debe pasar al servidor Rust únicamente el POST para `/api/payments/stripe/{terminal}` con el cuerpo intacto y la cabecera `Stripe-Signature`. La interfaz local no proporciona ese acceso desde Internet.
4. Si hay un corte, retoma el pedido. Filà guarda el enlace cifrado con su fecha de caducidad y utiliza una [clave de idempotencia](https://docs.stripe.com/api/idempotent_requests) por pedido. Si falta el enlace, solo intenta crearlo durante las primeras 23 horas desde la reserva. Si ha caducado o faltan avisos, contrasta el estado en el comercio antes de anular. El reloj local por sí solo no libera la reserva.

| [Aviso de Stripe](https://docs.stripe.com/api/events/types) | Efecto |
|---|---|
| `checkout.session.completed` | Con estado completo y pago `paid`, autoriza. Con pago `unpaid`, espera. |
| `checkout.session.async_payment_succeeded` | Autoriza si la sesión está completa y pagada. |
| `checkout.session.async_payment_failed` | Libera la reserva de la sesión completa sin pago. |
| `checkout.session.expired` | Libera la reserva de la sesión caducada sin pago. |

La migración 0022 vincula la sesión al pedido. La ruta limita el cuerpo a 128 KiB y verifica la [firma del aviso](https://docs.stripe.com/webhooks) y su antigüedad con un margen de cinco minutos. Comprueba el entorno de pruebas, el terminal, la sesión, la referencia, la modalidad de pago, el importe y la moneda. Registra el identificador de los eventos que cambian el estado y omite el cuerpo. Los [pagos pendientes](https://docs.stripe.com/checkout/fulfillment) no conceden puntos. Se aplican las mismas reglas de confirmación, revisión tardía y devoluciones locales que en Redsys.

## Verificación y límites

- `cargo test --locked redsys` incluye el ejemplo público de firma de Redsys. Los datos del ejemplo proceden de su documentación y no corresponden a credenciales de una cábila.
- `cargo test --locked --test access billing::checkout` prueba la reserva, la aprobación manual, la simultaneidad, el rechazo, el aviso tardío, la rotación de claves, los permisos, el aislamiento de la demo y la protección frente a la doble acreditación.
- La [prueba del instalador](../packaging/macos/checkout.py) configura un comercio ficticio en un perfil temporal, verifica la firma por separado y entrega las notificaciones al servidor local. Ninguna prueba automática envía formularios a Redsys.

Quedan por validar la entrega HTTPS del proveedor, sus reintentos, los métodos habilitados y el resultado en el panel del comercio. No se ha configurado un comercio externo. Una respuesta simulada en local no certifica el circuito bancario. Las pruebas de Stripe usaron un transporte ficticio y avisos firmados localmente. El ensayo del instalador reservó 83 € con el terminal de prueba y recuperó el pedido sin enviar datos al proveedor.
