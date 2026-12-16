"""Prueba local de dos perfiles aislados con la muestra incluida y el recurso MCP."""
import json
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from control import WebKit, wait_for
from e2e import UI, Session, Report

def check_mcp(binary, results):
    with subprocess.Popen([str(binary),"mcp","--ejemplo"], text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        def rpc(method, **params):
            proc.stdin.write(json.dumps(dict(jsonrpc="2.0",id=1,method=method,params=params))+"\n")
            proc.stdin.flush()
            reply=json.loads(proc.stdout.readline())
            assert "result" in reply, reply
            return reply["result"]

        def tool(name, **arguments):
            r=rpc("tools/call",name=name,arguments=arguments)
            assert not r.get("isError"), r
            return json.loads(r["content"][0]["text"])

        try:
            assert "resources" in rpc("initialize",protocolVersion="2025-11-25")["capabilities"]
            uri=rpc("resources/list")["resources"][0]["uri"]
            guide=rpc("resources/read",uri=uri)["contents"][0]["text"]
            assert guide==tool("catalogo",guia="escenarios")["markdown"]
            assert len(tool("catalogo")["estadisticas"])==50
            example=json.loads(re.search(r"```json\n(.*?)\n```",guide,re.S)[1])
            preview=tool("probar_regla",**example)
            assert preview["muestra"]["manos"]==1
            saved=tool("guardar_regla",regla=preview["regla"])
            assert any(r["id"]==saved["id"] for r in tool("listar_reglas",buscar="perdido NLHE")["propias"])
            assert tool("buscar_manos",regla=saved["id"])["total"]==1
            (results/"mcp.json").write_text(json.dumps(dict(uri=uri,ejemplo=preview,estado="ok"),ensure_ascii=False,indent=2))
            return preview["regla"]
        finally:
            proc.stdin.close()

def run(binary,results):
    results.mkdir()
    agent_rule=check_mcp(binary,results)
    name="Mi línea del río"
    for sender in (True,False):
        folder=results/("autor" if sender else "receptor")
        folder.mkdir()
        with tempfile.TemporaryDirectory(dir=folder) as temp:
            driver=WebKit(binary,Path(temp),folder)
            ui=UI(driver)
            session=Session(ui,Report(folder,binary),None)
            def click(label,root="#study-dialog-body"):
                wait_for(label,lambda:ui.read("""const btn=[...document.querySelectorAll(arguments[0]+' button')].find(
                    b=>b.innerText.trim()===arguments[1]&&!b.disabled&&b.getClientRects().length);
                    if(!btn) return false; btn.click();return true;""",root,label))
            def fill(selector,value):
                ui.read("""const el=document.querySelector(arguments[0]);el.value=arguments[1];
                    el.dispatchEvent(new Event("input",{bubbles:true}));""",selector,value)
            def capture(label):
                (folder/(label+".png")).write_bytes(driver.screenshot())
            def preview(raw):
                ui.click("#ask-library")
                click("Importar escenario")
                fill("#scenario-import",raw)
                click("Revisar")
            try:
                session.open()
                session.skip_tour()
                if sender:
                    ui.click("#ask-sample")
                    wait_for("ejemplo",lambda:ui.visible("#practice-bar") and ui.text("#summary-meta").startswith("4 "))
                    fill("#ask-input","Manos donde hice call en el river y perdí.")
                    ui.click("#ask-form button")
                    wait_for("muestra",lambda:"2 manos" in ui.text("#ask-result"))
                    capture("buscar")
                    click("Guardar escenario","#ask-result")
                    fill(".builder-form input",name)
                    click("Guardar")
                    wait_for("escenario guardado",lambda:ui.visible(".scenario-row"))
                    click("Revisar")
                    click("Compartir escenario")
                    code=ui.read("return document.querySelector('#scenario-share').value")
                    assert json.loads(code)==dict(schema="aiSuited.study-rule/v1",kind="filter",name=name,filter={"riverCallLost":True}),code
                    ui.click("#study-dialog-body button.primario")
                    wait_for("copiado",lambda:"copiado" in ui.text("#study-dialog-status"))
                    capture("compartir")
                else:
                    preview(json.dumps({**agent_rule,"filter":{"all":[{"tournament":"123"}]}}))
                    wait_for("rechazo",lambda:"privados" in ui.text("#study-dialog-status"))
                    assert not ui.visible("#study-dialog-body output")
                    ui.click("#study-dialog header button")
                    preview(code)
                    wait_for("muestra vacía del receptor",lambda:"0 manos" in ui.text("#study-dialog-body output"))
                    capture("importar")
                    click("Guardar escenario")
                    wait_for("escenario importado",lambda:ui.visible(".scenario-row"))
                    ui.click("#study-dialog header button")
                    preview(code)
                    wait_for("duplicado",lambda:"ya está" in ui.text("#study-dialog-body"))
                    ui.click("#study-dialog header button")
                    preview(json.dumps(agent_rule))
                    click("Guardar escenario")
                    wait_for("guardada desde MCP",lambda:ui.visible(".scenario-row"))
                    ui.click("#study-dialog header button")
                    ui.read("location.reload()")
                    wait_for("recarga",lambda:ui.visible("#ask-input") and ui.visible("#ask-empty"))
                    fill("#ask-input","linea del rio")
                    wait_for("aparece en Resumen",lambda: name in ui.text("#ask-matches"))
                    ui.click("#ask-library")
                    fill("#scenario-search","linea rio")
                    assert name in ui.text(".scenario-list")
                    capture("coleccion")
                    ui.click("#study-dialog header button")
                    ui.read('window.abrirLectura("glosario")')
                    wait_for("glosario",lambda:ui.visible("#lecturas input"))
                    fill("#lecturas input","linea del rio")
                    click(name,"#lecturas")
                    wait_for("desde glosario",lambda:"0 manos" in ui.text("#study-dialog-body output"))
                session.report.data["status"]="passed"
                session.report.flush()
                print(folder.name,"OK",flush=True)
            except Exception:
                capture("fallo")
                print(ui.text("#study-dialog-body")[:280],ui.text("#study-dialog-status"),flush=True)
                raise
            finally:
                driver.stop()
                time.sleep(.6)  # La app termina de cerrar su carpeta de datos temporal.

if __name__=="__main__":
    run(Path(sys.argv[1]).resolve(),Path(sys.argv[2]).resolve())
