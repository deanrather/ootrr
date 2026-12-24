"""A small always-on-top pop-up that says which item arrived and who sent it.

The game shows a received item's own get window, but not who sent it, and quiet items (rupees and
other junk) come with no window at all. The client draws this pop-up over the game instead: a
borderless window in the bottom right corner of the main screen that never takes the focus and lets
clicks through. Each line stays a few seconds; newer lines push older ones up.

Only Windows draws it (Longshot runs there). It uses the Win32 API through ctypes, so the frozen
Archipelago build needs nothing more. Anywhere else, or if the window cannot be made, it does
nothing. A game in exclusive full screen covers it: use borderless or windowed mode.
"""

import queue
import sys
import threading
import time
from typing import List, NamedTuple, Optional, Tuple

SHOW = 6.0
LINES = 5
WIDTH = 460
ROW = 34
PAD = 10
MARGIN = 24
ALPHA = 225
BACK = (22, 22, 28)
ITEM = (255, 214, 90)
TEXT = (225, 225, 232)


class Line(NamedTuple):
    item: str
    rest: str
    until: float


def words(item: str, sender: Optional[str], own: bool) -> Tuple[str, str]:
    """The item, then what follows it on its line."""
    if own:
        return item, " (your own)"
    if sender:
        return item, f" from {sender}"
    return item, ""


class Toasts:
    """Pop-ups for received items. push() may be called from any thread."""

    def __init__(self, seconds: float = SHOW) -> None:
        self.seconds = seconds
        self.enabled = sys.platform == "win32"
        self.q: "queue.Queue[Optional[Tuple[str, str]]]" = queue.Queue()
        self.thread: Optional[threading.Thread] = None
        self.failed = False

    def push(self, item: str, rest: str = "") -> None:
        if not self.enabled or self.failed:
            return
        if self.thread is None:
            self.thread = threading.Thread(target=self._run, name="ootrr pop-ups", daemon=True)
            self.thread.start()
        self.q.put((item, rest))

    def close(self) -> None:
        if self.thread is not None:
            self.q.put(None)

    def _run(self) -> None:
        try:
            _Window(self).loop()
        except Exception:
            self.failed = True


class _Window:
    def __init__(self, owner: Toasts) -> None:
        import ctypes
        from ctypes import wintypes as w

        self.c = ctypes
        self.w = w
        self.owner = owner
        self.lines: List[Line] = []
        u, g, k = ctypes.windll.user32, ctypes.windll.gdi32, ctypes.windll.kernel32
        self.u, self.g = u, g
        LRESULT = ctypes.c_ssize_t
        self.WNDPROC = ctypes.WINFUNCTYPE(LRESULT, w.HWND, w.UINT, w.WPARAM, w.LPARAM)
        u.DefWindowProcW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
        u.DefWindowProcW.restype = LRESULT
        u.CreateWindowExW.argtypes = [w.DWORD, w.LPCWSTR, w.LPCWSTR, w.DWORD, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, w.HWND, w.HMENU, w.HINSTANCE, w.LPVOID]
        u.CreateWindowExW.restype = w.HWND
        u.SetWindowPos.argtypes = [w.HWND, w.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, w.UINT]
        u.SetLayeredWindowAttributes.argtypes = [w.HWND, w.COLORREF, w.BYTE, w.DWORD]
        u.ShowWindow.argtypes = [w.HWND, ctypes.c_int]
        u.InvalidateRect.argtypes = [w.HWND, w.LPVOID, w.BOOL]
        u.SetTimer.argtypes = [w.HWND, ctypes.c_size_t, w.UINT, w.LPVOID]
        u.SetTimer.restype = ctypes.c_size_t
        u.BeginPaint.argtypes = [w.HWND, w.LPVOID]
        u.BeginPaint.restype = w.HDC
        u.EndPaint.argtypes = [w.HWND, w.LPVOID]
        u.FillRect.argtypes = [w.HDC, ctypes.POINTER(w.RECT), w.HBRUSH]
        u.DrawTextW.argtypes = [w.HDC, w.LPCWSTR, ctypes.c_int, ctypes.POINTER(w.RECT), w.UINT]
        u.GetMessageW.argtypes = [ctypes.POINTER(w.MSG), w.HWND, w.UINT, w.UINT]
        u.DispatchMessageW.argtypes = [ctypes.POINTER(w.MSG)]
        u.SystemParametersInfoW.argtypes = [w.UINT, w.UINT, w.LPVOID, w.UINT]
        u.PostQuitMessage.argtypes = [ctypes.c_int]
        g.CreateSolidBrush.argtypes = [w.COLORREF]
        g.CreateSolidBrush.restype = w.HBRUSH
        g.CreateFontW.argtypes = [ctypes.c_int] * 5 + [w.DWORD] * 8 + [w.LPCWSTR]
        g.CreateFontW.restype = w.HFONT
        g.SelectObject.argtypes = [w.HDC, w.HGDIOBJ]
        g.SelectObject.restype = w.HGDIOBJ
        g.SetTextColor.argtypes = [w.HDC, w.COLORREF]
        g.SetBkMode.argtypes = [w.HDC, ctypes.c_int]
        k.GetModuleHandleW.restype = w.HMODULE

        class WNDCLASSW(ctypes.Structure):
            _fields_ = [("style", w.UINT), ("lpfnWndProc", self.WNDPROC), ("cbClsExtra", ctypes.c_int), ("cbWndExtra", ctypes.c_int), ("hInstance", w.HINSTANCE), ("hIcon", w.HICON), ("hCursor", w.HANDLE), ("hbrBackground", w.HBRUSH), ("lpszMenuName", w.LPCWSTR), ("lpszClassName", w.LPCWSTR)]

        class PAINTSTRUCT(ctypes.Structure):
            _fields_ = [("hdc", w.HDC), ("fErase", w.BOOL), ("rcPaint", w.RECT), ("fRestore", w.BOOL), ("fIncUpdate", w.BOOL), ("rgbReserved", w.BYTE * 32)]

        self.PAINTSTRUCT = PAINTSTRUCT
        self.proc = self.WNDPROC(self._proc)
        inst = k.GetModuleHandleW(None)
        name = "OOTRRApPopup"
        wc = WNDCLASSW(lpfnWndProc=self.proc, hInstance=inst, lpszClassName=name)
        u.RegisterClassW(ctypes.byref(wc))
        self.back = g.CreateSolidBrush(rgb(BACK))
        self.font = g.CreateFontW(-20, 0, 0, 0, 600, 0, 0, 0, 0, 0, 0, 5, 0, "Segoe UI")
        ex = 0x00000008 | 0x00000080 | 0x08000000 | 0x00080000 | 0x00000020  # topmost, tool window, no activate, layered, click through
        self.hwnd = u.CreateWindowExW(ex, name, "OOTRR", 0x80000000, 0, 0, WIDTH, ROW, None, None, inst, None)
        if not self.hwnd:
            raise OSError("the pop-up window could not be made")
        u.SetLayeredWindowAttributes(self.hwnd, 0, ALPHA, 2)
        u.SetTimer(self.hwnd, 1, 200, None)

    def loop(self) -> None:
        msg = self.w.MSG()
        while self.u.GetMessageW(self.c.byref(msg), None, 0, 0) > 0:
            self.u.TranslateMessage(self.c.byref(msg))
            self.u.DispatchMessageW(self.c.byref(msg))

    def _tick(self) -> None:
        now = time.monotonic()
        changed = False
        while True:
            try:
                x = self.owner.q.get_nowait()
            except queue.Empty:
                break
            if x is None:
                self.u.PostQuitMessage(0)
                return
            self.lines.append(Line(x[0], x[1], now + self.owner.seconds))
            changed = True
        keep = [l for l in self.lines if l.until > now][-LINES:]
        if len(keep) != len(self.lines):
            changed = True
        self.lines = keep
        if changed:
            self._place()

    def _place(self) -> None:
        if not self.lines:
            self.u.ShowWindow(self.hwnd, 0)
            return
        area = self.w.RECT()
        self.u.SystemParametersInfoW(0x0030, 0, self.c.byref(area), 0)
        h = ROW * len(self.lines) + PAD
        x, y = area.right - WIDTH - MARGIN, area.bottom - h - MARGIN
        self.u.SetWindowPos(self.hwnd, self.w.HWND(-1), x, y, WIDTH, h, 0x0010 | 0x0040)  # no activate, show
        self.u.InvalidateRect(self.hwnd, None, True)

    def _paint(self, hwnd) -> None:
        c, w = self.c, self.w
        ps = self.PAINTSTRUCT()
        dc = self.u.BeginPaint(hwnd, c.byref(ps))
        whole = w.RECT(0, 0, WIDTH, ROW * len(self.lines) + PAD)
        self.u.FillRect(dc, c.byref(whole), self.back)
        self.g.SelectObject(dc, self.font)
        self.g.SetBkMode(dc, 1)
        for i, l in enumerate(self.lines):
            top = PAD // 2 + i * ROW
            r = w.RECT(PAD + 4, top, WIDTH - PAD, top + ROW)
            fit = w.RECT(r.left, r.top, r.right, r.bottom)
            # DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS, and DT_CALCRECT to measure the item.
            self.u.DrawTextW(dc, l.item, -1, c.byref(fit), 0x20 | 0x400)
            self.g.SetTextColor(dc, rgb(ITEM))
            self.u.DrawTextW(dc, l.item, -1, c.byref(r), 0x20 | 0x4 | 0x8000)
            if l.rest and fit.right < r.right:
                rest = w.RECT(fit.right, r.top, r.right, r.bottom)
                self.g.SetTextColor(dc, rgb(TEXT))
                self.u.DrawTextW(dc, l.rest, -1, c.byref(rest), 0x20 | 0x4 | 0x8000)
        self.u.EndPaint(hwnd, c.byref(ps))

    def _proc(self, hwnd, msg, wp, lp):
        try:
            if msg == 0x0113:  # WM_TIMER
                self._tick()
                return 0
            if msg == 0x000F:  # WM_PAINT
                self._paint(hwnd)
                return 0
            if msg == 0x0014:  # WM_ERASEBKGND: the paint fills it
                return 1
        except Exception:
            pass
        return self.u.DefWindowProcW(hwnd, msg, wp, lp)


def rgb(c: Tuple[int, int, int]) -> int:
    return c[0] | (c[1] << 8) | (c[2] << 16)
