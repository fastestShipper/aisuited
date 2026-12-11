"""Prueba del borrado a los 90 días: python -m unittest test_limpiar (desde pedidos/, con Pillow instalado)."""
import os
import sqlite3
import tempfile
import time
import unittest
from contextlib import closing
from pathlib import Path


class Limpiar(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        os.environ["PEDIDOS_DB"] = str(Path(self.dir.name) / "pedidos.db")
        from servicio import database
        self.database = database
        ahora = int(time.time())
        with closing(database()) as db, db:
            for ident, dias in (("viejo", 91), ("justo", 90), ("nuevo", 89), ("hoy", 0)):
                db.execute("INSERT INTO pedidos(id,idea,fingerprint,created,client) VALUES(?,?,?,?,'')",
                           (ident, "idea " + ident, "f" + ident, ahora - dias * 86400 - 5))
                db.execute("INSERT INTO images VALUES(?,?,?,?)", ("k-" + ident, ident, "image/webp", b"SECRETO-" + ident.encode()))
            db.execute("INSERT INTO images VALUES('k-huerfana','no-existe','image/webp',?)", (b"SECRETO-huerfana",))

    def tearDown(self):
        self.dir.cleanup()

    def test_borra_lo_que_cumplio_90_dias_y_sus_capturas(self):
        from limpiar import purge
        with closing(self.database()) as db:
            self.assertEqual(purge(db), (2, 3))
            quedan = {r[0] for r in db.execute("SELECT id FROM pedidos")}
            capturas = {r[0] for r in db.execute("SELECT pedido FROM images")}
        self.assertEqual(quedan, {"nuevo", "hoy"})
        self.assertEqual(capturas, {"nuevo", "hoy"})
        datos = Path(os.environ["PEDIDOS_DB"]).read_bytes()
        for borrado in (b"SECRETO-viejo", b"SECRETO-justo", b"SECRETO-huerfana"):
            self.assertNotIn(borrado, datos)
        self.assertIn(b"SECRETO-nuevo", datos)

    def test_sin_nada_viejo_no_borra(self):
        from limpiar import purge
        with closing(self.database()) as db:
            purge(db)
            self.assertEqual(purge(db), (0, 0))
            self.assertEqual(db.execute("SELECT count(*) FROM pedidos").fetchone()[0], 2)


if __name__ == "__main__":
    unittest.main()
