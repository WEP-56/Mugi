"""Windows at 100% DPI. Checks the public GitHub release API, never release assets."""
import ctypes as c
import json
import os
import sqlite3
import subprocess
import time
import tomllib
from PIL import Image
from windows_smoke import ROOT, crowded_profile, user, wait, window, RECT
from windows_privacy_smoke import click, close, handles

profile = crowded_profile()
print(profile, flush=True)
exe = os.environ.get('MUGI_SMOKE_EXE', ROOT/'target/debug/mugi.exe')
env = dict(os.environ, LOCALAPPDATA=str(profile), APPDATA=str(profile))
index = profile/'Mugi/spaces.toml'


def start():
    app = subprocess.Popen([exe], env=env, stderr=(profile/'log').open('ab'))
    hwnd = wait(lambda: window(app.pid))
    time.sleep(.85)
    click(hwnd, 22, 22)
    click(hwnd, 75, 277)
    click(hwnd, 342, 524)
    return app, hwnd


def capture(hwnd, name):
    r = RECT()
    user.GetClientRect(hwnd,c.byref(r))
    w,h = r.right,r.bottom
    g = c.windll.gdi32
    dc = user.GetDC(hwnd)
    mem = g.CreateCompatibleDC(dc)
    bm = g.CreateCompatibleBitmap(dc,w,h)
    old = g.SelectObject(mem,bm)
    try:
        user.PrintWindow(hwnd,mem,3)
        buf = c.create_string_buffer(w*h*4)
        g.GetBitmapBits(bm,len(buf),buf)
        frame = Image.frombytes('RGB',(w,h),buf.raw,'raw','BGRX')
        frame.crop((258,95,1002,705)).save(profile/f'{name}.png')
        return frame.crop((445,343,695,380)).tobytes()
    finally:
        g.SelectObject(mem,old)
        g.DeleteObject(bm)
        g.DeleteDC(mem)
        user.ReleaseDC(hwnd,dc)


def active_url():
    path = profile/'Mugi/spaces/space-1/state.sqlite3'
    with sqlite3.connect(path.as_uri()+'?mode=ro',uri=True) as db:
        layout,data,_ = json.loads(db.execute('select body from session').fetchone()[0])
        tab = data['tabs'].get(layout['active'])
        return tab['history'][tab['index']] if tab else ''


def stop(app):
    for hwnd in handles(app.pid):
        close(hwnd)
    assert app.wait(10)==0


app, hwnd = start()
try:
    time.sleep(1)
    auto = capture(hwnd,'auto')
    click(hwnd,963,405)
    wait(lambda:tomllib.loads(index.read_text('utf8'))['preferences']['disable_update_check'])
finally:
    stop(app)

app, hwnd = start()
try:
    time.sleep(1)
    idle = capture(hwnd,'idle')
    assert idle != auto
    click(hwnd,934,360)
    wait(lambda:capture(hwnd,'manual') == auto,15)
    assert tomllib.loads(index.read_text('utf8'))['preferences']['disable_update_check']
    click(hwnd, 496, 505)
    wait(lambda: active_url().rstrip('/')=='https://github.com/WEP-56/Mugi')
    click(hwnd, 22, 22)
    click(hwnd, 75, 277)
    click(hwnd, 342, 524)
    click(hwnd, 613, 505)
    wait(lambda: active_url().startswith('https://github.com/WEP-56/Mugi/releases/'))
    print('Startup check, opt-out across restart, manual check and both links passed')
finally:
    stop(app)
