"use strict";

// Una búsqueda nueva abarca la biblioteca del perfil. Solo «Ver manos»
// sustituye la selección. No se guarda un historial de lo escrito.
(() => {
  const input = byId("ask-input"), result = byId("ask-result");
  const matches = byId("ask-matches");
  let generation = 0, previous = "";

  function clear() {
    generation++;
    result.replaceChildren();
    matches.replaceChildren();
  }

  function edit() {
    input.focus();
    input.select();
  }

  async function submit() {
    clear();
    const current = generation;
    const query = ampliarConsulta(input.value, previous);
    sugerencias(query);
    const warning = {};
    const filter = consultaLocal(query, new Date(), warning);
    if (!filter) {
      previous = "";
      const message = warning.resto
        ? tr("No reconocí «{0}». No apliqué ningún filtro.", warning.resto)
        : tr("Revisa las condiciones. No entendí la frase completa.");
      result.append(element("span", message), control("Corregir", edit, "tonal"),
        control("Crear filtro", () => openBuilder(), "text-action"));
      return;
    }

    input.value = query;
    previous = "";
    const understood = element("span", tr("Entendí «{0}».", resumenConsulta(filter)));
    result.append(understood, element("span", tr("Calculando muestra…")));
    try {
      const count = await countHands(filter);
      if (current !== generation) return;
      previous = query;
      result.replaceChildren(understood, element("strong",
        count ? selectionCount(count) : tr("Sin manos para esta selección.")));
      if (count) result.append(control("Ver manos", () => {
        setBase(filter);
        showView("manos", true);
      }, "primario"));
      result.append(control("Corregir", edit, "tonal"),
        control("Editar filtro", () => openBuilder({filter}), "text-action"));
      const scenario={name:resumenConsulta(filter).slice(0,90),filter};
      result.append(control("Guardar escenario", () => openBuilder(scenario, r=>abrirEscenarios(r.name,"mine")), "tonal"),
        control("Compartir escenario", () => compartirEscenario(scenario), "tonal"));
    } catch {
      if (current === generation) result.replaceChildren(understood, element("span", tr("No se pudo cargar el reporte.")));
    }
  }

  byId("ask-form").addEventListener("submit", event => {
    event.preventDefault();
    void submit();
  });
  // Las coincidencias de título siempre requieren una elección explícita.
  // Un nombre comunitario no debe reemplazar la interpretación de la frase.
  function sugerencias(texto) {
    matches.replaceChildren();
    if(textoEscenario(texto).length<2) return;
    const found=escenariosBuscados(texto,"mine");
    if(!found.length) return;
    matches.append(element("span",tr("Mi colección")));
    for(const r of found.slice(0,3)) {
      matches.append(control(r.name,()=>revisarEscenario(r,()=>abrirEscenarios(texto,"mine")),"text-action",false));
    }
    if(found.length>3) matches.append(control("Todos",()=>abrirEscenarios(texto,"mine"),"text-action"));
  }
  byId("ask-library").onclick=()=>abrirEscenarios();
  input.addEventListener("input", () => {
    clear();
    sugerencias(input.value);
  });
  for (const button of byId("ask-examples").querySelectorAll("button")) {
    button.addEventListener("click", () => {
      input.value = button.textContent.trim();
      void submit();
    });
  }
  byId("ask-sample").onclick = () => byId("practice-try").click();
  for (const event of ["library-changed", "study-error"]) {
    window.addEventListener(event, () => { previous = ""; clear(); });
  }
})();
