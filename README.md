# Filà

Aplicación de gestión para cábilas y comparsas. Primera versión local de demostración con Rust, Axum, SQLx, SQLite, Next.js y TypeScript.

**Solo para datos ficticios.** Las vistas de administración, carnet y barra se pueden cambiar sin autenticación. La aplicación escucha en la dirección local de este equipo. Los registros de efectivo, TPV y domiciliación simulan pagos confirmados. No se conectan con bancos.

## Abrir la demo en Orca

Si los terminales de Filà están activos, abre [el panel local](http://127.0.0.1:3275). El servidor de la API tiene un [indicador de estado](http://127.0.0.1:4275/api/health).

Para arrancar de nuevo, abre un terminal de Orca en la raíz del proyecto y ejecuta lo siguiente.

```sh
./scripts/demo.sh
```

También puedes utilizar dos terminales, uno con `./scripts/demo.sh api` y otro con `./scripts/demo.sh web`. Para detener los servicios pulsa Ctrl+C en los terminales correspondientes.

Este Mac tiene una instalación de Rust aislada para el proyecto. Si trasladas el repositorio a otro equipo, instala Rust estable con Cargo y Node.js con npm. El script instala las dependencias de la web si faltan. La primera compilación requiere acceso a los registros de paquetes.

## Recorrido de prueba

1. En **Resumen** elige la cábila y la temporada. Las dos temporadas anteriores se pueden consultar. Una familia de tres integrantes cuenta como tres socios y una cuota.
2. En **Socios y cuotas** abre **Alta de socio**. Añade un segundo integrante para crear una familia. Prueba con 300 € y 150 puntos.
3. Pulsa **Cobrar**. Registra 100 € y consulta el carnet pulsando el nombre del socio. Verás los puntos bloqueados. Completa los 200 € restantes para habilitarlos.
4. En **Mi carnet** cambia de integrante. Comprueba el saldo común y el QR propio de cada persona. Copia el código para la barra.
5. En **Terminal de barra** añade un producto y pega el código. También puedes usar un carnet de prueba. El botón de cámara solicita permiso únicamente al pulsarlo. Una compra de alcohol se bloquea para un menor.
6. Comprueba en **Movimientos**, **Productos** y **Mi carnet** el registro de la venta, el stock y el saldo. Si abres más de una pestaña, actualiza la otra para consultar los cambios.
7. En **Configuración** cambia el color, el emblema, el periodo de cobro y los métodos activos. El color y el emblema pertenecen a la cábila. El periodo y los métodos pertenecen a una temporada.

La primera familia de La Lluna incluye a Marina, Pau e Irene. En una demo recién generada ha pagado 200 € de 300 €. En la copia local utilizada para probar esta entrega se añadieron 25 € en efectivo, 75 € por TPV y una consumición de 1 punto. Su saldo final es de 149 puntos.

## Personalizar la identidad

En **Configuración → Identidad visual**, arrastra un archivo o pulsa la zona de carga. El editor permite comparar el carnet, el icono de la aplicación y la pestaña del navegador antes de confirmar. Puedes probar con el [escudo SVG de La Lluna](web/public/ejemplos/la-lluna.svg). Para recuperar el estado anterior a la edición pulsa **Deshacer**. Para retirar una imagen guardada, selecciona un icono de la galería y pulsa **Guardar cambios**.

Se admiten PNG, JPEG, WebP y SVG estáticos de hasta 2 MB. Las imágenes de mapa de bits pueden medir hasta 4096 píxeles por lado. Para un SVG, convierte el texto a trazados y evita filtros, scripts, patrones e imágenes incrustadas. Si el diseño los necesita, exporta a PNG transparente. El servidor centra la imagen sin recortarla y conserva un PNG de 512 × 512. Guarda tu original editable por separado.

El color y el icono se aplican por cábila. El modo claro u oscuro se elige con el sol o la luna de la cabecera y se recuerda en el navegador. Las fechas y los métodos de pago se editan en **Configuración → Cobros**.

## Datos de prueba y recuperación

SQLite persiste en `data/fila-demo.sqlite`, excluido de Git. La carga inicial crea tres cábilas, tres temporadas y 500 socios ficticios en total. Las cuotas familiares de esta versión comparten saldo. El inicio de la temporada de muestra es el 1 de septiembre y las fechas se comparan en UTC.

Para regenerar el conjunto de prueba, detén los servicios y ejecuta estos comandos desde la raíz de Filà.

```sh
./scripts/reset-demo.sh
./scripts/demo.sh
```

El primer comando mueve la base predeterminada a una copia con fecha, sin borrar los registros previos. El arranque siguiente genera carnets nuevos. El script no actúa sobre bases externas.

## Verificación y alcance

- Con la web detenida, `./scripts/demo.sh check` ejecuta las pruebas de integración sobre SQLite en memoria, revisa los tipos y compila Next.js.
- La API se inicia exclusivamente con `FILA_DEMO=1`. Los scripts lo activan para el proceso local.
- El controlador PostgreSQL está incluido. Para probarlo utiliza una base nueva y exclusiva de demostración en `FILA_DEMO_DATABASE_URL`. Al arrancar se aplican migraciones y se cargan datos ficticios. No apuntes a información real. Cambiar la conexión no copia los datos de SQLite.
- La web tiene manifiesto e icono. Quedan pendientes el funcionamiento desconectado, la sincronización entre puestos, la autenticación y permisos reales, los proveedores de pagos, Norma 43, los pases Wallet y las comunicaciones externas.

Consulta [las 45 decisiones](docs/requisitos.md) y [el diseño técnico](docs/arquitectura.md) para distinguir la versión ejecutable del alcance completo.
