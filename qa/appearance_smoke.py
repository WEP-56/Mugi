"""Windows 100% scale. Disposable profile and synthetic data only."""
import ctypes as c
import http.server
import os
import sqlite3
import subprocess
import threading
import time
from PIL import Image
from windows_smoke import ROOT, crowded_profile, user, wait, window, RECT, seen

class Page(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args): pass
    def do_GET(self):
        seen.append(self.path)
        self.send_response(200)
        self.send_header('Content-Type','text/html')
        self.end_headers()
        self.wfile.write(b'''<title>Adaptive test</title><style>body{background:white;color:black}</style>
            <body>Test page<script>const q = matchMedia('(prefers-color-scheme: dark)');
            function report(){fetch('/dark='+q.matches)} q.onchange=report; report()</script>''')

profile=crowded_profile()
print(profile)
exe=os.environ.get('MUGI_SMOKE_EXE',ROOT/'target/debug/mugi.exe')

def click(x,y):
    for msg in (512,513,514):
        user.SendMessageW(hwnd,msg,int(msg==513),x+(y<<16))
        time.sleep(.02)
    time.sleep(.36)

def type_text(value):
    for char in value:
        user.SendMessageW(hwnd,258,ord(char),1)
    time.sleep(.18)

def capture(name):
    rect=RECT();user.GetClientRect(hwnd,c.byref(rect));w,h=rect.right,rect.bottom
    assert (w,h)==(1260,800)
    g=c.windll.gdi32
    dc=user.GetDC(hwnd);mem=g.CreateCompatibleDC(dc);bm=g.CreateCompatibleBitmap(dc,w,h)
    old=g.SelectObject(mem,bm);user.PrintWindow(hwnd,mem,3)
    buf=c.create_string_buffer(w*h*4);g.GetBitmapBits(bm,len(buf),buf)
    frame=Image.frombytes('RGB',(w,h),buf.raw,'raw','BGRX')
    g.SelectObject(mem,old);g.DeleteObject(bm);g.DeleteDC(mem);user.ReleaseDC(hwnd,dc)
    frame.save(profile/f'{name}.png')
    print(name,frame.getpixel((1100,520)),seen)
    return frame

with http.server.ThreadingHTTPServer(('127.0.0.1',0),Page) as server:
    threading.Thread(target=server.serve_forever,daemon=True).start()
    url=f'http://127.0.0.1:{server.server_port}/'
    app=subprocess.Popen([exe,url],env=dict(os.environ,LOCALAPPDATA=str(profile),APPDATA=str(profile)),stderr=(profile/'log').open('wb'))
    try:
        hwnd=wait(lambda:window(app.pid))
        wait(lambda:any(x.startswith('/dark=') for x in seen))
        time.sleep(.8)
        assert capture('page').getpixel((1100,520))[0]<60 and '/dark=true' in seen
        click(20,24);click(75,205);capture('settings')
        click(680,317)
        wait(lambda:'/dark=false' in seen)
        assert capture('light').getpixel((1100,520))[0]>220
        click(741,317)
        wait(lambda:seen.count('/dark=true')==2)
        click(798,506)
        assert capture('native').getpixel((1100,520))[0]>220
        click(798,506)
        click(833,212);click(548,24);capture('site')
        click(695,155)
        assert capture('exception').getpixel((1100,520))[0]>220
        click(548,24);click(695,155)
        assert capture('restored').getpixel((1100,520))[0]<60
        assert seen.count('/')==1
        click(548,24);click(664,264);capture('accounts')
        click(820,442);capture('form')
        type_text('tester@example.test')
        user.PostMessageW(hwnd,256,9,0x000F0001)  # Tab through the window message loop.
        user.PostMessageW(hwnd,257,9,0xC00F0001)
        time.sleep(.15)
        sample='Synthetic-Only-4821'
        type_text(sample)
        capture('masked')
        click(830,536);saved=capture('saved')
        folder=profile/'Mugi/spaces/space-1'
        db_path=folder/'passwords.sqlite3'
        with sqlite3.connect(db_path.as_uri()+'?mode=ro',uri=True) as db:
            assert db.execute('SELECT origin,user FROM entries').fetchall()==[(url[:-1],'tester@example.test')]
        for path in (db_path,folder/'state.sqlite3',profile/'log'):
            data=path.read_bytes()
            assert all(sample.encode(enc) not in data for enc in ['utf-8','utf-16le'])
        # Text and icon of the first account row, clear of buttons and cursors.
        row=(410,471,650,520)
        original=saved.crop(row).tobytes()
        click(525,438);type_text('tester')
        assert capture('matched').crop(row).tobytes()==original
        type_text('nomatch')
        assert capture('filtered').crop(row).tobytes()!=original
        click(430,245);click(750,268)
        assert capture('reopened').crop(row).tobytes()==original
        print('Theme switching, per-site exception, and password entry passed')
    finally:
        user.PostMessageW(hwnd,16,0,0);app.wait(8)
        server.shutdown()
