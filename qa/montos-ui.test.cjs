// Montos de las manos en su unidad o en bb (ui/montos.js) y el replayer que los dibuja (ui/app.js).
// El replayer corre con un DOM mínimo y la respuesta real de la biblioteca para dos manos
// ficticias: qa/fixtures/replayer-montos.json, que genera y comprueba escritorio/tests/montos.rs.
// Corre con: node --test qa/montos-ui.test.cjs
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");
const root = path.join(__dirname, "..");
const ui = name => fs.readFileSync(path.join(root, "ui", name), "utf8");
const fixture = JSON.parse(fs.readFileSync(path.join(__dirname, "fixtures", "replayer-montos.json"), "utf8"));
const [torneo, cash] = fixture.manos;
const NB = " ";

// ---------------------------------------------------------------- un DOM mínimo
class Text {
  constructor(text) { this.textContent = String(text); this.parent = null; }
}
class Element {
  constructor(tag, page) {
    this.tagName = tag.toUpperCase(); this.page = page; this.children = []; this.parent = null;
    this.attributes = {}; this.dataset = {}; this.listeners = {}; this.hidden = false; this.title = "";
    this.classes = new Set(); this.style = { setProperty() {} };
    const el = this;
    this.classList = {
      add: (...names) => names.forEach(n => el.classes.add(n)),
      remove: (...names) => names.forEach(n => el.classes.delete(n)),
      contains: n => el.classes.has(n),
      toggle: (n, force) => { const on = force ?? !el.classes.has(n); on ? el.classes.add(n) : el.classes.delete(n); return on; },
    };
  }
  get id() { return this.attributes.id ?? ""; }
  set id(value) { this.attributes.id = String(value); }
  get className() { return [...this.classes].join(" "); }
  set className(value) { this.classes = new Set(String(value).split(/\s+/).filter(Boolean)); }
  get textContent() { return this.children.map(c => c.textContent).join(""); }
  set textContent(value) { this.replaceChildren(String(value)); }
  get firstElementChild() { return this.children.find(c => c instanceof Element) ?? null; }
  get rows() { return this.children.filter(c => c.tagName === "TR"); }
  adopt(item) {
    if (typeof item === "string" || typeof item === "number") item = new Text(item);
    if (item instanceof Element && item.tagName === "#FRAGMENT") { const kids = item.children; item.children = []; return kids.flatMap(k => this.adopt(k)); }
    if (item.parent) item.parent.children.splice(item.parent.children.indexOf(item), 1);
    item.parent = this;
    return [item];
  }
  append(...items) { for (const item of items) this.children.push(...this.adopt(item)); }
  prepend(...items) { this.children.unshift(...items.flatMap(item => this.adopt(item))); }
  replaceChildren(...items) { for (const c of this.children) c.parent = null; this.children = []; this.append(...items); }
  before(...items) { const p = this.parent; p.children.splice(p.children.indexOf(this), 0, ...items.flatMap(i => p.adopt(i))); }
  after(...items) { const p = this.parent; p.children.splice(p.children.indexOf(this) + 1, 0, ...items.flatMap(i => p.adopt(i))); }
  setAttribute(name, value) { if (name === "class") this.className = value; else this.attributes[name] = String(value); }
  getAttribute(name) { return this.attributes[name] ?? null; }
  removeAttribute(name) { delete this.attributes[name]; }
  addEventListener(name, action) { (this.listeners[name] ??= []).push(action); }
  click() { for (const action of this.listeners.click ?? []) action({ target: this }); }
  focus() {} show() { this.open = true; } showModal() { this.open = true; } close() { this.open = false; }
  getClientRects() { return []; } closest() { return null; }
  cloneNode(deep) {
    const copy = new Element(this.tagName, this.page);
    Object.assign(copy.attributes, this.attributes); Object.assign(copy.dataset, this.dataset);
    copy.classes = new Set(this.classes);
    if (deep) copy.append(...this.children.map(c => c instanceof Element ? c.cloneNode(true) : c.textContent));
    return copy;
  }
  matches(selector) {
    const m = /^([a-z]*)((?:\.[\w-]+)*)(?:#([\w-]+))?$/i.exec(selector);
    if (!m) return false;
    const [, tag, classes, id] = m;
    return (!tag || this.tagName === tag.toUpperCase()) && (!id || this.id === id)
      && classes.split(".").filter(Boolean).every(c => this.classes.has(c));
  }
  *walk() { for (const c of this.children) if (c instanceof Element) { yield c; yield* c.walk(); } }
  querySelectorAll(selector) { return [...this.walk()].filter(e => e.matches(selector)); }
  querySelector(selector) { return this.querySelectorAll(selector)[0] ?? null; }
}

// La página con lo que el replayer necesita de index.html.
function page(lang) {
  const doc = {};
  const make = tag => new Element(tag, doc);
  const html = make("html"), body = make("body"), limbo = make("div");
  html.append(body); body.append(limbo);
  const add = (parent, tag, id, className) => { const e = make(tag); if (id) e.id = id; if (className) e.className = className; parent.append(e); return e; };
  const replayer = add(body, "section", "replayer");
  const head = add(replayer, "header", null, "replayer-head");
  add(head, "p", "hand-meta", "hand-meta");
  const panel = add(replayer, "div", "table-panel");
  add(panel, "ol", "seats");
  const board = add(panel, "ol", "board");
  for (let i = 0; i < 5; i++) add(board, "li", null, "card-slot");
  add(panel, "output", "pot");
  add(replayer, "p", "action-status");
  const actions = add(body, "div", null, "cab-actions");
  add(actions, "button", "btn-replay-selection");
  const seatTemplate = add(body, "template", "seat-template");
  seatTemplate.content = make("#fragment");
  const seat = make("li"); seat.className = "seat";
  for (const part of ["seat-name", "seat-stack", "seat-cards", "seat-bet"]) add(seat, "span", null, part);
  seatTemplate.content.append(seat);
  add(body, "ol", "tour-steps");
  add(body, "tbody", "hands-body");
  Object.assign(doc, {
    documentElement: html, body, title: "aiSuited",
    createElement: tag => make(tag), createDocumentFragment: () => make("#fragment"),
    createTreeWalker: () => ({ nextNode: () => null }),
    querySelectorAll: selector => html.querySelectorAll(selector),
    querySelector: selector => html.querySelector(selector),
    addEventListener() {},
    getElementById(id) {
      const found = [...html.walk()].find(e => e.id === id);
      if (found) return found;
      return add(limbo, "div", id);
    },
  });
  const saved = new Map([["aiSuited.tourSeen", "1"]]);
  const storage = { getItem: k => saved.get(k) ?? null, setItem: (k, v) => saved.set(k, String(v)), removeItem: k => saved.delete(k) };
  const events = [];
  const window = { addEventListener(name, action) { (window.listeners[name] ??= []).push(action); }, listeners: {},
    dispatchEvent(event) { events.push(event.type); for (const action of window.listeners[event.type] ?? []) action(event); },
    scrollTo() {} };
  const context = vm.createContext({
    window, document: doc, navigator: { languages: [lang] }, NodeFilter: { SHOW_TEXT: 4 },
    localStorage: storage, sessionStorage: { getItem: () => null, setItem() {}, removeItem() {} },
    CustomEvent: class { constructor(type, init) { this.type = type; this.detail = init?.detail; } },
    performance: { now: () => 0 }, requestAnimationFrame() {}, saveStudyPreferences: async () => {},
  });
  window.window = window;
  for (const file of ["locale.js", "metric-locales.js", "montos.js", "app.js", "historia.js"]) vm.runInContext(ui(file), context);
  vm.runInContext(`chooseLanguage(${JSON.stringify(lang)})`, context);
  // Los objetos y listas del contexto se copian a este para compararlos con deepEqual.
  const run = source => {
    const value = vm.runInContext(source, context);
    return value && typeof value === "object" ? JSON.parse(JSON.stringify(value)) : value;
  };
  return { run, doc, saved, events, context };
}

// Lo que se ve de la mesa: nombre, stack, apuesta; el bote, la línea de acción y la base en bb.
function mesa(p, hand, paso) {
  p.context.mano = hand;
  p.run(`state.hand = mano; state.step = ${paso}; renderReplay();`);
  const seats = p.doc.getElementById("seats").children.map(s => ({
    name: s.querySelector(".seat-name").textContent,
    stack: s.querySelector(".seat-stack").textContent,
    bet: s.querySelector(".seat-bet").textContent,
    folded: s.classList.contains("is-folded"),
  }));
  const base = p.doc.getElementById("amount-base");
  return { seats, pot: p.doc.getElementById("pot").textContent, action: p.doc.getElementById("action-status").textContent,
    base: base.hidden ? "" : base.textContent, toggle: p.doc.querySelector(".unidad-montos").children.map(b => [b.textContent, b.getAttribute("aria-pressed")]) };
}
const paso = (hand, actor, action) => hand.steps.findIndex(s => s.actor === actor && s.action === action);

// ---------------------------------------------------------------- formato
test("fichas, moneda y bb en los seis idiomas, con cifras compactas desde 10 000", () => {
  const p = page("es");
  const casos = {
    es: ["8,450", "12.5k", "48.3k", "121k", "1.25M", "1M", "-95.1k", "87.35", "100", "+3", `23.5${NB}bb`, `100${NB}bb`, `0.13${NB}bb`, `1,250${NB}bb`, `-17${NB}bb`],
    en: ["8,450", "12.5k", "48.3k", "121k", "1.25M", "1M", "-95.1k", "87.35", "100", "+3", `23.5${NB}bb`, `100${NB}bb`, `0.13${NB}bb`, `1,250${NB}bb`, `-17${NB}bb`],
    pt: ["8.450", "12,5k", "48,3k", "121k", "1,25M", "1M", "-95,1k", "87,35", "100", "+3", `23,5${NB}bb`, `100${NB}bb`, `0,13${NB}bb`, `1.250${NB}bb`, `-17${NB}bb`],
    de: ["8.450", "12,5k", "48,3k", "121k", "1,25M", "1M", "-95,1k", "87,35", "100", "+3", `23,5${NB}bb`, `100${NB}bb`, `0,13${NB}bb`, `1.250${NB}bb`, `-17${NB}bb`],
    zh: ["8,450", "12.5k", "48.3k", "121k", "1.25M", "1M", "-95.1k", "87.35", "100", "+3", `23.5${NB}bb`, `100${NB}bb`, `0.13${NB}bb`, `1,250${NB}bb`, `-17${NB}bb`],
    ru: [`8${NB}450`, "12,5k", "48,3k", "121k", "1,25M", "1M", "-95,1k", "87,35", "100", "+3", `23,5${NB}bb`, `100${NB}bb`, `0,13${NB}bb`, `1${NB}250${NB}bb`, `-17${NB}bb`],
  };
  for (const [lang, expected] of Object.entries(casos)) {
    p.run(`activeLang = ${JSON.stringify(lang)}`);
    const actual = p.run(`[formatChips(8450), formatChips(12500), formatChips(48250), formatChips(120650), formatChips(1249750),
      formatChips(999950), formatChips(-95050, true), formatMoney(87.35), formatMoney(100), formatMoney(3, true),
      formatBb(23.5), formatBb(100), formatBb(0.125), formatBb(1250), formatBb(-17, true)]`);
    assert.deepEqual(actual, expected, lang);
  }
  // Una personalización puede pedir cifras completas.
  p.run("activeLang = 'es'; montos.compactas = false");
  assert.equal(p.run("formatChips(1249750)"), "1,249,750");
});

test("cada monto sale en su unidad o en bb, y avisa si la ciega grande es supuesta o falta", () => {
  const p = page("es");
  const parts = (n, units) => p.run(`amountParts(${n}, ${JSON.stringify(units)}, { sign: true })`);
  const torneoU = { format: "tournament", currency: "chips", bb: 2000, bbAssumed: false };
  const cashU = { format: "cash", currency: "USD", bb: 1, bbAssumed: false };
  assert.deepEqual(parts(49750, torneoU), { value: "+49.8k", unit: "", title: "49,750 fichas", note: "" });
  assert.deepEqual(parts(3.4, cashU), { value: "+3.40", unit: "", title: "3.40 USD", note: "" });
  p.run("setAmountUnit('bb', false)");
  assert.deepEqual(parts(49750, torneoU), { value: "+24.9", unit: "bb", title: "49,750 fichas", note: "" });
  assert.deepEqual(parts(49750, { ...torneoU, bbAssumed: true }).note, "assumed");
  // Sin ciega grande, el monto queda en su unidad y se nota.
  assert.deepEqual(parts(49750, { ...torneoU, bb: null }), { value: "+49.8k", unit: "", title: "49,750 fichas", note: "missing" });
  assert.equal(p.run(`amountWithUnit(12000, ${JSON.stringify(torneoU)})`), `6${NB}bb`);
  p.run("setAmountUnit('native', false)");
  assert.equal(p.run(`amountWithUnit(12000, ${JSON.stringify(torneoU)})`), "12,000 fichas");
  assert.equal(p.run(`amountWithUnit(3.4, ${JSON.stringify(cashU)})`), `3.40${NB}USD`);
});

// ---------------------------------------------------------------- preferencia
test("la unidad es una preferencia guardada que mueve todos los interruptores y avisa a las vistas", () => {
  const p = page("es");
  assert.equal(p.run("amountUnit"), "native");
  assert.equal(p.run("readAmountUnit('bb') + readAmountUnit('fichas') + readAmountUnit(null)"), "bbnativenative");
  const toggles = p.doc.querySelectorAll(".unidad-montos");
  assert.equal(toggles.length, 2, "uno en el replayer y otro en la lista de manos");
  assert.equal(toggles[0].getAttribute("aria-label"), "Montos en");
  toggles[1].children[1].click();
  assert.equal(p.run("amountUnit"), "bb");
  assert.equal(p.saved.get("aiSuited.amountUnit"), "bb");
  assert.equal(p.doc.documentElement.dataset.montos, "bb");
  assert.deepEqual(p.events, ["amount-unit"]);
  for (const box of toggles) assert.deepEqual(box.children.map(b => b.getAttribute("aria-pressed")), ["false", "true"]);
  // Volver a elegir la misma unidad no repite el aviso.
  toggles[0].children[1].click();
  assert.deepEqual(p.events, ["amount-unit"]);
  // Al volver a abrir, la unidad guardada se aplica antes de dibujar.
  const otra = page("es");
  otra.saved.set("aiSuited.amountUnit", "bb");
  otra.run("setAmountUnit(stored(amountUnitKey), false)");
  assert.equal(otra.run("amountUnit"), "bb");
  // La lista nombra su unidad: fichas, moneda o las dos.
  assert.equal(p.run(`nativeUnitName(${JSON.stringify(fixture.lista)})`), "Fichas y moneda");
  assert.equal(p.run(`nativeUnitName([${JSON.stringify(fixture.lista[1])}])`), "Moneda");
});

// ---------------------------------------------------------------- replayer
test("el replayer de un torneo en fichas y en bb: stacks de cada paso, apuestas delante y bote", () => {
  const p = page("es");
  const tresBet = paso(torneo, "Hero", "Sube");
  let vista = mesa(p, torneo, tresBet);
  assert.deepEqual(vista.seats, [
    { name: "Hero", stack: "34k", bet: "14k", folded: false },
    { name: "Nube_7", stack: "121k", bet: "4,500", folded: false },
    { name: "Caracol", stack: "1.25M", bet: "", folded: true },
    { name: "Faro", stack: "95.1k", bet: "1,000", folded: true },
  ]);
  assert.equal(vista.pot, "20.5k");
  assert.equal(vista.action, "Preflop · Hero · Sube · 14,000 fichas");
  assert.deepEqual(vista.toggle, [["Fichas", "true"], ["bb", "false"]]);
  assert.equal(vista.base, "", "la base en bb solo se ve en bb");

  p.run("setAmountUnit('bb')");
  vista = mesa(p, torneo, tresBet);
  assert.deepEqual(vista.seats.map(s => [s.stack, s.bet]), [
    [`17${NB}bb`, `7${NB}bb`], [`60.3${NB}bb`, `2.3${NB}bb`], [`624.9${NB}bb`, ""], [`47.5${NB}bb`, `0.5${NB}bb`]]);
  assert.equal(vista.pot, `10.3${NB}bb`);
  assert.equal(vista.action, `Preflop · Hero · Sube · 7${NB}bb`);
  assert.equal(vista.base, "1 bb = 2,000 fichas");
  assert.deepEqual(vista.toggle, [["Fichas", "false"], ["bb", "true"]]);
  // La cifra exacta queda en el title.
  assert.equal(p.doc.getElementById("seats").children[0].querySelector(".seat-stack").title, "34,000 fichas");

  // All-in en el turn y el cobro al final.
  vista = mesa(p, torneo, paso(torneo, "Hero", "Apuesta (all-in)"));
  assert.equal(vista.seats[0].stack, "All-in");
  assert.equal(vista.seats[0].bet, `12.5${NB}bb`);
  vista = mesa(p, torneo, torneo.steps.length - 1);
  assert.deepEqual(vista.seats.map(s => s.stack), [`49${NB}bb`, `38.6${NB}bb`, `624.9${NB}bb`, `47.5${NB}bb`]);
  assert.ok(vista.seats.every(s => s.bet === ""));

  // Ciega supuesta: se nota de forma discreta junto al interruptor.
  vista = mesa(p, { ...torneo, bbAssumed: true }, tresBet);
  assert.equal(vista.base, "1 bb = 2,000 fichas · Ciega supuesta");
  assert.match(p.doc.getElementById("amount-base").title, /se tomó lo que se pagó/);
  // Sin ciega grande, el replayer sigue en fichas y lo dice.
  vista = mesa(p, { ...torneo, bb: null }, tresBet);
  assert.equal(vista.seats[0].stack, "34k");
  assert.equal(vista.base, "Sin ciega grande");
});

test("el replayer de cash en moneda y en bb, en español e inglés", () => {
  for (const [lang, native, inBb] of [
    ["es", { stack: "84.85", action: `Flop · Hero · Recupera la apuesta no igualada · 3.40${NB}USD`, toggle: "Moneda" },
      { stack: `84.9${NB}bb`, action: `Flop · Hero · Recupera la apuesta no igualada · 3.4${NB}bb` }],
    ["en", { stack: "84.85", action: `Flop · Hero · Uncalled bet returned · 3.40${NB}USD`, toggle: "Currency" },
      { stack: `84.9${NB}bb`, action: `Flop · Hero · Uncalled bet returned · 3.4${NB}bb` }],
  ]) {
    const p = page(lang);
    const devuelta = paso(cash, "Hero", "Recupera la apuesta no igualada");
    let vista = mesa(p, cash, devuelta);
    assert.equal(vista.seats[0].stack, native.stack, lang);
    assert.equal(vista.seats[0].bet, "", lang);
    assert.equal(vista.action, native.action, lang);
    assert.equal(vista.toggle[0][0], native.toggle, lang);
    p.run("setAmountUnit('bb')");
    vista = mesa(p, cash, devuelta);
    assert.equal(vista.seats[0].stack, inBb.stack, lang);
    assert.equal(vista.action, inBb.action, lang);
    assert.equal(vista.base, "1 bb = 1 USD", lang);
    assert.equal(vista.seats[2].folded, true, lang);
  }
});

test("la lista de manos y las sesiones usan la misma unidad", () => {
  const p = page("es");
  const cell = () => p.doc.createElement("td");
  const pintar = hand => { const c = cell(); p.context.celda = c; p.context.mano = hand; p.run("paintHandResult(celda, mano)"); return c; };
  let [t, c] = fixture.lista.map(pintar);
  assert.deepEqual([t.textContent, c.textContent], ["+49.8k", "+3"]);
  assert.equal(t.getAttribute("aria-label"), "Resultado: +49.8k");
  assert.ok(t.classList.contains("is-win"));
  p.run("setAmountUnit('bb', false)");
  [t, c] = fixture.lista.map(pintar);
  assert.deepEqual([t.textContent, c.textContent], [`+24.9${NB}bb`, `+3${NB}bb`]);
  assert.equal(pintar({ ...fixture.lista[0], bbAssumed: true }).dataset.nota, "assumed");
  // Las sesiones traen su resultado en bb hecho por la biblioteca (cada mano con su nivel).
  assert.deepEqual(fixture.sesiones.map(s => [s.format, s.result, s.resultBb, s.handsWithoutBb]),
    [["cash", 3, 3, 0], ["tournament", 49750, 24.875, 0]]);
});
