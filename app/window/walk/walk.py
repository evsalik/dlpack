#!/usr/bin/env python3
"""Walks the real window through its screens at four sizes, checks the text on each and compares a picture of
it with the kept one. See README.md beside this file.

    python3 -I app/window/walk/walk.py            build, walk, compare
    python3 -I app/window/walk/walk.py --accept   walk again and keep the new pictures where they differ

Ends with 0: all good. 1: a picture differs or a rule is broken. 2: the walk itself could not be done.
"""
import argparse
import concurrent.futures
import ctypes
import fcntl
import gzip
import json
import mmap
import os
import queue
import re
import select
import shutil
import struct
import subprocess
import sys
import threading
import time
import zlib
from pathlib import Path

try:
    from PIL import Image, ImageChops, ImageDraw
except ImportError:
    print('walk: Pillow is missing (pip install pillow, or apt install python3-pil)', file=sys.stderr)
    sys.exit(2)

HERE = Path(__file__).resolve().parent
WINDOW = HERE.parent
REPO = WINDOW.parent.parent
REFS = HERE / 'refs'
# One fixed place: the path of the practice game shows on the Full list, so it is part of the pictures.
BASE = Path('/tmp/dlpack-walk')
SCALES = {'100': '1', '125': '1.25', '150': '1.5', '200': '2'}
SCREEN = (1400, 2400)
# Two pictures of one screen made on one machine are the same to the last bit. This much per colour is let pass,
# so that a rounding in the drawing library of another machine is not a change.
TOLERANCE = 2
# The least contrast of words against what is behind them (WCAG's ratio). 3 is WCAG's least for large text and
# for parts of a screen; the app's quietest grey on its panel is above it.
CONTRAST = 3.0
# A pack that marks a value as highly not recommended, and the word it puts behind it. The Russian one is from
# app/words/ru/pack.txt.
MARKED = BASE / 'pack-marked' / 'pack'
WARNING = {'en': 'Barely playable', 'ru': 'Почти неиграбельно'}
NEWS = '9.9.9 (1 Jan)\n- A first line of news that stands here for the screen walk.\n- A second, longer line, so that a line of news which has to go on into a second line is in the picture too.\n\n9.9.8 (31 Dec)\n- An earlier version.\n\n9.9.7 (30 Dec)\n- One more.\n'


# "ru": the same walk in Russian. Its pictures are not kept: the rules and the words left in English are the check.
LANG = 'en'
# Latin words that stay as they are in a Russian window: names of games, mods, files and units.
KEPT = set('''deadlock pack fps hud ui qol iad hp dx vulkan project sol complock lighting mesh github steam windows
gameinfo gi autoexec cfg video txt mip bias low app english ctrl wraith abrams kelvin yamato gamebanana reflex nvidia
amd intel directx fov fsr dlss gpu cpu exe vpk pak dir vindicta hornet yamato'''.split())


class Broken(Exception):
    pass


# ---- the pack and the practice PCs ----

def make_pack():
    pack = BASE / 'pack' / 'pack'
    shutil.copytree(REPO / 'pack', pack)
    for packed in pack.rglob('*.gz'):
        packed.with_suffix('').write_bytes(gzip.decompress(packed.read_bytes()))
        packed.unlink()
    # the pack's version and changelog change with every release: fixed words stand in their place
    manifest = json.loads((pack / 'manifest.json').read_text(encoding='utf-8-sig'))
    manifest['version'] = '9.9.9'
    (pack / 'manifest.json').write_text(json.dumps(manifest, indent=2), encoding='utf-8')
    (pack / 'CHANGELOG.txt').write_text('9.9.9 (1 Jan)\n- The pack of the screen walk.\n', encoding='utf-8')
    (BASE / 'news.txt').write_text(NEWS, encoding='utf-8')
    return pack


def make_marked(pack):
    """The same pack, but its draw distance goes down to one that is highly not recommended."""
    shutil.copytree(pack, MARKED)
    manifest = json.loads((MARKED / 'manifest.json').read_text(encoding='utf-8'))
    for row in manifest['exact']:
        if row['id'] == 'farz':
            row['from'] = 3500
    manifest['risky'] = [{'id': 'farz', 'below': 4500, 'word': WARNING['en'],
                          'tip': 'Buildings and streets go missing. Only to squeeze out the most FPS.'}]
    # the figures of the published pack say nothing about a distance it does not offer
    for figures in (manifest, manifest.get('tested', {})):
        figures.get('estimate', {}).pop('farz', None)
    (MARKED / 'manifest.json').write_text(json.dumps(manifest, indent=2), encoding='utf-8')


def vpk(path, names):
    """A mod file that holds these names and nothing: what the app reads of a player's own mod."""
    tree = {}
    for name in names:
        folder, name = name.rsplit('/', 1)
        name, ext = name.rsplit('.', 1)
        tree.setdefault(ext, {}).setdefault(folder, []).append(name)
    out = b''
    for ext, folders in tree.items():
        out += ext.encode() + b'\0'
        for folder, files in folders.items():
            out += folder.encode() + b'\0'
            for name in files:
                out += name.encode() + b'\0' + struct.pack('<IHHIIH', zlib.crc32(b''), 0, 0x7FFF, 0, 0, 0xFFFF)
            out += b'\0'
        out += b'\0'
    out += b'\0'
    path.write_bytes(struct.pack('<III', 0x55AA1234, 1, len(out)) + out)


# The game's own file, as short as the app can still read and write it.
GAMEINFO = '''"GameInfo"
{
\tgame \t\t"citadel"
\tFileSystem
\t{
\t\tSearchPaths
\t\t{
\t\t\tGame\t\t\t\tcitadel
\t\t\tGame\t\t\t\tcore
\t\t}
\t}
}
'''
OWN = [
    ['models/heroes_staging/hornet/hornet.vmdl_c'],
    ['panorama/layout/hud_mine.vxml_c', 'sounds/ui/click.vsnd_c'],
    ['panorama/styles/hud_minimap.vcss_c', 'panorama/styles/unit_status.vcss_c'],
    ['models/heroes/kelvin/a.vmdl_c', 'models/heroes/yamato/a.vmdl_c'],
    ['sounds/music/a.vsnd_c'],
]


def make_pc(where, kind):
    """kind: 'new' (never had the pack), 'own' (five mods of the player's own too), 'none' (no game)."""
    game = where / 'game' / 'game' / 'citadel'
    (where / 'steam').mkdir(parents=True)
    # the mark without which the app does not write into a folder
    (where / '.oracle-sandbox').touch()
    if kind == 'none':
        return
    (game / 'addons').mkdir(parents=True)
    (game / 'cfg').mkdir()
    (game / 'steam.inf').write_text('ClientVersion=6000\n')
    (game / 'gameinfo.gi').write_bytes(GAMEINFO.replace('\n', '\r\n').encode())
    shutil.copy(REPO / 'pack' / 'video.txt', game / 'cfg' / 'video.txt')
    if kind == 'own':
        for number, names in enumerate(OWN, start=60):
            vpk(game / 'addons' / f'pak{number}_dir.vpk', names)


def date_backups(pc):
    """A backup's folder is named by the day and time it was made, and the questions show them. Fixed ones, in the
    same order, of this year: the year of today is the one the app leaves out."""
    made = sorted(folder for folder in (pc / 'backup').iterdir() if folder.is_dir())
    for number, folder in enumerate(made):
        folder.rename(folder.with_name(f'{time.gmtime().tm_year}-01-01_12-00-{number:02}'))


# ---- the screen ----

class Screen:
    """An X server of its own, whose picture is read from the file it keeps it in."""

    def __init__(self, number):
        self.folder = BASE / f'x{number}'
        self.folder.mkdir(parents=True)
        # the server takes a free number itself and writes it here once it listens
        heard, told = os.pipe()
        self.server = subprocess.Popen(
            ['Xvfb', '-displayfd', str(told), '-screen', '0', f'{SCREEN[0]}x{SCREEN[1]}x24', '-nolisten', 'tcp',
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
            wide, tall = min(window['width'], SCREEN[0] - left), min(window['height'], SCREEN[1] - top)
            rows = m[start + top * stride:start + (top + tall) * stride]
        whole = Image.frombytes('RGB', (SCREEN[0], tall), rows, 'raw', 'BGRX', stride)
        return whole.crop((left, 0, left + wide, tall))

    def close(self):
        self.server.terminate()
        self.server.wait(10)


# ---- the program ----

class App:
    def __init__(self, exe, screen, pc, pack, scale, log, tmp, env=()):
        tmp.mkdir(parents=True, exist_ok=True)
        environment = dict(os.environ, DISPLAY=screen.name, GPUI_X11_SCALE_FACTOR=scale, TMPDIR=str(tmp),
                           LANG='C.UTF-8', TZ='UTC', **dict(env))
        environment.pop('WAYLAND_DISPLAY', None)
        self.log = open(log, 'ab')
        self.process = subprocess.Popen(
            [str(exe), '--sandbox', str(pc), '--pack', str(pack), '--test', '--news', str(BASE / 'news.txt'), '--lang', LANG],
            env=environment, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log)
        self.answers = queue.Queue()
        threading.Thread(target=self.read, daemon=True).start()
        self.send('painted')
        self.send({'clock': 'stopped'})

    def read(self):
        for line in self.process.stdout:
            answer = json.loads(line)
            if answer.get('re') is not None:
                self.answers.put(answer)
        self.answers.put(None)

    def send(self, word):
        try:
            self.process.stdin.write((json.dumps(word) + '\n').encode())
            self.process.stdin.flush()
            answer = self.answers.get(timeout=20)
        except (BrokenPipeError, queue.Empty):
            answer = None
        if answer is None:
            raise Broken(f'the program ended or did not answer at {json.dumps(word)}')
        if 'error' in answer:
            raise Broken(f'the program refused {json.dumps(word)}: {answer["error"]}')
        return answer

    def settle(self):
        # twice: a movement that only begins with the picture after the first step would stand at its start
        self.send({'adv': 5000})
        self.send({'adv': 5000})
        return self.send('spots')

    def calm(self, there, seconds=20):
        """Lets real time pass until what the desk was asked for (a question, a wait) has arrived and stands.
        `there` says of an answer whether it has."""
        self.send({'clock': 'running'})
        end = time.time() + seconds
        while True:
            answer = self.send({'wait': 100})
            if there(answer) and not answer['moving']:
                break
            if time.time() > end:
                raise Broken('what was asked for did not come')
        self.send('rest')
        self.send({'clock': 'stopped'})

    def run_until(self, state, seconds=20):
        """Lets the clock run until the window's state is one of these words."""
        self.send({'clock': 'running'})
        end = time.time() + seconds
        while True:
            answer = self.send({'wait': 20})
            now = (answer.get('main') or {}).get('state')
            if now in state and not answer['moving']:
                break
            if time.time() > end:
                raise Broken(f'the window stayed in state {now!r}, wanted {state}')
        self.send('rest')
        self.send({'clock': 'stopped'})

    def close(self):
        if self.process.poll() is None:
            try:
                self.process.stdin.write(b'"quit"\n')
                self.process.stdin.flush()
                self.process.wait(10)
            except (BrokenPipeError, subprocess.TimeoutExpired):
                self.process.kill()
        self.log.close()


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
        # the letters, without the room a line leaves over and under them
        spare = 0 if box['wraps'] else max(ink[3] - box['size'] * 1.2, 0) / 2
        letters = (ink[0], ink[1] + spare, width, ink[3] - 2 * spare)
        if not scrolls and (letters[1] < max(clip[1], 0) - 0.6 or letters[1] + letters[3] > min(clip[1] + clip[3], tall) + 0.6):
            found.append(f'outside: "{said}" goes over the top or bottom of its box or of the window')
        # on a screen with a list that scrolls, what is partly scrolled away is left alone
        if scrolls and (ink[1] < clip[1] - 0.6 or ink[1] + ink[3] > clip[1] + clip[3] + 0.6):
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


def presses(spots, scale):
    """What is wrong with where one screen is pressed. A part answers a little beyond what is drawn of it, and no pixel
    of the screen may belong to two parts, or one of them would be pressed in the place of the other. What lies on a
    row lies on it whole: a choice, the name of a mod, the knob of a slider."""
    found, seen = [], []
    # places are whole pixels of the screen, and come back as px of the design
    least = 0.5 / scale
    for spot in spots:
        (left, top, wide, tall), clip = spot['room'], spot['clip']
        sideways, down = part((left, top, wide, tall), clip)
        if sideways <= 0 or down <= 0:
            continue
        name, area = spot['name'], (max(left, clip[0]), max(top, clip[1]), sideways, down)
        for other_name, other in seen:
            sideways, down = part(area, other)
            if sideways < least or down < least:
                continue
            for lies, its, row, whole in ((name, area, other_name, other), (other_name, other, name, area)):
                if re.fullmatch(re.escape(row) + r'-(pick#\d+|name|slide|box|width|height|eye)', lies):
                    if sideways < its[2] - least or down < its[3] - least:
                        found.append(f'press: "{lies}" goes over the edge of its row')
                    break
            else:
                found.append(f'press: "{other_name}" and "{name}" share {sideways:.1f} x {down:.1f} px')
        seen.append((name, area))
    return found


def warm(picture):
    """Which points of a picture are orange, yellow or red: 255 for those, 0 for the rest."""
    hue, strong, light = picture.convert('HSV').split()
    # 330 to 60 degrees, of a colour strong and light enough to be one and no grey
    found = hue.point(lambda v: 255 * (v <= 42 or v >= 234))
    for other in (strong, light):
        found = ImageChops.darker(found, other.point(lambda v: 255 * (v >= 64)))
    return found


def orange(boxes, scale, picture, warns):
    """Orange is for the word that warns, and only while it does: so many times it has to be on the screen in orange.
    Whatever else has a warm colour would make players miss that word."""
    found, words = [], []
    shapes = warm(picture)
    for box in boxes:
        said, (left, top, wide, tall) = box['words'].strip(), (v * scale for v in box['ink'])
        *colour, alpha = (round(255 * v) for v in box['colour'])
        if said and alpha and warm(Image.new('RGB', (1, 1), tuple(colour))).getbbox():
            words.append(said)
        # letters have coloured edges, whatever the colour of the word
        shapes.paste(0, (int(left) - 1, int(top) - 1, int(left + wide) + 2, int(top + tall) + 2))
    wanted = [WARNING[LANG]] * warns
    if words != wanted:
        found.append(f'orange: these words have it: {words}, these should have it: {wanted}')
    at = shapes.getbbox()
    if at:
        left, top, right, bottom = (v / scale for v in at)
        found.append(f'orange: what is drawn from {left:.0f},{top:.0f} to {right:.0f},{bottom:.0f} is no warning')
    return found


# ---- the walk ----

class Walk:
    def __init__(self, scale_name, screen, app_args, out):
        self.scale_name, self.screen, self.out = scale_name, screen, out
        self.app_args = app_args
        self.app = None
        self.faults, self.shots = [], []
        self.left = set()

    def start(self, kind, pc_name=None, fresh=True, env=(), pack=None):
        exe = self.app_args[0]
        pack = pack or self.app_args[1]
        self.stop()
        pc = BASE / 'pc' / (pc_name or kind)
        if fresh:
            shutil.rmtree(pc, ignore_errors=True)
            make_pc(pc, kind)
        self.screen.point(0, 0)
        self.app = App(exe, self.screen, pc, pack, SCALES[self.scale_name],
                       self.out / f'program-{self.scale_name}.txt', BASE / f'tmp-{pc.name}', env)

    def stop(self):
        if self.app:
            self.app.close()
            self.app = None

    def act(self, *actions):
        for action in actions:
            self.app.send({'act': action})
        return self

    def toggle(self, panel):
        return self.act({'toggle': panel})

    def link(self, link):
        return self.act({'flow': {'link': link}})

    def go(self):
        return self.act({'flow': 'go'})

    def mod_keys(self):
        """The keys of the mods on the open Mods tab."""
        rows = self.app.send('view')['view']['rows']['rows']
        keys = [key for row in rows for kind, key in row['key'].items() if kind.lower() == 'mod']
        if len(keys) < 2:
            raise Broken('fewer than two mods on the screen')
        return keys

    def own_mods(self):
        """The keys of the player's own mods on the open "Your mods" tab."""
        rows = self.app.send('view')['view']['rows']['rows']
        keys = [key for row in rows for kind, key in row['key'].items() if kind.lower() == 'skin']
        if not keys:
            raise Broken('no mod of the player\'s own on the screen')
        return keys

    def check(self, name, answer, picture, scrolls=False, warns=0):
        """`warns`: how many values on this screen warn. None where something is typed: the letters in a box are not
        noted, and they have coloured edges."""
        found = rules(answer['boxes'], answer['window'], picture, scrolls)
        found += presses(answer['spots'], answer['window']['scale'])
        if warns is not None:
            found += orange(answer['boxes'], answer['window']['scale'], picture, warns)
        self.faults += [(name, self.scale_name, fault) for fault in found]

    def look(self, name, warns=0):
        """The rules on a screen of which no picture is kept."""
        answer = self.app.settle()
        self.check(name, answer, self.screen.picture(answer['window']), warns=warns)
        return self

    def shot(self, name, scrolls=False, warns=0):
        """`warns`: how many values on this screen warn."""
        answer = self.app.settle()
        picture = self.screen.picture(answer['window'])
        # once more, should the drawing have been on its way to the screen
        for _ in range(20):
            time.sleep(0.015)
            again = self.screen.picture(answer['window'])
            if again.size == picture.size and ImageChops.difference(again, picture).getbbox() is None:
                break
            picture = again
        if not answer['drawn'] or not answer['boxes']:
            raise Broken(f'nothing was drawn for {name}')
        # without this a walk whose practice game is wrong would take a row of pictures of the same message
        if 'could not be read' in answer['main']['heading']:
            raise Broken(f'{name} shows "{answer["main"]["heading"]}": the pack or the practice game was not read')
        self.check(name, answer, picture, scrolls, warns)
        if LANG != 'en':
            for box in answer['boxes']:
                self.left.update((name, box['words']) for word in re.findall(r'[A-Za-z]{2,}', box['words'])
                                 if word.lower() not in KEPT)
        picture.save(self.out / 'new' / self.scale_name / f'{name}.webp', lossless=True, method=2)
        self.shots.append(name)
        return answer

    def hover_rows(self, name):
        """The mouse on every line of the open panel: the rules again, and a picture of the last one."""
        answer = self.app.settle()
        window, scale = answer['window'], answer['window']['scale']
        lines = {}
        for box in answer['boxes']:
            y = box['ink'][1] + box['ink'][3] / 2
            if y > 120:
                lines.setdefault(round(y / 8), (box['ink'][0] + 4, y))
        for x, y in lines.values():
            self.screen.point(window['x'] + x * scale, window['y'] + y * scale)
            answer = self.app.settle()
            self.check(f'{name}, mouse at {x:.0f},{y:.0f}', answer, self.screen.picture(answer['window']))
        self.screen.point(0, 0)


def asked(answer):
    return answer.get('open') == 'ask'


def first_start(w):
    w.start('new', 'first')
    w.shot('first-start')
    w.toggle('map').shot('map')
    w.toggle('map').toggle('graphics').shot('graphics-main')
    w.act({'part': 'detail'}).shot('graphics-detail')
    w.act({'part': 'more'}).shot('graphics-more')
    w.toggle('graphics').toggle('sound').shot('sound')
    w.toggle('sound').toggle('network').shot('network')
    w.toggle('network').toggle('mods').shot('mods')
    w.act('what').shot('mods-what')
    w.act('what', {'group': 'qol'}).shot('mods-qol')
    w.act({'group': 'fix'}).shot('mods-fix')
    w.toggle('mods').toggle('full').shot('full-list')


def versions_and_paste(w):
    w.start('new', 'versions')
    w.toggle('about').shot('versions')
    w.link('older').shot('versions-earlier', scrolls=True)
    w.toggle('about')
    w.act({'flow': {'paste': 'no setup code at all'}}).shot('paste-refused')


def with_own_mods(w):
    w.start('own')
    w.shot('own-first-start')
    w.toggle('yours').shot('your-mods')
    for key in w.own_mods()[:2]:
        w.act({'rename': key}, {'typing': 'A very long name that a player could type for a mod of their own, to the end'},
              'keepTyped', 'renameLeft')
    w.shot('your-mods-long-names')
    w.hover_rows('your-mods-long-names')
    w.toggle('yours').toggle('graphics').act({'part': 'more'})
    w.hover_rows('graphics-more')


def changes(w):
    """Start clean switched over, changes made, "Only my changes", an install and everything after it."""
    w.start('own', 'changes')
    w.link('clean').shot('start-clean-switched')
    w.link('clean')
    w.toggle('mods')
    for key in w.mod_keys()[:2]:
        w.act({'mod': key})
    w.toggle('mods')
    w.toggle('yours')
    w.act({'skin': w.own_mods()[0]})
    w.toggle('yours').shot('start-changed')
    w.toggle('full').link('only').shot('only-my-changes')
    w.toggle('plan')
    w.go()
    w.app.run_until({'done'})
    w.shot('finished')
    date_backups(BASE / 'pc' / 'changes')
    w.link('back').app.calm(asked)
    w.shot('undo-question')
    w.go()
    w.app.run_until({'went'})
    w.shot('undone')
    w.link('again').go()
    w.app.run_until({'done'})
    w.start('own', 'changes', fresh=False)
    w.shot('started-again')
    date_backups(BASE / 'pc' / 'changes')
    w.link('out').app.calm(asked)
    w.shot('removal-question')
    w.go()
    w.app.run_until({'went'})
    w.shot('removed')


def troubles(w):
    w.start('none', 'no-game')
    w.shot('no-game')
    # an install that cannot write: a folder lies where the game's file of commands goes
    w.start('new', 'failed')
    (BASE / 'pc' / 'failed' / 'game' / 'game' / 'citadel' / 'cfg' / 'autoexec.cfg').mkdir()
    w.go()
    w.app.run_until({'failed', 'ready', 'done'})
    w.shot('install-failed')
    running = BASE / f'running-{w.scale_name}'
    running.touch()
    w.start('new', 'running', env=[('DLP_GAME_RUNNING', str(running))])
    w.go()
    w.app.calm(lambda answer: 'deadlock' in answer['main']['heading'].lower() and answer['main']['state'] != 'ready')
    w.shot('game-running')


def warned(w):
    """A value that is highly not recommended: in "Only my changes", in the question before an install, and there
    once the recommended value was taken after all."""
    w.start('new', 'warned', pack=MARKED)
    w.act({'exact': {'id': 'farz', 'place': 0}}).toggle('full').link('only').shot('warned-list', warns=1)
    w.toggle('full').go().shot('warned-question', warns=1)
    w.link({'rec': 0}).shot('warned-no-more')


def pressed(w):
    """Screens of which no picture is kept, for the rules alone: the sliders under their rows, a size and a name while
    they are typed."""
    w.start('own', 'pressed')
    w.toggle('graphics').act({'tune': 'fov'}).look('field of view, its slider', warns=None)
    w.act({'tune': 'fov'}, {'pick': {'id': 'res', 'value': 'custom'}}).look('picture size, typed', warns=None)
    w.act({'part': 'detail'}, {'tune': 'farz'}).look('draw distance, its slider', warns=None)
    w.toggle('graphics').toggle('sound').act({'tune': 'voice'}).look('voices, their slider', warns=None)
    w.toggle('sound').toggle('yours').act({'rename': w.own_mods()[0]}).look('a name, typed', warns=None)


SCENES = [first_start, versions_and_paste, with_own_mods, changes, troubles, warned, pressed]


def walk(scale_name, scene, number, app_args, out):
    """One scene at one size, on a screen of its own."""
    screen = Screen(number)
    w = Walk(scale_name, screen, app_args, out)
    broken = None
    try:
        scene(w)
    except Broken as why:
        broken = f'{scene.__name__} at {scale_name} %, after "{w.shots[-1] if w.shots else "the start"}": {why}'
    finally:
        w.stop()
        screen.close()
    return w.shots, w.faults, broken, w.left


# ---- comparing ----

def compare(out, shots):
    """The names that differ from the kept pictures, and for each a sheet of old, new and where they differ."""
    differ = []
    for scale, name in shots:
        new_file, old_file = out / 'new' / scale / f'{name}.webp', REFS / scale / f'{name}.webp'
        new = Image.open(new_file).convert('RGB')
        if not old_file.exists():
            differ.append((scale, name, 'new: no kept picture'))
            sheet = new
        else:
            old = Image.open(old_file).convert('RGB')
            if old.size == new.size:
                delta = ImageChops.difference(old, new).point(lambda v: 255 if v > TOLERANCE else 0)
                box = delta.getbbox()
                if box is None:
                    continue
                points = sum(1 for p in delta.get_flattened_data() if p != (0, 0, 0)) if hasattr(delta, 'get_flattened_data') \
                    else sum(1 for p in delta.getdata() if p != (0, 0, 0))
                why = f'{points} points differ, within x {box[0]} to {box[2]}, y {box[1]} to {box[3]}'
                mask = delta.convert('L').point(lambda v: 255 if v else 0)
                third = Image.blend(new, Image.new('RGB', new.size), 0.6)
                third.paste((255, 0, 200), mask=mask)
            else:
                why = f'size {old.width}x{old.height} is now {new.width}x{new.height}'
                third = Image.new('RGB', new.size)
            differ.append((scale, name, why))
            sheet = Image.new('RGB', (old.width + new.width * 2 + 40, max(old.height, new.height) + 24), (90, 90, 90))
            draw = ImageDraw.Draw(sheet)
            for x, picture, label in ((0, old, 'kept'), (old.width + 20, new, 'now'), (old.width + new.width + 40, third, 'differs')):
                sheet.paste(picture, (x, 24))
                draw.text((x + 4, 6), label, fill=(255, 255, 255))
        sheet.save(out / 'review' / f'{scale}-{name}.png')
    return differ


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument('--accept', action='store_true', help='keep the new pictures where they differ')
    ask.add_argument('--exe', help='the program, built with --features dlpack-shell/test-server (default: built here)')
    ask.add_argument('--lang', default='en', choices=['en', 'ru'], help='the window\'s language')
    ask.add_argument('--out', default=str(WINDOW / 'target' / 'walk'), help='where the pictures and the report go')
    ask.add_argument('--jobs', type=int, default=os.cpu_count() or 4, help='walks side by side')
    asked = ask.parse_args()
    global LANG
    LANG = asked.lang
    out = Path(asked.out if LANG == 'en' else f'{asked.out}-{LANG}').resolve()
    began = time.time()

    missing = [tool for tool in ('Xvfb',) if not shutil.which(tool)]
    if missing:
        print(f'walk: missing {", ".join(missing)} (apt install xvfb mesa-vulkan-drivers)', file=sys.stderr)
        return 2
    if asked.exe:
        exe = Path(asked.exe).resolve()
    else:
        built = subprocess.run(['cargo', 'build', '--release', '-p', 'dlpack-window', '--features', 'dlpack-shell/test-server',
                                '--message-format=json-render-diagnostics'], cwd=WINDOW, stdout=subprocess.PIPE)
        if built.returncode:
            return 2
        exe = next(Path(m['executable']) for m in map(json.loads, built.stdout.splitlines())
                   if m.get('executable') and m.get('target', {}).get('name') == 'DeadlockPack')
    built_in = time.time() - began

    lock = open('/tmp/dlpack-walk.lock', 'w')
    fcntl.flock(lock, fcntl.LOCK_EX)
    shutil.rmtree(BASE, ignore_errors=True)
    for folder in ('new', 'review'):
        shutil.rmtree(out / folder, ignore_errors=True)
        for scale in SCALES if folder == 'new' else ['.']:
            (out / folder / scale).mkdir(parents=True, exist_ok=True)
    for old in out.glob('program-*.txt'):
        old.unlink()
    BASE.mkdir(parents=True)
    started = time.time()
    app_args = (exe, make_pack())
    make_marked(app_args[1])

    # A scene's practice PCs have fixed paths, so the four sizes of one scene take turns, and scenes run side by
    # side.
    def scene_at_all_sizes(numbered):
        index, scene = numbered
        return [(scale, walk(scale, scene, index * 4 + n, app_args, out)) for n, scale in enumerate(SCALES)]

    shots, faults, broken = [], [], []
    left = set()
    with concurrent.futures.ThreadPoolExecutor(asked.jobs) as pool:
        for results in pool.map(scene_at_all_sizes, enumerate(SCENES)):
            for scale, (names, found, why, words) in results:
                left.update((words_[1], words_[0]) for words_ in words)
                shots += [(scale, name) for name in names]
                faults += found
                if why:
                    broken.append(why)
    walked = time.time() - started

    differ = compare(out, shots) if LANG == 'en' else []
    gone = []
    if not broken and LANG == 'en':
        taken = set(shots)
        gone = [(scale, kept.stem) for scale in SCALES for kept in sorted((REFS / scale).glob('*.webp'))
                if (scale, kept.stem) not in taken]

    lines = [f'BROKEN  {why}' for why in broken]
    # rules that are broken and known to be, each until its fix is in
    allowed = [line.strip() for line in (HERE / 'allowed.txt').read_text(encoding='utf-8').splitlines()
               if line.strip() and not line.startswith('#')]
    used = {line for line in allowed for name, _, fault in faults if line == f'{name}: {fault}'}
    faults = [(name, scale, fault) for name, scale, fault in faults if f'{name}: {fault}' not in used]
    lines += [f'ALLOWED {line}' for line in sorted(used)]
    if not broken:
        lines += [f'STALE   allowed.txt holds a fault that is gone, take the line out: {line}'
                  for line in allowed if line not in used]
    said = {}
    for name, scale, fault in faults:
        said.setdefault((name, fault), []).append(scale)
    lines += [f'RULE    {name} at {", ".join(sorted(set(scales)))} %: {fault}' for (name, fault), scales in sorted(said.items())]
    lines += [f'DIFFERS {scale}/{name}: {why}' for scale, name, why in differ]
    lines += [f'GONE    {scale}/{name}: kept, but no screen of this name was walked' for scale, name in gone]

    if asked.accept and not broken:
        for scale, name, _ in differ:
            (REFS / scale).mkdir(parents=True, exist_ok=True)
            shutil.copy(out / 'new' / scale / f'{name}.webp', REFS / scale / f'{name}.webp')
        for scale, name in gone:
            (REFS / scale / f'{name}.webp').unlink()
        lines.append(f'ACCEPTED {len(differ)} pictures kept, {len(gone)} removed. Show {out / "review"} to the reviewer.')
        bad = bool(said)
    else:
        bad = bool(differ or gone or said)

    lines += [f'ENGLISH {words!r} (on {name})' for words, name in sorted(dict(sorted(left)).items())]
    summary = (f'{len(shots)} pictures, {len(differ)} differ, {len(said)} rules broken, {len(broken)} walks broken. '
               f'Walk {walked:.0f} s, all {time.time() - began:.0f} s (build {built_in:.0f} s).')
    report = '\n'.join(lines + [summary]) + '\n'
    (out / 'report.txt').write_text(report, encoding='utf-8')
    print(report, end='')
    if differ and not asked.accept:
        print(f'Old, new and difference side by side: {out / "review"}\n'
              'If the change of the look is meant: walk.py --accept, commit the pictures, and send that folder for review.')
    return 2 if broken else 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main())
