"""Two 1100px windows at 100% DPI. Sends messages to the fixture only."""
import ctypes as c
import http.server
import json
import os
import sqlite3
import subprocess
import threading
import time
from ctypes.wintypes import POINT, RECT

from windows_smoke import ROOT, crowded_profile, user, wait, window
from windows_privacy_smoke import click, handles


class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header('Content-Type','text/html')
        self.end_headers()
        self.wfile.write(b'<title>Local bookmark</title>')
        self.server.paths.add(self.path)


def place(hwnd, x):
    frame, client = RECT(), RECT()
    user.GetWindowRect(hwnd, c.byref(frame))
    user.GetClientRect(hwnd, c.byref(client))
    user.SetWindowPos(hwnd, 0, x, 60, 1100 + frame.right - frame.left - client.right,
                      800 + frame.bottom - frame.top - client.bottom, 0x40)
    time.sleep(.45)


def drag(src, dest, x, y):
    def landing():
        for dy in (100, 175, 340, 500, 700):
            p = POINT(420, dy)
            user.ClientToScreen(dest, c.byref(p))
            if user.GetAncestor(user.WindowFromPoint(p), 2) == dest:
                user.ScreenToClient(src, c.byref(p))
                if p.x > 1100:
                    return p
    end = wait(landing, 3)
    def send(msg, down, dx, dy):
        user.SendMessageW(src, msg, down, dx + (dy << 16))
        time.sleep(.05)
    send(512, 0, x, y)
    send(513, 1, x, y)
    for i in range(1, 13):
        send(512, 1, x + (end.x-x)*i//12, y + (end.y-y)*i//12)
    send(514, 0, end.x, end.y)


def exercise(server):
    profile = crowded_profile()
    db_path = profile/'Mugi/spaces/space-1/state.sqlite3'
    base = f'http://127.0.0.1:{server.server_port}'
    with sqlite3.connect(db_path) as db:
        space, data, seq = json.loads(db.execute('select body from session').fetchone()[0])
        data['favorites'] = [dict(id='fav', title='Favorite', url=base+'/favorite')]
        data['bookmarks'] = [dict(Link=dict(id='link', title='Bookmark', url=base+'/bookmark'))]
        db.execute('update session set body=?', [json.dumps([space,data,seq]).encode()])
    env = dict(os.environ, LOCALAPPDATA=str(profile), APPDATA=str(profile))
    exe = os.environ.get('MUGI_SMOKE_EXE', ROOT/'target/debug/mugi.exe')
    app = subprocess.Popen([exe], env=env, stderr=(profile/'log').open('wb'))
    try:
        src = wait(lambda: window(app.pid))
        time.sleep(.8)
        click(src, 20, 24)
        click(src, 85, 98)
        dest = wait(lambda: next(iter(handles(app.pid)-{src}), None))
        time.sleep(.7)
        place(dest, 1250)
        # Collapsing the destination must leave the source link draggable.
        click(dest, 45, 122)
        place(src, 20)
        for path, x, y in [('/favorite', 34, 70), ('/bookmark', 95, 157)]:
            drag(src, dest, x, y)
            wait(lambda: path in server.paths, 6)
            wait(lambda: user.RealChildWindowFromPoint(dest, POINT(550, 350)) != dest)
            assert user.RealChildWindowFromPoint(src, POINT(550, 350)) == src
            assert handles(app.pid) == {src, dest}
        def persisted():
            with sqlite3.connect(db_path) as db:
                _, saved, _ = json.loads(db.execute('select body from session').fetchone()[0])
                return saved if len(saved['tabs']) == 2 else None
        saved = wait(persisted)
        # The last activated window supplies the saved view state.
        assert not saved['bookmarks_expanded']
        for key in ('favorites', 'bookmarks'):
            assert saved[key] == data[key]
        print('Opened both links in destination, source collections unchanged')
    finally:
        for hwnd in handles(app.pid):
            user.PostMessageW(hwnd, 16, 0, 0)
        app.wait(12)


if __name__ == '__main__':
    with http.server.ThreadingHTTPServer(('127.0.0.1', 0), Page) as server:
        server.paths = set()
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            exercise(server)
        finally:
            server.shutdown()
