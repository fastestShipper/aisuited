# Historial de cambios de aiSuited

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
