# Filà para Linux x86-64

El instalador contiene el servidor Rust, SQLite, la web, el motor de Node y la herramienta de tickets. Funciona sin descargar paquetes durante la instalación. Solo se necesita un sistema Linux **x86-64** (también llamado x64 o amd64), un intérprete `sh`, utilidades de consola, `tar`, `gzip`, `sha256sum`, `mktemp` y una carpeta con permiso de ejecución. Reserva 500 MB libres más espacio para los datos. ARM, i386, x86 de 32 bits, Android y los sistemas sin estas herramientas quedan fuera de esta edición.

## Instalación por usuario

Guarda el archivo y su suma de verificación en el mismo directorio. Ejecuta los comandos con tu cuenta habitual, sin sudo.

```sh
sha256sum -c Fila-0.15.4-Linux-x86_64.run.sha256
sh Fila-0.15.4-Linux-x86_64.run --comprobar
sh Fila-0.15.4-Linux-x86_64.run
"$HOME/.local/opt/fila-0.15.4/fila" demo
```

Al aparecer el aviso de inicio, abre [Filà en este equipo](http://localhost:3275). El primer usuario configura su cuenta y segundo factor. La demo incluye tres cábilas y 500 socios ficticios. El piloto empieza vacío. Cada entorno necesita su propia alta. Utiliza datos de prueba. Pulsa **Ctrl+C** para salir. Para abrir el piloto ejecuta lo siguiente.

```sh
"$HOME/.local/opt/fila-0.15.4/fila" iniciar
```

Para elegir una ubicación diferente, usa `sh Fila-0.15.4-Linux-x86_64.run --destino "/ruta/nueva"`. El instalador comprueba el contenido antes de extraerlo y rechaza destinos existentes. La suma sirve para comprobar la integridad. El paquete carece de firma de distribución. Verifica siempre su procedencia.

## En un servidor sin escritorio

El servicio escucha únicamente en la interfaz local. Desde tu equipo de trabajo, si tienes acceso SSH al servidor, puedes abrir un túnel con `ssh -N -L 127.0.0.1:3275:127.0.0.1:3275 usuario@servidor` y usar [localhost](http://localhost:3275) en el navegador. Mantén libres los puertos 3275 y 4275 del servidor. El lanzador se ejecuta en primer plano y no instala servicios permanentes. Para la primera alta elige un equipo privado de confianza sin otros usuarios conectados.

## Datos y actualizaciones

- El directorio por defecto es `$HOME/.local/share/fila`. Si se ha configurado `XDG_DATA_HOME`, se utiliza su subdirectorio `fila`. Para elegir otra ubicación privada define `FILA_HOME`.
- `demo` y `local` guardan bases y claves independientes. Guarda una copia verificada y protege la clave `fila.key` de cada entorno. La restauración necesita esa clave. Evita directorios compartidos o sincronizados.
- Se puede seleccionar una base PostgreSQL dedicada con `FILA_DATABASE_URL` para el piloto o `FILA_DEMO_DATABASE_URL` para la demo. Usa un entorno privado. Las credenciales y las copias son responsabilidad del operador. Cambiar el destino no traspasa los datos. El instalador no incluye el servidor PostgreSQL.
- Antes de actualizar, cierra las sesiones y detén Filà. Conserva una copia completa y verificable de los datos y la clave. Instala cada versión en su propia carpeta. Al arrancar se aplican las migraciones. Para volver a una versión anterior, recupera su copia en otro directorio antes de abrirla con esa versión.
- Para desinstalar, detén Filà y retira solo su carpeta de programa. Los datos se mantienen aparte. Si usaste un destino personalizado, comprueba dónde están antes de eliminar nada.

## Funciones opcionales

- Con Tesseract y el modelo español instalados en el sistema, el lanzador activa la lectura de imágenes de justificantes. Puedes configurar otro idioma con `FILA_OCR_LANG`. Revisa siempre los importes. La carga manual sigue disponible.
- `fila dispositivo` admite el trabajo JSON del panel de terminales por entrada estándar. Por defecto produce la salida de prueba. La impresión física, el acceso a periféricos y el cajón requieren configuración y pruebas con cada equipo.
- La emisión de pases necesita credenciales de los emisores y, para Apple, el comando OpenSSL. El TPV de cuotas admite las configuraciones de prueba de Redsys y Stripe en la demo. Los servicios externos que requieren HTTPS público necesitan su propio despliegue. Ninguno se configura al instalar.
- En la carpeta del programa encontrarás `Guia.md`, `LICENSE`, `Componentes.md` y los avisos de dependencias. La guía incluye el recorrido de alta y los ejercicios de prueba.
