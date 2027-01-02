"""What the random tester needs of a screen: an X server of its own, the picture it shows, and the rules its words
must keep. See README.md beside this file.
"""
import ctypes
import mmap
import os
import select
import struct
import subprocess
import sys
from pathlib import Path

try:
    from PIL import Image
except ImportError:
    print('fuzz: Pillow is missing (pip install pillow, or apt install python3-pil)', file=sys.stderr)
    sys.exit(2)

HERE = Path(__file__).resolve().parent
WINDOW = HERE.parent
REPO = WINDOW.parent.parent
# The least contrast of words against what is behind them (WCAG's ratio). 3 is WCAG's least for large text and
# for parts of a screen; the app's quietest grey on its panel is above it.
CONTRAST = 3.0


class Broken(Exception):
    """The test could not be done, as apart from a fault it found."""


class Screen:
    """An X server of its own, whose picture is read from the file it keeps it in."""

    def __init__(self, number, size, base):
        self.base, self.size = base, size
        self.folder = self.base / f'x{number}'
        self.folder.mkdir(parents=True)
        # the server takes a free number itself and writes it here once it listens
        heard, told = os.pipe()
        self.server = subprocess.Popen(
            ['Xvfb', '-displayfd', str(told), '-screen', '0', f'{size[0]}x{size[1]}x24', '-nolisten', 'tcp',
             '-fbdir', str(self.folder)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, pass_fds=[told])
        os.close(told)
        said = b''
        while not said.endswith(b'\n') and select.select([heard], [], [], 10)[0]:
            more = os.read(heard, 16)
            if not more:
                break
            said += more
        os.close(heard)
        if not said.strip():
            self.server.kill()
            raise Broken('Xvfb did not start')
        self.name = f':{int(said)}'
        x = ctypes.CDLL('libX11.so.6')
        x.XOpenDisplay.restype = ctypes.c_void_p
        x.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
        x.XDefaultRootWindow.restype = ctypes.c_ulong
        x.XWarpPointer.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_ulong, ctypes.c_int, ctypes.c_int,
                                   ctypes.c_uint, ctypes.c_uint, ctypes.c_int, ctypes.c_int]
        x.XFlush.argtypes = [ctypes.c_void_p]
        self.x = x
        self.display = x.XOpenDisplay(self.name.encode())
        self.root = x.XDefaultRootWindow(self.display)

    def point(self, x, y):
        self.x.XWarpPointer(self.display, 0, self.root, 0, 0, 0, 0, int(x), int(y))
        self.x.XFlush(self.display)

    def picture(self, window):
        with open(self.folder / 'Xvfb_screen0', 'rb') as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as m:
            header = struct.unpack('>25I', m[:100])
            start, stride = header[0] + header[19] * 12, header[12]
            left, top = max(window['x'], 0), max(window['y'], 0)
            wide, tall = min(window['width'], self.size[0] - left), min(window['height'], self.size[1] - top)
            rows = m[start + top * stride:start + (top + tall) * stride]
        whole = Image.frombytes('RGB', (self.size[0], tall), rows, 'raw', 'BGRX', stride)
        return whole.crop((left, 0, left + wide, tall))

    def close(self):
        self.server.terminate()
        self.server.wait(10)


# ---- the rules ----

def part(a, b):
    """What two rectangles (left, top, wide, tall) share: wide and tall of it."""
    return (min(a[0] + a[2], b[0] + b[2]) - max(a[0], b[0]), min(a[1] + a[3], b[1] + b[3]) - max(a[1], b[1]))


def luminance(colour):
    def one(v):
        v /= 255
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
    return 0.2126 * one(colour[0]) + 0.7152 * one(colour[1]) + 0.0722 * one(colour[2])


def ratio(a, b):
    a, b = luminance(a), luminance(b)
    return (max(a, b) + 0.05) / (min(a, b) + 0.05)


def ground(colours, letters):
    """What is behind words whose letters have this colour: the colour most of it has. In a photo hardly two points are
    alike, and the colour there is most of is the letters' own. Then it is the middle of all the others."""
    count, most = max(colours)
    points = sum(n for n, _ in colours)
    if 2 * count >= points or any(abs(a - b) > 2 for a, b in zip(most, letters)):
        return most
    return [sum(n * colour[i] for n, colour in colours if colour != most) / (points - count) for i in range(3)]


def rules(boxes, window, picture, scrolls=False):
    """What is wrong with the text of one screen, as lines of words. Boxes are in GPUI's px."""
    found = []
    scale = window['scale']
    wide, tall = window['width'] / scale, window['height'] / scale
    seen = []
    for box in boxes:
        words, room, ink, clip = box['words'], box['room'], box['ink'], box['clip']
        if not words.strip() or box['colour'][3] == 0:
            continue
        # what scrolled or rolled out of its part altogether is not on the screen
        sideways, down = part(ink, clip)
        if sideways <= 0 or down <= 0:
            continue
        said = words if len(words) <= 60 else words[:57] + '...'
        if words.rstrip().endswith('\u2026'):
            found.append(f'cut: "{said}" was shortened to fit')
        # the figure's letters are set closer than the font has them
        if ink[2] > room[2] + (8 if box['size'] > 40 else 0.6):
            found.append(f'cut: "{said}" is {ink[2]:.0f} wide in room for {room[2]:.0f}')
        if box['wraps'] and ink[3] > room[3] + 0.6:
            found.append(f'cut: "{said}" is {ink[3]:.0f} high in room for {room[3]:.0f}')
        width = min(ink[2], room[2])
        if ink[0] < max(clip[0], 0) - 0.6 or ink[0] + width > min(clip[0] + clip[2], wide) + 0.6:
            found.append(f'outside: "{said}" goes over the side of its box or of the window')
        # a part high enough to scroll, below the title bar (the start screen scrolls too, with no panel open)
        pane = scrolls or (clip[1] > 0 and clip[3] >= 150)
        # the letters, without the room a line leaves over and under them
        spare = 0 if box['wraps'] else max(ink[3] - box['size'] * 1.2, 0) / 2
        letters = (ink[0], ink[1] + spare, width, ink[3] - 2 * spare)
        if not pane and (letters[1] < max(clip[1], 0) - 0.6 or letters[1] + letters[3] > min(clip[1] + clip[3], tall) + 0.6):
            found.append(f'outside: "{said}" goes over the top or bottom of its box or of the window')
        # on a screen with a list that scrolls, what is partly scrolled away is left alone
        if pane and (ink[1] < clip[1] - 0.6 or ink[1] + ink[3] > clip[1] + clip[3] + 0.6):
            continue
        for other_said, other in seen:
            sideways, down = part(letters, other)
            if sideways > 1.5 and down > 1.5:
                found.append(f'overlap: "{said}" and "{other_said}"')
        seen.append((said, letters))

        left, top = int(letters[0] * scale), int(letters[1] * scale)
        right, bottom = int((letters[0] + letters[2]) * scale), int((letters[1] + letters[3]) * scale)
        crop = picture.crop((max(left, 0), max(top, 0), min(right, picture.width), min(bottom, picture.height)))
        if crop.width < 2 or crop.height < 2:
            continue
        colours = crop.getcolors(crop.width * crop.height)
        r, g, b, alpha = box['colour']
        behind = ground(colours, [255 * r, 255 * g, 255 * b])
        ink_colour = [alpha * 255 * c + (1 - alpha) * under for c, under in zip((r, g, b), behind)]
        contrast = ratio(ink_colour, behind)
        # words that do not show at all, although their colour would: drawn see-through, or covered on purpose
        if len(colours) == 1 and contrast >= CONTRAST:
            continue
        if contrast < CONTRAST:
            found.append(f'contrast: "{said}" has {contrast:.1f} to what is behind it, at least {CONTRAST} is wanted')
    return found
