// Traducciones de la interfaz y de WikiPoker. Corre con: node --test qa/idiomas.test.cjs
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");
const root = path.join(__dirname, "..");
const ui = name => fs.readFileSync(path.join(root, "ui", name), "utf8");
const langs = ["en", "pt", "de", "zh", "ru"];

// La tabla completa: locale.js y los módulos que suman filas con addTranslations.
const context = vm.createContext({
  navigator: { languages: ["es"] }, NodeFilter: { SHOW_TEXT: 4 },
  document: { documentElement: {}, body: {}, getElementById: () => null,
    createTreeWalker: () => ({ nextNode: () => null }), querySelectorAll: () => [] },
});
vm.runInContext(ui("locale.js"), context);
for (const file of fs.readdirSync(path.join(root, "ui")).filter(f => f.endsWith(".js") && f !== "locale.js")) {
  for (const block of ui(file).matchAll(/addTranslations\(`([\s\S]*?)`\)/g)) vm.runInContext("addTranslations(`" + block[1] + "`)", context);
}
const table = vm.runInContext("translations", context);

test("cada fila de la tabla trae los cinco idiomas, sin celdas vacías", () => {
  for (const [key, values] of Object.entries(table)) {
    assert.equal(values.length, langs.length, key);
    // Algunas claves llevan espacios a propósito (« o »): la traducción conserva los mismos bordes.
    const edges = text => [text.match(/^\s*/)[0], text.match(/\s*$/)[0]].join("|");
    values.forEach((value, i) => assert.ok(value.trim() && edges(value) === edges(key), `«${key}» [${langs[i]}]`));
    const marks = text => (text.match(/\{\d+\}/g) || []).sort().join();
    values.forEach((value, i) => assert.equal(marks(value), marks(key), `${key} [${langs[i]}]: marcadores {n}`));
  }
});

// Texto escrito a mano en index.html que se ve en pantalla o lo lee el lector de pantalla.
// Quedan fuera los nombres propios y las siglas, que son iguales en todos los idiomas.
const propios = new Set(["aiSuited", "Solo", "Replayer", "Ultra Light · Inkpaper", "bb/100", "All-in EV", "Showdown (bb)",
  "AF", "AFq", "Board", "M", "s", "Español", "English", "Português", "Deutsch", "中文", "Русский",
  "Activa JavaScript para importar y revisar manos."]);
test("todo el texto de index.html tiene traducción, incluidos placeholder, title y aria-label", () => {
  const html = ui("index.html").replace(/<(script|style|svg)\b[\s\S]*?<\/\1>/g, "").replace(/<!--[\s\S]*?-->/g, "");
  const found = [];
  for (const [, text] of html.matchAll(/>([^<]+)</g)) {
    const value = text.replace(/\s+/g, " ").trim();
    if (/\p{L}/u.test(value)) found.push(value);
  }
  for (const [, , value] of html.matchAll(/\s(aria-label|placeholder|title)="([^"]+)"/g)) found.push(value.trim());
  const missing = [...new Set(found)].filter(value => !table[value] && !propios.has(value));
  assert.deepEqual(missing, []);
  for (const value of ["Pídele a spewtard", "me deje comparar dos sesiones", "Capturas elegidas", "Enviar pedido",
    "aiSuited · Revisión pospartida"]) assert.ok(table[value], value);
});

// study.js se carga justo después de locale.js: sus textos fijos no dependen de las tablas de otros módulos.
test("los textos de study.js están en la tabla de locale.js, en todos los idiomas", () => {
  const own = vm.createContext({ navigator: { languages: ["es"] }, NodeFilter: { SHOW_TEXT: 4 },
    document: { documentElement: {}, body: {}, getElementById: () => null,
      createTreeWalker: () => ({ nextNode: () => null }), querySelectorAll: () => [] } });
  vm.runInContext(ui("locale.js"), own);
  const base = vm.runInContext("translations", own);
  const keys = [...ui("study.js").matchAll(/\btr\(\s*(["'`])((?:(?!\1)[^\\]|\\.)*)\1/g)].map(m => m[2]);
  assert.ok(keys.length > 30, "tr() de study.js");
  assert.deepEqual([...new Set(keys)].filter(key => !base[key]), []);
  for (const key of [" o ", " y ", "De tu carpeta de personalización", "{0} manos elegidas"]) {
    assert.equal(base[key]?.length, langs.length, key);
    // Una sola fila por texto: los módulos no la repiten.
    const rows = fs.readdirSync(path.join(root, "ui")).filter(f => f.endsWith(".js"))
      .flatMap(f => ui(f).split("\n").filter(line => line.startsWith(key + "|")));
    assert.equal(rows.length, 1, key);
  }
  assert.equal(base["{0} manos elegidas"][0], "{0} selected hands");
  assert.equal(base[" o "][2], " oder ");
});

// Los avisos del lector llegan desde Rust a «Detalles de importación» y se traducen con tr(motivo, manos).
test("los avisos del lector al importar tienen traducción, con el número de manos", () => {
  const rust = fs.readFileSync(path.join(root, "escritorio", "src", "sources.rs"), "utf8");
  const warnings = [...rust.matchAll(/const WARNING_\w+: &str = "([^"]+)";/g)].map(m => m[1]);
  assert.equal(warnings.length, 2);
  for (const value of [...warnings, "Otros archivos", "Ejemplo: {0}"]) assert.ok(table[value], value);
  for (const value of warnings) assert.match(value, /\{0\}/, value);
});

test("la recolección de textos cubre placeholder, title y el título de la ventana", () => {
  const nodes = [];
  const item = (name, value) => ({ name, value, getAttribute: n => n === name ? value : null,
    setAttribute(n, v) { this.value = v; }, isConnected: true });
  const fields = { "aria-label": [item("aria-label", "Capturas elegidas")],
    placeholder: [item("placeholder", "me deje comparar dos sesiones")], title: [item("title", "Cerrar")] };
  const page = vm.createContext({
    navigator: { languages: ["pt-BR"] }, NodeFilter: { SHOW_TEXT: 4 },
    document: { title: "aiSuited · Revisión pospartida", documentElement: {}, body: {}, getElementById: () => null,
      createTreeWalker: () => ({ nextNode: () => nodes.shift() ?? null }),
      querySelectorAll: selector => fields[selector.slice(1, -1)] ?? [] },
  });
  vm.runInContext(ui("locale.js"), page);
  vm.runInContext('chooseLanguage("pt")', page);
  assert.equal(fields.placeholder[0].value, "me deixe comparar duas sessões");
  assert.equal(fields["aria-label"][0].value, "Capturas escolhidas");
  assert.equal(fields.title[0].value, "Fechar");
  assert.equal(page.document.title, "aiSuited · Revisão pós-sessão");
  vm.runInContext('chooseLanguage("es")', page);
  assert.equal(page.document.title, "aiSuited · Revisión pospartida");
});

// Las tablas propias de Curva, Marcas, Perfiles y el lector usan el mismo término que la tabla general.
// Excepción: en Marcas, «Anterior» y «Siguiente» pasan de página (zh 上一页, pt «Próxima» página).
const pagina = new Set(["marcas.js:Anterior:zh", "marcas.js:Siguiente:zh", "marcas.js:Siguiente:pt"]);
const tablas = { "curva.js": /const labels=(\{[\s\S]*?\n  \});/, "marcas.js": /const translations = (\{[\s\S]*?\n  \});/,
  "perfiles.js": /const text = (\{[\s\S]*?\n  \});/, "estudio/lector.js": /const labels = (\{[\s\S]*?\n  \});/ };
test("las tablas de cada módulo tienen seis idiomas y un solo término por idioma", () => {
  for (const [file, pattern] of Object.entries(tablas)) {
    const match = ui(file).match(pattern);
    assert.ok(match, file);
    const own = vm.runInNewContext("(" + match[1] + ")");
    for (const lang of ["es", ...langs]) assert.equal(own[lang].length, own.es.length, `${file} ${lang}`);
    own.es.forEach((source, i) => {
      if (!table[source]) return;
      langs.forEach((lang, j) => {
        if (pagina.has(`${file}:${source}:${lang}`)) return;
        assert.equal(own[lang][i], table[source][j], `${file} «${source}» [${lang}]`);
      });
    });
  }
  const marks = vm.runInNewContext("(" + ui("marcas.js").match(tablas["marcas.js"])[1] + ")");
  assert.equal(marks.en[0], "Bookmarked decisions");
  assert.equal(marks.en[1], "Tag and note");
  assert.equal(table["Reproducir selección"][1], "Reproduzir seleção");
});

const lectura = name => JSON.parse(fs.readFileSync(path.join(root, "ui", "estudio", name), "utf8"));
test("WikiPoker trae el glosario y las salas en inglés y portugués, con los mismos términos", () => {
  const es = lectura("glosario.json"), salas = lectura("salas.json");
  assert.equal(es.entries.length, 178);
  for (const lang of ["en", "pt"]) {
    const g = lectura(`glosario.${lang}.json`);
    assert.equal(g.lang, lang);
    assert.match(g.credit, /CC BY-SA 4\.0/);
    assert.match(g.credit, /aiSuited/);
    assert.deepEqual(g.entries.map(e => e.id), es.entries.map(e => e.id));
    for (const entry of g.entries) {
      assert.ok(entry.title.trim() && entry.text.trim().length > 20, `${lang} ${entry.id}`);
      assert.doesNotMatch(entry.text, /[¿¡ñ]|\b(?:el|los|las|del|según|también)\b/i, `${lang} ${entry.id}: texto en español`);
    }
    const s = lectura(`salas.${lang}.json`);
    assert.deepEqual(s.map(x => [x.id, x.title, x.source]), salas.map(x => [x.id, x.title, x.source]));
    s.forEach((x, i) => assert.notEqual(x.text, salas[i].text, `${lang} ${x.id}`));
    const all = JSON.stringify([g, s]).toLowerCase();
    for (const word of ["open source", "código abierto", "código aberto", "open-source"]) assert.ok(!all.includes(word), word);
  }
});

// El lector se ejecuta con un DOM mínimo para ver qué archivo pide y qué muestra en cada idioma.
function lector(lang) {
  const fetched = [];
  class Node {
    constructor(tag) { this.tag = tag; this.children = []; this.attributes = {}; this.listeners = {}; this.textContent = ""; }
    append(...items) { for (const item of items) this.children.push(typeof item === "string" ? { textContent: item } : item); }
    replaceChildren() { this.children = []; }
    setAttribute(name, value) { this.attributes[name] = value; }
    addEventListener(name, action) { this.listeners[name] = action; }
    showModal() { this.open = true; }
    close() { this.open = false; this.listeners.close?.(); }
    focus() {}
    text() { return [this.textContent, ...this.children.map(c => c.text ? c.text() : c.textContent)].join(" "); }
    find(tag) { return this.tag === tag ? this : this.children.map(c => c.find?.(tag)).find(Boolean); }
  }
  const body = new Node("body");
  const page = vm.createContext({
    document: { documentElement: { lang }, body, activeElement: null, createElement: tag => new Node(tag), getElementById: () => null },
    fetch: async url => { fetched.push(url); return { ok: true, json: async () => lectura(url.replace("estudio/", "")) }; },
    String, Object, Map, Error,
  });
  page.window = page;
  vm.runInContext(ui("estudio/lector.js"), page);
  return { page, body, fetched };
}
test("el lector elige el glosario por idioma y muestra inglés cuando falta el idioma", async () => {
  const casos = { es: ["estudio/glosario.json", "Acción que"], en: ["estudio/glosario.en.json", "Whose turn"],
    pt: ["estudio/glosario.pt.json", "De quem é a vez"], de: ["estudio/glosario.en.json", "Whose turn"],
    zh: ["estudio/glosario.en.json", "Whose turn"], ru: ["estudio/glosario.en.json", "Whose turn"] };
  for (const [lang, [file, start]] of Object.entries(casos)) {
    const { page, body, fetched } = lector(lang);
    await page.abrirLectura("glosario/action");
    assert.deepEqual(fetched, [file], lang);
    const dialog = body.children[0];
    const text = dialog.text();
    assert.ok(text.includes(start), `${lang}: ${text.slice(0, 200)}`);
    assert.equal(["de", "zh", "ru"].includes(lang), /Englisch|英文|английском/.test(text), `${lang}: aviso de inglés`);
    if (lang !== "es") assert.match(text, /aiSuited · CC BY-SA/);
  }
  const { page, body } = lector("pt");
  await page.abrirLectura("salas/ggpoker");
  assert.ok(body.children[0].text().includes("Abra o PokerCraft"));
});

test("en portugués, buscar el término en inglés encuentra el título traducido", async () => {
  const { page, body } = lector("pt");
  await page.abrirLectura("glosario");
  const input = body.children[0].find("input");
  input.value = "variance";
  input.listeners.input();
  assert.ok(body.children[0].text().includes("Variância"));
});
