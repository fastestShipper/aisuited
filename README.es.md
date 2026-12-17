# aiSuited

[English](README.md) · **Español** · [Português](README.pt.md)

Tracker gratuito para estudiar tus propias manos de poker después de jugar. Ewald Mahr (Spewtard), jugador, profesor y desarrollador, creó aiSuited por su cuenta con los comentarios de sus alumnos y amigos.

## Instalar

aiSuited viene en dos versiones, y cada una se instala por separado: **aiSuited**, con la interfaz completa, y **aiSuited Lite**, la interfaz Ultra Light (blanco y negro, sin transparencias ni animaciones) para computadoras con pocos recursos. Leen las mismas manos y calculan las mismas stats.

- [Guía de descarga en español](https://aisuited.net/descargar).
- Instalador para abrir y seguir los pasos: [última versión](https://github.com/fastestShipper/aisuited-descargas/releases/latest).
- Windows (PowerShell): `irm https://aisuited.net/install.ps1 | iex` · Lite: `irm https://aisuited.net/lite.ps1 | iex`
- Linux: `curl -fsSL https://aisuited.net/install.sh | sh` · Lite: `curl -fsSL https://aisuited.net/lite.sh | sh`

Los comandos comprueban la suma SHA-256 antes de instalar y no piden permisos de administrador.

## Buscar en tus manos

En **Resumen**, escribe «Muéstrame las manos donde pagué en el river y perdí.» o toca uno de los ejemplos. Con la biblioteca vacía, **Abrir cuatro manos de ejemplo** usa la muestra temporal incluida. La búsqueda lee las manos terminadas de todo el perfil local. Comprueba las condiciones y el recuento antes de elegir **Ver manos**. Puedes corregir la frase, editar el filtro o acotar la última consulta con «Ahora solo NLHE».

Si prefieres no escribir, **Armar con clics** te muestra una mesa: tocas tu asiento y el del rival, eliges las jugadas de cada calle y la frase se arma sola, por ejemplo «Abrí desde el CO y pagué el 3bet del BTN». Ves cuántas manos coinciden y puedes verlas, guardar el escenario o compartirlo. Una búsqueda entendida se abre con **Editar con clics**. [Captura](docs/0.3.5/es-constructor.png)

En **Resumen → Escenarios** puedes buscar por nombre, autor o condiciones y probar las 46 frases del [glosario en español](GLOSARIO.md). Después de buscar, elige **Guardar escenario** para reutilizar el filtro o **Compartir escenario** para copiarlo. Revisa el nombre y las fechas antes de enviarlo. El texto incluye las condiciones y el nombre, sin manos ni resultados. Quien lo reciba puede pegarlo en **Importar escenario**, revisar cuántas manos coinciden en su biblioteca y guardarlo incluso si todavía no tiene manos.

| Para revisar | Prueba con |
|---|---|
| Aperturas | «Mis opens desde el botón en MTT», «RFI HJ 20–30bb» |
| Guerra de ciegas | «SB da walk», «Completé la ciega chica», «Defendí BB contra BTN entre 20 y 40 ciegas» |
| Resubidas | «Hice 3bet con AKo», «Pagué el 3bet con damas», «Fold vs 3b desde CO» |
| Juego después del flop | «Fold BB vs c-bet flop», «Probe bet turn», «3bet pot, x/c flop y x/r turn» |

«BB vs BTN» incluye todas tus respuestas a la apertura del botón cuando la acción llega limpia a la ciega grande. «Defendí BB vs BTN» exige que hayas pagado o resubido. HJ se muestra como MP2 y LJ como MP1. «30bb» significa exactamente 30 ciegas iniciales. Para abarcar una muestra más amplia, escribe un intervalo como «20–40bb».

La búsqueda funciona en tu equipo sin IA ni conexión. Reconoce combinaciones del [glosario](GLOSARIO.md), incluida jerga en inglés y portugués, y expresiones básicas en alemán, chino y ruso. Si entiende parte de la frase, busca con lo que entendió y muestra qué quedó fuera. Si no puede aplicar una negación o distinguir quién jugó, detiene la búsqueda. El stack se mide al inicio de la mano. No calcula el stack efectivo, la burbuja ni el ICM. Revisa siempre las condiciones antes de ver las manos.

En **Enseñar una frase** puedes guardar un filtro con el nombre que tú uses. Por ejemplo, guarda «Pagué 2bb en el river y perdí» como «Mi repaso del domingo». En **Mis frases** puedes editar y compartir tus atajos. Consulta la versión y su fecha en **Ayuda → Acerca de aiSuited**.

## Compartir una decisión

Abre una mano terminada en **Replayer → Compartir mano**. En **Contenido**, elige una decisión para preguntar «¿Qué harías tú?» con todas las acciones anteriores. Tu respuesta, las cartas que faltan por salir y el desenlace quedan ocultos. Con **Mano completa con resultado** se incluyen también las acciones posteriores y el reparto. Ambas vistas muestran tus cartas. Se omiten nombres, identificadores, notas y cartas privadas de los demás.

Elige el diseño en la vista previa. **Clásico** destaca las cartas y los importes. **Mesa** sitúa tu asiento abajo en dorado, marca el botón con una D y muestra la posición, las fichas restantes y los aportes de la calle. Los jugadores retirados aparecen atenuados. En mesas de más de doce jugadores, la vista compacta identifica las posiciones y conserva el detalle en el historial. La aplicación recuerda el último diseño de cada perfil. Cambiarlo conserva la decisión, el tamaño y la unidad.

La cabecera muestra modalidad, jugadores, tamaño de mesa, nivel, ciegas y ante según los datos disponibles. Debajo de las cartas aparecen los stacks iniciales por posición, los aportes y la secuencia de cada calle con su bote de entrada. Una subida indica el total alcanzado en la calle. Un call indica el importe añadido. Los antes iguales de toda la mesa se agrupan por cantidad de jugadores. Puedes elegir entre ciegas grandes e importes originales. Si falta una ciega fiable se usan los importes originales.

Elige Instagram Stories (vertical), WhatsApp y Discord (cuadrado) o X (horizontal). Son formatos sugeridos. La acción larga se reparte en imágenes numeradas que puedes recorrer con **Anterior** y **Siguiente**. El menú del sistema permite compartir toda la serie o una imagen según el dispositivo. **Guardar todos los PNG** crea una carpeta nueva en el lugar que elijas. También puedes copiar la imagen visible o usar **Mostrar en carpeta** tras guardar. aiSuited genera los archivos localmente y no accede a tus cuentas.

## aiSuited 0.3.5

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
| `probar_frase`, `listar_vocabulario`, `guardar_frase`, `quitar_frase` | [Probar frases y gestionar atajos por perfil](skills/aisuited-vocabulario/SKILL.md) |
| `listar_marcas`, `marcar_decision`, `anotar_decision` | La cola de decisiones con sus etiquetas, notas y estados |

- **Solo local.** Habla con el agente por stdio (entrada y salida estándar), no abre conexiones de red y lee la biblioteca del perfil activo. Lo que el agente lea de tu biblioteca lo trata el proveedor de ese agente.
- **Escritura acotada.** Solo guarda filtros, estadísticas propias, atajos, marcas y notas. Con `--solo-lectura` no escribe nada. Si aiSuited está abierto, lo nuevo aparece al volver a su ventana.
- **Juego limpio.** El conector usa la biblioteca local. Sirve para estudiar manos terminadas, nunca como ayuda en tiempo real.

Para crear escenarios con un agente, pídele «Busca si ya tengo un filtro de calls perdidos en river en NLHE. Si falta, créalo y dime cuántas manos encuentra antes de guardarlo». La [guía para agentes](skills/aisuited-escenarios/SKILL.md) está incluida en el conector como recurso `aisuited://skills/aisuited-escenarios/SKILL.md`. Si el cliente solo admite herramientas, el agente puede pedirla a `catalogo` con `{"guia":"escenarios"}`. Para buscar por texto en las reglas usa `listar_reglas` con `{"buscar":"river NLHE"}`.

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
