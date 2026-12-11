# Cómo aportar a aiSuited

Gracias por querer mejorar aiSuited. Puedes aportar con código o sin él: contando un error, proponiendo una idea, compartiendo un tema o una regla, o probando una versión nueva.

## Sin escribir código

- **Desde la app:** Ayuda → **Pídele a spewtard**. Escribe lo que necesitas y, si quieres, adjunta capturas. Solo se envía lo que eliges.
- **En GitHub:** abre un issue con la plantilla que corresponda: «Algo no funciona», «Una idea» o «Proponer un tema». Revisa antes si ya existe uno igual.
- **Temas y reglas:** comparte la definición que da el botón **Compartir** de Apariencia o de «Mis filtros y estadísticas».

Nunca pegues historiales de manos reales ni capturas con nombres de jugadores. Usa las manos de ejemplo de Ayuda → Practicar o genera unas con `python3 qa/generar.py muestras`.

## Con código

1. Lee [AGENTS.md](AGENTS.md): reglas, compilación, pruebas y arquitectura. Si trabajas con un agente de programación, él también la leerá.
2. Para cambios grandes, abre antes un issue y cuenta qué quieres hacer.
3. Trabaja en una rama de tu fork: `git switch -c arregla-lector-wpn`.
4. Añade o ajusta las pruebas y pasa estas tres:

   ```sh
   cargo test --locked --no-default-features
   node --test "qa/*.test.cjs"
   cargo test --locked --workspace
   ```

5. Abre el pull request y rellena la plantilla.

### Lo que no se acepta

- Cambios que permitan usar la app con un cliente de poker abierto, que den información en tiempo real o que analicen a otros jugadores.
- Conexiones de red, analíticas o recursos remotos.
- Historiales reales, datos personales, claves o tokens.
- Código copiado de otro proyecto con una licencia incompatible.

### Si solo quieres cambiarlo para ti

No hace falta un PR. Pon tus temas, reglas, estilos y scripts en tu carpeta de personalización ([PERSONALIZACION.md](PERSONALIZACION.md)), o mantén una rama propia y rebásala en cada versión.

## Licencia de los aportes

Al enviar un aporte aceptas que se publique bajo la [Licencia Comunitaria de aiSuited](LICENSE) y das a Ewald Mahr permiso para usarlo en todas las ediciones de aiSuited (sección 8 de la licencia). Conservas tus derechos de autor y tu nombre queda en el historial del repositorio. [Resumen de la licencia](LICENCIA.md).

## Seguridad

Si encuentras una vulnerabilidad, no abras un issue público: sigue [SECURITY.md](SECURITY.md).
