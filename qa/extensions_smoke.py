"""Online extension smoke. Windows 100% scaling, Python 3.11+, Pillow, websockets.

Installs the three signed store packages in a new test profile. Only the copy of
Mugi in that directory opens a loopback WebView2 debugger. No desktop input.
"""
import ctypes as c
import http.server
import json
import os
import re
import shutil
import socket
import subprocess
import threading
import time
import urllib.request

from PIL import Image
from websockets.sync.client import connect
from windows_smoke import ROOT, RECT, crowded_profile, user, wait, window


class Site(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(b"<title>Extension test</title><body>Local page</body>")


def exercise(base, profile, mode='install'):
    print(mode, profile, flush=True)
    exe = profile / 'extension-test.exe'
    shutil.copy2(os.environ.get('MUGI_SMOKE_EXE', ROOT / 'target/debug/mugi.exe'), exe)
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        port = sock.getsockname()[1]
    env = dict(os.environ, LOCALAPPDATA=str(profile), APPDATA=str(profile),
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f'--remote-debugging-port={port}')
    with (profile / f'{mode}.log').open('wb') as log:
        app = subprocess.Popen([exe, base], env=env, stderr=log)
    hwnd = wait(lambda: window(app.pid))

    def click(x, y):
        for msg in (512, 513, 514):
            user.SendMessageW(hwnd, msg, int(msg == 513), x + (y << 16))
            time.sleep(.02)
        time.sleep(.35)

    def frame():
        rect = RECT()
        user.GetClientRect(hwnd, c.byref(rect))
        w, h = rect.right, rect.bottom
        assert (w, h) == (1260, 800)
        g = c.windll.gdi32
        dc = user.GetDC(hwnd)
        mem = g.CreateCompatibleDC(dc)
        bm = g.CreateCompatibleBitmap(dc, w, h)
        old = g.SelectObject(mem, bm)
        try:
            user.PrintWindow(hwnd, mem, 3)
            buf = c.create_string_buffer(w * h * 4)
            g.GetBitmapBits(bm, len(buf), buf)
            return Image.frombytes('RGB', (w, h), buf.raw, 'raw', 'BGRX')
        finally:
            g.SelectObject(mem, old)
            g.DeleteObject(bm)
            g.DeleteDC(mem)
            user.ReleaseDC(hwnd, dc)

    def buttons(x):
        # Scan the left padding of primary buttons. The panel moves when the
        # Tampermonkey compatibility note appears and while downloading.
        img = frame()
        if img.getpixel((355, 400)) != img.getpixel((355, 404)) or not 48 <= img.getpixel((355, 400))[0] <= 64:
            return []
        ys = [y for y in range(240, 680) if min(img.getpixel((x, y))) > 210]
        return [y + 13 for y in ys if y - 1 not in ys and all(y + i in ys for i in range(25))]

    def settings():
        click(20, 24)
        click(75, 277)
        click(818, 243)

    def page(fragment):
        try:
            with urllib.request.urlopen(f'http://127.0.0.1:{port}/json/list', timeout=2) as r:
                return next((p for p in json.load(r) if p['type'] == 'page' and fragment in p['url']), None)
        except OSError:
            return None

    def evaluate(p, code):
        with connect(p['webSocketDebuggerUrl'], open_timeout=5) as ws:
            ws.send(json.dumps(dict(id=1, method='Runtime.evaluate', params=dict(
                expression=code, awaitPromise=True, returnByValue=True))))
            while True:
                r = json.loads(ws.recv(timeout=6))
                if r.get('id') == 1:
                    return r['result']['result'].get('value')

    try:
        wait(lambda: page(base), 30)
        time.sleep(1)
        if mode == 'legacy':
            return
        def local_page():
            # First-run tabs arrive asynchronously. Only click sidebar rows
            # in this disposable window and verify visibility before proceeding.
            for i in range(6):
                if evaluate(page(base), 'document.visibilityState') == 'visible':
                    return
                click(86, 255 + i * 38)
            raise AssertionError('Local tab did not become visible')

        catalog = profile / 'Mugi/extensions/installed.json'
        for i in range(3 if mode == 'install' else 0):
            local_page()
            settings()
            rows = buttons(815)
            assert len(rows) == 3 - i, rows
            click(846, rows[0])
            def installed():
                if not buttons(657) and not 48 <= frame().getpixel((355, 400))[0] <= 64:
                    time.sleep(1)
                    settings()
                return len(buttons(657)) == i + 1
            wait(installed, 220)
            entry = json.loads(catalog.read_bytes())[-1]
            assert entry['enabled']
            print(entry['name'], entry['version'], flush=True)
            click(75, 600)
            time.sleep(2)
        local_page()
        click(335, 24)
        time.sleep(1.5)
        popups = ['/popup.html', '/adblock-button-popup.html', '/action.html']
        if mode != 'install':
            popups = popups[:1]
        for i, popup in enumerate(popups):
            settings()
            rows = buttons(657)
            assert len(rows) == len(popups), rows
            click(677, rows[i])
            target = wait(lambda: page(popup))
            wait(lambda: evaluate(target, 'document.body?.innerText.length > 15'))
            assert evaluate(target, "JSON.parse(sessionStorage.getItem('mugi.tab')).url") == base
            if mode != 'install':
                assert evaluate(target, "chrome.storage.local.get('migrationTest')") == {'migrationTest': 'keep'}
            print('Bound to local page', popup, flush=True)
            click(75, 600)
            wait(lambda: not page(popup))
    except Exception:
        frame().save(profile / 'failure.png')
        raise
    finally:
        user.PostMessageW(hwnd, 16, 0, 0)
        app.wait(12)


def upgrade(base, packages):
    # Give WebView2 the same store ID at a different path, with no Mugi
    # action page. Only the WebView2 profile survives from the older build.
    entry = json.loads((packages / 'installed.json').read_bytes())[0]
    key = entry['key']
    legacy, upgraded = crowded_profile(), crowded_profile()
    for profile in (legacy, upgraded):
        folder = profile / 'Mugi/extensions'
        folder.mkdir()
        (folder / 'installed.json').write_text(json.dumps([entry]))
    old = legacy / 'Mugi/extensions' / key
    old.mkdir()
    manifest = json.loads((packages / key / 'manifest.json').read_bytes())
    (old / 'manifest.json').write_text(json.dumps(dict(
        name='Legacy extension', manifest_version=3, version=entry['version'], key=manifest['key'],
        permissions=['storage'], background=dict(service_worker='background.js'))))
    (old / 'background.js').write_text(
        "chrome.runtime.onInstalled.addListener(() => chrome.storage.local.set({migrationTest:'keep'}))")
    exercise(base, legacy, 'legacy')
    # The browser can outlive the GPUI process and rename profile files at exit.
    log = (legacy / 'legacy.log').read_text(encoding='utf8', errors='replace')
    pids = set(re.findall(r'\bready id=\d+ .*pid=(\d+)', log))
    assert pids, 'No WebView2 process in the legacy profile log'
    kernel = c.windll.kernel32
    kernel.OpenProcess.restype = c.c_void_p
    for pid in pids:
        handle = kernel.OpenProcess(0x00100000, False, int(pid))  # SYNCHRONIZE
        if handle:
            try:
                assert kernel.WaitForSingleObject(c.c_void_p(handle), 12000) == 0, 'WebView2 still running'
            finally:
                kernel.CloseHandle(c.c_void_p(handle))
    webview = 'Mugi/spaces/space-1/webview'
    shutil.copytree(legacy / webview, upgraded / webview)
    shutil.copytree(packages / key, upgraded / 'Mugi/extensions' / key)
    worker = upgraded / 'Mugi/extensions' / key / 'mugi-worker.js'
    expected = worker.read_bytes()
    worker.write_bytes(b'// previous bridge\n' + expected)
    exercise(base + '?upgrade', upgraded, 'upgrade')
    assert worker.read_bytes() == expected, 'Worker bridge was not updated'
    updated = worker.stat().st_mtime_ns
    binding = upgraded / 'Mugi/spaces/space-1' / f'extension-{key}.json'
    registered = binding.stat().st_mtime_ns
    exercise(base + '?restart', upgraded, 'restart')
    assert worker.stat().st_mtime_ns == updated, 'Unexpected bridge rewrite on restart'
    assert binding.stat().st_mtime_ns == registered, 'Unexpected re-registration on restart'
    print('Legacy path migrated, settings preserved and restart passed', flush=True)


if __name__ == '__main__':
    with http.server.ThreadingHTTPServer(('127.0.0.1', 0), Site) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            base = f'http://127.0.0.1:{server.server_port}/'
            profile = crowded_profile()
            exercise(base, profile)
            upgrade(base, profile / 'Mugi/extensions')
        finally:
            server.shutdown()
