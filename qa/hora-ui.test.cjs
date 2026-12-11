// Las fechas de la interfaz van en la hora de este equipo, como la biblioteca: el filtro de
// fechas empieza y termina en la medianoche local (también el día del cambio de hora) y la
// fecha que se muestra de un instante es la local. Cada caso corre en un proceso con
// TZ=America/Lima y con TZ=Europe/Madrid.
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");
const { spawnSync } = require("node:child_process");
const root = path.join(__dirname, "..");
const ui = name => fs.readFileSync(path.join(root, "ui", name), "utf8");
const utc = (y, m, d, h = 0, mi = 0) => Date.UTC(y, m - 1, d, h, mi) / 1000;

function enLaZona(zona) {
  const context = vm.createContext({
    navigator: { languages: ["es"] },
    localStorage: { getItem: () => null }, sessionStorage: { getItem: () => null },
    NodeFilter: { SHOW_TEXT: 4 },
    document: { documentElement: {}, body: {}, getElementById: () => null, createTreeWalker: () => ({ nextNode: () => null }), querySelectorAll: () => [] },
    byId: () => ({ addEventListener() {} }), window: { addEventListener() {} }, filter: { addEventListener() {} },
  });
  for (const source of ["locale", "metric-locales", "study"]) vm.runInContext(ui(source + ".js"), context);
  const run = source => vm.runInContext(source, context);
  if (zona === "America/Lima") {
    // una sesión de noche: 5 de diciembre a las 23:30 en Lima = 6 de diciembre, 4:30 UTC
    assert.equal(run('formatDay("2026-12-05",false)'), utc(2026, 12, 5, 5));
    assert.equal(run('formatDay("2026-12-05",true)'), utc(2026, 12, 6, 5));
    assert.equal(run(`localDay(${utc(2026, 12, 6, 4, 30)})`), "2026-12-05");
  } else {
    // el 29 de marzo de 2026 dura 23 horas en Madrid; el 25 de octubre, 25
    assert.equal(run('formatDay("2026-03-29",false)'), utc(2026, 3, 28, 23));
    assert.equal(run('formatDay("2026-03-29",true)'), utc(2026, 3, 29, 22));
    assert.equal(run('formatDay("2026-10-25",true)') - run('formatDay("2026-10-25",false)'), 25 * 3600);
    // el 1 de abril a las 0:30 de Madrid es el 31 de marzo a las 22:30 UTC
    assert.equal(run(`localDay(${utc(2026, 3, 31, 22, 30)})`), "2026-04-01");
  }
  assert.equal(run('formatDay("",false)'), null);
  assert.equal(run('formatDay("2026-13-40x",false)'), null);
  // la etiqueta del filtro usa el mismo día local que el selector
  const desde = run(`formatDay("2026-12-05",false)`);
  assert.equal(run(`filterLabel({from:${desde}})`), "Desde " + new Date(desde * 1000).toLocaleDateString("es"));
}

if (process.env.AISUITED_PRUEBA_TZ) {
  enLaZona(process.env.AISUITED_PRUEBA_TZ);
} else {
  for (const zona of ["America/Lima", "Europe/Madrid"]) {
    test(`fechas de la interfaz con TZ=${zona}`, () => {
      const hijo = spawnSync(process.execPath, [__filename], {
        env: { ...process.env, TZ: zona, AISUITED_PRUEBA_TZ: zona, NODE_TEST_CONTEXT: "" },
        encoding: "utf8",
      });
      assert.equal(hijo.status, 0, hijo.stdout + hijo.stderr);
    });
  }

  test("ninguna vista vuelve a mostrar fechas en UTC", () => {
    for (const file of fs.readdirSync(path.join(root, "ui")).filter(name => name.endsWith(".js"))) {
      const source = ui(file);
      assert.doesNotMatch(source, /timeZone\s*:\s*["']UTC["']/, file);
      assert.doesNotMatch(source, /toISOString\(\)\.slice\(0,\s*10\)/, file);
      assert.doesNotMatch(source, /T00:00:00Z/, file);
    }
  });
}
