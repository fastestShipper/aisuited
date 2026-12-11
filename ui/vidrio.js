"use strict";
// aiSuited · vidrio.js · la parte del cristal líquido que necesita código.
//
// PROCEDENCIA. Adaptado del runtime de Control App en producción
// (app.controla.group, /_app/vidrio-*.js; fuente lib/vidrio.ts del 4-dic-2026).
// Se reutilizan sus dos piezas, las dos sin trabajo cuando nadie toca nada:
// 1) Brillo reactivo: una mancha de luz sigue al puntero sobre la navegación, los
//    botones principales y las tarjetas. Solo se escriben dos variables CSS
//    (--vd-x, --vd-y) en un requestAnimationFrame mientras el puntero está encima;
//    la mancha es un seudoelemento que se mueve con transform (vidrio.css).
// 2) Equipos lentos: mientras se desplaza la ventana se mide cuánto tarda cada
//    cuadro. Si el equipo no llega, el cristal pasa a sólido
//    (html[data-vidrio="solido"]) y se recuerda una semana.
// Propio de aiSuited: el «modo ligero» que se elige en Apariencia (sólido y sin
// movimiento) y el estado de la cabecera al desplazar.
(() => {
  const raiz = document.documentElement;
  const SUPERFICIES = ".nav, .primario, .kpi, .drop-zone";
  const MEDIDO = "aiSuited.vidrio", HASTA = "aiSuited.vidrio.hasta", LIGERO = "aiSuited.ligero";

  const leer = (clave) => { try { return localStorage.getItem(clave); } catch { return null; } };
  const guardar = (clave, valor) => {
    try {
      if (valor == null) localStorage.removeItem(clave);
      else localStorage.setItem(clave, valor);
    } catch { /* Sin almacenamiento, el modo dura lo que la sesión. */ }
  };
  const menosMovimiento = window.matchMedia ? window.matchMedia("(prefers-reduced-motion: reduce)") : { matches: false };
  const quieto = () => menosMovimiento.matches || raiz.dataset.movimiento === "quieto" || raiz.dataset.theme === "inkpaper";

  function brillo() {
    let el = null, caja = null, x = 0, y = 0, cuadro = 0;
    const pintar = () => {
      cuadro = 0;
      if (!el || !caja) return;
      el.style.setProperty("--vd-x", Math.round(x - caja.left) + "px");
      el.style.setProperty("--vd-y", Math.round(y - caja.top) + "px");
    };
    const mover = (evento) => {
      x = evento.clientX;
      y = evento.clientY;
      if (!cuadro) cuadro = requestAnimationFrame(pintar);
    };
    const soltar = () => {
      if (!el) return;
      el.removeEventListener("pointermove", mover);
      el.removeAttribute("data-vd-luz");
      if (cuadro) { cancelAnimationFrame(cuadro); cuadro = 0; }
      el = null;
      caja = null;
    };
    const tomar = (evento) => {
      const destino = evento.target instanceof Element ? evento.target.closest(SUPERFICIES) : null;
      if (destino === el) return;
      soltar();
      if (!destino || quieto() || destino.matches(':disabled, [aria-disabled="true"]')) return;
      el = destino;
      caja = destino.getBoundingClientRect();   // la caja se lee una vez, al entrar
      x = evento.clientX;
      y = evento.clientY;
      pintar();
      destino.setAttribute("data-vd-luz", "");
      destino.addEventListener("pointermove", mover, { passive: true });
    };
    const salir = (evento) => {
      if (el && !(evento.relatedTarget instanceof Node && el.contains(evento.relatedTarget))) soltar();
    };
    const fin = (evento) => { if (evento.pointerType !== "mouse") soltar(); };   // el dedo se levanta: la luz se apaga
    document.addEventListener("pointerover", tomar, { passive: true });
    document.addEventListener("pointerdown", tomar, { passive: true });
    document.addEventListener("pointerout", salir, { passive: true });
    document.addEventListener("pointerup", fin, { passive: true });
    document.addEventListener("pointercancel", soltar, { passive: true });
  }

  // Tiempos entre cuadros solo mientras se desplaza algo. Dos rachas lentas (mediana de
  // más de 30 ms por cuadro) y el cristal se apaga una semana; tres rachas buenas y no
  // se mide más en esta visita.
  function medirEquipo() {
    let cuadro = 0, ultimo = 0, antes = 0, racha = [], lentas = 0, buenas = 0;
    const parar = () => {
      document.removeEventListener("scroll", alDesplazar, true);
      if (cuadro) cancelAnimationFrame(cuadro);
      cuadro = 0;
    };
    const cerrarRacha = () => {
      // Una racha vale por lo que dura (medio segundo), no por cuántos cuadros trae.
      if (racha.length >= 6 && racha.reduce((suma, valor) => suma + valor, 0) >= 500) {
        const mediana = racha.sort((a, b) => a - b)[racha.length >> 1];
        if (mediana > 30) lentas++;
        else { buenas++; lentas = 0; }
      }
      racha = [];
      if (lentas >= 2) {
        raiz.dataset.vidrio = "solido";
        guardar(MEDIDO, "solido");
        guardar(HASTA, String(Date.now() + 7 * 864e5));
        parar();
      } else if (buenas >= 3) parar();
    };
    const paso = (ahora) => {
      if (ahora - ultimo > 160) { cuadro = 0; cerrarRacha(); return; }   // se dejó de desplazar
      if (antes) racha.push(ahora - antes);
      antes = ahora;
      cuadro = requestAnimationFrame(paso);
    };
    function alDesplazar() {
      ultimo = performance.now();
      if (!cuadro) { antes = 0; cuadro = requestAnimationFrame(paso); }
    }
    document.addEventListener("scroll", alDesplazar, { capture: true, passive: true });
  }

  // Modo ligero (lo elige la persona) y cristal apagado por medición (se vuelve a probar a la semana).
  function aplicar() {
    // aiSuited Lite (edicion.js) siempre va sólida y quieta.
    const ligero = Boolean(window.aisuitedEdicion?.lite) || leer(LIGERO) === "1";
    let medido = leer(MEDIDO);
    if (medido === "solido" && Number(leer(HASTA) || 0) < Date.now()) {
      guardar(MEDIDO, null);
      guardar(HASTA, null);
      medido = null;
    }
    if (ligero || medido === "solido") raiz.dataset.vidrio = "solido";
    else delete raiz.dataset.vidrio;
    if (ligero) raiz.dataset.movimiento = "quieto";
    else delete raiz.dataset.movimiento;
    return { ligero, medido };
  }

  const estado = aplicar();
  brillo();
  const conCristal = typeof CSS !== "undefined" && CSS.supports
    && (CSS.supports("backdrop-filter", "blur(1px)") || CSS.supports("-webkit-backdrop-filter", "blur(1px)"));
  if (!estado.ligero && !estado.medido && conCristal) medirEquipo();

  window.vidrio = {
    ligero: () => Boolean(window.aisuitedEdicion?.lite) || leer(LIGERO) === "1",
    ponerLigero(activo) {
      guardar(LIGERO, activo ? "1" : null);
      aplicar();
    },
  };

  // La cabecera flota: al desplazar gana sombra. Solo cambia un atributo al cruzar el umbral.
  let desplazado = false;
  const alMoverVentana = () => {
    const ahora = window.scrollY > 6;
    if (ahora === desplazado) return;
    desplazado = ahora;
    raiz.toggleAttribute("data-desplazado", ahora);
  };
  window.addEventListener("scroll", alMoverVentana, { passive: true });
  alMoverVentana();

  // Los dos modos del conmutador son iconos: el nombre, ya traducido, se ofrece al pasar el puntero.
  for (const opcion of document.querySelectorAll(".theme-switch label")) {
    opcion.addEventListener("pointerenter", () => {
      opcion.title = opcion.querySelector("span")?.textContent.trim() || "";
    });
  }
})();
