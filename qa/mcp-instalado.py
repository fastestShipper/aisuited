#!/usr/bin/env python3
"""Prueba el conector MCP del programa ya instalado, como lo arranca un agente (stdio).

    python3 qa/mcp-instalado.py ~/.local/bin/aisuited
    python3 qa/mcp-instalado.py ~/.local/bin/aisuited-lite --lite
    python qa/mcp-instalado.py "%LOCALAPPDATA%\\aiSuited\\aisuited.exe"

1. «mcp --ejemplo»: initialize, estado (5 manos sintéticas), buscar_manos (2 con river pagado y
   perdido) y cierre limpio al cerrar la entrada.
2. «mcp» sin biblioteca, con una carpeta de datos vacía: el conector busca la biblioteca de SU
   edición (aiSuited Lite lee la de Lite, no la de aiSuited).
3. «mcp config»: aiSuited Lite se registra como «aisuited-lite», aiSuited como «aisuited».
"""
import json
import os
import subprocess
import sys
import tempfile

IDENTIFICADORES = {"aisuited": "app.aisuited.solo.hito1", "lite": "app.aisuited.lite"}


class Conector:
    def __init__(self, programa, *argumentos, env=None):
        self.proceso = subprocess.Popen([programa, "mcp", *argumentos], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        env=env, text=True, encoding="utf-8")
        self.siguiente = 0

    def pedir(self, metodo, parametros):
        self.siguiente += 1
        linea = json.dumps({"jsonrpc": "2.0", "id": self.siguiente, "method": metodo, "params": parametros})
        self.proceso.stdin.write(linea + "\n")
        self.proceso.stdin.flush()
        respuesta = json.loads(self.proceso.stdout.readline())
        assert respuesta.get("id") == self.siguiente, respuesta
        assert "result" in respuesta, respuesta
        return respuesta["result"]

    def herramienta(self, nombre, argumentos):
        resultado = self.pedir("tools/call", {"name": nombre, "arguments": argumentos})
        assert not resultado.get("isError"), resultado
        return json.loads(resultado["content"][0]["text"])

    def iniciar(self):
        info = self.pedir("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                         "clientInfo": {"name": "qa", "version": "1"}})
        assert info["serverInfo"]["name"] == "aisuited", info
        return info

    def cerrar(self):
        self.proceso.stdin.close()
        codigo = self.proceso.wait(timeout=15)
        assert codigo == 0, f"el conector terminó con el código {codigo}"


def main():
    programa = sys.argv[1]
    edicion = "lite" if "--lite" in sys.argv[2:] else "aisuited"

    ejemplo = Conector(programa, "--ejemplo")
    ejemplo.iniciar()
    estado = ejemplo.herramienta("estado", {})
    assert estado["manos"] == 5, estado
    manos = ejemplo.herramienta("buscar_manos", {"filtro": {"riverCallLost": True}})
    assert manos["total"] == 2, manos
    ejemplo.cerrar()

    with tempfile.TemporaryDirectory() as vacia:
        # Linux busca la biblioteca en XDG_DATA_HOME y Windows en APPDATA: las dos van a la carpeta vacía.
        env = dict(os.environ, HOME=vacia, XDG_DATA_HOME=os.path.join(vacia, "datos"), APPDATA=vacia)
        propio = Conector(programa, env=env)
        propio.iniciar()
        estado = propio.herramienta("estado", {})
        propio.cerrar()
    texto = json.dumps(estado, ensure_ascii=False)
    esperado = IDENTIFICADORES[edicion]
    otro = IDENTIFICADORES["aisuited" if edicion == "lite" else "lite"]
    assert esperado in texto and otro not in texto, f"{edicion} debe leer su propia biblioteca ({esperado}): {texto}"
    # «mcp config»: cada edición se registra con su nombre, para poder tener las dos a la vez.
    config = subprocess.run([programa, "mcp", "config"], capture_output=True, text=True, encoding="utf-8", timeout=30)
    assert config.returncode == 0, config
    nombre = "aisuited-lite" if edicion == "lite" else "aisuited"
    assert f"claude mcp add --scope user {nombre} --" in config.stdout and f"[mcp_servers.{nombre}]" in config.stdout, config.stdout
    print(f"Conector MCP de {programa} ({edicion}): ejemplo con 5 manos, filtro con 2, cierre limpio, "
          f"biblioteca {esperado} y registro como «{nombre}».")


if __name__ == "__main__":
    main()
