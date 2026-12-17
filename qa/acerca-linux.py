#!/usr/bin/env python3
"""«Acerca de aiSuited» y el aviso de versión vieja en la app real (Linux, xvfb-run).

    acerca-linux.py EJECUTABLE RESULTADOS [--lite]

Con un HOME de prueba nuevo comprueba, en la app compilada:
- la versión al pie de la barra lateral y en «Acerca de», con su fecha, edición, sistema y commit;
- que «Ver si hay una versión nueva» le pasa https://aisuited.net/descargar al navegador del sistema (un
  `xdg-open` de prueba la anota: en la sesión de D-Bus de la prueba no hay portal del escritorio);
- el aviso de versión vieja con AISUITED_PRUEBA_HOY: no sale con 30 días, sale con 35, «Ahora no» lo calla
  y vuelve a los 7 días; con el reloj antes de la fecha de la versión no avisa ni muestra días negativos;
- capturas de «Acerca de» y del aviso en español y en inglés.
Deja resultado.json con cada paso.
"""

import argparse
import json
import os
import stat
import sys
import time
from datetime import date, timedelta
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from actualizar import CLAVE_AHORA_NO, LinuxPerfil, abrir, captura, esperar_js, leer  # noqa: E402
from control import wait_for  # noqa: E402


def idioma(driver, lang):
    leer(driver, """const el = document.querySelector('#locale'); el.value = arguments[0];
        el.dispatchEvent(new Event('change', {bubbles: true}));""", lang)
    wait_for(f"interfaz en {lang}", lambda: leer(driver, "return document.documentElement.lang") == lang, 20)
    time.sleep(2)
    leer(driver, "for (const d of document.querySelectorAll('dialog[open]')) d.close();")
    wait_for("versión al pie", lambda: leer(driver, "return !document.querySelector('#side-version').hidden;"), 20)


def acerca(driver):
    leer(driver, "document.querySelector('#side-version').click();")
    wait_for("«Acerca de» abierto", lambda: leer(driver, "return document.querySelector('#acerca').open;"), 10)
    time.sleep(0.6)
    return leer(driver, """const t = s => document.querySelector(s).textContent.trim();
        return {titulo: t('#acerca-titulo'), nombre: t('#acerca-nombre'), version: t('#acerca-version'),
                edicion: t('#acerca-edicion'), sistema: t('#acerca-sistema'), commit: t('#acerca-commit'),
                pie: t('#side-version')};""")


def aviso(driver):
    return leer(driver, "const a = document.querySelector('#aviso-version'); return a.hidden ? null : a.innerText.trim();")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("binary", type=Path)
    parser.add_argument("results", type=Path)
    parser.add_argument("--lite", action="store_true")
    o = parser.parse_args()
    results = o.results.resolve()
    results.mkdir(parents=True, exist_ok=True)
    perfil = results / "perfil"
    if perfil.exists():
        parser.error(f"Ya existe {perfil}: usa otra carpeta de resultados")
    # Un xdg-open de prueba que anota lo que la app le pide abrir.
    bin_prueba = results / "bin"
    bin_prueba.mkdir()
    anotadas = results / "xdg-open.txt"
    falso = bin_prueba / "xdg-open"
    falso.write_text(f"#!/bin/sh\nprintf '%s\\n' \"$1\" >> '{anotadas}'\n", encoding="utf-8")
    falso.chmod(falso.stat().st_mode | stat.S_IXUSR)
    path = f"{bin_prueba}{os.pathsep}{os.environ.get('PATH', '')}"
    sufijo = "lite" if o.lite else "aisuited"
    r = {"edicion": sufijo, "pasos": {}}
    ok = True

    def paso(nombre, condicion, detalle):
        nonlocal ok
        r["pasos"][nombre] = {"ok": bool(condicion), "detalle": detalle}
        ok = ok and bool(condicion)

    # 1. Sin fecha simulada: hoy es la fecha de la compilación, sin aviso.
    d = LinuxPerfil(o.binary.resolve(), perfil, results, {"PATH": path})
    try:
        abrir(d)
        info = esperar_js(d, "return await invoke('acerca_de');")
        r["acerca_de"] = info
        idioma(d, "es")
        datos = acerca(d)
        paso("acerca-es", datos["version"].startswith(f"Versión {info['version']} · del ") and datos["commit"] == (info["commit"] or "—")
             and datos["pie"] == f"Versión {info['version']}" and datos["edicion"] == ("aiSuited Lite" if o.lite else "aiSuited"),
             datos | {"captura": captura(d, results, f"acerca-es-{sufijo}")})
        leer(d, "document.querySelector('#acerca-buscar').click();")
        abierta = wait_for("xdg-open de prueba", lambda: anotadas.exists() and anotadas.read_text().strip(), 10)
        paso("ver-descargas-es", abierta.splitlines()[-1] == "https://aisuited.net/descargar", abierta)
        leer(d, "document.querySelector('#acerca').close();")
        paso("sin-aviso-hoy", aviso(d) is None, aviso(d))
        idioma(d, "en")
        datos = acerca(d)
        paso("acerca-en", datos["version"].startswith(f"Version {info['version']} · from "), datos | {"captura": captura(d, results, f"acerca-en-{sufijo}")})
        leer(d, "document.querySelector('[data-pagina=codigo]').click();")
        time.sleep(1.5)
        paso("ver-codigo", anotadas.read_text().splitlines()[-1] == "https://github.com/fastestShipper/aisuited", anotadas.read_text())
    finally:
        d.stop()

    fecha = date.fromisoformat(info["fecha"])
    def con_hoy(hoy, lang):
        d = LinuxPerfil(o.binary.resolve(), perfil, results, {"PATH": path, "AISUITED_PRUEBA_HOY": hoy.isoformat()})
        abrir(d)
        wait_for("versión al pie", lambda: leer(d, "return !document.querySelector('#side-version').hidden;"), 20)
        if leer(d, "return document.documentElement.lang") != lang:
            idioma(d, lang)
        return d

    # 2. 30 días: sin aviso. 35 días: aviso (en inglés y en español), «Ahora no» lo calla 7 días.
    d = con_hoy(fecha + timedelta(days=30), "en")
    try:
        paso("30-dias-sin-aviso", aviso(d) is None, aviso(d))
    finally:
        d.stop()
    d = con_hoy(fecha + timedelta(days=35), "en")
    try:
        texto = aviso(d)
        paso("35-dias-aviso-en", bool(texto) and "35 days ago" in texto and "See downloads" in texto and "Not now" in texto,
             {"texto": texto, "captura": captura(d, results, f"aviso-en-{sufijo}")})
        idioma(d, "es")
        texto = aviso(d)
        paso("35-dias-aviso-es", bool(texto) and "hace 35 días" in texto and "Ver descargas" in texto and "Ahora no" in texto,
             {"texto": texto, "captura": captura(d, results, f"aviso-es-{sufijo}")})
        datos = acerca(d)
        paso("acerca-hace-35", datos["version"].endswith("hace 35 días"), datos | {"captura": captura(d, results, f"acerca-35-es-{sufijo}")})
        leer(d, "document.querySelector('#acerca').close(); document.querySelector('#aviso-version-luego').click();")
        time.sleep(0.5)
        guardado = leer(d, "return localStorage.getItem(arguments[0]);", CLAVE_AHORA_NO)
        paso("ahora-no-guarda", guardado == (fecha + timedelta(days=42)).isoformat() and aviso(d) is None, guardado)
    finally:
        d.stop()
    for dias, espera in ((41, False), (42, True)):
        d = con_hoy(fecha + timedelta(days=dias), "es")
        try:
            paso(f"{dias}-dias-{'aviso' if espera else 'callado'}", bool(aviso(d)) == espera, aviso(d))
        finally:
            d.stop()
    # 3. Reloj atrasado: sin aviso y sin «hace -N días».
    d = con_hoy(fecha - timedelta(days=5), "es")
    try:
        datos = acerca(d)
        paso("reloj-atrasado", aviso(d) is None and "hace" not in datos["version"] and "-" not in datos["version"].split("·")[-1], datos)
    finally:
        d.stop()

    r["ok"] = ok
    (results / "resultado.json").write_text(json.dumps(r, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({"ok": ok, "pasos": {k: v["ok"] for k, v in r["pasos"].items()}}, ensure_ascii=False))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
