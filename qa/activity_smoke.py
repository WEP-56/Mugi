"""Download and silent video smoke test at 100% scaling. Needs Pillow, OpenCV and NumPy."""
import ctypes as c
import http.server
import json
import os
import sqlite3
import subprocess
import threading
import time
from ctypes.wintypes import RECT
from pathlib import Path

from windows_smoke import ROOT, crowded_profile, seen, Site, user, wait, window, tomllib

exe = os.environ.get("MUGI_SMOKE_EXE", ROOT/"target/debug/mugi.exe")
from PIL import Image
profile=crowded_profile()
print(profile)
folder=profile/"downloads"
folder.mkdir()
prefs=profile/"Mugi/spaces/space-1/webview/EBWebView/Default/Preferences"
prefs.parent.mkdir(parents=True)
prefs.write_text(json.dumps({"download":{"default_directory":str(folder),"prompt_for_download":False}}))

import cv2
import numpy as np
clip=profile/"silent.webm"
video=cv2.VideoWriter(str(clip),cv2.VideoWriter_fourcc(*"VP80"),4,(160,90))
assert video.isOpened()
for i in range(240):
    frame=np.zeros((90,160,3),np.uint8)
    frame[:]=[52,35,23]
    cv2.circle(frame,(i%140+10,45),7,(221,202,140),-1)
    video.write(frame)
video.release()

class ActivitySite(Site):
    def do_GET(self):
        seen.append(self.path)
        self.send_response(200)
        if self.path=="/silent.webm":
            body=clip.read_bytes()
            self.send_header("Content-Type","video/webm")
            self.send_header("Content-Length",str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if self.path=="/file":
            self.send_header("Content-Type","application/octet-stream")
            self.send_header("Content-Disposition",f'attachment; filename="Mugi-{profile.name}.txt"')
            self.send_header("Content-Length",str(65536*120))
            self.end_headers()
            try:
                for i in range(120):
                    self.wfile.write(b"0123456789abcdef"*4096)
                    time.sleep(.1)
            except ConnectionError:
                pass
            return
        self.send_header("Content-Type","text/html")
        self.end_headers()
        if self.path=="/player":
            self.wfile.write(b"""<title>Evening Light</title><body style="background:#172334"><video muted playsinline></video><script>
const v=document.querySelector("video");
navigator.mediaSession.metadata=new MediaMetadata({title:"Evening Light",artist:"Mugi Studio"});
fetch("/silent.webm").then(r=>r.blob()).then(blob=>{v.src=URL.createObjectURL(blob);v.play()});
v.onseeked=()=>fetch("/seek?"+Math.floor(v.currentTime));
v.onvolumechange=()=>fetch("/volume?"+v.volume);
v.onratechange=()=>fetch("/rate?"+v.playbackRate);
v.onplaying=()=>fetch("/playing");
v.onpause=()=>fetch("/paused");
if (!sessionStorage.started && !localStorage.started) {localStorage.started="1";setTimeout(()=>{const a=document.createElement('a');a.href='/file';a.download='test.txt';a.click()},1500)}
</script>""")

def click(x,y):
    for msg in (512,513,514):
        user.SendMessageW(hwnd,msg,int(msg==513),x+(y<<16))
        time.sleep(.03)
    time.sleep(.25)

def capture(name):
    g=c.windll.gdi32
    dc=user.GetDC(hwnd)
    mem=g.CreateCompatibleDC(dc)
    bm=g.CreateCompatibleBitmap(dc,1260,800)
    old=g.SelectObject(mem,bm)
    user.PrintWindow(hwnd,mem,3)
    buf=c.create_string_buffer(1260*800*4)
    g.GetBitmapBits(bm,len(buf),buf)
    Image.frombytes("RGB",(1260,800),buf.raw,"raw","BGRX").save(ROOT/f"target/{name}.png")
    g.SelectObject(mem,old)
    g.DeleteObject(bm)
    g.DeleteDC(mem)
    user.ReleaseDC(hwnd,dc)

def current():
    return tomllib.loads((profile/"Mugi/spaces.toml").read_text(encoding="utf8"))["current"]

def downloads(space="space-1"):
    with sqlite3.connect(profile/f"Mugi/spaces/{space}/state.sqlite3") as db:
        return json.loads(db.execute("select body from session").fetchone()[0])[1].get("downloads",[])

with http.server.ThreadingHTTPServer(("127.0.0.1",0),ActivitySite) as server:
    threading.Thread(target=server.serve_forever,daemon=True).start()
    app=subprocess.Popen([exe],env=dict(os.environ,LOCALAPPDATA=str(profile)),stderr=(profile/"log").open("wb"))
    hwnd=wait(lambda:window(app.pid))
    try:
        time.sleep(1)
        click(640,25)
        for char in f"http://127.0.0.1:{server.server_port}/player":
            user.SendMessageW(hwnd,258,ord(char),1)
        time.sleep(.2)
        user.PostMessageW(hwnd,256,13,1)
        user.PostMessageW(hwnd,257,13,1)
        wait(lambda:"/playing" in seen)
        wait(lambda:"/file" in seen,6)
        time.sleep(1.8)
        print(downloads(),seen)
        click(974,25)
        capture("downloads")
        click(952,80)
        capture("media")
        click(1041,232)
        wait(lambda:"/paused" in seen,4)
        click(1041,232)
        wait(lambda:seen.count("/playing")>=2,4)
        click(1010,278)
        wait(lambda:any(path.startswith("/volume?") and .45 < float(path.split("?")[1]) < .55 for path in seen),3)
        click(1198,278)
        wait(lambda:"/rate?1.25" in seen,3)
        capture("media")
        click(1050,185)
        wait(lambda:any(path.startswith("/seek?") and 30 <= int(path.split("?")[1]) <= 35 for path in seen),3)
        click(875,80)
        click(1168,141)
        wait(lambda:downloads()[0]["status"]=="Paused",4)
        capture("paused")
        click(1168,141)
        wait(lambda:downloads()[0]["status"]=="Running",4)
        click(1205,141)
        wait(lambda:downloads()[0]["status"]=="Cancelled",4)
        print("Pause/resume/cancel and video controls verified")
        click(1168,141)
        wait(lambda:seen.count("/file")==2,6)
        wait(lambda:len(downloads())==2 and downloads()[0]["bytes"]>0)
        click(106,772)
        wait(lambda:current()=="space-2",4)
        assert not downloads("space-2")
        wait(lambda:downloads()[0]["status"]=="Done",22)
        assert not downloads("space-2")
        capture("before-switch")
        click(70,772)
        capture("after-switch")
        wait(lambda:current()=="space-1",4)
        saved=Path(downloads()[0]["path"])
        with sqlite3.connect(profile/"Mugi/spaces/space-1/state.sqlite3") as db:
            assert len(json.loads(db.execute("select body from session").fetchone()[0])[0]["today"])==1
        assert saved.parent==folder and saved.stat().st_size==65536*120
        click(974,25)
        time.sleep(.5)
        capture("complete")
        click(1220,80)
        def key(code):
            user.PostMessageW(hwnd,256,code,1)
            user.PostMessageW(hwnd,257,code,1)
            time.sleep(.8)
        def size():
            rect=RECT()
            user.GetClientRect(hwnd,c.byref(rect))
            return rect.right,rect.bottom
        original=size()
        key(122)
        print("F11",original,size())
        assert size()!=original
        key(122)
        wait(lambda:size()==original)
        print("Retry, completion, file size and F11 verified")
    finally:
        print(seen,downloads())
        user.PostMessageW(hwnd,16,0,0)
        app.wait(12)

    before = downloads()
    app = subprocess.Popen([exe], env=dict(os.environ,LOCALAPPDATA=str(profile)),
                           stderr=(profile/"restart.log").open("wb"))
    hwnd = wait(lambda:window(app.pid))
    try:
        wait(lambda:seen.count("/player")==2)
        time.sleep(2)
        assert seen.count("/file")==2
        assert downloads()==before and not downloads("space-2")
        click(974,25)
        capture("restored")
        click(1180,277)
        wait(lambda:not downloads(),4)
        assert saved.is_file()
        print("Background transfer, isolation, restart and history cleanup passed")
    finally:
        user.PostMessageW(hwnd,16,0,0)
        app.wait(12)
        server.shutdown()
