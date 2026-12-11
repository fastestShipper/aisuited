"use strict";
// Montos de las manos: en su unidad (fichas en torneo, moneda en cash) o en bb.
//
// La biblioteca guarda cada monto en su unidad y, con cada mano, en qué unidad está y su ciega
// grande (`format`, `currency`, `bb` y `bbAssumed` en get_hand, list_hands y study_hands). Aquí
// solo se elige cómo mostrarlo: no se recalcula nada. La unidad elegida es una preferencia del
// jugador, se guarda con las demás (workspace.js) y vale para el replayer, las listas de manos y
// las sesiones. Las stats y los reportes que ya van en bb/100 no dependen de ella.
//
// Cifras: las fichas se compactan desde 10 000 (12.5k, 125k, 1.25M) y la cifra exacta queda en
// el `title`; la moneda lleva dos decimales cuando no es entera; los bb, un decimal cuando hace
// falta (23.5 bb, 100 bb). Cada idioma pone su separador decimal (numberFormatter, locale.js).
// Una personalización puede pedir cifras completas con `montos.compactas = false`.

addTranslations(`
Moneda|Currency|Moeda|Währung|货币|Валюта
Fichas y moneda|Chips and currency|Fichas e moeda|Chips und Währung|筹码和货币|Фишки и валюта
Montos en|Amounts in|Valores em|Beträge in|金额单位|Суммы в
Montos de las manos|Hand amounts|Valores das mãos|Beträge der Hände|手牌金额|Суммы в раздачах
Stacks, apuestas, botes y resultados en el replayer y en las listas de manos y sesiones. Las stats en bb/100 no cambian.|Stacks, bets, pots and results in the replayer and in the hand and session lists. Stats in bb/100 do not change.|Stacks, apostas, potes e resultados no replayer e nas listas de mãos e sessões. As stats em bb/100 não mudam.|Stacks, Einsätze, Pots und Ergebnisse im Replayer und in den Hand- und Session-Listen. Statistiken in bb/100 ändern sich nicht.|回放器、手牌列表和牌局列表中的筹码量、下注、底池和结果。以 bb/100 计的数据不变。|Стеки, ставки, банки и результаты в реплеере и в списках раздач и сессий. Статистика в bb/100 не меняется.
All-in|All-in|All-in|All-in|全下|Олл-ин
Resultado: {0}|Result: {0}|Resultado: {0}|Ergebnis: {0}|结果：{0}|Результат: {0}
1 bb = {0}|1 bb = {0}|1 bb = {0}|1 bb = {0}|1 bb = {0}|1 bb = {0}
Ciega supuesta|Assumed blind|Blind presumido|Angenommener Blind|推定盲注|Предполагаемый блайнд
Sin ciega grande|No big blind|Sem big blind|Kein Big Blind|无大盲|Без большого блайнда
La mano no dice su ciega grande: se tomó lo que se pagó. Sus montos en bb pueden salir inflados.|The hand does not state its big blind: the amount posted was used. Its amounts in bb may be inflated.|A mão não informa o big blind: foi usado o valor pago. Os valores em bb podem sair inflados.|Die Hand nennt ihren Big Blind nicht: Der gezahlte Betrag wurde verwendet. Ihre Beträge in bb können zu hoch sein.|该手牌未注明大盲：采用了实际投入的金额。其 bb 金额可能偏高。|В раздаче не указан большой блайнд: взята поставленная сумма. Суммы в bb могут быть завышены.
La mano no dice su ciega grande: sus montos van en su unidad.|The hand does not state its big blind: its amounts stay in their own unit.|A mão não informa o big blind: os valores ficam na sua unidade.|Die Hand nennt ihren Big Blind nicht: Ihre Beträge bleiben in ihrer Einheit.|该手牌未注明大盲：金额保留原单位。|В раздаче не указан большой блайнд: суммы остаются в своей единице.
{0} manos sin ciega grande no cuentan en bb.|{0} hands without a big blind are not counted in bb.|{0} mãos sem big blind não contam em bb.|{0} Hände ohne Big Blind zählen nicht in bb.|{0} 手无大盲的牌不计入 bb。|Раздачи без большого блайнда ({0}) не учитываются в bb.
`);

const montos = { compactas: true };
// Nodos propios: app.js arma los interruptores al arrancar, antes de que cargue study.js
// (element y control).
function montoNodo(tag, text, className) {
  const node = document.createElement(tag);
  if (text != null) node.textContent = text;
  if (className) node.className = className;
  return node;
}
const amountUnitKey = "aiSuited.amountUnit";
let amountUnit = "native";

function readAmountUnit(value) { return value === "bb" ? "bb" : "native"; }

// Fichas: completas hasta 9 999; desde 10 000, con k y M y a lo sumo tres cifras (12.5k, 125k,
// 1.25M), para que un stack se lea de un vistazo.
function formatChips(n, sign = false) {
  const signDisplay = sign ? "exceptZero" : "auto";
  const abs = Math.abs(n);
  if (!montos.compactas || abs < 1e4) {
    return numberFormatter({ maximumFractionDigits: abs < 100 ? 2 : 0, signDisplay }).format(n);
  }
  let value = n / 1e3, suffix = "k";
  if (Math.round(abs / 1e3) >= 1e3) { value = n / 1e6; suffix = "M"; }
  const digits = Math.abs(value) < 9.995 && suffix === "M" ? 2 : Math.abs(value) < 99.95 ? 1 : 0;
  return numberFormatter({ maximumFractionDigits: digits, signDisplay }).format(value) + suffix;
}

// Moneda: entera sin decimales; si no, con los dos de los centavos.
function formatMoney(n, sign = false) {
  const whole = Math.abs(n - Math.round(n)) < 1e-9;
  return numberFormatter({ minimumFractionDigits: whole ? 0 : 2, maximumFractionDigits: whole ? 0 : 2,
    signDisplay: sign ? "exceptZero" : "auto" }).format(n);
}

// bb: un decimal cuando hace falta; por debajo de 1 bb, hasta dos (una ante de 0.12 bb).
function formatBb(n, sign = false) {
  const digits = n !== 0 && Math.abs(n) < 0.995 ? 2 : 1;
  return numberFormatter({ maximumFractionDigits: digits, signDisplay: sign ? "exceptZero" : "auto" }).format(n) + "\u00a0bb";
}

const isCash = (units) => units?.format === "cash";
const knownBb = (units) => Number.isFinite(units?.bb) && units.bb > 0 ? units.bb : null;

// «Fichas» o «Moneda», el nombre de la unidad propia de una mano (o de varias).
function nativeUnitName(list) {
  const kinds = new Set((Array.isArray(list) ? list : [list]).map((units) => isCash(units) ? "Moneda" : "Fichas"));
  return kinds.size > 1 ? "Fichas y moneda" : [...kinds][0] ?? "Fichas";
}

// La cifra exacta en su unidad, para el `title` y el lector de pantalla.
function exactAmount(n, units) {
  if (!isCash(units)) return tr("{0} fichas", numberFormatter({ maximumFractionDigits: 2 }).format(n));
  const currency = units.currency && units.currency !== "unknown" ? " " + units.currency : "";
  return formatMoney(n) + currency;
}

// Un monto de una mano como se muestra: { value, unit, title, note }.
// `note` es "assumed" (bb con la ciega supuesta) o "missing" (se pidió bb y la mano no lo sabe).
function amountParts(n, units, { sign = false } = {}) {
  const bb = knownBb(units);
  const title = exactAmount(n, units);
  if (amountUnit === "bb" && bb) {
    const text = formatBb(n / bb, sign);
    return { value: text.slice(0, -3), unit: "bb", title, note: units.bbAssumed ? "assumed" : "" };
  }
  const value = isCash(units) ? formatMoney(n, sign) : formatChips(n, sign);
  return { value, unit: "", title, note: amountUnit === "bb" ? "missing" : "" };
}

// El texto entero (para frases y etiquetas): «23.5 bb», «12.5k», «87.35».
function amountText(n, units, options) {
  const parts = amountParts(n, units, options);
  return parts.unit ? parts.value + "\u00a0" + parts.unit : parts.value;
}

// El texto con su unidad para una frase del replayer: «2.5 bb», «12,000 fichas», «12.50 USD».
// En una frase hay sitio: las fichas van completas.
function amountWithUnit(n, units) {
  const parts = amountParts(n, units);
  if (parts.unit) return parts.value + "\u00a0" + parts.unit;
  if (!isCash(units)) return tr("{0} fichas", numberFormatter({ maximumFractionDigits: 2 }).format(n));
  return units.currency && units.currency !== "unknown" ? parts.value + "\u00a0" + units.currency : parts.value;
}

// Pinta un monto en un nodo: la cifra y, en bb, la unidad aparte (más chica, ver style.css).
function paintAmount(node, n, units, options) {
  const parts = amountParts(n, units, options);
  node.replaceChildren(parts.value);
  // La unidad lleva su espacio (no se corta de la cifra) para que el texto copiado diga «17 bb».
  if (parts.unit) node.append(montoNodo("span", "\u00a0" + parts.unit, "monto-unidad"));
  node.title = parts.note === "assumed" ? parts.title + " · " + tr("Ciega supuesta")
    : parts.note === "missing" ? parts.title + " · " + tr("Sin ciega grande") : parts.title;
  if (parts.note) node.dataset.nota = parts.note;
  else delete node.dataset.nota;
  return parts;
}

// El interruptor «Fichas | bb» (o «Moneda | bb»). `units` devuelve las unidades que se ven en
// ese lugar, para nombrar la primera opción. Todos los interruptores se mueven juntos.
function amountUnitToggle(units) {
  const box = montoNodo("div", null, "segmento unidad-montos");
  box.setAttribute("role", "group");
  box.setAttribute("aria-label", tr("Montos en"));
  box.montos = units;
  for (const unit of ["native", "bb"]) {
    const choice = montoNodo("button", unit === "bb" ? "bb" : "");
    choice.type = "button";
    choice.addEventListener("click", () => setAmountUnit(unit));
    choice.dataset.unidad = unit;
    choice.setAttribute("translate", "no");
    box.append(choice);
  }
  paintAmountToggle(box);
  return box;
}

function paintAmountToggle(box) {
  for (const choice of box.children) {
    if (choice.dataset.unidad === "native") choice.textContent = tr(nativeUnitName(box.montos?.() ?? []));
    choice.setAttribute("aria-pressed", String(choice.dataset.unidad === amountUnit));
  }
}

function paintAmountToggles() {
  for (const box of document.querySelectorAll(".unidad-montos")) paintAmountToggle(box);
}

// Cambia la unidad. Con `save`, la recuerda (en este equipo y en la biblioteca) y avisa a las
// vistas con el evento «amount-unit» para que se vuelvan a dibujar.
function setAmountUnit(value, save = true) {
  const next = readAmountUnit(value);
  const changed = next !== amountUnit;
  amountUnit = next;
  document.documentElement.dataset.montos = next;
  paintAmountToggles();
  if (!save) return;
  store(amountUnitKey, next);
  if (changed) {
    void saveStudyPreferences();
    window.dispatchEvent(new CustomEvent("amount-unit", { detail: next }));
  }
}
