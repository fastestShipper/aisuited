#!/usr/bin/env python3
"""Prueba en la ventana real lo que el conector MCP le pide a la aplicación de escritorio.

1. `aisuited --mano ID --paso N` abre esa mano en ese paso del replayer, una sola vez.
2. Una estadística propia que un agente guarda con la ventana abierta aparece al volver a ella,
   y la aplicación no la pisa al guardar sus preferencias ni pierde las reglas de la carpeta de
   personalización, que el conector ve con el mismo id.
3. La herramienta `abrir_en_replayer` abre una ventana nueva de aiSuited.

Uso, dentro de una sesión gráfica desechable:
  dbus-run-session -- xvfb-run -a python3 -B qa/mcp-escritorio-linux.py \\
      --binary target/debug/aisuited --library BIBLIOTECA.sqlite3 --results RESULTADOS

BIBLIOTECA es una base sintética, por ejemplo la de `biblioteca_personal_sintetica`
(ver qa/README.md). Nunca uses historiales de alumnos.
"""

import argparse
import json
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.dont_write_bytecode = True
from control import APP_IDENTIFIER, WebKit, stop_process, wait_for, xdotool


class Conector:
    """Un cliente MCP mínimo por stdio, como el de un agente de programación."""

    def __init__(self, binary, env):
        self.process = subprocess.Popen(
            [str(binary), "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env, text=True,
        )
        self.next_id = 0
        self.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                "clientInfo": {"name": "qa", "version": "1"}})

    def rpc(self, method, params):
        self.next_id += 1
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.next_id, "method": method,
                                             "params": params}) + "\n")
        self.process.stdin.flush()
        answer = json.loads(self.process.stdout.readline())
        assert answer["id"] == self.next_id, answer
        return answer["result"]

    def tool(self, name, arguments=None):
        result = self.rpc("tools/call", {"name": name, "arguments": arguments or {}})
        text = result["content"][0]["text"]
        if result["isError"]:
            raise AssertionError(f"{name}: {text}")
        return json.loads(text)

    def close(self):
        self.process.stdin.close()
        self.process.wait(timeout=10)


def check(condition, description):
    if not condition:
        raise AssertionError(description)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--results", type=Path, required=True)
    options = parser.parse_args()
    binary = options.binary.resolve()
    options.results.mkdir(parents=True)
    report = {"binary": binary.name, "steps": [], "status": "running"}
    profile = Path(tempfile.mkdtemp(prefix="aisuited-mcp-qa-"))
    webkit = connector = None
    try:
        step = lambda name, **data: report["steps"].append({"step": name, **data})
        # La biblioteca sintética se instala como la del perfil principal de la aplicación.
        webkit = WebKit(binary, profile, options.results)
        data = Path(webkit.env["XDG_DATA_HOME"]) / APP_IDENTIFIER
        data.mkdir(mode=0o700)
        shutil.copyfile(options.library, data / "biblioteca.sqlite3")
        # Una regla de la carpeta de personalización: la ventana y el conector deben verla igual.
        folder_rules = data / "personalizacion" / "reglas"
        folder_rules.mkdir(parents=True)
        folder_rule = {"schema": "aiSuited.study-rule/v1", "kind": "filter", "name": "River de la carpeta",
                       "filter": {"riverCallLost": True}}
        (folder_rules / "river.json").write_text(json.dumps(folder_rule))

        connector = Conector(binary, webkit.env)
        state = connector.tool("estado")
        check(state["modo"] == "aplicacion" and state["manos"] > 0, f"estado inesperado: {state}")
        hand = connector.tool("buscar_manos", {"filtro": {"riverCallLost": True, "game": "NLHE"}, "limite": 1})
        hand_id = hand["manos"][0]["id"]
        step("conector_lee_la_biblioteca_de_la_aplicacion", manos=state["manos"], mano=hand_id)

        webkit.args = ["--mano", hand_id, "--paso", "3"]
        webkit.start()
        opened = wait_for(
            "mano pedida en el replayer",
            lambda: webkit.evaluate(
                "return state.hand && state.hand.id===arguments[0] && "
                "document.getElementById('action-status').dataset.step", hand_id),
            timeout=30,
        )
        check(opened == "3", f"el replayer abrió el paso {opened}")
        check(webkit.evaluate("return sessionStorage.getItem('aiSuited.abrirMano')") is None,
              "el pedido debe consumirse")
        try:
            (options.results / "replayer-mano-pedida.png").write_bytes(webkit.screenshot())
        except Exception as error:  # La captura es evidencia, no una condición de la prueba.
            step("captura_omitida", motivo=str(error)[:200])
        webkit.evaluate("location.reload()")
        time.sleep(1)
        wait_for("recarga de la ventana", lambda: webkit.evaluate("return document.readyState==='complete' && typeof study==='object' && study.report!==null"), timeout=30)
        check(webkit.evaluate("return sessionStorage.getItem('aiSuited.abrirMano')") is None,
              "una recarga no debe volver a pedir la mano")
        step("abre_la_mano_y_el_paso_pedidos_una_sola_vez", paso=opened)

        wait_for("reglas de la carpeta en la ventana", lambda: webkit.evaluate(
            "return personal.cargada && study.rules.some(r=>r.carpeta==='reglas/river.json')"), timeout=20)
        window_folder_id = webkit.evaluate("return study.rules.find(r=>r.carpeta==='reglas/river.json').id")
        listed = connector.tool("listar_reglas")
        check([r["id"] for r in listed["deLaCarpeta"]] == [window_folder_id],
              f"el conector no ve la regla de la carpeta con el id de la ventana: {listed['deLaCarpeta']}")
        step("el_conector_ve_la_regla_de_la_carpeta_con_el_id_de_la_ventana", id=window_folder_id)

        stat = {"schema": "aiSuited.study-rule/v1", "kind": "stat", "name": "Pago river y pierdo (agente)",
                "base": {"streetActions": {"river": "c"}}, "event": {"outcome": "lost"}}
        saved = connector.tool("guardar_regla", {"regla": stat})
        rule_id = saved["id"]
        check(not webkit.evaluate("return study.metricIds.includes(arguments[0])", rule_id),
              "la ventana aún no debía conocer la regla")
        webkit.evaluate("window.dispatchEvent(new Event('focus'))")
        wait_for("estadística del agente en el resumen", lambda: webkit.evaluate(
            "return study.metricIds.includes(arguments[0]) && "
            "document.getElementById('stat-grid').textContent.includes(arguments[1])", rule_id, stat["name"]))
        check(webkit.evaluate("return study.rules.some(r=>r.carpeta==='reglas/river.json')"),
              "al tomar la regla del agente, la ventana perdió la de la carpeta de personalización")
        # Un cambio posterior en la ventana guarda sus preferencias sin perder la regla del agente.
        webkit.evaluate("return saveStudyPreferences()")
        rules = connector.tool("listar_reglas")
        check(any(r["id"] == rule_id for r in rules["propias"]), "la aplicación pisó la regla del agente")
        check(rule_id in rules["enResumen"], "la estadística debe seguir en el resumen")
        check(not any(r.get("carpeta") for r in rules["propias"]), "la regla de la carpeta no se guarda en la biblioteca")
        step("la_ventana_abierta_toma_la_estadistica_del_agente", id=rule_id, muestra=saved["muestra"])

        # Si la ventana guarda algo mientras toma lo del agente, lo de la ventana es más nuevo y se queda.
        own_id = "custom-" + "ab" * 12
        kept = webkit.evaluate(
            "const adopting=adoptExternalRules();"
            "study.rules.push({id:arguments[0],schema:'aiSuited.study-rule/v1',kind:'filter',"
            "name:'De la ventana',filter:{game:'NLHE'}});"
            "const saving=saveStudyPreferences();"
            "return Promise.all([adopting,saving]).then(()=>study.rules.some(r=>r.id===arguments[0]));", own_id)
        check(kept, "la ventana perdió una regla que guardó mientras tomaba las del agente")
        check(any(r["id"] == own_id for r in connector.tool("listar_reglas")["propias"]),
              "la regla de la ventana no llegó a la biblioteca")
        step("un_guardado_de_la_ventana_gana_a_lo_que_lee_al_volver", id=own_id)

        before = len(xdotool("search", "--onlyvisible", "--name", "^aiSuited$").stdout.split())
        launched = connector.tool("abrir_en_replayer", {"id": hand_id, "paso": 2})
        check(launched["abierta"], f"no se abrió: {launched}")
        wait_for("segunda ventana de aiSuited", lambda: len(
            xdotool("search", "--onlyvisible", "--name", "^aiSuited$").stdout.split()) > before, timeout=30)
        subprocess.run(["pkill", "-f", "--", "--mano " + hand_id + " --paso 2"], check=False)
        step("abrir_en_replayer_abre_una_ventana_nueva", ventanas_antes=before)
        report["status"] = "passed"
    except Exception as error:
        report["status"] = "failed"
        report["error"] = f"{type(error).__name__}: {error}"
        raise
    finally:
        if connector:
            stop_process(connector.process)
        if webkit:
            webkit.stop()
        (options.results / "resultado.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
        shutil.rmtree(profile, ignore_errors=True)
    print(json.dumps(report, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
