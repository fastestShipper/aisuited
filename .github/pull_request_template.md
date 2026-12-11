## Qué cambia

<!-- Qué nota el jugador con este cambio. Si cierra un issue: «Cierra #123». -->

## Cómo se probó

- [ ] `cargo test --locked --no-default-features`
- [ ] `node --test "qa/*.test.cjs"`
- [ ] `cargo test --locked --workspace`
- [ ] Probado en la app con manos de ejemplo (añade capturas si cambia la interfaz)

## Antes de enviar

- [ ] No añade conexiones de red, analíticas ni recursos remotos.
- [ ] No cambia ni debilita la pausa con el cliente de poker abierto, ni analiza a otros jugadores.
- [ ] No incluye historiales reales, datos personales, rutas personales, claves ni tokens.
- [ ] Los textos están en español claro y dicen «aiSuited».
- [ ] Acepto que mi aporte se publique bajo la Licencia Comunitaria de aiSuited (sección 8 de LICENSE).
