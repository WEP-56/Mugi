"""Exercise refresh on a fast local page in both layouts, at 100% Windows scaling."""
import http.server
import os
import subprocess
import threading
import time
from windows_smoke import ROOT, crowded_profile, user, wait, window, seen


class Page(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        seen.append(self.path)
        self.send_response(200)
        self.send_header('Cache-Control', 'no-store')
        self.send_header('Content-Type', 'text/html')
        self.end_headers()
        self.wfile.write(b'<title>Refresh</title>Reload test')


def exercise(url, mode, x, y):
    profile = crowded_profile()
    print(mode, profile)
    index = profile / 'Mugi/spaces.toml'
    index.write_text(index.read_text().replace('"Top"', f'"{mode}"'))
    seen.clear()
    exe = os.environ.get('MUGI_SMOKE_EXE', ROOT / 'target/debug/mugi.exe')
    env = dict(os.environ, LOCALAPPDATA=str(profile), APPDATA=str(profile), RUST_BACKTRACE='1')
    log = profile / 'refresh.log'
    with log.open('wb') as stderr:
        app = subprocess.Popen([exe, url], env=env, stderr=stderr)
    hwnd = wait(lambda: window(app.pid))
    try:
        wait(lambda: '/' in seen)
        time.sleep(.8)
        for action in ('click', 'click', 'F5'):
            count = seen.count('/')
            if action == 'click':
                for msg in (512, 513, 514):
                    user.PostMessageW(hwnd, msg, int(msg == 513), x + (y << 16))
                    time.sleep(.02)
            else:
                user.PostMessageW(hwnd, 256, 0x74, 1)
                user.PostMessageW(hwnd, 257, 0x74, 1)
            wait(lambda: seen.count('/') > count or app.poll() is not None, 4)
            # Repeat while the 360 ms rotation is still running, then let it settle.
            time.sleep(.16 if action == 'click' else .5)
            assert app.poll() is None and user.IsWindow(hwnd), action
            assert seen.count('/') == count + 1, seen
            print(mode, action, 'passed')
    finally:
        if app.poll() is None:
            user.PostMessageW(hwnd, 16, 0, 0)
        if app.wait(8):
            print(log.read_text(errors='replace')[:3600])


with http.server.ThreadingHTTPServer(('127.0.0.1', 0), Page) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    url = f'http://127.0.0.1:{server.server_port}/'
    try:
        exercise(url, 'Top', 335, 24)
        exercise(url, 'Sidebar', 113, 31)
    finally:
        server.shutdown()
