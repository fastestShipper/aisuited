# Datos y seguridad del tracker

El escritorio de aiSuited importa historiales terminados y guarda la biblioteca en SQLite en el directorio de datos de la aplicación de tu sistema operativo. Los reportes, la curva, los filtros y el replayer consultan esa biblioteca local. El tracker no establece una cuota sobre el total de manos. Cada archivo o lote sí se somete a límites de tamaño, descompresión y paginación. La capacidad y el rendimiento dependen del espacio libre y los recursos del equipo.

Compartir una regla o una paleta copia su definición. Los historiales originales permanecen en el equipo. El formulario opcional «Pídele a spewtard» transmite el texto y las capturas que elijas cuando pulses Enviar. La limpieza diaria borra del servidor los pedidos y sus capturas cuando cumplen 90 días. El texto también se copia a un issue privado de GitHub, donde queda fuera del borrado automático. Las capturas se normalizan y sus enlaces permiten verlas a quien los tenga. Revisa las imágenes antes de enviarlas.

aiSuited está diseñado para revisar tus decisiones después de jugar. No recomienda acciones en tiempo real (RTA) ni ofrece análisis masivo de tendencias de poblaciones rivales (MDA). El catálogo se calcula sobre tus propias manos y los filtros que eliges. Si decides conectar un agente externo, revisa qué permisos concedes y cómo maneja los datos su proveedor.

## Cómo revisar el código

El importador y sus límites están en escritorio/src/sources.rs y escritorio/src/lectores/. La biblioteca se implementa en escritorio/src/library.rs y los reportes en escritorio/src/analisis.rs. La política de navegación del escritorio está en escritorio/src/main.rs y su configuración de red en escritorio/tauri.conf.json. El cliente del formulario está en ui/pedido.js y el receptor y su proceso de entrega en pedidos/. La documentación de esa carpeta explica qué se guarda y cómo probarlo con un receptor local.

Puedes revisar estas rutas directamente o pedirle a tu agente que siga una mano sintética desde su importación hasta el reporte. También puedes comparar qué tráfico se genera al estudiar una sesión y al enviar un pedido voluntariamente.
