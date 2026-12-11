# Personalizar aiSuited sin perder tus cambios al actualizar

aiSuited lee al arrancar una **carpeta de personalización** que es tuya. Ahí van tus temas, tus filtros y estadísticas, tus estilos y tus scripts. Esa carpeta no forma parte del código ni del instalador, así que **ni `git pull` ni una actualización la pisan**.

## Dónde está

Abre **Ayuda → Personalización**: ahí ves la ruta, la puedes copiar y ves qué archivos se cargaron y cuáles se omitieron y por qué.

| Cómo usas aiSuited | Carpeta |
|---|---|
| Instalado (Windows) | `%APPDATA%\<identificador>\personalizacion\` |
| Instalado (Linux) | `~/.local/share/<identificador>/personalizacion/` |
| Instalado (macOS) | `~/Library/Application Support/<identificador>/personalizacion/` |
| Clon del repo, compilando en modo desarrollo | `custom/` en la raíz del repo, si existe (git la ignora) |
| Cualquiera, con otra ruta | la que indiques en la variable `AISUITED_PERSONALIZACION` |

`<identificador>` es el `identifier` de `escritorio/tauri.conf.json`. La carpeta se crea sola en el primer arranque, con un `LEEME.txt` y las cuatro subcarpetas. aiSuited Lite usa su propio identificador, así que tiene su propia carpeta.

Para arrancar **sin ninguna personalización** (modo seguro), abre la app con `AISUITED_SIN_PERSONALIZACION=1`.

Instalar una versión nueva, reinstalar o desinstalar con `install.sh --desinstalar` no la toca. Solo se borra si la borras tú o si, al desinstalar en Windows, marcas la casilla para borrar los datos de la aplicación (que también borra tu biblioteca).

## Qué puedes poner

```
personalizacion/
├── temas/      *.json  paletas de colores
├── reglas/     *.json  filtros y estadísticas propias
├── estilos/    *.css   hojas de estilo encima del tema
└── scripts/    *.js    extensiones de la interfaz
```

- Los nombres usan letras sin tildes, números, punto, guion y guion bajo, y terminan en la extensión de su carpeta: `mi-tema.json`, `10-tarjetas.css`.
- Cada archivo pesa como máximo 256 KB. Se leen hasta 64 por carpeta, en orden alfabético.
- Después de cambiar un archivo, cierra y vuelve a abrir aiSuited.

### temas/

El mismo formato que las paletas oficiales de [`ui/temas/`](ui/temas/) (`aiSuited.palette/v1` o `v2`). Aparecen en **Ayuda → Apariencia**, después de las oficiales. Al elegir una se abre la vista previa y, al guardarla, queda en «Mis temas».

```json
{
  "schema": "aiSuited.palette/v2",
  "name": "Noche ámbar",
  "author": "Tu nombre",
  "license": "CC0-1.0",
  "version": "1",
  "colors": { "background": "#14110f", "foreground": "#f4ede4", "accent": "#ffb547",
              "green": "#7bd88f", "red": "#ff6b6b" }
}
```

### reglas/

Un filtro o una estadística por archivo, con el mismo formato que **Compartir** en «Mis filtros y estadísticas» (`aiSuited.study-rule/v1`). Aparecen en ese panel, bajo «De tu carpeta de personalización». Las estadísticas se activan en **Mis números** y conservan su lugar entre arranques. Estas reglas no se guardan en la biblioteca: el archivo es la fuente, y para quitar una regla borras su archivo. El conector MCP (`aisuited mcp`) también las lee, con el mismo id, para usarlas en búsquedas y números; no las cambia.

```json
{
  "schema": "aiSuited.study-rule/v1",
  "kind": "stat",
  "name": "Call de BB contra robo de BTN",
  "description": "De las veces que BTN abrió y yo estaba en BB, cuántas pagué.",
  "author": "Tu nombre",
  "base": { "stat": "bbCallBtnSteal", "sample": "opportunities" },
  "event": { "stat": "bbCallBtnSteal", "sample": "cases" }
}
```

```json
{
  "schema": "aiSuited.study-rule/v1",
  "kind": "filter",
  "name": "Check-call flop, check-raise turn",
  "filter": { "streetActions": { "flop": "xc", "turn": "xr" } }
}
```

### estilos/

Hojas CSS que se cargan después de las de la app; si dos reglas empatan, gana la tuya. Las variables del tema (`--accent`, `--text`, `--raised`, etc.) están en `ui/study.css` y `ui/vidrio.css`.

```css
/* estilos/10-tarjetas.css: tarjetas de estadísticas más compactas */
.stat-card { padding: .6rem .8rem; border-radius: 10px; }
.stat-card .stat-value { font-size: 1.6rem; }
```

### scripts/

JavaScript que corre en la ventana de aiSuited cuando la interfaz ya está lista, uno tras otro y en orden alfabético. Usa la API `window.aiSuited`:

| Función | Qué hace |
|---|---|
| `aiSuited.version` | Versión de la API (hoy `1`). Cambia solo si algo deja de ser compatible. |
| `aiSuited.alListo(fn)` | Llama a `fn(aiSuited)` cuando la app y todos los scripts cargaron. |
| `aiSuited.alReporte(fn)` | Llama a `fn(reporte)` cada vez que se dibuja el resumen. |
| `aiSuited.alCambiarBiblioteca(fn)` | Llama a `fn()` cuando cambian las manos de la biblioteca, por ejemplo al importar. |
| `aiSuited.seleccion()` | El filtro de la selección actual. |
| `aiSuited.aplicarFiltro(filtro, titulo)` | Cambia la selección a ese filtro. |
| `aiSuited.contarManos(filtro)` | Promesa con el número de manos que cumplen el filtro. |
| `aiSuited.reporte(filtro)` | Promesa con el reporte (estadísticas y grupos) de ese filtro. |
| `aiSuited.manos(filtro, {desde, limite})` | Promesa con hasta 100 manos de ese filtro. |
| `aiSuited.registrarRegla(regla, nombre)` | Añade un filtro o estadística para esta sesión, como los de `reglas/`. |
| `aiSuited.registrarTema(paleta, nombre)` | Añade un tema a la galería de Apariencia. |
| `aiSuited.agregarAccion(texto, alPulsar)` | Añade un botón en **Ayuda → Personalización**. |
| `aiSuited.abrirPanel(titulo)` | Abre un panel y devuelve su elemento para que dibujes dentro. |
| `aiSuited.crear(etiqueta, texto, clase)` | Crea un elemento HTML con texto y clase. |
| `aiSuited.traducir(texto, ...valores)` | Traduce un texto de la interfaz al idioma activo. |
| `aiSuited.idioma()` / `aiSuited.carpeta()` | Idioma activo y ruta de la carpeta. |

Los filtros usan las mismas claves que las reglas (`game`, `format`, `site`, `position`, `stake`, `currency`, `tournament`, `outcome`, `startingHand`, `streetActions`, `stat`, `sample`, `riverCallLost`, `from`, `to`, `all`, `any`, `exclude`). La API rechaza cualquier otra.

```js
// scripts/river-pagado.js: un botón que muestra cuántas veces pagaste el river y perdiste.
aiSuited.alListo(api => {
  api.agregarAccion("River pagado y perdido", async () => {
    const total = await api.contarManos({});
    const pagados = await api.contarManos({ riverCallLost: true });
    const panel = api.abrirPanel("River pagado y perdido");
    panel.append(api.crear("p", `${pagados} de ${total} manos`));
  });
});
```

**Lo que debes saber de los scripts:**

- Tienen los mismos permisos que la interfaz: pueden leer tu biblioteca. Instala solo scripts que entiendas o que vengan de alguien de confianza.
- **No pueden conectarse a internet ni cargar nada de fuera**: la política de contenido de la app solo permite cargar estilos y scripts desde tu carpeta, y las conexiones solo van a la propia app.
- **No pueden saltarse la pausa de juego limpio**: la comprobación del cliente de poker la hace el programa antes de cada consulta, no la interfaz.
- Si un script falla, el error aparece en **Ayuda → Personalización** y el resto de la app sigue funcionando.
- Lo que no está en la tabla de arriba es interno y puede cambiar en cualquier actualización.

## Si quieres cambiar el código

Si lo que necesitas no cabe en la carpeta, cambia el código **en una rama tuya** y rebásala cuando haya una versión nueva:

```sh
git clone https://git.aisuited.net/aisuited aisuited && cd aisuited
git switch -c mi-version
# ... tus cambios y tus commits ...
git fetch origin && git rebase origin/main   # cada vez que quieras actualizar
```

Mientras más cosas vivan en la carpeta y menos en tu rama, menos conflictos tendrás al rebasar. Si tu cambio sirve a más gente, propónlo: ver [CONTRIBUTING.md](CONTRIBUTING.md).

## Compartir lo que hiciste

Tus temas, reglas, estilos y scripts son tuyos y los compartes como quieras ([LICENCIA.md](LICENCIA.md)). Para proponer un tema oficial, usa la plantilla «Proponer un tema» de los issues o un PR con el archivo en `ui/temas/`. Si compartes capturas, usa manos de ejemplo.
