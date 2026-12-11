"""Tiempos de pantalla del tracker real con una biblioteca de prueba de un millón de manos."""
import argparse
import json
import math
import subprocess
import shutil
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from control import WebKit, wait_for
from e2e import UI


def percentile95(values):
    return sorted(values)[math.ceil(.95 * len(values)) - 1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary",type=Path)
    parser.add_argument("database",type=Path)
    parser.add_argument("output",type=Path)
    parser.add_argument("--sin-reposo", action="store_true",help="Omite la medición de cinco minutos de reposo")
    args=parser.parse_args()
    args.output.mkdir(exist_ok=False,parents=True)
    with tempfile.TemporaryDirectory(dir=args.output) as tmp:
        driver=WebKit(args.binary.resolve(),Path(tmp),args.output)
        profile=Path(driver.env["XDG_DATA_HOME"]) / "app.aisuited.solo.hito1"
        profile.mkdir()
        shutil.copyfile(args.database,profile/"biblioteca.sqlite3")
        ui=UI(driver)
        try:
            start=time.monotonic()
            driver.start()
            ui.loaded()
            if ui.visible("#tour-dialog[open]"):
                ui.click("#btn-tour-skip")
            def count():
                return ui.read("""return Number(document.querySelector('#summary-meta').textContent.replace(/[^0-9]/g,''));""")
            wait_for("resumen de un millón de manos",lambda:count()==1_000_000,timeout=120)
            first=(time.monotonic()-start)*1000
            print("Resumen visible", round(first), "ms",flush=True)
            wait_for("curva dibujada para el millón de manos",lambda:ui.visible("#home-chart")
                     and ui.read("return !!document.querySelector('#home-chart svg, #home-chart canvas');"),timeout=120)
            graph=(time.monotonic()-start)*1000
            ui.navigate("manos")
            wait_for("primera página visible", lambda: ui.visible("#hands-body tr .hand-open"))
            ui.read("window.originalPage=[...document.querySelectorAll('#hands-body tr')].map(row=>row.dataset.handId).join(',');")
            filters, actions=[],[]
            # This checkbox narrows the hands list; the report above keeps its own scope.
            for i in range(10):
                ui.read("""const start=performance.now(), f=document.querySelector('#filter-river-lost');
                    window.volumeListTime=null;
                    f.click();
                    function frame() {
                        const cells=[...document.querySelectorAll('#hands-body .hand-result')];
                        const losses=cells.every(c=>c.textContent.includes('-'));
                        const ids=[...document.querySelectorAll('#hands-body tr')].map(row=>row.dataset.handId).join(',');
                        if(cells.length && !state.pageLoading && state.page.riverCallLost===f.checked && (f.checked?losses:ids===window.originalPage))
                            window.volumeListTime=performance.now()-start;
                        else requestAnimationFrame(frame);
                    }
                    requestAnimationFrame(frame);""")
                filters.append(wait_for("página filtrada en pantalla",lambda:ui.read(
                    "return window.volumeListTime;"),timeout=120))
            ui.click("#hands-body tr:first-child .hand-open")
            wait_for("primera acción visible",lambda:ui.text("#action-status"))
            for i in range(20):
                ui.read("""const control=document.querySelector(arguments[0]), status=document.querySelector('#action-status');
                    const old=status.dataset.step, start=performance.now();window.replayTime=null;control.click();
                    function frame(){if(status.dataset.step!==old)window.replayTime=performance.now()-start;
                        else requestAnimationFrame(frame);}
                    requestAnimationFrame(frame);""","#btn-action-next" if i%2==0 else "#btn-action-prev")
                actions.append(wait_for("acción pintada",lambda:ui.read("return window.replayTime;")))
            driver.stop()
            start=time.monotonic()
            driver.start()
            ui.loaded()
            wait_for("resumen al reabrir el mismo perfil",lambda:count()==1_000_000,timeout=120)
            reopened=(time.monotonic()-start)*1000
            results={"manos":1_000_000,"primer_resumen_ms":first,"primera_curva_ms":graph,"reapertura_ms":reopened,"filtros":len(filters),
                     "filtro_lista_ms_p95":percentile95(filters),
                     "acciones":len(actions),"accion_replay_ms_p95":percentile95(actions)}
            (args.output/"volumen-grafico.json").write_text(json.dumps(results,indent=2)+"\n")
            print(json.dumps(results),flush=True)
        except Exception:
            (args.output/"estado-al-fallar.txt").write_text(ui.read("return document.body.innerText.slice(0,9000)"))
            raise
        finally:
            driver.stop()
        if not args.sin_reposo:
            subprocess.run([sys.executable, "-B", str(Path(__file__).with_name("reposo.py")),
                            str(args.binary.resolve()), "--output", str((args.output/"reposo-millon.json").resolve())],
                           env=driver.env, check=True)


if __name__=="__main__":
    main()
