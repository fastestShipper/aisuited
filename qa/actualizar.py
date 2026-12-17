#!/usr/bin/env python3
"""Comprueba que actualizar aiSuited no le borra la configuración al jugador.

Se corre en tres pasos, con la actualización y una reinstalación, hecha como la haría el jugador
(install.sh, el AppImage nuevo, el .deb o el .rpm, o el instalador de Windows encima del viejo):

    actualizar.py llenar    --binary VIEJO --perfil CARPETA --results CARPETA [--lite]
    …instalar la versión nueva…
    actualizar.py ensenar   --binary NUEVO --perfil CARPETA --results CARPETA --version VERSION [--lite]
    …reinstalar la versión nueva sobre la misma carpeta de datos…
    actualizar.py comprobar --binary NUEVO --perfil CARPETA --results CARPETA --version VERSION [--lite]

`llenar` abre la versión instalada, importa las cuatro manos sintéticas con el selector del sistema y
llena lo que el jugador puede configurar: idioma, un tema propio activo, filtros propios («Mis filtros»),
un escenario, una stat propia, el orden de «Mis números», un segundo perfil, una decisión marcada con su
etiqueta y su nota, una frase enseñada (solo en su perfil), las copias de seguridad (en Windows, también
una en una carpeta elegida, que queda recordada) y el «Ahora no» del aviso de versión.
Guarda una foto de todo en antes.json.

`ensenar` abre la versión nueva, compara su foto con antes.json, abre los escenarios de antes en el
armado con clics y guarda uno nuevo tocando la mesa y las jugadas, como el jugador. Deja ensenado.json.

`comprobar` abre la versión nueva reinstalada con el mismo perfil, saca la misma foto (despues.json) y la
compara campo por campo con ensenado.json. Además comprueba la frase enseñada, que el escenario armado con
clics vuelve igual al abrirlo, que la versión nueva muestra su número y que respeta el «Ahora no» guardado
antes de actualizar (AISUITED_PRUEBA_HOY simula la fecha). Deja resultado.json.

En Linux, --perfil es el HOME de prueba (con sus carpetas XDG dentro); hace falta una pantalla privada
(xvfb-run) y WebKitWebDriver. En Windows se usan las carpetas reales de AppData del usuario que corre la
prueba, las mismas que usa el instalador: corre en un usuario o un runner desechable.
"""

import argparse
import json
import os
import subprocess
import sys
import time
import uuid
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import control  # noqa: E402
from control import WebKit, WebView2, wait_for  # noqa: E402

NORMAL, LITE = control.APP_IDENTIFIER, "app.aisuited.lite"
CLAVE_AHORA_NO = "aiSuited.avisoVersion.callarHasta"
# «Ahora no» guardado antes de actualizar: calla el aviso hasta esa fecha.
AHORA_NO_HASTA = "2030-01-08"
POLITICA = r"SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"


class LinuxPerfil(WebKit):
    """WebKit de control.py, pero con un HOME de prueba que se conserva entre aperturas."""

    def __init__(self, binary, profile, results, extra_env=None):
        if not os.environ.get("DISPLAY"):
            raise RuntimeError("Linux requiere una pantalla privada. Ejecuta con xvfb-run -a.")
        self.binary = binary
        self.args = []
        self.port = control.free_port()
        self.session = None
        self.driver = None
        self.env = dict(os.environ, **entorno_linux(profile), GDK_BACKEND="x11", TAURI_WEBVIEW_AUTOMATION="true")
        self.env.update(extra_env or {})
        self.log = results / "webdriver.log"
        self.drop_log = results / "arrastre-gtk.log"


def entorno_linux(profile):
    """HOME y carpetas XDG de prueba: las mismas para install.sh y para la app."""
    env = {"HOME": str(profile)}
    for key, folder in (("XDG_DATA_HOME", "datos"), ("XDG_CONFIG_HOME", "config"),
                        ("XDG_CACHE_HOME", "cache"), ("XDG_STATE_HOME", "estado")):
        directory = profile / folder
        directory.mkdir(parents=True, exist_ok=True)
        env[key] = str(directory)
    return env


class WindowsReal(WebView2):
    """WebView2 con la carpeta de datos real de la app (la del instalador), no una de prueba."""

    def __init__(self, binary, results, extra_env=None):
        self.binary = binary
        self.webview_profile = None
        self.log = results / "webview2.log"
        self.app = None
        self.cdp = None
        self.port = None
        self.debug_host = None
        self.policy = None
        self.extra_env = extra_env or {}

    def start(self):
        import ctypes
        import winreg

        self.port = port = control.free_port()
        argumentos = f"--remote-debugging-port={port} --remote-debugging-address=127.0.0.1"
        env = dict(os.environ, **self.extra_env)
        env.pop("WEBVIEW2_USER_DATA_FOLDER", None)
        if ctypes.windll.shell32.IsUserAnAdmin():
            # WebView2 de un proceso elevado solo acepta el puerto por la política de HKLM.
            key = winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE, POLITICA, 0, winreg.KEY_SET_VALUE | winreg.KEY_WOW64_64KEY)
            with key:
                winreg.SetValueEx(key, self.binary.name, 0, winreg.REG_SZ, argumentos)
            self.policy = self.binary.name
        else:
            env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = argumentos
        with self.log.open("ab") as output:
            self.app = subprocess.Popen([str(self.binary)], env=env, stdout=output, stderr=subprocess.STDOUT)
        from http.client import HTTPConnection

        def page():
            if self.app.poll() is not None:
                raise RuntimeError(f"aiSuited salió con código {self.app.returncode}")
            for host in ("127.0.0.1", "::1"):
                connection = HTTPConnection(host, port, timeout=0.4)
                try:
                    connection.request("GET", "/json/list")
                    response = connection.getresponse()
                    if response.status != 200:
                        continue
                    targets = json.loads(response.read(256 * 1024))
                except (OSError, ValueError):
                    continue
                finally:
                    connection.close()
                for target in targets if isinstance(targets, list) else []:
                    endpoint = self._packaged_target(target) if isinstance(target, dict) else None
                    if endpoint:
                        return host, endpoint
            return None

        self.debug_host, endpoint = wait_for("WebView2 de aiSuited", page, timeout=60)
        self.cdp = control.DevTools(port, endpoint, host=self.debug_host)

    def stop(self):
        try:
            if self.app and self.app.poll() is None:
                control.close_windows_app(self.app.pid)
                try:
                    self.app.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    self.app.kill()
        except Exception:
            if self.app and self.app.poll() is None:
                self.app.kill()
        finally:
            if self.cdp:
                self.cdp.close()
                self.cdp = None
            if self.policy:
                import winreg

                with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, POLITICA, 0, winreg.KEY_SET_VALUE | winreg.KEY_WOW64_64KEY) as key:
                    winreg.DeleteValue(key, self.policy)
                self.policy = None


def carpetas_de_datos(identifier, profile):
    if sys.platform == "win32":
        return [control.windows_roaming_data() / identifier, Path(os.environ["LOCALAPPDATA"]) / identifier]
    return [profile / "datos" / identifier]


def driver_para(binary, profile, results, extra_env=None):
    if sys.platform == "win32":
        return WindowsReal(binary, results, extra_env)
    return LinuxPerfil(binary, profile, results, extra_env)


def leer(driver, script, *args):
    return driver.evaluate(script, *args)


def esperar_js(driver, cuerpo, timeout=40):
    """Corre código asíncrono en la página y espera su resultado (también con CDP, que no espera promesas)."""
    token = uuid.uuid4().hex
    leer(driver, f"""window.__qa = window.__qa || {{}}; window.__qa[{json.dumps(token)}] = null;
        (async () => {{ {cuerpo} }})().then(
          v => window.__qa[{json.dumps(token)}] = {{ok: true, v: JSON.stringify(v ?? null)}},
          e => window.__qa[{json.dumps(token)}] = {{ok: false, e: String(e?.message || e)}});""")
    resultado = wait_for("respuesta de la página", lambda: leer(driver, f"return window.__qa[{json.dumps(token)}];"), timeout)
    if not resultado["ok"]:
        raise RuntimeError(resultado["e"])
    return json.loads(resultado["v"])


def abrir(driver):
    driver.start()
    wait_for("interfaz de aiSuited", lambda: leer(driver, """return document.readyState === 'complete'
        && !!window.__TAURI__?.core?.invoke && typeof study !== 'undefined' ? location.href : null;"""), 60)
    # Las preferencias se aplican después del primer pintado.
    time.sleep(2.5)
    leer(driver, "for (const d of document.querySelectorAll('dialog[open]')) d.close();")


def captura(driver, results, nombre):
    try:
        (results / f"{nombre}.png").write_bytes(driver.screenshot())
        return f"{nombre}.png"
    except Exception as error:  # una captura que falla no cambia el resultado
        return f"sin captura: {error}"


def elegir_carpeta(driver, carpeta, titulo):
    """Selector de carpetas de Windows (selector-win.ps1)."""
    return driver._powershell("selector-win.ps1", "-HistoryPath", str(carpeta), "-TitlePrefix", titulo, "-Mode", "carpeta")


def elegir_archivo(driver, archivo):
    return driver.choose_file(archivo)


LLENAR_JS = r"""
// Los mismos caminos que los botones de la app: installRule guarda el filtro propio, el escenario y la
// stat (y la stat entra en «Mis números»); choosePalette activa el tema propio.
const filtro = {schema: "aiSuited.study-rule/v1", kind: "filter", name: "QA · BTN 3bet con AKs", author: "QA",
  filter: {position: "BTN", streetActions: {preflop: "r"}, startingHand: "AKs"}};
const escenario = {name: "QA · Escenario: pagué el river y perdí", filter: {riverCallLost: true}};
const stat = {schema: "aiSuited.study-rule/v1", kind: "stat", name: "QA · Check-raise flop desde BB",
  description: "De las veces que pasé el flop en BB, cuántas subí después.",
  base: {position: "BB", streetActions: {flop: "x"}}, event: {streetActions: {flop: "xr"}}};
await installRule(filtro);
await installRule(typeof escenarioPortable === "function" ? escenarioPortable(escenario)
  : {schema: "aiSuited.study-rule/v1", kind: "filter", ...escenario});
await installRule(stat);
// «Mis números» en otro orden: la stat propia primero y el resto al revés.
const propia = study.rules.find(r => r.name === stat.name).id;
study.metricIds = [propia, ...study.metricIds.filter(x => x !== propia).reverse()];
const hex = () => [...crypto.getRandomValues(new Uint8Array(12))].map(b => b.toString(16).padStart(2, "0")).join("");
const paleta = {id: "custom-" + hex(), ...checkedPalette({schema: "aiSuited.palette/v1", name: "QA · Tema propio", author: "QA",
  license: "CC0-1.0", version: "1", colors: {background: "#10151c", foreground: "#e8eef6", accent: "#ff8a3d"}})};
palettes.push(paleta);
// aiSuited Lite tiene una sola interfaz (Ultra Light): guarda la paleta, pero no la muestra.
if (window.aisuitedEdicion?.lite) { activePalette = paleta.id; } else { await choosePalette(paleta.id); }
await saveStudyPreferences();
localStorage.setItem(%CLAVE%, %HASTA%);
return {reglas: study.rules.filter(r => !r.carpeta).map(r => r.name), misNumeros: study.metricIds.length, paleta: paleta.id};
"""

MARCAR_JS = r"""
const manos = await invoke("list_hands", {riverCallLost: false, offset: 0, limit: 20});
if (manos.length < 4) throw new Error("Se esperaban 4 manos y hay " + manos.length);
const mano = manos[0].id;
await invoke("save_mark", {id: mano, step: 2});
await invoke("update_review", {id: mano, step: 2, label: "QA etiqueta", note: "QA nota: revisar el call del river", status: "later"});
return mano;
"""

PERFIL_JS = r"""
const antes = await invoke("player_profiles");
const actual = antes.find(p => p.selected);
const otro = await invoke("select_player_profile", {id: null, name: "QA segundo perfil"});
await invoke("select_player_profile", {id: actual.id, name: null});
return {actual: actual.id, otro};
"""

# La frase enseñada en la versión anterior: se guarda solo en el perfil activo.
ATAJO_JS = r"""
if ((await vocabulario('personales')).propias.length) throw Error('Perfil con atajos previos');
const filtro = {position: 'BB', streetActions: {turn: 'xr'}};
const item = await vocabulario('guardar_frase', {frase: %FRASE%, filtro});
const perfiles = await invoke('player_profiles');
const actual = perfiles.find(p => p.selected), otro = perfiles.find(p => !p.selected);
await invoke('select_player_profile', {id: otro.id, name: null});
try {
    if ((await vocabulario('personales')).propias.length) throw Error('Atajo en otro perfil');
} finally {
    await invoke('select_player_profile', {id: actual.id, name: null});
}
return item;
"""

# El armado con clics, como el jugador: abre los escenarios de antes y guarda uno nuevo tocando la mesa.
CONSTRUCTOR_JS = r"""
const dialogo = document.querySelector('#study-dialog');
const esperar = async (que, f) => {
  for (let i = 0; i < 100; i++) { const v = f(); if (v) return v; await new Promise(r => setTimeout(r, 100)); }
  throw Error('No aparece: ' + que);
};
const previos = [];
for (const r of study.rules.filter(r => !r.carpeta && r.kind === 'filter')) {
  abrirConstructor({filter: r.filter, name: r.name});
  const raiz = await esperar('armado de ' + r.name, () => dialogo.open && dialogo.querySelector('.escenario-clics'));
  previos.push({nombre: r.name, filtro: r.filter, vuelta: filtroEscenario(escenarioDeFiltro(r.filter)),
    frase: raiz.querySelector('.ec-frase')?.textContent || ''});
  dialogo.close();
}
const cuantas = study.rules.filter(r => !r.carpeta).length;
document.querySelector('#ask-builder').click();
const raiz = await esperar('armado con clics', () => dialogo.open && dialogo.querySelector('.escenario-clics'));
const tocar = async (que, f) => (await esperar(que, f)).click();
const asiento = pos => [...raiz.querySelectorAll('.ec-asiento')].find(b => b.querySelector('.ec-pos')?.firstChild?.textContent === pos);
const jugada = f => raiz.querySelector('[data-foco="preflop:' + f + '"]');
await tocar('asiento CO', () => asiento('CO'));
await tocar('abre', () => jugada('h:open'));
await tocar('asiento BTN', () => asiento('BTN'));
await tocar('3bet', () => jugada('h:open r:3bet'));
await tocar('paga', () => jugada('h:open r:3bet h:call'));
const frase = raiz.querySelector('.ec-frase').textContent;
await tocar('Guardar escenario', () => [...raiz.querySelectorAll('button')].find(b => b.textContent === tr('Guardar escenario') && !b.disabled));
await esperar('escenario guardado', () => study.rules.filter(r => !r.carpeta).length === cuantas + 1);
const nuevo = study.rules.filter(r => !r.carpeta).at(-1);
if (dialogo.open) dialogo.close();
return {previos, nombre: nuevo.name, filtro: nuevo.filter, frase};
"""

ESCENARIO_JS = r"""
const r = study.rules.find(r => !r.carpeta && r.name === %NOMBRE%);
if (!r) return null;
const dialogo = document.querySelector('#study-dialog');
abrirConstructor({filter: r.filter, name: r.name});
const abre = dialogo.open && Boolean(dialogo.querySelector('.escenario-clics'));
const frase = dialogo.querySelector('.ec-frase')?.textContent || '';
if (dialogo.open) dialogo.close();
return {nombre: r.name, filtro: r.filter, vuelta: filtroEscenario(escenarioDeFiltro(r.filter)), abre, frase};
"""

FOTO_JS = r"""
const ls = {};
for (let i = 0; i < localStorage.length; i++) {
  const k = localStorage.key(i);
  // El modo de vidrio se mide en cada equipo y caduca solo: no es configuración del jugador.
  if (!k.startsWith("aiSuited.vidrio")) ls[k] = localStorage.getItem(k);
}
const quieto = async (nombre, f) => { try { return await f(); } catch (e) { return "error: " + (e?.message || e); } };
return {
  localStorage: ls,
  perfiles: await quieto("perfiles", () => invoke("player_profiles")),
  preferencias: await quieto("preferencias", () => invoke("get_preferences")),
  marcas: await quieto("marcas", () => invoke("review_marks", {offset: 0, limit: 50})),
  manos: await quieto("manos", async () => (await invoke("list_hands", {riverCallLost: false, offset: 0, limit: 500})).map(h => h.id).sort()),
  copias: await quieto("copias", () => invoke("backup_status")),
  // Las frases enseñadas, por frase: un campo nuevo de la versión nueva no es una pérdida.
  atajos: await quieto("atajos", async () => Object.fromEntries((await vocabulario("personales")).propias.map(p => [p.frase, p]))),
  interfaz: {
    idioma: document.documentElement.lang,
    tema: document.documentElement.dataset.theme,
    paleta: document.documentElement.dataset.palette || null,
    reglas: study.rules.filter(r => !r.carpeta).map(r => r.name).sort(),
    misNumeros: [...study.metricIds],
  },
};
"""


def archivos(carpetas):
    """Archivos del jugador en las carpetas de datos (sin temporales ni cachés del motor web)."""
    vistos = []
    for raiz in carpetas:
        if not raiz.exists():
            continue
        for ruta in raiz.rglob("*"):
            rel = ruta.relative_to(raiz.parent).as_posix()
            # Los archivos del motor web (WebView2, WebKit) cambian solos; su localStorage se compara aparte.
            if not ruta.is_file() or any(p in rel for p in ("-wal", "-shm", "-journal", "/EBWebView", "/WebKitCache",
                                                             "/CacheStorage", "/mediakeys", "/storage/", "/hsts", ".lock")):
                continue
            vistos.append(rel)
    return sorted(vistos)


def llenar(binary, profile, results, lite, muestras):
    identifier = LITE if lite else NORMAL
    driver = driver_para(binary, profile, results)
    pasos = {}
    try:
        abrir(driver)
        pasos["version"] = leer(driver, "return document.querySelector('#side-version')?.textContent || null;")
        # Cada edición abre su propia biblioteca: con el HOME compartido, Lite no ve las manos de aiSuited.
        pasos["manosAlAbrir"] = esperar_js(driver, "return (await invoke('list_hands', {riverCallLost: false, offset: 0, limit: 20})).length;")
        driver.evaluate("document.querySelector('#btn-import').click();")
        elegir_archivo(driver, muestras / "sesión de prueba.txt")
        wait_for("las cuatro manos importadas", lambda: esperar_js(driver, "return (await invoke('list_hands', {riverCallLost: false, offset: 0, limit: 20})).length;") >= 4, 60)
        pasos["marca"] = esperar_js(driver, MARCAR_JS)
        pasos["perfiles"] = esperar_js(driver, PERFIL_JS)
        if sys.platform == "win32":
            # Copia en una carpeta elegida: la carpeta queda recordada en la biblioteca (backup_status).
            copias = Path(os.environ["USERPROFILE"]) / "copias-de-aisuited"
            copias.mkdir(parents=True, exist_ok=True)
            try:
                leer(driver, "window.__copia = null; invoke('library_backup').then(v => window.__copia = {ok: v}, e => window.__copia = {e: String(e)});")
                elegir_carpeta(driver, copias, "Guardar una copia")
                pasos["copia"] = wait_for("copia de la biblioteca", lambda: leer(driver, "return window.__copia;"), 30)
            except Exception as error:
                pasos["copia"] = f"no se pudo guardar la copia: {error}"
        else:
            # El selector de carpetas de GTK solo se maneja con accesibilidad (biblioteca-grafica-linux.py);
            # en Linux cuentan las copias automáticas de la biblioteca, que también se comparan.
            pasos["copia"] = "en Linux solo las copias automáticas"
        pasos["llenado"] = esperar_js(driver, LLENAR_JS.replace("%CLAVE%", json.dumps(CLAVE_AHORA_NO)).replace("%HASTA%", json.dumps(AHORA_NO_HASTA)))
        frase = "Mi trampa favorita" + (" ligera" if lite else "")
        guardada = esperar_js(driver, ATAJO_JS.replace("%FRASE%", json.dumps(frase)))
        (results / "frase.json").write_text(json.dumps(guardada, ensure_ascii=False, indent=2), encoding="utf-8")
        pasos["atajo"] = guardada
        # El idioma con el selector de la Ayuda: guarda y recarga la interfaz.
        leer(driver, """const el = document.querySelector('#locale'); el.value = 'en';
            el.dispatchEvent(new Event('change', {bubbles: true}));""")
        wait_for("interfaz en inglés", lambda: leer(driver, "return document.readyState === 'complete' && document.documentElement.lang === 'en' && typeof study !== 'undefined';"), 30)
        time.sleep(2)
    finally:
        driver.stop()
    # La foto se saca como la ve el jugador: con la app recién abierta.
    driver = driver_para(binary, profile, results)
    try:
        abrir(driver)
        foto = esperar_js(driver, FOTO_JS)
        pasos["captura"] = captura(driver, results, "antes")
    finally:
        driver.stop()
    foto["archivos"] = archivos(carpetas_de_datos(identifier, profile))
    (results / "antes.json").write_text(json.dumps(foto, ensure_ascii=False, indent=2), encoding="utf-8")
    (results / "llenar.json").write_text(json.dumps(pasos, ensure_ascii=False, indent=2), encoding="utf-8")
    faltan = [k for k, v in {
        "manos": len(foto["manos"]) >= 4 if isinstance(foto["manos"], list) else False,
        "marca con nota": "QA nota" in json.dumps(foto["marcas"], ensure_ascii=False),
        "segundo perfil": "QA segundo perfil" in json.dumps(foto["perfiles"], ensure_ascii=False),
        "idioma inglés": foto["interfaz"]["idioma"] == "en",
        "tema propio": (json.loads(foto["localStorage"].get(next(k for k in foto["localStorage"] if k.endswith("aiSuited.tracker.preferences.v1")), "{}"))
                        .get("appearance", {}).get("active", "") or "").startswith("custom-")
                       and (lite or foto["interfaz"]["paleta"] == "custom"),
        "reglas propias": sum(n.startswith("QA · ") for n in foto["interfaz"]["reglas"]) == 3,
        "frase enseñada": isinstance(foto["atajos"], dict) and list(foto["atajos"]) == ["Mi trampa favorita" + (" ligera" if lite else "")],
        "Ahora no": foto["localStorage"].get(CLAVE_AHORA_NO) == AHORA_NO_HASTA,
        "biblioteca propia de la edición": pasos.get("manosAlAbrir") == 0,
        "copia automática": bool((foto["copias"] or {}).get("lastFile")) if isinstance(foto["copias"], dict) else False,
        "copia en una carpeta elegida": sys.platform != "win32" or bool((foto["copias"] or {}).get("destination")),
    }.items() if not v]
    print(json.dumps({"llenado": not faltan, "faltan": faltan, "copia": pasos.get("copia")}, ensure_ascii=False))
    return not faltan


def diferencias(a, b, ruta=""):
    if isinstance(a, dict) and isinstance(b, dict):
        out = []
        for k in sorted(set(a) | set(b)):
            if k not in b:
                out.append(f"{ruta}/{k}: se perdió")
            elif k not in a:
                continue  # lo nuevo de la versión nueva no es una pérdida
            else:
                out += diferencias(a[k], b[k], f"{ruta}/{k}")
        return out
    if isinstance(a, list) and isinstance(b, list) and ruta.endswith("/archivos"):
        return [f"{ruta}: falta {x}" for x in a if x not in b]
    return [] if a == b else [f"{ruta}: {json.dumps(a, ensure_ascii=False)[:160]} → {json.dumps(b, ensure_ascii=False)[:160]}"]


def canonico(v):
    return json.dumps(v, ensure_ascii=False, sort_keys=True)


def ensenar(binary, profile, results, lite, version):
    """Tras actualizar: nada se perdió, los escenarios de antes abren en el armado con clics y se guarda uno nuevo."""
    identifier = LITE if lite else NORMAL
    driver = driver_para(binary, profile, results)
    try:
        abrir(driver)
        antes = json.loads((results / "antes.json").read_text(encoding="utf-8"))
        despues = esperar_js(driver, FOTO_JS)
        cambios = diferencias({k: v for k, v in antes.items() if k != "archivos"}, despues)
        if cambios or esperar_js(driver, "return (await invoke('acerca_de')).version;") != version:
            raise RuntimeError(f"Actualización inicial incorrecta: {cambios}")
        armado = esperar_js(driver, CONSTRUCTOR_JS)
        (results / "escenario.json").write_text(json.dumps(armado, ensure_ascii=False, indent=2), encoding="utf-8")
        captura(driver, results, "ensenado")
    finally:
        driver.stop()
    distintos = [p["nombre"] for p in armado["previos"] if canonico(p["vuelta"]) != canonico(p["filtro"])]
    filtro = armado["filtro"]
    if (distintos or len(armado["previos"]) != 2 or filtro.get("position") != "CO"
            or "vs3bet:btn" not in filtro.get("details", [])):
        raise RuntimeError(f"Armado con clics incorrecto: escenarios que cambian {distintos}, guardado {filtro}")
    # La foto que se compara después de reinstalar, con la app recién abierta.
    driver = driver_para(binary, profile, results)
    try:
        abrir(driver)
        foto = esperar_js(driver, FOTO_JS)
    finally:
        driver.stop()
    foto["archivos"] = archivos(carpetas_de_datos(identifier, profile))
    if armado["nombre"] not in foto["interfaz"]["reglas"]:
        raise RuntimeError("El escenario armado con clics no quedó guardado")
    (results / "ensenado.json").write_text(json.dumps(foto, ensure_ascii=False, indent=2), encoding="utf-8")
    print("Configuración intacta tras actualizar. Escenario armado con clics:", armado["nombre"], canonico(filtro))
    return True


def comprobar(binary, profile, results, lite, version):
    identifier = LITE if lite else NORMAL
    # Lo de la versión anterior ya se comparó en `ensenar`: aquí, todo lo de antes de reinstalar.
    antes = json.loads((results / "ensenado.json").read_text(encoding="utf-8"))
    armado = json.loads((results / "escenario.json").read_text(encoding="utf-8"))
    resultado = {"binario": str(binary), "edicion": "lite" if lite else "aisuited"}
    driver = driver_para(binary, profile, results)
    try:
        abrir(driver)
        despues = esperar_js(driver, FOTO_JS)
        acerca = esperar_js(driver, "return await invoke('acerca_de');")
        guardada = json.loads((results / "frase.json").read_text(encoding="utf-8"))
        atajos = esperar_js(driver, """
            await abrirAtajos();
            const lista = (await vocabulario('personales')).propias;
            const frase = %FRASE%;
            const visible = Array.from(document.querySelectorAll('.phrase-panel strong')).some(el => el.textContent === frase);
            document.querySelector('#study-dialog').close();
            return {lista, visible, prueba: await vocabulario('probar_frase', {frase})};
        """.replace("%FRASE%", json.dumps(guardada["frase"])))
        resultado["frase"] = atajos
        resultado["escenario"] = esperar_js(driver, ESCENARIO_JS.replace("%NOMBRE%", json.dumps(armado["nombre"])))
        resultado["acerca"] = acerca
        resultado["pie"] = leer(driver, "return document.querySelector('#side-version')?.textContent || null;")
        resultado["captura"] = captura(driver, results, "despues")
    finally:
        driver.stop()
    despues["archivos"] = archivos(carpetas_de_datos(identifier, profile))
    (results / "despues.json").write_text(json.dumps(despues, ensure_ascii=False, indent=2), encoding="utf-8")
    perdidas = diferencias(antes, despues)
    if (not atajos["visible"] or atajos["lista"] != [dict(guardada, conflicto=False)]
            or atajos["prueba"].get("origen") != "propio" or atajos["prueba"].get("filtro") != guardada["filtro"]):
        perdidas.append("Atajo ausente o modificado después de reinstalar")
    escenario = resultado["escenario"]
    if (not escenario or not escenario["abre"] or canonico(escenario["filtro"]) != canonico(armado["filtro"])
            or canonico(escenario["vuelta"]) != canonico(armado["filtro"])):
        perdidas.append("Escenario armado con clics ausente, cambiado o que no vuelve igual al abrirlo")
    resultado["perdidas"] = perdidas
    resultado["cifras"] = {
        "manos": len(despues["manos"]) if isinstance(despues["manos"], list) else despues["manos"],
        "reglasPropias": len(despues["interfaz"]["reglas"]),
        "misNumeros": len(despues["interfaz"]["misNumeros"]),
        "clavesLocales": len(despues["localStorage"]),
        "archivosAntes": len(antes["archivos"]), "archivosDespues": len(despues["archivos"]),
    }
    ok = not perdidas and acerca.get("version") == version and resultado["pie"] == f"Version {version}"
    # El «Ahora no» guardado antes de actualizar se respeta: con «hoy» 3 días antes de su fin, no avisa;
    # el día en que termina, avisa. Solo si la versión nueva tiene fecha (se compiló desde git).
    if acerca.get("fecha"):
        avisos = {}
        for hoy in ("2030-01-05", AHORA_NO_HASTA):
            d = driver_para(binary, profile, results, {"AISUITED_PRUEBA_HOY": hoy})
            try:
                abrir(d)
                wait_for("acerca_de", lambda: leer(d, "return !document.querySelector('#side-version').hidden;"), 20)
                avisos[hoy] = leer(d, "const a = document.querySelector('#aviso-version'); return a.hidden ? null : a.innerText;")
                if avisos[hoy]:
                    resultado["capturaAviso"] = captura(d, results, f"aviso-{hoy}")
            finally:
                d.stop()
        resultado["avisos"] = avisos
        ok = ok and avisos["2030-01-05"] is None and bool(avisos[AHORA_NO_HASTA])
    resultado["ok"] = ok
    (results / "resultado.json").write_text(json.dumps(resultado, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({k: resultado[k] for k in ("ok", "perdidas", "cifras", "pie", "frase", "escenario")} | {"avisos": resultado.get("avisos")}, ensure_ascii=False))
    return ok


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("paso", choices=["llenar", "ensenar", "comprobar"])
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--perfil", type=Path, help="HOME de prueba (Linux)")
    parser.add_argument("--results", type=Path, required=True)
    parser.add_argument("--lite", action="store_true")
    parser.add_argument("--muestras", type=Path, help="Carpeta con «sesión de prueba.txt» (por defecto se genera)")
    parser.add_argument("--version", help="Versión que debe mostrar la app nueva (comprobar)")
    o = parser.parse_args()
    if sys.platform != "win32" and not o.perfil:
        parser.error("En Linux indica --perfil")
    profile = o.perfil.resolve() if o.perfil else None
    if profile:
        profile.mkdir(parents=True, exist_ok=True)
    results = o.results.resolve()
    results.mkdir(parents=True, exist_ok=True)
    if o.paso == "llenar":
        muestras = o.muestras or results / "muestras"
        if not (muestras / "sesión de prueba.txt").exists():
            subprocess.run([sys.executable, "-B", str(HERE / "generar.py"), str(muestras)], check=True)
        ok = llenar(o.binary.resolve(), profile, results, o.lite, muestras.resolve())
    else:
        if not o.version:
            parser.error(f"{o.paso} necesita --version")
        paso = ensenar if o.paso == "ensenar" else comprobar
        ok = paso(o.binary.resolve(), profile, results, o.lite, o.version)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
