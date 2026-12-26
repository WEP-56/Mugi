"""Focused split smoke test. Windows, 100% scale. One isolated Mugi instance.
Only messages to the disposable window, no system pointer or keyboard injection.
"""
import argparse
import ctypes as c
import win32gui as gui
import http.server
import json
import os
import sqlite3
import subprocess
import threading
import time

from windows_smoke import ROOT, crowded_profile, user, wait, window, RECT
from windows_privacy_smoke import click, close

reports = {}
entered = set()


class Pages(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path.startswith('/entered/'):
            entered.add(self.path.split('/')[-1])
            self.send_response(204)
            self.end_headers()
            return
        if self.path.startswith('/report/'):
            key, values = self.path[8:].split('?')
            reports[key] = tuple(map(int, values.split(',')))
            self.send_response(204)
            self.end_headers()
            return
        self.send_response(200)
        self.send_header('Content-Type', 'text/html')
        self.end_headers()
        self.wfile.write(b"""<body style="background:#dde8ff"><script>
            document.title = location.pathname;
            function report() {
                fetch('/report'+location.pathname+'?'+[innerWidth,innerHeight,+document.hidden]);
            }
            onclick=async () => {
                await document.documentElement.requestFullscreen();
                fetch('/entered'+location.pathname);
                setTimeout(() => document.exitFullscreen(), 900);
            };
            onresize=report;
            document.onvisibilitychange=report;
            report();
        </script>""")


def drag(hwnd, x, y, dest_x, dest_y):
    def send(msg, flags, a, b):
        user.SendMessageW(hwnd, msg, flags, a + (b << 16))
        time.sleep(.04)
    send(512, 0, x, y)
    send(513, 1, x, y)
    for i in range(1, 14):
        send(512, 1, x+(dest_x-x)*i//13, y+(dest_y-y)*i//13)
    send(514, 0, dest_x, dest_y)
    time.sleep(.6)


def run(server, close_only=False):
    profile = crowded_profile()
    path = profile / 'Mugi/spaces/space-1/state.sqlite3'
    print(profile, flush=True)

    def state():
        with sqlite3.connect(path.as_uri() + '?mode=ro', uri=True) as db:
            return json.loads(db.execute('select body from session').fetchone()[0])

    space, data, seq = state()
    ids = list('ABCDE')
    space.update(today=ids, active='A', split=['A', 'B'])
    for key in ids:
        url = f'http://127.0.0.1:{server.server_port}/{key}'
        data['tabs'][key] = dict(id=key, history=[url], name='Page '+key, index=0, sleeping=False)
    with sqlite3.connect(path) as db:
        db.execute('update session set body=?', [json.dumps([space, data, seq]).encode()])

    exe = os.environ.get('MUGI_SMOKE_EXE', ROOT / 'target/debug/mugi.exe')
    env = dict(os.environ, LOCALAPPDATA=str(profile), APPDATA=str(profile))
    with (profile/'log').open('wb') as log:
        app = subprocess.Popen([exe], env=env, stderr=log)
    hwnd = wait(lambda: window(app.pid))

    def visible():
        return {key for key, (_, _, hidden) in reports.copy().items() if not hidden}

    def size():
        rect = RECT()
        user.GetClientRect(hwnd, c.byref(rect))
        return rect.right, rect.bottom

    def f11():
        user.PostMessageW(hwnd, 256, 122, 1)
        user.PostMessageW(hwnd, 257, 122, 1)
        time.sleep(.8)

    try:
        wait(lambda: visible() == set('AB'))
        user.SetWindowPos(hwnd, 1, 0, 0, 0, 0, 0x13)
        assert size() == (1260, 800), size()
        drag(hwnd, 70, 295, 970, 728)
        wait(lambda: visible() == set('ABC'))
        if close_only:
            wait(lambda: state()[0]['active'] == 'C')
            # Close B from its context menu, leaving C focused below it.
            for msg in (512, 516, 517):
                user.SendMessageW(hwnd, msg, 2 if msg == 516 else 0, 160 + (255 << 16))
                time.sleep(.04)
            time.sleep(.3)
            click(hwnd, 211, 603)
            wait(lambda: 'B' not in state()[1]['tabs'])
            assert state()[0]['active'] == 'C' and len(state()[0]['groups']) == 1
            # Close the remaining background page A with its inline X.
            click(hwnd, 119, 255)
            wait(lambda: 'A' not in state()[1]['tabs'] and reports['C'][0] > 950)
            assert state()[0]['active'] == 'C' and not state()[0].get('groups')
            assert set(state()[0]['today']) == set('CDE')
            print('PASS: menu and inline close, focus preserved, last pane expanded')
            return
        drag(hwnd, 72, 333, 453, 738)
        wait(lambda: visible() == set('ABCD'))
        assert len(set(reports.values())) == 1, reports
        click(hwnd, 1056, 24)
        click(hwnd, 1083, 226)
        wait(lambda: visible() == {'D'} and reports['D'][0] > 950)
        click(hwnd, 1056, 24)
        click(hwnd, 1083, 226)
        wait(lambda: visible() == set('ABCD'))
        drag(hwnd, 749, 419, 680, 346)
        wait(lambda: reports['A'][0] < reports['B'][0] and reports['A'][1] < reports['D'][1])
        click(hwnd, 63, 331)
        wait(lambda: visible() == {'E'})
        click(hwnd, 162, 255)
        wait(lambda: visible() == set('ABCD') and state()[0]['active'] == 'B')
        before = state()[0]['groups']
        f11()
        assert size() != (1260, 800)
        f11()
        wait(lambda: size() == (1260, 800) and visible() == set('ABCD'))
        assert state()[0]['groups'] == before

        # Only the top-right page, B, should enter DOM fullscreen.
        children = []
        gui.EnumChildWindows(hwnd, lambda h, _: children.append(h) if gui.IsWindowVisible(h) else None, None)
        renderers = [h for h in children if gui.GetClassName(h) == 'Chrome_RenderWidgetHostHWND']
        assert len(renderers) == 4, renderers
        top_right = max(renderers, key=lambda h: gui.GetWindowRect(h)[0] - gui.GetWindowRect(h)[1])
        click(top_right, 45, 45)
        wait(lambda: 'B' in entered and visible() == {'B'})
        wait(lambda: size() == (1260, 800) and visible() == set('ABCD'))
        assert state()[0]['groups'] == before
        click(hwnd, 1056, 24)
        click(hwnd, 1027, 49)
        wait(lambda: reports['A'][1] > 700 and reports['B'][1] < 260)
        click(hwnd, 1056, 24)
        click(hwnd, 1092, 336)
        wait(lambda: state()[1]['bookmarks'])
        drag(hwnd, 70, 403, 951, 176)
        wait(lambda: visible() == set('ABCE'))
        assert 'D' in state()[0]['today']
        click(hwnd, 71, 155)
        wait(lambda: len(state()[0]['groups']) == 2)
        click(hwnd, 1056, 24)
        click(hwnd, 1086, 406)
        wait(lambda: len(state()[1]['archive']) == 4 and all(e['whole'] for e in state()[1]['archive']))
        assert len(state()[0]['groups']) == 1
        print('PASS: split migration, drag, focus, resize, tabs, F11, DOM fullscreen, templates, replacement, bookmarks, close')
    finally:
        if app.poll() is None:
            close(hwnd)
        app.wait(10)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--close-only', action='store_true')
    args = parser.parse_args()
    with http.server.ThreadingHTTPServer(('127.0.0.1', 0), Pages) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            run(server, args.close_only)
        finally:
            server.shutdown()
