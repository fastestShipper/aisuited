#!/usr/bin/env python3
"""Envía un pedido desde «Pídele a spewtard» en un ejecutable de prueba de Linux.

El ejecutable debe compilarse con AISUITED_PEDIDOS_DEMO=1 y una CSP que permita
http://127.0.0.1:18567, donde debe responder el receptor de pedidos.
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

ELEMENT = "element-6066-11e4-a52e-4f735466cecf"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path, help="Ejecutable de prueba de aiSuited")
    parser.add_argument("--results", required=True, type=Path, help="Carpeta de resultados nueva o vacía")
    parser.add_argument("--texto", required=True, help="Texto del pedido")
    parser.add_argument("--captura", type=Path, help="Imagen PNG, JPEG o WebP para adjuntar")
    options = parser.parse_args()
    results = options.results.resolve()
    results.mkdir(parents=True, exist_ok=True)
    if any(results.iterdir()):
        parser.error(f"La carpeta de resultados ya tiene archivos: {results}")
    report = {"startedAt": datetime.now(timezone.utc).isoformat(), "binary": options.binary.name,
              "status": "running", "steps": []}

    def step(name, action):
        began = time.monotonic()
        detail = action()
        report["steps"].append({"name": name, "seconds": round(time.monotonic() - began, 2), "detail": detail})
        return detail

    with tempfile.TemporaryDirectory(prefix="perfil-", dir=results) as temporary:
        driver = WebKit(options.binary.resolve(), Path(temporary), results)
        read = lambda script, *args: driver.evaluate(script, *args)
        visible = lambda selector: read(
            "const e=document.querySelector(arguments[0]);return !!e&&e.getClientRects().length>0;", selector)

        def element(selector):
            return driver.session_call("POST", "/element", {"using": "css selector", "value": selector})[ELEMENT]

        def png(name):
            (results / f"{name}.png").write_bytes(driver.screenshot())
            return f"{name}.png"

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
                driver.click("#btn-tour-skip")
                wait_for("cierre del tour", lambda: not visible("#tour-dialog[open]"))
                return "tour cerrado"
            step("tour", saltar_tour)

            def abrir_formulario():
                driver.click("#btn-help")
                wait_for("Ayuda", lambda: visible("#help-dialog[open]"))
                boton = read("return document.querySelector('#btn-pedido')?.innerText.trim()")
                driver.click("#btn-pedido")
                wait_for("formulario de pedido", lambda: visible("#pedido[open]"))
                return {"boton": boton, "titulo": read("return document.querySelector('#pedido-titulo').innerText.trim()")}
            step("formulario", abrir_formulario)

            def escribir():
                driver.session_call("POST", f"/element/{element('#pedido-form textarea[name=idea]')}/value",
                                    {"text": options.texto})
                if options.captura:
                    driver.session_call("POST", f"/element/{element('#pedido-form input[name=adjuntos]')}/value",
                                        {"text": str(options.captura.resolve(strict=True))})
                    wait_for("miniatura de la captura", lambda: read(
                        "return document.querySelectorAll('.pd-miniaturas li').length") == 1)
                return {"contador": read("return document.querySelector('.pd-cuenta').innerText"),
                        "captura": png("1-pedido-listo")}
            step("escribir", escribir)

            def enviar():
                driver.click("#pedido-form button[type=submit]")
                estado = wait_for("respuesta del receptor", lambda: read(
                    "const o=document.querySelector('#pedido-form output');"
                    "return o.dataset.estado?{estado:o.dataset.estado,texto:o.innerText.trim()}:null;"), 30)
                estado["captura"] = png("2-pedido-enviado")
                if estado["estado"] != "ok":
                    raise AssertionError(f"El receptor no confirmó el pedido: {estado}")
                return estado
            step("enviar", enviar)
            report["status"] = "passed"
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
