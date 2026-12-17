"""Recorrido Linux de la búsqueda sobre las cuatro manos incluidas. Requiere Xvfb."""
import json
import sys
import tempfile
from pathlib import Path

from control import WebKit, wait_for
from e2e import UI, Session, Report

def run(binary, results):
    results.mkdir()
    with tempfile.TemporaryDirectory(dir=results) as temp:
        driver = WebKit(binary, Path(temp), results)
        ui = UI(driver)
        session = Session(ui, Report(results, binary), None)
        records = []
        def capture(name):
            (results / (name + ".png")).write_bytes(driver.screenshot())

        def search(text, expected):
            ui.read("""const input = document.querySelector('#ask-input');
                       input.value = arguments[0];
                       input.dispatchEvent(new Event('input', {bubbles:true}));""", text)
            ui.click("#ask-form button")
            wait_for("respuesta a " + text, lambda: ui.visible("#ask-result button"))
            result = ui.text("#ask-result")
            print(text, result, flush=True)
            assert expected in result, result
            records.append({"query":text, "result":result})
            return result

        try:
            session.open()
            session.skip_tour()
            assert ui.visible("#ask-input") and ui.visible("#ask-empty")
            assert "Pagué en el river y perdí" in ui.text("#ask-examples")
            ui.click("#ask-sample")
            wait_for("cuatro manos de ejemplo", lambda: ui.visible("#practice-bar") and ui.visible("#ask-input"))
            if ui.visible("#tour-dialog[open]"):
                ui.click("#btn-tour-skip")
            wait_for("ya hay manos", lambda: ui.text("#summary-meta").startswith("4 "))
            assert not ui.visible("#ask-empty")
            ui.click("#ask-examples button")
            wait_for("ejemplo desde el resumen", lambda: "2 manos" in ui.text("#ask-result"))
            search("Muéstrame las manos donde pagué en el river y perdí.", "2 manos")
            search("Ahora solo NLHE", "1 mano en la selección")
            search("Completé la ciega chica en Stars con 100 ciegas", "4 manos")
            search("Ahora solo NLHE con ases", "2 manos")
            search("Ahora solo donde calleé el river y perdí", "1 mano en la selección")
            capture("lenguaje")
            search("QQ+", "2 manos")
            search("Pares de mano", "2 manos")
            search("Ayer con mis reyes", "Sin manos")
            search("Flop check turn bet river call", "Entendí")
            search("SB da walk", "Sin manos")
            search("Fold BB vs c-bet flop", "Sin manos")
            search("Defendí la ciega grande contra el botón entre 20 y 40 ciegas", "Sin manos")
            search("3bet pot, x/c flop y x/r turn", "Sin manos")
            search("call river PKO", "Sin manos")
            # Una palabra que la app no filtra: busca con el resto y lo dice.
            search("call river burbuja", "No entendí: burbuja")
            assert ui.visible("#ask-result .ask-partial") and "Enseñar una frase" in ui.text("#ask-result")
            capture("parcial")
            search("mi trampa favorita", "No reconocí")
            assert not ui.visible("#ask-result .primario")
            capture("desconocida")
            # Una negación nunca se deja de lado.
            search("Manos donde no pagué en el river y perdí", "cambia el sentido")
            assert not ui.visible("#ask-result .primario")
            ui.click("#ask-result .tonal")
            assert ui.read("return document.activeElement.id") == "ask-input"
            search("Manos donde hice call en el river y perdí", "2 manos")
            capture("consulta")
            ui.click("#ask-result .text-action")
            wait_for("editar la condición", lambda: ui.visible("#study-dialog[open]"))
            assert ui.read("return !!document.querySelector('#study-dialog input[type=checkbox]:checked')")
            ui.read("document.querySelector('#study-dialog').close()")
            ui.click("#ask-result .primario")
            wait_for("dos manos de pérdida", lambda: len(session.rows()) == 2)
            rows = session.rows()
            print(rows, flush=True)
            assert {r["id"] for r in rows} == {"h1-a2fb405801", "h1-a2fb405802"}
            assert all(r["result"].replace("−", "-") == "-3" for r in rows)
            capture("seleccion")
            ui.click("#hands-body tr:first-child .hand-open")
            wait_for("reproductor", lambda: ui.visible("#btn-action-next"))
            ui.click("#practice-end")
            wait_for("retorno a la biblioteca vacía", lambda: not ui.visible("#practice-bar") and ui.visible("#ask-empty"))
            assert not ui.text("#ask-result")
            (results / "resultado.json").write_text(json.dumps({"queries":records, "rows":rows, "status":"passed"}, ensure_ascii=False, indent=2))
        except Exception:
            capture("fallo")
            raise
        finally:
            driver.stop()

if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
