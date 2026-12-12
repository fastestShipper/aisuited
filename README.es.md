# aiSuited

[English](README.md) · **Español** · [Português](README.pt.md)

Tracker gratuito para estudiar tus propias manos de poker después de jugar. Ewald Mahr (Spewtard), jugador, profesor y desarrollador, creó aiSuited por su cuenta con los comentarios de sus alumnos y amigos.

## ¿Qué quieres revisar hoy?

En esta rama puedes probar cuatro manos de ejemplo desde el primer inicio. Con una biblioteca abierta, entra en **Resumen**, escribe una situación y comprueba la muestra y sus condiciones antes de abrir las manos. La búsqueda reconoce expresiones de poker en el equipo, sin cuenta ni servicio de IA. Si no entiende la consulta completa, te ofrece ejemplos y el editor visual.

- `Defendí BB contra BTN entre 20 y 40bb y pagué tres calles` busca defensas ante un robo del botón con un call en flop, turn y river. El intervalo incluye los extremos y se refiere a tu stack inicial.
- `Call river` incluye las manos con al menos un call en esa calle. Escribe después `ahora solo PKO` o usa **Acotar búsqueda**. Solo cuentan los torneos cuyo nombre indica PKO, Progressive KO o Progressive Knockout. Los historiales sin esa información quedan fuera.
- `Botes de 30bb+ sin botes 3bet` usa el bote final tras las devoluciones y antes del reparto. Un bote 3bet tiene exactamente dos subidas preflop. Escribir `3bet` a secas busca tus propias resubidas.

**Practicar sin resultados** mezcla una tanda de hasta 30 manos y se detiene antes de tu última decisión voluntaria en cada una. Elige una muestra que incluya tanto victorias como derrotas para evitar pistas. Puedes marcar la decisión, revisarla en el replayer y añadirle una nota.

En **Hazlo tuyo** puedes cambiar los accesos rápidos, borrar las seis últimas búsquedas de este perfil o pedir un recordatorio local para la próxima vez que abras el resumen después de una semana. **Compartir** muestra una definición de filtro que puedes copiar y enviar tú mismo. Revisa el nombre y las condiciones antes de compartirlos.

## Instalar

aiSuited viene en dos versiones, y cada una se instala por separado: **aiSuited**, con la interfaz completa, y **aiSuited Lite**, la interfaz Ultra Light (blanco y negro, sin transparencias ni animaciones) para computadoras con pocos recursos. Leen las mismas manos y calculan las mismas stats.

- [Guía de descarga en español](https://aisuited.net/descargar).
- Instalador para abrir y seguir los pasos: [última versión](https://github.com/fastestShipper/aisuited-descargas/releases/latest).
- Windows (PowerShell): `irm https://aisuited.net/install.ps1 | iex` · Lite: `irm https://aisuited.net/lite.ps1 | iex`
- Linux: `curl -fsSL https://aisuited.net/install.sh | sh` · Lite: `curl -fsSL https://aisuited.net/lite.sh | sh`

Los comandos comprueban la suma SHA-256 antes de instalar y no piden permisos de administrador.

## aiSuited 0.3.2

Por decisión de Ewald, la aplicación y el conector MCP ya no consultan qué programas están abiertos. [Historial de cambios](CHANGELOG.md).

Abre **Ayuda** para practicar con cuatro manos ficticias en una biblioteca temporal. Para estudiar tus sesiones, elige tu perfil y abre un historial terminado o su carpeta. La aplicación recuerda las carpetas autorizadas y omite duplicados al importarlas de nuevo.

Desde el resumen puedes abrir los casos y oportunidades de 50 estadísticas personales, recorrer las calles en el replayer, y poner una decisión en tu cola con una nota. Las sesiones, los torneos, los filtros y las estadísticas personalizadas comparten la selección de manos. Puedes guardar reglas portables, exportar los resultados a CSV y restaurar una copia local.

La curva separa monedas de cash y torneos. Muestra los resultados reales, con y sin showdown, y el ajuste all-in cuando se puede calcular para manos propias de NLHE o PLO4 high. El cálculo preflop es estimado. La cobertura visible cuenta las manos con datos suficientes. Para completar datos de bibliotecas antiguas, vuelve a importar los archivos originales.

La interfaz y los seis ejercicios de matemáticas incluyen seis idiomas: español, inglés, portugués, alemán, chino y ruso. Las guías de las cinco salas y los 178 términos del glosario de WikiPoker están en español, inglés y portugués; en alemán, chino y ruso se leen en inglés. La biblioteca funciona sin conexión. La [matriz comprobada de formatos](qa/cobertura-formatos.md) identifica la sala y la modalidad de cada prueba.

## Código fuente disponible

- **[Licencia Comunitaria de aiSuited](LICENSE)** ([resumen en una página](LICENCIA.md)): gratis para usar, estudiar, modificar y compartir, también para coaches y escuelas; sin reventa ni marca blanca.
- **[Seguridad y juego limpio](SECURITY.md):** qué hace la app, qué no (no es RTA ni MDA, no monitorea procesos, no manda datos fuera) y cómo auditarla tú mismo o con un agente. Detalles de datos y del formulario en [SEGURIDAD.md](SEGURIDAD.md).
- **[Guía para agentes de programación](AGENTS.md):** cómo compilar, probar y dónde está cada cosa. Claude Code, Codex y otros agentes la leen al empezar.
- **[Personalización](PERSONALIZACION.md):** tus temas, filtros, estadísticas, estilos y scripts en una carpeta que las actualizaciones no pisan.
- **[Cómo aportar](CONTRIBUTING.md)**, con o sin código.

Para clonarlo: `git clone https://git.aisuited.net/aisuited` y luego `cd aisuited`.

## Conector MCP para agentes de programación

**AI READY** · Úsalo con tu agente de IA favorito. Guía completa por cliente: <https://aisuited.net/agente>.

Si ya usas Claude Code, Codex u otro agente de inteligencia artificial en tu computadora, pídele que instale el conector oficial de aiSuited. Después puedes pedirle que busque spots, arme filtros y estadísticas, lea tus números o revise tus sesiones y torneos.

El conector viene dentro del mismo programa. Esta orden lo registra en **Claude Code, Codex, Grok Build, Antigravity, opencode y Hermes**, según los agentes que tengas instalados:

```sh
aisuited mcp instalar
```

En Windows, desde PowerShell: `& "$env:LOCALAPPDATA\aiSuited\aisuited.exe" mcp instalar`. Para retirar el registro, usa `aisuited mcp desinstalar`. Hermes se configura en su archivo `config.yaml`. Al actualizar un registro, se conservan sus campos personalizados. opencode admite `opencode.json` y `opencode.jsonc`. Cada edición directa de un archivo existente deja una copia al lado con el sufijo `.aisuited-<fecha>.bak`.

En aiSuited Lite el programa se llama `aisuited-lite` (en Windows, `%LOCALAPPDATA%\aiSuited Lite\aisuited-lite.exe`). Su conector usa la biblioteca de Lite y se registra como `aisuited-lite`. Usa `aisuited-lite mcp instalar`, `aisuited-lite mcp config` o `aisuited-lite mcp desinstalar` para esa edición.

`aisuited mcp config` muestra las órdenes y bloques para registrar el conector a mano, incluido un bloque JSON genérico para otros clientes MCP. También muestra el sistema, la arquitectura, la RAM total y los procesadores lógicos disponibles del equipo local, con una sugerencia de edición. Recomienda aiSuited con al menos 7 GiB y 4 procesadores lógicos disponibles, o Lite con menos recursos o datos incompletos. Para probar el conector con manos sintéticas, usa `aisuited mcp --ejemplo`.

Desde un AppImage, `instalar` y `config` apuntan al archivo `.AppImage`. Si lo mueves, vuelve a registrarlo desde su nueva ubicación.

| Herramienta | Para qué sirve |
| --- | --- |
| `estado`, `catalogo` | Perfil activo, tamaño de la biblioteca, si las estadísticas se están recalculando, las 50 estadísticas con su definición y los campos de filtro |
| `buscar_manos` | Manos y spots con los filtros de la aplicación, también combinados con filtros guardados |
| `leer_numeros`, `curva_resultados` | Estadísticas con casos y oportunidades, estadísticas propias, resultados agrupados y la curva |
| `listar_sesiones`, `listar_torneos` | Sesiones y torneos, con el filtro listo para estudiarlos |
| `ver_mano`, `abrir_en_replayer` | Una mano paso a paso, o abierta en el replayer de la aplicación |
| `listar_reglas`, `probar_regla`, `guardar_regla`, `quitar_regla` | Filtros y estadísticas propias con el formato de la aplicación |
| `listar_marcas`, `marcar_decision`, `anotar_decision` | La cola de decisiones con sus etiquetas, notas y estados |

- **Solo local.** Habla con el agente por stdio (entrada y salida estándar), no abre conexiones de red y lee la biblioteca del perfil activo. Lo que el agente lea de tu biblioteca lo trata el proveedor de ese agente.
- **Escritura acotada.** Solo guarda filtros, estadísticas propias, marcas y notas. Con `--solo-lectura` no escribe nada. Si aiSuited está abierto, lo nuevo aparece al volver a su ventana.
- **Juego limpio.** El conector usa la biblioteca local. Sirve para estudiar manos terminadas, nunca como ayuda en tiempo real.

Las instrucciones para agentes que quieran cambiar o mejorar aiSuited están en [AGENTS.md](AGENTS.md).

## Compilar y probar

El proyecto usa Rust y Tauri 2. En Linux hacen falta las dependencias de desarrollo de GTK 3 y WebKitGTK 4.1. En Windows se usa el entorno de compilación de MSVC y WebView2. [Requisitos por plataforma](https://v2.tauri.app/start/prerequisites/)

Desde la raíz:

```sh
cargo test --locked --no-default-features
node --test "qa/*.test.cjs"
cargo test --locked --workspace
node --test qa/reglas-ui.test.cjs
cargo build --locked --release
```

`qa/idiomas-linux.py` recorre la app en inglés y en portugués con las manos de práctica y lista el texto que siga en español.

Para crear un par de historiales de prueba con cuatro manos sintéticas y su equivalente en ZIP:

```sh
python3 qa/generar.py muestras
```

aiSuited Lite es el mismo programa con `escritorio/tauri.lite.conf.json`, que le da otro identificador (`app.aisuited.lite`), otro nombre de ejecutable (`aisuited-lite`) y su copia del ícono (`escritorio/icons-lite`, el mismo de aiSuited). La interfaz lee la edición en `ui/edicion.js` y fija la Ultra Light. Para compilarla: `cd escritorio && npx @tauri-apps/cli@2.13.0 tauri build --config tauri.lite.conf.json`.

El flujo [Compilar y probar la versión](.github/workflows/version.yml) compila las dos ediciones para Windows y Linux, arma la carpeta de la versión con `SHA256SUMS` y la prueba de punta a punta: instala con `irm | iex` (un usuario de Windows sin permisos de administrador) y con `curl | sh`, y recorre la app instalada.

Solo dos de esas cuatro manos deben aparecer con el filtro del river. Reimportar los mismos archivos debe conservar las cuatro manos originales.

## Procedencia

Los lectores y el modelo de mano se adaptaron del motor Rust de aiSuited, del mismo autor ([escritorio/LICENSE-MOTOR](escritorio/LICENSE-MOTOR)). La interfaz parte del escritorio Grafito de la plataforma aiSuited. Los componentes de terceros y sus licencias están en la sección 10 de [LICENSE](LICENSE).

El tema regular «Cristal» reutiliza el material de vidrio líquido de Control App en producción: [ui/vidrio.css](ui/vidrio.css) y [ui/vidrio.js](ui/vidrio.js) indican en su cabecera qué se tomó y qué cambió. Usa su tipografía, Plus Jakarta Sans ([licencia OFL](ui/fonts/OFL-plus-jakarta.txt)), y parte de los colores del tema Liquid Glass de Omarchy. En Apariencia se puede importar el `colors.toml` de cualquier tema de Omarchy.

[Datos y seguridad del tracker](SEGURIDAD.md) · [Temas y cómo proponer una paleta](ui/temas/README.md)
