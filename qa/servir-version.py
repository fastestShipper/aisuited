#!/usr/bin/env python3
"""Sirve una carpeta de versión en 127.0.0.1 como lo hará aisuited.app.

Los scripts (.sh y .ps1) salen como text/plain en UTF-8, igual que en el nginx de producción,
para que «irm URL | iex» y «curl URL | sh» los reciban como texto. Uso:
    python3 qa/servir-version.py CARPETA PUERTO
"""
import functools
import http.server
import sys

carpeta, puerto = sys.argv[1], int(sys.argv[2])


class Manejador(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".sh": "text/plain; charset=utf-8",
        ".ps1": "text/plain; charset=utf-8",
        "": "application/octet-stream",
    }

    def log_message(self, formato, *args):
        sys.stderr.write("%s\n" % (formato % args))


servidor = http.server.ThreadingHTTPServer(("127.0.0.1", puerto), functools.partial(Manejador, directory=carpeta))
servidor.serve_forever()
