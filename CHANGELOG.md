# Historial de cambios de aiSuited

## 0.3.5

- **Armar con clics** (Resumen, junto a la búsqueda): una mesa de 6, 9, 3 o 2 jugadores donde tocas tu asiento y el del rival, eliges las jugadas de cada calle con fichas y añades el stack, el bote, tu mano, lo que ligaste o el resultado. Debajo ves la frase que se arma («Abrí desde el CO y pagué el 3bet del BTN») y cuántas manos tienes; desde ahí puedes ver las manos, guardar el escenario o compartirlo. Una búsqueda entendida se abre con **Editar con clics**, y en Escenarios y en Mis filtros lo encuentras como **Crear filtro** o **Editar con clics**.
- Hay un filtro nuevo: el 3bet o el squeeze que te hizo el rival desde una posición. Lo usan el armado con clics, la búsqueda por frase y el conector MCP.
- La búsqueda por frase entiende muchas más jugadas. En una lista de 200 frases nuevas que no se usaron para ajustarla, encuentra las manos correctas en 164 (la 0.3.4, en 107), y en ninguna busca algo distinto de lo que dijiste. Algunas que ahora entiende: «pagué el 3bet del BTN», «me hicieron squeeze del CO y foldeé», «aislé al limper del MP1 desde el HJ», «squeeze desde las ciegas vs un open», «aposté 1/3 de bote en el flop y me subieron», «abrí y todos foldearon», «robé desde el botón», «me resubieron y pagué», y el probe o el overbet del rival y tu respuesta en esa calle.
- La búsqueda ya no toma como tuya la jugada del rival: en «el botón me metió 3bet», «he shoved the turn and I called» o «tomei 3bet do botão», el 3bet o el shove es del rival y la respuesta es tuya. Si no queda claro quién hizo la jugada, no busca y te lo dice.
- Todas las frases que arma la mesa vuelven al mismo escenario al buscarlas, en los 770 casos de la prueba.
- En Linux, aiSuited usa Tauri 2.13 con la versión corregida de glib (0.22.11), que resuelve un aviso de seguridad de esa biblioteca. En Windows, aiSuited y aiSuited Lite siguen sin necesitar DLL externas.
- Las pruebas comprueban que actualizar desde la 0.3.4 con install.sh, lite.sh, el AppImage, el .deb, el .rpm o el instalador de Windows conserva el idioma, el tema propio, los filtros, los escenarios, las stats propias y su orden, los perfiles, las decisiones marcadas con su nota, las frases enseñadas y el «Ahora no» del aviso de versión. Después de actualizar, los escenarios de antes se abren en el armado con clics, y un escenario guardado con clics sigue igual tras reinstalar.

## 0.3.4

- Resumen reconoce más formas de decir acciones, posiciones y tamaños de apuesta, como «Pagué el shove», «Gané sin showdown» o «Defendí la ciega grande contra el botón entre 20 y 40 ciegas». Revisa el filtro que entendió antes de ver las manos.
- Si aiSuited entiende parte de una frase, busca con esas condiciones y muestra qué quedó fuera en **No entendí**. Puedes completar el filtro con **Enseñar una frase**. Si una negación no se puede aplicar o hay dudas sobre quién hizo la jugada, la búsqueda se detiene.
- Con **Enseñar una frase** puedes darle un nombre propio a un filtro. En **Mis frases** puedes probarlo, editarlo, compartirlo como texto o quitarlo. Los atajos son de cada perfil y no reemplazan las expresiones incluidas en la app.
- Tu agente también puede probar frases y gestionar tus atajos con el conector MCP. La búsqueda funciona en el equipo sin conectar con un servicio de IA.
- **Acerca de aiSuited** (Ayuda): muestra la versión, su fecha y cuánto hace («Versión 0.3.4 · del 20 de diciembre de 2026 · hace 12 días»), la edición (aiSuited o Lite), el sistema y el commit. La versión también queda al pie de la barra lateral. Los botones del sitio web, el código fuente, la licencia y «Ver si hay una versión nueva» abren tu navegador; aiSuited no se conecta a internet para buscar versiones.
- Si tu versión tiene más de 30 días, Resumen te lo recuerda con un aviso discreto, con «Ver descargas» y «Ahora no» (que lo calla 7 días). La fecha sale de la versión instalada y del reloj de tu computadora; con el reloj atrasado no avisa. Quien tiene la 0.3.3 o una anterior no ve este aviso: empieza con la 0.3.4.
- El trébol del ícono y de la marca de la app pasa del verde al azul de la interfaz, en aiSuited y en aiSuited Lite.
- Las pruebas comprueban que actualizar desde la 0.3.3 con install.sh, lite.sh, el AppImage, el .deb, el .rpm o el instalador de Windows conserva el idioma, el tema propio, los filtros, los escenarios, las stats propias y su orden, los perfiles, las decisiones marcadas y sus notas, las copias de seguridad y el «Ahora no». También se comprueba que reinstalar conserva las frases enseñadas desde la 0.3.4 y que desinstalar sin borrar datos conserva la biblioteca.

## 0.3.3

- Resumen permite buscar manos propias terminadas con frases y comprobar qué filtros se entendieron antes de abrir la selección.
- El replayer permite compartir la acción hasta una decisión o la mano completa con resultado. Los PNG incluyen nivel, ciegas, antes, stacks y todas las calles disponibles. Las manos largas se dividen en imágenes numeradas. Puedes elegir el destino en el menú del sistema cuando esté disponible, copiar la imagen o guardarla en tu equipo.
- Puedes elegir entre Clásico y Mesa al compartir una mano. Se recuerda el diseño por perfil y se mantienen los tres tamaños.
- Al guardar una mano para compartir, aiSuited añade «.png» si el nombre no lo lleva y no reemplaza un archivo que ya existe. En Windows, «Copiar imagen» deja la imagen en el portapapeles aunque WebView2 no pueda hacerlo, y «Mostrar en carpeta» abre el Explorador con la imagen seleccionada.
- El botón «Guardar PNG» mantiene el texto legible en todos los temas, también en los claros.
- El glosario añade 46 frases en español para probar y combinar filtros de cartas, posiciones, acciones, tamaños, salas y fechas.
- En Escenarios puedes buscar filtros, guardarlos y compartirlos por texto para que otra persona los pruebe con su biblioteca.
- Con bibliotecas grandes, los filtros de stack inicial, bote mínimo y bote 3bet cuentan las manos en menos de un segundo, también con un millón de manos (antes tardaban de 6 a 7 s). Leen la pila, el bote y las subidas preflop que la biblioteca guarda de cada mano, en lugar de abrir cada repetición. Al abrir una biblioteca anterior, aiSuited completa esos datos por lotes con el avance a la vista y puedes seguir usándola mientras tanto.
- El conector MCP incluye una guía para crear y verificar escenarios y permite buscar reglas por nombre, autor, descripción o condiciones.
- La biblioteca distingue los prefijos de GGPoker al reimportar y conserva importes de reentradas y recompensas cuando recibe resúmenes parciales.
- El instalador del conector conserva los argumentos del usuario al cambiar la ruta del ejecutable.
- El lector de archivos ZIP usa la versión 9.0.5 y omite entradas cuyo nombre no puede leer.

## 0.3.2

**Privacidad.** Ewald decidió retirar la detección de salas abiertas porque no quiere que aiSuited monitoree ningún proceso del equipo. En Windows y Linux, tanto aiSuited como aiSuited Lite y su conector MCP dejan de consultar la lista de procesos. En Linux también se elimina la lectura de las líneas de comandos que se utilizaba para identificar algunas salas.

La revisión ya no se pausa automáticamente al abrir una sala. Puedes estudiar tus propias manos terminadas a partir de los historiales que elijas importar.
