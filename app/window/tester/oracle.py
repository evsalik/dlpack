"""What must be true of the picks, the files and the question before an install, by rules of the tester's own: none
of the app's code is used here, so that a fault in it shows.
"""
import math
import re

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
    n = leading_number(text.strip())
    if id_ == 'fov':
        # to the step of its slider, as every box does
        return (two_decimals(n), False) if FOV[0] <= n <= FOV[1] else (before, True)
    row = rows[id_]
    if not row.low <= n <= row.high:
        return before, True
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

LINE = re.compile(r'^\s*"?([A-Za-z_][A-Za-z0-9_]*)"?[ \t]+"([^"]*)"')


def lines_of(text):
    """The lines of a gameinfo.gi or autoexec file that set something: name (small letters) to every value said."""
    out = {}
    for line in text.splitlines():
        found = LINE.match(line.split('//')[0])
        if found:
            out.setdefault(found[1].lower(), []).append(found[2])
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


def leftovers(pc):
    """Files that are only there while something is written: none may be left when the app is at rest."""
    found = [str(path.relative_to(pc)) for path in pc.rglob('*.dlp_new')]
    made = pc / 'temp' / 'DeadlockPack-snow'
    if made.is_dir():
        found += [str(path.relative_to(pc)) for path in made.rglob('*') if path.is_file()]
    return found
