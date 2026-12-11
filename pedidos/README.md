# Pídele a spewtard

El formulario de Ayuda envía solo la idea y hasta tres imágenes elegidas por el jugador. El receptor normaliza las capturas a WebP, descarta los metadatos y devuelve el identificador tras guardar la solicitud en SQLite. Los enlaces a las capturas se pueden abrir con su URL completa. El watcher incluye esos enlaces en el issue que abre en el repositorio de PEDIDOS_REPO. El token vive solo en el servidor y necesita acceso a Issues del repositorio.

## Operación

Instalar requirements.txt en un entorno Python. Definir PEDIDOS_DB como ruta absoluta en almacenamiento privado y persistente. Servir servicio:application por WSGI detrás de HTTPS en https://aisuited.net/api/pedidos y sus subrutas. El receptor admite el origen exacto `https://aisuited.net` y los tres orígenes del escritorio. Conservar la IP real del cliente en REMOTE_ADDR con la configuración del proxy de confianza. Limitar el cuerpo de la petición a 9 MB en el proxy. Ejecutar watcher.py bajo supervisión con PEDIDOS_DB y PEDIDOS_PUBLIC_URL=https://aisuited.net. El token de GitHub llega como credencial de systemd llamada github-token (LoadCredentialEncrypted) o, si no hay credencial, en GITHUB_TOKEN; nunca en el archivo de la unidad. PEDIDOS_REPO elige el repositorio de los issues (obligatorio, con la forma dueño/repositorio; conviene uno privado); las pruebas usan un repositorio privado aparte. El receptor guarda una huella SHA-256 de la IP solo para limitar los envíos por hora; el receptor y el watcher la vacían cuando el pedido cumple una hora. No guarda versión, idioma ni sistema. El watcher revisa la cola cada minuto. La recepción sigue funcionando mientras GitHub está caído. Los reintentos conservan el identificador original.

## Plazo: 90 días

El pedido y sus capturas se guardan en el servidor 90 días y después se borran solos. limpiar.py (una vez al día, con el timer aisuited-pedidos-limpieza en Lima) borra los pedidos que cumplieron el plazo junto con sus capturas, con secure_delete para que no quede nada legible en la base. PEDIDOS_DIAS cambia el plazo. El issue ya creado sigue en el repositorio privado; su enlace a la captura deja de abrir. Pruebas desde `pedidos/` con Pillow instalado: `python -m unittest test_limpiar test_servicio`.

## Prueba local

servicio.py inicia el receptor en 127.0.0.1:18567. La compilación de prueba usa AISUITED_PEDIDOS_DEMO=1 y una CSP de Tauri que permita ese origen. El watcher acepta --demo --once y dirige las llamadas a una API de GitHub ficticia en 127.0.0.1:18568. El modo de prueba nunca envía credenciales.

qa/pedido-linux.py recorre el formulario dentro del ejecutable de prueba con WebKitWebDriver: abre Ayuda, escribe el pedido, adjunta una captura, la envía y espera la confirmación del receptor.
