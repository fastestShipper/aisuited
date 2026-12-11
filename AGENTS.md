# Guía para agentes de programación

Esta guía es para Claude Code, Codex y cualquier agente (o persona) que vaya a leer, compilar, probar o cambiar aiSuited. Léela entera antes de tocar código.

Si lo que te piden es **usar** aiSuited con el conector MCP (buscar spots, leer números, crear stats), la guía completa por cliente está en <https://aisuited.app/agente.md>. Toda la documentación para agentes en un solo archivo: <https://aisuited.app/llms-full.txt>.

aiSuited es un tracker de poker **local** para estudiar las manos propias **después de jugar**. Es una app de escritorio hecha con Rust y Tauri 2, con una interfaz en HTML, CSS y JavaScript sin paso de compilación. El código fuente está disponible bajo la [Licencia Comunitaria de aiSuited](LICENSE) ([resumen](LICENCIA.md)).

## Reglas que no se rompen

1. **Juego limpio.** La app se pausa mientras hay un cliente de poker abierto: cada consulta a la biblioteca pasa por `ensure_study_session` (`escritorio/src/sesion_estudio.rs`) y la interfaz repite la comprobación con `study_available`. No quites ni debilites esa pausa, no añadas funciones en tiempo real (RTA), HUD sobre las mesas ni análisis de rivales o de la población (MDA). Las estadísticas se calculan sobre las decisiones del propio jugador.
2. **Nada sale del equipo.** El código no abre conexiones. La política de contenido (`csp` en `escritorio/tauri.conf.json`) solo permite conectar con la app y con `https://aisuited.app/api/pedidos`, y una prueba falla si cambia. No añadas analíticas, telemetría, recursos remotos (fuentes, scripts, imágenes) ni dependencias que se conecten a internet.
3. **Sin datos reales.** Nunca subas historiales de manos reales, bibliotecas, capturas con nombres de jugadores ni rutas personales: ni al repo ni a issues ni a PR. Usa las manos sintéticas de `qa/fixtures/`, `escritorio/tests/fixtures/` o `python3 qa/generar.py muestras`.
4. **Sin secretos.** Nada de claves ni tokens en el código, en los commits ni en los registros.
5. **Textos en español claro**, con el nombre «aiSuited». Del código se dice «código fuente disponible», nunca «código abierto».
6. **Los cambios de un usuario van en su carpeta de personalización**, no en el código (ver más abajo).

## Compilar y probar

Requisitos: Rust 1.100.1 (el que usa el CI), Node 22 o posterior y Python 3.10 o posterior para las pruebas de interfaz. En Linux, además:

```sh
sudo apt-get install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev
```

En Windows hacen falta las herramientas de compilación de MSVC y WebView2. [Requisitos de Tauri por plataforma](https://v2.tauri.app/start/prerequisites/).

Desde la raíz del repo:

| Comando | Qué hace | Tiempo aproximado |
|---|---|---|
| `cargo test --locked --no-default-features` | Pruebas de la biblioteca (lectores, estadísticas, personalización) sin Tauri ni GTK. | Rápido |
| `node --test "qa/*.test.cjs"` | Pruebas de la interfaz (reglas, paletas, traducciones, personalización). | Segundos |
| `cargo test --locked --workspace` | Todo, incluida la app de escritorio. | Minutos |
| `cargo run --locked` | Abre la app en modo desarrollo. | Minutos la primera vez |
| `cd escritorio && npx @tauri-apps/cli@2.13.0 tauri build` | Instaladores de aiSuited (añade `--config tauri.lite.conf.json` para aiSuited Lite). | Minutos |

Antes de proponer un cambio, pasa las tres primeras. Si tocas los filtros, `ui/study.js` (`parseRule`, `filtersValid`) y `escritorio/src/mcp/reglas.rs` deben seguir aceptando y rechazando lo mismo: las dos pruebas leen `qa/fixtures/reglas-paridad.json`. Las pruebas de escritorio de punta a punta (`qa/e2e.py`) y el flujo completo de la versión (`.github/workflows/version.yml`) están descritos en [qa/README.md](qa/README.md).

## Arquitectura

```
escritorio/              crate de Rust «aisuited»
  src/lib.rs             biblioteca: se prueba sin Tauri (--no-default-features)
  src/main.rs            app de escritorio: ventana, comandos de Tauri, protocolo de personalización
  src/lectores/          lectores de historiales por sala (PokerStars, GGPoker, iPoker, WPN, CoinPoker)
  src/modelo/            modelo de mano común a todas las salas
  src/sources.rs         importación: archivos, ZIP, RAR, carpetas y sus límites
  src/sesion_estudio.rs  pausa de juego limpio (detección del cliente de poker)
  src/library.rs         API de la biblioteca SQLite que usan los comandos
  src/biblioteca.rs      esquema, torneos, copias y restauración
  src/analisis.rs        reportes y filtros; src/analisis/ estadísticas, equidad, catálogo
  src/curva.rs           curva de resultados
  src/marcas.rs          decisiones marcadas y notas
  src/perfiles.rs        perfiles de jugador (una SQLite por jugador)
  src/personalizacion.rs carpeta de personalización (sin Tauri)
  src/personalizar.rs    su puente con Tauri: comando y protocolo aisuited-personal
  src/mcp/               conector MCP oficial (aisuited mcp): herramientas, filtros, instalación
  tests/                 pruebas de integración y manos de ejemplo (fixtures/)
  tauri.conf.json        ventana, política de contenido, empaquetado
  tauri.lite.conf.json   aiSuited Lite: otro identificador y ejecutable (aisuited-lite), mismo programa
ui/                      interfaz sin compilar: scripts clásicos que comparten globales
  index.html             orden de carga de los scripts (el orden importa)
  edicion.js             aiSuited o aiSuited Lite (Lite fija la interfaz Ultra Light); se carga primero
  app.js                 estado, llamadas a Tauri (invoke), importación, replayer
  study.js               resumen, filtros, reglas portables, «Mis números»
  workspace.js           preferencias por perfil, carpetas, pausa de juego limpio en la interfaz
  apariencia.js          temas, paletas y modo ligero
  personalizacion.js     carga de la carpeta del usuario y API window.aiSuited
  locale.js              traducciones (seis idiomas)
  estudio/               lector de guías, glosario de WikiPoker y ejercicios de matemáticas
  temas/                 paletas oficiales
qa/                      pruebas de interfaz (node), de punta a punta (Python) y manos sintéticas
pedidos/                 receptor del formulario «Pídele a spewtard» (Python, corre en el servidor)
.github/                 flujos de CI y plantillas de issues y PR
```

Cómo fluye una mano: `sources.rs` abre el archivo y detecta la sala → `lectores/` lo convierte al `modelo/` → `library.rs` la guarda en SQLite → `analisis/` calcula las estadísticas → `main.rs` y `estudio.rs` exponen comandos de Tauri → `ui/*.js` los llama con `invoke` y dibuja.

Convenciones:

- La interfaz no usa frameworks ni dependencias de npm. Cada script se carga con `defer` en el orden de `ui/index.html` y usa las funciones de los anteriores (`byId`, `element`, `control`, `tr`, `invoke`, `study`...).
- Los textos visibles pasan por `tr()` y se traducen en `ui/locale.js` (o con `addTranslations` en el propio script).
- Las estadísticas oficiales se describen en `escritorio/src/analisis/catalogo.json`; las propias del usuario son reglas `aiSuited.study-rule/v1`.
- Cada cambio de comportamiento lleva su prueba: en `escritorio/tests/` o junto al módulo en Rust, y en `qa/*.test.cjs` para la interfaz.
- Mensajes de commit en español, en presente y diciendo qué cambia para el jugador.

## Personalizar sin romper las actualizaciones

Si el usuario te pide un tema, un filtro, una estadística, un ajuste visual o un botón nuevo, **hazlo en su carpeta de personalización y no en el código**. Así puede hacer `git pull` o instalar una versión nueva sin perder nada. La guía completa, con el formato de cada archivo y la API `window.aiSuited`, está en [PERSONALIZACION.md](PERSONALIZACION.md).

- App instalada: la ruta aparece en **Ayuda → Personalización**.
- Clon del repo en modo desarrollo: `custom/` en la raíz (git la ignora).
- Otra ruta: `AISUITED_PERSONALIZACION=/ruta`. Modo seguro: `AISUITED_SIN_PERSONALIZACION=1`.

Los filtros, las estadísticas propias, las marcas, las notas, el tema y las paletas importadas viven en la biblioteca del jugador, no en el repositorio: si lo que se pide cabe ahí, hazlo con el conector MCP o desde la aplicación.

Si el cambio no cabe en ninguno de los dos sitios, hazlo en una rama propia del usuario y deja `main` igual al repositorio oficial:

```sh
git switch -c mi-version
# …cambios y commits pequeños…
git fetch origin
git rebase origin/main      # trae la versión nueva y reaplica los cambios propios encima
```

- **Cambios localizados.** No reformatees archivos enteros ni muevas código sin necesidad: los cambios pequeños se reaplican sin conflictos. Si hay conflicto, conserva el comportamiento nuevo del repositorio y vuelve a aplicar encima la intención del cambio propio.
- **Respaldo.** Antes de probar una versión propia con la biblioteca real, guarda una copia desde Biblioteca › Guardar copia, o prueba con `aisuited mcp --ejemplo`.

## Usar el conector MCP

El conector oficial viene dentro del programa: `aisuited mcp` (en aiSuited Lite, `aisuited-lite mcp`, que lee la biblioteca de Lite y se registra como `aisuited-lite`). Habla por stdio, no abre conexiones de red y lee la biblioteca del perfil activo. Con él puedes buscar spots, armar filtros y estadísticas propias, revisar sesiones y torneos, y abrir una mano en el replayer.

- **Instalación.** `aisuited mcp instalar` lo registra en Claude Code, Codex, Grok Build, Antigravity, opencode y Hermes, si están instalados. Usa la ruta absoluta del ejecutable. Al actualizar un registro se conservan sus campos personalizados, incluidos los de `opencode.jsonc`. En Windows, el programa está en `%LOCALAPPDATA%\aiSuited\aisuited.exe` (Lite: `%LOCALAPPDATA%\aiSuited Lite\aisuited-lite.exe`).
- **Desinstalación.** `aisuited mcp desinstalar` quita el registro de esos agentes. Para Lite, usa `aisuited-lite` en las mismas órdenes. Hermes se edita por archivo (`config.yaml`). Cuando aiSuited edita directamente un archivo de configuración existente, deja al lado un respaldo `<archivo>.aisuited-<fecha>.bak`.
- **Configuración manual.** `aisuited mcp config` muestra las órdenes y bloques para los seis agentes y el JSON genérico `mcpServers` para otros clientes. Si la edición automática de un archivo falla, sigue las instrucciones que imprime el comando. La app de escritorio de ChatGPT comparte la configuración de Codex. Más ejemplos en <https://aisuited.app/agente.md>.
- **Edición sugerida.** `aisuited mcp config` consulta el sistema, la arquitectura, la RAM total y los procesadores lógicos disponibles del equipo donde se ejecuta. Sugiere aiSuited con al menos 7 GiB de RAM y 4 procesadores lógicos disponibles, o Lite con menos recursos o datos incompletos. La sugerencia es orientativa y el comando funciona cuando ya tienes una edición instalada.
- **AppImage.** `instalar` y `config` usan la ruta del archivo `.AppImage`. Si el usuario lo mueve, vuelve a registrar la nueva ruta.
- **Sin datos del jugador:** `aisuited mcp --ejemplo` sirve una biblioteca temporal con manos sintéticas.
- **Más prudente:** `--solo-lectura` quita las herramientas que escriben.
- **Otra carpeta de datos:** `--datos CARPETA` (o la variable `AISUITED_DATOS`) lee la biblioteca de otra carpeta de datos de aiSuited. Con `--ejemplo` o `--datos`, `abrir_en_replayer` no abre la app: usa `ver_mano`.
- **Desde el código fuente:** compila con `cargo build --release` y registra `target/release/aisuited mcp`.

Empieza con `estado` y `catalogo`. Los filtros usan el formato de la aplicación (campos en inglés, como `position`, `streetActions` o `stat`) y se combinan con `all`, `any` y `exclude`. Dentro de esas listas puedes nombrar un filtro guardado por su id. Antes de guardar un filtro o una estadística con `guardar_regla`, pruébalo con `probar_regla`. `listar_reglas` también muestra las reglas de la carpeta de personalización (`deLaCarpeta`), con el mismo id que en la aplicación; esas se cambian en su archivo de `reglas/`, no con `guardar_regla` ni `quitar_regla`. Para que el jugador vea una mano, usa `abrir_en_replayer`; para analizarla tú, `ver_mano`.

**Juego limpio.** Con el cliente de una sala de poker abierto, todas las herramientas responden que aiSuited está en pausa y no entregan datos. Es la misma comprobación que hace la aplicación. No intentes esquivarla ni reintentes en bucle: si una respuesta empieza con «aiSuited está en pausa», pídele al jugador que cierre la sala. aiSuited sirve para estudiar después de jugar, nunca como ayuda en tiempo real.

**Agentes en la nube.** Un agente que corre en los servidores de su proveedor (Claude Code en la web, Codex en la nube, ChatGPT en la web) no puede abrir el conector, que es un programa local. Ahí trabaja con el código y con manos sintéticas (`qa/fixtures/` o `python3 qa/generar.py muestras`).

## Issues y pull requests

- **Antes de abrir un issue**, busca si ya existe: `gh issue list --repo fastestShipper/aisuited --search "palabras"`.
- **Issues:** usa las plantillas (error, idea, tema). Con `gh`: `gh issue create --repo fastestShipper/aisuited`. Para un error, indica la versión, el sistema, la sala y el formato del historial, y adjunta una mano sintética que lo reproduzca, nunca una real.
- **Problemas de seguridad:** nunca en un issue público; ver [SECURITY.md](SECURITY.md).
- **Pull requests:** desde un fork o una rama, con un cambio por PR. Rellena la plantilla: qué cambia, cómo se probó (los tres comandos de arriba) y capturas con manos de ejemplo si cambia la interfaz. `gh pr create --repo fastestShipper/aisuited --fill`.
- **No se aceptan** cambios que quiten o debiliten la pausa de juego limpio, que den ayuda en tiempo real o que envíen datos de la biblioteca fuera de la computadora.
- Al enviar un aporte aceptas las condiciones de la sección 8 de [LICENSE](LICENSE). Más detalles en [CONTRIBUTING.md](CONTRIBUTING.md).

## Si eres un agente

- Trabaja en una rama, nunca directamente en `main`.
- No borres ni reescribas el historial ajeno.
- No ejecutes las pruebas pesadas si el usuario te pide no cargar su equipo: `cargo test --no-default-features` y `node --test "qa/*.test.cjs"` son livianas.
- Antes de terminar, revisa que tu cambio no añada conexiones, no toque la pausa de juego limpio y no incluya datos personales.
