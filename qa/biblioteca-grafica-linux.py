"""Prueba de carpetas, copia, restauración y CSV en una biblioteca Linux desechable."""
import argparse
import csv
import json
import subprocess
from pathlib import Path
import re
import tempfile
import time

from control import WebKit, wait_for, xdotool
from e2e import Report, Session, UI
from generar import history


def choose(title, path):
    def window():
        match = xdotool("search", "--onlyvisible", "--name", "^" + re.escape(title) + "$")
        return match.stdout.strip().splitlines()[-1] if match.returncode == 0 else None

    wid = wait_for("selector de " + title, window)
    xdotool("windowfocus", "--sync", wid).check_returncode()
    time.sleep(.4)
    if path.is_dir():
        import pyatspi
        def visible_named(name):
            desktop = pyatspi.Registry.getDesktop(0)
            def visit(node):
                try:
                    if node.name == name and node.getState().contains(pyatspi.STATE_SHOWING):
                        bounds = node.queryComponent().getExtents(pyatspi.DESKTOP_COORDS)
                        if bounds.width > 0 and bounds.height > 0:
                            return (bounds.x + bounds.width // 2, bounds.y + bounds.height // 2)
                    for child in node:
                        result = visit(child)
                        if result:
                            return result
                except (NotImplementedError, RuntimeError, AttributeError):
                    pass
                return None
            return visit(desktop)
        def select_visible(name):
            x,y=wait_for("elemento GTK " + name,lambda:visible_named(name))
            xdotool("mousemove",str(x),str(y),"click","1").check_returncode()
        select_visible("QA-" + path.parent.name)
        select_visible(path.name)
        select_visible("Open")
        wait_for("confirmación de la carpeta seleccionada",lambda:window() is None)
        return
    xdotool("key", "--clearmodifiers", "ctrl+l").check_returncode()
    time.sleep(.3)
    xdotool("key", "--clearmodifiers", "ctrl+a").check_returncode()
    xdotool("type", "--clearmodifiers", "--delay", "2", str(path)).check_returncode()
    time.sleep(.4)
    for _ in range(2):
        if window() is None:
            break
        xdotool("key", "--clearmodifiers", "Return").check_returncode()
        time.sleep(.5)
        if window() is not None:
            geom = xdotool("getwindowgeometry", "--shell", wid).stdout.splitlines()
            dims = dict(line.split("=",1) for line in geom if "=" in line)
            xdotool("mousemove", "--window", wid, str(int(dims["WIDTH"])-45),str(int(dims["HEIGHT"])-24),"click","1").check_returncode()
            time.sleep(.5)
    wait_for("cierre del selector de " + title, lambda: window() is None)


def run(binary, output):
    output.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory(dir=output) as tmp:
        root = Path(tmp).resolve()
        source, copies = root / "fuente" / "historiales", root / "destino" / "copias"
        source.mkdir(parents=True)
        copies.mkdir(parents=True)
        (source / "primera.txt").write_text(history(11, False, True))
        driver = WebKit(binary.resolve(), root, output)
        bookmarks = Path(driver.env["XDG_CONFIG_HOME"]) / "gtk-3.0" / "bookmarks"
        bookmarks.parent.mkdir(exist_ok=True)
        bookmarks.write_text("".join(p.parent.as_uri()+" QA-"+p.parent.name+"\n" for p in (source,copies)))
        suite = Session(UI(driver), Report(output, binary), source)
        ui = suite.ui
        try:
            suite.open()
            suite.skip_tour()
            ui.click("#btn-library-tools")
            ui.click("#source-add")
            choose("Elegir carpeta de historiales terminados", source)
            wait_for("fuente autorizada", lambda: str(source) in ui.text("#source-list"))
            ui.click("#backup")
            choose("Guardar una copia de la biblioteca", copies)
            wait_for("copia de una mano", lambda: "1 manos" in ui.text("#tools-status") or "1 mano" in ui.text("#tools-status"))
            backup = next(copies.glob("*manual*.sqlite3"))
            (source / "segunda.txt").write_text(history(12, True, False))
            driver.stop()
            suite.open()
            ui.navigate("manos")
            wait_for("segunda mano importada al reabrir", lambda: len(suite.rows()) == 2)
            ui.click("#btn-library-tools")
            ui.click("#restore")
            ui.click('#restore-confirm button[value="choose"]')
            choose("Restaurar una copia de aiSuited", backup)
            wait_for("vuelta al resumen tras restaurar", lambda: ui.visible('section[data-view="resumen"]')
                     and not ui.visible("#tools-dialog[open]"))
            ui.navigate("manos")
            wait_for("restauración de la copia de una mano", lambda: len(suite.rows()) == 1)
            ui.click("#btn-library-tools")
            wait_for("carpetas de la biblioteca restaurada", lambda: ui.visible("#source-add:enabled"))
            assert str(source) not in ui.text("#source-list")
            ui.click("#tools-dialog form[method=dialog] button")
            ui.click("#btn-csv")
            target = root / "manos.csv"
            choose("Exportar las manos de la selección", target)
            wait_for("CSV seleccionado", lambda: target.is_file())
            with target.open(newline="") as stream:
                exported = list(csv.DictReader(stream))
            assert len(exported) == 1 and exported[0]["game"] == "NLHE" and float(exported[0]["result"]) == 3
            details = {"status":"passed","manosAlGuardar":1,"manosAlReabrir":2,"manosTrasRestaurar":1,
                       "carpetasReautorizables":True,"filasCSV":len(exported)}
            (output / "biblioteca.json").write_text(json.dumps(details,indent=2)+"\n")
            print(json.dumps(details),flush=True)
        except Exception:
            subprocess.run(["import","-window","root",str(output/"selector.png")],check=False)
            (output/"error.txt").write_text(ui.read("return document.body.innerText"))
            raise
        finally:
            driver.stop()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("results", type=Path)
    args=parser.parse_args()
    run(args.binary,args.results)
