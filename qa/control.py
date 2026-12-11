"""Minimal desktop automation for the private aiSuited smoke test."""

import base64
import hashlib
import json
import os
import socket
import struct
import sys
import subprocess
import time
from xml.etree import ElementTree
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.parse import urlsplit
from urllib.request import ProxyHandler, Request, build_opener


DIALOG_PREFIX = "Importar historiales"
APP_IDENTIFIER = "app.aisuited.solo.hito1"
HTTP = build_opener(ProxyHandler({}))


def wait_for(description, read, timeout=15):
    deadline = time.monotonic() + timeout
    while True:
        value = read()
        if value:
            return value
        if time.monotonic() >= deadline:
            raise TimeoutError(f"Tiempo agotado: {description}")
        time.sleep(0.15)


def free_port():
    with socket.socket() as connection:
        connection.bind(("127.0.0.1", 0))
        return connection.getsockname()[1]


def request(port, method, route, data=None, timeout=10):
    encoded = None if data is None else json.dumps(data).encode()
    address = f"http://127.0.0.1:{port}{route}"
    headers = {"Content-Type": "application/json"}
    try:
        with HTTP.open(Request(address, encoded, headers, method=method), timeout=timeout) as response:
            return json.load(response)
    except HTTPError as error:
        raise RuntimeError(f"{method} {route}: {error.read().decode(errors='replace')[:750]}") from error


def stop_process(process):
    if process is None or process.poll() is not None:
        return
    process.terminate()
    try:
        process.wait(timeout=5)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait(timeout=5)


def xdotool(*arguments):
    return subprocess.run(
        ["xdotool", *map(str, arguments)], capture_output=True, encoding="utf-8", timeout=8,
        env=dict(os.environ, LC_ALL="C.UTF-8"),
    )


class WebKit:
    def __init__(self, binary, profile, results, args=()):
        if not os.environ.get("DISPLAY"):
            raise RuntimeError("Linux requiere una pantalla privada. Ejecuta con xvfb-run -a.")
        self.binary = binary
        self.args = list(args)
        self.port = free_port()
        self.session = None
        self.driver = None
        self.env = dict(os.environ, HOME=str(profile), GDK_BACKEND="x11", TAURI_WEBVIEW_AUTOMATION="true")
        for key, folder in (
            ("XDG_DATA_HOME", "datos"),
            ("XDG_CONFIG_HOME", "config"),
            ("XDG_CACHE_HOME", "cache"),
            ("XDG_STATE_HOME", "estado"),
        ):
            directory = profile / folder
            directory.mkdir()
            self.env[key] = str(directory)
        self.log = results / "webdriver.log"
        self.drop_log = results / "arrastre-gtk.log"

    def start(self):
        with self.log.open("ab") as output:
            self.driver = subprocess.Popen(
                ["WebKitWebDriver", f"--port={self.port}", "--host=local"],
                env=self.env, stdout=output, stderr=subprocess.STDOUT,
            )

        def ready():
            if self.driver.poll() is not None:
                raise RuntimeError(f"WebKitWebDriver salió con código {self.driver.returncode}")
            try:
                return request(self.port, "GET", "/status", timeout=1)
            except URLError:
                return None

        wait_for("inicio de WebKitWebDriver", ready)
        options = {"webkitgtk:browserOptions": {"binary": str(self.binary)}}
        if self.args:
            options["webkitgtk:browserOptions"]["args"] = self.args
        response = request(self.port, "POST", "/session", {"capabilities": {"alwaysMatch": options}}, timeout=40)
        self.session = response["value"]["sessionId"]

    def session_call(self, method, route, data=None):
        return request(self.port, method, f"/session/{self.session}{route}", data)["value"]

    def evaluate(self, script, *args):
        return self.session_call("POST", "/execute/sync", {"script": script, "args": args})

    def click(self, selector):
        self.evaluate("document.querySelector(arguments[0])?.scrollIntoView({block:'center',inline:'center',behavior:'instant'});", selector)
        lookup = {"using": "css selector", "value": selector}
        element = self.session_call("POST", "/element", lookup)
        element_id = element["element-6066-11e4-a52e-4f735466cecf"]
        self.session_call("POST", f"/element/{element_id}/click", {})

    def screenshot(self):
        display = xdotool("getdisplaygeometry")
        display.check_returncode()
        screen_width, screen_height = map(int, display.stdout.split())

        def app_geometry():
            matches = xdotool("search", "--onlyvisible", "--name", "^aiSuited( Lite)?$")
            if matches.returncode == 1 and not matches.stderr.strip():
                return None
            matches.check_returncode()
            rects = []
            for window in matches.stdout.splitlines():
                geometry = xdotool("getwindowgeometry", "--shell", window)
                if geometry.returncode != 0:
                    continue
                fields = dict(line.split("=", 1) for line in geometry.stdout.splitlines() if "=" in line)
                width, height, left, top = (int(fields[key]) for key in ("WIDTH", "HEIGHT", "X", "Y"))
                right, bottom = min(screen_width, left + width), min(screen_height, top + height)
                left, top = max(0, left), max(0, top)
                width, height = right - left, bottom - top
                if width >= 480 and height >= 480:
                    rects.append((width, height, left, top))
            return max(rects, key=lambda rect: rect[0] * rect[1], default=None)

        width, height, left, top = wait_for("ventana visible de aiSuited", app_geometry)
        crop = f"{width}x{height}{left:+d}{top:+d}"
        return subprocess.check_output(["import", "-window", "root", "-crop", crop, "+repage", "png:-"], timeout=8)

    def choose_file(self, path):
        def chooser():
            matches = xdotool("search", "--onlyvisible", "--name", f"^{DIALOG_PREFIX}")
            if matches.returncode == 1 and not matches.stderr.strip():
                return None
            matches.check_returncode()
            return matches.stdout.strip().splitlines()[-1]

        clipboard = [sys.executable, "-B", str(Path(__file__).with_name("clipboard-linux.py"))]
        def own_clipboard(value):
            process = subprocess.Popen(
                [*clipboard, "write", value], env=self.env, stdout=subprocess.PIPE,
            )
            if process.stdout.readline().strip() != b"GTK clipboard ready":
                stop_process(process)
                raise RuntimeError("No se pudo iniciar el portapapeles de la prueba GTK")
            return process

        window = wait_for("selector GTK de importación", chooser)
        title = xdotool("getwindowname", window)
        title.check_returncode()
        xdotool("windowmove", window, "30", "65").check_returncode()
        xdotool("windowfocus", "--sync", window).check_returncode()
        time.sleep(0.5)  # Wait for the native chooser to install its key handlers.
        xdotool("key", "--clearmodifiers", "ctrl+l").check_returncode()
        time.sleep(0.35)  # GTK creates the location entry after handling Ctrl+L.

        path = path.resolve(strict=True)
        owner = own_clipboard(str(path))
        try:
            xdotool("key", "--clearmodifiers", "ctrl+a", "ctrl+v").check_returncode()
            time.sleep(0.35)  # Let GTK paste and resolve the path.
        finally:
            stop_process(owner)

        # Distinguish an actual clipboard copy from reading the original paste value.
        owner = own_clipboard("Campo de ruta aún sin verificar")
        try:
            xdotool("key", "--clearmodifiers", "ctrl+a", "ctrl+c").check_returncode()
            observed = subprocess.check_output([*clipboard, "read"], env=self.env, timeout=5).decode("utf-8")
            if observed != str(path):
                raise AssertionError(f"El selector GTK escribió una ruta distinta: {observed!r}")
        finally:
            stop_process(owner)

        xdotool("key", "--clearmodifiers", "Return").check_returncode()
        wait_for("confirmación del archivo en el selector GTK", lambda: chooser() is None)

        recent_files = Path(self.env["XDG_DATA_HOME"]) / "recently-used.xbel"
        expected_uri = path.as_uri()
        def selected():
            try:
                bookmarks = ElementTree.parse(recent_files).getroot()
            except (OSError, ElementTree.ParseError):
                return None
            return next((node.get("href") for node in bookmarks.iter("bookmark")
                         if node.get("href") == expected_uri), None)

        selected_uri = wait_for("URI seleccionada por la ventana GTK", selected)
        entry = {"locationBeforeEnter": observed, "bookmarkAfterEnter": selected_uri}
        with self.log.with_name("seleccion-gtk.jsonl").open("a", encoding="utf-8") as evidence:
            evidence.write(json.dumps(entry, ensure_ascii=False) + "\n")
        return title.stdout.strip()

    def drag_file(self, path, point):
        display = xdotool("getdisplaygeometry")
        display.check_returncode()
        width, height = map(int, display.stdout.split())
        left, top = max(0, width - 235), max(0, height - 72)
        title = f"Origen GTK de aiSuited QA {os.getpid()}"
        helper = Path(__file__).with_name("arrastrar-linux.py")
        with self.drop_log.open("ab") as log:
            origin = subprocess.Popen(
                [sys.executable, "-B", str(helper), str(path), title, str(left), str(top)],
                stdout=log, stderr=subprocess.STDOUT, env=dict(self.env, LC_ALL="C.UTF-8"),
            )

        def window():
            if origin.poll() is not None:
                raise RuntimeError(f"El origen GTK de arrastre salió con código {origin.returncode}")
            matches = xdotool("search", "--onlyvisible", "--name", f"^{title}$")
            return matches.stdout.strip() or None

        try:
            source = wait_for("ventana GTK de origen", window)
            xdotool("mousemove", "--window", source, 85, 22).check_returncode()
            xdotool("mousedown", 1).check_returncode()
            try:
                xdotool("mousemove_relative", "--", 28, 0).check_returncode()
                time.sleep(0.25)  # Start the GTK drag before leaving the source window.
                xdotool("mousemove", point["x"], point["y"]).check_returncode()
                time.sleep(0.35)  # Give the two X11 clients time to agree on text/uri-list.
            finally:
                xdotool("mouseup", 1).check_returncode()
            wait_for(
                "entrega del archivo por el origen GTK",
                lambda: "URI del historial" in self.drop_log.read_text(encoding="utf-8", errors="replace"),
            )
            time.sleep(0.5)  # Keep the source alive while the destination completes the drop.
        finally:
            stop_process(origin)
        return title

    def stop(self):
        try:
            if self.session:
                self.session_call("DELETE", "")
        finally:
            self.session = None
            stop_process(self.driver)
            self.driver = None


class DevTools:
    """The small subset of WebSocket and CDP needed to drive an installed WebView2."""

    def __init__(self, port, endpoint, host="127.0.0.1"):
        url = urlsplit(endpoint)
        path = url.path + ("?" + url.query if url.query else "")
        authority = f"[{host}]:{port}" if ":" in host else f"{host}:{port}"
        self.socket = socket.create_connection((host, port), timeout=10)
        self.reader = self.socket.makefile("rb")
        self.sequence = 0
        key = base64.b64encode(os.urandom(16)).decode()
        try:
            self.socket.sendall(
                (
                    f"GET {path} HTTP/1.1\r\nHost: {authority}\r\nUpgrade: websocket\r\n"
                    f"Connection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
                ).encode()
            )
            status = self.reader.readline(4096)
            if status.split()[1:2] != [b"101"]:
                raise RuntimeError(f"WebView2 no aceptó CDP: {status.decode(errors='replace').strip()}")
            headers = {}
            for _ in range(30):
                line = self.reader.readline(4096)
                if line == b"\r\n":
                    break
                name, _, value = line.partition(b":")
                headers[name.lower()] = value.strip()
            else:
                raise RuntimeError("Cabeceras CDP demasiado largas")
            expected = base64.b64encode(hashlib.sha1((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest())
            if headers.get(b"sec-websocket-accept") != expected:
                raise RuntimeError("Respuesta WebSocket de WebView2 inválida")
        except Exception:
            self.close()
            raise

    def send(self, opcode, payload):
        size = len(payload)
        if size < 126:
            length = bytes([0x80 | size])
        elif size < 65536:
            length = bytes([0x80 | 126]) + struct.pack(">H", size)
        else:
            length = bytes([0x80 | 127]) + struct.pack(">Q", size)
        mask = os.urandom(4)
        masked = bytes(byte ^ mask[index % 4] for index, byte in enumerate(payload))
        self.socket.sendall(bytes([0x80 | opcode]) + length + mask + masked)

    def read(self, size):
        data = self.reader.read(size)
        if len(data) != size:
            raise ConnectionError("WebView2 cerró la conexión CDP")
        return data

    def message(self):
        chunks = bytearray()
        while True:
            flags, size = self.read(2)
            opcode = flags & 0x0F
            if size & 0x80:
                raise RuntimeError("CDP devolvió una trama WebSocket de servidor enmascarada")
            if size == 126:
                size = struct.unpack(">H", self.read(2))[0]
            elif size == 127:
                size = struct.unpack(">Q", self.read(8))[0]
            if len(chunks) + size > 16 * 1024 * 1024:
                raise RuntimeError("Mensaje CDP demasiado largo")
            payload = self.read(size)
            if opcode == 8:
                raise ConnectionError("WebView2 cerró la conexión CDP")
            if opcode == 9:
                self.send(10, payload)
                continue
            if opcode not in (0, 1):
                continue
            chunks.extend(payload)
            if flags & 0x80:
                return json.loads(chunks)

    def call(self, method, **params):
        self.sequence += 1
        payload = {"id": self.sequence, "method": method, "params": params}
        self.send(1, json.dumps(payload).encode())
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline:
            response = self.message()
            if response.get("id") != self.sequence:
                continue
            if "error" in response:
                raise RuntimeError(f"{method}: {response['error']}")
            return response["result"]
        raise TimeoutError(f"CDP no respondió a {method}")

    def close(self):
        self.reader.close()
        self.socket.close()


def windows_roaming_data():
    import ctypes

    path = ctypes.create_unicode_buffer(260)
    result = ctypes.windll.shell32.SHGetFolderPathW(None, 0x001A, None, 0, path)
    if result != 0:
        raise OSError(f"SHGetFolderPathW no encontró AppData Roaming: {result}")
    return Path(path.value)


def close_windows_app(pid, command="SC_CLOSE"):
    import ctypes
    from ctypes import wintypes

    user32 = ctypes.WinDLL("user32", use_last_error=True)
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    user32.GetWindowThreadProcessId.argtypes = (wintypes.HWND, ctypes.POINTER(wintypes.DWORD))
    user32.GetWindowThreadProcessId.restype = wintypes.DWORD
    for read_name in ("GetWindowTextW", "GetClassNameW"):
        getattr(user32, read_name).argtypes = (wintypes.HWND, wintypes.LPWSTR, ctypes.c_int)
    user32.GetWindowLongW.argtypes = (wintypes.HWND, ctypes.c_int)
    user32.GetWindowLongW.restype = ctypes.c_long
    user32.IsWindowVisible.argtypes = (wintypes.HWND,)
    user32.IsWindowEnabled.argtypes = (wintypes.HWND,)
    user32.PostMessageW.argtypes = (wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM)
    callback_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    user32.EnumWindows.argtypes = (callback_type, wintypes.LPARAM)
    kernel32.ProcessIdToSessionId.argtypes = (wintypes.DWORD, ctypes.POINTER(wintypes.DWORD))
    user32.GetThreadDesktop.argtypes = (wintypes.DWORD,)
    user32.GetThreadDesktop.restype = wintypes.HANDLE
    user32.OpenInputDesktop.argtypes = (wintypes.DWORD, wintypes.BOOL, wintypes.DWORD)
    user32.OpenInputDesktop.restype = wintypes.HANDLE
    user32.CloseDesktop.argtypes = (wintypes.HANDLE,)
    user32.GetUserObjectInformationW.argtypes = (
        wintypes.HANDLE, ctypes.c_int, wintypes.LPVOID, wintypes.DWORD, ctypes.POINTER(wintypes.DWORD),
    )

    def session(process_id):
        value = wintypes.DWORD()
        if kernel32.ProcessIdToSessionId(process_id, ctypes.byref(value)):
            return value.value
        return None

    def desktop_name(handle):
        name = ctypes.create_unicode_buffer(120)
        size = wintypes.DWORD()
        if handle and user32.GetUserObjectInformationW(handle, 2, name, ctypes.sizeof(name), ctypes.byref(size)):
            return name.value
        return None

    windows = []
    targets = []
    app_classes = {"Tauri Window", "Window Class", "Tao Window"}

    @callback_type
    def collect(window, _):
        owner = wintypes.DWORD()
        thread = user32.GetWindowThreadProcessId(window, ctypes.byref(owner))
        if owner.value != pid:
            return True
        title = ctypes.create_unicode_buffer(160)
        class_name = ctypes.create_unicode_buffer(100)
        user32.GetWindowTextW(window, title, len(title))
        user32.GetClassNameW(window, class_name, len(class_name))
        record = {
            "hwnd": hex(window), "thread": thread, "title": title.value, "class": class_name.value,
            "visible": bool(user32.IsWindowVisible(window)), "enabled": bool(user32.IsWindowEnabled(window)),
            "style": f"0x{user32.GetWindowLongW(window, -16) & 0xffffffff:08x}",
            "exStyle": f"0x{user32.GetWindowLongW(window, -20) & 0xffffffff:08x}",
        }
        windows.append(record)
        if title.value in ("aiSuited", "aiSuited Lite") and class_name.value in app_classes:
            targets.append((window, record))
        return True

    ctypes.set_last_error(0)
    enumerated = bool(user32.EnumWindows(collect, 0))
    enum_error = ctypes.get_last_error() if not enumerated else 0
    if command:
        message, parameter = (0x0112, 0xF060) if command == "SC_CLOSE" else (0x0010, 0)
        for window, record in targets:
            ctypes.set_last_error(0)
            accepted = bool(user32.PostMessageW(window, message, parameter, 0))
            record["closeRequest"] = {
                "command": command, "posted": accepted, "lastError": ctypes.get_last_error() if not accepted else 0,
            }

    ctypes.set_last_error(0)
    input_desktop = user32.OpenInputDesktop(0, False, 0x0001)
    input_error = ctypes.get_last_error() if not input_desktop else 0
    try:
        return {
            "qaSession": session(os.getpid()), "appSession": session(pid),
            "qaDesktop": desktop_name(user32.GetThreadDesktop(kernel32.GetCurrentThreadId())),
            "inputDesktop": desktop_name(input_desktop), "inputDesktopLastError": input_error,
            "enumWindows": enumerated, "enumWindowsLastError": enum_error, "windows": windows,
        }
    finally:
        if input_desktop:
            user32.CloseDesktop(input_desktop)


class WebView2:
    def __init__(self, binary, profile, results):
        data = windows_roaming_data() / APP_IDENTIFIER
        if data.exists():
            raise RuntimeError(f"El perfil de Windows ya contiene datos de aiSuited en {data}. Usa un usuario de QA nuevo.")
        self.binary = binary
        self.webview_profile = profile / "webview2"
        external = os.environ.get("AISUITED_QA_WEBVIEW2_PROFILE")
        if external:
            external_profile = Path(external).expanduser().resolve()
            temporary_profile = profile.resolve()
            if external_profile == temporary_profile or temporary_profile in external_profile.parents:
                raise RuntimeError("AISUITED_QA_WEBVIEW2_PROFILE debe estar fuera de la carpeta temporal de E2E.")
            if external_profile.exists():
                if not external_profile.is_dir() or any(external_profile.iterdir()):
                    raise RuntimeError(f"El perfil externo de WebView2 no es una carpeta vacía: {external_profile}")
            else:
                external_profile.mkdir(parents=True)
            self.webview_profile = external_profile
        self.log = results / "webview2.log"
        self.app = None
        self.cdp = None
        self.port = None
        self.debug_host = None

    def start(self):
        from http.client import HTTPConnection, HTTPException

        port = self.port = free_port()
        env = dict(
            os.environ,
            WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f"--remote-debugging-port={port} --remote-debugging-address=127.0.0.1",
            WEBVIEW2_USER_DATA_FOLDER=str(self.webview_profile),
        )
        with self.log.open("ab") as output:
            self.app = subprocess.Popen([str(self.binary)], env=env, stdout=output, stderr=subprocess.STDOUT)

        started = time.monotonic()
        first_response = None
        responses = {}

        def page():
            nonlocal first_response

            if self.app.poll() is not None:
                raise RuntimeError(f"aiSuited salió con código {self.app.returncode}")
            for host in ("127.0.0.1", "::1"):
                connection = HTTPConnection(host, port, timeout=0.4)
                try:
                    connection.request("GET", "/json/list")
                    response = connection.getresponse()
                    if first_response is None:
                        first_response = {
                            "host": host, "afterMs": round((time.monotonic() - started) * 1000),
                            "httpStatus": response.status,
                        }
                    responses[host] = {"httpStatus": response.status}
                    if response.status != 200:
                        continue
                    targets = json.loads(response.read(256 * 1024))
                except (OSError, HTTPException, ValueError):
                    continue
                finally:
                    connection.close()
                if not isinstance(targets, list):
                    continue
                targets = [target for target in targets if isinstance(target, dict)]
                responses[host]["targets"] = [self._describe_target(target) for target in targets[:12]]
                for target in targets:
                    endpoint = self._packaged_target(target)
                    if endpoint:
                        return host, endpoint
            return None

        try:
            self.debug_host, endpoint = wait_for("WebView2 de aiSuited", page, timeout=40)
        except TimeoutError as error:
            import ctypes

            elevated = bool(ctypes.windll.shell32.IsUserAnAdmin())
            detail = {
                "port": port, "firstHttpResponse": first_response,
                "lastResponses": responses, "testProcessElevated": elevated,
            }
            reason = "el endpoint no respondió" if first_response is None else "el endpoint no mostró el target de aiSuited"
            if elevated:
                reason += ". WebView2 reciente ignora las variables WEBVIEW2_* de un proceso elevado"
            raise TimeoutError(f"WebView2 de aiSuited: {reason}. {json.dumps(detail, ensure_ascii=False)}") from error

        self.cdp = DevTools(port, endpoint, host=self.debug_host)

    @staticmethod
    def _describe_target(target):
        kind = target.get("type")
        if kind not in ("page", "webview", "iframe", "other", "browser", "service_worker", "background_page"):
            kind = "desconocido"
        raw_url = target.get("url")
        if raw_url == "about:blank":
            return {"type": kind, "url": "about:blank"}
        try:
            url = urlsplit(raw_url if isinstance(raw_url, str) else "")
            if url.hostname in ("tauri.localhost", "localhost", "127.0.0.1", "::1", "edgewebdata", "chromewebdata"):
                return {"type": kind, "url": f"{url.scheme}://{url.hostname}"}
            scheme = url.scheme if url.scheme in ("http", "https", "file", "edge", "chrome", "about", "data") else ""
            return {"type": kind, "url": f"{scheme}:<oculto>" if scheme else "<oculto>"}
        except ValueError:
            return {"type": kind, "url": "<oculto>"}

    @staticmethod
    def _packaged_target(target):
        if target.get("type") not in ("page", "webview"):
            return None
        raw_url, endpoint = target.get("url"), target.get("webSocketDebuggerUrl")
        if not isinstance(raw_url, str) or not isinstance(endpoint, str):
            return None
        try:
            url = urlsplit(raw_url)
            socket_url = urlsplit(endpoint)
            packaged = (
                url.scheme in ("http", "https") and url.hostname == "tauri.localhost"
                or url.scheme == "tauri" and url.hostname == "localhost"
            )
            if packaged and socket_url.scheme == "ws" and socket_url.path.startswith("/devtools/page/"):
                return endpoint
        except ValueError:
            return None
        return None

    def evaluate(self, script, *args):
        arguments = json.dumps(args)
        response = self.cdp.call(
            "Runtime.evaluate",
            expression=f"(function(){{{script}\n}}).apply(null,{arguments})",
            returnByValue=True,
        )
        if "exceptionDetails" in response:
            raise RuntimeError(response["result"].get("description") or response["exceptionDetails"]["text"])
        return response["result"].get("value")

    def click(self, selector):
        point = self.evaluate(
            """const node = document.querySelector(arguments[0]);
               if (!node || node.disabled) return null;
               node.scrollIntoView({block: 'center', inline: 'center'});
               const bounds = node.getBoundingClientRect();
               const x = bounds.left + bounds.width / 2;
               const y = bounds.top + bounds.height / 2;
               return node.contains(document.elementFromPoint(x, y)) ? {x, y} : null;""",
            selector,
        )
        if not point:
            raise AssertionError(f"Control cubierto, ausente o deshabilitado: {selector}")
        for event_type, buttons in (("mousePressed", 1), ("mouseReleased", 0)):
            self.cdp.call("Input.dispatchMouseEvent", type=event_type, button="left", buttons=buttons, clickCount=1, **point)

    def screenshot(self):
        if self.cdp is None:
            raise RuntimeError("La captura de WebView2 requiere un target CDP conectado.")
        return base64.b64decode(self.cdp.call("Page.captureScreenshot", format="png")["data"])

    def _powershell(self, helper_name, *arguments, sta=False):
        helper = Path(__file__).with_name(helper_name)
        command = ["powershell.exe", "-NoProfile", "-NonInteractive"]
        if sta:
            command.append("-STA")
        command.extend([
            "-ExecutionPolicy", "Bypass", "-File", str(helper),
            "-AppProcessId", str(self.app.pid), *arguments,
        ])
        result = subprocess.run(command, capture_output=True, timeout=35, encoding="utf-8", errors="replace")
        if result.returncode:
            raise RuntimeError(f"{helper_name}: {result.stderr.strip() or result.stdout.strip()}")
        return result.stdout.strip()

    def choose_file(self, path):
        return self._powershell(
            "selector-win.ps1", "-HistoryPath", str(path), "-TitlePrefix", DIALOG_PREFIX,
        )

    def drag_file(self, path, point):
        return self._powershell(
            "arrastrar-windows.ps1",
            "-HistoryPath", str(path),
            "-ClientX", str(point["clientX"]), "-ClientY", str(point["clientY"]),
            "-ViewportWidth", str(point["viewportWidth"]), "-ViewportHeight", str(point["viewportHeight"]),
            sta=True,
        )

    def stop(self):
        if self.cdp:
            self.cdp.close()
            self.cdp = None
        if self.app and self.app.poll() is None:
            app = self.app
            started = time.monotonic()
            diagnostic = {"pid": app.pid, "attempts": []}
            close_log = self.log.with_name("webview2-close.jsonl")
            try:
                for command, timeout in (("SC_CLOSE", 3), ("WM_CLOSE", 8)):
                    attempt = close_windows_app(app.pid, command)
                    attempt.update(command=command, afterMs=round((time.monotonic() - started) * 1000))
                    diagnostic["attempts"].append(attempt)
                    try:
                        exit_code = app.wait(timeout=timeout)
                    except subprocess.TimeoutExpired:
                        continue
                    diagnostic.update(status="native-close", exitCode=exit_code)
                    if exit_code != 0:
                        raise RuntimeError(f"aiSuited salió con código {exit_code} al cerrar. Ver {close_log.name}.")
                    break
                else:
                    diagnostic["atTimeout"] = close_windows_app(app.pid, None)
                    diagnostic["nativeWaitMs"] = round((time.monotonic() - started) * 1000)
                    diagnostic["status"] = "native-close-timeout"
                    try:
                        stop_process(app)
                        diagnostic["forcedCleanupExitCode"] = app.poll()
                    except Exception as error:
                        diagnostic["forcedCleanupError"] = str(error)
                    raise TimeoutError(
                        f"aiSuited PID {app.pid} no se cerró por Win32; se interrumpió el reinicio. "
                        f"Ver {close_log.name}."
                    )
            finally:
                diagnostic["elapsedMs"] = round((time.monotonic() - started) * 1000)
                with close_log.open("a", encoding="utf-8") as report:
                    report.write(json.dumps(diagnostic, ensure_ascii=False) + "\n")
                if app.poll() is not None:
                    self.app = None
        self.app = None
        if self.port is not None:
            def port_closed():
                try:
                    with socket.create_connection((self.debug_host or "127.0.0.1", self.port), timeout=0.5):
                        return False
                except OSError:
                    return True

            wait_for("cierre del proceso WebView2 antes de reutilizar el perfil", port_closed, timeout=8)
            self.port = None
