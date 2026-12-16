// Contraste del texto del botón primario («Guardar PNG», «Importar manos») en cada tema oficial.
// Corre con: node --test qa/contraste-ui.test.cjs
// El fondo del botón no es plano: un degradado del acento (más claro u oscuro arriba), otro al
// pasar el puntero y la luz que sigue al puntero (vidrio.css). Se calcula el contraste WCAG del
// texto contra cada capa, con las mezclas en OKLab tal como las escribe el CSS.
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const root = path.join(__dirname, "..");
const ui = name => fs.readFileSync(path.join(root, "ui", name), "utf8");

const hex = h => (h.length === 4 ? [1, 2, 3].map(i => h[i] + h[i]) : [1, 3, 5].map(i => h.slice(i, i + 2)))
  .map(x => parseInt(x, 16) / 255);
const lineal = c => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
const gamma = c => c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055;
const luminancia = rgb => rgb.map(lineal).reduce((s, n, i) => s + n * [.2126, .7152, .0722][i], 0);
const contraste = (a, b) => {
  const x = luminancia(a), y = luminancia(b);
  return (Math.max(x, y) + .05) / (Math.min(x, y) + .05);
};
function oklab(rgb) {
  const [r, g, b] = rgb.map(lineal);
  const l = Math.cbrt(.4122214708 * r + .5363325363 * g + .0514459929 * b);
  const m = Math.cbrt(.2119034982 * r + .6806995451 * g + .1073969566 * b);
  const s = Math.cbrt(.0883024619 * r + .2817188376 * g + .6299787005 * b);
  return [.2104542553 * l + .7936177850 * m - .0040720468 * s, 1.9779984951 * l - 2.4285922050 * m + .4505937099 * s,
    .0259040371 * l + .7827717662 * m - .8086757660 * s];
}
function srgb([L, a, b]) {
  const l = (L + .3963377774 * a + .2158037573 * b) ** 3, m = (L - .1055613458 * a - .0638541728 * b) ** 3;
  const s = (L - .0894841775 * a - 1.2914855480 * b) ** 3;
  return [4.0767416621 * l - 3.3077115913 * m + .2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - .3413193965 * s,
    -.0041960863 * l - .7034186147 * m + 1.7076147010 * s].map(c => Math.min(1, Math.max(0, gamma(c))));
}
// color-mix(in oklab, A p%, B) y una capa con alfa encima (composición en sRGB).
const mezcla = (a, b, p) => { const A = oklab(a), B = oklab(b); return srgb(A.map((v, i) => v * p + B[i] * (1 - p))); };
const encima = (capa, alfa, fondo) => fondo.map((c, i) => c * (1 - alfa) + capa[i] * alfa);

// Lo que pinta el CSS: las mezclas del botón primario y la luz del puntero.
const style = ui("style.css"), vidrio = ui("vidrio.css");
const bloques = css => [...css.replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/([^{}]+)\{([^{}]*)\}/g)]
  .map(m => [m[1].trim(), m[2]]);
const primario = bloques(style.slice(style.indexOf("@supports (color: color-mix(in oklab, red, red)) {\n  .primario")))
  .filter(([sel]) => sel.startsWith(".primario")).slice(0, 2);
const mezclas = primario.flatMap(([, cuerpo]) => [...cuerpo.match(/background-image:[^;]+;/)[0]
  .matchAll(/color-mix\(in oklab, var\(--accent\) (\d+)%, ([^)]+?\)?)\)/g)].map(m => [Number(m[1]) / 100, m[2]]));
// La luz del puntero: la última declaración de --vd-luz en :root (oscuro) y en la paleta clara.
function luz(selector) {
  let valor = null;
  for (const [sel, cuerpo] of bloques(vidrio)) if (sel === selector) valor = cuerpo.match(/--vd-luz:\s*([^;]+);/)?.[1] ?? valor;
  return valor;
}
function capaDeLuz(valor, t) {
  const rgb = valor.match(/^rgb\(255 255 255 \/ \.(\d+)\)$/);
  if (rgb) return [[1, 1, 1], Number("." + rgb[1])];
  const mix = valor.match(/^color-mix\(in oklab, var\(--accent-luz\) (\d+)%, transparent\)$/);
  assert.ok(mix, "--vd-luz: " + valor);
  return [t["accent-luz"], Number(mix[1]) / 100];
}
const resolver = (valor, t) => valor === "var(--accent-luz)" ? t["accent-luz"] : hex(valor);

// Contraste mínimo del texto del botón sobre todas sus capas.
function boton(t, tono) {
  const tinta = t["accent-ink"], acento = t.accent;
  const fondos = [acento, ...mezclas.map(([p, otro]) => mezcla(acento, resolver(otro, t), p))];
  const [color, alfa] = capaDeLuz(luz(tono === "claro" ? 'html[data-tono="claro"]' : ":root"), t);
  // El puntero ilumina el botón en reposo y con :hover.
  return Math.min(...fondos.flatMap(f => [contraste(tinta, f), contraste(tinta, encima(color, alfa, f))]));
}
const token = (bloque, nombre) => bloque.match(new RegExp(`--${nombre}:\\s*(#[0-9a-f]{3,6})\\b`, "i"))?.[1];
function tema(selector) {
  const bloque = style.slice(style.indexOf(selector));
  return Object.fromEntries(["accent", "accent-ink", "accent-luz"].map(k => [k, token(bloque, k) && hex(token(bloque, k))]));
}
const apariencia = vm.createContext({ tr: x => x, byId: () => ({}), window: {},
  document: { documentElement: { dataset: {}, style: { setProperty() {} } } } });
vm.runInContext(ui("apariencia.js"), apariencia);
function paleta(colors) {
  const v = apariencia.paletteValues(colors);
  return [Object.fromEntries(["accent", "accent-ink", "accent-luz"].map(k => [k, v[k] && hex(v[k])])), v.tono];
}

test("el CSS del botón primario mezcla el acento y la luz con colores que el cálculo conoce", () => {
  assert.equal(mezclas.length, 3, JSON.stringify(mezclas));
  assert.ok(luz(":root") && luz('html[data-tono="claro"]'));
  // Inkpaper (y Lite) quitan degradados y luces: el botón es negro con texto blanco.
  assert.match(style, /\[data-theme="inkpaper"\] \*::before,[\s\S]*?background-image: none !important;/);
  assert.match(ui("edicion.js"), /raiz\.dataset\.theme = "inkpaper";/);
});

test("«Guardar PNG» tiene al menos 4,5:1 en Cristal, Inkpaper, Ultra Light y las paletas oficiales", () => {
  const medidas = { "Cristal": boton(tema(":root {"), "oscuro") };
  const inkpaper = tema('html[data-theme="inkpaper"] {');
  medidas["Inkpaper y Ultra Light (Lite)"] = contraste(inkpaper["accent-ink"], inkpaper.accent);
  for (const archivo of fs.readdirSync(path.join(root, "ui/temas")).filter(f => f.endsWith(".json"))) {
    const { name, colors } = JSON.parse(fs.readFileSync(path.join(root, "ui/temas", archivo), "utf8"));
    medidas[name] = boton(...paleta(colors));
  }
  assert.deepEqual(Object.keys(medidas).length, 5);
  for (const [nombre, valor] of Object.entries(medidas)) assert.ok(valor >= 4.5, `${nombre}: ${valor.toFixed(2)}:1`);
  assert.ok(medidas["Inkpaper y Ultra Light (Lite)"] >= 20);
});

test("con cualquier paleta, la luz del botón va al lado contrario de la tinta y no baja de 4,5:1", () => {
  for (const background of ["#ffffff", "#000000", "#888888", "#e4a233", "#090419", "#fff0d8"]) {
    for (const accent of ["#ffffff", "#000000", "#eeeeee", "#111111", "#ff77aa", "#9e3044", "#0091ff", "#3a7d44"]) {
      const [t, tono] = paleta({ background, foreground: background, accent });
      assert.ok(boton(t, tono) >= 4.5, `${background} ${accent}: ${boton(t, tono).toFixed(2)}`);
    }
  }
});
