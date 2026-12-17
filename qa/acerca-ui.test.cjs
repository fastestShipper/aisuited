// «Acerca de aiSuited» y el aviso de versión vieja (ui/acerca.js): los días se cuentan entre la
// fecha de la versión y la fecha de esta computadora, sin internet. Avisa con más de 30 días,
// «Ahora no» lo calla 7 días y un reloj atrasado no avisa ni muestra días negativos.
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");
const root = path.join(__dirname, "..");
const ui = name => fs.readFileSync(path.join(root, "ui", name), "utf8");

function contexto() {
  const context = vm.createContext({
    navigator: { languages: ["es"] },
    localStorage: { getItem: () => null }, sessionStorage: { getItem: () => null },
    NodeFilter: { SHOW_TEXT: 4 },
    document: { documentElement: {}, body: {}, getElementById: () => null, createTreeWalker: () => ({ nextNode: () => null }), querySelectorAll: () => [] },
    Intl, Date,
  });
  for (const source of ["locale", "acerca"]) vm.runInContext(ui(source + ".js"), context);
  return source => vm.runInContext(source, context);
}
const run = contexto();
const dias = (fecha, hoy) => run(`versionDias(${JSON.stringify(fecha)}, ${JSON.stringify(hoy)})`);
const vieja = (fecha, hoy) => run(`versionVieja(versionDias(${JSON.stringify(fecha)}, ${JSON.stringify(hoy)}))`);

test("cuenta días de calendario desde la fecha de la versión", () => {
  assert.equal(dias("2026-12-20", "2026-12-20"), 0);
  assert.equal(dias("2026-12-20", "2026-12-21"), 1);
  assert.equal(dias("2026-12-20", "2027-01-19"), 30);
  assert.equal(dias("2026-12-20", "2027-01-20"), 31);
  // cambio de año y año bisiesto
  assert.equal(dias("2026-12-31", "2027-01-01"), 1);
  assert.equal(dias("2028-02-28", "2028-03-01"), 2);
  // fechas que no existen o vacías
  assert.equal(dias("2026-02-30", "2026-12-20"), null);
  assert.equal(dias("", "2026-12-20"), null);
  assert.equal(dias("2026-12-20", "ayer"), null);
});

test("avisa solo con más de un mes (más de 30 días)", () => {
  assert.equal(vieja("2026-12-20", "2026-12-20"), false); // mismo día
  assert.equal(vieja("2026-12-20", "2027-01-19"), false); // 30 días
  assert.equal(vieja("2026-12-20", "2027-01-20"), true);  // 31 días, ya en el año siguiente
  assert.equal(vieja("2026-12-20", "2027-06-01"), true);
  assert.equal(vieja("2026-12-20", "2026-11-01"), false); // reloj atrasado
  assert.equal(vieja("", "2027-06-01"), false);          // sin fecha de versión
});

test("un reloj atrasado no muestra días negativos", () => {
  assert.equal(run(`versionHace(versionDias("2026-12-20", "2026-12-10"), "es")`), "");
  assert.equal(run(`versionMostrarAviso("2026-12-20", "2026-12-10", null)`), false);
});

test("dice la fecha y hace cuánto en el idioma de la interfaz", () => {
  assert.equal(run(`versionFecha("2026-12-20", "es")`), "20 de diciembre de 2026");
  assert.equal(run(`versionFecha("2026-12-20", "es", false)`), "20 de diciembre");
  assert.equal(run(`versionFecha("2026-12-20", "en")`), "December 20, 2026");
  assert.equal(run(`versionHace(0, "es")`), "hoy");
  assert.equal(run(`versionHace(1, "es")`), "ayer");
  assert.equal(run(`versionHace(12, "es")`), "hace 12 días");
  assert.equal(run(`versionHace(35, "en")`), "35 days ago");
  assert.equal(run(`versionHace(35, "pt")`), "há 35 dias");
  for (const lang of ["es", "en", "pt", "de", "zh", "ru"]) {
    assert.ok(run(`versionFecha("2026-12-20", ${JSON.stringify(lang)})`).length > 4, lang);
    assert.ok(run(`versionHace(35, ${JSON.stringify(lang)})`).includes("35"), lang);
  }
});

test("«Ahora no» calla el aviso 7 días", () => {
  assert.equal(run(`versionCallarHasta("2027-01-24")`), "2027-01-31");
  assert.equal(run(`versionCallarHasta("2027-12-28")`), "2028-01-04");
  const muestra = hoy => run(`versionMostrarAviso("2026-12-20", ${JSON.stringify(hoy)}, "2027-01-31")`);
  assert.equal(muestra("2027-01-24"), false); // el mismo día del «Ahora no»
  assert.equal(muestra("2027-01-30"), false); // a los 6 días
  assert.equal(muestra("2027-01-31"), true);  // a los 7 días vuelve
  assert.equal(muestra("2027-03-01"), true);
  // si el reloj retrocede y quedan más de 7 días de silencio, no se respeta un silencio imposible
  assert.equal(run(`versionCallada("2027-01-31", "2027-01-20")`), false);
  // sin «Ahora no» guardado, o guardado con basura, se avisa
  assert.equal(run(`versionMostrarAviso("2026-12-20", "2027-01-24", null)`), true);
  assert.equal(run(`versionMostrarAviso("2026-12-20", "2027-01-24", "mañana")`), true);
});

test("hoy es la fecha local de esta computadora", () => {
  // 2 de enero de 2027 a las 0:30 en la hora local, sin pasar por UTC
  assert.equal(run(`versionHoy(new Date(2027, 0, 2, 0, 30))`), "2027-01-02");
  assert.equal(run(`versionHoy(new Date(2026, 11, 31, 23, 59))`), "2026-12-31");
});

test("los textos nuevos están en los seis idiomas y el aviso usa los mismos botones", () => {
  const html = ui("index.html");
  for (const texto of ["Acerca de aiSuited", "Edición", "Sistema", "Sitio web", "Código fuente", "Licencia",
    "Ver si hay una versión nueva", "Ver descargas", "Ahora no"]) {
    assert.ok(html.includes(">" + texto + "<"), texto);
    const filas = run(`translations[${JSON.stringify(texto)}]`);
    assert.equal(filas?.length, 5, texto);
    assert.ok(filas.every(Boolean), texto);
    // el inglés siempre cambia el texto: comprueba que la fila no quedó en español
    assert.notEqual(filas[0], texto, texto);
  }
  for (const texto of ["Tu {0} es del {1} ({2}). Puede haber una versión nueva.", "Versión {0}", "Acerca de {0}"]) {
    assert.ok(run(`translations[${JSON.stringify(texto)}]`).every(fila => fila.includes("{0}")), texto);
  }
  // Los enlaces de fuera se abren con un destino de la lista fija, nunca con una dirección.
  assert.doesNotMatch(html, /data-pagina="https?:/);
  assert.match(ui("acerca.js"), /invoke\("abrir_pagina", \{ destino, idioma: activeLang \}\)/);
  assert.doesNotMatch(ui("acerca.js"), /fetch\(|XMLHttpRequest|WebSocket|https?:\/\/\w/);
});
