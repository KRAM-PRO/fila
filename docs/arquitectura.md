# Arquitectura de Filà

## Primera versión ejecutable

El navegador utiliza un único origen local. Next.js sirve la interfaz y reenvía las peticiones de `/api` al proceso Axum. El backend controla precios en puntos, estado de la cuota, permisos de venta por edad y disponibilidad. SQLx ejecuta migraciones versionadas. La demo utiliza SQLite con claves foráneas activas y una conexión para serializar escrituras. La ruta de PostgreSQL emplea el mismo esquema, marcadores de parámetros numerados y tipos comunes.

| Componente | Responsabilidad |
|---|---|
| `api/migrations` | Tablas de demostración, relaciones por cábila y temporada, y condiciones de saldo y stock |
| `api/src/seed.rs` | Generación transaccional de cábilas, socios, familias, cuotas, pagos y artículos |
| `api/src/lib.rs` | Inicio del almacén, rutas de lectura y tratamiento de errores |
| `api/src/brand.rs` | Validar archivos, normalizar iconos a PNG y crear el manifiesto de cada cábila |
| `api/src/write.rs` | Operaciones de cobro, venta, alta, catálogo y configuración |
| `web/app` | Interfaz, validación de formularios, selección de contexto, generación de QR y lectura local de cámara |
| `api/tests/demo.rs` | Pruebas sobre bases de datos temporales |

### Contrato de la demo

| Operación | Resultado |
|---|---|
| `GET /api/health` | Estado del proceso y modo de demostración |
| `GET /api/demo` | Cábilas, temporadas y ejercicio actual |
| `GET /api/demo/{org}/{yr}` | Datos de una organización y temporada, incluidos los códigos de prueba |
| `POST /api/demo/icon/preview` | Recibe bytes y devuelve una previsualización PNG en Base64 sin escribir en la base de datos |
| `GET /api/demo/{org}/icon/{rev}/{side}` | Iconos para navegador y aplicación en 64, 180, 192 o 512 píxeles |
| `GET /api/demo/{org}/manifest.webmanifest` | Nombre, color, iconos e inicio de la aplicación en la cábila elegida |
| `POST /api/demo/{org}/{yr}` | JSON con una acción entre `payment`, `sale`, `settings`, `product` y `enrol` |

La acción `settings` admite el atributo `logo`. Omitirlo conserva la imagen, una cadena vacía recupera el icono predefinido y una cadena Base64 válida reemplaza el icono. El servidor valida y normaliza la imagen antes de abrir la transacción. La tabla `demo_icon` guarda una versión por organización y el índice solo transmite su revisión. La migración 0002 se aplica sin regenerar las cuotas de la demo. Las referencias SVG a archivos del equipo y las imágenes incrustadas están deshabilitadas. El navegador recibe PNG.

Los identificadores numéricos de socio se pueden repetir en cábilas distintas. La clave de la cuota combina organización, ejercicio y grupo familiar. El QR contiene una referencia aleatoria del integrante. El servidor resuelve la familia dentro de la organización solicitada. Los importes se expresan en céntimos y los puntos son enteros.

Cada cobro o venta incluye un identificador de operación. Al recibir una repetición con el mismo contenido se devuelve éxito sin repetir sus efectos. Reutilizar la misma clave para otro contenido produce un error. Tanto la confirmación final de la cuota como la asignación del saldo ocurren en una transacción. En la venta se validan los artículos y se actualizan inventario, saldo y movimiento de forma conjunta. Cualquier error revierte la operación completa.

La API de demo entrega toda la información necesaria para simular los roles. Esa decisión permite verificar la operativa local y obliga a separar las futuras rutas de usuarios autenticados. Nunca se debe exponer este modo a una red pública.

## Evolución acordada

| Área | Siguiente separación prevista |
|---|---|
| Acceso | Cuenta global, pertenencia por organización, permisos por recurso, turnos y auditoría de soporte. Resolver el ámbito en el servidor a partir de la sesión. |
| Cuotas | Versionar las reglas por temporada, planes de vencimientos, titulares y personas cubiertas. Mantener el importe contratado aunque cambien las tarifas. |
| Tesorería | Adaptadores por proveedor. Conciliar identificadores externos y extractos Norma 43 con pagos y recibos. Registrar devoluciones y correcciones como movimientos compensatorios. |
| Monederos | Distinguir puntos por origen, vencimiento y titular. Aplicar primero el lote elegible que venza antes. Registrar transferencias con sus dos anotaciones. |
| Barra y cocina | Guardar cada línea de venta con el precio aplicado. Descontar recetas y registrar consumos por almacén. Enviar comandas por zona después de confirmar la operación. |
| Carnets y eventos | Emitir credenciales revocables por persona, entradas, pases de cartera y mensajes según preferencias y consentimiento. |
| Conectividad | Designar la autoridad de saldo durante el evento. Al aislar un dispositivo aplicar bloqueo, límite de riesgo o reservas exclusivas antes de desconectarlo. Deduplicar los eventos pendientes en la reconexión. |
| Infraestructura | Separar datos reales y de prueba, probar la paridad con PostgreSQL, ensayar migración y restauración en un entorno temporal, y preparar contenedores y despliegues reproducibles. |
| Planes comerciales | Mantener el cobro de suscripciones de Filà desactivado. Separar las futuras licencias de los pagos de los socios. |

### Condiciones antes de utilizar datos reales

Crear un entorno sin selectores de prueba ni acceso general a los QR. Aplicar autenticación y permisos por organización, comprobar el aislamiento con usuarios diferentes, definir la zona horaria de cada entidad y validar la recuperación de copias. Probar cada integración en un entorno de ensayo del proveedor y revisar las reconciliaciones antes de activar cobros reales.
