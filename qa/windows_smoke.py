"""Windows smoke test at 100% scale. Run after cargo build --locked.

Uses a disposable LOCALAPPDATA, localhost and messages sent only to the
child process. No global mouse/key injection. Requires Python 3.11+.
"""
import ctypes as c
import http.server
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
import threading
import time
import tomllib
from ctypes.wintypes import POINT, RECT

ROOT = Path(__file__).resolve().parents[1]
user = c.windll.user32
user.SetProcessDPIAware()
seen = []


class Site(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        seen.append((self.path, self.headers.get("Cookie")))
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(b"""<title>Test</title><script>
          const id = location.pathname.slice(1);
          const previous = localStorage.getItem('id');
          localStorage.setItem('id', id);
          document.cookie = 'id='+id+'; Path=/; Max-Age=3600';
          fetch('/seen?'+id+'='+previous);
        </script><a href="/next">Next</a><div style="height:300vh"></div>""")


def wait(check, timeout=12):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if value := check():
            return value
        time.sleep(0.07)
    raise AssertionError(f"Timeout at line {check.__code__.co_firstlineno}, requests {seen}")


def window(pid):
    found = []

    @c.WINFUNCTYPE(c.c_bool, c.c_void_p, c.c_void_p)
    def visit(hwnd, _):
        owner = c.c_ulong()
        user.GetWindowThreadProcessId(hwnd, c.byref(owner))
        if owner.value == pid and user.IsWindowVisible(hwnd):
            found.append(hwnd)
        return True

    user.EnumWindows(visit, 0)
    return found[0] if found else None


def exercise(profile, base, restart):
    app = subprocess.Popen([ROOT / "target/debug/mugi.exe"],
                           env=dict(os.environ, LOCALAPPDATA=str(profile)))
    hwnd = wait(lambda: window(app.pid))

    def hit(x, y):
        user.SendMessageW(hwnd, 512, 0, x + (y << 16))
        time.sleep(0.015)
        p = POINT(x, y)
        user.ClientToScreen(hwnd, c.byref(p))
        return user.SendMessageW(hwnd, 132, 0, (p.x & 65535) | (p.y << 16))

    def click(x, y, down=513, button=1):
        wait(lambda: hit(x, y) == 1, 2)
        user.SendMessageW(hwnd, down, button, x + (y << 16))
        user.SendMessageW(hwnd, down + 1, 0, x + (y << 16))
        time.sleep(0.35)

    def drag(start, end):
        def send(msg, flags, y):
            user.SendMessageW(hwnd, msg, flags, 80 + (y << 16))
            time.sleep(0.05)
        send(512, 0, start)
        send(513, 1, start)
        for i in range(1, 12):
            send(512, 1, start + (end - start) * i // 11)
        send(514, 0, end)

    def enter(text):
        for char in text:
            user.SendMessageW(hwnd, 258, ord(char), 1)
        time.sleep(0.15)
        user.PostMessageW(hwnd, 256, 13, 1)
        user.PostMessageW(hwnd, 257, 13, 1)

    def state():
        root = profile / "Mugi"
        index = tomllib.loads((root / "spaces.toml").read_text(encoding="utf8"))
        path = root / "spaces" / index["current"] / "state.sqlite3"
        with sqlite3.connect(path.as_uri() + "?mode=ro", uri=True) as db:
            return json.loads(db.execute("select body from session").fetchone()[0])

    try:
        time.sleep(0.75)
        user.SetWindowPos(hwnd, 1, 0, 0, 0, 0, 0x13)  # HWND_BOTTOM, no activate/move/resize
        rect = RECT()
        user.GetClientRect(hwnd, c.byref(rect))
        assert (rect.right, rect.bottom) == (1260, 800), "Set Windows scale to 100%"
        assert [f["title"] for f in state()[1]["favorites"]] == ["GitHub", "ChatGPT", "Figma", "Gmail"]
        # One 46 px high row of favorites above the scrollable sections.
        row = 46
        if restart:
            wait(lambda: ("/seen?B=B", "id=B") in seen)
            click(107, 772)
            wait(lambda: ("/seen?A=A", "id=A") in seen)
            click(80, 203 + row, 519, 16)
            wait(lambda: len(state()[1]["archive"]) == 1)
            assert not state()[0]["today"]
            # Repeat with three tabs. Drag to a row, an empty section and a bookmark header.
            for i in range(3):
                click(75, 168 + row)
                enter(base + f"/tab{i}")
                wait(lambda: len(state()[0]["today"]) == i + 1)
            first, second, third = state()[0]["today"]
            drag(205 + row, 290 + row)
            wait(lambda: state()[0]["today"] == [second, third, first])
            drag(205 + row, 112 + row)
            wait(lambda: state()[0]["pinned"] == [second])
            drag(245 + row, 75 + row)
            wait(lambda: len(state()[1]["bookmarks"]) == 1)
            assert state()[0]["today"] == [third, first]
            click(1048, 25)
            enter(base + "/split")
            wait(lambda: state()[0]["split"])
            def page_at(x, y):
                return user.RealChildWindowFromPoint(hwnd, POINT(x, y))
            wait(lambda: any(path == "/split" for path, _ in seen))
            left = wait(lambda: page_at(400, 400))
            right = wait(lambda: page_at(900, 400))
            assert left != right and hwnd not in (left, right)
            click(640, 25)
            wait(lambda: page_at(600, 215) == page_at(805, 215) == hwnd)
            assert page_at(400, 400) == left and page_at(900, 400) == right
            user.PostMessageW(hwnd, 256, 27, 1)
            user.PostMessageW(hwnd, 257, 27, 1)
            wait(lambda: page_at(600, 215) == left and page_at(805, 215) == right)
            click(1048, 25)
            wait(lambda: state()[0]["split"] is None)
            assert len(state()[0]["today"]) == 3
            assert page_at(400, 400) == page_at(900, 400) == right
            print("Both WebView2 panes, shared overlay and split exit passed")
            print("Restored profiles, tab close, reorder, pin and drag-to-save passed")
            return

        wait(lambda: [hit(i, 25) for i in (30, 145, 260, 450, 650, 930, 1010, 1150, 1190, 1230)] == [
            1, 2, 1, 2, 1, 2, 1, 8, 9, 20], 4)
        click(1010, 25)
        wait(lambda: hit(410, 12) == hit(150, 32) == 2 and hit(410, 3) == 12, 3)
        click(190, 32)
        wait(lambda: hit(450, 25) == 2, 3)
        click(640, 25)
        enter(base + "/A")
        wait(lambda: ("/seen?A=null", "id=A") in seen)
        assert ("/A", None) in seen
        child = user.FindWindowExW(hwnd, 0, "Static", "Mugi WebView2 Host")
        assert child and user.IsWindowVisible(child)
        click(640, 25)
        assert user.RealChildWindowFromPoint(hwnd, POINT(650, 215)) == hwnd
        # At 96 DPI the command panel starts at (348, 176). Keep the
        # page outside its rounded corner and expose the GPUI interior.
        assert user.RealChildWindowFromPoint(hwnd, POINT(349, 177)) == child
        assert user.RealChildWindowFromPoint(hwnd, POINT(347, 210)) == child
        assert user.RealChildWindowFromPoint(hwnd, POINT(349, 210)) == hwnd
        assert user.RealChildWindowFromPoint(hwnd, POINT(900, 400)) == child
        user.PostMessageW(hwnd, 256, 27, 1)
        user.PostMessageW(hwnd, 257, 27, 1)
        wait(lambda: user.RealChildWindowFromPoint(hwnd, POINT(650, 215)) == child)
        click(217, 771)
        click(300, 694)
        enter("B")
        wait(lambda: state()[0]["name"] == "B")
        assert not user.IsWindowVisible(child)
        click(640, 25)
        enter(base + "/B")
        wait(lambda: ("/seen?B=null", "id=B") in seen)
        assert ("/B", None) in seen
        wait(lambda: state()[0]["today"])
        print("Hit testing, overlays and first visits passed")
    finally:
        user.PostMessageW(hwnd, 16, 0, 0)
        assert app.wait(12) == 0


if __name__ == "__main__":
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        profile = Path(tempfile.mkdtemp(prefix="smoke-", dir=ROOT / "target"))
        try:
            for restart in (False, True):
                exercise(profile, f"http://127.0.0.1:{server.server_port}", restart)
                time.sleep(1)
        finally:
            server.shutdown()
