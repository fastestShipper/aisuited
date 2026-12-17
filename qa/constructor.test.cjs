// Armar escenario con clics: escenario → filtro → frase → búsqueda → el mismo escenario.
const {test} = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");

const env = vm.createContext({
  navigator: {languages: ["es"]}, NodeFilter: {SHOW_TEXT: 4},
  document: {documentElement: {}, body: {}, getElementById: () => null,
    createTreeWalker: () => ({nextNode: () => null}), querySelectorAll: () => []},
  byId: () => ({addEventListener() {}}), window: {addEventListener() {}}, filter: {addEventListener() {}},
  metricTitle: m => m.label, metricDescription: m => m.description,
});
for (const file of ["locale", "study", "consultas", "constructor"])
  vm.runInContext(fs.readFileSync(path.join(__dirname, "..", "ui", file + ".js"), "utf8"), env);
const run = s => JSON.parse(JSON.stringify(vm.runInContext(s, env) ?? null));
const js = v => JSON.stringify(v);
const fecha = "new Date(2026,11,16,12)";
const vacio = () => run("escenarioVacio()");
const normal = S => run(`normalizarEscenario(${js(S)})`);
const filtro = S => run(`filtroEscenario(${js(S)})`);
const frase = S => run(`fraseEscenario(${js(S)})`);
const deFiltro = f => run(`escenarioDeFiltro(${js(f)})`);
const ordenado = v => run(`JSON.stringify(ordenado(${js(v)}))`);

// Todas las líneas que ofrece la pantalla, con y sin hero y rival, y cada pieza de contexto.
function escenarios() {
  const out = [];
  const lineas = run("lineasPreflop.filter(l=>l.a).map(l=>({f:l.f,papel:l.papel||''}))");
  for (const l of lineas) for (const hero of ["", "MP2", "CO", "BTN", "SB", "BB"]) {
    for (const rival of l.papel ? ["", "MP1", "MP2", "CO", "BTN", "SB", "BB"] : [""]) {
      const S = {...vacio(), hero, rival};
      S.calles.preflop = l.f.split(" ");
      if (!run(`lineaPreflopPosible(${js(S)}, ${js(S.calles.preflop)})`)) continue;
      if (rival && !run(`rivalValido(${js(S)}, ${js(l.papel)})`)) continue;
      if (!Object.keys(filtro(S)).length) continue;
      out.push(S);
    }
  }
  const post = run("lineasPostflop.filter(l=>l.a).map(l=>({f:l.f,calles:l.calles||['flop','turn','river']}))");
  for (const l of post) for (const calle of l.calles) {
    const solo = vacio();
    solo.calles[calle] = l.f.split(" ");
    const conPreflop = {...vacio(), hero: "BB", stack: "20-40"};
    conPreflop.calles = {...conPreflop.calles, preflop: ["r:open", "h:call"], [calle]: l.f.split(" ")};
    out.push(solo, conPreflop);
  }
  // Cada línea preflop seguida de jugadas en el flop, el turn o el river.
  const despues = [["flop", ["h:check"]], ["flop", ["h:cbet", "r:xr"]], ["turn", ["r:bet", "h:call"]],
    ["river", ["h:bet", "r:raise", "h:call"]], ["flop", ["r:cbet", "h:call"]]];
  for (const l of lineas) for (const hero of ["CO", "BB"]) {
    for (const [calle, fichas] of despues) {
      const S = {...vacio(), hero};
      S.calles = {...S.calles, preflop: l.f.split(" "), [calle]: fichas};
      if (!run(`lineaPreflopPosible(${js(S)}, ${js(S.calles.preflop)})`)) continue;
      if (!run(`callesAbiertas(${js(S)})`).includes(calle)) continue;
      out.push(S);
    }
  }
  const contexto = [{stack: "0-10"}, {stack: "10-20"}, {stack: "40-100"}, {stack: "100+"},
    {stack: "custom", stackMin: "25", stackMax: "60"}, {formato: "cash"}, {formato: "tournament"}, {formato: "spin"},
    {bote: "multiway"}, {bote: "headsUp"}, {lugar: "ip"}, {lugar: "oop"},
    ...Object.keys(run("gruposMano")).map(mano => ({mano})), {mano: "AKs"}, {mano: "QQ"}, {mano: "AK"}, {mano: "T9o"},
    ...["won", "lost", "even"].flatMap(resultado => [{resultado}, ...["con", "sin"].map(showdown => ({resultado, showdown}))]),
    {showdown: "con"}, {showdown: "sin"},
    ...["topPair", "secondPair", "overpair", "set", "twoPair", "straight", "flush", "fullHouse"]
      .flatMap(hecha => ["flop", "turn", "river"].map(hechaCalle => ({hecha, hechaCalle}))),
    ...["flushDraw", "oesd", "gutshot"].flatMap(hecha => ["flop", "turn"].map(hechaCalle => ({hecha, hechaCalle})))];
  for (const extra of contexto) {
    out.push({...vacio(), ...extra});
    const combo = {...vacio(), ...extra, hero: "CO", rival: "BTN"};
    combo.calles = {...combo.calles, preflop: ["h:open", "r:3bet", "h:call"], flop: ["h:cbet", "r:xr"]};
    out.push(combo);
  }
  return out;
}

test("cada escenario se busca con su frase y vuelve igual", () => {
  const casos = escenarios();
  assert.ok(casos.length > 600, "escenarios probados: " + casos.length);
  const fallas = [];
  for (const S of casos) {
    const f = filtro(S);
    assert.ok(run(`filtersValid(${js(f)})`), "filtro válido: " + js(f));
    assert.deepEqual(normal(deFiltro(f)), normal(S), "filtro → escenario: " + js(f));
    const texto = frase(S);
    const r = run(`analizarFrase(${js(texto)}, ${fecha})`);
    const vuelta = r.filtro ? normal(deFiltro(r.filtro)) : null;
    if (!r.noEntendido.length && js(vuelta) === js(normal(S))) continue;
    fallas.push({S, texto, r, vuelta});
  }
  // Desde la 0.3.5 la búsqueda lee el asiento del rival («el 3bet del BTN», «squeeze del CO», «el limper del MP1»,
  // «squeeze desde la SB vs open BTN») y el call preflop de «abrí y me pagaron»: todas las frases vuelven iguales.
  assert.deepEqual(fallas.map(x => [x.texto, x.r.filtro, x.r.noEntendido]), []);
});

test("abrí en el CO, el BTN hizo 3bet y pagué con 20 a 40 ciegas", () => {
  const S = {...vacio(), hero: "CO", rival: "BTN", stack: "20-40"};
  S.calles.preflop = ["h:open", "r:3bet", "h:call"];
  assert.equal(ordenado(filtro(S)), ordenado({position: "CO", stat: "rfi", details: ["vs3bet:btn"], stackBb: [20, 40], all: [{stat: "call_a_3bet"}]}));
  assert.equal(frase(S), "Abrí desde el CO y pagué el 3bet del BTN, con 20 a 40 ciegas");
  const post = {...S, rival: "", stack: ""};
  post.calles = {...S.calles, flop: ["h:cbet", "r:xr"]};
  assert.equal(frase(post), "Abrí desde el CO y pagué el 3bet, hice c-bet en el flop y me hicieron check-raise en el flop");
  assert.deepEqual(run(`analizarFrase(${js(frase(post))}, ${fecha}).noEntendido`), []);
  vm.runInContext('activeLang="en"', env);
  try { assert.equal(frase(S), "I opened from the CO and called the 3bet from the BTN, with 20 to 40 big blinds"); }
  finally { vm.runInContext('activeLang="es"', env); }
});

test("cada línea pide algo distinto, así el filtro se lee de una sola manera", () => {
  const pre = run("lineasPreflop.filter(l=>l.a).map(l=>l.a.map(claveAtomo).sort().join('&'))");
  assert.equal(new Set(pre).size, pre.length);
  for (const calle of ["flop", "turn", "river"]) {
    const post = run(`lineasPostflop.filter(l=>l.a&&(!l.calles||l.calles.includes(${js(calle)}))).map(l=>l.a(${js(calle)}).map(claveAtomo).sort().join('&'))`);
    assert.equal(new Set(post).size, post.length, calle);
  }
});

test("lo que no tiene clics se conserva y vuelve al filtro", () => {
  const f = {site: "pokerstars", stake: "NL10", tableSize: 6, period: "2026-11", stat: "rfi", position: "BTN",
    any: [{startingHand: "AKs"}, {stat: "threeBet"}], wager: "allin:turn", details: ["ip", "noFlop"], exclude: [{outcome: "won"}]};
  const S = deFiltro(f);
  assert.equal(S.hero, "BTN");
  assert.deepEqual(S.calles.preflop, ["h:open"]);
  assert.equal(S.lugar, "ip");
  assert.equal(S.extras.length, 7);
  const claves = x => run(`atomosFiltro(${js(x)}).map(claveAtomo).sort()`);
  assert.deepEqual(claves(filtro(S)), claves(f));
  // Un rival que el escenario no puede mostrar (sin asiento de hero) se queda como condición.
  const sinHero = deFiltro({stat: "threeBet", details: ["open:co"]});
  assert.equal(sinHero.rival, "");
  assert.deepEqual(claves(filtro(sinHero)), claves({stat: "threeBet", details: ["open:co"]}));
});

test("la pantalla solo ofrece jugadas posibles desde el asiento de hero", () => {
  const fichas = (S, calle) => run(`siguientesFichas(${js(S)}, ${js(calle)}).map(o=>o.ficha)`);
  const bb = {...vacio(), hero: "BB"};
  assert.ok(!fichas(bb, "preflop").includes("h:open") && !fichas(bb, "preflop").includes("h:limp"));
  assert.ok(!fichas({...vacio(), hero: "SB"}, "preflop").includes("h:limp"));
  assert.deepEqual(fichas({...vacio(), hero: "MP1"}, "preflop").filter(f => f.startsWith("r:")), []);
  const abre = {...vacio(), hero: "CO"};
  abre.calles.preflop = ["h:open", "r:call"];
  assert.ok(fichas(abre, "flop").includes("h:cbet") && !fichas(abre, "flop").includes("r:cbet"));
  const paga = {...vacio(), hero: "BB"};
  paga.calles.preflop = ["r:open", "h:call"];
  assert.ok(!fichas(paga, "flop").includes("h:cbet") && fichas(paga, "flop").includes("r:cbet"));
  assert.ok(!fichas(paga, "river").includes("r:cbet"), "la c-bet en contra existe en el flop y el turn");
  const fold = {...vacio(), hero: "CO"};
  fold.calles.preflop = ["h:open", "r:3bet", "h:fold"];
  assert.deepEqual(run(`callesAbiertas(${js(fold)})`), ["preflop"]);
  // El que abre o hace limp habla antes que hero; el del 3bet, después.
  const vs3 = {...vacio(), hero: "CO", rival: "MP1"};
  vs3.calles.preflop = ["h:open", "r:3bet"];
  assert.equal(run(`rivalValido(${js(vs3)})`), false);
  assert.equal(run(`rivalValido(${js({...vs3, rival: "BB"})})`), true);
  const open = {...vacio(), hero: "BTN", rival: "SB"};
  open.calles.preflop = ["r:open", "h:3bet"];
  assert.equal(run(`rivalValido(${js(open)})`), false);
  assert.equal(run(`rivalValido(${js({...open, rival: "CO"})})`), true);
  // «Fold al open» sin el rival marcado sería cualquier fold preflop: no cuenta hasta marcarlo.
  const foldOpen = {...vacio(), hero: "BTN"};
  foldOpen.calles.preflop = ["r:open", "h:fold"];
  assert.deepEqual(filtro(foldOpen), {position: "BTN"});
  assert.equal(ordenado(filtro({...foldOpen, rival: "CO"})), ordenado({position: "BTN", details: ["open:co"], streetActions: {preflop: "f"}}));
});

test("Editar con clics un escenario con el asiento del rival no usa nada antes de declararlo", () => {
  // «Editar con clics» dibuja el escenario guardado al abrir (cambio(false)). Lo que ese primer dibujo usa debe existir ya:
  // una const declarada más abajo dentro de abrirConstructor rompía los escenarios con vs3bet, open o limper del rival.
  const fuente = fs.readFileSync(path.join(__dirname, "..", "ui", "constructor.js"), "utf8").split("\n");
  const inicio = fuente.findIndex(l => l.startsWith("function abrirConstructor("));
  const fin = fuente.findIndex((l, i) => i > inicio && l === "}");
  const dibujo = fuente.findIndex((l, i) => i > inicio && i < fin && /^  cambio\(false\);/.test(l));
  assert.ok(inicio > 0 && dibujo > inicio && fin > dibujo);
  const tarde = fuente.slice(dibujo + 1, fin).filter(l => /^  (?:const|let|var) /.test(l));
  assert.deepEqual(tarde, []);
  assert.equal(run("JSON.stringify(fichaDelPapel.vs3bet)"), js(["r:3bet", "r:squeeze"]));
});
