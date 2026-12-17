// aiSuited Lite: la interfaz Ultra Light desde que existe <html>.
//
// main.rs lo inyecta solo en Lite, al crear cada documento de la ventana (al abrir y en cada
// recarga por idioma, perfil, copia o práctica), antes que index.html. Así ni el primer pintado
// ni ninguna lectura ven el data-theme="grafito" de index.html mientras la página carga. Solo
// toca los atributos de <html>; la edición, el título y la etiqueta «Lite» siguen en ui/edicion.js.
// aiSuited (la edición regular) no lo carga.
(() => {
  // WebView2 corre estos scripts también en los marcos internos: solo vale el documento principal.
  if (window.top !== window) return;
  function fijar(raiz) {
    if (raiz.dataset.edicion !== "lite") raiz.dataset.edicion = "lite";
    if (raiz.dataset.theme !== "inkpaper") raiz.dataset.theme = "inkpaper";
    if (raiz.dataset.vidrio !== "solido") raiz.dataset.vidrio = "solido";
    if (raiz.dataset.movimiento !== "quieto") raiz.dataset.movimiento = "quieto";
    if ("palette" in raiz.dataset) delete raiz.dataset.palette;
    if ("tono" in raiz.dataset) delete raiz.dataset.tono;
  }
  // Un tema, una paleta o un perfil guardado que cambien esos atributos se deshacen antes del
  // siguiente pintado (el observador corre al terminar la tarea que hizo el cambio).
  function vigilar(raiz) {
    fijar(raiz);
    new MutationObserver(() => fijar(raiz)).observe(raiz, {
      attributes: true,
      attributeFilter: ["data-edicion", "data-theme", "data-vidrio", "data-movimiento", "data-palette", "data-tono"],
    });
  }
  if (document.documentElement) vigilar(document.documentElement);
  else {
    // Al crear el documento aún no hay <html>: se fija en cuanto el analizador lo inserta.
    const espera = new MutationObserver(() => {
      if (!document.documentElement) return;
      espera.disconnect();
      vigilar(document.documentElement);
    });
    espera.observe(document, { childList: true });
  }
})();
