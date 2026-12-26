"""Real WebView2 idle timer, archive wake and page guards. Local disposable profile, 100% DPI."""
import http.server
import json
import os
import sqlite3
import subprocess
import threading
import time
import tomllib

from windows_smoke import ROOT, crowded_profile, user, wait, window
from windows_privacy_smoke import click


class Site(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        self.server.paths.append(self.path)
        self.send_response(200)
        self.send_header('Content-Type', 'text/html')
        self.send_header('Cache-Control', 'no-store')
        self.end_headers()
        self.wfile.write(b"""<title>Sleep fixture</title><body><script>
        const key=location.pathname
        if (key==='/form') {
            const field=document.body.appendChild(document.createElement('input'))
            field.focus()
            document.execCommand('insertText', false, 'local draft')
        }
        if (key==='/media') {
            const video=document.body.appendChild(document.createElement('video'))
            video.muted = true
            const canvas=document.createElement('canvas')
            video.srcObject=canvas.captureStream(2)
            canvas.getContext('2d').fillRect(0,0,20,20)
            video.onpause=()=>fetch('/paused')
            setInterval(()=>{if(!video.paused)fetch('/active-video')},3000)
            video.play().then(()=>fetch('/playing'))
        }
        if (key==='/idle') {
            const marker=Math.random()
            fetch('/start?'+marker)
            document.addEventListener('resume',()=>fetch('/resumed?'+marker))
        }
        if (key==='/form') setTimeout(()=>fetch('/form-safe?'+window.__mugiCanSuspend()),250)
        </script>""")


def run(server):
    profile=crowded_profile()
    print(profile,flush=True)
    root=profile/'Mugi'
    paths=server.paths
    exe=os.environ.get('MUGI_SMOKE_EXE',ROOT/'target/debug/mugi.exe')
    env=dict(os.environ,LOCALAPPDATA=str(profile),APPDATA=str(profile))
    base=f'http://127.0.0.1:{server.server_port}'
    def state():
        with sqlite3.connect((root/'spaces/space-1/state.sqlite3').as_uri()+'?mode=ro',uri=True) as db:
            return json.loads(db.execute('select body from session').fetchone()[0])
    def sleepers():
        return [t['history'][0] for t in state()[1]['tabs'].values() if t.get('suspended_at')]
    app=subprocess.Popen([exe,base+'/idle'],env=env,stderr=(profile/'log').open('wb'))
    try:
        hwnd=wait(lambda:window(app.pid))
        marker=wait(lambda:next((p.split('?')[1] for p in paths if p.startswith('/start?')),None))
        for path in ['/form','/media','/front']:
            subprocess.run([exe,base+path],env=env,timeout=8,check=True)
            wait(lambda:path in paths)
            time.sleep(.8)
        print(paths,flush=True)
        assert '/playing' in paths and '/form-safe?false' in paths
        click(hwnd,22,22)
        click(hwnd,75,277)
        click(hwnd,341,223)
        click(hwnd,475,300)
        click(hwnd,950,127)
        wait(lambda:tomllib.loads((root/'spaces.toml').read_text('utf8'))['preferences']['performance']['minutes']==1)
        def current():
            return tomllib.loads((root/'spaces.toml').read_text('utf8'))['current']
        click(hwnd,106,772)
        wait(lambda:current()=='space-2')
        wait(sleepers,85)
        time.sleep(10)
        assert sleepers()==[base+'/idle'],sleepers()
        assert '/paused' not in paths and paths.count('/active-video')>1
        click(hwnd,70,772)
        wait(lambda:current()=='space-1')
        print('Auto sleep protected the foreground, form and media',flush=True)
        click(hwnd,30,772)
        click(hwnd,134,625)
        click(hwnd,117,714)
        wait(lambda:'/resumed?'+marker in paths)
        wait(lambda:not sleepers())
        layout,data,_=state()
        assert data['tabs'][layout['active']]['history']==[base+'/idle']
        assert not data['archive'] and paths.count('/idle')==1
        print('Woke same document without a reload or archive entry')
    finally:
        user.PostMessageW(hwnd,16,0,0)
        app.wait(10)


if __name__=='__main__':
    with http.server.ThreadingHTTPServer(('127.0.0.1',0),Site) as server:
        server.paths=[]
        threading.Thread(target=server.serve_forever,daemon=True).start()
        try:
            run(server)
        finally:
            server.shutdown()
