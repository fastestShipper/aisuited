// El aviso del recálculo por lotes: la pasada de los filtros de stack y bote dice lo que prepara
// y termina sin aviso; un recálculo de las estadísticas conserva su resumen y refresca las vistas.
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs"), path = require("node:path"), vm = require("node:vm");
const source = fs.readFileSync(path.join(__dirname, "..", "ui", "recalculo.js"), "utf8");

async function recorrer(pasos) {
  const nodes = {};
  const byId = id => (nodes[id] ??= { hidden: true, dataset: {}, textContent: "", value: 0, max: 0 });
  const textos = [], eventos = [];
  let i = 0;
  const ctx = vm.createContext({
    byId, tauri: { core: { invoke() {} } }, Event: class { constructor(type) { this.type = type; } },
    tr: (text, ...args) => text.replace(/\{(\d)\}/g, (_, n) => args[n]),
    formatCount: String, setTimeout: () => 0, clearTimeout() {},
    window: { addEventListener() {}, dispatchEvent: event => eventos.push(event.type) },
    invoke: async () => {
      const status = pasos[Math.min(i++, pasos.length - 1)];
      if (!byId("recalc-status").hidden) textos.push(byId("recalc-text").textContent);
      return status;
    },
  });
  vm.runInContext(source, ctx);
  await new Promise(resolve => setImmediate(resolve));
  await new Promise(resolve => setImmediate(resolve));
  return { textos, eventos, caja: byId("recalc-status"), final: byId("recalc-text").textContent };
}

const paso = (component, done, updated = 0) =>
  ({ pending: true, done, total: 3000, updated, kept: 0, version: 1, component });
const listo = { pending: false, done: 3000, total: 3000, updated: 0, kept: 0, version: 1 };

test("la pasada de los filtros de stack y bote muestra su avance y termina sin aviso", async () => {
  const r = await recorrer([paso("spot", 0), paso("spot", 1000), paso("spot", 2000), listo]);
  assert.ok(r.textos.length > 0);
  for (const texto of r.textos) assert.match(texto, /^Preparando los filtros de stack y bote: \d+ de 3000 manos/);
  assert.equal(r.caja.hidden, true);
  assert.deepEqual(r.eventos, []);
});

test("después de recalcular las estadísticas se conserva su resumen", async () => {
  const r = await recorrer([paso("definiciones", 0), paso("definiciones", 1500, 7),
    { ...paso("spot", 3000, 12), done: 3000 }, paso("spot", 1000), listo]);
  assert.match(r.textos[0], /^Recalculando las estadísticas/);
  assert.ok(r.textos.some(texto => texto.startsWith("Preparando los filtros")));
  assert.equal(r.final, "Estadísticas recalculadas: 12 manos actualizadas.");
  assert.equal(r.caja.hidden, false);
  assert.deepEqual(r.eventos, ["library-changed"]);
});
