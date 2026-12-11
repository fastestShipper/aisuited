"""Borra del servidor los pedidos que cumplieron su plazo (90 días por defecto) junto con sus capturas.

Se ejecuta una vez al día (en Lima, aisuited-pedidos-limpieza.timer). Usa PEDIDOS_DB, como el receptor.
PEDIDOS_DIAS cambia el plazo. El issue ya creado sigue en el repositorio; su enlace a la captura deja de abrir.
"""
import argparse
import os
import sys
import time
from contextlib import closing
from pathlib import Path

from servicio import database

DIAS = 90


def purge(db, days=DIAS, now=None):
    """Borra los pedidos con más de `days` días y sus capturas. Devuelve (pedidos, capturas) borrados."""
    limit = int(now or time.time()) - days * 86400
    # secure_delete sobrescribe con ceros lo borrado: no queda nada legible dentro del archivo de la base.
    db.execute("PRAGMA secure_delete=ON")
    with db:
        db.execute("BEGIN IMMEDIATE")
        images = db.execute(
            "DELETE FROM images WHERE pedido IN (SELECT id FROM pedidos WHERE created<=?)", (limit,)).rowcount
        pedidos = db.execute("DELETE FROM pedidos WHERE created<=?", (limit,)).rowcount
        # Capturas sin pedido (no debería haber): también se van.
        images += db.execute("DELETE FROM images WHERE pedido NOT IN (SELECT id FROM pedidos)").rowcount
    return pedidos, images


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--dias", type=int, default=int(os.environ.get("PEDIDOS_DIAS", DIAS)))
    args = parser.parse_args()
    if args.dias < 1:
        sys.exit("El plazo tiene que ser de 1 día o más.")
    path = Path(os.environ["PEDIDOS_DB"])
    if not path.exists():
        print(f"No hay base en {path}: nada que borrar.")
        sys.exit(0)
    with closing(database()) as db:
        pedidos, images = purge(db, args.dias)
    print(f"Plazo {args.dias} días: borrados {pedidos} pedidos y {images} capturas.")
