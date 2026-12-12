"use strict";
// Resumen: resultado real del jugador, su curva y una muestra de sus números.
// Nada se suma entre monedas ni entre torneos; lo desconocido se muestra como «—».

addTranslations(`
de {0} en la selección|of {0} in the selection|de {0} na seleção|von {0} in der Auswahl|所选共 {0} 手|из {0} в выборке
Showdown {0} bb · sin showdown {1} bb|Showdown {0} bb · non-showdown {1} bb|Showdown {0} bb · sem showdown {1} bb|Showdown {0} BB · ohne Showdown {1} BB|摊牌 {0} bb · 未摊牌 {1} bb|Вскрытие {0} BB · без вскрытия {1} BB
Solo cash con ciegas conocidas|Cash with known blinds only|Apenas cash com blinds conhecidos|Nur Cash mit bekannten Blinds|仅限已知盲注的现金桌|Только кеш с известными блайндами
{0} frente al resultado|{0} vs. result|{0} em relação ao resultado|{0} ggü. Ergebnis|与结果相差 {0}|{0} к результату
Ajuste en {0} de {1} manos|Adjustment for {0} of {1} hands|Ajuste em {0} de {1} mãos|Anpassung für {0} von {1} Händen|{1} 手中有 {0} 手可调整|Корректировка для {0} из {1} раздач
Calculando…|Calculating…|Calculando…|Wird berechnet…|计算中…|Расчёт…
Preparando la curva…|Preparing the graph…|Preparando a curva…|Kurve wird vorbereitet…|正在准备曲线…|Подготовка графика…
Elige una moneda de cash o un solo torneo para mostrar la curva.|Select one cash currency or a single tournament to display the graph.|Escolha uma moeda de cash ou um único torneio para exibir a curva.|Für die Kurve eine Cash-Währung oder ein einzelnes Turnier auswählen.|请选择同一种现金桌货币或单场锦标赛。|Выберите одну валюту кеш-игры или отдельный турнир.
No se pudo cargar la curva.|Could not load the graph.|Não foi possível carregar a curva.|Kurve konnte nicht geladen werden.|无法加载曲线。|Не удалось загрузить график.
Las fichas de torneos distintos no se suman.|Chips from different tournaments are not added together.|Fichas de torneios diferentes não são somadas.|Chips verschiedener Turniere werden nicht addiert.|不同锦标赛的筹码不会相加。|Фишки разных турниров не суммируются.
Sesión más reciente|Latest session|Sessão mais recente|Letzte Session|最近一场|Последняя сессия
Revisar la mano {0}|Review hand {0}|Revisar a mão {0}|Hand {0} analysieren|复盘手牌 {0}|Разобрать раздачу {0}
`);

(() => {
  const svgNS = "http://www.w3.org/2000/svg";
  const home = {
    token: 0, stale: true, units: [], unitKey: null, unit: null,
    graph: null, graphState: "idle", timer: 0, sessions: null, latestKey: "",
  };

  // Una selección se lee una sola vez por versión de la biblioteca. El diálogo
  // «Curva de resultados» comparte esta lectura con la curva de Inicio.
  const memo = new Map();
  window.resultGraph = (selected) => {
    const key = state.libraryVersion + "|" + JSON.stringify(selected);
    let pending = memo.get(key);
    if (!pending) {
      if (memo.size >= 6) memo.delete(memo.keys().next().value);
      pending = invoke("result_graph", { filter: selected });
      pending.catch(() => memo.delete(key));
      memo.set(key, pending);
    }
    return pending;
  };

  const visible = () => currentView === "resumen" && !document.hidden;
  const unitName = (unit) => unit === "chips" ? tr("Fichas") : displayValue("currency", unit);
  const day = (seconds) => new Intl.DateTimeFormat(activeLang, { dateStyle: "medium" }).format(seconds * 1000);
  const compact = (value) => numberFormatter({ notation: "compact", maximumFractionDigits: 1 }).format(value);

  function icon(name) {
    const node = document.createElementNS(svgNS, "svg");
    node.setAttribute("class", "ic");
    node.setAttribute("aria-hidden", "true");
    const use = document.createElementNS(svgNS, "use");
    use.setAttribute("href", "#ic-" + name);
    node.append(use);
    return node;
  }

  function shape(tag, attributes) {
    const node = document.createElementNS(svgNS, tag);
    for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
    return node;
  }

  function kpi(id, value, unit, note, tone) {
    const box = byId(id), strong = box.querySelector("b");
    strong.replaceChildren(value);
    if (unit) strong.append(" ", element("span", unit, "unidad"));
    strong.classList.toggle("pos", tone > 0);
    strong.classList.toggle("neg", tone < 0);
    box.querySelector("small").textContent = note || "";
  }

  function totals(graph) {
    return graph.points.reduce((sum, point) => ({
      all: sum.all + point.hands, covered: sum.covered + point.covered, sampled: sum.sampled + point.sampled,
    }), { all: 0, covered: 0, sampled: 0 });
  }

  function renderEv() {
    const graph = home.graph;
    if (!home.unit) { kpi("kpi-ev", "—", null, "", 0); return; }
    if (home.graphState === "waiting" || home.graphState === "loading") { kpi("kpi-ev", "—", null, tr("Calculando…"), 0); return; }
    if (home.graphState !== "ready" || graph?.kind !== "data" || !graph.points.length) { kpi("kpi-ev", "—", null, "", 0); return; }
    const last = graph.points.at(-1), counts = totals(graph);
    if (last.adjusted == null) {
      kpi("kpi-ev", "—", null, tr("Ajuste en {0} de {1} manos", formatCount(counts.covered), formatCount(counts.all)), 0);
      return;
    }
    // Las manos sin ajuste posible cuentan con su resultado real; la nota lo declara.
    const coverage = counts.covered < counts.all
      ? " · " + tr("Ajuste en {0} de {1} manos", formatCount(counts.covered), formatCount(counts.all)) : "";
    kpi("kpi-ev", (counts.sampled ? "≈ " : "") + formatDecimal(last.adjusted, true), unitName(graph.unit),
      tr("{0} frente al resultado", formatDecimal(last.adjusted - last.net, true)) + coverage, 0);
  }

  function renderKpis() {
    const total = study.report?.hands ?? null, unit = home.unit;
    byId("home-unit").textContent = unit ? unit.label : "";
    if (!unit) {
      kpi("kpi-net", "—", null, "", 0);
      kpi("kpi-hands", total == null ? "—" : formatCount(total), null, "", 0);
      kpi("kpi-bb100", "—", null, "", 0);
      renderEv();
      return;
    }
    const row = unit.row;
    const single = unit.kind === "tournament" && !study.base.tournament;
    if (row.result == null) kpi("kpi-net", "—", null, tr("Moneda sin documentar"), 0);
    else {
      kpi("kpi-net", formatDecimal(row.result, true), unitName(unit.unit),
        single ? tr("Las fichas de torneos distintos no se suman.") : row.netBb == null ? "" : formatDecimal(row.netBb, true) + " bb", row.result);
    }
    kpi("kpi-hands", formatCount(row.hands), null,
      total != null && row.hands !== total ? tr("de {0} en la selección", formatCount(total)) : "", 0);
    if (row.bb100 == null) kpi("kpi-bb100", "—", null, tr("Solo cash con ciegas conocidas"), 0);
    else {
      kpi("kpi-bb100", formatDecimal(row.bb100, true), null, row.showdownBb != null && row.nonShowdownBb != null
        ? tr("Showdown {0} bb · sin showdown {1} bb", formatDecimal(row.showdownBb, true), formatDecimal(row.nonShowdownBb, true)) : "", row.bb100);
    }
    renderEv();
  }

  function drawUnits() {
    const box = byId("home-units");
    box.replaceChildren();
    box.hidden = home.units.length < 2;
    for (const unit of home.units) {
      const choice = control(unit.label, () => {
        if (unit === home.unit) return;
        home.unit = unit;
        home.unitKey = unit.key;
        drawUnits();
        renderKpis();
        prepareGraph(home.token);
      }, undefined, false);
      choice.setAttribute("aria-pressed", String(unit === home.unit));
      box.append(choice);
    }
  }

  // Cada unidad es una moneda de cash o un único torneo: lo único que la biblioteca suma.
  async function loadUnits(token) {
    const base = study.base, units = [];
    if (base.format !== "tournament") {
      try {
        const cash = await invoke("study_report", { filter: { ...base, format: "cash", groupBy: "currency", groupOffset: 0, groupLimit: 12 } });
        if (token !== home.token) return null;
        for (const row of cash.groups) {
          if (row.format !== "cash") continue;
          units.push({ kind: "cash", key: "cash:" + row.currency, unit: row.currency, row,
            label: displayValue("format", "cash") + " · " + displayValue("currency", row.currency),
            filter: { format: "cash", currency: row.currency } });
        }
        units.sort((a, b) => (a.row.result == null) - (b.row.result == null));
      } catch { /* Sin lectura de cash, los indicadores quedan en «—». */ }
    }
    home.sessionsRead = home.sessions;
    const recent = (home.sessions ?? []).find((session) => session.format === "tournament" && session.tournament);
    const wanted = base.tournament ? { site: base.site, tournament: base.tournament }
      : !units.some((unit) => unit.row.result != null) && recent ? { site: recent.site, tournament: recent.tournament } : null;
    if (wanted) {
      try {
        const selection = { ...base, format: "tournament", tournament: wanted.tournament };
        if (wanted.site) selection.site = wanted.site;
        const report = await invoke("study_report", { filter: { ...selection, groupBy: "tournament", groupOffset: 0, groupLimit: 2 } });
        if (token !== home.token) return null;
        if (report.groups.length === 1 && report.groups[0].tournament) {
          const row = report.groups[0];
          units.unshift({ kind: "tournament", key: "torneo:" + row.site + ":" + row.tournament, unit: "chips", row,
            label: [displayValue("site", row.site), tr("Torneo") + " " + row.tournament].join(" · "),
            filter: { format: "tournament", site: row.site, tournament: row.tournament } });
          if (!base.tournament) units.push(units.shift());
        }
      } catch { /* El torneo queda fuera de las unidades. */ }
    }
    return units;
  }

  const graphFilter = (unit) => ({ ...study.base, ...unit.filter });

  function niceStep(range, parts) {
    const raw = range / parts, power = 10 ** Math.floor(Math.log10(raw)), lead = raw / power;
    return (lead <= 1 ? 1 : lead <= 2 ? 2 : lead <= 5 ? 5 : 10) * power;
  }

  function drawChart(graph) {
    const points = graph.points, chart = byId("home-chart"), counts = totals(graph);
    const values = [0];
    for (const point of points) {
      values.push(point.net);
      if (point.adjusted != null) values.push(point.adjusted);
    }
    let min = Math.min(...values), max = Math.max(...values);
    if (min === max) { min -= 1; max += 1; }
    const step = niceStep(max - min, 4);
    const low = Math.floor(min / step) * step, high = Math.ceil(max / step) * step;
    const width = 1000, height = 300;
    const x = (hands) => counts.all ? hands / counts.all * width : 0;
    const y = (value) => (high - value) / (high - low) * height;
    const plot = shape("svg", { viewBox: `0 0 ${width} ${height}`, preserveAspectRatio: "none", "aria-hidden": "true", focusable: "false" });
    const axis = element("div", null, "eje-y");
    const ticks = Math.round((high - low) / step);
    for (let index = 0; index <= ticks; index++) {
      const value = low + index * step, zero = Math.abs(value) < step / 1e6;
      const line = shape("line", { x1: 0, x2: width, y1: y(value).toFixed(1), y2: y(value).toFixed(1) });
      if (zero) line.setAttribute("class", "cero");
      plot.append(line);
      const label = element("span", compact(zero ? 0 : value));
      label.style.top = (y(value) / height * 100).toFixed(2) + "%";
      axis.append(label);
    }
    let seen = 0, real = "M0 " + y(0).toFixed(1), adjusted = real, open = true, hasAdjusted = false;
    for (const point of points) {
      seen += point.hands;
      const at = x(seen).toFixed(1);
      real += " L" + at + " " + y(point.net).toFixed(1);
      if (open && point.adjusted != null) {
        adjusted += " L" + at + " " + y(point.adjusted).toFixed(1);
        hasAdjusted = true;
      } else open = false;
    }
    // Un velo del color de la curva entre el resultado y el cero: decoración, sin dato propio.
    plot.append(shape("path", { d: real + " L" + x(seen).toFixed(1) + " " + y(0).toFixed(1) + " Z", class: "area" }));
    plot.append(shape("path", { d: real, class: "real" }));
    if (hasAdjusted) plot.append(shape("path", { d: adjusted, class: "ev" }));
    const canvas = element("div", null, "lienzo");
    canvas.append(plot);
    const base = element("div", null, "eje-x");
    base.append(element("span", "0"), element("span", tr("{0} manos", formatCount(counts.all))));
    chart.replaceChildren(axis, canvas, base);
    const last = points.at(-1), unit = unitName(graph.unit);
    chart.setAttribute("role", "img");
    chart.setAttribute("aria-label", [tr("Evolución del resultado"), tr("Resultado neto") + " " + formatDecimal(last.net, true) + " " + unit,
      tr("{0} manos", formatCount(counts.all))].join(" · "));
    const legend = byId("home-legend-ev");
    legend.hidden = !hasAdjusted;
    legend.textContent = counts.sampled ? "All-in EV ≈" : "All-in EV";
    byId("home-curve-range").textContent = day(points[0].from) + " – " + day(last.to - 1);
    // presentacion.js añade el velo en degradado, el punto final y la lectura al pasar el puntero.
    window.dispatchEvent(new CustomEvent("curve-drawn", { detail: { graph, low, high, total: counts.all } }));
  }

  function showChart(stage) {
    home.graphState = stage;
    const graph = home.graph;
    const data = stage === "ready" && graph?.kind === "data" && graph.points.length > 0;
    byId("home-chart").hidden = !data;
    byId("home-curve-foot").hidden = !data;
    byId("home-curve-open").hidden = !data;
    let message = "";
    if (stage === "waiting" || stage === "loading") message = "Preparando la curva…";
    else if (stage === "error") message = "No se pudo cargar la curva.";
    else if (stage === "choose" || (stage === "ready" && graph?.kind === "choose")) message = "Elige una moneda de cash o un solo torneo para mostrar la curva.";
    else if (stage === "ready" && !data) message = "Sin manos para esta selección.";
    setStatus("home-chart-status", message);
    if (stage === "error") byId("home-chart-status").append(" ", control("Reintentar", () => prepareGraph(home.token), "text-action"));
    if (data) drawChart(graph);
    renderEv();
  }

  async function loadGraph(token, unit) {
    showChart("loading");
    try {
      const graph = await window.resultGraph(graphFilter(unit));
      if (token !== home.token || unit !== home.unit) return;
      home.graph = graph;
      showChart("ready");
    } catch {
      if (token === home.token && unit === home.unit) showChart("error");
    }
  }

  // La curva recorre todas las manos de la unidad. Se pide una vez, con Inicio a la
  // vista y cuando no hay otra consulta en curso, para no retrasar el resumen ni las listas.
  function prepareGraph(token) {
    clearTimeout(home.timer);
    const unit = home.unit;
    home.graph = null;
    if (!unit || unit.row.result == null) { showChart("choose"); return; }
    showChart("waiting");
    const attempt = () => {
      if (token !== home.token || unit !== home.unit || !visible()) return;
      const busy = backend.pending > 0 || state.pageLoading || state.handLoading || performance.now() - backend.last < 900;
      if (busy) home.timer = setTimeout(attempt, 500);
      else void loadGraph(token, unit);
    };
    home.timer = setTimeout(attempt, 500);
  }

  function drawStats() {
    const report = study.report, host = byId("home-stats"), rows = [];
    if (report?.hands) {
      for (const id of study.metricIds) {
        const metric = report.stats.find((stat) => stat.id === id);
        if (metric) rows.push(metric);
        if (rows.length === 5) break;
      }
    }
    host.replaceChildren();
    for (const metric of rows) {
      const row = element("button", null, "fuga");
      row.type = "button";
      const name = element("span", null, "fuga-nombre");
      const small = metric.opportunities > 0 && metric.minimumSample > metric.opportunities;
      name.append(element("strong", metricName(metric.id)),
        element("small", tr("{0} oportunidades", formatCount(metric.opportunities)) + (small ? " · " + tr("Muestra pequeña") : "")));
      row.append(name, element("b", metric.opportunities ? formatDecimal(100 * metric.cases / metric.opportunities) + " %" : "—"), icon("chevron"));
      row.title = metricDescription(metric);
      row.disabled = !metric.opportunities;
      row.addEventListener("click", () => setDrill({ stat: metric.id, sample: metric.cases ? "cases" : "opportunities" }));
      host.append(row);
    }
    byId("home-stats-empty").hidden = rows.length > 0;
    byId("home-stats-note").hidden = rows.length === 0;
  }

  async function drawLatest() {
    const session = home.sessions?.[0], table = byId("home-hands"), open = byId("home-latest-open");
    if (!session) {
      home.latestKey = "";
      table.hidden = open.hidden = true;
      byId("home-latest-meta").textContent = "";
      return;
    }
    const key = [state.libraryVersion, session.site, session.game, session.tournament, session.from, session.to, session.hands].join("|");
    if (key === home.latestKey) return;
    home.latestKey = key;
    const title = sessionTitle(session), selection = tidyFilter(session.filter);
    try {
      const hands = await invoke("study_hands", { filter: selection, offset: Math.max(0, session.hands - 6), limit: 6 });
      if (key !== home.latestKey) return;
      const body = byId("home-hands-body");
      body.replaceChildren();
      for (const hand of hands.reverse()) {
        const row = element("tr");
        const cards = element("td", null, "hand-cards");
        renderCards(cards, hand.heroCards);
        const result = element("td", null, "numero hand-result");
        paintHandResult(result, hand);
        const review = control("Revisar", () => openHand(hand.id, 0, true), "text-link");
        review.setAttribute("aria-label", tr("Revisar la mano {0}", hand.id));
        review.append(icon("chevron"));
        const action = element("td", null, "accion");
        action.append(review);
        row.append(cards, element("td", hand.game + " · " + hand.id, "mano-id"), result, action);
        body.append(row);
      }
      table.hidden = open.hidden = !hands.length;
      const when = new Intl.DateTimeFormat(activeLang, { dateStyle: "medium" }).format((session.to - 1) * 1000);
      byId("home-latest-meta").textContent = [tr("Sesión más reciente"), title, when,
        session.result == null ? "" : unitName(session.currency)].filter(Boolean).join(" · ");
      open.onclick = () => { void setBase(selection, title); showView("manos", true); };
    } catch {
      home.latestKey = "";
      table.hidden = open.hidden = true;
    }
  }

  async function refresh() {
    const report = study.report;
    if (!report) return;
    home.stale = false;
    const token = ++home.token;
    clearTimeout(home.timer);
    drawStats();
    if (!report.hands) {
      // Biblioteca vacía (primer inicio) o selección sin manos: no hay resultado que leer.
      home.units = [];
      home.unit = null;
      home.graph = null;
      drawUnits();
      renderKpis();
      showChart(Object.keys(study.base).length ? "ready" : "idle");
      return;
    }
    const units = await loadUnits(token);
    if (!units || token !== home.token) return;
    home.units = units;
    home.unit = units.find((unit) => unit.key === home.unitKey)
      ?? units.find((unit) => unit.row.result != null) ?? units[0] ?? null;
    drawUnits();
    renderKpis();
    prepareGraph(token);
    // Las sesiones pueden llegar mientras se leían las unidades (biblioteca solo de torneos).
    if (!home.unit && home.sessions !== home.sessionsRead) {
      home.stale = true;
      resume();
    }
  }

  function resume() {
    if (!visible()) return;
    if (home.stale) void refresh();
    else if (home.graphState === "waiting") prepareGraph(home.token);
    void drawLatest();
  }

  window.addEventListener("study-error", () => {
    clearTimeout(home.timer);
    home.token++;
    home.stale = true;
    home.units = [];
    home.graph = home.unit = null;
    drawStats();
    drawUnits();
    renderKpis();
    showChart("idle");
  });
  window.addEventListener("study-report", () => {
    home.stale = true;
    drawStats();
    resume();
  });
  window.addEventListener("stats-drawn", drawStats);
  // La unidad de los montos cambió (montos.js): las últimas manos se vuelven a dibujar.
  window.addEventListener("amount-unit", () => {
    home.latestKey = "";
    void drawLatest();
  });
  window.addEventListener("sessions-loaded", (event) => {
    home.sessions = event.detail;
    // Una biblioteca solo de torneos toma su unidad de la sesión más reciente.
    if (!home.stale && !home.unit && home.sessionsRead !== undefined && study.report?.hands) home.stale = true;
    resume();
  });
  window.addEventListener("view-changed", (event) => {
    if (event.detail === "resumen") resume();
    else clearTimeout(home.timer);
  });
  document.addEventListener("visibilitychange", resume);
  byId("home-curve-open").addEventListener("click", () => {
    if (home.unit) window.abrirCurva?.(graphFilter(home.unit));
  });
  byId("practice-try").addEventListener("click", () => byId("practice-start").click());
  renderKpis();
})();
