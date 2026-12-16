"use strict";
// Recálculo de las estadísticas cuando cambia una definición. La biblioteca lo deja pendiente
// al abrirse con una versión anterior; aquí avanza por lotes cortos (la ventana sigue
// respondiendo entre uno y otro) con el progreso a la vista. Si la app se cierra a mitad, la
// próxima apertura sigue desde el último lote guardado.
(() => {
  const box = byId("recalc-status"), text = byId("recalc-text"), bar = byId("recalc-progress"), kept = byId("recalc-kept");
  if (!box || !tauri?.core?.invoke) return;
  let running = false, hideTimer = 0;
  function showKept(status) {
    kept.hidden = !status.kept;
    if (status.kept) kept.textContent = tr("{0} manos conservan el cálculo anterior de sus estadísticas: la biblioteca no guarda todo lo necesario para recalcularlas. Reimporta sus historiales para actualizarlas.", formatCount(status.kept));
  }
  function showProgress(status) {
    clearTimeout(hideTimer);
    box.hidden = false;
    box.dataset.state = "pending";
    bar.hidden = false;
    bar.max = Math.max(status.total, 1);
    bar.value = Math.min(status.done, bar.max);
    text.textContent = status.component === "spot"
      ? tr("Preparando los filtros de stack y bote: {0} de {1} manos. Puedes seguir usando aiSuited.", formatCount(status.done), formatCount(status.total))
      : tr("Recalculando las estadísticas con las definiciones actuales: {0} de {1} manos. Puedes seguir usando aiSuited.", formatCount(status.done), formatCount(status.total));
  }
  function showDone(status, steps) {
    // Un recálculo de un solo lote que no cambió nada pasa sin aviso.
    if (!status.updated && steps < 2) {
      box.hidden = true;
      return;
    }
    box.hidden = false;
    box.dataset.state = "success";
    bar.hidden = true;
    text.textContent = status.updated
      ? tr("Estadísticas recalculadas: {0} manos actualizadas.", formatCount(status.updated))
      : tr("Estadísticas al día con las definiciones actuales.");
    hideTimer = setTimeout(() => { box.hidden = true; }, 8000);
  }
  async function run() {
    if (running) return;
    running = true;
    let steps = 0, definitions = false, updated = 0;
    try {
      let status = await invoke("recalc_status");
      while (status.pending) {
        // La pasada de los filtros de stack y bote (`spot`) no cambia ningún número: termina sin
        // aviso. Si antes hubo un recálculo de las estadísticas, su resumen se conserva.
        definitions ||= status.component !== "spot";
        updated = Math.max(updated, status.updated);
        if (steps++) showProgress(status);
        status = await invoke("recalc_step");
      }
      updated = Math.max(updated, status.updated);
      showKept(status);
      if (steps) {
        showDone({ ...status, updated }, definitions ? steps : 0);
        // Las vistas vuelven a leer los números que cambiaron.
        if (updated) window.dispatchEvent(new Event("library-changed"));
      }
    } catch {
      if (steps) {
        box.hidden = false;
        box.dataset.state = "warning";
        bar.hidden = true;
        text.textContent = tr("El recálculo de las estadísticas sigue pendiente. Continuará al volver a abrir la biblioteca.");
      }
    } finally {
      running = false;
    }
  }
  // Una importación puede actualizar manos que conservaban el cálculo anterior.
  window.addEventListener("library-changed", () => { void run(); });
  void run();
})();
