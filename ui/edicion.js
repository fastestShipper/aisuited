"use strict";
// Edición de la app: aiSuited (completa) o aiSuited Lite.
//
// Las dos ediciones comparten esta misma interfaz, el lector de historiales y el cálculo de
// stats. aiSuited Lite es una instalación aparte (otro identificador, otra carpeta de datos)
// que fija la interfaz Ultra Light: Inkpaper en blanco y negro, sin transparencias ni
// animaciones. La edición la decide el ejecutable (escritorio/src/main.rs) antes de cargar
// la página; aquí solo se lee. Este archivo se carga primero (index.html).
// En Lite, escritorio/src/edicion_lite.js ya fijó Ultra Light en <html> al crear el documento.
(() => {
  function hacerLite() {
    const raiz = document.documentElement;
    window.aisuitedEdicion = Object.freeze({ lite: true, nombre: "aiSuited Lite" });
    raiz.dataset.edicion = "lite";
    raiz.dataset.theme = "inkpaper";
    raiz.dataset.vidrio = "solido";
    raiz.dataset.movimiento = "quieto";
    delete raiz.dataset.palette;
    delete raiz.dataset.tono;
    document.title = "aiSuited Lite";
    // La marca sigue siendo «aiSuited»; debajo, una etiqueta «Lite» (en el riel no cabe en una línea).
    const marca = document.getElementById("app-title");
    if (marca && !marca.parentElement?.querySelector(".marca-edicion")) {
      const etiqueta = document.createElement("span");
      etiqueta.className = "marca-edicion";
      etiqueta.translate = false;
      etiqueta.textContent = "Lite";
      marca.after(etiqueta);
    }
  }
  const lite = window.__AISUITED_EDICION__ === "lite";
  window.aisuitedEdicion = Object.freeze({ lite, nombre: lite ? "aiSuited Lite" : "aiSuited" });
  if (lite) return hacerLite();
  if (window.__AISUITED_EDICION__ !== undefined) return;
  // Sin edición todavía (el ejecutable siempre la pone antes): si llega después y es Lite, se
  // aplica en ese momento y el tema, las paletas y el perfil la respetan desde ahí.
  let valor;
  Object.defineProperty(window, "__AISUITED_EDICION__", {
    configurable: true,
    enumerable: true,
    get: () => valor,
    set: nueva => {
      valor = nueva;
      if (nueva === "lite" && !window.aisuitedEdicion.lite) hacerLite();
    },
  });
})();
