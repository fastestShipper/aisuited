"use strict";
// Presentación: detalles visuales que no cambian ningún dato ni ninguna acción.
// · La barra de frecuencia de cada número (escribe --p en la tarjeta o la fila).
// · En la curva del Resumen: el velo en degradado, el punto del último valor y la
//   lectura al pasar el puntero. Los datos llegan con el evento «curve-drawn».
(() => {
  const svgNS = "http://www.w3.org/2000/svg";
  const byId = (id) => document.getElementById(id);

  // 1 · Barras de frecuencia ------------------------------------------------
  function percent(text) {
    const found = /^\s*(\d+(?:[.,]\d+)?)\s*%\s*$/.exec(text || "");
    return found ? Math.min(100, parseFloat(found[1].replace(",", "."))) : null;
  }
  function bars(host, item, value) {
    if (!host) return;
    const paint = () => {
      for (const node of host.querySelectorAll(item)) {
        const share = percent(node.querySelector(value)?.textContent);
        node.style.setProperty("--p", share == null ? "0" : String(share));
      }
    };
    new MutationObserver(paint).observe(host, { childList: true, subtree: true, characterData: true });
    paint();
  }
  bars(byId("stat-grid"), ".stat-card", ".stat-value");
  bars(byId("home-stats"), ".fuga", "b");

  // 2 · La curva del Resumen -------------------------------------------------
  function shape(tag, attributes) {
    const node = document.createElementNS(svgNS, tag);
    for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
    return node;
  }
  function piece(className) {
    const node = document.createElement("span");
    node.className = className;
    node.setAttribute("aria-hidden", "true");
    return node;
  }

  window.addEventListener("curve-drawn", (event) => {
    const { graph, low, high, total } = event.detail;
    const chart = byId("home-chart"), canvas = chart?.querySelector(".lienzo"), plot = canvas?.querySelector("svg");
    if (!plot || !graph.points.length || !total || high === low) return;
    const points = graph.points, height = 300;
    const top = (value) => (high - value) / (high - low) * 100;

    // El eje toma el ancho de su etiqueta más larga.
    const axis = chart.querySelector(".eje-y");
    let longest = "";
    for (const label of axis.children) if (label.textContent.length > longest.length) longest = label.textContent;
    axis.dataset.ancho = longest;

    // Velo: más denso lejos del cero, casi nada junto a él.
    const zero = Math.min(1, Math.max(0, top(0) / 100));
    const veil = shape("linearGradient", { id: "curva-velo", gradientUnits: "userSpaceOnUse", x1: 0, x2: 0, y1: 0, y2: height });
    veil.append(shape("stop", { offset: 0, "stop-opacity": .3 }), shape("stop", { offset: zero, "stop-opacity": .02 }),
      shape("stop", { offset: 1, "stop-opacity": .3 }));
    const defs = shape("defs", {});
    defs.append(veil);
    plot.prepend(defs);
    const area = plot.querySelector(".area");
    if (area) { area.style.fill = "url(#curva-velo)"; area.style.fillOpacity = "1"; }

    // Punto del último valor.
    const last = points.at(-1), end = piece("curva-punto");
    end.style.left = "100%";
    end.style.top = top(last.net).toFixed(2) + "%";
    canvas.append(end);

    // Lectura al pasar el puntero: mano, fecha, resultado y EV de ese punto.
    const reach = [];
    let seen = 0;
    for (const point of points) { seen += point.hands; reach.push(seen); }
    const guide = piece("curva-guia"), mark = piece("curva-punto"), markEv = piece("curva-punto ev"), note = piece("curva-dato");
    const head = document.createElement("span"), figure = document.createElement("b"), ev = document.createElement("span");
    ev.className = "ev";
    note.append(head, figure, ev);
    for (const node of [guide, mark, markEv, note]) { node.hidden = true; canvas.append(node); }
    const unit = graph.unit === "chips" ? tr("Fichas") : displayValue("currency", graph.unit);
    const day = (seconds) => new Intl.DateTimeFormat(activeLang, { dateStyle: "medium" }).format(seconds * 1000);
    const evName = points.some((point) => point.sampled) ? "All-in EV ≈" : "All-in EV";

    canvas.onpointermove = (pointer) => {
      const box = canvas.getBoundingClientRect();
      if (!box.width) return;
      const wanted = Math.min(1, Math.max(0, (pointer.clientX - box.left) / box.width)) * total;
      let index = reach.findIndex((count) => count >= wanted);
      if (index < 0) index = points.length - 1;
      const point = points[index], left = reach[index] / total * 100;
      guide.style.left = mark.style.left = markEv.style.left = left.toFixed(2) + "%";
      mark.style.top = top(point.net).toFixed(2) + "%";
      head.textContent = tr("Mano {0}", formatCount(reach[index])) + " · " + day(point.to - 1);
      figure.textContent = formatDecimal(point.net, true) + " " + unit;
      figure.className = point.net > 0 ? "pos" : point.net < 0 ? "neg" : "";
      ev.hidden = markEv.hidden = point.adjusted == null;
      if (point.adjusted != null) {
        ev.textContent = evName + " " + formatDecimal(point.adjusted, true);
        markEv.style.top = top(point.adjusted).toFixed(2) + "%";
      }
      guide.hidden = mark.hidden = note.hidden = false;
      // La nota no se sale del lienzo ni tapa el punto.
      const half = note.offsetWidth / 2, x = left / 100 * box.width, y = top(point.net) / 100 * box.height;
      note.style.left = Math.min(box.width - half, Math.max(half, x)).toFixed(1) + "px";
      const above = y - note.offsetHeight - 14;
      note.style.top = (above >= -8 ? above : y + 14).toFixed(1) + "px";
    };
    canvas.onpointerleave = () => { guide.hidden = mark.hidden = markEv.hidden = note.hidden = true; };
  });
})();
