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
    let filter = consultaLocal(query, new Date(), warning);
    let analysis = null;
    if(!filter && query) {
      try {
        const hit=await vocabulario("probar_frase",{frase:query});
        if(current!==generation)return;
        if(hit.origen==="propio")filter=hit.filtro;
      } catch {
        if(current===generation)result.append(element("span",tr("No se pudo abrir el vocabulario.")));
        return;
      }
    }
    // Sin frase propia: se busca con lo que se entendió y se dice en voz alta lo que quedó fuera.
    if(!filter && query) {
      analysis = analizarFrase(query, new Date());
      filter = analysis.filtro;
    }
    if (!filter) {
      previous = "";
      result.append(element("span", mensajeSinFiltro(analysis, warning)), control("Corregir", edit, "tonal"),
        control("Crear filtro", () => openBuilder(), "text-action"),
        control("Enseñar una frase",()=>editarAtajo({frase:query}),"tonal"),
        control("Armar con clics", () => abrirConstructor(), "tonal"));
      return;
    }

    input.value = query;
    previous = "";
    const partial = analysis && !analysis.completo;
    const understood = partial ? avisoParcial(filter, analysis.noEntendido)
      : element("span", tr("Entendí «{0}».", resumenConsulta(filter)));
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
      if (partial) result.append(control("Enseñar una frase", () => editarAtajo({frase:query, filtro:filter}), "tonal"));
      result.append(control("Corregir", edit, "tonal"),
        control("Editar filtro", () => openBuilder({filter}), "text-action"),
        control("Editar con clics", () => abrirConstructor({filter}), "tonal"));
      if (partial) return;
      result.append(control("Guardar como atajo",()=>editarAtajo({filtro:filter}),"tonal"));
      const scenario={name:resumenConsulta(filter).slice(0,90),filter};
      result.append(control("Guardar escenario", () => openBuilder(scenario, r=>abrirEscenarios(r.name,"mine")), "tonal"),
        control("Compartir escenario", () => compartirEscenario(scenario), "tonal"));
    } catch {
      if (current === generation) result.replaceChildren(understood, element("span", tr("No se pudo cargar el reporte.")));
    }
  }

  // «Entendí: … · No entendí: …»: la parte que quedó fuera se ve siempre, nunca se calla.
  function avisoParcial(filter, missing) {
    const box = element("span", null, "ask-partial");
    box.append(element("span", tr("Entendí: {0}", resumenConsulta(filter))), " · ",
      element("strong", tr("No entendí: {0}", missing.join(" · "))));
    return box;
  }

  // Una palabra que da vuelta la frase, o la jugada de otro, nunca se deja de lado: se dice por qué no se buscó.
  function mensajeSinFiltro(analysis, warning) {
    const palabra = analysis?.noEntendido?.[0] || warning.resto;
    const tipo = analysis?.bloqueo;
    if (palabra && tipo === "negacion") return tr("«{0}» cambia el sentido de la frase. No apliqué ningún filtro.", palabra);
    if (palabra && ["rival", "tercera", "posicionRival"].includes(tipo)) return tr("«{0}» describe lo que hizo otro jugador. No apliqué ningún filtro.", palabra);
    if (palabra && ["relacion", "disyuncion", "ambigua", "modo", "direccion", "tamano"].includes(tipo)) return tr("«{0}» se puede leer de más de una manera. No apliqué ningún filtro.", palabra);
    return palabra
      ? tr("No reconocí «{0}». No apliqué ningún filtro.", palabra)
      : tr("Revisa las condiciones. No entendí la frase completa.");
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
  byId("ask-vocabulary").onclick=abrirAtajos;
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
    window.addEventListener(event, () => {
      previous = ""; clear();
      if(document.querySelector("#study-dialog[open] .phrase-panel"))byId("study-dialog").close();
    });
  }
})();
