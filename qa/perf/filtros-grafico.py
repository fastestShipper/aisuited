"""Tiempos de los filtros que leen la repetición (stack en bb, bote mínimo y bote 3bet) en la app real.

Abre el ejecutable en la sesión Xvfb sobre una copia de una biblioteca sintética, como
`volumen-grafico.py`. Para cada caso escribe la frase en la búsqueda del Resumen y mide:

- `conteo_ms`: desde «Buscar» hasta ver cuántas manos coinciden;
- `lista_ms` y `resumen_ms`: desde «Ver manos» hasta ver la lista y los números de la selección;
- `reposo_ms`: hasta que la biblioteca termina todo lo que pidió la ventana;
- `inicio_ms`: al volver a Resumen, hasta que la curva y las cifras de Inicio terminan;
- `clic_vista_ms`: un clic en Estadísticas mientras se cuenta (la ventana responde o no);
- `clic_mano_ms`: un clic en la primera mano en cuanto aparece la lista (el resumen puede seguir en curso);
- `hilo_principal_max_ms`: el mayor hueco entre dos turnos del hilo de la interfaz;
- memoria del proceso de aiSuited (pico) y de WebKit, y CPU usada por aiSuited.

Los filtros de river y de SB de la 0.3.2 sirven de referencia. Con una biblioteca anterior a
`hand_spot`, mide también la pasada por lotes que la llena al abrirla (`recalculo_al_abrir_ms`) y si
el Resumen (`primer_resumen_ms`) y las cifras de Inicio (`cifras_inicio_ms`) llegan antes.
"""
import argparse
import json
import os
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import control
from control import WebKit, wait_for
from e2e import UI

CASOS = [
    ("referencia_river", "Pagué en el river y perdí", {"riverCallLost": True}),
    # Filtro de 0.3.2 que coincide con todas las manos de la base sintética (todas son de SB).
    ("referencia_sb", "Manos desde la SB", {"position": "SB"}),
    ("stack_bb", "Entre 50 y 150 ciegas", {"stackBb": [50, 150]}),
    ("bote_minimo", "Bote mínimo de 5bb", {"potMinBb": 5}),
    ("bote_3bet", "3bet pot", {"threeBetPot": True}),
    ("frase_river_stack_bote", "Pagué el river y perdí con stack de 100bb y bote mínimo de 5bb",
     {"potMinBb": 5, "stackBb": [100, 100], "riverCallLost": True}),
    ("frase_nlhe_stack_bote_sin_3bet", "NLHE con 100 ciegas, bote mínimo de 5bb y sin botes 3bet",
     {"potMinBb": 5, "stackBb": [100, 100], "threeBetPot": False, "game": "NLHE"}),
    ("frase_bb_sin_3bet", "BB 20-40bb sin botes 3bet",
     {"stackBb": [20, 40], "threeBetPot": False, "position": "BB"}),
]

QUIET_MS = 800


def procesos(raiz):
    hijos = {}
    for entrada in Path("/proc").iterdir():
        if not entrada.name.isdigit():
            continue
        try:
            ppid = int((entrada / "stat").read_text().rsplit(")", 1)[1].split()[1])
        except (OSError, IndexError, ValueError):
            continue
        hijos.setdefault(ppid, []).append(int(entrada.name))
    encontrados, pendientes = [], [raiz]
    while pendientes:
        for hijo in hijos.get(pendientes.pop(), []):
            encontrados.append(hijo)
            pendientes.append(hijo)
    return encontrados


def estado(pid):
    try:
        campos = dict(line.split(":", 1) for line in Path(f"/proc/{pid}/status").read_text().splitlines() if ":" in line)
        return {clave: int(campos[clave].split()[0]) // 1024 for clave in ("VmRSS", "VmHWM") if clave in campos}
    except OSError:
        return {}


def cpu_s(pid):
    try:
        campos = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
        return (int(campos[11]) + int(campos[12])) / os.sysconf("SC_CLK_TCK")
    except OSError:
        return 0.0


class Memoria:
    """Muestrea cada 100 ms la memoria residente de aiSuited y de WebKitWebProcess."""

    def __init__(self, app, web):
        self.app, self.web = app, web
        self.pico_app = self.pico_web = 0
        self.activo = True
        self.hilo = threading.Thread(target=self.bucle, daemon=True)

    def bucle(self):
        while self.activo:
            self.pico_app = max(self.pico_app, estado(self.app).get("VmRSS", 0))
            self.pico_web = max(self.pico_web, sum(estado(pid).get("VmRSS", 0) for pid in self.web))
            time.sleep(0.1)

    def __enter__(self):
        for pid in [self.app, *self.web]:
            try:
                Path(f"/proc/{pid}/clear_refs").write_text("5")
            except OSError:
                pass
        self.hilo.start()
        return self

    def __exit__(self, *exc):
        self.activo = False
        self.hilo.join()


def mediana(valores):
    valores = [v for v in valores if v is not None]
    return round(statistics.median(valores)) if valores else None


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("binary", type=Path)
    parser.add_argument("database", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--lite", action="store_true", help="El ejecutable es aiSuited Lite")
    parser.add_argument("--repeticiones", type=int, default=3)
    parser.add_argument("--casos", help="Lista separada por comas; por defecto, todos")
    args = parser.parse_args()
    args.output.mkdir(exist_ok=False, parents=True)
    casos = [c for c in CASOS if not args.casos or c[0] in args.casos.split(",")]
    with sqlite3.connect(f"file:{args.database.resolve()}?mode=ro", uri=True) as db:
        total = db.execute("SELECT COUNT(*) FROM hands").fetchone()[0]
    identificador = "app.aisuited.lite" if args.lite else control.APP_IDENTIFIER
    resultados = {"manos": total, "binario": args.binary.name, "repeticiones": args.repeticiones,
                  "nucleos": os.cpu_count(), "casos": {}}
    salida = args.output / "filtros-grafico.json"

    def guardar():
        salida.write_text(json.dumps(resultados, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    with tempfile.TemporaryDirectory(dir=args.output) as tmp:
        driver = WebKit(args.binary.resolve(), Path(tmp), args.output)
        perfil = Path(driver.env["XDG_DATA_HOME"]) / identificador
        perfil.mkdir()
        # En btrfs la copia comparte los bloques: la biblioteca original no cambia.
        subprocess.run(["cp", "--reflink=auto", str(args.database), str(perfil / "biblioteca.sqlite3")], check=True)
        ui = UI(driver)
        try:
            inicio = time.monotonic()
            driver.start()
            ui.loaded()
            if ui.visible("#tour-dialog[open]"):
                ui.click("#btn-tour-skip")

            def contadas():
                return ui.read("return Number(document.querySelector('#summary-meta').textContent.replace(/[^0-9]/g,''));")

            # Una biblioteca anterior llena `hand_spot` por lotes al abrirse, con su aviso.
            textos = []
            primer = cifras = None

            def cifras_de_inicio():
                return ui.read("return document.querySelector('#kpi-hands b').textContent.trim() !== '—';")

            while True:
                ahora = round((time.monotonic() - inicio) * 1000)
                if primer is None and contadas() == total:
                    primer = ahora
                if cifras is None and cifras_de_inicio():
                    cifras = ahora
                ui.read("window.__recalc = null; invoke('recalc_status').then(s => window.__recalc = s);")
                estado_recalculo = wait_for("estado del recálculo", lambda: ui.read("return window.__recalc;"), timeout=600)
                if ui.visible("#recalc-status") and ui.text("#recalc-text") not in textos:
                    textos.append(ui.text("#recalc-text"))
                    if len(textos) == 1:
                        (args.output / "recalculo.png").write_bytes(driver.screenshot())
                if not estado_recalculo["pending"]:
                    break
                time.sleep(0.25)
            resultados["recalculo_al_abrir_ms"] = round((time.monotonic() - inicio) * 1000)
            resultados["recalculo_avisos"] = textos
            # El Resumen y las cifras de Inicio no esperan a esa pasada: se anotan si llegan antes.
            wait_for("resumen de toda la biblioteca", lambda: contadas() == total, timeout=600)
            resultados["primer_resumen_ms"] = primer or round((time.monotonic() - inicio) * 1000)
            wait_for("cifras de Inicio", cifras_de_inicio, timeout=600)
            resultados["cifras_inicio_ms"] = cifras or round((time.monotonic() - inicio) * 1000)
            app = next(pid for pid in procesos(driver.driver.pid)
                       if Path(f"/proc/{pid}/exe").resolve().name == args.binary.resolve().name)
            web = [pid for pid in procesos(app) if Path(f"/proc/{pid}/comm").read_text().startswith("WebKitWebProces")]
            resultados["memoria_inicial_mb"] = {"aisuited": estado(app).get("VmRSS"),
                                                "webkit": sum(estado(p).get("VmRSS", 0) for p in web)}
            ui.read("""window.__lag = {max: 0, last: performance.now()};
                (function tick() { const now = performance.now();
                    __lag.max = Math.max(__lag.max, now - __lag.last); __lag.last = now; setTimeout(tick, 16); })();""")

            # La curva de Inicio espera a que la biblioteca quede libre: también cuenta.
            def reposo(timeout=900):
                return wait_for("biblioteca en reposo", lambda: ui.read(
                    """const curva = currentView === 'resumen'
                           && byId('home-chart-status').textContent === tr('Preparando la curva…');
                       return backend.pending === 0 && !curva && performance.now() - backend.last > arguments[0]
                           ? backend.last : null;""", QUIET_MS), timeout=timeout)

            def limpiar():
                if ui.read("return Object.keys(study.base).length > 0;"):
                    ui.read("setBase({}); showView('resumen');")
                elif ui.read("return currentView !== 'resumen';"):
                    ui.navigate("resumen")
                reposo()
                wait_for("Resumen sin filtro", lambda: contadas() == total, timeout=900)
                reposo()

            limpiar()
            resultados["reposo_inicial_ms"] = round((time.monotonic() - inicio) * 1000)
            guardar()
            for nombre, frase, esperado in casos:
                filas = []
                for repeticion in range(args.repeticiones):
                    limpiar()
                    entendido = ui.read("return consultaLocal(arguments[0], new Date(), {});", frase)
                    assert entendido == esperado, f"{frase}: {entendido}"
                    cpu0 = cpu_s(app)
                    fila = {}
                    with Memoria(app, web) as memoria:
                        ui.read("""__lag.max = 0; __lag.last = performance.now();
                            const input = byId('ask-input'), result = byId('ask-result');
                            input.value = arguments[0]; input.dispatchEvent(new Event('input', {bubbles: true}));
                            window.__medida = {inicio: performance.now()};
                            new MutationObserver((_, observer) => {
                                const fuerte = result.querySelector('strong');
                                if (!fuerte) return;
                                __medida.conteo = performance.now() - __medida.inicio;
                                __medida.texto = fuerte.textContent;
                                observer.disconnect();
                            }).observe(result, {childList: true, subtree: true});
                            byId('ask-form').requestSubmit();""", frase)
                        # La ventana responde a otro clic mientras la biblioteca cuenta.
                        time.sleep(0.2)
                        clic = time.monotonic()
                        ui.driver.click('nav [data-nav="estadisticas"]')
                        wait_for("vista Estadísticas", lambda: ui.visible('section[data-view="estadisticas"]'))
                        fila["clic_vista_ms"] = round((time.monotonic() - clic) * 1000)
                        fila["conteo_ms"] = round(wait_for("conteo de la frase", lambda: ui.read(
                            "return __medida.conteo;"), timeout=900))
                        fila["coincidencias"] = ui.read("return __medida.texto;")
                        ui.navigate("resumen")
                        reposo()
                        ui.read("""__lag.max = 0; __lag.last = performance.now();
                            const ver = [...byId('ask-result').querySelectorAll('button')]
                                .find(b => b.textContent.trim() === tr('Ver manos'));
                            window.__medida = {inicio: performance.now(), boton: !!ver, informe: study.reportRequest};
                            const filtro = arguments[0];
                            function cuadro() {
                                const ahora = performance.now() - __medida.inicio;
                                const filas = document.querySelectorAll('#hands-body tr').length;
                                if (__medida.lista == null && !state.pageLoading
                                    && (filas || !byId('hands-empty').hidden)) __medida.lista = ahora;
                                if (__medida.resumen == null && study.reportRequest > __medida.informe
                                    && !byId('summary').hasAttribute('aria-busy')) __medida.resumen = ahora;
                                if (__medida.lista == null || __medida.resumen == null) requestAnimationFrame(cuadro);
                            }
                            if (ver) ver.click(); else { setBase(filtro); showView('manos', true); }
                            requestAnimationFrame(cuadro);""", esperado)
                        lista = wait_for("lista filtrada", lambda: ui.read("return __medida.lista;"), timeout=900)
                        fila["lista_ms"] = round(lista)
                        fila["boton_ver_manos"] = ui.read("return __medida.boton;")
                        # Abrir una mano mientras la biblioteca sigue con el resumen.
                        fila["resumen_pendiente_al_ver_la_lista"] = ui.read("return __medida.resumen == null;")
                        mano = ui.read("""const boton = document.querySelector('#hands-body tr:first-child .hand-open');
                            return boton ? boton.closest('tr').dataset.handId : null;""")
                        if mano:
                            clic = time.monotonic()
                            ui.driver.click("#hands-body tr:first-child .hand-open")
                            wait_for("mano abierta en el replayer", lambda: ui.read(
                                "return state.hand?.id === arguments[0] && !state.handLoading;", mano), timeout=900)
                            fila["clic_mano_ms"] = round((time.monotonic() - clic) * 1000)
                        fila["resumen_ms"] = round(wait_for("resumen de la selección", lambda: ui.read(
                            "return __medida.resumen;"), timeout=900))
                        fila["reposo_ms"] = round(reposo() - ui.read("return __medida.inicio;"))
                        fila["hilo_principal_max_ms"] = round(ui.read("return __lag.max;"))
                        ui.read("__medida.inicio = performance.now();")
                        ui.navigate("resumen")
                        # Sin manos en la selección, Inicio no pide nada a la biblioteca.
                        fila["inicio_ms"] = max(0, round(reposo() - ui.read("return __medida.inicio;")))
                        fila["hilo_principal_max_ms"] = max(fila["hilo_principal_max_ms"], round(ui.read("return __lag.max;")))
                    fila["cpu_aisuited_s"] = round(cpu_s(app) - cpu0, 1)
                    fila["memoria_pico_mb"] = {"aisuited": max(memoria.pico_app, estado(app).get("VmHWM", 0)),
                                               "webkit": memoria.pico_web}
                    if repeticion == 0:
                        (args.output / f"{nombre}.png").write_bytes(driver.screenshot())
                    print(nombre, repeticion + 1, json.dumps(fila, ensure_ascii=False), flush=True)
                    filas.append(fila)
                resumen = {clave: mediana(f.get(clave) for f in filas) for clave in (
                    "conteo_ms", "lista_ms", "resumen_ms", "reposo_ms", "inicio_ms", "clic_vista_ms", "clic_mano_ms",
                    "hilo_principal_max_ms")}
                resumen["memoria_pico_mb"] = max(f["memoria_pico_mb"]["aisuited"] for f in filas)
                resumen["webkit_pico_mb"] = max(f["memoria_pico_mb"]["webkit"] for f in filas)
                resumen["cpu_aisuited_s"] = statistics.median(f["cpu_aisuited_s"] for f in filas)
                resultados["casos"][nombre] = {"frase": frase, "filtro": esperado, "coincidencias": filas[0]["coincidencias"],
                                               "mediana": resumen, "repeticiones": filas}
                guardar()
            print(json.dumps({k: v["mediana"] for k, v in resultados["casos"].items()}, ensure_ascii=False), flush=True)
        except Exception:
            try:
                (args.output / "estado-al-fallar.txt").write_text(ui.read("return document.body.innerText.slice(0,9000)"))
                (args.output / "fallo.png").write_bytes(driver.screenshot())
            except Exception:
                pass
            raise
        finally:
            driver.stop()


if __name__ == "__main__":
    main()
