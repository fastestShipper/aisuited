"""Fija la versión y la huella de los paquetes en los cuatro instaladores del CI."""
import hashlib
from pathlib import Path
import re
import sys

release = Path(sys.argv[1])
version = sys.argv[2]
if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
    sys.exit("Versión inválida")
digest = hashlib.sha256((release / "PAQUETES.sha256").read_bytes()).hexdigest()
for name in ("install.sh", "lite.sh", "install.ps1", "lite.ps1"):
    path = release / name
    text = path.read_text(encoding="ascii" if name.endswith(".ps1") else "utf-8")
    for field, value in (("AISUITED_BUILD_VERSION", version), ("AISUITED_BUILD_DIGEST", digest)):
        pattern = rf"(?m)^(\s*\$?{field}\s*=\s*)'[^'\n]*'$"
        text, count = re.subn(pattern, rf"\g<1>'{value}'", text)
        if count != 1:
            sys.exit(f"{name}: se esperaba una asignación de {field}")
    path.write_bytes(text.encode("utf-8"))
