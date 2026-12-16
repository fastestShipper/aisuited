#!/usr/bin/env python3
"""Copia la evidencia de una prueba de escritorio al registro de Actions y la recupera después.

Sirve cuando Actions no puede guardar artefactos (por ejemplo, con la cuota de almacenamiento
llena): la evidencia viaja como un ZIP en base64 entre dos marcas del registro del trabajo.

  python qa/evidencia-al-registro.py volcar evidencia            # en el runner
  python qa/evidencia-al-registro.py recuperar registro.txt dest # en la PC, con el registro bajado
"""

import argparse
import base64
import hashlib
import io
import sys
import zipfile
from pathlib import Path

MARCA = "AISUITED-EVIDENCIA"
LIMITE = 12 * 1024 * 1024
TEXTO = {".json", ".txt", ".log", ".md"}


def volcar(carpeta: Path):
    archivos = sorted(p for p in carpeta.rglob("*") if p.is_file())
    # Primero los textos y la evidencia de Compartir mano; las capturas de los recorridos ya probados, al final.
    archivos.sort(key=lambda p: (p.suffix.lower() not in TEXTO, "compartir-" not in p.as_posix(), p.as_posix()))
    buffer, omitidos, total = io.BytesIO(), [], 0
    with zipfile.ZipFile(buffer, "w") as paquete:
        for path in archivos:
            datos = path.read_bytes()
            texto = path.suffix.lower() in TEXTO
            if texto and len(datos) > 512 * 1024:
                datos = datos[-512 * 1024:]
            if total + len(datos) > LIMITE:
                omitidos.append(path.relative_to(carpeta).as_posix())
                continue
            total += len(datos)
            paquete.writestr(path.relative_to(carpeta).as_posix(), datos,
                             zipfile.ZIP_DEFLATED if texto else zipfile.ZIP_STORED)
    datos = buffer.getvalue()
    codigo = base64.b64encode(datos).decode()
    print(f"{MARCA} INICIO {len(datos)} {hashlib.sha256(datos).hexdigest()}")
    for inicio in range(0, len(codigo), 4000):
        print(f"{MARCA} {codigo[inicio:inicio + 4000]}")
    print(f"{MARCA} FIN")
    print(f"{len(archivos) - len(omitidos)} archivos, {len(datos)} bytes; omitidos por tamaño: {omitidos or 'ninguno'}")


def recuperar(registro: Path, destino: Path):
    partes, cabecera = [], None
    for linea in registro.read_text(encoding="utf-8", errors="replace").splitlines():
        _, encontrado, resto = linea.partition(f"{MARCA} ")
        if not encontrado:
            continue
        if resto.startswith("INICIO "):
            cabecera, partes = resto.split()[1:3], []
        elif resto.strip() == "FIN":
            break
        elif cabecera:
            partes.append(resto.strip())
    if not cabecera:
        sys.exit("El registro no tiene evidencia")
    datos = base64.b64decode("".join(partes))
    if len(datos) != int(cabecera[0]) or hashlib.sha256(datos).hexdigest() != cabecera[1]:
        sys.exit("La evidencia del registro llegó incompleta")
    destino.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(io.BytesIO(datos)) as paquete:
        for nombre in paquete.namelist():
            ruta = (destino / nombre).resolve()
            if destino.resolve() not in ruta.parents:
                sys.exit(f"Ruta inesperada en la evidencia: {nombre}")
        paquete.extractall(destino)
        print(f"{len(paquete.namelist())} archivos en {destino}")


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="orden", required=True)
    sub.add_parser("volcar").add_argument("carpeta", type=Path)
    rec = sub.add_parser("recuperar")
    rec.add_argument("registro", type=Path)
    rec.add_argument("destino", type=Path)
    args = parser.parse_args()
    if args.orden == "volcar":
        volcar(args.carpeta)
    else:
        recuperar(args.registro, args.destino)


if __name__ == "__main__":
    main()
