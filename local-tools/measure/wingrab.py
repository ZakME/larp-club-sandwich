# wingrab.py: grab(box=None) -> PIL image of the game's own window (the largest visible one of larp.exe or larp-*.exe) by
# PrintWindow(PW_RENDERFULLCONTENT), so other windows on top of it do not matter. `py -3 -I wingrab.py out.png [x0 y0 x1 y1]`.
import ctypes, re, sys, subprocess
from ctypes import wintypes as W
from PIL import Image
u=ctypes.windll.user32; g=ctypes.windll.gdi32
try: ctypes.windll.shcore.SetProcessDpiAwareness(2)
except Exception: pass
u.GetWindowDC.restype=W.HDC; u.GetWindowDC.argtypes=[W.HWND]; g.CreateCompatibleDC.restype=W.HDC; g.CreateCompatibleDC.argtypes=[W.HDC]
g.CreateCompatibleBitmap.restype=W.HBITMAP; g.CreateCompatibleBitmap.argtypes=[W.HDC,ctypes.c_int,ctypes.c_int]
g.SelectObject.argtypes=[W.HDC,W.HGDIOBJ]; g.SelectObject.restype=W.HGDIOBJ; u.PrintWindow.argtypes=[W.HWND,W.HDC,W.UINT]
g.GetDIBits.argtypes=[W.HDC,W.HBITMAP,W.UINT,W.UINT,ctypes.c_void_p,ctypes.c_void_p,W.UINT]
g.DeleteObject.argtypes=[W.HGDIOBJ]; g.DeleteDC.argtypes=[W.HDC]; u.ReleaseDC.argtypes=[W.HWND,W.HDC]
_h=None
def pids():
    # larp.exe or a test build of it (larp-<name>.exe)
    out=subprocess.run(['tasklist','/FO','CSV','/NH'],capture_output=True,text=True).stdout
    return {int(l.split(',')[1].strip('"')) for l in out.splitlines() if re.match(r'"larp(-(?!launcher)[^"]*)?\.exe"',l.lower())}
def hwnd():
    global _h
    if _h and u.IsWindow(_h): return _h
    ps=pids(); best=[0,None]
    def cb(h,_):
        pid=W.DWORD(); u.GetWindowThreadProcessId(h,ctypes.byref(pid))
        if pid.value in ps and u.IsWindowVisible(h):
            r=W.RECT(); u.GetClientRect(h,ctypes.byref(r)); a=r.right*r.bottom
            if a>best[0]: best[0]=a; best[1]=h
        return True
    u.EnumWindows(ctypes.WINFUNCTYPE(ctypes.c_bool,W.HWND,W.LPARAM)(cb),0); _h=best[1]; return _h
class BIH(ctypes.Structure):
    _fields_=[('biSize',W.DWORD),('biWidth',W.LONG),('biHeight',W.LONG),('biPlanes',W.WORD),('biBitCount',W.WORD),('biCompression',W.DWORD),('biSizeImage',W.DWORD),('a',W.LONG),('b',W.LONG),('c',W.DWORD),('d',W.DWORD)]
def grab(box=None):
    h=hwnd()
    if not h: raise SystemExit('no game window')
    r=W.RECT(); u.GetClientRect(h,ctypes.byref(r)); w,ht=r.right,r.bottom
    wdc=u.GetWindowDC(h); mdc=g.CreateCompatibleDC(wdc); bmp=g.CreateCompatibleBitmap(wdc,w,ht); g.SelectObject(mdc,bmp)
    u.PrintWindow(h,mdc,3)
    bi=BIH(); bi.biSize=ctypes.sizeof(BIH); bi.biWidth=w; bi.biHeight=-ht; bi.biPlanes=1; bi.biBitCount=32
    buf=ctypes.create_string_buffer(w*ht*4); g.GetDIBits(mdc,bmp,0,ht,buf,ctypes.byref(bi),0)
    g.DeleteObject(bmp); g.DeleteDC(mdc); u.ReleaseDC(h,wdc)
    im=Image.frombuffer('RGB',(w,ht),buf,'raw','BGRX',0,1)
    return im.crop(box) if box else im
if __name__=='__main__':
    box=tuple(map(int,sys.argv[2:6])) if len(sys.argv)>=6 else None
    im=grab(box); im.save(sys.argv[1]); print(im.size, 'minimized' if u.IsIconic(hwnd()) else 'shown', 'foreground' if u.GetForegroundWindow()==hwnd() else 'behind')
