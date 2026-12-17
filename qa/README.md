# Prueba de escritorio de aiSuited

El recorrido usa el ejecutable empaquetado, los controles de la interfaz y el selector de archivos del sistema. `generar.py` produce cuatro manos ficticias. Dos son NLHE y dos PLO4, con una pérdida y una ganancia en cada modalidad. La misma muestra va primero como TXT y después como ZIP.

## Linux

Requiere Python 3.10 o posterior, WebKitWebDriver, xdotool, Xvfb, D-Bus e ImageMagick para capturar la ventana. Sobre una instalación de prueba en Linux:

```sh
dbus-run-session -- xvfb-run -a python3 -B qa/e2e.py --binary /usr/bin/aisuited --results qa/resultados-linux
```

El programa de prueba crea los directorios Home y XDG de la aplicación en un perfil temporal. Para volver a ejecutar la prueba, indica otra carpeta de resultados.

Añade `--linux-native-drop` al comando para habilitar una comprobación separada de arrastre nativo. Tras reabrir la app, una ventana GTK de QA entrega el TXT con `text/uri-list`. La prueba exige que aparezcan cuatro duplicadas y se conserven las cuatro manos originales. Si se solicita, un fallo en esta comprobación hace fallar la ejecución.

### aiSuited Lite

`qa/lite-linux.py EJECUTABLE RESULTADOS` prueba el ejecutable de Lite compilado (`aisuited-lite`, por ejemplo con `npx @tauri-apps/cli@2.13.0 tauri build --config tauri.lite.conf.json --no-bundle` desde `escritorio/`). Corre el recorrido general con `--lite`, la búsqueda por frases (`busqueda.py`), Escenarios (`escenarios.py`) y Compartir mano (`historias.py`) con la interfaz Ultra Light. Además guarda una serie de imágenes numeradas con el selector de carpetas de GTK y comprueba que Lite usa su propio identificador y su carpeta de datos, que la interfaz Ultra Light sigue fija al reabrir y que su conector se registra como `aisuited-lite`. Usa la misma sesión que el recorrido de Linux y deja `lite.json` con el resultado de cada paso. Un tercer argumento opcional elige pasos: `general,busqueda,escenarios,compartir_mano,serie,identidad`.

## Windows

Instala aiSuited y el runtime de Microsoft Edge WebView2. Ejecuta en una sesión gráfica desbloqueada con un usuario descartable de QA y Windows PowerShell. Evita abrir aiSuited con ese usuario antes de la prueba. Conserva juntos `e2e.py`, `control.py`, `selector-win.ps1` y `generar.py`. Se requiere Python 3.10 o posterior.

```powershell
py -3 -B .\e2e.py --binary 'C:\ruta\aisuited.exe' --results 'C:\ruta\resultados-win'
```

El controlador usa el puerto local de WebView2 habilitado para el ejecutable de prueba y automatiza el selector con Windows UI Automation. La biblioteca sintética se conserva en AppData del usuario descartable. Usa un perfil nuevo de Windows para cada ejecución.

En el escritorio gráfico de un runner desechable, `--windows-native-drop` añade un arrastre real desde una ventana auxiliar y verifica los cuatro IDs después de recibir el archivo. El paso de reposo reutiliza el perfil WebView2 de la prueba y guarda el consumo de CPU y memoria durante cinco minutos.

`compartir-windows.py` prueba Compartir mano, la búsqueda por frases y Escenarios con el mismo controlador. Importa por el selector nativo las cuatro manos de práctica y una mano sintética de seis jugadores cuya mano completa ocupa varias imágenes. Comprueba Guardar PNG con un nombre escrito sin `.png` y la serie guardada en una carpeta: lee cada PNG y su tamaño. También comprueba Copiar imagen en el portapapeles de Windows, Mostrar en carpeta con `Shell.Application` (la carpeta abierta y el archivo seleccionado) y si la app ofrece el menú de compartir del sistema. Corre con el usuario del escritorio, porque el Explorador y el portapapeles son los de esa sesión. Si el proceso es elevado, el puerto local de WebView2 se pasa por la política `HKLM` solo durante la prueba. Cada paso se registra aunque falle otro:

```powershell
python -B .\compartir-windows.py --binary 'C:\ruta\aisuited.exe' --results 'C:\ruta\compartir' [--lite]
```

El flujo «Validar el escritorio en Windows» compila aiSuited y aiSuited Lite, y corre en las dos ediciones el recorrido con un usuario sin permisos y esta prueba. Con `existing_build` reutiliza los instaladores de una ejecución anterior de la misma rama si el programa no cambió. Con `solo_compartir` compila e instala, pero solo corre esta prueba. Si una llamada a WebView2 no responde, el informe muestra las últimas llamadas y qué seguía respondiendo. Para traer la app al frente no se usa Alt: un Alt suelto pone la ventana en modo menú y congela WebView2.

Si Actions no puede guardar el artefacto (por ejemplo, con la cuota de almacenamiento llena), la evidencia queda en el registro del trabajo. Se recupera así:

```sh
gh run view <ejecución> -R fastestShipper/aisuited-dev --log > registro.txt
python3 -I qa/evidencia-al-registro.py recuperar registro.txt evidencia
```

## Acerca de y actualización

`qa/acerca-linux.py EJECUTABLE RESULTADOS [--lite]` abre la app con un HOME de prueba y comprueba «Acerca de aiSuited» (versión, fecha, edición, sistema y commit), que «Ver si hay una versión nueva» le pasa `https://aisuited.net/descargar` al navegador del sistema (un `xdg-open` de prueba la anota) y el aviso de versión vieja. `AISUITED_PRUEBA_HOY=AAAA-MM-DD` simula la fecha de hoy solo para estas pruebas: con 30 días no avisa, con 35 sí, «Ahora no» lo calla 7 días y con el reloj atrasado no avisa. Deja capturas en español e inglés.

`qa/actualizar.py` prueba una actualización real en tres pasos. El paso `llenar` abre la versión instalada, importa manos sintéticas y llena la configuración (idioma, tema propio, filtros, un escenario, una stat propia, el orden de «Mis números», un segundo perfil, una decisión marcada con nota, una frase enseñada solo en su perfil, copias de seguridad y el «Ahora no»); después se instala la versión nueva como lo haría el jugador y `ensenar` verifica la actualización, abre los escenarios de antes en el armado con clics y guarda uno nuevo tocando la mesa y las jugadas. Se reinstala la nueva versión y `comprobar` compara todo, incluida la frase en Mis frases y su filtro al buscar, y que el escenario armado con clics vuelve igual al abrirlo. En Linux, `--perfil` es el HOME de prueba; aiSuited y Lite en el mismo HOME prueban además que no se pisan. El flujo manual `validar-windows.yml` con `solo_actualizar` lo corre con la 0.3.4 publicada y la versión de la rama: instalador de Windows encima del viejo y desinstalación sin borrar datos, y en Linux el .deb, el AppImage y el .rpm (Fedora 41).

## Resultados

`resultado.json` identifica la plataforma, el escenario, los pasos, el tiempo y la evidencia de cada comprobación. Las PNG muestran el recorrido dentro de la app. Ante un fallo se intenta guardar la pantalla y el texto visible. El código de salida es cero cuando pasan todas las comprobaciones y uno si falla una.

Los tiempos de automatización incluyen el controlador, la interacción con la interfaz y el sondeo hasta observar el resultado. En la importación incluyen el uso del selector nativo. En la primera apertura del replay se mide hasta ver la modalidad y las cartas correctas. Cuando está disponible, Navigation Timing registra también el tiempo del evento DOMContentLoaded. Las cifras describen la ejecución del runner y su muestra de cuatro manos. Los registros y capturas se guardan como evidencia privada.

## Capacidad del escritorio Linux

La prueba `biblioteca_personal_sintetica` admite `AISUITED_BIBLIOTECA_PRUEBA` para conservar una base sintética nueva. Rechaza una ruta que ya existe. Con `AISUITED_MANOS_PRUEBA=1000000`, esa base sirve de entrada a `qa/perf/volumen-grafico.py EJECUTABLE BASE RESULTADOS` dentro de una sesión Xvfb. El script trabaja en una copia temporal, mide el resumen inicial, su curva visible, diez cambios del filtro de river y veinte acciones del replayer. Por defecto incluye cinco minutos de reposo en el mismo perfil.

`qa/perf/filtros-grafico.py EJECUTABLE BASE RESULTADOS` usa la misma base y la misma sesión Xvfb para medir los filtros que leen la pila, el bote y las subidas preflop (stack inicial en bb, bote mínimo y bote 3bet) y tres frases de búsqueda que los combinan. Como referencia usa dos filtros de 0.3.2: river y SB, que coincide con todas las manos de la base sintética. Por cada caso registra el tiempo hasta ver el recuento de la frase, la lista y el resumen de «Ver manos», la vuelta a Inicio, la respuesta a un clic mientras la biblioteca trabaja, el mayor bloqueo del hilo de la interfaz, la memoria y la CPU. Con una base anterior a la 0.3.3, mide también la pasada por lotes que completa esos datos al abrirla. Acepta `--lite`, `--repeticiones N` y `--casos`.

La prueba adicional `qa/biblioteca-grafica-linux.py EJECUTABLE RESULTADOS` usa el selector nativo GTK con AT-SPI, `xdotool`, Python con `pyatspi` y una sesión gráfica desechable en inglés. Comprueba la incorporación de una mano al reabrir una carpeta, la restauración de la copia anterior y la exportación del resultado a CSV.

## Personalización en Linux

`qa/personalizacion-linux.py EJECUTABLE RESULTADOS` abre la app con una carpeta de personalización de prueba (un tema, una regla, una hoja de estilo, un script que intenta conectarse a internet, otro que falla y un archivo con un nombre inválido) y comprueba que todo se carga por el protocolo `aisuited-personal`, que el script no puede salir a la red, que los errores se explican en Ayuda → Personalización y que `AISUITED_SIN_PERSONALIZACION=1` no carga nada. Necesita lo mismo que el recorrido de Linux:

```sh
dbus-run-session -- xvfb-run -a python3 -B qa/personalizacion-linux.py target/debug/aisuited qa/resultados-personalizacion
```

Las pruebas sin interfaz de la misma capa están en `escritorio/tests/personalizacion.rs` y `qa/personalizacion-ui.test.cjs`.

## Conector MCP

Las pruebas de `escritorio/src/mcp/` y `escritorio/tests/mcp_*.rs` cubren cada herramienta con manos sintéticas. También cubren la revisión de historiales con otro programa abierto y el binario hablando por stdio. Dos pruebas más usan la aplicación instalada:

- **Linux:** `qa/mcp-escritorio-linux.py` abre la ventana real con `--mano` y comprueba la mano y el paso del replayer. También comprueba que una estadística guardada por el conector con la ventana abierta aparece al volver a ella, y que `abrir_en_replayer` abre una ventana nueva. Usa la misma sesión gráfica desechable que `e2e.py` y una biblioteca sintética, como la de `biblioteca_personal_sintetica`:

  ```sh
  dbus-run-session -- xvfb-run -a python3 -B qa/mcp-escritorio-linux.py --binary target/debug/aisuited --library BIBLIOTECA --results RESULTADOS
  ```

- **Windows:** `qa/mcp-windows.ps1 -Binary aisuited.exe` arranca el ejecutable instalado como lo hace un agente: por tuberías y sin consola. Lo corre el flujo «Validar el escritorio en Windows».

## Idiomas

`qa/idiomas.test.cjs` revisa la tabla de traducciones: cada fila trae los cinco idiomas, todo el texto de `index.html` tiene traducción (también `placeholder`, `title` y `aria-label`), Curva, Marcas, Perfiles y el lector usan el mismo término que la tabla general, y WikiPoker trae el glosario y las guías de salas en inglés y portugués con los mismos términos que el español. Corre sin el ejecutable, con las demás: `node --test "qa/*.test.cjs"`.

`qa/idiomas-linux.py` recorre el ejecutable en inglés y portugués con las cuatro manos de práctica: vistas principales, replayer, Ayuda, «Pídele a spewtard», WikiPoker, Curva de resultados, Decisiones marcadas y Biblioteca con Perfiles. Guarda una captura por paso y lista lo que siga en español. En alemán comprueba que WikiPoker se lea en inglés con su aviso. Usa los mismos requisitos que la prueba de Linux:

```sh
dbus-run-session -- xvfb-run -a -s '-screen 0 1440x900x24' python3 -B qa/idiomas-linux.py --binary /usr/bin/aisuited --results qa/resultados-idiomas
```
