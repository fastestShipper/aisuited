#!/usr/bin/env python3
"""Compartir mano, búsqueda por frases y Escenarios en Windows real, con manos sintéticas.

Usa el mismo controlador de WebView2 que e2e.py, pero corre con el usuario del escritorio:
«Mostrar en carpeta» entrega la ruta al Explorador de ese usuario y el portapapeles es el
de su sesión. En un runner ese usuario es administrador y WebView2 ignora WEBVIEW2_* en un
proceso elevado, así que el puerto local de depuración se pasa por la política de HKLM solo
mientras dura la prueba. Cada comprobación queda en resultado.json con su evidencia.
"""

import argparse
import base64
import collections
import json
import os
import re
import struct
import subprocess
import sys
import tempfile
import time
import traceback
import zlib
from datetime import datetime, timezone
from pathlib import Path

sys.dont_write_bytecode = True
import control
from control import WebView2, wait_for
from e2e import LITE_IDENTIFIER, Report, Session, UI, check
from generar import history

HERE = Path(__file__).resolve().parent
EJEMPLO = {f"h1-{700000000000 + i:x}" for i in range(1, 5)}
LARGA = 700000000101
LARGA_ID = f"h1-{LARGA:x}"
POLITICA = r"SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"
FORMATOS = [(1080, 1920), (1080, 1080), (1600, 900)]

# Traza de las últimas llamadas CDP: si una no responde, el informe dice cuál fue y cuánto esperó.
TRAZA = collections.deque(maxlen=16)
_llamar_cdp = control.DevTools.call


class CDPSinRespuesta(RuntimeError):
    pass


def _llamar_con_traza(self, method, **params):
    detalle = ""
    if method == "Runtime.evaluate":
        detalle = " ".join(str(params.get("expression", "")).split())[12:120]
    elif method == "Input.dispatchMouseEvent":
        detalle = f"{params.get('type')} {round(params.get('x', 0))},{round(params.get('y', 0))}"
    entrada = {"hora": datetime.now(timezone.utc).strftime("%H:%M:%S.%f")[:12], "metodo": method, "detalle": detalle}
    TRAZA.append(entrada)
    began = time.monotonic()
    try:
        return _llamar_cdp(self, method, **params)
    except OSError as error:
        # Tras un socket.timeout el lector queda inservible: se marca para reconectar.
        self.roto = True
        entrada["error"] = f"{type(error).__name__}: {error}"
        raise CDPSinRespuesta(f"CDP no respondió a {method} ({detalle[:70]}): {error}") from error
    finally:
        entrada["ms"] = round((time.monotonic() - began) * 1000)


control.DevTools.call = _llamar_con_traza


def mano_larga():
    """Seis jugadores ficticios y acción en las cuatro calles: la mano completa ocupa varias imágenes."""
    return f"""PokerStars Hand #{LARGA}:  Hold'em No Limit ($0.50/$1.00 USD) - 2026/01/02 12:00:00 ET
Table 'aiSuited serie' 6-max Seat #6 is the button
Seat 1: Hero ($200 in chips)
Seat 2: Brisa ($200 in chips)
Seat 3: Cometa ($200 in chips)
Seat 4: Duna ($200 in chips)
Seat 5: Eco ($200 in chips)
Seat 6: Faro ($200 in chips)
Hero: posts small blind $0.50
Brisa: posts big blind $1
*** HOLE CARDS ***
Dealt to Hero [Ah Kh]
Cometa: raises $2 to $3
Duna: calls $3
Eco: calls $3
Faro: calls $3
Hero: raises $9 to $12
Brisa: calls $11
Cometa: calls $9
Duna: calls $9
Eco: calls $9
Faro: calls $9
*** FLOP *** [Kd 7c 2s]
Hero: checks
Brisa: checks
Cometa: bets $20
Duna: calls $20
Eco: calls $20
Faro: calls $20
Hero: calls $20
Brisa: calls $20
*** TURN *** [Kd 7c 2s] [9h]
Hero: checks
Brisa: checks
Cometa: checks
Duna: bets $40
Eco: calls $40
Faro: folds
Hero: calls $40
Brisa: folds
Cometa: calls $40
*** RIVER *** [Kd 7c 2s 9h] [3d]
Hero: checks
Cometa: checks
Duna: bets $100
Eco: folds
Hero: calls $100
Cometa: folds
*** SHOW DOWN ***
Duna: shows [Kc Qd] (a pair of Kings)
Hero: shows [Ah Kh] (a pair of Kings)
Hero collected $552 from pot
*** SUMMARY ***
Total pot $552 | Rake $0
Board [Kd 7c 2s 9h 3d]
Seat 1: Hero (small blind) showed [Ah Kh] and won ($552) with a pair of Kings
Seat 2: Brisa (big blind) folded on the Turn
Seat 3: Cometa folded on the River
Seat 4: Duna showed [Kc Qd] and lost with a pair of Kings
Seat 5: Eco folded on the River
Seat 6: Faro (button) folded on the Turn
"""


def escribir_manos(destino):
    destino.mkdir(parents=True, exist_ok=True)
    ruta = destino / "manos para compartir.txt"
    texto = "\n\n".join([*(history(i, i % 2 == 0, i > 2) for i in range(1, 5)), mano_larga()])
    ruta.write_text(texto, encoding="utf-8")
    return ruta


# PNG sin dependencias: leer y validar lo que guarda la app y escribir la evidencia.

def leer_png(data):
    check(data[:8] == b"\x89PNG\r\n\x1a\n", "Falta la firma PNG")
    position, header, compressed, kinds = 8, None, bytearray(), []
    while position < len(data):
        size, = struct.unpack(">I", data[position:position + 4])
        kind = data[position + 4:position + 8]
        body = data[position + 8:position + 8 + size]
        crc, = struct.unpack(">I", data[position + 8 + size:position + 12 + size])
        check(zlib.crc32(kind + body) & 0xFFFFFFFF == crc, f"CRC inválido en {kind!r}")
        kinds.append(kind.decode("latin-1"))
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            compressed += body
        elif kind == b"IEND":
            break
        position += 12 + size
    check(header and kinds[-1] == "IEND", f"PNG incompleto: {kinds}")
    width, height, depth, color, _, _, interlace = header
    channels = {0: 1, 2: 3, 4: 2, 6: 4}[color]
    raw = zlib.decompress(bytes(compressed))
    check(interlace == 0 and len(raw) == height * (1 + width * channels * depth // 8),
          f"Los datos de la imagen no corresponden a {width}×{height}")
    return {"width": width, "height": height, "bitDepth": depth, "colorType": color,
            "bytes": len(data), "chunks": sorted(set(kinds)), "distinctSamples": len(set(raw[::997]))}


def escribir_png(width, height, rgb):
    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)

    stride = width * 3
    raw = b"".join(b"\x00" + rgb[y * stride:(y + 1) * stride] for y in range(height))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b""))


def bgr_a_rgb(buffer, width, height, stride, bits, bottom_up):
    step = bits // 8
    out = bytearray(width * height * 3)
    for y in range(height):
        start = (height - 1 - y if bottom_up else y) * stride
        row = buffer[start:start + width * step]
        target = bytearray(width * 3)
        target[0::3], target[1::3], target[2::3] = row[2::step], row[1::step], row[0::step]
        out[y * width * 3:(y + 1) * width * 3] = target
    return bytes(out)


class Escritorio:
    """Win32 por ctypes: ventanas, foco, portapapeles y captura del escritorio completo."""

    def __init__(self):
        import ctypes
        from ctypes import wintypes

        self.ctypes, self.wintypes = ctypes, wintypes
        user32 = self.user32 = ctypes.WinDLL("user32", use_last_error=True)
        kernel32 = self.kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
        gdi32 = self.gdi32 = ctypes.WinDLL("gdi32", use_last_error=True)
        HANDLE, HWND = wintypes.HANDLE, wintypes.HWND
        user32.SetProcessDPIAware()
        self.callback = ctypes.WINFUNCTYPE(wintypes.BOOL, HWND, wintypes.LPARAM)
        signatures = {
            (user32, "EnumWindows"): ((self.callback, wintypes.LPARAM), wintypes.BOOL),
            (user32, "GetWindowThreadProcessId"): ((HWND, ctypes.POINTER(wintypes.DWORD)), wintypes.DWORD),
            (user32, "GetWindowTextW"): ((HWND, wintypes.LPWSTR, ctypes.c_int), ctypes.c_int),
            (user32, "GetClassNameW"): ((HWND, wintypes.LPWSTR, ctypes.c_int), ctypes.c_int),
            (user32, "IsWindowVisible"): ((HWND,), wintypes.BOOL),
            (user32, "GetForegroundWindow"): ((), HWND),
            (user32, "SetForegroundWindow"): ((HWND,), wintypes.BOOL),
            (user32, "BringWindowToTop"): ((HWND,), wintypes.BOOL),
            (user32, "ShowWindow"): ((HWND, ctypes.c_int), wintypes.BOOL),
            (user32, "PostMessageW"): ((HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM), wintypes.BOOL),
            (user32, "OpenClipboard"): ((HWND,), wintypes.BOOL),
            (user32, "CloseClipboard"): ((), wintypes.BOOL),
            (user32, "EmptyClipboard"): ((), wintypes.BOOL),
            (user32, "EnumClipboardFormats"): ((wintypes.UINT,), wintypes.UINT),
            (user32, "GetClipboardFormatNameW"): ((wintypes.UINT, wintypes.LPWSTR, ctypes.c_int), ctypes.c_int),
            (user32, "GetClipboardData"): ((wintypes.UINT,), HANDLE),
            (user32, "GetDC"): ((HWND,), HANDLE),
            (user32, "ReleaseDC"): ((HWND, HANDLE), ctypes.c_int),
            (user32, "GetSystemMetrics"): ((ctypes.c_int,), ctypes.c_int),
            (user32, "keybd_event"): ((wintypes.BYTE, wintypes.BYTE, wintypes.DWORD, ctypes.c_size_t), None),
            (user32, "mouse_event"): ((wintypes.DWORD, wintypes.DWORD, wintypes.DWORD, wintypes.DWORD, ctypes.c_size_t), None),
            (kernel32, "GlobalLock"): ((HANDLE,), ctypes.c_void_p),
            (kernel32, "GlobalUnlock"): ((HANDLE,), wintypes.BOOL),
            (kernel32, "GlobalSize"): ((HANDLE,), ctypes.c_size_t),
            (gdi32, "CreateCompatibleDC"): ((HANDLE,), HANDLE),
            (gdi32, "CreateCompatibleBitmap"): ((HANDLE, ctypes.c_int, ctypes.c_int), HANDLE),
            (gdi32, "SelectObject"): ((HANDLE, HANDLE), HANDLE),
            (gdi32, "BitBlt"): ((HANDLE, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int,
                                 HANDLE, ctypes.c_int, ctypes.c_int, wintypes.DWORD), wintypes.BOOL),
            (gdi32, "GetDIBits"): ((HANDLE, HANDLE, wintypes.UINT, wintypes.UINT, ctypes.c_void_p,
                                    ctypes.c_void_p, wintypes.UINT), ctypes.c_int),
            (gdi32, "DeleteObject"): ((HANDLE,), wintypes.BOOL),
            (gdi32, "DeleteDC"): ((HANDLE,), wintypes.BOOL),
        }
        for (library, name), (arguments, result) in signatures.items():
            function = getattr(library, name)
            function.argtypes, function.restype = arguments, result

    def ventanas(self):
        found = []

        @self.callback
        def collect(window, _):
            if self.user32.IsWindowVisible(window):
                owner = self.wintypes.DWORD()
                self.user32.GetWindowThreadProcessId(window, self.ctypes.byref(owner))
                title = self.ctypes.create_unicode_buffer(200)
                kind = self.ctypes.create_unicode_buffer(120)
                self.user32.GetWindowTextW(window, title, len(title))
                self.user32.GetClassNameW(window, kind, len(kind))
                found.append({"hwnd": int(window), "pid": owner.value, "clase": kind.value, "titulo": title.value})
            return True

        self.user32.EnumWindows(collect, 0)
        return found

    def ventana_app(self, pid):
        return next((w for w in self.ventanas() if w["pid"] == pid and w["titulo"] in ("aiSuited", "aiSuited Lite")), None)

    def al_frente(self, pid):
        window = self.ventana_app(pid)
        if not window:
            return {"enFrente": False, "motivo": "sin ventana visible de la app"}
        hwnd = window["hwnd"]
        # Windows solo cede el primer plano a quien produjo la última entrada. Se usa un movimiento
        # de ratón de cero píxeles: un Alt suelto pondría la ventana en modo menú y congelaría WebView2.
        self.user32.mouse_event(0x0001, 0, 0, 0, 0)  # MOUSEEVENTF_MOVE
        self.user32.ShowWindow(hwnd, 9)
        self.user32.BringWindowToTop(hwnd)
        self.user32.SetForegroundWindow(hwnd)
        time.sleep(0.3)
        return {"enFrente": int(self.user32.GetForegroundWindow() or 0) == hwnd}

    def seleccionar_con_shell(self, archivo):
        """Control: la misma llamada del Shell que usa la app, hecha desde la prueba."""
        ctypes = self.ctypes
        shell32, ole32 = ctypes.windll.shell32, ctypes.windll.ole32
        shell32.ILCreateFromPathW.argtypes, shell32.ILCreateFromPathW.restype = (ctypes.c_wchar_p,), ctypes.c_void_p
        shell32.SHOpenFolderAndSelectItems.argtypes = (ctypes.c_void_p, ctypes.c_uint, ctypes.c_void_p, ctypes.c_ulong)
        shell32.SHOpenFolderAndSelectItems.restype = ctypes.c_long
        shell32.ILFree.argtypes, shell32.ILFree.restype = (ctypes.c_void_p,), None
        ole32.CoInitializeEx.argtypes, ole32.CoInitializeEx.restype = (ctypes.c_void_p, ctypes.c_uint), ctypes.c_long
        ole32.CoInitializeEx(None, 0x2 | 0x4)
        item = shell32.ILCreateFromPathW(str(Path(archivo).resolve()))
        if not item:
            return "ILCreateFromPathW falló"
        try:
            return f"HRESULT 0x{shell32.SHOpenFolderAndSelectItems(item, 0, None, 0) & 0xFFFFFFFF:08X}"
        finally:
            shell32.ILFree(item)

    def exploradores(self):
        return [w for w in self.ventanas() if w["clase"] == "CabinetWClass"]

    def cerrar(self, ventanas):
        for window in ventanas:
            self.user32.PostMessageW(window["hwnd"], 0x0010, 0, 0)  # WM_CLOSE
        time.sleep(0.5 if ventanas else 0)

    def escape(self):
        self.user32.keybd_event(0x1B, 0, 0, 0)
        self.user32.keybd_event(0x1B, 0, 2, 0)

    def cerrar_dialogos(self, pid):
        closed = []
        for window in self.ventanas():
            if window["pid"] == pid and window["clase"] == "#32770":
                self.user32.PostMessageW(window["hwnd"], 0x0111, 2, 0)  # WM_COMMAND IDCANCEL
                closed.append(window["titulo"])
        return closed

    def _abrir_portapapeles(self):
        wait_for("acceso al portapapeles", lambda: bool(self.user32.OpenClipboard(None)), 5)

    def vaciar_portapapeles(self):
        self._abrir_portapapeles()
        try:
            check(self.user32.EmptyClipboard(), "No se pudo vaciar el portapapeles")
        finally:
            self.user32.CloseClipboard()

    def portapapeles(self):
        """Formatos presentes, texto Unicode y la imagen DIB convertida a PNG (si la hay)."""
        self._abrir_portapapeles()
        try:
            formats, ids, current = [], {}, 0
            while True:
                current = self.user32.EnumClipboardFormats(current)
                if not current:
                    break
                name = self.ctypes.create_unicode_buffer(128)
                standard = {1: "CF_TEXT", 2: "CF_BITMAP", 7: "CF_OEMTEXT", 8: "CF_DIB", 13: "CF_UNICODETEXT",
                            16: "CF_LOCALE", 17: "CF_DIBV5"}
                label = standard.get(current) or (name.value if self.user32.GetClipboardFormatNameW(current, name, 128) else str(current))
                formats.append(label)
                ids[label] = current
            result = {"formatos": formats, "texto": None, "imagen": None}
            if "CF_UNICODETEXT" in formats:
                data = self._bytes(13)
                result["texto"] = data.decode("utf-16-le", errors="replace").split("\x00", 1)[0]
            if "CF_DIB" in formats:
                result["imagen"] = self._dib(self._bytes(8))
            elif "PNG" in ids:
                data = self._bytes(ids["PNG"])
                info = leer_png(data[:data.rfind(b"IEND") + 8])
                result["imagen"] = {"width": info["width"], "height": info["height"], "formato": "PNG",
                                    "png": data[:data.rfind(b"IEND") + 8]}
            return result
        finally:
            self.user32.CloseClipboard()

    def _bytes(self, kind):
        handle = self.user32.GetClipboardData(kind)
        check(handle, f"El formato {kind} desapareció del portapapeles")
        pointer = self.kernel32.GlobalLock(handle)
        try:
            return self.ctypes.string_at(pointer, self.kernel32.GlobalSize(handle))
        finally:
            self.kernel32.GlobalUnlock(handle)

    def _dib(self, data):
        size, width, height, _, bits, compression = struct.unpack("<IiiHHI", data[:20])
        offset = size + (12 if compression == 3 and size == 40 else 0)
        detail = {"width": width, "height": abs(height), "bits": bits, "compression": compression}
        if bits in (24, 32) and compression in (0, 3):
            stride = ((width * bits + 31) // 32) * 4
            rgb = bgr_a_rgb(data[offset:], width, abs(height), stride, bits, height > 0)
            detail["png"] = escribir_png(width, abs(height), rgb)
        return detail

    def captura(self):
        metrics = [self.user32.GetSystemMetrics(index) for index in (76, 77, 78, 79)]
        left, top, width, height = metrics
        screen = self.user32.GetDC(None)
        memory = self.gdi32.CreateCompatibleDC(screen)
        bitmap = self.gdi32.CreateCompatibleBitmap(screen, width, height)
        previous = self.gdi32.SelectObject(memory, bitmap)
        try:
            copied = self.gdi32.BitBlt(memory, 0, 0, width, height, screen, left, top, 0x40CC0020)
            # GetDIBits pide que el mapa de bits ya no esté seleccionado en el contexto.
            self.gdi32.SelectObject(memory, previous)
            previous = None
            check(copied, "BitBlt falló")
            header = struct.pack("<IiiHHIIiiII", 40, width, -height, 1, 32, 0, 0, 0, 0, 0, 0)
            info = self.ctypes.create_string_buffer(header, 44)
            pixels = self.ctypes.create_string_buffer(width * height * 4)
            check(self.gdi32.GetDIBits(memory, bitmap, 0, height, pixels, info, 0) == height, "GetDIBits falló")
            return escribir_png(width, height, bgr_a_rgb(pixels.raw, width, height, width * 4, 32, False))
        finally:
            if previous:
                self.gdi32.SelectObject(memory, previous)
            self.gdi32.DeleteObject(bitmap)
            self.gdi32.DeleteDC(memory)
            self.user32.ReleaseDC(None, screen)


def powershell(script, timeout=40):
    """Windows PowerShell en STA, con el PSModulePath de la máquina (ver psmodulepath)."""
    encoded = base64.b64encode(("[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)\n" + script).encode("utf-16-le")).decode()
    result = subprocess.run(
        ["powershell.exe", "-NoProfile", "-NonInteractive", "-STA", "-ExecutionPolicy", "Bypass", "-EncodedCommand", encoded],
        capture_output=True, timeout=timeout, encoding="utf-8", errors="replace",
    )
    if result.returncode:
        raise RuntimeError(f"PowerShell: {result.stderr.strip()[-900:] or result.stdout.strip()[-900:]}")
    return result.stdout.strip()


EXPLORADOR = r"""
$folder = $env:QA_CARPETA; $file = $env:QA_ARCHIVO
$leaf = Split-Path -Leaf $folder; $name = Split-Path -Leaf $file; $stem = [IO.Path]::GetFileNameWithoutExtension($file)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [System.Windows.Automation.AutomationElement]; $T = [System.Windows.Automation.TreeScope]
$cabinet = [System.Windows.Automation.PropertyCondition]::new($A::ClassNameProperty, 'CabinetWClass')
$listType = [System.Windows.Automation.PropertyCondition]::new($A::ControlTypeProperty, [System.Windows.Automation.ControlType]::List)
$deadline = [DateTime]::UtcNow.AddSeconds([int]$env:QA_SEGUNDOS)
do {
  # Shell.Application da la carpeta y la selección exactas; un proceso elevado con UAC activo no ve las ventanas
  # del Explorador del escritorio, y entonces se leen por UI Automation (título de la carpeta y elementos seleccionados).
  $shell = @()
  try {
    foreach ($w in @((New-Object -ComObject Shell.Application).Windows())) {
      $item = [ordered]@{ hwnd = [int64]$w.HWND; carpeta = $null; seleccion = @() }
      try { $item.carpeta = [string]$w.Document.Folder.Self.Path } catch {}
      try { $item.seleccion = @($w.Document.SelectedItems() | ForEach-Object { [string]$_.Path }) } catch {}
      $shell += [pscustomobject]$item
    }
  } catch {}
  $metodo = $null
  if (@($shell | Where-Object { $_.carpeta -ieq $folder -and ($_.seleccion -icontains $file) }).Count) { $metodo = 'Shell.Application' }
  $uia = @()
  if (!$metodo) {
    foreach ($win in $A::RootElement.FindAll($T::Children, $cabinet)) {
      $sel = @()
      try {
        foreach ($list in $win.FindAll($T::Descendants, $listType)) {
          $pattern = $null
          if ($list.TryGetCurrentPattern([System.Windows.Automation.SelectionPattern]::Pattern, [ref]$pattern)) {
            $sel += @($pattern.Current.GetSelection() | ForEach-Object { [string]$_.Current.Name })
          }
        }
      } catch {}
      $uia += [pscustomobject]@{ hwnd = [int64]$win.Current.NativeWindowHandle; titulo = [string]$win.Current.Name; seleccion = @($sel) }
    }
    $hit = @($uia | Where-Object { $_.titulo.IndexOf($leaf, [StringComparison]::OrdinalIgnoreCase) -ge 0 -and (($_.seleccion -icontains $name) -or ($_.seleccion -icontains $stem)) })
    if ($hit.Count) { $metodo = 'UI Automation' }
  }
  if ($metodo -or !$file) { break }
  Start-Sleep -Milliseconds 300
} while ([DateTime]::UtcNow -lt $deadline)
ConvertTo-Json -InputObject ([ordered]@{ metodo = $metodo; encontrada = [bool]$metodo; shell = @($shell); uia = @($uia) }) -Depth 4 -Compress
"""


def psmodulepath():
    """Lanzado desde pwsh 7, Windows PowerShell 5.1 cargaría módulos de la 7 (selector-win.ps1, Shell.Application)."""
    import winreg

    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment") as key:
            os.environ["PSModulePath"] = os.path.expandvars(winreg.QueryValueEx(key, "PSModulePath")[0])
    except OSError:
        os.environ.pop("PSModulePath", None)


def explorador(archivo, segundos):
    # El Explorador da rutas absolutas: la carpeta de resultados puede venir relativa.
    archivo = Path(archivo).resolve()
    os.environ.update(QA_CARPETA=str(archivo.parent), QA_ARCHIVO=str(archivo), QA_SEGUNDOS=str(segundos))
    return json.loads(powershell(EXPLORADOR, timeout=segundos + 40))


class AppElevada(WebView2):
    """WebView2 de un proceso elevado solo acepta el puerto local de depuración por la política de HKLM."""

    def start(self):
        import ctypes
        import winreg

        self.elevated = bool(ctypes.windll.shell32.IsUserAnAdmin())
        self.policy = None
        port = control.free_port()
        if self.elevated:
            name = self.binary.name
            key = winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE, POLITICA, 0, winreg.KEY_SET_VALUE | winreg.KEY_WOW64_64KEY)
            with key:
                winreg.SetValueEx(key, name, 0, winreg.REG_SZ,
                                  f"--remote-debugging-port={port} --remote-debugging-address=127.0.0.1")
            self.policy = name
        original = control.free_port
        control.free_port = lambda: port
        try:
            super().start()
        finally:
            control.free_port = original

    def reconectar(self):
        """Abre otra conexión CDP y prueba qué responde: el navegador, un diálogo de JavaScript o la página."""
        from http.client import HTTPConnection

        info = {}
        host = self.debug_host or "127.0.0.1"
        connection = HTTPConnection(host, self.port, timeout=5)
        try:
            connection.request("GET", "/json/list")
            targets = [t for t in json.loads(connection.getresponse().read(256 * 1024)) if isinstance(t, dict)]
        finally:
            connection.close()
        info["targets"] = [self._describe_target(t) for t in targets[:6]]
        endpoint = next(filter(None, (self._packaged_target(t) for t in targets)), None)
        if not endpoint:
            info["error"] = "sin target de aiSuited"
            return info
        nueva = control.DevTools(self.port, endpoint, host=host)
        try:
            self.cdp.close()
        except Exception:
            pass
        self.cdp = nueva
        try:
            info["navegador"] = self.cdp.call("Browser.getVersion").get("product")
            # Page.enable avisa de un diálogo de JavaScript abierto antes de su propia respuesta.
            self.cdp.sequence += 1
            self.cdp.send(1, json.dumps({"id": self.cdp.sequence, "method": "Page.enable", "params": {}}).encode())
            eventos = []
            while True:
                message = self.cdp.message()
                if message.get("id") == self.cdp.sequence:
                    break
                if message.get("method") == "Page.javascriptDialogOpening":
                    eventos.append({k: message["params"].get(k) for k in ("type", "message")})
            info["dialogoJavaScript"] = eventos
            if eventos:
                self.cdp.call("Page.handleJavaScriptDialog", accept=False)
            self.cdp.call("Page.disable")
            value = self.cdp.call("Runtime.evaluate", expression="document.readyState+' '+document.hasFocus()",
                                  returnByValue=True)
            info["pagina"] = value["result"].get("value")
        except Exception as error:
            self.cdp.roto = True
            info["fallo"] = f"{type(error).__name__}: {error}"[:300]
        return info

    def reconectar_seguro(self):
        try:
            return self.reconectar()
        except Exception as error:
            return {"error": f"{type(error).__name__}: {error}"[:300]}

    def quitar_politica(self):
        if getattr(self, "policy", None):
            import winreg

            with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, POLITICA, 0, winreg.KEY_SET_VALUE | winreg.KEY_WOW64_64KEY) as key:
                winreg.DeleteValue(key, self.policy)
            self.policy = None


class Compartir:
    def __init__(self, ui, report, driver, desk, samples, salidas, lite):
        self.ui, self.report, self.driver, self.desk = ui, report, driver, desk
        self.samples, self.salidas, self.lite = samples, salidas, lite
        self.session = Session(ui, report, samples, lite)
        self.unico = None
        self.serie = None
        self.opciones = None

    def png(self, name):
        return self.report.screenshot(self.driver, name)

    def escritorio(self, name):
        """Captura de todo el escritorio (Explorador, menús del sistema). Es evidencia: si falla no tumba el paso."""
        filename = f"{name}.png"
        try:
            (self.report.directory / filename).write_bytes(self.desk.captura())
            return filename
        except Exception as error:
            return f"sin captura: {type(error).__name__}: {error}"[:200]

    def abrir(self):
        detail = self.session.open()
        nivel = subprocess.run(["whoami", "/groups"], capture_output=True, encoding="utf-8", errors="replace").stdout
        detail.update(
            procesoElevado=self.driver.elevated, puertoPorPoliticaHKLM=bool(self.driver.policy),
            nivel=(lambda m: m.group(1) if m else None)(re.search(r"\\(\w+) Mandatory Level", nivel)),
            escritorioConExplorador=any(w["clase"] == "Shell_TrayWnd" for w in self.desk.ventanas()),
        )
        return detail

    # Búsqueda por frases y Escenarios, sobre las cuatro manos de práctica.

    def preguntar(self, frase, esperado):
        self.ui.read("""const input=document.querySelector('#ask-input'); input.value=arguments[0];
                        input.dispatchEvent(new Event('input',{bubbles:true}));""", frase)
        self.ui.click("#ask-form button")
        result = wait_for(f"respuesta a «{frase}»", lambda: self.ui.visible("#ask-result button") and self.ui.text("#ask-result"))
        check(esperado in result, f"«{frase}»: se esperaba «{esperado}» y la app respondió {result!r}")
        return {"frase": frase, "respuesta": result.replace("\n", " · ")}

    def pulsar(self, texto, raiz="#study-dialog-body"):
        wait_for(f"botón {texto}", lambda: self.ui.read(
            """const button=[...document.querySelectorAll(arguments[0]+' button')].find(
                 b=>b.innerText.trim()===arguments[1] && !b.disabled && b.getClientRects().length);
               if(!button) return false; button.click(); return true;""", raiz, texto))

    def pantalla(self):
        """Estado visible de la app para el informe de una falla."""
        return self.ui.read("""const q=s=>document.querySelector(s), shown=s=>!!q(s)&&q(s).getClientRects().length>0;
            return {vista:document.documentElement.dataset.activeView, biblioteca:document.documentElement.dataset.library,
                    practica:shown('#practice-bar'), meta:q('#summary-meta')?.innerText,
                    dialogos:[...document.querySelectorAll('dialog[open]')].map(d=>d.id),
                    estado:q('#study-dialog-status')?.innerText, error:q('#summary-error')?.innerText,
                    foco:document.hasFocus(), visible:document.visibilityState};""")

    def busqueda(self):
        ui = self.ui
        # Las cuatro manos de ejemplo: con la biblioteca vacía hay un enlace; con manos, el mismo botón de Ayuda.
        ui.read("document.querySelectorAll('dialog[open]').forEach(d=>d.close())")
        if ui.visible("#ask-sample"):
            ui.click("#ask-sample")
        else:
            ui.read("document.querySelector('#practice-start').click()")
        wait_for("cuatro manos de práctica", lambda: ui.visible("#practice-bar") and ui.text("#summary-meta").startswith("4 "))
        if ui.visible("#tour-dialog[open]"):
            ui.click("#btn-tour-skip")
        consultas = [self.preguntar(*pair) for pair in (
            ("Muéstrame las manos donde pagué en el river y perdí.", "2 manos"),
            ("Ahora solo NLHE", "1 mano en la selección"),
            ("QQ+", "2 manos"),
            ("Manos donde hice call en el river y perdí", "2 manos"),
        )]
        captura = self.png("11-busqueda-frases")
        ui.click("#ask-result .primario")
        rows = wait_for("las dos manos perdidas", lambda: (lambda r: r if len(r) == 2 else None)(self.session.rows()))
        check({r["id"] for r in rows} == {"h1-a2fb405801", "h1-a2fb405802"}, f"Manos inesperadas: {rows}")
        return {"consultas": consultas, "manos": rows, "captura": captura}

    def escenarios(self):
        ui = self.ui
        ui.navigate("resumen")
        nombre = "Mi línea del río"
        self.preguntar("Manos donde hice call en el river y perdí.", "2 manos")
        self.pulsar("Guardar escenario", "#ask-result")
        ui.read("""const field=document.querySelector('.builder-form input'); field.value=arguments[0];
                   field.dispatchEvent(new Event('input',{bubbles:true}));""", nombre)
        self.pulsar("Guardar")
        wait_for("escenario guardado", lambda: ui.visible(".scenario-row"))
        self.pulsar("Revisar")
        self.pulsar("Compartir escenario")
        codigo = wait_for("código del escenario", lambda: ui.read("return document.querySelector('#scenario-share')?.value"))
        esperado = {"schema": "aiSuited.study-rule/v1", "kind": "filter", "name": nombre, "filter": {"riverCallLost": True}}
        check(json.loads(codigo) == esperado, f"Código inesperado: {codigo}")
        self.desk.vaciar_portapapeles()
        foco = self.desk.al_frente(self.driver.app.pid)
        ui.click("#study-dialog-body button.primario")
        estado = wait_for("aviso de copia", lambda: ui.text("#study-dialog-status"))
        check("copiado" in estado, f"La app no copió el escenario: {estado!r}")
        texto = wait_for("texto en el portapapeles de Windows", lambda: self.desk.portapapeles()["texto"], 5)
        check(texto == codigo, f"El portapapeles tiene otro texto: {texto!r}")
        captura = self.png("12-escenario-compartido")
        ui.click("#study-dialog header button")
        ui.click("#practice-end")
        wait_for("vuelta a la biblioteca propia", lambda: not ui.visible("#practice-bar") and ui.text("#summary-meta").startswith("5 "))
        return {"escenario": nombre, "codigo": esperado, "portapapeles": "CF_UNICODETEXT igual al código",
                "foco": foco, "captura": captura}

    # Compartir mano.

    def importar(self):
        # Si la búsqueda o Escenarios fallaron a medias, se vuelve a la biblioteca propia antes de importar.
        self.ui.read("const d=document.querySelector('#study-dialog'); if(d.open) d.close();")
        if self.ui.visible("#practice-bar"):
            self.ui.click("#practice-end")
            wait_for("fin de la práctica", lambda: not self.ui.visible("#practice-bar"))
        began = time.monotonic()
        dialog = self.ui.import_file(escribir_manos(self.samples))

        def counts():
            found = dict(re.findall(r"(Importadas|Duplicadas|Omitidas):\s*(\d+)", self.ui.text("#import-status")))
            return {k: int(v) for k, v in found.items()} if len(found) == 3 else None

        result = wait_for("aviso de importación", counts)
        check(result["Omitidas"] == 0 and result["Importadas"] + result["Duplicadas"] == 5, f"Importación: {result}")
        self.ui.navigate("manos")
        rows = wait_for("la mano larga en la lista", lambda: (lambda r: r if any(x["id"] == LARGA_ID for x in r) else None)(self.session.rows()))
        return {"dialogoNativo": dialog, "conteo": result, "manos": [r["id"] for r in rows],
                "segundos": round(time.monotonic() - began, 2)}

    def listo(self):
        return self.ui.read("""const save=document.querySelector('#spot-save');
            return !!save && !save.disabled && !!document.querySelector('.spot-preview canvas:not([hidden])');""")

    def elegir(self, selector, value):
        self.ui.read("""const node=document.querySelector(arguments[0]);
                        if(node.value!==String(arguments[1])){node.value=String(arguments[1]);node.dispatchEvent(new Event('change'));}""",
                     selector, value)
        time.sleep(0.2)
        wait_for("imagen lista", self.listo, 20)

    def lamina(self):
        return self.ui.read("""const c=document.querySelector('.spot-preview canvas');
            const pager=document.querySelector('.spot-pager');
            return {width:c.width,height:c.height,paginas:pager.hidden?1:Number(pager.querySelector('output').textContent.split('/')[1]),
                    guardar:document.querySelector('#spot-save').innerText.trim(),
                    estado:document.querySelector('#study-dialog-status')?.innerText.trim()||''};""")

    def preparar(self, decision, formato, varias=False):
        self.elegir("#spot-decision", decision)
        self.elegir("#spot-format", formato)
        state = self.lamina()
        check([state["width"], state["height"]] == list(FORMATOS[formato]), f"Tamaño inesperado: {state}")
        check((state["paginas"] > 1) == varias, f"Se esperaba {'una serie' if varias else 'una sola imagen'}: {state}")
        return state

    def esperar_fin(self, boton):
        return wait_for("fin de la acción", lambda: self.ui.read(
            """const b=document.querySelector(arguments[0]);
               return b && !b.disabled ? (document.querySelector('#study-dialog-status')?.innerText.trim()||'(sin aviso)') : null;""",
            boton), 30)

    def dialogo(self, modo, ruta):
        return self.driver._powershell("selector-win.ps1", "-HistoryPath", str(ruta), "-Mode", modo)

    def abrir_compartir(self):
        ui = self.ui
        ui.read(f'void openHand("{LARGA_ID}",999,true)')
        wait_for("replayer de la mano larga", lambda: ui.visible("#btn-share-hand") and not ui.read("return state.handLoading"))
        ui.click("#btn-share-hand")
        wait_for("primera imagen", self.listo, 20)
        self.opciones = ui.read("return [...document.querySelectorAll('#spot-decision option')].map(o=>o.value)")
        check("full" in self.opciones and len(self.opciones) > 2, f"Decisiones inesperadas: {self.opciones}")
        # Dato informativo para el contraste del botón principal (issue #37): texto sobre fondo sólido.
        contraste = ui.read("""const b=[...document.querySelectorAll('#study-dialog-body .spot-tools button.primario')]
                .find(x=>!x.hidden); if(!b) return null; const cs=getComputedStyle(b);
            const rgb=c=>(c.match(/[\\d.]+/g)||[]).map(Number);
            const lum=([r,g,bl])=>[r,g,bl].map(v=>{v/=255;return v<=0.03928?v/12.92:Math.pow((v+0.055)/1.055,2.4)})
              .reduce((s,v,i)=>s+v*[0.2126,0.7152,0.0722][i],0);
            const fg=rgb(cs.color),bg=rgb(cs.backgroundColor);
            const solid=bg.length===3||bg[3]===1;
            const ratio=solid?(Math.max(lum(fg),lum(bg))+0.05)/(Math.min(lum(fg),lum(bg))+0.05):null;
            return {boton:b.innerText.trim(),tema:document.documentElement.dataset.theme,color:cs.color,fondo:cs.backgroundColor,
                    degradado:cs.backgroundImage==='none'?null:cs.backgroundImage.slice(0,160),
                    contraste:ratio&&Math.round(ratio*100)/100};""")
        return {"decisiones": self.opciones, "lamina": self.lamina(), "contrasteBotonPrincipal": contraste,
                "captura": self.png("13-compartir-mano")}

    def guardar_png(self):
        self.preparar(self.opciones[0], 0)
        carpeta = self.salidas / "Manos compartidas ñ"
        carpeta.mkdir(parents=True)
        escrito = carpeta / "mano compartida"
        inicio = time.time()
        self.ui.click("#spot-save")
        titulo, _, dialogo = self.dialogo("guardar", escrito).partition("\n")
        estado = self.esperar_fin("#spot-save")
        archivos = sorted(p.name for p in carpeta.iterdir())
        check(estado == "Imagen guardada.", f"Aviso tras guardar: {estado!r}; archivos: {archivos}")
        destino = carpeta / "mano compartida.png"
        if archivos != [destino.name]:
            nuevos = self.png_nuevos(inicio)
            # Si el PNG quedó en otra carpeta, Mostrar en carpeta se prueba igual con el archivo que guardó la app.
            fuera = [Path(n) for n in nuevos if Path(n).parent != self.report.directory]
            if len(fuera) == 1:
                self.unico = fuera[0]
            check(False, f"Se esperaba solo «{destino.name}» y hay {archivos}; diálogo: {dialogo}; PNG nuevos: {nuevos}")
        info = leer_png(destino.read_bytes())
        check((info["width"], info["height"]) == FORMATOS[0] and info["distinctSamples"] > 8, f"PNG guardado: {info}")
        self.unico = destino
        return {"dialogoNativo": titulo, "nombreEscrito": escrito.name, "archivo": destino.name, "png": info,
                "aviso": estado, "captura": self.png("14-png-guardado")}

    def png_nuevos(self, desde):
        """PNG escritos después de «desde» en las carpetas donde un diálogo podría haberlos dejado."""
        home = Path.home()
        raices = [home / n for n in ("Documents", "Pictures", "Desktop", "Downloads")]
        raices += [self.samples, self.salidas.parent, Path(os.environ.get("TEMP", home)), Path.cwd()]
        vistos = []
        for raiz in raices:
            pendientes = [(raiz, 0)]
            while pendientes and len(vistos) < 20:
                carpeta, nivel = pendientes.pop()
                try:
                    with os.scandir(carpeta) as entradas:
                        for e in entradas:
                            if e.is_dir(follow_symlinks=False) and nivel < 4:
                                pendientes.append((Path(e.path), nivel + 1))
                            elif e.name.lower().endswith(".png") and e.stat().st_mtime >= desde - 1:
                                vistos.append(e.path)
                except OSError:
                    continue
        return sorted(set(vistos))

    def revelar(self, archivo, captura):
        check(archivo, "No hay un archivo guardado que mostrar")
        antes = {w["hwnd"] for w in self.desk.exploradores()}
        check(self.ui.visible("#spot-reveal"), "Falta el botón Mostrar en carpeta tras guardar")
        self.ui.click("#spot-reveal")
        result = explorador(archivo, 20)
        imagen = self.escritorio(captura)
        estado = self.esperar_fin("#spot-reveal")
        nuevas = [w for w in self.desk.exploradores() if w["hwnd"] not in antes]
        control_shell = None
        if not result["encontrada"]:
            # ¿Este escritorio deja seleccionar el archivo? Se prueba la llamada del Shell desde la prueba.
            try:
                llamada = self.desk.seleccionar_con_shell(archivo)
                control_shell = {"llamada": llamada, **explorador(archivo, 10)}
            except Exception as error:
                control_shell = {"error": f"{type(error).__name__}: {error}"[:200]}
            nuevas = [w for w in self.desk.exploradores() if w["hwnd"] not in antes]
        try:
            check(result["encontrada"], f"El Explorador no mostró {archivo.name} seleccionado en «{archivo.parent.name}». "
                  f"Ventanas nuevas: {nuevas}; lectura: {result}; aviso: {estado!r}; control con el Shell: {control_shell}")
            check(estado == "(sin aviso)", f"Aviso de la app: {estado!r}")
        finally:
            self.desk.cerrar(nuevas)
        return {"carpeta": str(archivo.parent), "seleccion": archivo.name, "comprobadoCon": result["metodo"],
                "ventanas": nuevas, "capturaEscritorio": imagen}

    def mostrar_en_carpeta(self):
        return self.revelar(self.unico, "15-explorador-png")

    def copiar(self):
        ui = self.ui
        ui.read("""if(!window.__qaCopia){window.__qaCopia=true;const c=navigator.clipboard;
                   if(c&&c.write){const original=c.write.bind(c);Object.defineProperty(c,'write',{configurable:true,value:async items=>{
                     window.__qaVia='web: llamada';
                     try{const r=await original(items);window.__qaVia='web: ok';return r;}
                     catch(e){window.__qaVia='web: '+e.name+': '+e.message;throw e;}}});}}""")
        pruebas = []
        for formato in (0, 2):
            self.preparar(self.opciones[0], formato)
            self.desk.vaciar_portapapeles()
            foco = self.desk.al_frente(self.driver.app.pid)
            ui.read("window.__qaVia='sin portapapeles web'")
            foco["documentoConFoco"] = ui.read("return document.hasFocus()")
            ui.click("#spot-copy")
            estado = self.esperar_fin("#spot-copy")
            via = ui.read("return window.__qaVia")
            prueba = {"formato": FORMATOS[formato], "aviso": estado, "via": via, "foco": foco}
            pruebas.append(prueba)
            check(estado == "Imagen copiada.", f"Copiar imagen {FORMATOS[formato]}: {prueba}")
            clip = wait_for("imagen en el portapapeles de Windows", lambda: (lambda c: c if c["imagen"] else None)(self.desk.portapapeles()), 5)
            imagen = clip["imagen"]
            prueba.update(formatos=clip["formatos"], dib={k: v for k, v in imagen.items() if k != "png"})
            if "png" in imagen:
                name = f"16-portapapeles-{imagen['width']}x{imagen['height']}.png"
                (self.report.directory / name).write_bytes(imagen["png"])
                prueba["evidencia"] = name
            check((imagen["width"], imagen["height"]) == FORMATOS[formato], f"Dimensiones en el portapapeles: {prueba}")
        return {"pruebas": pruebas}

    def guardar_serie(self):
        self.elegir("#spot-decision", "full")
        for formato in (1, 2, 0):
            self.elegir("#spot-format", formato)
            if self.lamina()["paginas"] > 1:
                break
        state = self.preparar("full", formato, varias=True)
        check(state["guardar"] == "Guardar todos los PNG", f"Botón de serie: {state}")
        carpeta = self.salidas / "Serie de la mano"
        carpeta.mkdir(parents=True)
        inicio = time.time()
        self.ui.click("#spot-save")
        titulo = self.dialogo("carpeta", carpeta)
        estado = self.esperar_fin("#spot-save")
        nuevas = sorted(carpeta.iterdir())
        if not nuevas:
            primeras = [Path(n) for n in self.png_nuevos(inicio) if Path(n).name == "aiSuited-001.png"]
            if len(primeras) == 1:
                self.serie = primeras[0]
            check(False, f"La serie no quedó en «{carpeta.name}» (aviso {estado!r}); primeras imágenes nuevas: {primeras}")
        check(estado == "Imágenes guardadas.", f"Aviso tras guardar la serie: {estado!r}; contenido: {[p.name for p in nuevas]}")
        check(len(nuevas) == 1 and nuevas[0].is_dir() and nuevas[0].name.startswith("aiSuited-"),
              f"Se esperaba una carpeta aiSuited-… y hay {[p.name for p in nuevas]}")
        archivos = sorted(nuevas[0].iterdir())
        esperados = [f"aiSuited-{i:03}.png" for i in range(1, state["paginas"] + 1)]
        check([p.name for p in archivos] == esperados, f"Archivos de la serie: {[p.name for p in archivos]} ≠ {esperados}")
        pngs = [leer_png(p.read_bytes()) for p in archivos]
        check(all((p["width"], p["height"]) == FORMATOS[formato] for p in pngs), f"Tamaños de la serie: {pngs}")
        check(len({p.read_bytes() for p in archivos}) == len(archivos), "Hay imágenes repetidas en la serie")
        self.serie = archivos[0]
        return {"dialogoNativo": titulo, "formato": FORMATOS[formato], "carpeta": nuevas[0].name,
                "archivos": [p.name for p in archivos], "aviso": estado, "captura": self.png("17-serie-guardada")}

    def mostrar_serie(self):
        return self.revelar(self.serie, "18-explorador-serie")

    def menu_compartir(self):
        ui = self.ui
        self.preparar(self.opciones[0], 1)
        oferta = ui.read("""const file=new File([new Uint8Array([137,80,78,71])],'aiSuited.png',{type:'image/png'});
            let archivos=null; try{archivos=navigator.canShare?navigator.canShare({files:[file]}):null}catch(e){archivos='error: '+e.name}
            const b=document.querySelector('#spot-share');
            return {share:typeof navigator.share, canShare:typeof navigator.canShare, archivos,
                    boton:!b.hidden, texto:b.innerText.trim()};""")
        if not oferta["boton"]:
            return {"ofrecido": False, **oferta, "nota": "WebView2 no ofrece el menú de compartir del sistema; quedan Guardar PNG y Copiar imagen."}
        ui.read("""window.__qaShare='sin llamar';const original=navigator.share.bind(navigator);
            Object.defineProperty(navigator,'share',{configurable:true,value:data=>{window.__qaShare='abierto';
              return original(data).then(r=>{window.__qaShare='resuelto';return r},
                                          e=>{window.__qaShare='rechazado: '+e.name+': '+e.message;throw e});}});""")
        antes = {w["hwnd"] for w in self.desk.ventanas()}
        self.desk.al_frente(self.driver.app.pid)
        ui.click("#spot-share")
        time.sleep(4)
        nuevas = [w for w in self.desk.ventanas() if w["hwnd"] not in antes]
        imagen = self.escritorio("19-menu-compartir")
        resultado = ui.read("return window.__qaShare")
        self.desk.escape()
        try:
            wait_for("cierre del menú", lambda: ui.read("return window.__qaShare") != "abierto", 6)
        except TimeoutError:
            pass
        detail = {"ofrecido": True, **oferta, "trasAbrir": resultado, "ventanasNuevas": nuevas,
                  "trasEscape": ui.read("return window.__qaShare"), "capturaEscritorio": imagen}
        check(not resultado.startswith("rechazado") or "AbortError" in resultado, f"El menú de compartir falló: {detail}")
        check(nuevas or resultado == "resuelto", f"No apareció el menú de compartir de Windows: {detail}")
        return detail


def run(binary, results, lite):
    if lite:
        control.APP_IDENTIFIER = LITE_IDENTIFIER
    report = Report(results, binary)
    report.data.update(edition="lite" if lite else "aisuited", suite="compartir-windows",
                       fixture="4 manos sintéticas de PokerStars y una mano sintética de seis jugadores")
    salidas = results / "archivos"
    status = "passed"
    with tempfile.TemporaryDirectory(prefix="perfil-", dir=results, ignore_cleanup_errors=True) as temporary:
        profile = Path(temporary)
        try:
            driver = AppElevada(binary, profile, results)
            desk = Escritorio()
        except Exception as error:
            report.data.update(status="failed", error=f"{type(error).__name__}: {error}")
            report.flush()
            return False
        suite = Compartir(UI(driver), report, driver, desk, profile / "muestras", salidas, lite)
        # Si falla un paso marcado como requisito, la prueba se detiene; los demás se prueban aunque falle otro.
        steps = [
            ("apertura", suite.abrir, True),
            ("saltar_tour", suite.session.skip_tour, True),
            ("importar_mano_larga_nativo", suite.importar, True),
            ("compartir_abrir", suite.abrir_compartir, True),
            ("guardar_png_sin_extension", suite.guardar_png, False),
            ("mostrar_en_carpeta_png", suite.mostrar_en_carpeta, False),
            ("copiar_imagen", suite.copiar, False),
            ("guardar_serie_en_carpeta", suite.guardar_serie, False),
            ("mostrar_en_carpeta_serie", suite.mostrar_serie, False),
            ("menu_nativo_compartir", suite.menu_compartir, False),
            ("busqueda_por_frases", suite.busqueda, False),
            ("escenarios_guardar_y_compartir", suite.escenarios, False),
        ]
        try:
            for key, action, required in steps:
                if getattr(driver.cdp, "roto", False):
                    report.data.setdefault("reconexiones", []).append({"antesDe": key, **driver.reconectar_seguro()})
                    report.flush()
                TRAZA.clear()
                try:
                    report.stage(key, action)
                except Exception as error:
                    status = "failed"
                    step = report.data["steps"][-1]
                    step["ubicacion"] = [f"{Path(f.filename).name}:{f.lineno} {f.name}"
                                         for f in traceback.extract_tb(error.__traceback__)[-4:]]
                    step["trazaCDP"] = list(TRAZA)[-6:]
                    step["captura"] = suite.escritorio(f"fallo-{key}")
                    if getattr(driver.cdp, "roto", False):
                        step["recuperacion"] = driver.reconectar_seguro()
                    for label, read in (("pantalla", suite.pantalla), ("texto", lambda: driver.evaluate(
                            "return (document.querySelector('#study-dialog[open]')||document.body).innerText.slice(0,1200);"))):
                        try:
                            step[label] = read()
                        except Exception as diagnostic:
                            step[label] = f"{type(diagnostic).__name__}: {diagnostic}"[:300]
                    try:
                        closed = desk.cerrar_dialogos(driver.app.pid) if driver.app else []
                        if closed:
                            step["dialogosCerrados"] = closed
                    except Exception as diagnostic:
                        step["diagnostico"] = str(diagnostic)[:300]
                    print("      " + json.dumps({k: step.get(k) for k in ("ubicacion", "trazaCDP", "recuperacion", "pantalla")},
                                                ensure_ascii=False), flush=True)
                    report.flush()
                    if required:
                        report.data["error"] = f"{key}: {type(error).__name__}: {error}"
                        break
        finally:
            try:
                driver.stop()
            except Exception as error:
                report.data["cleanupError"] = str(error)[:500]
                status = "failed"
            finally:
                driver.quitar_politica()
            completed = {step["name"] for step in report.data["steps"]}
            report.data["steps"].extend({"name": key, "status": "not_run"} for key, _, _ in steps if key not in completed)
            report.data["status"] = status
            report.data["finishedAt"] = datetime.now(timezone.utc).isoformat()
            report.flush()
    return status == "passed"


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--binary", type=Path, help="Ejecutable instalado de aiSuited o aiSuited Lite")
    parser.add_argument("--results", type=Path, help="Carpeta de resultados nueva o vacía")
    parser.add_argument("--lite", action="store_true", help="El ejecutable es aiSuited Lite")
    parser.add_argument("--solo-manos", type=Path, metavar="CARPETA", help="Solo escribe el historial sintético y termina")
    options = parser.parse_args()
    if options.solo_manos:
        print(escribir_manos(options.solo_manos))
        return 0
    if sys.platform != "win32":
        parser.error("Esta prueba requiere Windows")
    psmodulepath()
    if not options.binary or not options.results:
        parser.error("Indica --binary y --results")
    binary = options.binary.resolve()
    if not binary.is_file():
        parser.error(f"No existe {binary}")
    results = options.results.resolve()
    results.mkdir(parents=True, exist_ok=True)
    if any(results.iterdir()):
        parser.error(f"La carpeta de resultados ya tiene archivos: {results}")
    ok = run(binary, results, options.lite)
    print(results / "resultado.json", flush=True)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
