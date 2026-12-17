#!/usr/bin/env python3
"""Prueba la primera sesión de estudio de aiSuited con las cuatro manos sintéticas incluidas."""

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path

sys.dont_write_bytecode = True
import control
from control import WebKit, WebView2, wait_for

LITE_IDENTIFIER = "app.aisuited.lite"
from ui_tandas import verify_workspace


HERE = Path(__file__).resolve().parent


def check(condition, description):
    if not condition:
        raise AssertionError(description)



ALL_HANDS = [("NLHE", -3), ("PLO4", -3), ("NLHE", 3), ("PLO4", 3)]
FLOP_BOARD = ["2c", "3d", "5s"]
TURN_BOARD = [*FLOP_BOARD, "Th"]
RIVER_BOARD = [*TURN_BOARD, "Kc"]


class Report:
    def __init__(self, directory, binary):
        self.directory = directory
        self.data = {
            "platform": sys.platform,
            "binary": binary.name,
            "startedAt": datetime.now(timezone.utc).isoformat(),
            "fixture": "4 manos sintéticas de PokerStars",
            "status": "running",
            "steps": [],
            "timingScope": "Los tiempos de automatización incluyen el controlador, la interacción y el sondeo.",
        }
        self.flush()

    def flush(self):
        draft = self.directory / "resultado.tmp"
        draft.write_text(json.dumps(self.data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        draft.replace(self.directory / "resultado.json")

    def stage(self, key, action):
        began = time.monotonic()
        try:
            detail = action()
        except Exception as error:
            self.data["steps"].append({
                "name": key, "status": "failed", "seconds": round(time.monotonic() - began, 2),
                "error": f"{type(error).__name__}: {error}",
            })
            self.flush()
            print(f"FALLA {key} · {error}", flush=True)
            raise
        self.data["steps"].append({
            "name": key, "status": "passed", "seconds": round(time.monotonic() - began, 2), "detail": detail,
        })
        self.flush()
        print(f"OK    {key} · {detail}", flush=True)

    def screenshot(self, driver, name):
        filename = f"{name}.png"
        (self.directory / filename).write_bytes(driver.screenshot())
        return filename

    def diagnostic(self, driver, error):
        self.data["error"] = f"{type(error).__name__}: {error}"
        for label, action in (
            ("screenAtFailure", lambda: self.screenshot(driver, "fallo")),
            ("uiAtFailure", lambda: driver.evaluate("return document.body.innerText.slice(0, 2500);")),
        ):
            try:
                self.data[label] = action()
            except Exception as diagnostic_error:
                self.data[label] = str(diagnostic_error)[:300]


class UI:
    def __init__(self, driver):
        self.driver = driver

    def read(self, script, *args):
        return self.driver.evaluate(script, *args)

    def visible(self, selector):
        return self.read(
            """const element = document.querySelector(arguments[0]);
               return !!element && element.getClientRects().length > 0
                 && getComputedStyle(element).visibility !== 'hidden';""",
            selector,
        )

    def text(self, selector):
        return self.read("return document.querySelector(arguments[0])?.innerText.trim() || '';", selector)

    def click(self, selector):
        wait_for(f"control visible y habilitado {selector}", lambda: self.read(
            """const node = document.querySelector(arguments[0]);
               return !!node && node.getClientRects().length > 0 && !node.disabled
                 && node.getAttribute('aria-disabled') !== 'true'
                 && getComputedStyle(node).visibility !== 'hidden';""",
            selector,
        ))
        self.driver.click(selector)

    def navigate(self, view):
        self.click(f'nav [data-nav="{view}"]')
        wait_for(f"vista {view}", lambda: self.visible(f'section[data-view="{view}"]'))

    def loaded(self):
        href = wait_for("interfaz empaquetada de Tauri", lambda: self.read(
            """return document.readyState === 'complete' && !!window.__TAURI__?.core?.invoke
                 && (location.protocol === 'tauri:' || location.hostname === 'tauri.localhost')
                 ? location.href : null;"""
        ))
        return href

    def reloaded(self, condition, marker, *args):
        """Verdadero cuando ya cargó un documento nuevo (sin `marker`) y se cumple `condition`,
        que recibe `args` como arguments[0], arguments[1]..."""
        try:
            return self.read(
                f"""if (window[arguments[arguments.length - 1]] || document.readyState !== 'complete') return false;
                    {condition}""",
                *args, marker,
            )
        except (RuntimeError, OSError):
            # Mientras navega, el contexto del documento anterior ya no existe.
            return False

    def import_file(self, path):
        self.click("#btn-import")
        return self.driver.choose_file(path)



class Session:
    def __init__(self, ui, report, samples, lite=False):
        self.lite = lite
        self.ui = ui
        self.report = report
        self.samples = samples
        self.graphite = None
        self.paper = None
        self.saved = None
        self.original_rows = None

    def png(self, name):
        return self.report.screenshot(self.ui.driver, name)

    def open(self):
        began = time.monotonic()
        self.ui.driver.start()
        href = self.ui.loaded()
        return {
            "url": href,
            "automationMs": elapsed_ms(began),
            "navigationDomContentLoadedMs": self.ui.read(
                """const ms = performance.getEntriesByType('navigation')[0]?.domContentLoadedEventEnd;
                   return ms > 0 ? Math.round(ms) : null;"""
            ),
        }

    def skip_tour(self):
        wait_for("tour inicial", lambda: self.ui.visible("#tour-dialog[open]"))
        self.ui.click("#btn-tour-skip")
        wait_for("cierre del tour", lambda: not self.ui.visible("#tour-dialog[open]"))
        wait_for("biblioteca vacía", lambda: self.ui.visible(".primer-inicio") and not self.rows())
        # El recorrido histórico comprueba textos españoles en ambos sistemas.
        if self.ui.read("return document.documentElement.lang") != "es":
            self.ui.click("#btn-help")
            self.ui.read("""window.__qaAntesDelIdioma = true;
                           const el = document.querySelector('#locale'); el.value='es';
                           el.dispatchEvent(new Event('change', {bubbles:true}));""")
            # El idioma recarga la página al guardarse. La página vieja ya dice lang="es" antes de
            # recargar: se espera al documento nuevo, cargado, para no actuar sobre la que se va
            # (un clic en «Importar» ahí deja el diálogo nativo huérfano al recargar).
            wait_for("interfaz en español", lambda: self.ui.reloaded(
                "return document.documentElement.lang === 'es';", "__qaAntesDelIdioma"))
            # Al cambiar el idioma la ayuda puede cerrarse sola entre la lectura y el clic:
            # se cierra solo si sigue abierta y se espera a que quede cerrada.
            def help_closed():
                if not self.ui.visible("#help-dialog[open]"):
                    return True
                try:
                    self.ui.driver.click("#btn-help-close")
                except (AssertionError, RuntimeError):
                    # WebKitWebDriver responde «element not interactable» si la ayuda ya se está cerrando.
                    pass
                return not self.ui.visible("#help-dialog[open]")

            wait_for("ayuda cerrada", help_closed)
        self.graphite = self.theme_state()
        if self.lite:
            check(self.graphite["theme"] == "inkpaper", f"aiSuited Lite debe abrir en Ultra Light: {self.graphite}")
            return {"theme": self.graphite, "screenshot": self.png("01-lite-vacio")}
        check(self.graphite["theme"] == "grafito", f"El perfil nuevo debe abrir en Grafito: {self.graphite}")
        return {"theme": self.graphite, "screenshot": self.png("01-grafito-vacio")}

    def rows(self):
        return self.ui.read(
            """return [...document.querySelectorAll('#hands-body tr')]
                 .filter(node => node.getClientRects().length)
                 .map(node => ({
                   id: node.dataset.handId,
                   label: node.querySelector('.hand-open').innerText.trim(),
                   result: node.querySelector('.hand-result').innerText.trim()
                 }));"""
        )

    def expected_rows(self, expected):
        actual = self.rows()
        if len(actual) != len(expected) or len({row["id"] for row in actual}) != len(expected):
            return None
        for row, (game, net) in zip(actual, expected):
            result = row["result"].replace("−", "-").replace("–", "-").replace(",", ".")
            if not re.fullmatch(r"[+-]?\d+(?:\.\d+)?", result) or float(result) != net:
                return None
            if not row["label"].startswith(game + " · "):
                return None
        return actual

    def import_counts(self, extension, added, duplicates, skipped):
        began = time.monotonic()
        dialog = self.ui.import_file(self.samples / f"sesión de prueba.{extension}")
        return {
            "nativeDialog": dialog,
            "fileType": extension,
            **self.confirm_import(added, duplicates, skipped, began),
        }

    def confirm_import(self, added, duplicates, skipped, began):
        expected = {"Importadas": added, "Duplicadas": duplicates, "Omitidas": skipped}

        def matching_status():
            text = self.ui.text("#import-status")
            displayed = {
                label: int(number)
                for label, number in re.findall(r"(Importadas|Duplicadas|Omitidas):\s*(\d+)", text)
            }
            return text if displayed == expected else None

        actual = wait_for(f"aviso de importación con contadores {added}, {duplicates}, {skipped}", matching_status)
        return {
            "reportedCounts": {"added": added, "duplicates": duplicates, "skipped": skipped},
            "status": actual,
            "automationMs": elapsed_ms(began),
        }

    def personal_stats(self):
        self.ui.navigate("estadisticas")
        vpip = "#stat-grid .stat-card:first-child"
        wait_for("VPIP 4/4", lambda: self.ui.text(vpip + " .stat-value") == "100 %"
                 and "4 casos" in self.ui.text(vpip) and "4 oportunidades" in self.ui.text(vpip))
        groups = wait_for("reportes NLHE y PLO4", lambda: self.ui.read(
            """const rows=[...document.querySelectorAll('#groups-body tr')].map(r=>r.innerText);
               return rows.length===2 && rows.some(s=>s.includes('PLO4')) && rows.some(s=>s.includes('NLHE')) ? rows : null;"""))
        self.ui.click(vpip + " .stat-detail button")
        wait_for("manos del VPIP", lambda: self.ui.visible("#study-selection") and len(self.rows()) == 4)
        self.ui.click("#clear-study")
        wait_for("selección borrada", lambda: not self.ui.visible("#study-selection"))
        self.ui.navigate("resumen")
        check(self.ui.text("#period-value") == "Todo el historial", "El período inicial debe incluir todas las manos")
        self.ui.click("#period-picker summary")
        self.ui.read("""const start=document.querySelector('#date-from');start.value='2020-01-01';
                        start.dispatchEvent(new Event('change',{bubbles:true}));""")
        wait_for("período acotado",lambda:"2020" in self.ui.text("#period-value"))
        self.ui.click("#clear-study")
        wait_for("período completo",lambda:self.ui.text("#period-value")=="Todo el historial")
        self.ui.click("#period-picker summary")
        wait_for("curva personal visible", lambda: self.ui.visible("#home-chart"))
        return {"vpip":"4/4","groups":groups,"screenshot":self.png("resumen-cuatro-manos")}

    def curve_and_notes(self):
        self.ui.navigate("resumen")
        self.ui.click("#home-curve-open")
        wait_for("curva en la unidad de la sesión", lambda: "USD" in self.ui.text("#curve-dialog p[role=status]"))
        self.ui.click("#curve-dialog > button:last-child")
        wait_for("tramo de la curva",lambda: self.ui.visible("#study-selection") and len(self.rows())==4)
        self.ui.click("#clear-study")
        self.ui.click("#hands-body tr:first-child .hand-open")
        self.ui.click("#btn-action-next")
        self.ui.click("#review-edit")
        wait_for("editor de decisión",lambda:self.ui.visible("#marks-dialog input"))
        self.ui.read("""document.querySelector('#marks-dialog input').value='Revisión QA';
                     document.querySelector('#marks-dialog textarea').value='Volver a la acción';""")
        self.ui.click("#marks-dialog button[type=submit]")
        wait_for("nota guardada",lambda:"Volver a la acción" in self.ui.text("#marks-dialog"))
        self.ui.click("#marks-dialog li button:first-of-type")
        wait_for("regreso a la acción",lambda:not self.ui.visible("#marks-dialog[open]"))
        return {"unit":"USD", "handsInRange":4, "decision":"Revisión QA"}

    def reading(self):
        self.ui.navigate("estadisticas")
        self.ui.click("#stat-grid .stat-card:first-child > button")
        wait_for("definición VPIP offline", lambda: self.ui.text("#lecturas h3") == "VPIP")
        self.ui.click("#lecturas nav button:nth-child(2)")
        wait_for("ejemplos fijos", lambda: self.ui.visible("#lecturas .lectura-lista button"))
        self.ui.click("#lecturas .lectura-lista button")
        wait_for("ejemplo pot odds", lambda: "25" in self.ui.text("#lecturas .lectura-cuerpo"))
        self.ui.click("#lecturas header button")
        return {"term":"VPIP", "potOdds":"25 %"}

    def import_txt(self):
        result = self.import_counts("txt", 4, 0, 0)
        self.ui.navigate("manos")
        self.original_rows = wait_for(
            "cuatro manos con modalidad y resultado correctos",
            lambda: self.expected_rows(ALL_HANDS),
        )
        result["rows"] = self.original_rows
        result["screenshot"] = self.png("02-importacion-txt")
        return result

    def filter_lost(self):
        self.ui.navigate("manos")
        self.ui.click("#filter-river-lost")
        rows = wait_for("dos pagos perdidos, uno por modalidad", lambda: self.expected_rows(ALL_HANDS[:2]))
        return {"rows": rows, "screenshot": self.png("03-pagos-perdidos")}

    def replay_state(self):
        return self.ui.read(
            """const read = selector => document.querySelector(selector)?.innerText.trim() || '';
               const suits = {'♠':'s', '♦':'d', '♥':'h', '♣':'c'};
               const cards = selector => [...document.querySelectorAll(selector)]
                 .filter(node => node.getClientRects().length && getComputedStyle(node).visibility !== 'hidden')
                 .map(node => {
                   const rank = (node.querySelector('.rank')?.innerText || '').trim().replace(/^10$/, 'T');
                   const suit = (node.querySelector('.suit')?.innerText || '').trim();
                   return rank.toUpperCase() + (suits[suit] || suit);
                 });
               const action = read('#action-status');
               if (!action) return null;
               const meta = read('#hand-meta');
               return {
                 game: meta.match(/NLHE|PLO4/i)?.[0]?.toUpperCase() || meta,
                 handId: document.querySelector('#hand-meta')?.dataset.handId || null,
                 stepIndex: Number(document.querySelector('#action-status').dataset.step),
                 street: document.querySelector('#action-status').dataset.street,
                 position: meta.match(/Acci[oó]n\\s+(\\d+)\\s+de\\s+(\\d+)/i)?.slice(1).map(Number) || null,
                 hero: cards('#seats .is-hero .playing-card'),
                 board: cards('#board .playing-card'),
                 action: action,
                 pot: read('#pot')
               };"""
        )

    def expect_replay(self, game, cards, board, street=None):
        def matches():
            state = self.replay_state()
            if state and game in state["game"] and sorted(state["hero"]) == sorted(cards) and state["board"] == board:
                if street is None or street.casefold() == state["street"]:
                    return state
            return None

        return wait_for(f"replay {game}, {street or 'estado inicial'}, cartas {cards}, mesa {board}", matches)

    def replay_nlhe(self):
        began = time.monotonic()
        self.ui.click("#btn-replay-selection")
        hero = ["As", "Ad"]
        self.expect_replay("NLHE", hero, [], "preflop")
        def first_action():
            state = self.replay_state()
            return state if state and state["stepIndex"] == 0 and state["game"] == "NLHE" and sorted(state["hero"]) == sorted(hero) else None
        initial = wait_for("inicio de la selección en la primera acción", first_action)
        first_replay_ms = elapsed_ms(began)
        self.ui.click("#btn-action-next")
        next_state = self.changed_replay(initial, "cambio de acción dentro del preflop")
        check(next_state["board"] == [], f"Mesa prematura en preflop: {next_state}")
        check(
            initial["position"] and next_state["position"]
            and next_state["position"][0] == initial["position"][0] + 1
            and next_state["stepIndex"] == initial["stepIndex"] + 1,
            f"El control debe avanzar una acción: {initial} → {next_state}",
        )
        self.ui.click("#btn-action-prev")
        wait_for("volver a la primera acción", lambda: self.replay_state() == initial)

        self.ui.click("#btn-street-next")
        flop = self.expect_replay("NLHE", hero, FLOP_BOARD, "flop")
        self.ui.click("#btn-street-next")
        self.expect_replay("NLHE", hero, TURN_BOARD, "turn")
        self.ui.click("#btn-street-next")
        river = self.expect_replay("NLHE", hero, RIVER_BOARD, "river")
        screenshot = self.png("04-replay-nlhe-river")
        return {
            "firstReplayAutomationMs": first_replay_ms,
            "initial": initial, "next": next_state, "flop": flop, "river": river,
            "screenshot": screenshot,
        }

    def changed_replay(self, previous, description):
        def changed():
            current = self.replay_state()
            return current if current and current != previous else None

        return wait_for(description, changed)

    def replay_plo4_and_mark(self):
        self.ui.click("#btn-hand-next")
        hero = ["As", "Ad", "9h", "8h"]
        self.expect_replay("PLO4", hero, [], "preflop")
        self.ui.click("#btn-street-next")
        self.expect_replay("PLO4", hero, FLOP_BOARD, "flop")
        self.ui.click("#btn-street-next")
        self.expect_replay("PLO4", hero, TURN_BOARD, "turn")
        self.ui.click("#btn-street-next")
        river = self.expect_replay("PLO4", hero, RIVER_BOARD, "river")
        self.ui.click("#btn-action-next")
        self.saved = self.changed_replay(river, "una acción posterior en el river")
        check(
            self.saved["handId"] and self.saved["position"] and self.saved["board"] == RIVER_BOARD,
            f"La marca debe quedar en una acción identificable de la mano perdida: {self.saved}",
        )
        self.ui.click("#btn-mark")
        wait_for("confirmación visible de la marca", lambda: self.ui.visible('#btn-mark[aria-pressed="true"]'))
        return {"markedState": self.saved, "screenshot": self.png("05-replay-plo4-marca")}

    def theme_state(self):
        return self.ui.read(
            """const root = document.documentElement;
               const body = getComputedStyle(document.body);
               const surfaces = [document.body, root, document.querySelector('#app-header')];
               const background = surfaces.map(node => getComputedStyle(node).backgroundColor)
                 .find(color => color !== 'rgba(0, 0, 0, 0)' && color !== 'transparent') || body.backgroundColor;
               return {theme: root.dataset.theme, background, text: body.color};"""
        )

    def choose_theme(self, css_state):
        self.ui.click(f'label:has(#theme-{css_state})')
        previous = None

        def stable():
            nonlocal previous
            current = self.theme_state()
            if current["theme"] == css_state and current == previous:
                return current
            previous = current
            return None

        return wait_for(f"tema estable {css_state}", stable)

    def lite_edition(self):
        # aiSuited Lite: Inkpaper fijo, cristal sólido, sin movimiento y sin conmutador de tema.
        state = self.ui.read(
            """const r = document.documentElement;
               return {edicion: r.dataset.edicion, theme: r.dataset.theme, vidrio: r.dataset.vidrio,
                       movimiento: r.dataset.movimiento, marca: document.querySelector('#app-title').textContent.trim()
                         + ' ' + (document.querySelector('.marca-edicion')?.textContent.trim() || ''),
                       conmutador: getComputedStyle(document.querySelector('#theme-switch')).display};"""
        )
        expected = {"edicion": "lite", "theme": "inkpaper", "vidrio": "solido", "movimiento": "quieto",
                    "marca": "aiSuited Lite", "conmutador": "none"}
        check(state == expected, f"aiSuited Lite debe fijar la interfaz Ultra Light: {state}")
        self.paper = self.theme_state()
        return {"edicion": state, "theme": self.paper, "screenshot": self.png("06-lite-ultra-light")}

    def light_theme(self):
        self.paper = self.choose_theme("inkpaper")
        check(self.graphite["background"] != self.paper["background"], "El tema debe cambiar el fondo visible")
        return {"theme": self.paper, "screenshot": self.png("06-ultra-light-inkpaper")}

    def restart(self):
        self.ui.driver.stop()
        opened = self.open()
        wait_for(
            "botón Seguir revisando tras reiniciar",
            lambda: self.ui.visible("#btn-continue:enabled"),
        )
        check(not self.ui.visible("#tour-dialog[open]"), "La app debe recordar que se saltó el tour")
        check(self.theme_state() == self.paper, "Ultra Light Inkpaper no se conservó al reiniciar")
        self.ui.click("#btn-continue")
        current = wait_for("replay exactamente en la mano y acción marcadas", lambda: (
            self.replay_state() if self.replay_state() == self.saved else None
        ))
        return {"reopened": opened, "restoredState": current, "screenshot": self.png("07-marca-recuperada")}

    def restore_theme(self):
        regular = self.choose_theme("grafito")
        check(regular == self.graphite, "Regular Grafito debe recuperar el aspecto inicial")
        return {"theme": regular, "screenshot": self.png("08-regular-grafito")}

    def import_zip(self):
        result = self.import_counts("zip", 0, 4, 0)
        self.ui.navigate("manos")
        if self.ui.read("return document.querySelector('#filter-river-lost').checked;"):
            self.ui.click("#filter-river-lost")
        result["rows"] = self.unchanged_rows("reimportar el ZIP")
        result["screenshot"] = self.png("09-zip-duplicado")
        return result


    def unchanged_rows(self, after):
        def same_rows():
            current = self.rows()
            return current if current == self.original_rows else None

        return wait_for(f"mismos cuatro IDs y resultados tras {after}", same_rows)

    def drag_txt(self, platform):
        self.ui.driver.stop()
        self.open()
        self.ui.navigate("manos")
        self.unchanged_rows("reiniciar antes del arrastre")
        self.ui.navigate("sesiones")
        check(not self.ui.text("#import-status"), "El aviso inicial debe estar vacío antes de arrastrar")
        point = self.ui.read(
            """const target = document.querySelector('#drop-zone');
               target.scrollIntoView({block: 'center', inline: 'center', behavior: 'instant'});
               const box = target.getBoundingClientRect();
               const clientX = Math.round(box.left + box.width / 2);
               const clientY = Math.round(box.top + box.height / 2);
               if (!target.contains(document.elementFromPoint(clientX, clientY))) return null;
               return {x: Math.round(screenX + clientX), y: Math.round(screenY + clientY),
                       clientX, clientY, viewportWidth: innerWidth, viewportHeight: innerHeight};"""
        )
        check(point, "El área de importación debe estar visible y libre para soltar el archivo")
        began = time.monotonic()
        source = self.ui.driver.drag_file(self.samples / "sesión de prueba.txt", point)
        result = self.confirm_import(0, 4, 0, began)
        result["source"] = source
        self.ui.navigate("manos")
        result["rows"] = self.unchanged_rows("arrastrar el TXT")
        result["screenshot"] = self.png(f"10-arrastre-{platform}-duplicado")
        return result


def elapsed_ms(start):
    return round((time.monotonic() - start) * 1000)



def fixture(profile):
    destination = profile / "muestras"
    subprocess.run([sys.executable, "-B", str(HERE / "generar.py"), str(destination)], check=True)
    return destination


def run(ui, report, samples, native_drop, lite=False):
    suite = Session(ui, report, samples, lite)
    steps = [
        ("apertura", suite.open),
        ("saltar_tour", suite.skip_tour),
        ("importar_txt_nativo", suite.import_txt),
        ("estadisticas_personales_y_muestra", suite.personal_stats),
        ("glosario_y_math_offline", suite.reading),
        ("curva_y_nota_personal", suite.curve_and_notes),
        ("filtrar_pagos_perdidos_en_river", suite.filter_lost),
        ("replay_nlhe", suite.replay_nlhe),
        ("replay_plo4_y_marcar", suite.replay_plo4_and_mark),
        ("tema_ultra_light", suite.light_theme),
        ("reabrir_y_volver_a_la_marca", suite.restart),
        ("tema_regular_grafito", suite.restore_theme),
        ("reimportar_zip_sin_duplicar", suite.import_zip),
    ]
    if lite:
        # Lite no cambia de tema: comprueba la edición y que la Ultra Light se conserve al reabrir.
        steps = [(("edicion_lite", suite.lite_edition) if key == "tema_ultra_light" else (key, action))
                 for key, action in steps if key != "tema_regular_grafito"]
    report.data["edition"] = "lite" if lite else "aisuited"
    report.data["linuxNativeDropRequested"] = native_drop == "linux"
    report.data["windowsNativeDropRequested"] = native_drop == "windows"
    if native_drop:
        steps.append((f"arrastrar_txt_nativo_{native_drop}", lambda: suite.drag_txt(native_drop)))
    steps.append(("reglas_idiomas_practica", lambda: verify_workspace(suite)))
    report.data["expectedSteps"] = [key for key, _ in steps]
    for key, action in steps:
        report.stage(key, action)


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path, help="Ejecutable instalado de aiSuited")
    parser.add_argument("--results", required=True, type=Path, help="Carpeta de resultados nueva o vacía")
    parser.add_argument("--lite", action="store_true", help="El ejecutable es aiSuited Lite (otro identificador, Ultra Light fija)")
    drops = parser.add_mutually_exclusive_group()
    drops.add_argument("--linux-native-drop", action="store_const", const="linux", dest="native_drop",
                       help="También prueba arrastre y suelta real en Linux")
    drops.add_argument("--windows-native-drop", action="store_const", const="windows", dest="native_drop",
                       help="También prueba arrastre y suelta OLE real en Windows")
    options = parser.parse_args()
    if options.native_drop == "linux" and not sys.platform.startswith("linux"):
        parser.error("--linux-native-drop requiere Linux")
    if options.native_drop == "windows" and sys.platform != "win32":
        parser.error("--windows-native-drop requiere Windows")
    if not (sys.platform.startswith("linux") or sys.platform == "win32"):
        parser.error(f"Plataforma sin controlador: {sys.platform}")
    binary = options.binary.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        parser.error(f"No se puede ejecutar {binary}")
    results = options.results.resolve()
    results.mkdir(parents=True, exist_ok=True)
    if any(results.iterdir()):
        parser.error(f"La carpeta de resultados ya tiene archivos: {results}")
    if options.lite:
        control.APP_IDENTIFIER = LITE_IDENTIFIER
    report = Report(results, binary)

    # Al cerrar, algún proceso auxiliar de WebKit o D-Bus puede seguir escribiendo en el perfil:
    # el borrado de la carpeta temporal no debe tumbar un recorrido que pasó.
    with tempfile.TemporaryDirectory(prefix="perfil-", dir=results, ignore_cleanup_errors=True) as temporary:
        profile = Path(temporary)
        driver = None
        try:
            driver_type = WebView2 if sys.platform == "win32" else WebKit
            driver = driver_type(binary, profile, results)
            run(UI(driver), report, fixture(profile), options.native_drop, options.lite)
            report.data["status"] = "passed"
        except Exception as error:
            report.data["status"] = "failed"
            if driver:
                report.diagnostic(driver, error)
            else:
                report.data["error"] = f"{type(error).__name__}: {error}"
        finally:
            if driver:
                try:
                    driver.stop()
                except Exception as error:
                    report.data["cleanupError"] = str(error)
                    report.data["status"] = "failed"
            completed = {step["name"] for step in report.data["steps"]}
            report.data["steps"].extend(
                {"name": name, "status": "not_run"}
                for name in report.data.pop("expectedSteps", [])
                if name not in completed
            )
            report.data["finishedAt"] = datetime.now(timezone.utc).isoformat()
            report.flush()
    print(results / "resultado.json", flush=True)
    return 0 if report.data["status"] == "passed" else 1


if __name__ == "__main__":
    sys.exit(main())
