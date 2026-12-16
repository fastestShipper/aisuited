(() => {
  "use strict";
  const labels = {
    es: ["Biblioteca de estudio","Glosario","Math","Salas","Buscar un término","Cerrar","Sin coincidencias","Ver más","Importar mis manos","Volver","Contenido en inglés","No se pudo abrir la lectura."],
    en: ["Study library","Glossary","Math","Poker rooms","Find a term","Close","No matches","Show more","Import my hands","Back","Content in English","Could not open this reading."],
    pt: ["Biblioteca de estudo","Glossário","Matemática","Salas","Buscar um termo","Fechar","Nenhum resultado","Ver mais","Importar minhas mãos","Voltar","Conteúdo em inglês","Não foi possível abrir o conteúdo."],
    de: ["Lernbibliothek","Glossar","Mathematik","Pokerräume","Begriff suchen","Schließen","Keine Treffer","Mehr anzeigen","Meine Hände importieren","Zurück","Inhalt auf Englisch","Inhalt konnte nicht geöffnet werden."],
    zh: ["学习资料","术语表","数学","扑克室","搜索术语","关闭","没有结果","显示更多","导入我的牌局","返回","英文内容","无法打开此内容。"],
    ru: ["Библиотека","Словарь","Математика","Покер-румы","Найти термин","Закрыть","Ничего не найдено","Показать ещё","Импорт моих раздач","Назад","Материал на английском","Не удалось открыть материал."]
  };
  const names = ["glosario", "math", "salas"];
  const cache = new Map();
  const glossaryIds = { threebet: "3-bet", btnopen: "open-raise-rfi", bbdefend: "blind", sbdefend: "blind" };
  let generation = 0;
  let section = "glosario";
  let content;
  let query = "";
  let size = 30;
  let opener;
  const dialog = document.createElement("dialog");
  dialog.id = "lecturas";
  dialog.setAttribute("aria-labelledby", "lecturas-title");
  document.body.append(dialog);
  const norm = text => String(text).normalize("NFD").replace(/[\u0300-\u036f]/g,"").toLowerCase();
  const lang = () => (document.documentElement.lang || "es").split("-")[0];
  const words = () => labels[lang()] || labels.es;
  // El glosario y las guías de salas existen en español, inglés y portugués; el resto lee inglés.
  const reading = () => ["es", "en", "pt"].includes(lang()) ? lang() : "en";
  const fileName = name => name === "math" || reading() === "es" ? name : name + "." + reading();
  const credit = "WikiPoker · Vol. 17 · CC BY-SA 4.0 · github.com/fastestShipper/WikiPoker · creativecommons.org/licenses/by-sa/4.0/";
  let footer = credit;
  function node(tag, text, parent) {
    const element = document.createElement(tag);
    if (text !== undefined) element.textContent = text;
    if (parent) parent.append(element);
    return element;
  }
  function button(text, action, parent) {
    const element = node("button", text, parent);
    element.type = "button";
    element.addEventListener("click", action);
    return element;
  }
  function edition(name) {
    const file = fileName(name);
    if (!cache.has(file)) {
      const pending = fetch("estudio/" + file + ".json").then(response => {
        if (!response.ok) throw new Error(String(response.status));
        return response.json();
      }).catch(error => { cache.delete(file); throw error; });
      cache.set(file, pending);
    }
    return cache.get(file);
  }
  function frame() {
    dialog.replaceChildren();
    const header = node("header", undefined, dialog);
    node("h2", words()[0], header).id = "lecturas-title";
    button(words()[5], () => dialog.close(), header);
    const nav = node("nav", undefined, dialog);
    for (const [i, name] of names.entries()) {
      const tab = button(words()[i + 1], () => open(name), nav);
      tab.setAttribute("aria-pressed", String(name === section));
    }
    return node("section", undefined, dialog);
  }
  function list(focusSearch = false) {
    const body = frame();
    let input;
    if (section === "glosario") {
      input = node("input", undefined, body);
      input.type = "search";
      input.placeholder = words()[4];
      input.setAttribute("aria-label", words()[4]);
      input.value = query;
      input.addEventListener("input", () => { query = input.value; size = 30; results(); });
    }
    const area = node("div", undefined, body);
    function results() {
      area.replaceChildren();
      // El id es el término en inglés: «variance» también encuentra «Variância».
      const visible = content.filter(row => norm(row.title + " " + String(row.id).replace(/-/g, " ") + " " + (row.text || "")).includes(norm(query)));
      // El glosario también funciona fuera del escritorio, sin una biblioteca.
      const scenarios = section === "glosario" && typeof escenariosBuscados === "function"
        ? escenariosBuscados(query) : [];
      if (scenarios.length) {
        const openScenarios = () => { dialog.close(); abrirEscenarios(query); };
        button(tr("Buscar escenarios")+" · "+scenarios.length, openScenarios, area);
        if (query.trim()) {
          const found = node("ul", undefined, area);
          found.className="lectura-lista";
          for (const r of scenarios.slice(0,3)) {
            button(r.name, () => { dialog.close(); revisarEscenario(r, () => abrirEscenarios(query)); },
              node("li", undefined, found));
          }
        }
      }
      if (!visible.length && !scenarios.length) node("p", words()[6], area);
      const items = node("ul", undefined, area);
      items.className = "lectura-lista";
      for (const row of visible.slice(0, size)) {
        button(row.title, () => detail(row), node("li", undefined, items));
      }
      if (visible.length > size) button(words()[7], () => { size += 30; results(); }, area);
    }
    results();
    if (focusSearch) input?.focus();
  }
  function detail(row) {
    const body = frame();
    button(words()[9], () => list(true), body);
    const title = node("h3", row.title, body);
    title.tabIndex = -1;
    const para = node("p", row.text, body);
    para.className = "lectura-cuerpo";
    if (section !== "math") {
      para.lang = reading();
      if (lang() !== reading()) node("small", words()[10], body);
    }
    if (section === "salas") {
      button(words()[8], () => { dialog.close(); document.getElementById("btn-import")?.click(); }, body);
      node("footer", row.source + " · 2026-12-08", body);
    } else if (section === "glosario") {
      if (["pot-odds","equity","spr","outs"].includes(row.id)) button(words()[2], () => open("math/" + row.id), body);
      if (typeof escenariosBuscados === "function" && escenariosBuscados(row.title).length)
        button(tr("Buscar escenarios"), () => { dialog.close(); abrirEscenarios(row.title); }, body);
      node("footer", footer, body);
    }
    title.focus();
  }
  async function open(request = "glosario") {
    const version = ++generation;
    if (!dialog.open) {
      opener = document.activeElement;
      dialog.showModal();
    }
    const [name, direct] = String(request).toLowerCase().split("/");
    section = names.includes(name) ? name : "glosario";
    const id = direct || (section !== name ? glossaryIds[name] || name : "");
    size = 30;
    query = "";
    try {
      const data = await edition(section);
      if (version !== generation || !dialog.open) return;
      content = section === "math"
        ? Object.entries(data).map(([id, item]) => ({id, title:item.title, text:item[lang()] || item.es}))
        : section === "salas" ? data : data.entries;
      if (section === "glosario") footer = data.credit || credit;
      const row = id && content.find(item => item.id === id);
      if (row) detail(row);
      else list(true);
    } catch {
      if (version === generation && dialog.open) node("p", words()[11], frame());
    }
  }
  dialog.addEventListener("close", () => { generation++; opener?.focus(); });
  window.abrirLectura = open;
})();
