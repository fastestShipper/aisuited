"""Ejecutar periódicamente en el servidor. Solo este proceso necesita acceso a Issues."""
import argparse
import datetime
import fcntl
import os
import re
import sys
import time
from contextlib import closing
from urllib.parse import urlparse
import requests
from servicio import database, forget_clients


def process(db, api, public_url, http):
    with db:
        forget_clients(db)
    for row in db.execute("SELECT * FROM pedidos WHERE state!='sent' ORDER BY created").fetchall():
        identity = row["id"]
        marker = f"<!-- aisuited-pedido:{identity} -->"
        if row["state"] == "sending":
            # Un corte después del POST puede haber creado el issue. Buscar el recibo
            # antes de tocar ese pedido; nunca repetir un POST de resultado incierto.
            since = datetime.datetime.fromtimestamp(row["created"] - 120, datetime.timezone.utc).isoformat()
            page, params = api, {"state":"all", "since":since, "per_page":100}
            while page:
                response = http.get(page, params=params, timeout=20)
                response.raise_for_status()
                hit = next((i for i in response.json() if marker in (i.get("body") or "")), None)
                if hit:
                    with db:
                        db.execute("UPDATE pedidos SET state='sent',issue=? WHERE id=?", (hit["number"], identity))
                    break
                page, params = response.links.get("next", {}).get("url"), None
            if not hit and time.time() - (row["attempt"] or 0) > 900:
                with db:
                    db.execute("UPDATE pedidos SET state='pending' WHERE id=?", (identity,))
            continue
        images = db.execute("SELECT key FROM images WHERE pedido=? ORDER BY rowid", (identity,)).fetchall()
        import html
        body = "<pre>" + html.escape(row["idea"]) + "</pre>"
        for i, img in enumerate(images, 1):
            body += f"\n\n[Captura {i}]({public_url}/api/pedidos/capturas/{img[0]})"
        with db:
            db.execute("UPDATE pedidos SET state='sending',attempt=? WHERE id=?", (int(time.time()),identity))
        response = http.post(api, json={"title": "Pedido · " + " ".join(row["idea"].split())[:120],
                                        "body": body + "\n\n" + marker}, timeout=20)
        if 400 <= response.status_code < 500:
            with db:
                db.execute("UPDATE pedidos SET state='pending' WHERE id=?", (identity,))
        response.raise_for_status()
        with db:
            db.execute("UPDATE pedidos SET state='sent',issue=? WHERE id=?", (response.json()["number"],identity))


def token():
    # systemd entrega la credencial cifrada (LoadCredentialEncrypted=github-token) en un archivo privado.
    folder = os.environ.get("CREDENTIALS_DIRECTORY")
    if folder and os.path.isfile(os.path.join(folder, "github-token")):
        with open(os.path.join(folder, "github-token"), encoding="utf-8") as stored:
            value = stored.read().strip()
    else:
        value = os.environ.get("GITHUB_TOKEN", "").strip()
    if not value:
        sys.exit("Falta el token de GitHub: credencial github-token o GITHUB_TOKEN")
    return value


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--demo", action="store_true", help="usa únicamente el receptor de pruebas local")
    parser.add_argument("--once", action="store_true", help="procesar una sola vuelta")
    args = parser.parse_args()
    # Sin valor por defecto: el repositorio de los issues se elige siempre al desplegar.
    repo = os.environ.get("PEDIDOS_REPO", "demo/tracker" if args.demo else "")
    if not re.fullmatch(r"[A-Za-z0-9-]+/[A-Za-z0-9._-]+", repo):
        sys.exit("PEDIDOS_REPO debe tener la forma dueño/repositorio")
    api = "http://127.0.0.1:18568/repos/demo/tracker/issues" if args.demo else f"https://api.github.com/repos/{repo}/issues"
    public = "http://127.0.0.1:18567" if args.demo else os.environ["PEDIDOS_PUBLIC_URL"].rstrip("/")
    if not args.demo and urlparse(public).scheme != "https":
        sys.exit("Falta HTTPS en PEDIDOS_PUBLIC_URL")
    with open(os.environ["PEDIDOS_DB"] + ".lock", "a") as lock, closing(database()) as db, requests.Session() as http:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            sys.exit(0)
        http.headers.update({"Accept": "application/vnd.github+json", "X-GitHub-Api-Version": "2022-11-28",
                             "User-Agent": "aisuited-pedidos"})
        if not args.demo:
            http.headers["Authorization"] = "Bearer " + token()
        while True:
            try:
                process(db, api, public, http)
            except requests.RequestException as error:
                if args.once:
                    raise
                print("GitHub no confirmó el envío:", type(error).__name__, file=sys.stderr, flush=True)
            if args.once:
                break
            time.sleep(60)
