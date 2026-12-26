"""Windows at 100% scaling. Local fixtures and messages to our test HWNDs only."""
import ctypes as c
import http.server
import json
import os
import sqlite3
import subprocess
import threading
import time
from urllib.parse import urlsplit
from ctypes.wintypes import POINT

from windows_smoke import ROOT, crowded_profile, user, wait, window


class Site(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        name = urlsplit(self.path).path[1:]
        self.send_response(200)
        self.send_header('Content-Type', 'text/html')
        self.send_header('Cache-Control', 'no-store')
        self.end_headers()
        if name == 'favicon.ico':
            return
        self.wfile.write(b"""<title>Window test</title><script>
        const name = location.pathname.slice(1);
        const db = indexedDB.open('test',1);
        db.onupgradeneeded = () => db.result.createObjectStore('login');
        db.onsuccess = async () => {
          const cache = await caches.open('sites');
          const prev = await cache.match('/state');
          const value = prev ? await prev.text() : null;
          const read = db.result.transaction('login').objectStore('login').get('account');
          read.onsuccess = async () => {
            const data = [document.cookie, localStorage.getItem('account'),read.result,value];
            if (name.endsWith('set')) {
              document.cookie='login='+name+'; Path=/; Max-Age=3600';
              localStorage.setItem('account',name);
              db.result.transaction('login','readwrite').objectStore('login').put(name,'account');
              await cache.put('/state', new Response(name));
            }
            await fetch('/report/'+name,{method:'POST',body:JSON.stringify(data)});
          };
        };</script>""")

    def do_POST(self):
        result = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        self.send_response(204)
        self.end_headers()
        self.server.reports[self.path.split('/')[-1]] = result


def handles(pid):
    found = set()

    @c.WINFUNCTYPE(c.c_bool, c.c_void_p, c.c_void_p)
    def visit(hwnd, _):
        owner = c.c_ulong()
        user.GetWindowThreadProcessId(hwnd, c.byref(owner))
        if owner.value == pid and user.IsWindowVisible(hwnd):
            title = c.create_unicode_buffer(80)
            user.GetWindowTextW(hwnd, title, 80)
            if 'Mugi' in title.value:
                found.add(hwnd)
        return True

    user.EnumWindows(visit, 0)
    return found


def click(hwnd, x, y):
    for msg in (512, 513, 514):
        user.SendMessageW(hwnd, msg, int(msg == 513), x + (y << 16))
        time.sleep(.03)
    time.sleep(.35)


def close(hwnd):
    user.PostMessageW(hwnd, 16, 0, 0)
    wait(lambda: not user.IsWindow(hwnd))
    time.sleep(.3)


def exercise(server):
    profile = crowded_profile()
    root = profile / 'Mugi'
    print(profile, flush=True)
    env = dict(os.environ, LOCALAPPDATA=str(profile), APPDATA=str(profile), TEMP=str(profile), TMP=str(profile))
    exe = os.environ.get('MUGI_SMOKE_EXE', ROOT / 'target/debug/mugi.exe')
    base = f'http://127.0.0.1:{server.server_port}/'
    log = profile / 'windows.log'
    with log.open('wb') as out:
        app = subprocess.Popen([exe, base+'normal-set'], env=env, stderr=out)

    def new(hwnd, private):
        before = handles(app.pid)
        click(hwnd, 20, 24)
        click(hwnd, 85, 134 if private else 98)
        child = wait(lambda: next(iter(handles(app.pid) - before), None))
        title = c.create_unicode_buffer(80)
        user.GetWindowTextW(child, title, 80)
        print('Opened', child, title.value, flush=True)
        assert ('无痕' in title.value) == private
        time.sleep(.65)
        return child

    def report(name, expected=None, hwnd=None, new_tab=False):
        if hwnd:
            if new_tab:
                click(hwnd, 75, 80)
            else:
                click(hwnd, 700, 24)
            for char in base + name:
                user.SendMessageW(hwnd, 258, ord(char), 1)
            time.sleep(.15)
            user.PostMessageW(hwnd, 256, 13, 1)
            user.PostMessageW(hwnd, 257, 13, 1)
        values = wait(lambda: server.reports.get(name), 18)
        print(name, values, flush=True)
        assert values == ['login='+expected if expected else '', expected, expected, expected]

    def normal_state():
        with sqlite3.connect((root / 'spaces/space-1/state.sqlite3').as_uri()+'?mode=ro', uri=True) as db:
            return db.execute('SELECT body FROM session WHERE id=1').fetchone()[0]

    try:
        first = wait(lambda: window(app.pid))
        report('normal-set')
        time.sleep(1)
        before = normal_state(), (root / 'spaces.toml').read_bytes()
        p1 = new(first, True)
        report('private-set', hwnd=p1)
        report('private-tab', 'private-set', p1, new_tab=True)
        p2 = new(p1, True)
        report('private-two', 'private-set', p2)
        close(p1)
        report('private-alive', 'private-set', p2)
        close(p2)
        wait(lambda: not list(profile.glob('Mugi-InPrivate-*')))
        p3 = new(first, True)
        report('private-fresh', hwnd=p3)
        assert before == (normal_state(), (root / 'spaces.toml').read_bytes())
        second = new(first, False)
        report('normal-two', 'normal-set', second)
        wait(lambda: all(x in normal_state() for x in (b'normal-set', b'normal-two')))
        # At y=25 the top toolbar belongs to GPUI. In sidebar mode the
        # WebView child extends into that same strip.
        def top_toolbar(hwnd):
            return user.RealChildWindowFromPoint(hwnd, POINT(600, 25)) == hwnd
        assert top_toolbar(first) and top_toolbar(second)
        click(first, 1020, 25)
        wait(lambda: not top_toolbar(first))
        time.sleep(.5)
        assert top_toolbar(second)
        print('Independent toolbar positions passed', flush=True)
        close(first)
        report('normal-alive', 'normal-set', second)
        close(second)
        assert handles(app.pid) == {p3}
        subprocess.run([exe, base+'external'], env=env, timeout=10, check=True)
        report('external', 'normal-set')
        ordinary = wait(lambda: next(iter(handles(app.pid)-{p3}), None))
        close(ordinary)
        close(p3)
        assert app.wait(12) == 0
        assert not list(profile.glob('Mugi-InPrivate-*'))
        assert log.read_text(errors='replace').count('InPrivate verified') >= 4
        assert b'private-' not in normal_state()
        assert b'normal-alive' in normal_state() and b'external' in normal_state()
        assert len(list((root / 'spaces').iterdir())) == 16
        print('Window lifetime, persistence, isolation and cleanup passed')
    finally:
        for hwnd in handles(app.pid):
            user.PostMessageW(hwnd, 16, 0, 0)
        app.wait(15)


if __name__ == '__main__':
    with http.server.ThreadingHTTPServer(('127.0.0.1', 0), Site) as server:
        server.reports = {}
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            exercise(server)
        finally:
            server.shutdown()
