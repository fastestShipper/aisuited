"use strict";
// «Acerca de aiSuited», la versión al pie de la barra lateral y el aviso de versión vieja.
//
// Nada de esto se conecta a internet. El programa sabe la fecha de su versión (la del commit con
// el que se compiló) y la compara con la fecha de esta computadora. Si pasaron más de 30 días,
// avisa al abrir que puede haber una versión nueva. «Ahora no» lo calla 7 días; se guarda en el
// almacenamiento local de la app, como el resto de la configuración de la ventana. Si el reloj
// está antes de la fecha de la versión, no avisa ni muestra días negativos.
// Sus textos están en locale.js, porque varios se escriben en index.html.

const VERSION_DIAS_AVISO = 30;
const VERSION_DIAS_CALLADO = 7;
const VERSION_CLAVE_CALLADO = "aiSuited.avisoVersion.callarHasta";

// AAAA-MM-DD → días desde el 1-1-1970, o null si la fecha no existe.
function versionDiaNumero(fecha) {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(String(fecha ?? ""));
  if (!m) return null;
  const [anio, mes, dia] = [Number(m[1]), Number(m[2]), Number(m[3])];
  const ms = Date.UTC(anio, mes - 1, dia);
  const d = new Date(ms);
  if (d.getUTCFullYear() !== anio || d.getUTCMonth() !== mes - 1 || d.getUTCDate() !== dia) return null;
  return Math.round(ms / 86400000);
}

// Días desde el 1-1-1970 → AAAA-MM-DD (aritmética de calendario, no una hora).
function versionFechaIso(numero) {
  const d = new Date(numero * 86400000);
  const dos = n => String(n).padStart(2, "0");
  return `${d.getUTCFullYear()}-${dos(d.getUTCMonth() + 1)}-${dos(d.getUTCDate())}`;
}

// Días de calendario entre la fecha de la versión y hoy. Negativo si el reloj está atrasado.
function versionDias(fecha, hoy) {
  const a = versionDiaNumero(fecha), b = versionDiaNumero(hoy);
  return a === null || b === null ? null : b - a;
}

// Hoy en la fecha local de esta computadora.
function versionHoy(ahora = new Date()) {
  const dos = n => String(n).padStart(2, "0");
  return `${ahora.getFullYear()}-${dos(ahora.getMonth() + 1)}-${dos(ahora.getDate())}`;
}

// Más de un mes: más de 30 días.
function versionVieja(dias) {
  return Number.isInteger(dias) && dias > VERSION_DIAS_AVISO;
}

// Hasta cuándo calla el aviso un «Ahora no» dado hoy.
function versionCallarHasta(hoy) {
  const n = versionDiaNumero(hoy);
  return n === null ? null : versionFechaIso(n + VERSION_DIAS_CALLADO);
}

// true mientras dure el «Ahora no». Si el reloj retrocedió y quedan más de 7 días, se ignora.
function versionCallada(hasta, hoy) {
  const faltan = versionDias(hoy, hasta);
  return faltan !== null && faltan > 0 && faltan <= VERSION_DIAS_CALLADO;
}

function versionMostrarAviso(fecha, hoy, hasta) {
  return versionVieja(versionDias(fecha, hoy)) && !versionCallada(hasta, hoy);
}

function versionIdioma(lang) {
  return lang === "es" ? "es" : lang;
}

// «20 de diciembre de 2026» (o sin año) en el idioma de la interfaz.
function versionFecha(fecha, lang, conAnio = true) {
  if (versionDiaNumero(fecha) === null) return "";
  const [anio, mes, dia] = fecha.split("-").map(Number);
  const opciones = { day: "numeric", month: "long" };
  if (conAnio) opciones.year = "numeric";
  // Es una fecha de calendario: se dibuja al mediodía local de ese día, en la zona del equipo.
  return new Intl.DateTimeFormat(versionIdioma(lang), opciones).format(new Date(anio, mes - 1, dia, 12));
}

// «hoy», «ayer», «hace 12 días» en el idioma de la interfaz; vacío si el reloj está atrasado.
function versionHace(dias, lang) {
  if (!Number.isInteger(dias) || dias < 0) return "";
  return new Intl.RelativeTimeFormat(versionIdioma(lang), { numeric: "auto" }).format(-dias, "day");
}

if (typeof document !== "undefined" && document.getElementById("acerca")) (() => {
  const dialogo = byId("acerca");
  const aviso = byId("aviso-version");
  const pie = byId("side-version");
  const nombre = () => window.aisuitedEdicion?.nombre || "aiSuited";
  let datos = null;

  const leer = clave => { try { return localStorage.getItem(clave); } catch { return null; } };
  const guardar = (clave, valor) => { try { localStorage.setItem(clave, valor); } catch { /* Sin almacenamiento, dura la sesión. */ } };
  const hoy = () => datos?.hoy_prueba || versionHoy();

  function linea() {
    const partes = [tr("Versión {0}", datos.version)];
    if (datos.fecha) {
      partes.push(tr("del {0}", versionFecha(datos.fecha, activeLang)));
      const hace = versionHace(versionDias(datos.fecha, hoy()), activeLang);
      if (hace) partes.push(hace);
    }
    return partes.join(" · ");
  }

  function pintar() {
    byId("acerca-titulo").textContent = tr("Acerca de {0}", nombre());
    byId("acerca-nombre").textContent = nombre();
    byId("acerca-version").textContent = linea();
    byId("acerca-edicion").textContent = nombre();
    byId("acerca-sistema").textContent = datos.sistema;
    byId("acerca-commit").textContent = datos.commit || "—";
    setStatus("acerca-estado", "");
  }

  async function abrir(destino, estado) {
    try {
      await invoke("abrir_pagina", { destino, idioma: activeLang });
    } catch (url) {
      const texto = typeof url === "string" && url.startsWith("https://")
        ? tr("No se pudo abrir el navegador. Escribe esta dirección en tu navegador: {0}", url)
        : tr("No se pudo abrir el navegador.");
      const caja = byId(estado);
      caja.hidden = false;
      caja.textContent = texto;
    }
  }

  function pintarAviso() {
    if (!datos?.fecha || !versionMostrarAviso(datos.fecha, hoy(), leer(VERSION_CLAVE_CALLADO))) {
      aviso.hidden = true;
      return;
    }
    const dias = versionDias(datos.fecha, hoy());
    const fecha = versionFecha(datos.fecha, activeLang, dias > 365);
    aviso.querySelector("span").textContent =
      tr("Tu {0} es del {1} ({2}). Puede haber una versión nueva.", nombre(), fecha, versionHace(dias, activeLang));
    aviso.hidden = false;
  }

  byId("btn-acerca").addEventListener("click", () => {
    byId("help-dialog").close();
    if (datos) pintar();
    dialogo.showModal();
  });
  pie.addEventListener("click", () => {
    if (datos) pintar();
    dialogo.showModal();
  });
  for (const boton of dialogo.querySelectorAll("[data-pagina]")) {
    boton.addEventListener("click", () => abrir(boton.dataset.pagina, "acerca-estado"));
  }
  byId("aviso-version-ver").addEventListener("click", async () => {
    await abrir("descargas", "summary-error");
    aviso.hidden = true;
  });
  byId("aviso-version-luego").addEventListener("click", () => {
    const hasta = versionCallarHasta(hoy());
    if (hasta) guardar(VERSION_CLAVE_CALLADO, hasta);
    aviso.hidden = true;
  });

  (async () => {
    try {
      datos = await invoke("acerca_de");
    } catch {
      return;
    }
    pie.textContent = tr("Versión {0}", datos.version);
    pie.hidden = false;
    pintar();
    pintarAviso();
  })();
})();
