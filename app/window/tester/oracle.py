"""What must be true of the picks, the files and the question before an install, by rules of the tester's own: none
of the app's code is used here, so that a fault in it shows.
"""
import hashlib
import importlib.util
import math
import re
import sys
from pathlib import Path


def beside(name):
    """A file of this folder: with -I Python doesn't look here by itself."""
    if name not in sys.modules:
        spec = importlib.util.spec_from_file_location(name, Path(__file__).resolve().parent / f'{name}.py')
        sys.modules[name] = module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
    return sys.modules[name]


pcs = beside('pcs')

# The field of view goes from the one to the other in steps of a hundredth.
FOV = (1.6, 3.0)
NUMBER = re.compile(r'\s*([+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?)')


def two_decimals(n):
    """To a hundredth as the app rounds: by what the number really holds (1.605 is a hair below, so 1.6), and an exact
    half, such as 2.125, goes up."""
    if (n * 8) % 2 == 1:
        return math.copysign(math.floor(abs(n) * 100 + 0.5) / 100, n)
    return float(f'{n:.2f}')


def leading_number(text):
    """As the boxes read a text: the number it begins with, a comma for a point. NaN where it begins with none."""
    found = NUMBER.match(text.replace(',', '.', 1))
    return float(found[1]) if found else math.nan


# one number with marks between its thousands: "6 000", "6,000", "6.000"
THOUSANDS = re.compile("[0-9]{1,3}(?:[ \u00a0\u202f,.'][0-9]{3})+")


def decimals(*numbers):
    return next((d for d in range(5) if all(abs(n * 10 ** d - round(n * 10 ** d)) < 1e-6 for n in numbers)), 4)


class Stretch:
    """A row whose value can be set to a number: where its stops are and what each is called in the picks."""

    def __init__(self, id_, low, high, step, named=(), last=None, unit='', see=False):
        self.id, self.low, self.high, self.step, self.unit, self.see = id_, low, high, step, unit, see
        self.named, self.last = dict(named), last
        self.decimals = decimals(low, step)
        self.places = round((high - low) / step) + 1

    def number(self, place):
        return round(self.low + place * self.step, self.decimals)

    def on_step(self, n):
        k = (n - self.low) / self.step
        return abs(k - round(k)) < 1e-6 and self.low - 1e-9 <= n <= self.high + 1e-9

    def nearest(self, n):
        # half a step goes up, as in the app: Python's own rounding would go to the even one
        return self.number(min(max(math.floor((n - self.low) / self.step + 0.5), 0), self.places - 1))

    def value(self, n):
        """The pick for a number on a step: the name where there is one, else "=n"."""
        name = next((i for i, m in self.named.items() if abs(m - n) < 1e-6), None)
        return name if name is not None else f'={format(n, "g")}'

    def number_of(self, pick):
        if isinstance(pick, str) and pick.startswith('='):
            try:
                return float(pick[1:])
            except ValueError:
                return None
        return self.named.get(pick)

    def place_of(self, pick):
        if pick == self.last:
            return self.places
        n = self.number_of(pick)
        return None if n is None or not self.on_step(n) else round((n - self.low) / self.step)

    def show(self, n):
        return f'{n:.{self.decimals}f}{self.unit}'

    def legal(self, pick):
        """Whether the picks may hold this."""
        if pick in ('keep', 'yours', self.last) or pick in self.named:
            return True
        if not isinstance(pick, str) or not pick.startswith('='):
            return False
        n = self.number_of(pick)
        return n is not None and self.on_step(n) and self.value(n) == pick

    def held(self, picks):
        return (picks.get('see') or {}).get(self.id[4:]) if self.see else picks.get(self.id)


def stretches(manifest):
    """The rows with numbers that this pack gives, by the ids the window uses ("see-far" for a row of the pack's)."""
    # the volumes the pack's voice mod comes in, and 100 which is no mod at all
    voices = next((sorted(int(v) for v in mod.get('variants', {})) for mod in manifest['mods'] if mod['name'] == 'Voice lines'), [])
    out = {}
    if voices:
        out['voice'] = Stretch('voice', voices[0], 100, voices[1] - voices[0], unit='%')
    for entry in manifest.get('exact', ()):
        id_ = entry['id']
        see = id_ != 'farz'
        key = f'see-{id_}' if see else id_
        out[key] = Stretch(key, entry['from'], entry['to'], entry['step'], entry['at'], entry.get('last'), entry.get('unit', ''), see)
    return out


def legal(picks, manifest, rows):
    """What the picks hold that no row can hold, as lines of words."""
    found = []
    fov = picks.get('fov')
    if fov is not None and not (isinstance(fov, (int, float)) and FOV[0] - 1e-9 <= fov <= FOV[1] + 1e-9):
        found.append(f'the field of view is {fov!r}')
    voice = rows.get('voice')
    if voice and picks.get('voice') is not None and not (isinstance(picks['voice'], (int, float)) and voice.on_step(picks['voice'])):
        found.append(f'the voices are at {picks["voice"]!r}')
    for row in rows.values():
        if row.id == 'voice':
            continue
        pick = row.held(picks)
        if pick is not None and not row.legal(pick):
            found.append(f'{row.id} is {pick!r}, which its row does not have')
    return found


def typed(id_, text, before, shown, rows):
    """What a box makes of a text that was typed into it and left: the pick after it, and whether it says that the
    number is outside. `before`: the pick as it was; `shown`: the text the box had before. None for the second:
    nothing is said either way."""
    if text.strip() == '' or text.strip() == shown:
        return before, None
    row = None if id_ == 'fov' else rows[id_]
    low, high = FOV if id_ == 'fov' else (row.low, row.high)
    n = leading_number(text.strip())
    # read as thousands only where the text as it is gives nothing the box can take
    if not low <= n <= high and THOUSANDS.fullmatch(text.strip()):
        n = float(re.sub('[^0-9]', '', text))
    if not low <= n <= high:
        return before, True
    if id_ == 'fov':
        # to the step of its slider, as every box does
        return two_decimals(n), False
    if id_ == 'voice':
        return int(row.nearest(n)), False
    return row.value(row.nearest(n)), False


def shown(id_, pick, rows):
    """What the box of an open drawer must show for this pick."""
    if id_ == 'fov':
        # all of it: a box that leaves a digit out shows another number than the one that goes into the game
        return f'{round(pick, 4):.4f}'.rstrip('0').rstrip('.')
    row = rows[id_]
    if id_ == 'voice':
        return row.show(pick)
    if pick == row.last:
        return 'Own'
    n = row.number_of(pick)
    return None if n is None else row.show(n)


# ---- the question before values that are highly not recommended ----

def marked(picks, rows, marks):
    """The rows and mods of these picks that carry a mark of the pack, with the number or "off" they stand at."""
    out = {}
    for mark in marks:
        if 'below' in mark:
            key = mark['id'] if mark['id'] in rows else f'see-{mark["id"]}'
            row = rows.get(key)
            n = row and row.number_of(row.held(picks))
            if n is not None and n < mark['below']:
                out[key] = n
        elif (picks.get('mods') or {}).get(mark['id']) is False:
            out[mark['id']] = 'off'
    return out


def covered(id_, value, known):
    """Whether a value that was agreed to, or is in the game, needs no question now: the same one, or a step back
    towards what is recommended."""
    return any(i == id_ and (had == value or (value != 'off' and had != 'off' and had <= value)) for i, had in known)


# ---- what an install writes ----

LINE = re.compile(r'^\s*"?([A-Za-z_][A-Za-z0-9_]*)"?[ \t]+(?:"([^"]*)"|([^\s"{}]+))')


def lines_of(text):
    """The lines of a gameinfo.gi or autoexec file that set something: name (small letters) to every value said."""
    out = {}
    for line in text.splitlines():
        found = LINE.match(line.split('//')[0])
        if found:
            out.setdefault(found[1].lower(), []).append(found[2] if found[2] is not None else found[3])
    return out


def expected_lines(picks, manifest, rows):
    """What the lines of gameinfo.gi must be for the numbers that are picked: (name, number or None for no line)."""
    out = []
    fov = picks.get('fov')
    if isinstance(fov, (int, float)):
        out.append(('r_aspectratio', float(fov)))
    for entry in manifest.get('exact', ()):
        key = entry['id'] if entry['id'] == 'farz' else f'see-{entry["id"]}'
        row = rows[key]
        pick = row.held(picks)
        if pick is None or pick in ('keep', 'yours'):
            continue
        if pick == entry.get('last'):
            if key == 'farz':
                out.append((entry['line'], None))
            else:
                control = next(c for c in manifest['quality']['controls'] if c['id'] == entry['id'])
                value = next(p for p in control['positions'] if p['id'] == pick)['gameinfo'].get(entry['line'])
                out.append((entry['line'], None if value is None else float(value)))
            continue
        n = row.number_of(pick)
        if n is None:
            continue
        if 'inverse' in entry:
            n = round(entry['inverse'] / n, 5)
        out.append((entry['line'], n))
    return out


def wrong_lines(picks, gameinfo, manifest, rows):
    """Lines of the game's gameinfo.gi that do not hold what is picked."""
    there = lines_of(gameinfo)
    found = []
    for name, wanted in expected_lines(picks, manifest, rows):
        have = there.get(name.lower(), [])
        if wanted is None:
            if have:
                found.append(f'{name} is "{have[-1]}" and there should be none')
        elif not have:
            found.append(f'{name} is missing, {wanted:g} is picked')
        else:
            try:
                near = abs(float(have[-1]) - wanted) < 1e-6
            except ValueError:
                near = False
            if not near:
                found.append(f'{name} is "{have[-1]}", {wanted:g} is picked')
    return found


# ---- every key of the picks ----

# Keys of which an install writes nothing, and why. Every other key has a rule in `WRITTEN`, at the foot of this part;
# a key in neither is a fault, so that a new one gets its rule, or its reason here.
NOTHING_WRITTEN = {
    'fresh': 'read from the PC: whether the pack was ever on it',
    'now': 'read from the PC: the picture size the game runs at',
    'hz': 'read from the PC: its refresh rate',
    'dropped': 'read from the PC: whether the game lost the pack',
    'touched': 'a note of the mods switched by hand: what they write is held under "mods"',
    'preset': 'its row only picks textures, filtering and shader detail, each held by itself',
    'options': 'choices of mods besides the rows below: no mod of this pack has any, and an entry is a new key',
    'cw': 'the width of "res" where that is "custom", held there',
    'ch': 'the height, the same',
}
# The lines of the game's hero icon sizes on the minimap, others and the player's own, as the row words them
# ("Others 5.5 instead of the game's 7, you 10 instead of 12").
ICONS = {'game': {}, 'small': {'citadel_minimap_player_width': '5.5', 'citadel_minimap_local_player_width': '10'},
         'large': {'citadel_minimap_player_width': '9', 'citadel_minimap_local_player_width': '14'}}
# a mip bias as the window picks it is this position of the pack's row for textures
MIP = {4: 'min', 3: 'vlow', 2: 'low', 1: 'med', 0: 'high'}
# The made-up mods of the player's own (pcs.OWN) by the names the window gives them.
OWN_NAMES = {'Vindicta skin': 'skin', 'HUD + other files, 3 files': 'hud', 'HUD, 2 files': 'styles',
             'skins: Haze, Kelvin, Yamato, 3 files': 'heroes', 'sounds, 1 file': 'music', 'map, 1 file': 'map',
             'game data, 1 file': 'script', 'materials, 1 file': 'letters', 'could not read its file list': 'nothing'}
VIDEO = re.compile(r'^\s*"([^"]+)"\s+"([^"]*)"')
BLOCK = ('// >>> Deadlock pack start', '// <<< Deadlock pack end')


def read(path):
    return path.read_text(errors='replace') if path.is_file() else ''


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def same(a, b):
    """Whether two values of a settings line mean the same: 1.50 and 1.5, true and 1."""
    def plain(value):
        value = str(value).strip().lower()
        value = {'true': '1', 'false': '0'}.get(value, value)
        try:
            return float(value)
        except ValueError:
            return value
    return plain(a) == plain(b)


class Game:
    """The game's files of a made-up PC, or of the copy of it taken before an install."""

    def __init__(self, pc):
        self.citadel = pc / 'game' / 'game' / 'citadel'
        account = pc / 'steam' / 'userdata' / '11111111' / '1422450' / 'local' / 'cfg'
        self.gameinfo = lines_of(read(self.citadel / 'gameinfo.gi'))
        self.auto = read(self.citadel / 'cfg' / 'autoexec.cfg')
        # the pack's block of autoexec.cfg, and the player's own lines, also those the pack has commented out
        block, own, inside = [], [], False
        for line in self.auto.splitlines():
            if line.startswith(BLOCK):
                inside = line.startswith(BLOCK[0])
                continue
            (block if inside else own).append(line if inside else
                                              re.sub(r"^// replaced by the pack(?: bind|'s hero icon size): ", '', line))
        self.block, self.own_lines = '\n'.join(block), [line.strip() for line in own if line.strip()]
        # the account's video.txt, which the game reads first, and the one in its folder
        self.videos = [{m[1]: m[2] for m in map(VIDEO.match, read(folder / 'video.txt').splitlines()) if m}
                       for folder in (account, self.citadel / 'cfg')]
        addons = self.citadel / 'addons'
        self.files = {p.relative_to(addons).as_posix(): p for p in addons.rglob('*') if p.is_file()}
        self.shas = None

    def has(self, digest):
        """Whether a mod file with these bytes is in the game, under whatever number."""
        if self.shas is None:
            self.shas = {sha(p) for p in self.files.values()}
        return digest in self.shas

    def entries(self, name):
        path = self.files.get(name)
        return pcs.vpk_entries(path.read_bytes()) if path else {}


class Written:
    """What the game must hold after an install of these picks. `packs`: the folders of the packs that may be in use,
    the plan's first. `before`: the game as it was when Install was pressed, or None. `own`: the player's own files by
    their contents."""

    def __init__(self, picks, manifest, packs, pc, before, own):
        # `theirs` and not `own`: that is the rule for the key of this name
        self.picks, self.manifest, self.packs, self.theirs = picks, manifest, packs, own
        self.game, self.before = Game(pc), before and Game(before)
        self.found = []

    def say(self, rule, words):
        self.found.append((rule, words))

    def mod(self, key):
        """The pack's mod that has this field."""
        return next((mod for mod in self.manifest['mods'] if mod.get(key)), None)

    def versions(self, file):
        """The contents this file of a pack comes in, from any pack that may be in use."""
        return {sha(pack / file) for pack in self.packs if (pack / file).is_file()}

    def in_game(self, mod):
        files = [f'addons/{mod["file"]}']
        for table in ('variants', 'widthVariants', 'flashVariants'):
            files += mod.get(table, {}).values()
        return any(self.game.has(digest) for file in files for digest in self.versions(file))

    def one_of(self, mod, files, wanted):
        """Of the files a mod comes in (value to file of the pack), the one for this value is in the game and no other."""
        for value, file in files.items():
            there = any(self.game.has(digest) for digest in self.versions(file))
            if there != (value == wanted):
                self.say('install', f'{mod["name"]}: the file for {value!r} is {"in" if there else "not in"} the game, '
                         f'{wanted!r} is picked')

    def lines(self, name, have, wanted, where):
        if wanted is None:
            if have:
                self.say('lines', f'{where}: {name} is "{have[-1]}" and there should be none')
        elif not have:
            self.say('lines', f'{where}: {name} is missing, "{wanted}" is picked')
        elif not same(have[-1], wanted):
            self.say('lines', f'{where}: {name} is "{have[-1]}", "{wanted}" is picked')

    def video(self, name, wanted):
        for where, video in zip(('the account\'s video.txt', 'video.txt'), self.game.videos):
            self.lines(name, [video[name]] if name in video else [], wanted, where)

    def pack_text(self, name):
        return (self.packs[0] / name).read_text(errors='replace')

    # -- a rule for each key --

    def mods(self, mods):
        for mod in self.manifest['mods']:
            if mod['name'] in mods and mods[mod['name']] != self.in_game(mod):
                there = 'is not in the game though it is on' if mods[mod['name']] else 'is in the game though it is off'
                self.say('install', f'{mod["name"]} {there}')

    def switched(self, mod):
        return (self.picks.get('mods') or {}).get(mod['name'])

    def flash(self, value):
        mod = self.mod('flashVariants')
        files = {'full': f'addons/{mod["file"]}', **mod['flashVariants']}
        self.one_of(mod, files, value if self.switched(mod) else None)

    def thick(self, value):
        mod = self.mod('widthVariants')
        files = {'1.5': f'addons/{mod["file"]}',
                 **{width.removesuffix('x'): file for width, file in mod['widthVariants'].items()}}
        self.one_of(mod, files, value if self.switched(mod) else None)

    def voice(self, value):
        mod = next(mod for mod in self.manifest['mods'] if mod.get('variants'))
        self.one_of(mod, {int(pct): file for pct, file in mod['variants'].items()}, None if value == 100 else value)

    def maps(self):
        return [f'maps/{map_["id"]}.vpk' for map_ in self.manifest['sol']['maps']]

    def light(self, value):
        brighter = next(mod for mod in self.manifest['mods'] if mod.get('lighting') == 'brighter')
        if self.in_game(brighter) != (value == 'brighter'):
            self.say('install', f'{brighter["name"]} is {"not in" if value == "brighter" else "in"} the game, the '
                     f'lighting is {value!r}')
        for name in self.maps():
            sol = f'maps/{Path(name).stem}.vmap_c' in self.game.entries(name)
            if sol != (value == 'sol'):
                self.say('install', f'Project Sol\'s {name} is {"in" if sol else "not in"} the game, the lighting is {value!r}')
        # the live lights: on with Project Sol and with the Hideout fix, else as the pack has them
        of_sol = self.manifest['sol']['videoSet'] if value == 'sol' else {}
        of_fix = self.manifest['hideoutFix']['video'] if self.picks.get('hide') != 'off' else {}
        pack = dict(m.groups() for m in map(VIDEO.match, self.pack_text('video.txt').splitlines()) if m)
        for name in {*self.manifest['sol']['videoSet'], *self.manifest['hideoutFix']['video']}:
            self.video(name, of_sol.get(name, of_fix.get(name, pack.get(name))))

    def patched(self, file, on, what):
        """A patch changes files a map holds already: each it names that the map holds is the patch's, or is not."""
        patch = pcs.vpk_entries((self.packs[0] / file).read_bytes())
        for name in self.maps():
            there = self.game.entries(name)
            common = [entry for entry in patch if entry in there]
            if not common:
                self.say('install', f'{name} holds none of the files of {what}')
            elif any((there[entry] == patch[entry]) != on for entry in common):
                self.say('install', f'{name} {"lacks" if on else "holds"} {what}')

    def solc(self, value):
        if self.picks.get('light') == 'sol':
            for color in self.manifest['sol']['colors']:
                if color['id'] == value:
                    self.patched(color['file'], True, f'the Sol colours {value!r}')

    def low_map(self):
        return next(mod for mod in self.manifest['mods'] if mod.get('groundSnow'))

    def low(self, value):
        mod = self.low_map()
        if self.picks.get('light') == 'sol':
            self.patched(self.manifest['sol']['lowDetail'], value != 'off', 'the Low detail versions of Sol\'s materials')
        there = self.game.files.get(mod['file'])
        if value == 'off':
            if there and sha(there) not in self.theirs:
                self.say('install', f'{mod["name"]} is in the game though it is off')
            return
        if not there:
            self.say('install', f'{mod["name"]} is not in the game though it is on')
            return
        # the map mod is put together for the snow and for Sol: what of its own must be in it, and nothing else
        pack = pcs.vpk_entries((self.packs[0] / 'addons' / mod['file']).read_bytes())
        ground = pcs.vpk_entries((self.packs[0] / mod['groundSnow']).read_bytes())
        out = set(mod['snowFiles'])
        if self.picks.get('light') == 'sol':
            out |= set(self.manifest['sol']['sharedFiles'])
        have = self.game.entries(mod['file'])
        wanted = {name: crc for name, crc in pack.items() if name not in out and name not in ground}
        lacks = [name for name, crc in wanted.items() if have.get(name) != crc]
        extra = [name for name in have if name not in wanted and name not in ground and name not in mod['snowFiles']]
        if lacks or extra:
            self.say('install', f'{mod["name"]} is not the pack\'s: {len(lacks)} files lacking or other, such as '
                     f'{lacks[:2]}; {len(extra)} too many, such as {extra[:2]}')

    def snow(self, value):
        if self.picks.get('low') == 'off':
            return
        mod = self.low_map()
        sol = self.picks.get('light') == 'sol'
        # Project Sol never goes in without snow on the ground
        if sol and value == 'off' and self.manifest['sol'].get('snowStays'):
            value = 'ground'
        pack = pcs.vpk_entries((self.packs[0] / 'addons' / mod['file']).read_bytes())
        ground = pcs.vpk_entries((self.packs[0] / mod['groundSnow']).read_bytes())
        have = self.game.entries(mod['file'])
        for name, crc in ground.items():
            if (have.get(name) == crc) != (value != 'off'):
                self.say('install', f'{mod["name"]}: the snow on the ground is {"in" if value == "off" else "not in"} '
                         f'it, snow {value!r} is picked')
                break
        for name in mod['snowFiles']:
            # these hide the falling snow
            hides = value != 'falling' and not (sol and name in self.manifest['sol']['sharedFiles'])
            if (name in have) != hides:
                self.say('install', f'{mod["name"]}: the falling snow is {"not hidden" if hides else "hidden"}, snow '
                         f'{value!r} is picked')
                break

    def hide(self, value):
        fix = self.manifest['hideoutFix']
        pack_gi = lines_of(self.pack_text('gameinfo.gi'))
        pack_auto = lines_of(self.pack_text('autoexec.cfg'))
        block = lines_of(self.game.block)
        for name in fix['gameinfoOff']:
            name = name.lower()
            have = self.game.gameinfo.get(name, [])
            wanted = None if value != 'off' else pack_gi.get(name, [None])[-1]
            self.lines(name, have, wanted, f'gameinfo.gi with the Hideout fix {value}')
        for name in fix['autoexecOff']:
            name = name.lower()
            wanted = None if value != 'off' else pack_auto.get(name, [None])[-1]
            self.lines(name, block.get(name, []), wanted, f'autoexec.cfg with the Hideout fix {value}')

    def before_video(self, name):
        return self.before.videos[0].get(name) if self.before else None

    def res(self, value):
        if value == 'keep':
            size = [self.before_video(f'setting.{side}') for side in ('defaultres', 'defaultresheight')]
        elif value == 'custom':
            size = [self.picks.get('cw'), self.picks.get('ch')]
        else:
            size = value.split('x')
        for side, pixels in zip(('defaultres', 'defaultresheight'), size):
            if pixels is not None:
                self.video(f'setting.{side}', pixels)

    def own(self, own):
        pack = dict(m.groups() for m in map(VIDEO.match, self.pack_text('video.txt').splitlines()) if m)
        for key, name in (('fps', 'setting.fps_max'), ('scale', 'setting.mat_viewportscale')):
            if key in own and self.before:
                self.video(name, self.before_video(name) if own[key] else pack.get(name))

    def cpu(self, value):
        # a made-up PC names no processor: "auto" leaves the pack's own number
        wanted = lines_of(self.pack_text('gameinfo.gi'))['thread_pool_option'][-1] if value == 'auto' else value
        self.lines('thread_pool_option', self.game.gameinfo.get('thread_pool_option', []), wanted, 'gameinfo.gi')

    def farz(self, value):
        # r_farz itself is held with the other numbers. The line for the map's extents goes with it
        if value != 'keep':
            wanted = None if value == 'default' else lines_of(self.pack_text('gameinfo.gi'))['r_mapextents'][-1]
            self.lines('r_mapextents', self.game.gameinfo.get('r_mapextents', []), wanted, 'gameinfo.gi')

    def position(self, id_, pick):
        """What the pack says this position of a row of graphics writes."""
        control = next(c for c in self.manifest['quality']['controls'] if c['id'] == id_)
        position = next((p for p in control['positions'] if p['id'] == pick), None)
        if not position:
            return
        for name, wanted in position.get('gameinfo', {}).items():
            self.lines(name, self.game.gameinfo.get(name.lower(), []), wanted, 'gameinfo.gi')
        for name, wanted in position.get('video', {}).items():
            self.video(name, wanted)
        block = lines_of(self.game.block)
        pack_auto = lines_of(self.pack_text('autoexec.cfg'))
        for name, wanted in position.get('autoexec', {}).items():
            # only a line the pack's file has takes the value
            if name.lower() in pack_auto and self.picks.get('hide') == 'off':
                self.lines(name, block.get(name.lower(), []), wanted, 'autoexec.cfg')

    def textures(self, value):
        if value in MIP:
            self.position('textures', MIP[value])

    def filter(self, value):
        self.position('filter', value)

    def shader(self, value):
        self.position('shader', value)

    def see(self, see):
        # a number of one's own ("=n") is held with the other numbers
        for id_, pick in see.items():
            self.position(id_, pick)

    def bind(self, value):
        line = self.manifest['bind']['line']
        if (line in self.game.block) != (value == 'on'):
            self.say('lines', f'after an install the keybind is {value} and autoexec.cfg says otherwise')

    def heroicons(self, value):
        block = lines_of(self.game.block)
        for name in ICONS['small']:
            self.lines(name, block.get(name, []), ICONS.get(value, {}).get(name), f'autoexec.cfg with hero icons {value!r}')

    def clean(self, value):
        """Start clean takes the player's own lines out; without it every one of them stays."""
        for line in self.before.own_lines if self.before else ():
            there = line in self.game.own_lines
            if there == (value == 'on'):
                self.say('lines', f'the own line {line!r} of autoexec.cfg is {"still there" if there else "gone"}, Start '
                         f'clean is {value}')

    def skins(self, skins):
        """A mod of the player's own that is switched on is in the game, under whatever number; one that is off is not."""
        for name, on in skins.items():
            if name in OWN_NAMES:
                mod = OWN_NAMES[name]
                # the skin has a second file beside its list of files
                for data in (pcs.vpk(pcs.OWN[mod], mod.encode(), pcs.HUD_TITLE if mod == 'hud' else None),
                             *([b'more of the skin'] if mod == 'skin' else [])):
                    digest = hashlib.sha256(data).hexdigest()
                    if digest in self.theirs and self.game.has(digest) != on:
                        self.say('install', f'the own mod {name!r} is {"not in" if on else "in"} the game though it is '
                                 f'{"on" if on else "off"}')


WRITTEN = ('mods', 'see', 'skins', 'own', 'bind', 'clean', 'cpu', 'farz', 'filter', 'flash', 'heroicons', 'hide',
           'light', 'low', 'res', 'shader', 'snow', 'solc', 'textures', 'thick', 'voice')


def written(picks, manifest, rows, packs, pc, before, own):
    """What the game does not hold of these picks after an install of them: (rule, words). `fov` is held with the
    other numbers, by `wrong_lines`."""
    game = Written(picks, manifest, packs, pc, before, own)
    for key in WRITTEN:
        if key in picks:
            getattr(game, key)(picks[key])
    gameinfo = game.game.citadel / 'gameinfo.gi'
    for words in wrong_lines(picks, read(gameinfo), manifest, rows):
        game.say('lines', f'after an install {words}')
    return game.found


def unknown(picks, manifest):
    """The keys of these picks the tester has no rule for, and gives no reason for."""
    found = [key for key in picks if key not in WRITTEN and key != 'fov' and key not in NOTHING_WRITTEN]
    controls = {control['id'] for control in manifest['quality']['controls']}
    # before the pack has arrived the window's own stand-in list is up, which may still use a mod's former name
    names = {name for mod in manifest['mods'] for name in (mod['name'], mod.get('was'))}
    found += [f'see.{id_}' for id_ in picks.get('see') or {} if id_ not in controls]
    found += [f'mods.{name}' for name in picks.get('mods') or {} if name not in names]
    found += [f'own.{key}' for key in picks.get('own') or {} if key not in ('fps', 'scale')]
    found += [f'options.{name}' for name in picks.get('options') or {}]
    return found


def leftovers(pc):
    """Files that are only there while something is written: none may be left when the app is at rest."""
    found = [str(path.relative_to(pc)) for path in pc.rglob('*.dlp_new')]
    made = pc / 'temp' / 'DeadlockPack-snow'
    if made.is_dir():
        found += [str(path.relative_to(pc)) for path in made.rglob('*') if path.is_file()]
    return found
