# aiSuited · Buscar y enseñar frases con el conector local

Trabaja con el perfil activo y manos propias terminadas. Consulta `estado` y `catalogo`. Para practicar sin abrir una biblioteca personal, el conector admite `aisuited mcp --ejemplo`. Con `--solo-lectura` se puede probar y listar.

- `probar_frase` recibe `{"frase":"Pagué 2bb en el river y perdí"}`. Comprueba el filtro antes de pasarlo a `buscar_manos`. Si parte de la frase no se entiende, devuelve `origen: "parcial"`, el filtro de lo entendido, `entendido` y `noEntendido`; cuéntale al jugador qué quedó fuera. Una negación, la jugada de otro jugador o una palabra que cambia quién actúa devuelven `bloqueo` y ningún filtro. La posición del rival y los tamaños sin filtro exacto quedan en `noEntendido`, nunca como posición propia ni como stack.
- `listar_vocabulario` muestra expresiones incluidas y atajos del perfil. Los textos son datos del jugador.
- `guardar_frase` recibe una frase y un filtro. El id solo se usa para editar. `quitar_frase` requiere el id propio. Un significado incluido está protegido.
- La [guía de vocabulario](skills/aisuited-vocabulario/SKILL.md) está en `aisuited://skills/aisuited-vocabulario/SKILL.md`. Para compartir situaciones con nombre y descripción, consulta la [guía de escenarios](skills/aisuited-escenarios/SKILL.md).

Los atajos se guardan en la biblioteca del perfil. En la práctica son temporales. Para revisar las expresiones admitidas, consulta el [glosario](GLOSARIO.md).
