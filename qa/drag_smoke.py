"""Interactive Windows smoke test. Uses the real pointer on an otherwise idle desktop.
Requires 100% DPI, Pillow, 2400x900 and two disposable Mugi profiles.
"""
import ctypes as c
import http.server
import json
import os
import sqlite3
import subprocess
import threading
import time
from ctypes.wintypes import POINT, RECT
from PIL import ImageGrab
from windows_smoke import ROOT, crowded_profile, user, wait, window


class Links(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header('Content-Type','text/html')
        self.end_headers()
        self.wfile.write(b'<title>Drag test</title><style>body{margin:0;background:white}a{position:absolute;left:250px;top:200px;padding:40px;background:#cddefe}</style><a href="/dropped">Drag link</a>')


class Fixture:
    def __init__(self, base, left, width, mode, tree=False):
        self.root = crowded_profile()
        print(self.root, flush=True)
        index = self.root/'Mugi/spaces.toml'
        index.write_text(index.read_text().replace('"Top"',f'"{mode}"'))
        self.path = self.root/'Mugi/spaces/space-1/state.sqlite3'
        with sqlite3.connect(self.path) as db:
            space,data,seq = json.loads(db.execute('select body from session').fetchone()[0])
            space.update(today=['source'],active='source')
            data['tabs']['source'] = dict(id='source',history=[base+'/source'],index=0,sleeping=False)
            if tree:
                data['bookmarks']=[dict(Folder=dict(id='folder',name='Nested',expanded=False,children=[]))]
                for n in range(30):
                    key=f'long-{n}'
                    space['today'].append(key)
                    data['tabs'][key]=dict(id=key,history=[base+f'/long-{n}'],name=key,index=0,sleeping=False)
            db.execute('update session set body=?',[json.dumps([space,data,seq]).encode()])
        self.proc = subprocess.Popen([os.environ.get('MUGI_SMOKE_EXE',ROOT/'target/debug/mugi.exe')],env=dict(os.environ,LOCALAPPDATA=str(self.root)))
        self.hwnd = wait(lambda: window(self.proc.pid))
        self.place(left,width)

    def place(self,left,width):
        r,client=RECT(),RECT()
        user.GetWindowRect(self.hwnd,c.byref(r))
        user.GetClientRect(self.hwnd,c.byref(client))
        user.SetWindowPos(self.hwnd,0,left,45,width+r.right-r.left-client.right,800+r.bottom-r.top-client.bottom,0x40)
        time.sleep(.4)
        self.width=width
        self.origin=POINT()
        user.ClientToScreen(self.hwnd,c.byref(self.origin))
        user.GetClientRect(self.hwnd,c.byref(client))
        assert (client.right,client.bottom)==(width,800),(client.right,client.bottom)

    def xy(self,x,y):
        return self.origin.x+x,self.origin.y+y

    def chrome(self,x,y):
        return user.WindowFromPoint(POINT(*self.xy(x,y))) == self.hwnd

    def snap(self,name):
        ImageGrab.grab((*self.xy(0,0),*self.xy(self.width,800))).save(self.root/f'{name}.png')

    def state(self):
        with sqlite3.connect(self.path.as_uri()+'?mode=ro',uri=True) as db:
            return json.loads(db.execute('select body from session').fetchone()[0])

    def close(self):
        user.PostMessageW(self.hwnd,16,0,0)
        assert self.proc.wait(10)==0


def move(xy, delay=.25):
    assert user.SetCursorPos(*xy)
    time.sleep(delay)


pointer_held = False


def press(app,xy):
    global pointer_held
    move(xy,.1)
    assert user.GetAncestor(user.WindowFromPoint(POINT(*xy)),2)==app.hwnd
    user.mouse_event(2,0,0,0,0)
    pointer_held = True
    time.sleep(.1)


def release():
    global pointer_held
    user.mouse_event(4,0,0,0,0)
    pointer_held = False
    time.sleep(.6)


def drag(app,start,end):
    press(app,start)
    move((start[0]-12,start[1]),.14)
    for n in range(1,21):
        move(tuple(a+(b-a)*n//20 for a,b in zip(start,end)),.025)


def exercise(base,apps):
    target = Fixture(base,30,1260,'Sidebar')
    apps.append(target)
    xy=target.xy
    wait(lambda: not target.chrome(400,400))
    wait(lambda: ImageGrab.grab((*xy(537,255),*xy(541,259))).getpixel((0,0))==(205,222,254))
    target.snap('opened')
    press(target,xy(220,32))
    release()
    assert not target.chrome(90,290), 'sidebar did not collapse'
    move(xy(5,320),.48)
    target.snap('drawer')
    assert target.chrome(90,290), 'missed edge'
    move(xy(135,400))
    move(xy(410,400),.06)
    assert target.chrome(90,290), 'no grace period'
    move(xy(120,420))
    assert target.chrome(90,290), 'lost drawer on return'
    move(xy(650,440),.5)
    assert not target.chrome(90,290), 'drawer stuck over WebView'
    move(xy(1210,10),.4)
    target.snap('corner')
    assert target.chrome(1170,36), 'missed caption edge'
    move(xy(1170,36))
    assert target.chrome(1170,36), 'caption vanished over buttons'
    move(xy(670,300),.52)
    assert not target.chrome(1170,36), 'caption stuck'
    print('Drawer, grace period, WebView exit and caption hover passed')
    drag(target,xy(310,252),xy(6,250))
    time.sleep(.5)
    target.snap('link-edge')
    assert target.chrome(90,290),'link failed to reveal'
    move(xy(38,230),.1)
    move(xy(90,184),.32)
    target.snap('link-landing')
    release()
    wait(lambda: target.state()[1]['bookmarks'],3)
    assert target.state()[1]['bookmarks'][0]['Link']['url']==base+'/dropped'
    assert len(target.state()[1]['tabs'])==1
    print('WebView -> hidden drawer -> bookmark passed')
    move(xy(630,390),.55)
    assert not target.chrome(90,290)
    source=Fixture(base,1330,1000,'Top')
    apps.append(source)
    wait(lambda: ImageGrab.grab((*source.xy(538,264),*source.xy(542,268))).getpixel((0,0))==(205,222,254))
    drag(source,source.xy(545,282),xy(5,265))
    time.sleep(.6)
    target.snap("cross-edge")
    assert target.chrome(90,290),'inactive target did not open'
    move(xy(100,267))
    target.snap('external')
    release()
    wait(lambda: target.state()[0]['pinned'],3)
    space,data,_=target.state()
    assert data['tabs'][space['pinned'][0]]['history'][0]==base+'/dropped'
    print('Separate process -> hidden drawer -> pinned passed')
    move(xy(650,470),.65)
    press(target,xy(600,470))
    release()
    move(xy(6,420),.55)
    target.snap('before-internal')
    drag(target,xy(95,210),xy(90,347))
    target.snap('internal')
    release()
    wait(lambda: len(target.state()[0]['today'])==2,3)
    assert len(target.state()[1]['bookmarks'])==1
    print('Bookmark back to today inside drawer passed')
    move(xy(6,400),.55)
    drag(target,xy(85,85),xy(80,183))
    target.snap('address')
    release()
    wait(lambda: len(target.state()[1]['bookmarks'])==2,3)
    print('Address copy into bookmarks passed')
    move(xy(6,400),.55)
    target.snap('before-split')
    drag(target,xy(90,328),xy(100,416))
    time.sleep(.75)
    target.snap('split')
    release()
    wait(lambda: target.state()[0]['split'],3)
    first,second=target.state()[0]['split']
    assert target.state()[0]['active']==second and second==space['pinned'][0]
    move(xy(630,490),.55)
    assert target.chrome(630,490)
    user.mouse_event(8,0,0,0,0)
    user.mouse_event(16,0,0,0,0)
    wait(lambda: target.state()[0]['split']==[second,first],3)
    drag(target,xy(630,460),xy(760,460))
    release()
    assert target.chrome(760,460) and not target.chrome(630,460)
    target.place(40,700)
    time.sleep(.55)
    target.snap('stacked')
    assert target.chrome(350,485)
    drag(target,xy(350,485),xy(350,410))
    release()
    assert target.chrome(350,410) and not target.chrome(350,485)
    move(xy(350,410))
    for _ in range(2):
        user.mouse_event(2,0,0,0,0)
        user.mouse_event(4,0,0,0,0)
        time.sleep(.065)
    time.sleep(.4)
    assert target.chrome(350,404) and not target.chrome(350,410)
    print('Dwell split, swap, horizontal and vertical resize, double click reset passed')


class TextSource:
    """Send a Unicode URL from a separate Windows Forms process."""
    def __init__(self,url):
        script = """
Add-Type -AssemblyName System.Windows.Forms
$form = New-Object System.Windows.Forms.Form
$form.StartPosition = 'Manual'
$form.SetBounds(1430,260,350,180)
$form.Text = 'Mugi OLE fixture'
$form.Add_MouseDown({ $form.DoDragDrop($env:MUGI_TEST_LINK, [Windows.Forms.DragDropEffects]::Copy) })
$form.ShowDialog()
"""
        self.proc=subprocess.Popen(['powershell.exe','-NoProfile','-STA','-Command',script],
            env=dict(os.environ,MUGI_TEST_LINK=url),creationflags=subprocess.CREATE_NO_WINDOW)
        self.hwnd=wait(lambda:window(self.proc.pid))
        self.start=(1570,345)

    def close(self):
        user.PostMessageW(self.hwnd,16,0,0)
        self.proc.wait(8)


def split_buttons(base, apps):
    target = Fixture(base, 30, 1260, 'Top')
    apps.append(target)
    xy = target.xy
    wait(lambda: ImageGrab.grab((*xy(538,264),*xy(542,268))).getpixel((0,0)) == (205,222,254))
    top = xy(1056,24)
    def badge(color, x=1056, y=24):
        region = ImageGrab.grab((*xy(x-22,y-24), *xy(x+24,y+22)))
        return sum(n for n, rgb in region.getcolors(4096) if rgb == color) > 30
    amber, green = (255,200,88), (20,131,86)
    drag(target,xy(545,282),xy(680,320))
    target.snap('page-hint')
    assert badge(amber), 'missing hint while still over the page'
    user.keybd_event(27,0,0,0)
    user.keybd_event(27,0,2,0)
    release()
    assert not badge(amber) and not target.state()[0].get('split')
    drag(target,xy(545,282),top)
    time.sleep(.18)
    target.snap('top-drop')
    assert badge(green), 'missing split drop feedback'
    release()
    wait(lambda: target.state()[0].get('split'),3)
    space,data,_ = target.state()
    first,second = space['split']
    assert first == 'source' and second == space['active']
    assert data['tabs'][second]['history'][-1] == base+'/dropped'
    assert not badge(green) and not badge(amber)
    print('Page hint, cancel, immediate drop on top split button passed')
    source = TextSource(base+'/external-split')
    apps.append(source)
    drag(source,source.start,top)
    release()
    wait(lambda: len(target.state()[1]['tabs']) == 3,3)
    space,data,_ = target.state()
    third,other = space['split']
    assert other == second and 'source' in data['tabs']
    assert data['tabs'][third]['history'][-1] == base+'/external-split'
    print('External text, preserved active right pane and displaced tab passed')
    press(target,top)
    release()
    wait(lambda: not target.state()[0].get('split'),3)
    press(target,xy(1020,24))
    release()
    target.snap('toolbar-switched')
    assert not target.chrome(630,752), 'unexpected status toast after switching toolbar'
    drag(target,xy(90,70),xy(90,175))
    assert badge(amber,220,70)
    move(xy(220,70),.14)
    target.snap('side-drop')
    assert badge(green,220,70)
    release()
    wait(lambda: target.state()[0].get('split'),3)
    space,data,_ = target.state()
    assert len(data['tabs'])==4 and space['split'][0] == third
    assert data['tabs'][space['split'][1]]['history'][-1] == base+'/external-split'
    print('Click to exit split, switch toolbar and drag address to sidebar split button passed')
    press(target,xy(220,70))
    release()
    press(target,xy(220,32))
    release()
    drag(source,source.start,xy(5,265))
    wait(lambda: target.chrome(90,290))
    move(xy(115,165),.18)
    assert badge(amber,226,83)
    move(xy(226,83),.12)
    assert badge(green,226,83)
    release()
    wait(lambda: len(target.state()[1]['tabs']) == 5,3)
    updated = target.state()[0]
    assert updated['split'][0] == space['active']
    assert not target.chrome(90,290)
    print('External drop onto hidden drawer split button and automatic dismissal passed')


def native_drops(base,apps):
    target=Fixture(base,30,1260,'Top',tree=True)
    apps.append(target)
    source=TextSource(base+'/native')
    apps.append(source)
    xy=target.xy
    time.sleep(.75)
    target.snap('folders')
    drag(source,source.start,xy(100,155))
    time.sleep(.72)
    move(xy(90,286),.15)
    release()
    wait(lambda: len(target.state()[0]['today'])==32,3)
    space,data,_ = target.state()
    assert data['tabs'][space['today'][0]]['history'][0]==base+'/native'
    assert not data['bookmarks'][0]['Folder']['expanded']
    print('WinForms -> new tab, unrelated folder preview closed')
    drag(source,source.start,xy(100,155))
    time.sleep(.72)
    target.snap('expanded')
    move(xy(95,194))
    release()
    wait(lambda: target.state()[1]['bookmarks'][0]['Folder']['children'],3)
    assert target.state()[1]['bookmarks'][0]['Folder']['children'][0]['Link']['url']==base+'/native'
    print('WinForms Unicode URL -> hover-open folder -> empty child passed')
    target.snap('pre-scroll')
    drag(source,source.start,xy(100,742))
    time.sleep(1.2)
    target.snap('scrolled')
    user.keybd_event(27,0,0,0)
    user.keybd_event(27,0,2,0)
    time.sleep(.2)
    release()
    assert len(target.state()[1]['tabs'])==32
    target.snap('cancel')
    time.sleep(.42)
    target.snap('idle')
    from PIL import Image, ImageChops
    def rows(name):
        return Image.open(target.root/f'{name}.png').crop((15,120,230,700))
    assert ImageChops.difference(rows('pre-scroll'),rows('cancel')).getbbox()
    assert not ImageChops.difference(rows('cancel'),rows('idle')).getbbox()
    print('Continuous external autoscroll, Esc, stable scroll and no insertion passed')
    source.close()
    apps.pop()
    source = TextSource(base+'/address')
    apps.append(source)
    active = target.state()[0]['active']
    drag(source,source.start,xy(640,25))
    release()
    wait(lambda: target.state()[1]['tabs'][active]['history'][-1]==base+'/address',4)
    assert len(target.state()[1]['tabs'])==32
    print('WinForms -> address navigation passed')
    favorites = target.state()[1]['favorites']
    drag(target,xy(35,72),xy(213,72))
    user.keybd_event(27,0,0,0)
    user.keybd_event(27,0,2,0)
    time.sleep(.25)
    release()
    assert target.state()[1]['favorites']==favorites
    drag(target,xy(35,72),xy(213,72))
    release()
    wait(lambda: target.state()[1]['favorites']==favorites[1:]+favorites[:1],3)
    print('Internal Esc and horizontal favorite reorder passed')


if __name__=='__main__':
    assert user.GetSystemMetrics(0)>=2400 and user.GetSystemMetrics(1)>=900
    apps=[]
    saved=POINT()
    user.GetCursorPos(c.byref(saved))
    with http.server.ThreadingHTTPServer(('127.0.0.1',0), Links) as server:
        threading.Thread(target=server.serve_forever,daemon=True).start()
        try:
            base=f'http://127.0.0.1:{server.server_port}'
            if not os.environ.get('MUGI_NATIVE_ONLY'):
                split_buttons(base,apps)
                for app in reversed(apps):
                    app.close()
                apps.clear()
                if os.environ.get('MUGI_SPLIT_ONLY'):
                    raise SystemExit(0)
                exercise(base,apps)
                for app in reversed(apps):
                    app.close()
                apps.clear()
            native_drops(base,apps)
        finally:
            if pointer_held:
                release()
            user.SetCursorPos(saved.x,saved.y)
            for app in reversed(apps):
                app.close()
            server.shutdown()
