"""A mouse and a keyboard for a window on an X server of its own, and as much of a window manager as moving a window
by its title bar needs. Every press goes the whole way a real one goes: the X server, GPUI's events, the part of
the window under the pointer.
"""
import ctypes
import time

MOVE = 8  # _NET_WM_MOVERESIZE_MOVE
NOTIFY = 1 << 19  # SubstructureNotifyMask
POINTER = 1 << 2 | 1 << 3 | 1 << 6  # button press, button release, motion
CLIENT_MESSAGE = 33
KEYS = {'Tab': 0xff09, 'Return': 0xff0d, 'Escape': 0xff1b, 'space': 0x20, 'Left': 0xff51, 'Up': 0xff52, 'Right': 0xff53,
        'Down': 0xff54, 'Home': 0xff50, 'End': 0xff57, 'Prior': 0xff55, 'Next': 0xff56, 'BackSpace': 0xff08,
        'Delete': 0xffff, 'Insert': 0xff63, 'F5': 0xffc2, 'shift': 0xffe1, 'ctrl': 0xffe3, 'alt': 0xffe9}


class ClientMessage(ctypes.Structure):
    _fields_ = [('type', ctypes.c_int), ('serial', ctypes.c_ulong), ('send', ctypes.c_int), ('display', ctypes.c_void_p),
                ('window', ctypes.c_ulong), ('message', ctypes.c_ulong), ('format', ctypes.c_int),
                ('data', ctypes.c_long * 5)]


class Event(ctypes.Union):
    _fields_ = [('type', ctypes.c_int), ('client', ClientMessage), ('room', ctypes.c_long * 24)]


def libraries():
    x, t = ctypes.CDLL('libX11.so.6'), ctypes.CDLL('libXtst.so.6')
    display, window, number = ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int
    x.XOpenDisplay.restype = display
    x.XDefaultRootWindow.argtypes, x.XDefaultRootWindow.restype = [display], window
    x.XInternAtom.argtypes, x.XInternAtom.restype = [display, ctypes.c_char_p, number], ctypes.c_ulong
    x.XSelectInput.argtypes = [display, window, ctypes.c_long]
    x.XSync.argtypes = [display, number]
    x.XPending.argtypes = [display]
    x.XNextEvent.argtypes = [display, ctypes.POINTER(Event)]
    x.XMoveWindow.argtypes = [display, window, number, number]
    x.XSetInputFocus.argtypes = [display, window, number, ctypes.c_ulong]
    x.XGrabPointer.argtypes = [display, window, number, ctypes.c_uint, number, number, window, ctypes.c_ulong, ctypes.c_ulong]
    x.XUngrabPointer.argtypes = [display, ctypes.c_ulong]
    x.XKeysymToKeycode.argtypes, x.XKeysymToKeycode.restype = [display, ctypes.c_ulong], ctypes.c_ubyte
    x.XKeycodeToKeysym.argtypes, x.XKeycodeToKeysym.restype = [display, ctypes.c_ubyte, number], ctypes.c_ulong
    x.XQueryTree.argtypes = [display, window, ctypes.POINTER(window), ctypes.POINTER(window),
                             ctypes.POINTER(ctypes.POINTER(window)), ctypes.POINTER(ctypes.c_uint)]
    x.XGetGeometry.argtypes = [display, window, ctypes.POINTER(window)] + [ctypes.POINTER(number)] * 2 + [ctypes.POINTER(ctypes.c_uint)] * 4
    x.XCloseDisplay.argtypes = [display]
    t.XTestFakeMotionEvent.argtypes = [display, number, number, number, ctypes.c_ulong]
    t.XTestFakeButtonEvent.argtypes = [display, ctypes.c_uint, number, ctypes.c_ulong]
    t.XTestFakeKeyEvent.argtypes = [display, ctypes.c_uint, number, ctypes.c_ulong]
    x.XSetErrorHandler.argtypes = [ctypes.c_void_p]
    return x, t


# a window that goes away between two calls is no reason to end this program, as Xlib would
IGNORE = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p)(lambda *_: 0)


class Hand:
    def __init__(self, display):
        self.x, self.test = libraries()
        self.x.XSetErrorHandler(IGNORE)
        self.display = self.x.XOpenDisplay(display.encode())
        self.root = self.x.XDefaultRootWindow(self.display)
        self.message = self.x.XInternAtom(self.display, b'_NET_WM_MOVERESIZE', 0)
        self.x.XSelectInput(self.display, self.root, NOTIFY)
        self.at = (0, 0)
        self.window = 0
        self.moving = None
        # how many times the window asked to be moved
        self.moves = 0
        self.held = set()
        # when a button last went down
        self.pressed = 0.0

    def sync(self):
        self.x.XSync(self.display, 0)

    def geometry(self, window):
        root, x, y = ctypes.c_ulong(), ctypes.c_int(), ctypes.c_int()
        rest = [ctypes.c_uint() for _ in range(4)]
        self.x.XGetGeometry(self.display, window, root, x, y, *rest)
        return x.value, y.value, rest[0].value, rest[1].value

    def find(self):
        """The program's window: the largest one there. The keyboard goes to it."""
        root, parent, count = ctypes.c_ulong(), ctypes.c_ulong(), ctypes.c_uint()
        children = ctypes.POINTER(ctypes.c_ulong)()
        self.x.XQueryTree(self.display, self.root, root, parent, children, count)
        found = [children[n] for n in range(count.value)]
        self.window = max(found, key=lambda w: self.geometry(w)[2] * self.geometry(w)[3], default=0)
        self.moving = None
        if self.window:
            self.x.XSetInputFocus(self.display, self.window, 2, 0)
            self.sync()

    def place(self, x, y):
        self.x.XMoveWindow(self.display, self.window, int(x), int(y))
        self.sync()

    def listen(self):
        """What the window asked of its window manager since the last look."""
        self.sync()
        event = Event()
        while self.x.XPending(self.display):
            self.x.XNextEvent(self.display, event)
            if event.type == CLIENT_MESSAGE and event.client.message == self.message and event.client.data[2] == MOVE:
                self.moves += 1
                if 1 not in self.held:
                    # a click so short that it was over before the window asked: nothing to move
                    continue
                x, y, _, _ = self.geometry(self.window)
                self.moving = (event.client.data[0] - x, event.client.data[1] - y)
                # from here on the window hears nothing of the mouse, neither where it is nor that it was let go
                self.x.XGrabPointer(self.display, self.root, 1, POINTER, 1, 1, 0, 0, 0)
                self.sync()

    def go(self, x, y):
        self.at = (int(x), int(y))
        self.test.XTestFakeMotionEvent(self.display, -1, *self.at, 0)
        if self.moving:
            self.x.XMoveWindow(self.display, self.window, self.at[0] - self.moving[0], self.at[1] - self.moving[1])
        self.sync()

    def button(self, down, which=1):
        self.test.XTestFakeButtonEvent(self.display, which, int(down), 0)
        (self.held.add if down else self.held.discard)(which)
        if not down and self.moving and which == 1:
            self.moving = None
            self.x.XUngrabPointer(self.display, 0)
        self.sync()

    def press(self, which=1):
        self.pressed = time.time()
        self.button(True, which)

    def let_go(self, which=1):
        self.button(False, which)

    def wheel(self, notches):
        for _ in range(abs(notches)):
            which = 4 if notches > 0 else 5
            self.test.XTestFakeButtonEvent(self.display, which, 1, 0)
            self.test.XTestFakeButtonEvent(self.display, which, 0, 0)
        self.sync()

    def key(self, name):
        """"Tab", "shift+Tab", "ctrl+v", or one letter."""
        *held, last = name.split('+') if len(name) > 1 else [name]
        sign = KEYS.get(last) or ord(last)
        code = self.x.XKeysymToKeycode(self.display, sign)
        if not code:
            return False
        if last not in KEYS and self.x.XKeycodeToKeysym(self.display, code, 0) != sign:
            held = [*held, 'shift']
        codes = [self.x.XKeysymToKeycode(self.display, KEYS[k]) for k in held]
        for c in codes:
            self.test.XTestFakeKeyEvent(self.display, c, 1, 0)
        self.test.XTestFakeKeyEvent(self.display, code, 1, 0)
        self.test.XTestFakeKeyEvent(self.display, code, 0, 0)
        for c in reversed(codes):
            self.test.XTestFakeKeyEvent(self.display, c, 0, 0)
        self.sync()
        return True

    def rest(self):
        """Nothing stays held for the next run."""
        for which in list(self.held):
            self.let_go(which)

    def close(self):
        self.rest()
        self.x.XCloseDisplay(self.display)
        time.sleep(0)
