// aiSuited Lite siempre en Ultra Light (ui/edicion.js, escritorio/src/edicion_lite.js y main.rs).
//
// El caso de Windows (ARREGLO-2 de la 0.3.5): al cambiar el idioma la página se recarga y el
// <html> nuevo llega con el data-theme="grafito" de index.html. Si la edición solo se aplica
// con los scripts de la página, cualquier lectura entre tareas (la prueba por CDP, o el primer
// pintado) ve el tema regular en Lite. Aquí se reproduce esa recarga con un DOM mínimo: en Lite,
// edicion_lite.js corre al crear el documento, antes de que exista <html>. aiSuited (ARREGLO-3)
// recibe lo mismo que en e2354b9: solo su edición.
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");
const root = path.join(__dirname, "..");
const leer = name => fs.readFileSync(path.join(root, name), "utf8");
const edicion = leer("ui/edicion.js");
const temprano = leer("escritorio/src/edicion_lite.js");
const index = leer("ui/index.html");

// Lo justo del DOM: atributos data-*, observadores de mutaciones (se entregan en un microtask,
// como en el navegador), readyState y un título.
function dom() {
  const observadores = [];
  const notificar = (target, registro) => {
    for (const o of observadores) {
      if (o.target !== target) continue;
      if (registro.type === "attributes" && !(o.opciones.attributes && (!o.opciones.attributeFilter || o.opciones.attributeFilter.includes(registro.attributeName)))) continue;
      if (registro.type === "childList" && !o.opciones.childList) continue;
      o.pendientes.push(registro);
      if (o.pendientes.length === 1) queueMicrotask(() => {
        const lote = o.pendientes.splice(0);
        if (lote.length && observadores.includes(o)) o.callback(lote, o.observer);
      });
    }
  };
  const kebab = clave => "data-" + clave.replace(/[A-Z]/g, c => "-" + c.toLowerCase());
  function elemento(tag, atributos = {}) {
    const attrs = new Map(Object.entries(atributos));
    const el = { tagName: tag.toUpperCase(), id: attrs.get("id") || "", parentElement: null, children: [], attrs, className: "", textContent: "" };
    el.dataset = new Proxy({}, {
      get: (_, k) => attrs.get(kebab(k)),
      has: (_, k) => attrs.has(kebab(k)),
      set: (_, k, v) => { attrs.set(kebab(k), String(v)); notificar(el, { type: "attributes", attributeName: kebab(k) }); return true; },
      deleteProperty: (_, k) => { if (attrs.delete(kebab(k))) notificar(el, { type: "attributes", attributeName: kebab(k) }); return true; },
    });
    el.append = hijo => { hijo.parentElement = el; el.children.push(hijo); };
    el.after = nodo => { const p = el.parentElement; nodo.parentElement = p; p.children.splice(p.children.indexOf(el) + 1, 0, nodo); };
    el.querySelector = sel => el.children.find(h => sel === "." + h.className) || null;
    return el;
  }
  const escuchas = [];
  const document = {
    documentElement: null, readyState: "loading", title: "",
    addEventListener: (tipo, fn, opciones) => escuchas.push({ tipo, fn, once: opciones?.once }),
    getElementById: id => {
      const buscar = el => el && (el.id === id ? el : el.children.map(buscar).find(Boolean));
      return buscar(document.documentElement) || null;
    },
    createElement: tag => elemento(tag),
  };
  const disparar = tipo => {
    for (const e of escuchas.filter(e => e.tipo === tipo)) {
      if (e.once) escuchas.splice(escuchas.indexOf(e), 1);
      e.fn();
    }
  };
  class MutationObserver {
    constructor(callback) { this.callback = callback; }
    observe(target, opciones) { observadores.push({ target, opciones, callback: this.callback, observer: this, pendientes: [] }); }
    disconnect() { for (const o of observadores.filter(o => o.observer === this)) observadores.splice(observadores.indexOf(o), 1); }
  }
  const window = vm.createContext({ document, MutationObserver, queueMicrotask, JSON, Object });
  window.window = window;
  window.top = window;
  return {
    window, document,
    correr: codigo => vm.runInContext(codigo, window),
    // El analizador inserta <html> con los atributos de index.html, y su cabecera y la marca.
    insertarHtml() {
      const atributos = Object.fromEntries([...index.match(/<html([^>]*)>/)[1].matchAll(/([\w-]+)="([^"]*)"/g)].map(m => [m[1], m[2]]));
      const html = elemento("html", atributos);
      const titulo = elemento("h1", { id: "app-title" });
      const riel = elemento("div");
      riel.append(titulo);
      html.append(riel);
      document.documentElement = html;
      notificar(document, { type: "childList" });
      return html;
    },
    terminarAnalisis() { document.readyState = "interactive"; disparar("readystatechange"); },
  };
}
// Lo que hace main.rs (edition_script) al crear cada documento.
const scriptInicial = ed => `window.__AISUITED_EDICION__ = '${ed}';` + (ed === "lite" ? `\n${temprano}` : "");
// La siguiente tarea del navegador: ya corrieron los microtasks de la anterior.
const siguienteTarea = () => new Promise(resolve => setImmediate(resolve));
const tema = html => ({ theme: html.dataset.theme, edicion: html.dataset.edicion, vidrio: html.dataset.vidrio, movimiento: html.dataset.movimiento });
const ULTRA_LIGHT = { theme: "inkpaper", edicion: "lite", vidrio: "solido", movimiento: "quieto" };

test("main.rs corre edicion_lite.js al crear cada documento, solo en Lite y antes que index.html", () => {
  const main = leer("escritorio/src/main.rs");
  assert.match(main, /\.initialization_script\(edition_script\(&app\.config\(\)\.identifier\)\)/);
  assert.match(main, /fn edition_script[\s\S]*?if edition == "lite" \{\s*format!\("\{script\}\\n\{\}", include_str!\("edicion_lite\.js"\)\)\s*\} else \{\s*script\s*\}/);
  // index.html sigue empezando por el tema regular: es el de aiSuited.
  assert.match(index, /<html[^>]* data-theme="grafito"/);
});

test("al recargar (cambio de idioma), Lite no deja ver el tema regular de index.html ni un instante", async () => {
  const d = dom();
  d.correr(scriptInicial("lite"));
  assert.equal(d.document.documentElement, null, "el script corre antes de que exista <html>");
  const html = d.insertarHtml();
  // Entre esta tarea y la siguiente (donde lee la prueba por CDP o pinta el navegador) ya es Ultra Light.
  await siguienteTarea();
  assert.deepEqual(tema(html), ULTRA_LIGHT);
  // edicion.js (el primer script de index.html) pone la edición, el título y la marca «Lite».
  d.terminarAnalisis();
  d.correr(edicion);
  await siguienteTarea();
  assert.deepEqual(tema(html), ULTRA_LIGHT);
  assert.equal(d.document.title, "aiSuited Lite");
  assert.deepEqual(html.children[0].children.map(n => n.className || n.id), ["app-title", "marca-edicion"]);
  assert.equal(JSON.stringify(d.correr("window.aisuitedEdicion")), '{"lite":true,"nombre":"aiSuited Lite"}');
});

test("si un tema, una paleta o un perfil guardado cambian <html>, Lite vuelve a Ultra Light antes de pintar", async () => {
  const d = dom();
  d.correr(scriptInicial("lite"));
  const html = d.insertarHtml();
  d.terminarAnalisis();
  d.correr(edicion);
  await siguienteTarea();
  // setTheme de app.js, como lo llaman el perfil guardado (workspace.js) y «Elegir paleta» (apariencia.js).
  const setTheme = leer("ui/app.js").match(/function setTheme\(value\) \{[\s\S]*?\n\}/)[0];
  d.correr(`const byId = () => ({}); const store = () => {}; const preference = { theme: "t" };\n${setTheme}\nsetTheme("grafito");`);
  assert.equal(html.dataset.theme, "inkpaper");
  // Y aunque algo escriba los atributos directamente.
  html.dataset.theme = "grafito";
  html.dataset.palette = "custom";
  html.dataset.tono = "oscuro";
  delete html.dataset.vidrio;
  delete html.dataset.movimiento;
  await siguienteTarea();
  assert.deepEqual(tema(html), ULTRA_LIGHT);
  assert.equal("palette" in html.dataset || "tono" in html.dataset, false);
});

test("si la edición llega tarde, Lite se aplica en ese momento", async () => {
  const d = dom();
  const html = d.insertarHtml();
  d.terminarAnalisis();
  d.correr(edicion);
  assert.equal(d.correr("window.aisuitedEdicion.lite"), false);
  assert.equal(html.dataset.theme, "grafito");
  d.correr("window.__AISUITED_EDICION__ = 'lite';");
  assert.equal(d.correr("window.aisuitedEdicion.lite"), true);
  assert.equal(d.correr("window.aisuitedEdicion.nombre"), "aiSuited Lite");
  assert.deepEqual(tema(html), ULTRA_LIGHT);
  assert.equal(d.document.title, "aiSuited Lite");
  assert.equal(html.children[0].children.at(-1).className, "marca-edicion");
  // Desde ahí, el tema guardado o elegido (setTheme de app.js) no la saca de Inkpaper.
  const setTheme = leer("ui/app.js").match(/function setTheme\(value\) \{[\s\S]*?\n\}/)[0];
  d.correr(`const byId = () => ({}); const store = () => {}; const preference = { theme: "t" };\n${setTheme}\nsetTheme("grafito");`);
  assert.equal(html.dataset.theme, "inkpaper");
  // Una vez Lite, no vuelve a la edición regular.
  d.correr("window.__AISUITED_EDICION__ = 'aisuited';");
  assert.equal(d.correr("window.aisuitedEdicion.lite"), true);
});

test("aiSuited (la edición regular) queda como en e2354b9 y conserva el tema que elige el jugador", async () => {
  const d = dom();
  d.correr(scriptInicial("aisuited"));
  const html = d.insertarHtml();
  d.terminarAnalisis();
  d.correr(edicion);
  await siguienteTarea();
  // Nada sobre la variable de la edición ni observadores: la misma propiedad simple de siempre.
  assert.deepEqual(JSON.stringify(d.correr("Object.getOwnPropertyDescriptor(window, '__AISUITED_EDICION__')")),
    '{"value":"aisuited","writable":true,"enumerable":true,"configurable":true}');
  assert.equal(html.dataset.theme, "grafito");
  assert.equal(html.dataset.edicion, undefined);
  html.dataset.theme = "inkpaper";
  await siguienteTarea();
  assert.equal(html.dataset.theme, "inkpaper");
  assert.equal(d.document.title, "");
  assert.equal(html.children[0].children.length, 1);
  assert.equal(JSON.stringify(d.correr("window.aisuitedEdicion")), '{"lite":false,"nombre":"aiSuited"}');
});

test("edicion_lite.js no toca los marcos internos (WebView2 corre el script en todos)", async () => {
  const d = dom();
  d.window.top = {};
  d.correr(scriptInicial("lite"));
  const html = d.insertarHtml();
  await siguienteTarea();
  assert.equal(html.dataset.theme, "grafito");
  assert.equal(html.dataset.edicion, undefined);
});
