"""Windows x64 smoke test for the notification icon. Does not open a source."""
from ctypes import Structure, windll, c_char, sizeof, byref, create_unicode_buffer, WINFUNCTYPE
from ctypes import wintypes as wt
from pathlib import Path
import tempfile
import subprocess
import time
import os

class IconID(Structure):
    _fields_ = [('size', wt.DWORD), ('hwnd', wt.HWND), ('id', wt.UINT), ('guid', c_char * 16)]

def check(ok, message):
    if not ok:
        raise RuntimeError(message)

u = windll.user32
exe = Path(__file__).resolve().parents[1] / 'Nava.exe'
with tempfile.TemporaryDirectory() as tmp:
    app = subprocess.Popen([exe], env=dict(os.environ, LOCALAPPDATA=tmp, USERPROFILE=tmp))
    matches = []
    @WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def inspect_window(hwnd, _):
        pid = wt.DWORD()
        u.GetWindowThreadProcessId(hwnd, byref(pid))
        name = create_unicode_buffer(120)
        u.GetClassNameW(hwnd, name, 120)
        if pid.value == app.pid and name.value == 'NavaStudio':
            matches.append(hwnd)
        return True
    try:
        for i in range(80):
            u.EnumWindows(inspect_window, 0)
            if matches:
                break
            time.sleep(.1)
        check(matches, 'Main window not found')
        window = wt.HWND(matches[0])
        icon = IconID(sizeof(IconID), window, 6)
        def present():
            return windll.shell32.Shell_NotifyIconGetRect(byref(icon), byref(wt.RECT())) >= 0
        time.sleep(.7)
        check(present(), 'Missing Windows icon')
        u.SendMessageW(window, u.RegisterWindowMessageW('TaskbarCreated'), 0, 0)
        time.sleep(.6)
        check(present(), 'Icon missing after simulated Explorer restart')
        u.ShowWindow(window, 6)
        time.sleep(.3)
        check(u.IsIconic(window), 'Could not minimize')
        u.SendMessageW(window, 0x800a, 0, (6 << 16) | 1025)
        time.sleep(.4)
        check(not u.IsIconic(window), 'Keyboard restore failed')
    finally:
        if matches:
            u.PostMessageW(wt.HWND(matches[0]), 16, 0, 0)
        try:
            app.wait(timeout=10)
        except subprocess.TimeoutExpired:
            app.terminate()
            app.wait(timeout=5)
            raise
    check(app.returncode == 0 and not present(), 'Shutdown or notification cleanup failed')
    print('Tray registration, taskbar notification, restore and exit verified.')

