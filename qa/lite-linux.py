"""Recorridos de aiSuited Lite compilada en Linux, con manos sintéticas y en una sesión Xvfb.

    dbus-run-session -- xvfb-run -a python3 -B qa/lite-linux.py target/release/aisuited-lite RESULTADOS

Corre sobre el ejecutable de Lite el recorrido general (`e2e.py --lite`), la búsqueda por frases
(`busqueda.py`), Escenarios (`escenarios.py`) y Compartir mano (`historias.py`), con la sesión de
Lite: Inkpaper al abrir y sin conmutador de tema. Añade dos pasos propios de esta edición:

- `serie`: una mano larga en Mesa se reparte en varias imágenes y «Guardar» las deja numeradas en
  una carpeta elegida con el selector nativo de GTK;
- `identidad`: Lite usa su identificador y su propia carpeta de datos (no la de aiSuited), el título
  de la ventana es «aiSuited Lite», la interfaz Ultra Light sigue fija aunque el perfil pida otro
  tema, y su conector se registra como `aisuited-lite`.

Cada paso deja capturas y un `resultado.json` en su carpeta; `lite.json` resume todo.
"""
import json
import re
import subprocess
import sys
import tempfile
import time
import traceback
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import control
import e2e
from control import WebKit, wait_for, xdotool
from e2e import UI, Report, Session

LITE = "app.aisuited.lite"
REGULAR = control.APP_IDENTIFIER


class LiteSession(Session):
    def __init__(self, ui, report, samples, lite=True):
        super().__init__(ui, report, samples, True)


def ready(ui):
    return ui.read("return !document.querySelector('#spot-save')?.disabled"
                   " && !!document.querySelector('.spot-preview canvas:not([hidden])')")


def serie(binary, results):
    results.mkdir()
    hand = json.loads((HERE / "fixtures" / "replayer-montos.json").read_text())["manos"][0]
    with tempfile.TemporaryDirectory(dir=results) as temp:
        driver = WebKit(binary, Path(temp), results)
        ui = UI(driver)
        session = LiteSession(ui, Report(results, binary), None)

        def pick(selector, index):
            ui.read("const s=document.querySelector(arguments[0]);s.selectedIndex=arguments[1];"
                    "s.dispatchEvent(new Event('change'))", selector, index)
            wait_for("imagen lista", lambda: ready(ui))

        try:
            session.open()
            session.skip_tour()
            ui.read("state.hand=arguments[0]; state.step=15; openSpot();", hand)
            wait_for("panel", lambda: ready(ui))
            ui.click("#spot-table")
            wait_for("diseño Mesa", lambda: ready(ui))
            pick("#spot-decision", 3)
            pick("#spot-format", 1)
            pick("#spot-unit", 1)
            pages = ui.text(".spot-pager output")
            total = int(pages.split("/")[-1])
            assert ui.visible(".spot-pager") and total > 1, pages
            (results / "panel-serie.png").write_bytes(driver.screenshot())
            # El selector de GTK abre en «Recientes»: se elige con el ratón la carpeta «A-serie»,
            # la primera de la carpeta personal del perfil temporal (como en la entrega de diseños).
            destination = Path(temp) / "A-serie"
            destination.mkdir()
            ui.click("#spot-save")

            def chooser():
                for window in xdotool("search", "--onlyvisible", "--name", ".").stdout.splitlines():
                    title = xdotool("getwindowname", window).stdout.strip()
                    if title and not title.startswith("aiSuited") and "WebKit" not in title:
                        return window
                return None

            def shot(name):
                (results / name).write_bytes(
                    subprocess.check_output(["import", "-window", "root", "png:-"], timeout=8))

            dialog = wait_for("selector de carpeta", chooser, 10)
            xdotool("windowmove", dialog, "25", "25").check_returncode()
            xdotool("windowfocus", "--sync", dialog).check_returncode()
            time.sleep(0.5)
            geometry = dict(line.split("=", 1) for line in
                            xdotool("getwindowgeometry", "--shell", dialog).stdout.split())
            width, height = int(geometry["WIDTH"]), int(geometry["HEIGHT"])
            xdotool("mousemove", "--window", dialog, "65", "58", "click", "1")
            time.sleep(1)
            shot("selector-carpeta-personal.png")
            xdotool("mousemove", "--window", dialog, "300", "84", "click", "1")  # primera fila
            time.sleep(0.5)
            shot("selector-a-serie.png")
            xdotool("mousemove", "--window", dialog, str(width - 52), str(height - 23), "click", "1")
            time.sleep(0.6)
            if dialog in xdotool("search", "--onlyvisible", "--name", ".").stdout.splitlines():
                xdotool("key", "alt+o")
            wait_for("serie guardada", lambda: "guardadas" in ui.text("#study-dialog-status"), 10)
            files = sorted(Path(temp).rglob("aiSuited-*/aiSuited-*.png"))
            assert files and all(f.parent.parent == destination for f in files), files
            names = [f.name for f in files]
            assert names == [f"aiSuited-{i:03}.png" for i in range(1, total + 1)], names
            for f in files:
                head = f.read_bytes()[:24]
                assert head[16:24] == (1080).to_bytes(4, "big") * 2, f
            (results / "guardada.png").write_bytes(driver.screenshot())
            detail = {"paginas": pages, "archivos": names, "carpeta": files[0].parent.name}
            (results / "resultado.json").write_text(json.dumps({"status": "passed", **detail}, ensure_ascii=False, indent=2))
            return detail
        except Exception:
            (results / "fallo.png").write_bytes(driver.screenshot())
            raise
        finally:
            driver.stop()
            time.sleep(0.6)


def identidad(binary, results):
    results.mkdir()
    with tempfile.TemporaryDirectory(dir=results) as temp:
        driver = WebKit(binary, Path(temp), results)
        ui = UI(driver)
        session = LiteSession(ui, Report(results, binary), None)
        data = Path(driver.env["XDG_DATA_HOME"])
        fixed = """const r = document.documentElement;
            return [r.dataset.edicion, r.dataset.theme, r.dataset.vidrio, r.dataset.movimiento];"""
        try:
            session.open()
            session.skip_tour()
            state = ui.read("""return {title: document.title, edicion: window.aisuitedEdicion,
                theme: document.documentElement.dataset.theme, vidrio: document.documentElement.dataset.vidrio,
                movimiento: document.documentElement.dataset.movimiento,
                conmutador: getComputedStyle(document.querySelector('#theme-switch')).display};""")
            assert state == {"title": "aiSuited Lite", "edicion": {"lite": True, "nombre": "aiSuited Lite"},
                             "theme": "inkpaper", "vidrio": "solido", "movimiento": "quieto", "conmutador": "none"}, state
            window = wait_for("ventana «aiSuited Lite»", lambda: xdotool(
                "search", "--onlyvisible", "--name", "^aiSuited Lite$").stdout.strip())
            # Aunque se pida el tema regular, Lite se queda en Ultra Light (también al reabrir).
            ui.read("setTheme('grafito');")
            assert ui.read(fixed) == ["lite", "inkpaper", "solido", "quieto"]
            (results / "ultra-light.png").write_bytes(driver.screenshot())
            # Lite guarda sus perfiles y su biblioteca en su carpeta, nunca en la de aiSuited.
            folders = sorted(p.name for p in data.iterdir())
            databases = sorted(str(p.relative_to(data)) for p in data.rglob("*.sqlite3"))
            assert LITE in folders and REGULAR not in folders, folders
            assert databases and all(d.startswith(LITE + "/") for d in databases), databases
            driver.stop()
            session.open()
            wait_for("interfaz cargada", lambda: ui.visible("#ask-input"))
            again = ui.read(fixed)
            assert again == ["lite", "inkpaper", "solido", "quieto"], again
            (results / "reabierta.png").write_bytes(driver.screenshot())
            config = subprocess.run([str(binary), "mcp", "config"], capture_output=True, text=True, timeout=60,
                                    env=driver.env)
            names = set(re.findall(r"mcp add (?:--scope user )?(\S+)", config.stdout))
            assert config.returncode == 0 and names == {"aisuited-lite"}, (names, config.stderr[-600:])
            (results / "mcp-config.txt").write_text(config.stdout)
            detail = {"estado": state, "ventana": window, "carpetas": folders, "bases": databases,
                      "reabrir": again, "conector": sorted(names)}
            (results / "resultado.json").write_text(json.dumps({"status": "passed", **detail}, ensure_ascii=False, indent=2))
            return detail
        except Exception:
            (results / "fallo.png").write_bytes(driver.screenshot())
            raise
        finally:
            driver.stop()
            time.sleep(0.6)


def main():
    binary, results = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    results.mkdir(parents=True, exist_ok=False)
    control.APP_IDENTIFIER = LITE
    e2e.Session = LiteSession
    import busqueda
    import escenarios
    import historias
    for module in (busqueda, escenarios, historias):
        module.Session = LiteSession
    steps = {
        "general": lambda folder: subprocess.run(
            [sys.executable, "-B", str(HERE / "e2e.py"), "--binary", str(binary), "--results", str(folder), "--lite"],
            check=True),
        "busqueda": lambda folder: busqueda.run(binary, folder),
        "escenarios": lambda folder: escenarios.run(binary, folder),
        "compartir_mano": lambda folder: historias.run(binary, folder),
        "serie": lambda folder: serie(binary, folder),
        "identidad": lambda folder: identidad(binary, folder),
    }
    only = sys.argv[3].split(",") if len(sys.argv) > 3 else list(steps)
    summary = {}
    for name in only:
        began = time.monotonic()
        try:
            detail = steps[name](results / name)
            summary[name] = {"status": "passed", "segundos": round(time.monotonic() - began, 1)}
            if isinstance(detail, dict):
                summary[name]["detalle"] = detail
        except Exception as error:
            summary[name] = {"status": "failed", "segundos": round(time.monotonic() - began, 1),
                             "error": f"{type(error).__name__}: {error}"[:900]}
            traceback.print_exc()
        print(name, summary[name]["status"], flush=True)
        (results / "lite.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n")
    return 0 if all(s["status"] == "passed" for s in summary.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
