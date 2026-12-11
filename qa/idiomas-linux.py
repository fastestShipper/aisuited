#!/usr/bin/env python3
"""Recorre aiSuited en inglés y portugués y busca texto que quedó en español.

Usa las cuatro manos de práctica. En cada idioma abre las vistas principales, Ayuda,
«Pídele a spewtard», WikiPoker (glosario, una definición y una sala), Curva de resultados,
Decisiones marcadas y Biblioteca con Perfiles. Guarda una captura de cada paso y lista los
textos visibles, los placeholder, los title y los aria-label que siguen en español.
En alemán comprueba que WikiPoker se lea en inglés con su aviso. Sale con código 1 si algo falla.

    dbus-run-session -- xvfb-run -a -s '-screen 0 1440x900x24' \\
      python3 -B qa/idiomas-linux.py --binary /usr/bin/aisuited --results qa/resultados-idiomas
"""

import argparse
import json
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path

sys.dont_write_bytecode = True
from control import WebKit, wait_for

# Corre en la página. Devuelve los textos en español que se ven dentro de arguments[0].
# Un texto está en español si es una clave de la tabla con otra traducción para el idioma activo,
# o si tiene rasgos que solo usa el español (ñ, ¿, ¡, «-ción», artículos y palabras frecuentes).
AUDITORIA = r"""
const scope = document.querySelector(arguments[0]) || document.body;
const allowed = new Set(arguments[1] || []);
const index = langCodes.indexOf(document.documentElement.lang);
const spanish = /[ñ¿¡]|ci[oó]n(es)?\b|\b(el|los|las|del|una|pero|también|aún|mano|manos|elige|cierra|cerrar|guardar|ninguna|sesión|selecciona|pídele)\b/i;
const shown = node => {
  for (let e = node; e && e !== document; e = e.parentElement) {
    if (e.hidden || e.getAttribute?.("aria-hidden") === "true") return false;
    const style = getComputedStyle(e);
    if (style.display === "none" || style.visibility === "hidden") return false;
  }
  return true;
};
const found = new Map();
const check = (text, where) => {
  const value = String(text || "").replace(/\s+/g, " ").trim();
  if (!value || !/\p{L}/u.test(value) || allowed.has(value)) return;
  const row = translations[value];
  if ((row && row[index] !== value) || (!row && spanish.test(value))) found.set(where + " · " + value, true);
};
const walker = document.createTreeWalker(scope, NodeFilter.SHOW_TEXT);
for (let node = walker.nextNode(); node; node = walker.nextNode()) {
  const parent = node.parentElement;
  if (!parent || parent.closest("script,style,option[lang],[translate=no]") || !shown(parent)) continue;
  check(node.textContent, parent.tagName.toLowerCase());
}
for (const element of scope.querySelectorAll("[aria-label],[placeholder],[title]")) {
  if (!shown(element)) continue;
  for (const name of ["aria-label", "placeholder", "title"]) if (element.hasAttribute(name)) check(element.getAttribute(name), name);
}
return [...found.keys()];
"""

# Nombres propios que se leen igual en cualquier idioma: temas, salas y la marca.
PROPIOS = ["Ultra Light · Inkpaper", "Aurora boreal", "Arcilla", "Pacífico", "aiSuited Solo"]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--binary", required=True, type=Path, help="Ejecutable de prueba de aiSuited")
    parser.add_argument("--results", required=True, type=Path, help="Carpeta de resultados nueva o vacía")
    parser.add_argument("--idiomas", default="en,pt", help="Idiomas a recorrer, separados por coma")
    options = parser.parse_args()
    results = options.results.resolve()
    results.mkdir(parents=True, exist_ok=True)
    if any(results.iterdir()):
        parser.error(f"La carpeta de resultados ya tiene archivos: {results}")
    report = {"startedAt": datetime.now(timezone.utc).isoformat(), "binary": options.binary.name,
              "status": "running", "steps": [], "spanish": {}}

    with tempfile.TemporaryDirectory(prefix="perfil-", dir=results) as temporary:
        driver = WebKit(options.binary.resolve(), Path(temporary), results)
        read = lambda script, *args: driver.evaluate(script, *args)

        def visible(selector):
            return read("""const e=document.querySelector(arguments[0]);
                           return !!e&&e.getClientRects().length>0&&getComputedStyle(e).visibility!=='hidden';""", selector)

        def text(selector):
            return read("return document.querySelector(arguments[0])?.innerText.trim()||'';", selector)

        def click(selector):
            wait_for(f"control {selector}", lambda: read(
                """const n=document.querySelector(arguments[0]);
                   return !!n&&n.getClientRects().length>0&&!n.disabled;""", selector))
            driver.click(selector)

        def press(selector, label):
            """Pulsa el botón visible de selector cuyo texto es label."""
            done = read("""const b=[...document.querySelectorAll(arguments[0])].find(x=>
                             x.innerText.trim()===arguments[1]&&x.getClientRects().length&&!x.disabled);
                           if(!b)return false;b.click();return true;""", selector, label)
            assert done, f"Falta el botón «{label}» en {selector}"

        def close_dialogs():
            read("for(const d of document.querySelectorAll('dialog[open]'))d.close();")

        def png(name):
            (results / f"{name}.png").write_bytes(driver.screenshot())
            return f"{name}.png"

        def audit(lang, name, selector="body", extra=()):
            time.sleep(.3)
            spanish = read(AUDITORIA, selector, PROPIOS + list(extra))
            shot = png(f"{lang}-{name}")
            if spanish:
                report["spanish"][f"{lang}/{name}"] = spanish
            return {"captura": shot, "enEspanol": spanish}

        def step(name, action):
            began = time.monotonic()
            detail = action()
            report["steps"].append({"name": name, "seconds": round(time.monotonic() - began, 2), "detail": detail})
            return detail

        def language(code):
            close_dialogs()
            click("#btn-help")
            read("""const f=document.querySelector('#locale');f.value=arguments[0];
                    f.dispatchEvent(new Event('change',{bubbles:true}));""", code)
            end = time.monotonic() + 30
            while time.monotonic() < end:
                try:
                    if read("""return document.readyState==='complete'&&document.documentElement.lang===arguments[0]
                                 &&!document.querySelector('#help-dialog').open;""", code):
                        time.sleep(1)
                        return code
                except (RuntimeError, OSError):
                    pass
                time.sleep(.2)
            raise AssertionError(f"El idioma no se aplicó: {code}")

        def vpip():
            """Busca VPIP en el glosario, como lo haría un jugador, y abre su definición."""
            read("""const i=document.querySelector('#lecturas input[type=search]');i.value='vpip';
                    i.dispatchEvent(new Event('input',{bubbles:true}));""")
            wait_for("VPIP en la búsqueda", lambda: read(
                """const b=[...document.querySelectorAll('#lecturas .lectura-lista button')].find(x=>x.innerText.trim()==='VPIP');
                   if(!b)return false;b.click();return true;"""))

        def view(name):
            click(f'nav [data-nav="{name}"]')
            wait_for(f"vista {name}", lambda: visible(f'section[data-view="{name}"]'))

        try:
            def abrir():
                driver.start()
                return wait_for("interfaz empaquetada", lambda: read(
                    "return document.readyState==='complete'&&!!window.__TAURI__?.core?.invoke?location.href:null;"), 40)
            step("abrir", abrir)

            def saltar_tour():
                try:
                    wait_for("tour inicial", lambda: visible("#tour-dialog[open]"), 10)
                except TimeoutError:
                    return "sin tour"
                click("#btn-tour-skip")
                wait_for("cierre del tour", lambda: not visible("#tour-dialog[open]"))
                return "tour cerrado"
            step("tour", saltar_tour)

            langs = [code.strip() for code in options.idiomas.split(",") if code.strip()]
            for position, lang in enumerate(langs):
                step(f"{lang}: idioma", lambda: language(lang))

                def biblioteca():
                    close_dialogs()
                    click("#btn-library-tools")
                    wait_for("Biblioteca", lambda: visible("#tools-dialog[open]"))
                    wait_for("perfiles", lambda: text("#player-profiles"))
                    return audit(lang, "biblioteca-perfiles", "#tools-dialog")
                if position == 0:
                    step(f"{lang}: biblioteca y perfiles", biblioteca)

                def practica():
                    close_dialogs()
                    if visible("#practice-bar"):
                        return "ya en práctica"
                    click("#btn-help")
                    click("#practice-start")
                    wait_for("práctica", lambda: visible("#practice-bar"), 40)
                    view("manos")
                    wait_for("cuatro manos de ejemplo", lambda: read(
                        "return [...document.querySelectorAll('#hands-body tr')].filter(n=>n.getClientRects().length).length") == 4, 30)
                    return "cuatro manos"
                step(f"{lang}: práctica", practica)

                for name in ("resumen", "sesiones", "manos", "estadisticas"):
                    def vista(name=name):
                        close_dialogs()
                        view(name)
                        time.sleep(1)
                        return audit(lang, f"vista-{name}")
                    step(f"{lang}: vista {name}", vista)

                def replayer():
                    view("manos")
                    click("#hands-body tr:first-child .hand-open")
                    wait_for("replayer", lambda: visible('section[data-view="replayer"]') and text("#action-status"), 20)
                    click("#btn-mark")
                    wait_for("acción marcada", lambda: read("return document.querySelector('#btn-mark').getAttribute('aria-pressed')") == "true")
                    return audit(lang, "replayer")
                step(f"{lang}: replayer y marca", replayer)

                def ayuda():
                    close_dialogs()
                    click("#btn-help")
                    wait_for("Ayuda", lambda: visible("#help-dialog[open]"))
                    return audit(lang, "ayuda", "#help-dialog")
                step(f"{lang}: ayuda", ayuda)

                def pidele():
                    click("#btn-pedido")
                    wait_for("Pídele a spewtard", lambda: visible("#pedido[open]"))
                    detail = {"titulo": text("#pedido-titulo"),
                              "placeholder": read("return document.querySelector('#pedido textarea').placeholder"),
                              **audit(lang, "pidele", "#pedido")}
                    # Un pedido de solo espacios pasa el «required» del navegador y muestra el aviso
                    # de pedido.js sin salir a la red.
                    read("""const t=document.querySelector('#pedido textarea');t.value='   ';
                            t.dispatchEvent(new Event('input',{bubbles:true}));
                            document.querySelector('#pedido-form').requestSubmit();""")
                    wait_for("aviso de validación", lambda: text("#pedido-form output"))
                    detail["aviso"] = text("#pedido-form output")
                    detail["avisoEnEspanol"] = audit(lang, "pidele-aviso", "#pedido")["enEspanol"]
                    close_dialogs()
                    return detail
                step(f"{lang}: pídele a spewtard", pidele)

                def wikipoker():
                    close_dialogs()
                    click("#btn-help")
                    click("#btn-guide")
                    wait_for("WikiPoker", lambda: visible("#lecturas[open]") and visible("#lecturas .lectura-lista button"))
                    lista = audit(lang, "wikipoker-glosario", "#lecturas")
                    vpip()
                    wait_for("definición VPIP", lambda: text("#lecturas h3") == "VPIP")
                    definicion = {"texto": text("#lecturas .lectura-cuerpo"), "pie": text("#lecturas footer"),
                                  **audit(lang, "wikipoker-vpip", "#lecturas")}
                    click("#lecturas nav button:nth-child(3)")
                    wait_for("salas", lambda: visible("#lecturas .lectura-lista button"))
                    press("#lecturas .lectura-lista button", "GGPoker")
                    wait_for("guía de GGPoker", lambda: text("#lecturas h3") == "GGPoker")
                    sala = {"texto": text("#lecturas .lectura-cuerpo"), **audit(lang, "wikipoker-sala", "#lecturas")}
                    close_dialogs()
                    return {"glosario": lista, "vpip": definicion, "sala": sala}
                step(f"{lang}: wikipoker", wikipoker)

                def curva():
                    close_dialogs()
                    view("estadisticas")
                    click("#btn-curve")
                    wait_for("Curva", lambda: visible("#curve-dialog[open]") and len(text("#curve-dialog")) > 20, 20)
                    time.sleep(1)
                    return audit(lang, "curva", "#curve-dialog")
                step(f"{lang}: curva", curva)

                def marcas():
                    close_dialogs()
                    click("#review-queue")
                    wait_for("Decisiones marcadas", lambda: visible("#marks-dialog[open]") and len(text("#marks-dialog")) > 20, 20)
                    cola = audit(lang, "marcas", "#marks-dialog")
                    # Cada fila trae «Abrir decisión» y el editor de etiqueta y nota.
                    editado = read("""const b=document.querySelector('#marks-dialog li')?.querySelectorAll('button')[1];
                                      if(!b)return false;b.click();return true;""")
                    assert editado, "La marca del replayer no llegó a Decisiones marcadas."
                    wait_for("editor de la marca", lambda: visible("#marks-dialog form"))
                    detalle = audit(lang, "marcas-detalle", "#marks-dialog")
                    close_dialogs()
                    return {"cola": cola, "detalle": detalle}
                step(f"{lang}: marcas", marcas)

            def fallback_ingles():
                language("de")
                close_dialogs()
                click("#btn-help")
                click("#btn-guide")
                wait_for("WikiPoker en alemán", lambda: visible("#lecturas .lectura-lista button"))
                vpip()
                wait_for("definición VPIP", lambda: text("#lecturas h3") == "VPIP")
                cuerpo = text("#lecturas .lectura-cuerpo")
                aviso = text("#lecturas small")
                png("de-wikipoker-vpip")
                assert cuerpo.startswith("Voluntarily put money in pot"), cuerpo
                assert aviso == "Inhalt auf Englisch", aviso
                close_dialogs()
                return {"texto": cuerpo, "aviso": aviso}
            step("de: WikiPoker en inglés", fallback_ingles)

            def control_negativo():
                # Con la app en español la misma auditoría tiene que encontrar texto en español.
                language("es")
                close_dialogs()
                click("#btn-help")
                wait_for("Ayuda", lambda: visible("#help-dialog[open]"))
                hallados = read(AUDITORIA, "#help-dialog", PROPIOS)
                close_dialogs()
                assert len(hallados) >= 5, f"La auditoría no detecta español: {hallados}"
                return {"halladosEnEspanol": len(hallados), "ejemplos": hallados[:3]}
            step("es: la auditoría detecta español", control_negativo)

            report["status"] = "failed" if report["spanish"] else "passed"
            if report["spanish"]:
                report["error"] = "Quedan textos en español; ver «spanish»."
        except Exception as error:
            report["status"] = "failed"
            report["error"] = f"{type(error).__name__}: {error}"
            try:
                png("fallo")
            except Exception:
                pass
        finally:
            try:
                driver.stop()
            except Exception as error:
                report["cleanupError"] = str(error)
    report["finishedAt"] = datetime.now(timezone.utc).isoformat()
    (results / "resultado.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2, ensure_ascii=False))
    return 0 if report["status"] == "passed" else 1


if __name__ == "__main__":
    sys.exit(main())
