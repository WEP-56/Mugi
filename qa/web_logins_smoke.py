"""WebView2 password smoke test. Temporary space, loopback and fake sign-in only.
Requires pywin32, psutil and 100% scaling. Native prompt coordinates were
verified with Chinese WebView2 154. Only target the test process tree.
"""
import ctypes as c
import http.server
import os
import subprocess
import threading
import time
import psutil
import win32gui as gui
from windows_smoke import ROOT, crowded_profile, user, wait, window, seen

class Login(http.server.BaseHTTPRequestHandler):
    def log_message(self,*args): pass
    def do_GET(self):
        if self.path == '/' and 'fixture=yes' in self.headers.get('Cookie',''):
            seen.append('cookie')
        seen.append(self.path)
        self.send_response(200)
        self.send_header('Content-Type','text/html')
        self.send_header('Cache-Control','no-store')
        self.end_headers()
        if self.path=='/done':
            self.wfile.write(b'<title>Success</title>Signed in')
        else:
            self.wfile.write(b'''<title>Mugi Test</title><style>body{margin:50px}input,button{display:block;width:250px;height:44px;margin:0 0 20px;padding:0;font:20px Arial}</style>
              <form method=post action="/login"><input autocomplete=username name=username autofocus required>
              <input name=password autocomplete=current-password type=password required>
              <button type=submit>Sign in</button></form>''')
    def do_POST(self):
        if self.rfile.read(int(self.headers['Content-Length'])) != b'username=mugitest&password=Only4Test49':
            self.send_error(400)
            return
        seen.append('submitted')
        self.send_response(303)
        self.send_header('Set-Cookie','fixture=yes; Path=/; Max-Age=3600')
        self.send_header('Location','/done')
        self.end_headers()


def windows(app):
    ids={p.pid for p in psutil.Process(app.pid).children(recursive=True)}
    shown=[]
    def check(h,_):
        pid=c.c_ulong()
        user.GetWindowThreadProcessId(h,c.byref(pid))
        if pid.value in ids and gui.IsWindowVisible(h):
            shown.append(h)
    gui.EnumWindows(check,None)
    return shown

def click(h,x,y):
    for msg in (512,513,514):
        user.PostMessageW(h,msg,int(msg==513),x+(y<<16))
        time.sleep(.04)
    time.sleep(.3)

def type_text(h,text):
    for char in text:
        user.PostMessageW(h,258,ord(char),1)
        time.sleep(.025)
    time.sleep(.15)



def open_passwords(hwnd):
    click(hwnd,548,24)
    click(hwnd,664,264)


def exercise(profile,url,stage):
    seen.clear()
    exe=os.environ.get('MUGI_SMOKE_EXE',ROOT/'target/debug/mugi.exe')
    env=dict(os.environ,LOCALAPPDATA=str(profile),APPDATA=str(profile))
    with (profile/f'{stage}.log').open('wb') as log:
        app=subprocess.Popen([exe,url],env=env,stderr=log)
    hwnd=None
    try:
        hwnd=wait(lambda:window(app.pid))
        assert gui.GetClientRect(hwnd)[2:]==(1260,800)
        wait(lambda:'/' in seen)
        time.sleep(1.35)
        kids=[]
        gui.EnumChildWindows(hwnd,lambda h,_:kids.append(h) if gui.IsWindowVisible(h) else None,None)
        render,=[h for h in kids if gui.GetClassName(h)=='Chrome_RenderWidgetHostHWND']
        assert ('cookie' in seen)==(stage not in ('save','other-space'))
        if stage!='save':
            # Required fields block submission if the engine did not fill both.
            click(render,100,203)
            time.sleep(1.1)
            assert ('submitted' in seen)==(stage in ('revisit','clear')), (stage,seen)
        if stage in ('save','cleared'):
            click(render,100,70)
            type_text(render,'mugitest')
            click(render,100,137)
            type_text(render,'Only4Test49')
            click(render,100,203)
            wait(lambda:'submitted' in seen)
            time.sleep(1.6)
            if stage=='save':
                pop,=windows(app)
                assert gui.GetClassName(pop)=='Chrome_WidgetWin_1'
                assert gui.GetClientRect(pop)[2:]==(348,312)
                click(pop,187,251)
                time.sleep(1.4)
            assert not windows(app)
        elif stage=='revisit':
            open_passwords(hwnd)
            click(hwnd,845,296)  # Stop offering to save, keep existing entries.
            click(hwnd,833,192)
        elif stage=='clear':
            open_passwords(hwnd)
            click(hwnd,845,328)
            click(hwnd,736,295)
            time.sleep(.7)
        print(stage,'passed')
    finally:
        if hwnd:
            user.PostMessageW(hwnd,16,0,0)
        else:
            app.terminate()
        app.wait(9)


if __name__=='__main__':
    profile=crowded_profile()
    print(profile)
    index=profile/'Mugi/spaces.toml'
    with http.server.ThreadingHTTPServer(('127.0.0.1',0),Login) as server:
        threading.Thread(target=server.serve_forever,daemon=True).start()
        url=f'http://127.0.0.1:{server.server_port}/'
        try:
            for stage in ('save','revisit','other-space','clear','cleared'):
                dest='space-2' if stage=='other-space' else 'space-1'
                source='space-1' if dest=='space-2' else 'space-2'
                index.write_text(index.read_text().replace(f'current = "{source}"',f'current = "{dest}"'))
                exercise(profile,url,stage)
        finally:
            server.shutdown()
