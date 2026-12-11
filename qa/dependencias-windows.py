"""Comprueba las importaciones PE directas y diferidas con llvm-readobj."""

import argparse
import re
import subprocess
from pathlib import Path


DLL = re.compile(r"^[ \t]+Name: (\S+\.dll)[ \t]*$", re.IGNORECASE | re.MULTILINE)
CRT_DINAMICO = re.compile(r"^(?:vcruntime|msvcp|api-ms-win-crt)", re.IGNORECASE)


def comprobar(exe: Path) -> None:
    resultado = subprocess.run(
        ["llvm-readobj", "--coff-imports", str(exe.resolve())],
        check=True,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    dlls = sorted(set(DLL.findall(resultado.stdout)), key=str.casefold)
    if not dlls:
        raise SystemExit(f"{exe.name}: no se pudieron verificar las importaciones PE")
    prohibidas = [dll for dll in dlls if CRT_DINAMICO.match(dll)]
    if prohibidas:
        raise SystemExit(f"{exe.name}: usa un CRT dinámico ({', '.join(prohibidas)})")
    print(f"{exe.name}: {len(dlls)} DLL, sin CRT dinámico ({', '.join(dlls)})")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ejecutables", type=Path, nargs="+")
    for ejecutable in parser.parse_args().ejecutables:
        comprobar(ejecutable)
