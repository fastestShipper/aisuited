"""Recepción privada de pedidos. Servir application detrás de HTTPS en producción."""
import base64
import hashlib
import io
import json
import os
import re
import secrets
import sqlite3
import time
import uuid
import warnings
from contextlib import closing
from pathlib import Path

from PIL import Image, ImageOps, UnidentifiedImageError

MAX_FILE = 2 * 1024 * 1024
MAX_BODY = 4 * MAX_FILE + 4096
ORIGINS = {
    "tauri://localhost", "http://tauri.localhost", "https://tauri.localhost",
    "https://aisuited.net",
}
Image.MAX_IMAGE_PIXELS = 16_000_000


def database():
    path = Path(os.environ["PEDIDOS_DB"])
    db = sqlite3.connect(path, timeout=10)
    db.row_factory = sqlite3.Row
    db.executescript("""
        CREATE TABLE IF NOT EXISTS pedidos (
          id TEXT PRIMARY KEY, idea TEXT NOT NULL, fingerprint TEXT NOT NULL,
          created INTEGER NOT NULL, client TEXT NOT NULL,
          state TEXT NOT NULL DEFAULT 'pending', issue INTEGER, attempt INTEGER);
        CREATE TABLE IF NOT EXISTS images (
          key TEXT PRIMARY KEY, pedido TEXT NOT NULL, mime TEXT NOT NULL, data BLOB NOT NULL);
    """)
    if "attempt" not in {r[1] for r in db.execute("PRAGMA table_info(pedidos)")} :
        db.execute("ALTER TABLE pedidos ADD COLUMN attempt INTEGER")
    return db


def forget_clients(db, now=None):
    """La huella de la IP solo sirve para el límite por hora: pasada la hora se vacía."""
    db.execute("UPDATE pedidos SET client='' WHERE client!='' AND created<=?", (int(now or time.time()) - 3600,))


def picture(value):
    if not isinstance(value, str):
        raise ValueError
    data = base64.b64decode(value, validate=True)
    if not 0 < len(data) <= MAX_FILE:
        raise ValueError
    with warnings.catch_warnings(), Image.open(io.BytesIO(data)) as image:
        warnings.simplefilter("error", Image.DecompressionBombWarning)
        if image.format not in ("JPEG", "PNG", "WEBP") or image.width * image.height > 16_000_000:
            raise ValueError
        clean = ImageOps.exif_transpose(image).convert("RGB")
        clean.thumbnail((2560, 2560))
        clean.info.clear()
        out = io.BytesIO()
        clean.save(out, format="WEBP", quality=87)
        return out.getvalue()


def receive(db, env):
    length = int(env.get("CONTENT_LENGTH") or 0)
    if not 0 < length <= MAX_BODY:
        return "413 Payload Too Large", {}
    raw = env["wsgi.input"].read(length)
    data = json.loads(raw)
    if not isinstance(data, dict) or not isinstance(data.get("text"), str):
        raise ValueError
    identity = str(uuid.UUID(data["id"]))
    idea = data["text"].strip()
    files = data["images"]
    if not 1 <= len(idea) <= 500 or not isinstance(files, list) or len(files) > 3:
        raise ValueError
    fingerprint = hashlib.sha256(raw).hexdigest()
    client = hashlib.sha256(env.get("REMOTE_ADDR", "").encode()).hexdigest()
    with db:
        db.execute("BEGIN IMMEDIATE")
        existing = db.execute("SELECT fingerprint FROM pedidos WHERE id=?", (identity,)).fetchone()
        if existing:
            return ("202 Accepted", {"id": identity}) if fingerprint == existing[0] else ("409 Conflict", {})
        now = int(time.time())
        personal, total = db.execute(
            "SELECT count(CASE WHEN client=? THEN 1 END),count(*) FROM pedidos WHERE created>?",
            (client, now - 3600)).fetchone()
        if personal >= 10 or total >= 120:
            return "429 Too Many Requests", {}
        forget_clients(db, now)
        db.execute("INSERT INTO pedidos(id,idea,fingerprint,created,client) VALUES(?,?,?,?,?)",
                   (identity, idea, fingerprint, now, client))
        for item in files:
            db.execute("INSERT INTO images VALUES(?,?,?,?)",
                       (secrets.token_urlsafe(32), identity, "image/webp", picture(item)))
    return "202 Accepted", {"id": identity}


def application(env, start):
    path, method = env["PATH_INFO"], env["REQUEST_METHOD"]
    origin = env.get("HTTP_ORIGIN")
    headers = [("Cache-Control", "no-store"), ("X-Content-Type-Options", "nosniff")]
    status, body = "404 Not Found", {}
    if path == "/api/pedidos" and origin and origin not in ORIGINS:
        status = "403 Forbidden"
    else:
        if origin in ORIGINS:
            headers.extend([("Access-Control-Allow-Origin", origin), ("Vary", "Origin")])
        if path == "/api/pedidos" and method == "OPTIONS":
            headers.extend([("Access-Control-Allow-Headers", "Content-Type"), ("Access-Control-Allow-Methods", "POST")])
            status = "204 No Content"
        elif path == "/api/pedidos" and method == "POST":
            try:
                if env.get("CONTENT_TYPE", "").split(";")[0] != "application/json":
                    raise ValueError
                with closing(database()) as db:
                    status, body = receive(db, env)
            except (ValueError, KeyError, TypeError, AttributeError, OSError, UnidentifiedImageError,
                    Image.DecompressionBombError, Image.DecompressionBombWarning):
                status = "400 Bad Request"
        elif method == "GET" and re.fullmatch(r"/api/pedidos/capturas/[A-Za-z0-9_-]{43}", path):
            with closing(database()) as db:
                row = db.execute("SELECT mime,data FROM images WHERE key=?", (path.rsplit("/", 1)[1],)).fetchone()
            if row:
                start("200 OK", headers + [("Content-Type", row[0])])
                return [row[1]]
    start(status, headers + [("Content-Type", "application/json")])
    return [b"" if status.startswith("204") else json.dumps(body).encode()]


if __name__ == "__main__":
    from wsgiref.simple_server import make_server
    os.umask(0o077)
    with make_server("127.0.0.1", 18567, application) as server:
        server.serve_forever()
