"use strict";
// Edición de la app: aiSuited (completa) o aiSuited Lite.
//
// Las dos ediciones comparten esta misma interfaz, el lector de historiales y el cálculo de
// stats. aiSuited Lite es una instalación aparte (otro identificador, otra carpeta de datos)
// que fija la interfaz Ultra Light: Inkpaper en blanco y negro, sin transparencias ni
// animaciones. La edición la decide el ejecutable (escritorio/src/main.rs) antes de cargar
// la página; aquí solo se lee. Este archivo se carga primero (index.html).
(() => {
  const lite = window.__AISUITED_EDICION__ === "lite";
  const raiz = document.documentElement;
  window.aisuitedEdicion = Object.freeze({ lite, nombre: lite ? "aiSuited Lite" : "aiSuited" });
  if (!lite) return;
  raiz.dataset.edicion = "lite";
  raiz.dataset.theme = "inkpaper";
  raiz.dataset.vidrio = "solido";
  raiz.dataset.movimiento = "quieto";
  document.title = "aiSuited Lite";
  // La marca sigue siendo «aiSuited»; debajo, una etiqueta «Lite» (en el riel no cabe en una línea).
  const marca = document.getElementById("app-title");
  if (marca) {
    const etiqueta = document.createElement("span");
    etiqueta.className = "marca-edicion";
    etiqueta.translate = false;
    etiqueta.textContent = "Lite";
    marca.after(etiqueta);
  }
})();
