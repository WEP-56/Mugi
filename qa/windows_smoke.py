"""Windows smoke test at 100% scale. Run after cargo build --locked.

Uses a disposable LOCALAPPDATA, localhost and messages sent only to the
child process. No global mouse/key injection. Requires Python 3.11+.
"""
import base64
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
release_request = threading.Event()


class Site(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        seen.append((self.path, self.headers.get("Cookie")))
        if self.path == "/pending" and sum(path == "/pending" for path, _ in seen) == 1:
            release_request.wait(25)
            return
        self.send_response(200)
        if self.path == "/favicon.ico":
            self.send_header("Content-Type", "image/png")
            self.end_headers()
            self.wfile.write(base64.b64decode(
                "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="))
            return
        if self.path.startswith("/worker.js?"):
            self.send_header("Content-Type", "application/javascript")
            self.end_headers()
            self.wfile.write(b"self.addEventListener('fetch', () => {});")
            return
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(b"""<title>Test</title><script>
          const id = location.pathname.slice(1);
          const previous = localStorage.getItem('id');
          localStorage.setItem('id', id);
          document.cookie = 'id='+id+'; Path=/; Max-Age=3600';
          fetch('/seen?'+id+'='+previous);
          if (id === 'A' || id === 'B') {
            (async () => {
              const sw = navigator.serviceWorker;
              const old = await sw.getRegistration('/');
              const previousWorker = old?.active?.scriptURL.split('?')[1];
              await sw.register('/worker.js?'+id);
              await sw.ready;
              fetch('/worker?'+id+'='+previousWorker);
            })();
            const open = indexedDB.open('profile', 1);
            open.onupgradeneeded = () => open.result.createObjectStore('ids');
            open.onsuccess = () => {
              const tx = open.result.transaction('ids','readwrite');
              const store = tx.objectStore('ids');
              const old = store.get('id');
              store.put(id,'id');
              tx.oncomplete = async () => {
                const cache = await caches.open('profile');
                const value = await cache.match('/key');
                await cache.put('/key', new Response(id));
                fetch('/storage?'+id+'='+old.result+','+(value && await value.text()));
              };
            };
          }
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


def crowded_profile():
    profile = Path(tempfile.mkdtemp(prefix="smoke-dock-", dir=ROOT / "target"))
    root = profile / "Mugi"
    ids = [f"space-{n}" for n in range(1, 17)]
    for sid in ids:
        folder = root / "spaces" / sid
        folder.mkdir(parents=True)
        space = dict(id=sid, name=sid, icon="Home", pinned=[], today=[], active="", split=None)
        data = dict(favorites=[], bookmarks=[], bookmarks_expanded=True, tabs={}, folders={}, archive=[])
        with sqlite3.connect(folder / "state.sqlite3") as db:
            db.execute("CREATE TABLE session(id INTEGER PRIMARY KEY, body BLOB NOT NULL)")
            db.execute("INSERT INTO session VALUES(1,?)", [json.dumps([space, data, 1]).encode()])
    (root / "spaces.toml").write_text(
        f'spaces = {json.dumps(ids)}\ncurrent = "space-1"\ntheme = "dark"\ntoolbar_mode = "Top"\nnext_seq = 1\n',
        encoding="utf8")
    return profile


def exercise(profile, base, restart):
    log = profile / f"web-{restart}.log"
    stderr = log.open("wb")
    env = dict(os.environ, LOCALAPPDATA=str(profile))
    if restart == -1:
        env["WEBVIEW2_BROWSER_EXECUTABLE_FOLDER"] = str(profile / "absent")
    app = subprocess.Popen([os.environ.get("MUGI_SMOKE_EXE", ROOT / "target/debug/mugi.exe")],
                           stderr=stderr, env=env)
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
        # Windows may briefly deny reads while the writer replaces the index.
        for attempt in range(10):
            try:
                index = tomllib.loads((root / "spaces.toml").read_text(encoding="utf8"))
                break
            except PermissionError:
                if attempt == 9:
                    raise
                time.sleep(0.02)
        path = root / "spaces" / index["current"] / "state.sqlite3"
        with sqlite3.connect(path.as_uri() + "?mode=ro", uri=True) as db:
            return json.loads(db.execute("select body from session").fetchone()[0])

    try:
        time.sleep(0.75)
        user.SetWindowPos(hwnd, 1, 0, 0, 0, 0, 0x13)  # HWND_BOTTOM, no activate/move/resize
        rect = RECT()
        user.GetClientRect(hwnd, c.byref(rect))
        if (rect.right,rect.bottom)==(820,540):
            click(725,504)
            time.sleep(1)
            user.GetClientRect(hwnd,c.byref(rect))
        assert (rect.right, rect.bottom) == (1260, 800), "Set Windows scale to 100%"
        # One 46 px high row of favorites above the scrollable sections.
        row = 46
        if restart == 3:
            click(178, 772)
            hit(260, 570)
            point = POINT(260, 570)
            user.ClientToScreen(hwnd, c.byref(point))
            for _ in range(8):
                user.SendMessageW(hwnd, 522, -120 << 16, (point.x & 65535) | (point.y << 16))
                time.sleep(0.06)
            click(260, 720)
            wait(lambda: state()[0]["id"] == "space-16", 3)
            click(178, 772)
            click(260, 395)
            wait(lambda: state()[0]["id"] == "space-7", 3)
            click(70, 772)
            wait(lambda: state()[0]["id"] == "space-6", 3)
            print("16-space dock, scrolling, active item reveal and direct switching passed")
            return
        assert [f["title"] for f in state()[1]["favorites"]] == ["GitHub", "ChatGPT", "Figma", "Gmail"]
        if restart == -2:
            import psutil

            def fail_test_browser():
                # Restrict fault injection to the disposable profile and this test's child.
                candidates = []
                for child in psutil.Process(app.pid).children():
                    if child.name().lower() != "msedgewebview2.exe":
                        continue
                    for arg in child.cmdline():
                        if arg.startswith("--user-data-dir="):
                            data = Path(arg.split("=", 1)[1]).resolve()
                            if data.is_relative_to(profile.resolve()):
                                candidates.append(child)
                assert len(candidates) == 1
                candidates[0].terminate()
                candidates[0].wait(5)

            click(640, 25)
            enter(base + "/pending")
            wait(lambda: ("/pending", None) in seen)
            try:
                fail_test_browser()
                wait(lambda: b"retry uncommitted GET" in log.read_bytes())
                wait(lambda: ("/seen?pending=null", "id=pending") in seen)
            finally:
                release_request.set()
            wait(lambda: b"navigation id=" in log.read_bytes())
            fail_test_browser()
            time.sleep(1)
            assert sum(path == "/pending" for path, _ in seen) == 2
            click(745, 446)
            # A killed renderer may not have flushed localStorage.
            wait(lambda: sum(path.startswith("/seen?pending=") for path, _ in seen) == 2)
            assert sum(path == "/pending" for path, _ in seen) == 3
            print("Process exit before and after commit passed")
            return
        if restart == -1:
            click(640, 25)
            enter(base + "/missing")
            wait(lambda: b"starting environment" in log.read_bytes())
            time.sleep(0.8)
            assert log.read_bytes().count(b"starting environment") == 1
            assert not any(path == "/missing" for path, _ in seen)
            click(745, 446)
            wait(lambda: log.read_bytes().count(b"starting environment") == 2, 3)
            print("Unavailable Runtime and manual retry passed")
            return
        if restart == 2:
            wait(lambda: len([v for v in seen if v[0] == "/split"]) >= 2)
            wait(lambda: log.read_bytes().count(b"navigation id=") >= 2)
            assert log.read_bytes().count(b"starting environment") == 1
            assert state()[0]["split"]
            assert user.RealChildWindowFromPoint(hwnd, POINT(400,400)) != user.RealChildWindowFromPoint(hwnd, POINT(900,400))
            click(1048, 25)
            wait(lambda: state()[0]["split"] is None)
            assert len(state()[0]["today"]) == 3
            assert user.RealChildWindowFromPoint(hwnd, POINT(400,400)) == user.RealChildWindowFromPoint(hwnd, POINT(900,400)) != hwnd
            print("Two cold panes shared one environment and exited split")
            return
        if restart:
            wait(lambda: ("/seen?B=B", "id=B") in seen)
            wait(lambda: ("/worker?B=B", "id=B") in seen)
            wait(lambda: ("/storage?B=B,B", "id=B") in seen)
            assert [v["url"] for v in state()[1]["visits"]] == [base + "/B"]
            click(107, 772)
            wait(lambda: ("/seen?A=A", "id=A") in seen)
            wait(lambda: ("/worker?A=A", "id=A") in seen)
            wait(lambda: ("/storage?A=A,A", "id=A") in seen)
            # Navigation can finish before the queued current-space index write.
            wait(lambda: state()[0]["name"] != "B")
            assert [v["url"] for v in state()[1]["visits"]] == [base + "/A"]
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
            print("Both WebView2 panes, shared overlay passed")
            print("Restored profiles, tab close, reorder, pin and drag-to-save passed")
            return

        wait(lambda: [hit(i, 25) for i in (30, 145, 260, 450, 650, 930, 1010, 1150, 1190, 1230)] == [
            1, 2, 1, 2, 1, 2, 1, 8, 9, 20], 4)
        click(1010, 25)
        wait(lambda: hit(410, 12) == hit(150, 32) == 2 and hit(410, 3) == 12, 3)
        click(190, 32)
        wait(lambda: hit(450, 25) == 2, 3)
        click(640, 25)
        enter(base.removeprefix("http://") + "/A")
        wait(lambda: ("/seen?A=null", "id=A") in seen)
        wait(lambda: ("/worker?A=undefined", "id=A") in seen)
        wait(lambda: ("/storage?A=undefined,undefined", "id=A") in seen)
        assert ("/A", None) in seen
        wait(lambda: b"favicon ready" in log.read_bytes(), 5)
        for value in (b"true", b"false"):
            click(80, 203 + row, 516, 2)
            click(160, 263 + row)
            wait(lambda: b"muted=" + value in log.read_bytes(), 3)
        print("WebView favicon and mute/unmute passed")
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
        wait(lambda: ("/worker?B=undefined", "id=B") in seen)
        wait(lambda: ("/storage?B=undefined,undefined", "id=B") in seen)
        assert ("/B", None) in seen
        wait(lambda: state()[0]["today"])
        print("Hit testing, overlays and first visits passed")
    finally:
        user.PostMessageW(hwnd, 16, 0, 0)
        assert app.wait(12) == 0
        stderr.close()


if __name__ == "__main__":
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        profile = Path(tempfile.mkdtemp(prefix="smoke-", dir=ROOT / "target"))
        try:
            if os.environ.get("MUGI_SMOKE_CRASH") == "1":
                fault = Path(tempfile.mkdtemp(prefix="smoke-crash-", dir=ROOT / "target"))
                exercise(fault, f"http://127.0.0.1:{server.server_port}", -2)
            exercise(crowded_profile(), "", 3)
            broken = Path(tempfile.mkdtemp(prefix="smoke-runtime-", dir=ROOT / "target"))
            exercise(broken, f"http://127.0.0.1:{server.server_port}", -1)
            for restart in range(3):
                exercise(profile, f"http://127.0.0.1:{server.server_port}", restart)
                time.sleep(1)
        finally:
            server.shutdown()
