"""Prueba de punta a punta de la carpeta de personalización con la app real (Linux, WebKitGTK).

Uso: dbus-run-session -- xvfb-run -a python3 -B qa/personalizacion-linux.py EJECUTABLE RESULTADOS

Arranca aiSuited con una carpeta de personalización de prueba y comprueba que carga el
tema, la regla, la hoja de estilo y los scripts por el protocolo aisuited-personal; que
el navegador bloquea el fetch al destino externo de prueba; que los archivos inválidos se
explican, y que el modo seguro no carga nada. Usa un perfil temporal, sin manos reales.
"""

import json
import os
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from control import WebKit, wait_for  # noqa: E402

TEMA = {"schema": "aiSuited.palette/v1", "name": "Prueba personal", "author": "QA", "license": "CC0-1.0",
        "version": "1", "colors": {"background": "#101820", "foreground": "#f2f2f2", "accent": "#ffb000"}}
REGLA = {"schema": "aiSuited.study-rule/v1", "kind": "filter", "name": "River de la carpeta",
         "filter": {"riverCallLost": True}}
SCRIPT = r"""
window.__pruebaPersonal = {cargado: true, red: "pendiente"};
aiSuited.agregarAccion("Acción de prueba", () => { window.__pruebaPersonal.pulsado = true; });
aiSuited.alListo(api => { window.__pruebaPersonal.listo = api.version; });
fetch("https://example.com/").then(() => { window.__pruebaPersonal.red = "abierta"; },
                                  () => { window.__pruebaPersonal.red = "bloqueada"; });
"""


def preparar(carpeta: Path):
    for sub in ("temas", "reglas", "estilos", "scripts"):
        (carpeta / sub).mkdir(parents=True)
    (carpeta / "temas" / "prueba.json").write_text(json.dumps(TEMA), encoding="utf-8")
    (carpeta / "reglas" / "river.json").write_text(json.dumps(REGLA), encoding="utf-8")
    (carpeta / "estilos" / "10-prueba.css").write_text(":root{--prueba-personal:42px}", encoding="utf-8")
    (carpeta / "estilos" / "mal nombre.css").write_text("body{display:none}", encoding="utf-8")
    (carpeta / "scripts" / "10-prueba.js").write_text(SCRIPT, encoding="utf-8")
    (carpeta / "scripts" / "20-roto.js").write_text("throw new Error('fallo a propósito');", encoding="utf-8")


def abrir(binario: Path, resultados: Path, nombre: str, extra_env: dict):
    perfil = Path(tempfile.mkdtemp(prefix=f"aisuited-{nombre}-"))
    viejo = {k: os.environ.get(k) for k in extra_env}
    os.environ.update(extra_env)
    try:
        app = WebKit(binario, perfil, resultados)
    finally:
        for k, v in viejo.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v
    app.start()
    return app, perfil


def main():
    binario, resultados = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    resultados.mkdir(parents=True, exist_ok=False)
    carpeta = Path(tempfile.mkdtemp(prefix="aisuited-personal-")) / "personalizacion"
    preparar(carpeta)
    informe = {"carpeta": str(carpeta)}

    app, _ = abrir(binario, resultados, "personal", {"AISUITED_PERSONALIZACION": str(carpeta)})
    try:
        wait_for("carga de la personalización", lambda: app.evaluate("return personal.cargada === true"), 30)
        wait_for("prueba de red del script", lambda: app.evaluate(
            "return window.__pruebaPersonal && window.__pruebaPersonal.red !== 'pendiente'"), 15)
        time.sleep(0.5)
        estado = app.evaluate("""return {
          version: aiSuited.version,
          congelada: Object.isFrozen(aiSuited),
          carpeta: aiSuited.carpeta(),
          variable: getComputedStyle(document.documentElement).getPropertyValue('--prueba-personal').trim(),
          script: window.__pruebaPersonal,
          temas: personal.temas.map(t => t.name),
          reglas: study.rules.filter(r => r.carpeta).map(r => r.name),
          acciones: personal.acciones.map(a => a.texto),
          estilos: personal.estilos, scripts: personal.scripts,
          avisos: personal.avisos,
          boton: !!document.getElementById('btn-personal')
        };""")
        informe["personalizada"] = estado
        app.click("#btn-help")
        app.click("#btn-personal")
        informe["panel"] = app.evaluate("return document.getElementById('study-dialog-body').innerText")
    finally:
        app.stop()

    seguro, _ = abrir(binario, resultados, "seguro",
                      {"AISUITED_PERSONALIZACION": str(carpeta), "AISUITED_SIN_PERSONALIZACION": "1"})
    try:
        wait_for("arranque en modo seguro", lambda: seguro.evaluate("return typeof aiSuited === 'object'"), 30)
        time.sleep(2)
        informe["seguro"] = seguro.evaluate("""return {
          activa: personal.activa, estilos: personal.estilos.length, scripts: personal.scripts.length,
          variable: getComputedStyle(document.documentElement).getPropertyValue('--prueba-personal').trim(),
          script: window.__pruebaPersonal ?? null
        };""")
    finally:
        seguro.stop()

    p, s = informe["personalizada"], informe["seguro"]
    comprobaciones = {
        "api_version_1_y_fija": p["version"] == 1 and p["congelada"],
        "carpeta_elegida": p["carpeta"] == str(carpeta),
        "hoja_de_estilo_aplicada": p["variable"] == "42px",
        "script_cargado_y_listo": bool(p["script"] and p["script"]["cargado"] and p["script"].get("listo") == 1),
        "script_sin_red": p["script"]["red"] == "bloqueada",
        "tema_en_la_galeria": p["temas"] == ["Prueba personal"],
        "regla_en_la_coleccion": p["reglas"] == ["River de la carpeta"],
        "accion_registrada": p["acciones"] == ["Acción de prueba"],
        "nombre_invalido_explicado": any("mal nombre.css" in a for a in p["avisos"]),
        "error_de_script_explicado": any("20-roto.js" in a for a in p["avisos"]),
        "panel_de_personalizacion": p["boton"] and str(carpeta) in informe["panel"],
        "leeme_creado": (carpeta / "LEEME.txt").is_file(),
        "modo_seguro_sin_nada": s["activa"] is False and s["estilos"] == 0 and s["scripts"] == 0
                                and s["variable"] == "" and s["script"] is None,
    }
    informe["comprobaciones"] = comprobaciones
    (resultados / "resultado.json").write_text(json.dumps(informe, ensure_ascii=False, indent=2), encoding="utf-8")
    for nombre, ok in comprobaciones.items():
        print(("✓ " if ok else "✗ ") + nombre)
    return 0 if all(comprobaciones.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
