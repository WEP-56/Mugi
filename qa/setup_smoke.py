"""First run with a disposable Edge profile, no real browser data or default changes."""
import ctypes as c, os, tempfile, time, subprocess, sqlite3, json, tomllib
from pathlib import Path
from PIL import Image
import http.server, threading
from windows_smoke import POINT, ROOT, user, wait, window, RECT, seen, Site
exe=os.environ.get('MUGI_SMOKE_EXE',ROOT/'target/debug/mugi.exe')
base=Path(tempfile.mkdtemp(prefix='mugi-setup-'))
print(base)
env=dict(os.environ,LOCALAPPDATA=str(base),APPDATA=str(base))
edge=base/'Microsoft/Edge/User Data/Default'
edge.mkdir(parents=True)
(edge/'Bookmarks').write_text(json.dumps({'roots':{'bookmark_bar':{'name':'Bar','children':[{'name':'Example','url':'https://example.test/'},{'url':'https://example.test'}]}}}))
with sqlite3.connect(edge/'History') as db:
    db.executescript("CREATE TABLE urls(url,title,last_visit_time,hidden); INSERT INTO urls VALUES('https://history.test/','History',1,0);")
def launch():
    global app,hwnd,width,height
    app=subprocess.Popen([exe],env=env,stderr=(base/'log').open('ab'))
    hwnd=wait(lambda:window(app.pid))
    time.sleep(0.9)
    measure()
def measure():
    global width,height
    rect=RECT(); user.GetClientRect(hwnd,c.byref(rect));width,height=rect.right,rect.bottom
    print(width,height)
def click(x,y,delay=.22):
    for msg in (512,513,514):
        user.SendMessageW(hwnd,msg,int(msg==513),int(x)+(int(y)<<16))
        time.sleep(.015)
    time.sleep(delay)
def capture(name):
    g=c.windll.gdi32
    dc=user.GetDC(hwnd);mem=g.CreateCompatibleDC(dc);bm=g.CreateCompatibleBitmap(dc,width,height)
    old=g.SelectObject(mem,bm);user.PrintWindow(hwnd,mem,3)
    buf=c.create_string_buffer(width*height*4);g.GetBitmapBits(bm,len(buf),buf)
    frame=Image.frombytes('RGB',(width,height),buf.raw,'raw','BGRX')
    g.SelectObject(mem,old);g.DeleteObject(bm);g.DeleteDC(mem);user.ReleaseDC(hwnd,dc)
    frame.save(ROOT/f'target/setup-{name}.png');return frame
def stop():
    user.PostMessageW(hwnd,16,0,0);app.wait(8)
def index():return tomllib.loads((base/'Mugi/spaces.toml').read_text(encoding='utf8'))
launch()
try:
    capture('welcome')
    click(width/2-180,height/2+37)
    wait(lambda: index()['preferences'].get('ui_language') == 'en-US')
    capture('welcome-english')
    click(width/2-250,height/2+37)
    wait(lambda: index()['preferences'].get('ui_language') == 'zh-CN')
    click(width/2-240,height/2+92);capture('space')
    click(width-72,height-36);capture('import')
    click(90,404,.5)
    capture('preview')
    click(90,404);capture('done')
    for name in ['prefs','default','gumi','ready']:
        click(width-56,height-36);capture(name)
        if name == 'gumi':
            click(width/2-84, height/2+76)  # orange coat
            click(width/2-45, height/2+154)
            capture('gumi-adopted')
    click(width-65,height-36,0)
    start=time.monotonic()
    for i,sec in enumerate([.12,.28,.37,.49,.57,.83]):
        time.sleep(max(0,start+sec-time.monotonic()))
        measure();capture(str(i))
    time.sleep(.5);print(index());assert not index()['preferences']['onboarding']
    assert len(index()['spaces'])==1
    assert index()['preferences']['gumi'] and index()['preferences']['gumi_coat']==1
    with sqlite3.connect(base/'Mugi/spaces'/index()['current']/'state.sqlite3') as db:
        data=json.loads(db.execute('SELECT body FROM session').fetchone()[0])[1]
        assert len(data['visits'])==1 and len(data['bookmarks'])==1
    click(20,24);capture('menu');click(75,277);capture('settings')
    click(width/2-290, max(12,height/2-305)+299);capture('settings-import')
finally:stop()

with http.server.ThreadingHTTPServer(('127.0.0.1', 0), Site) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    launch()
    try:
        assert width > 820 and not index()['preferences']['onboarding']
        for path in ['/forward-one', '/forward-two']:
            url = f'http://127.0.0.1:{server.server_port}{path}'
            subprocess.run([exe, url], env=env, check=True, timeout=6)
            wait(lambda: any(request == path for request, _ in seen))
            assert app.poll() is None
        print('Restart and two external links passed')
        assert index()['preferences']['gumi'] and index()['preferences']['gumi_coat']==1
        capture('gumi-sidebar')
        before = index()
        size = width, height
        time.sleep(.6)
        for full in [False, True]:
            click(20,24); click(75,277); capture('replay-settings')
            # Scroll General to the end before clicking Run setup again.
            point = POINT(width//2, height//2)
            user.SendMessageW(hwnd, 512, 0, point.x | (point.y << 16))
            user.ClientToScreen(hwnd, c.byref(point))
            for _ in range(10):
                user.SendMessageW(hwnd, 522, -120 << 16, (point.x & 65535) | (point.y << 16))
                time.sleep(.04)
            time.sleep(.25)
            capture('replay-bottom')
            click(width/2+270,height/2+262)
            frame = capture('replay')
            # The dark welcome screen has a white wordmark above the language picker.
            logo = frame.crop((width//2-300,height//2-140,width//2-15,height//2-30))
            assert sum(value > 200 for value in logo.convert('L').getdata()) > 2500
            if full:
                click(width/2-240,height/2+92); capture('replay-space')
                for _ in range(5): click(width-60,height-36)
                capture('replay-ready')
            click(width-60,height-36,1.0); measure(); capture('replay-return')
            assert size == (width,height)
            assert index()['spaces'] == before['spaces'] and index()['current'] == before['current']
            assert not index()['preferences']['onboarding']
            assert sum(path == '/forward-two' for path, _ in seen) == 1
        print('Replay with active web page passed')
    finally:
        stop()
        server.shutdown()
