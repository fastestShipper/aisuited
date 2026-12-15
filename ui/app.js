"use strict";

const byId = (id) => document.getElementById(id);
const tauri = window.__TAURI__;
// Las consultas comparten un único acceso a la biblioteca. Este registro permite
// aplazar las lecturas pesadas (la curva de Inicio) hasta que no haya otra en curso.
const backend = { pending: 0, last: 0 };
const invoke = (command, args) => {
  const call = tauri.core.invoke(command, args);
  backend.pending++;
  backend.last = performance.now();
  return call.finally(() => {
    backend.pending--;
    backend.last = performance.now();
  });
};
const pageSize = 100;
const numberFormat = { format: (n) => numberFormatter({ maximumFractionDigits: 10 }).format(n) };
const signedFormat = { format: (n) => numberFormatter({ maximumFractionDigits: 10, signDisplay: "exceptZero" }).format(n) };
const streets = {
  preflop: { label: "Preflop", cards: 0 },
  flop: { label: "Flop", cards: 3 },
  turn: { label: "Turn", cards: 4 },
  river: { label: "River", cards: 5 },
};
const suits = { s: ["♠", "picas"], h: ["♥", "corazones"], d: ["♦", "diamantes"], c: ["♣", "tréboles"] };
const preference = {
  theme: "aiSuited.theme",
  tour: "aiSuited.tourSeen",
  markPage: "aiSuited.markPage",
};
const state = {
  page: { offset: 0, riverCallLost: false, hands: [], hasNext: false },
  pageRequest: 0,
  pageLoading: false,
  libraryVersion: 0,
  libraryReady: false,
  hero: null,
  selectedId: null,
  hand: null,
  handRequest: 0,
  handLoading: false,
  step: 0,
  mark: null,
  savingMark: false,
  importRequest: 0,
};
const list = byId("hands-body");
const filter = byId("filter-river-lost");
const replayer = byId("replayer");
const boardSlots = Array.from(byId("board").children);
const tour = byId("tour-dialog");
const tourItems = Array.from(byId("tour-steps").children);
const help = byId("help-dialog");
let tourIndex = 0;
let tourMoved = false;

// Vistas del tracker. Cada una es una sección de <main>; la barra lateral elige cuál se ve.
const views = {
  resumen: { section: "summary", scope: true },
  sesiones: { section: "sessions", scope: false },
  manos: { section: "library", scope: true },
  estadisticas: { section: "reports", scope: true },
  replayer: { section: "replayer", scope: false },
};
const viewKey = "aiSuited.view";
let currentView = "resumen";

function showView(name, focus = false) {
  const next = Object.hasOwn(views, name) ? name : "resumen";
  const changed = next !== currentView;
  currentView = next;
  document.documentElement.dataset.activeView = next;
  for (const [key, view] of Object.entries(views)) byId(view.section).hidden = key !== next;
  let label = "";
  for (const item of document.querySelectorAll("[data-nav]")) {
    if (item.dataset.nav === next) {
      item.setAttribute("aria-current", "page");
      label = item.textContent.trim();
    } else item.removeAttribute("aria-current");
  }
  byId("view-title").textContent = label;
  byId("ruta").textContent = label;
  byId("scope").hidden = !views[next].scope;
  if (changed) {
    byId("period-picker").open = false;
    window.scrollTo(0, 0);
    window.dispatchEvent(new CustomEvent("view-changed", { detail: next }));
  }
  if (focus) byId(views[next].section).focus({ preventScroll: true });
}

function profileKey(key) {
  const id=sessionStorage.getItem("aiSuited.profileId");
  return id && /^[1-9]\d*$/.test(id)?"perfil."+id+"."+key:key;
}
function stored(key) {
  try {
    return sessionStorage.getItem("aiSuited.practice")==="1" ? sessionStorage.getItem("practice."+key) : localStorage.getItem(profileKey(key));
  } catch {
    return null;
  }
}

function store(key, value) {
  try {
    const practice=sessionStorage.getItem("aiSuited.practice")==="1";
    const storage=practice?sessionStorage:localStorage;
    const target=practice?"practice."+key:profileKey(key);
    if (value === null) storage.removeItem(target);
    else storage.setItem(target, value);
  } catch {
    // Las mismas acciones siguen disponibles si el navegador limita el almacenamiento.
  }
}

function setStatus(id, message) {
  const element = byId(id);
  element.hidden = !message;
  element.textContent = tr(message);
}

function renderCards(container, codes) {
  container.replaceChildren();
  for (const code of codes) {
    const match = /^([2-9TJQKA]|10)([shdc])$/i.exec(code);
    if (!match) continue;
    const rank = match[1].toUpperCase();
    const suit = match[2].toLowerCase();
    const [glyph, name] = suits[suit];
    const card = document.createElement("span");
    card.className = "playing-card";
    card.dataset.suit = suit;
    card.classList.toggle("red", suit === "h" || suit === "d");
    card.setAttribute("role", "img");
    card.setAttribute("aria-label", tr("{0} de {1}",rank === "T" ? "10" : rank,tr(name)));
    const rankElement = document.createElement("span");
    rankElement.className = "rank";
    rankElement.textContent = rank === "T" ? "10" : rank;
    const suitElement = document.createElement("span");
    suitElement.className = "suit";
    suitElement.textContent = glyph;
    card.append(rankElement, suitElement);
    container.append(card);
  }
}

function updateSelection() {
  for (const row of list.rows) {
    const selected = row.dataset.handId === state.selectedId;
    const inReplay = row.dataset.handId === state.hand?.id;
    row.classList.toggle("active", selected);
    const button = row.querySelector(".hand-open");
    button.disabled = state.pageLoading;
    if (inReplay) button.setAttribute("aria-current", "true");
    else button.removeAttribute("aria-current");
    row.querySelector(".hand-state").textContent = inReplay ? tr("En el replayer") : selected ? tr("Seleccionada") : "—";
  }
  byId("btn-replay-selection").disabled = state.pageLoading
    || state.handLoading
    || !state.page.hands.some((hand) => hand.id === state.selectedId);
}

function updateControls() {
  const steps = state.hand?.steps || [];
  const step = state.step;
  const canReplay = steps.length > 0 && !state.handLoading;
  const handIndex = state.page.hands.findIndex((hand) => hand.id === state.hand?.id);
  const canNavigateHands = canReplay && handIndex >= 0 && !state.pageLoading;
  byId("btn-action-prev").disabled = !canReplay || step <= 0;
  byId("btn-action-next").disabled = !canReplay || step >= steps.length - 1;
  byId("btn-street-prev").disabled = !canReplay || streetIndex(-1) < 0;
  byId("btn-street-next").disabled = !canReplay || streetIndex(1) < 0;
  byId("btn-hand-prev").disabled = !canNavigateHands || (handIndex === 0 && state.page.offset === 0);
  byId("btn-hand-next").disabled = !canNavigateHands || (handIndex === state.page.hands.length - 1 && !state.page.hasNext);
  byId("btn-share-hand").disabled = !canReplay || !spotChoices(state.hand).length;
  byId("btn-mark").disabled = !canReplay || state.savingMark;
  byId("btn-mark").setAttribute("aria-pressed", String(canReplay
    && state.hand.id === state.mark?.id && step === state.mark.step));
  // «Seguir revisando» vive en la cabecera: aparece en cuanto existe una marca.
  byId("btn-continue").hidden = !state.mark;
  byId("btn-continue").disabled = !state.mark || state.savingMark || state.handLoading;
  byId("btn-page-prev").disabled = state.pageLoading || state.page.offset === 0;
  byId("btn-page-next").disabled = state.pageLoading || !state.page.hasNext;
  updateSelection();
}

async function readPage(offset, riverCallLost) {
  const studyFilter = window.personalStudy?.handFilter(riverCallLost) ?? {};
  const hands = Object.keys(studyFilter).length
    ? await invoke("study_hands", { filter: studyFilter, offset, limit: pageSize + 1 })
    : await invoke("list_hands", { riverCallLost, offset, limit: pageSize + 1 });
  return { offset, riverCallLost, hands: hands.slice(0, pageSize), hasNext: hands.length > pageSize };
}

function renderPage(page) {
  state.page = page;
  state.libraryReady = true;
  // En la práctica no se exporta (el comando lo rechaza): no reactivar el botón.
  byId("btn-csv").disabled = page.hands.length === 0 || document.documentElement.dataset.practice === "true";
  state.hero = page.hands[0]?.hero ?? state.hero;
  state.selectedId = page.hands.find((hand) => hand.id === state.hand?.id)?.id
    ?? page.hands.find((hand) => hand.id === state.selectedId)?.id
    ?? page.hands[0]?.id
    ?? null;
  const rows = document.createDocumentFragment();
  for (const hand of page.hands) {
    const row = byId("hand-row-template").content.firstElementChild.cloneNode(true);
    row.dataset.handId = hand.id;
    const button = row.querySelector(".hand-open");
    button.textContent = `${hand.game} · ${hand.id}`;
    button.addEventListener("click", () => {
      if (!state.pageLoading) void openHand(hand.id, 0, true);
    });
    renderCards(row.querySelector(".hand-cards"), hand.heroCards);
    paintHandResult(row.querySelector(".hand-result"), hand);
    rows.append(row);
  }
  list.replaceChildren(rows);
  window.actualizarSesiones?.(state.libraryVersion);
  byId("sessions-empty").hidden = Boolean(state.hero) || filter.checked;
  byId("hands-empty").hidden = page.hands.length !== 0;
  setStatus("hand-count", page.hands.length
    ? tr("Manos {0}–{1}",numberFormat.format(page.offset+1),numberFormat.format(page.offset+page.hands.length))
    : "");
  paintAmountToggles();
}

// El resultado de una mano en una lista, en la unidad elegida (montos.js).
function paintHandResult(cell, hand) {
  paintAmount(cell, hand.result, hand, { sign: true });
  cell.classList.toggle("is-win", hand.result > 0);
  cell.classList.toggle("is-loss", hand.result < 0);
  cell.setAttribute("aria-label", tr("Resultado: {0}", amountText(hand.result, hand, { sign: true })));
}

function repaintHandResults() {
  const hands = new Map(state.page.hands.map((hand) => [hand.id, hand]));
  for (const row of list.rows) {
    const hand = hands.get(row.dataset.handId);
    if (hand) paintHandResult(row.querySelector(".hand-result"), hand);
  }
  paintAmountToggles();
}

function finishPageLoading() {
  state.pageLoading = false;
  byId("hands-wrap").removeAttribute("aria-busy");
  updateControls();
}

async function showPage(offset, edge) {
  const request = ++state.pageRequest;
  const riverCallLost = filter.checked;
  state.pageLoading = true;
  byId("hands-wrap").setAttribute("aria-busy", "true");
  updateControls();
  try {
    let page;
    let version;
    do {
      version = state.libraryVersion;
      page = await readPage(offset, riverCallLost);
      if (request !== state.pageRequest) return;
    } while (version !== state.libraryVersion);

    renderPage(page);
    const hand = edge === "last" ? page.hands.at(-1) : page.hands[0];
    if (edge && hand) void openHand(hand.id);
    else if (state.hand && !page.hands.some((hand) => hand.id === state.hand.id)) {
      setStatus("replay-status", "La mano abierta está fuera de la página visible.");
    } else {
      setStatus("replay-status", "");
    }
  } catch {
    if (request === state.pageRequest) {
      if (state.libraryReady) filter.checked = state.page.riverCallLost;
      setStatus("hand-count", "No se pudo cargar la lista de manos.");
    }
  } finally {
    if (request === state.pageRequest) finishPageLoading();
  }
}

function streetIndex(direction) {
  const steps = state.hand.steps;
  const street = steps[state.step].street;
  if (direction > 0) return steps.findIndex((step, index) => index > state.step && step.street !== street);
  let index = state.step - 1;
  while (index >= 0 && steps[index].street === street) index--;
  if (index < 0) return -1;
  return steps.findIndex((step) => step.street === steps[index].street);
}

// Junto al interruptor de unidad: la ciega grande de la mano en bb, y si es supuesta o falta.
function renderAmountBase(hand) {
  const base = byId("amount-base");
  const bb = Number.isFinite(hand?.bb) && hand.bb > 0 ? hand.bb : null;
  base.hidden = !hand || amountUnit !== "bb";
  base.textContent = bb ? tr("1 bb = {0}", exactAmount(bb, hand)) : tr("Sin ciega grande");
  const note = !bb ? "missing" : hand.bbAssumed ? "assumed" : "";
  if (note) base.dataset.nota = note;
  else delete base.dataset.nota;
  if (note === "assumed") base.append(" · ", montoNodo("span", tr("Ciega supuesta"), "monto-aviso"));
  base.title = note === "assumed" ? tr("La mano no dice su ciega grande: se tomó lo que se pagó. Sus montos en bb pueden salir inflados.")
    : note === "missing" ? tr("La mano no dice su ciega grande: sus montos van en su unidad.") : "";
}

function renderReplay() {
  const { hand, step: index } = state;
  const step = hand.steps[index];
  const table = hand.table?.[index];
  const street = Object.hasOwn(streets, step.street) ? streets[step.street] : { label: "Calle", cards: 0 };
  const actorIndex = hand.seats.findIndex((seat) => seat.name === step.actor);
  // Una subida se lee por su total («sube a»), el mismo que la ficha delante del asiento.
  const shown = table && actorIndex >= 0 && step.action.startsWith("Sube") ? table.bets[actorIndex] : step.amount;
  const amount = step.amount > 0 ? amountWithUnit(shown, hand) : "";
  const meta = byId("hand-meta");
  meta.dataset.handId = hand.id;
  meta.textContent = `${hand.game} · ${hand.id} · ${tr("Acción {0} de {1}",numberFormat.format(index+1),numberFormat.format(hand.steps.length))}`;
  byId("replayer-empty").hidden = true;
  const seats = document.createDocumentFragment();
  const heroIndex = hand.seats.findIndex((seat) => seat.name === hand.hero);
  const folded = new Set(hand.steps.slice(0, index + 1).filter((s) => s.action.startsWith("Se retira")).map((s) => s.actor));
  hand.seats.forEach((player, seatIndex) => {
    const seat = byId("seat-template").content.firstElementChild.cloneNode(true);
    const isHero = seatIndex === heroIndex;
    const isActor = seatIndex === actorIndex;
    seat.classList.toggle("is-hero", isHero);
    seat.classList.toggle("active", isActor);
    seat.classList.toggle("is-folded", folded.has(player.name));
    seat.dataset.seat = String(player.seat);
    seat.querySelector(".seat-name").textContent = isHero && player.name.toLowerCase() !== "hero" ? `${player.name} · Hero` : player.name;
    // El stack de ahora (después de esta acción) y lo que tiene puesto en la calle.
    const stack = table ? table.stacks[seatIndex] : player.stack;
    const stackNode = seat.querySelector(".seat-stack");
    if (table && stack <= 0 && player.stack > 0 && !folded.has(player.name)) {
      stackNode.textContent = tr("All-in");
      stackNode.title = amountWithUnit(0, hand);
      stackNode.dataset.allin = "true";
    } else paintAmount(stackNode, stack, hand);
    if (isHero) renderCards(seat.querySelector(".seat-cards"), hand.heroCards);
    const bet = table ? table.bets[seatIndex] : isActor ? step.amount : 0;
    if (bet > 0) paintAmount(seat.querySelector(".seat-bet"), bet, hand);
    seats.append(seat);
  });
  byId("seats").replaceChildren(seats);
  boardSlots.forEach((slot, index) => {
    const card = index < street.cards && step.board[index];
    renderCards(slot, card ? [card] : []);
  });
  paintAmount(byId("pot"), step.pot, hand);
  renderAmountBase(hand);
  paintAmountToggles();
  const actor = step.actor && (step.actor === hand.hero && step.actor.toLowerCase() !== "hero" ? `${step.actor} (Hero)` : step.actor);
  const actionStatus = byId("action-status");
  actionStatus.hidden = false;
  actionStatus.dataset.street = step.street;
  actionStatus.dataset.step = String(index);
  actionStatus.textContent = [tr(street.label), actor, step.action.endsWith(" (all-in)")?tr(step.action.slice(0,-9))+" (all-in)":tr(step.action), amount].filter(Boolean).join(" · ");
  updateControls();
}

async function openHand(id, step = 0, focus = false) {
  const request = ++state.handRequest;
  state.selectedId = id;
  state.handLoading = true;
  setStatus("replay-status", "");
  // Abrir una mano lleva al replayer, también si la carga falla: el aviso se lee allí.
  if (focus) showView("replayer");
  updateControls();
  try {
    const hand = await invoke("get_hand", { id });
    if (request !== state.handRequest) return false;
    if (!hand.steps.length) throw new Error("Mano sin acciones");
    state.hand = hand;
    state.step = Math.max(0, Math.min(step, hand.steps.length - 1));
    renderReplay();
    if (focus && currentView === "replayer") replayer.focus();
    return true;
  } catch {
    if (request === state.handRequest) setStatus("replay-status", "No se pudo abrir esta mano.");
    return false;
  } finally {
    if (request === state.handRequest) {
      state.handLoading = false;
      updateControls();
    }
  }
}

function enterStep(index) {
  if (index < 0 || index >= state.hand.steps.length) return;
  state.step = index;
  setStatus("replay-status", "");
  renderReplay();
}

function navigateHands(direction) {
  const index = state.page.hands.findIndex((hand) => hand.id === state.hand.id);
  const hand = state.page.hands[index + direction];
  if (hand) void openHand(hand.id);
  else void showPage(state.page.offset + direction * pageSize, direction < 0 ? "last" : "first");
}

async function saveMark() {
  const mark = { id: state.hand.id, step: state.step };
  const { offset, riverCallLost, hands } = state.page;
  const location = !state.pageLoading && hands.some((hand) => hand.id === mark.id)
    ? JSON.stringify({ offset, riverCallLost })
    : null;
  state.savingMark = true;
  updateControls();
  try {
    await invoke("save_mark", mark);
    if (location || state.mark?.id !== mark.id) store(preference.markPage, location);
    state.mark = mark;
    if (state.hand.id === mark.id && state.step === mark.step) {
      setStatus("replay-status", "Acción marcada.");
      window.dispatchEvent(new Event("marks-changed"));
    }
  } catch {
    setStatus("replay-status", "No se pudo guardar la marca.");
  } finally {
    state.savingMark = false;
    updateControls();
  }
}

function markOffset() {
  try {
    const location = JSON.parse(stored(preference.markPage));
    if (location?.riverCallLost === filter.checked && Number.isInteger(location.offset)
      && location.offset >= 0 && location.offset <= 0xffffffff && location.offset % pageSize === 0) {
      return location.offset;
    }
  } catch {
    // La posición guardada es opcional. La marca permanece disponible por ID.
  }
  return null;
}

async function resume() {
  const mark = state.mark;
  if (!mark) return;
  const opening = openHand(mark.id, mark.step, true);
  const handRequest = state.handRequest;
  const pageRequest = state.pageRequest;
  const version = state.libraryVersion;
  const stillCurrent = () => handRequest === state.handRequest && pageRequest === state.pageRequest
    && version === state.libraryVersion;
  if (!await opening || !stillCurrent() || state.page.hands.some((hand) => hand.id === mark.id)) return;

  const offset = markOffset();
  if (offset !== null && (offset !== state.page.offset || state.pageLoading)) {
    try {
      const page = await readPage(offset, filter.checked);
      if (!stillCurrent()) return;
      if (page.hands.some((hand) => hand.id === mark.id)) {
        state.pageRequest++;
        renderPage(page);
        finishPageLoading();
        return;
      }
    } catch {
      // El replayer ya abrió la mano usando la marca.
    }
  }
  if (stillCurrent()) setStatus("replay-status", "La mano marcada está fuera de la página visible.");
}

async function refreshMark() {
  try {
    state.mark = await invoke("resume_mark");
    updateControls();
  } catch {
    setStatus("replay-status", "No se pudo consultar la última marca.");
  }
}

function showImportError(error) {
  byId("import-status").dataset.state = "error";
  const wrongHero = "La biblioteca pertenece a otro jugador. Selecciona solo historiales del jugador de esta biblioteca.";
  setStatus("import-status", error === wrongHero ? wrongHero : "No se pudo importar la sesión.");
}

function importReport(counts) {
  const { added, duplicates, skipped } = counts, summaries = counts.summaries ?? 0;
  const parts = added || duplicates || skipped
    ? [tr("Importadas: {0} · Duplicadas: {1} · Omitidas: {2}",numberFormat.format(added),numberFormat.format(duplicates),numberFormat.format(skipped))]
    : [];
  // Un lote con solo resúmenes de torneo también cambia la biblioteca.
  if (summaries) parts.push(tr("Resúmenes de torneo: {0}", numberFormat.format(summaries)));
  // Reimportar corrige la hora de las manos guardadas con la convención anterior.
  if (counts.retimed) parts.push(tr("Hora corregida: {0}", numberFormat.format(counts.retimed)));
  return parts.join(" · ");
}

// Aviso de una sola vez por biblioteca: desde la 0.3.0 todas las fechas siguen la hora de
// este equipo; la biblioteca dice cuántas manos de iPoker corrigió y si tiene manos de GG.
async function refreshTimeNotice() {
  const box = byId("time-notice");
  let notice = null;
  try {
    notice = await invoke("time_notice");
  } catch {
    notice = null;
  }
  box.hidden = !notice;
  if (!notice) return;
  const parts = [tr("aiSuited muestra ahora las fechas y horas en la hora de este equipo.")];
  if (notice.ipoker) parts.push(tr("Se corrigió sola la hora de {0} manos de iPoker.", numberFormat.format(notice.ipoker)));
  if (notice.gg) parts.push(tr("Si importaste historiales de GGPoker con el nombre del archivo cambiado, vuelve a importarlos para corregir su hora."));
  box.querySelector("span").textContent = parts.join(" ");
}

async function dismissTimeNotice() {
  try {
    await invoke("dismiss_time_notice");
    byId("time-notice").hidden = true;
  } catch {
    // Se vuelve a mostrar al abrir la biblioteca; no es un error del jugador.
  }
}

function imported(counts, request) {
  const { added, duplicates, skipped } = counts;
  const report = importReport(counts);
  if (request === state.importRequest) {
    // Los avisos del lector (manos que se conservan) también piden revisar.
    const warned = (counts.issues ?? []).some((problem) => problem.hands != null);
    byId("import-status").dataset.state = skipped || warned ? "warning" : "success";
    setStatus("import-status", report);
    const details=byId("import-issues"), list=details.querySelector("ul");
    list.replaceChildren();
    for(const problem of counts.issues??[]){
      // Un aviso del lector trae cuántas manos y una de ejemplo; sin archivo, agrupa el resto.
      const reason = problem.hands != null ? tr(problem.reason, numberFormat.format(problem.hands)) : tr(problem.reason);
      const parts = [problem.file || tr("Otros archivos"), reason];
      if (problem.example) parts.push(tr("Ejemplo: {0}", problem.example));
      const item=document.createElement("li");item.textContent=parts.join(" · ");list.append(item);
    }
    details.hidden=!list.childElementCount;
  }
  // Reimportar completa los datos de manos antiguas (llegan como duplicadas) y un
  // resumen cambia los torneos: ambos deben refrescar las vistas y la curva.
  if (added || duplicates || counts.summaries || !state.libraryReady) {
    state.libraryVersion++;
    window.dispatchEvent(new Event("library-changed"));
    if (!state.pageLoading) void showPage(state.page.offset);
  }
}

async function importFiles() {
  // La cabecera y la zona de arrastre ofrecen la misma importación.
  const buttons = [byId("btn-import"), byId("btn-import-zone")];
  const request = ++state.importRequest;
  for (const button of buttons) button.disabled = true;
  byId("import-status").dataset.state = "pending";
  setStatus("import-status", "Selecciona tus historiales en el explorador de archivos.");
  try {
    imported(await invoke("import_files"), request);
  } catch (error) {
    if (request === state.importRequest) showImportError(error);
  } finally {
    for (const button of buttons) button.disabled = false;
  }
}

function setTheme(value) {
  // "grafito" es el identificador guardado del tema regular, que hoy se llama «Cristal».
  // No cambia: lo llevan las preferencias de versiones anteriores y los perfiles ya creados.
  // aiSuited Lite (edicion.js) solo tiene la interfaz Ultra Light.
  const theme = window.aisuitedEdicion?.lite || value === "inkpaper" ? "inkpaper" : "grafito";
  document.documentElement.dataset.theme = theme;
  byId(`theme-${theme}`).checked = true;
  store(preference.theme, theme);
}

function clearTourTarget() {
  for (const node of document.querySelectorAll(".tour-highlight")) node.classList.remove("tour-highlight");
}

function renderTour() {
  tourItems.forEach((item, index) => { item.hidden = index !== tourIndex; });
  byId("tour-progress").textContent = tr("Paso {0} de {1}",tourIndex+1,tourItems.length);
  byId("btn-tour-prev").disabled = tourIndex === 0;
  byId("btn-tour-next").textContent = tourIndex === tourItems.length - 1 ? tr("Terminar") : tr("Siguiente");
  // Cada paso abre la vista de lo que explica y lo señala; el tour no tapa la app.
  clearTourTarget();
  const target = byId(tourItems[tourIndex].dataset.target ?? "");
  if (!target) return;
  const view = target.closest("section[data-view]")?.dataset.view;
  if (view && view !== currentView) {
    tourMoved = true;
    showView(view);
  }
  target.classList.add("tour-highlight");
  if (target.getClientRects().length) target.scrollIntoView({ block: "nearest" });
}

function startTour() {
  tourIndex = 0;
  tourMoved = false;
  if (!tour.open) tour.show();
  renderTour();
  byId("btn-tour-next").focus({ preventScroll: true });
}

function setupNavigation() {
  for (const item of document.querySelectorAll("[data-nav]")) {
    item.addEventListener("click", () => showView(item.dataset.nav));
  }
  // Los accesos dentro de una vista («Ver manos», «Ver estadísticas») llevan el foco a su destino.
  document.addEventListener("click", (event) => {
    const link = event.target.closest?.("[data-go]");
    if (link) showView(link.dataset.go, true);
  });
  // El idioma recarga la interfaz: el jugador vuelve a la vista en la que estaba.
  byId("locale").addEventListener("change", () => {
    try { sessionStorage.setItem(viewKey, currentView); } catch { /* La vista inicial es Resumen. */ }
  });
  let initial = "resumen";
  try {
    initial = sessionStorage.getItem(viewKey) || initial;
    sessionStorage.removeItem(viewKey);
  } catch { /* La vista inicial es Resumen. */ }
  showView(initial);
  // Las preferencias pueden cambiar el idioma tras el primer pintado del título.
  window.addEventListener("study-report", () => showView(currentView));
}

function setupControls() {
  byId("btn-action-prev").addEventListener("click", () => enterStep(state.step - 1));
  byId("btn-action-next").addEventListener("click", () => enterStep(state.step + 1));
  byId("btn-street-prev").addEventListener("click", () => enterStep(streetIndex(-1)));
  byId("btn-street-next").addEventListener("click", () => enterStep(streetIndex(1)));
  byId("btn-hand-prev").addEventListener("click", () => navigateHands(-1));
  byId("btn-hand-next").addEventListener("click", () => navigateHands(1));
  byId("btn-mark").addEventListener("click", saveMark);
  byId("btn-continue").addEventListener("click", resume);
  byId("btn-page-prev").addEventListener("click", () => showPage(state.page.offset - pageSize));
  byId("btn-page-next").addEventListener("click", () => showPage(state.page.offset + pageSize));
  byId("btn-replay-selection").addEventListener("click", () => openHand(state.selectedId, 0, true));
  byId("btn-import").addEventListener("click", importFiles);
  byId("btn-import-zone").addEventListener("click", importFiles);
  filter.addEventListener("change", () => showPage(0));

  replayer.addEventListener("keydown", (event) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.repeat) return;
    const buttonId = {
      ArrowLeft: event.shiftKey ? "btn-street-prev" : "btn-action-prev",
      ArrowRight: event.shiftKey ? "btn-street-next" : "btn-action-next",
      PageUp: "btn-hand-prev",
      PageDown: "btn-hand-next",
      m: "btn-mark",
    }[event.key.toLowerCase() === "m" ? "m" : event.key];
    if (!buttonId) return;
    const button = byId(buttonId);
    if (button.disabled) return;
    event.preventDefault();
    button.click();
  });
}

// El interruptor de unidad va en la cabecera del replayer y en la de la lista de manos.
function setupAmountUnit() {
  const base = montoNodo("p", null, "monto-base");
  base.id = "amount-base";
  base.hidden = true;
  byId("hand-meta").after(base, amountUnitToggle(() => state.hand ? [state.hand] : []));
  byId("btn-replay-selection").before(amountUnitToggle(() => state.page.hands));
  window.addEventListener("amount-unit", () => {
    repaintHandResults();
    if (state.hand && !state.handLoading) renderReplay();
  });
}

async function start() {
  setTheme(stored(preference.theme));
  setAmountUnit(stored(amountUnitKey), false);
  setupAmountUnit();
  setupNavigation();
  byId("theme-switch").addEventListener("change", (event) => setTheme(event.target.value));
  byId("btn-help").addEventListener("click", () => help.showModal());
  byId("btn-tour-restart").addEventListener("click", () => {
    help.close();
    startTour();
  });
  byId("btn-tour-skip").addEventListener("click", () => tour.close());
  byId("btn-tour-prev").addEventListener("click", () => {
    tourIndex--;
    renderTour();
  });
  byId("btn-tour-next").addEventListener("click", () => {
    if (++tourIndex === tourItems.length) tour.close();
    else renderTour();
  });
  tour.addEventListener("keydown", (event) => {
    if (event.key === "Escape") tour.close();
  });
  tour.addEventListener("close", () => {
    clearTourTarget();
    if (tourMoved) showView("resumen");
    tourMoved = false;
    store(preference.tour, "1");
  });
  if (!stored(preference.tour)) startTour();

  // Tauri recibe los archivos por arrastre nativo. Impide que el navegador los abra.
  window.addEventListener("dragover", (event) => event.preventDefault());
  window.addEventListener("drop", (event) => event.preventDefault());
  if (!tauri?.core?.invoke) {
    byId("btn-import").disabled = true;
    byId("btn-import-zone").disabled = true;
    filter.disabled = true;
    setStatus("import-status", "Abre aiSuited de escritorio para importar y revisar historiales.");
    return;
  }
  setupControls();
  if (tauri.event?.listen) {
    void Promise.allSettled([
      tauri.event.listen("import-complete", (event) => imported(event.payload, ++state.importRequest)),
      tauri.event.listen("import-error", (event) => {
        state.importRequest++;
        showImportError(event.payload);
      }),
    ]);
  }
  void showPage(0);
  void refreshMark();
  byId("time-notice-ok").addEventListener("click", () => void dismissTimeNotice());
  window.addEventListener("library-changed", () => void refreshTimeNotice());
  void refreshTimeNotice();
}

void start();
