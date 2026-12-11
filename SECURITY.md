# Seguridad y juego limpio en aiSuited

aiSuited es un tracker de poker para estudiar **tus propias manos después de jugar**. Funciona en tu computadora, guarda todo en tu equipo y tiene el código fuente disponible para que cualquiera lo revise. Este documento explica qué hace, qué no hace y cómo comprobarlo tú mismo o con un agente de programación.

## Qué hace

- **Importa historiales terminados** que tú eliges: archivos sueltos, ZIP, RAR o carpetas que autorizas. No busca archivos por su cuenta fuera de esas carpetas.
- **Guarda una biblioteca local** en SQLite, en la carpeta de datos de la aplicación de tu sistema operativo. Cada perfil de jugador tiene su propia base.
- **Calcula estadísticas sobre tus decisiones**, muestra la curva de resultados, las sesiones, los torneos y el replayer, y guarda tus marcas y notas.
- **Carga tu personalización** (temas, reglas, estilos y scripts) desde una carpeta tuya. Ver [PERSONALIZACION.md](PERSONALIZACION.md).

## Qué no hace

### Revisión de manos terminadas

aiSuited estudia los historiales que eliges importar. Ni la aplicación ni el conector MCP enumeran los procesos o inspeccionan sus líneas de comandos. La revisión funciona con la biblioteca local y no depende de qué otras aplicaciones estén abiertas.

aiSuited no lee las mesas, no superpone información sobre ellas y no ofrece consejos en tiempo real.

### No es MDA: no analiza a los rivales

Las estadísticas se calculan sobre **tus** decisiones. aiSuited no calcula frecuencias de la población de rivales, no arma perfiles de otros jugadores y no te compara con promedios externos. Los filtros y las reglas compartibles rechazan las condiciones sobre otros jugadores, las listas de manos y las consultas libres a la base: puedes verlo en `filtersValid` de [`ui/study.js`](ui/study.js) y en sus pruebas de [`qa/reglas-ui.test.cjs`](qa/reglas-ui.test.cjs).

Usa aiSuited para estudiar después de jugar y consulta las reglas de tu sala.

### No manda tus datos fuera

- **El código de aiSuited no tiene cliente de red propio.** `reqwest` y `hyper` aparecen en `Cargo.lock` porque Tauri los incluye, pero el código de `escritorio/src` no los usa ni abre conexiones.
- **La política de contenido de la ventana** ([`escritorio/tauri.conf.json`](escritorio/tauri.conf.json)) solo permite conexiones a la propia app, a su canal interno y a `https://aisuited.net/api/pedidos`. Una prueba automática falla si esa lista cambia.
- **La ventana solo navega por la interfaz empaquetada** y no puede abrir ventanas nuevas ([`escritorio/src/main.rs`](escritorio/src/main.rs)).
- **Las tipografías y los textos de estudio vienen dentro de la app.** No hay analíticas, publicidad ni búsqueda automática de actualizaciones.
- **Formulario de pedidos.** El formulario «Pídele a spewtard» manda tu texto y hasta tres capturas que elijas, y solo cuando pulsas Enviar. El receptor convierte las capturas a WebP y les quita los metadatos. La limpieza diaria elimina del servidor los pedidos y sus capturas cuando cumplen 90 días. El equipo también recibe el texto en un issue privado de GitHub. Esa copia del texto queda fuera del borrado automático. Detalles en [SEGURIDAD.md](SEGURIDAD.md) y [`pedidos/README.md`](pedidos/README.md).
- **Instala scripts de autores en quienes confíes.** Se ejecutan con los permisos de la interfaz, pueden leer manos, cambiar datos y usar el destino de pedidos. La política de contenido limita las conexiones habituales de la ventana. El programa no aísla cada script de la red.

### Agentes de programación y conector MCP

El conector MCP oficial corre en tu equipo, lee la biblioteca del perfil activo. Si conectas otro agente o servicio externo, revisa qué permisos le das y qué hace su proveedor con los datos.

## Cómo auditarlo tú mismo

1. **Lee las piezas clave.** Importador y límites: `escritorio/src/sources.rs` y `escritorio/src/lectores/`. Biblioteca: `escritorio/src/library.rs` y `escritorio/src/biblioteca.rs`. Estadísticas: `escritorio/src/analisis.rs` y `escritorio/src/analisis/`. Red y ventana: `escritorio/tauri.conf.json` y `escritorio/src/main.rs`. Interfaz: `ui/`.
2. **Busca conexiones de red en el código:**

   ```sh
   grep -rnE "fetch\(|XMLHttpRequest|WebSocket|sendBeacon" ui/
   grep -rnE "reqwest|hyper|std::net|TcpStream|UdpSocket" escritorio/src/
   cargo tree -i reqwest
   ```

   En `ui/` solo deben aparecer las lecturas de archivos propios (`temas/`, `estudio/`) y el envío de `ui/pedido.js`. En `escritorio/src/` no debe aparecer nada. `cargo tree` muestra que `reqwest` solo llega a través de `tauri`.
3. **Comprueba la privacidad.** Revisa los accesos al sistema en la aplicación y el conector, y verifica que no solicitan una lista de procesos.
4. **Mira el tráfico.** Con la app abierta, importa y estudia una sesión mientras observas las conexiones (`ss -tp` en Linux, el Monitor de recursos en Windows o un firewall de aplicaciones). No debe haber conexiones hasta que envíes un pedido.
5. **Compila tú mismo** si no quieres usar los binarios oficiales. Instrucciones en [AGENTS.md](AGENTS.md). Las descargas oficiales publican sus sumas SHA-256 para verificar que no cambiaron. Para versiones que publiquen una atestación, verifica primero la procedencia de `SHA256SUMS` con GitHub CLI. Por ejemplo, sustituye X.Y.Z por la versión descargada en `gh attestation verify SHA256SUMS -R fastestShipper/aisuited --signer-workflow fastestShipper/aisuited/.github/workflows/version.yml --source-ref refs/tags/vX.Y.Z --deny-self-hosted-runners`. La v0.3.2 se compiló en el repositorio de desarrollo y carece de esa atestación pública.

## Cómo auditarlo con un agente

Clona el repositorio y pega esto en Claude Code, Codex u otro agente:

> Audita este repositorio de aiSuited. Quiero saber: 1) si el programa abre conexiones de red además del formulario voluntario de `ui/pedido.js`; 2) si lee archivos fuera de los que el usuario elige; 3) si algún componente enumera procesos o inspecciona las líneas de comandos de otros programas; 4) si calcula algo sobre otros jugadores además del propio; 5) si los scripts de la carpeta de personalización pueden saltarse alguna de estas reglas. Sigue una mano sintética de `qa/fixtures/` desde la importación hasta el reporte. Cita archivo y línea de cada hallazgo y no modifiques nada.

## Informar de un problema de seguridad

Escribe a [hello@aisuited.net](mailto:hello@aisuited.net) o usa **Report a vulnerability** en la pestaña **Security** del repositorio para informar en privado. No abras un issue público con los detalles de una vulnerabilidad. No incluyas historiales de manos reales: usa los ejemplos de `qa/fixtures/` o genera unos con `python3 qa/generar.py`.

Se da soporte a la última versión publicada.
