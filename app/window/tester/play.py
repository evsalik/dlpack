"""One run of the tester: the window on a made-up PC, steps done to it as a player would (written down, or chosen at
random), and after each step the rules that must always hold. See README.md beside this file.
"""
import collections
import hashlib
import json
import os
import random
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path


def beside(name):
    """A file of this folder: with -I Python doesn't look here by itself."""
    if name not in sys.modules:
        import importlib.util
        spec = importlib.util.spec_from_file_location(name, Path(__file__).resolve().parent / f'{name}.py')
        sys.modules[name] = module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
    return sys.modules[name]


screen, hand, pcs, oracle, program = (beside(name) for name in ('screen', 'hand', 'pcs', 'oracle', 'app'))

WORDS = dict(line.split('\t', 1) for file in sorted((screen.REPO / 'app' / 'words' / 'ru').glob('*.txt'))
             for line in file.read_text(encoding='utf-8').splitlines() if '\t' in line and not line.startswith('#'))


def russian(*english):
    """These words of the window, and their Russian ones."""
    return {*english, *(WORDS[word] for word in english if word in WORDS)}


# the big button where it begins an install, where it is the one that says whether there is anything to install, and
# where it closes the app
INSTALLS, LIT, CLOSES = russian('Install', 'Try again', 'Install again'), russian('Install'), russian('Close')
OWNS = russian('Own')

# Screens of players: a large one, the lowest the window is made for, and a small laptop.
SCREENS = {'high': (1400, 1300), 'low': (1366, 768), 'small': (1280, 720)}
TITLE = 36
# parts of the title bar that are buttons: the window is not pulled by them
BUTTONS = ('title-check', 'title-minimise', 'title-close')
BUSY = ('installing', 'getting')
# the states in which the window has a setup that is the player's to set
SET = ('ready', 'failed', 'done', 'ask')
TABS = {'map': 16, 'graphics': 17, 'network': 18, 'sound': 19, 'mods': 20, 'yours': 21, 'full': 22}
PARTS = {'main': 16, 'detail': 17, 'more': 18}
# every screen with settings, by the spots that lead there
EVERY = (('tabs#16',), ('tabs#17', 'settings-parts#16'), ('tabs#17', 'settings-parts#17'), ('tabs#17', 'settings-parts#18'),
         ('tabs#18',), ('tabs#19',), ('tabs#20', 'settings-groups#16'), ('tabs#20', 'settings-groups#17'),
         ('tabs#20', 'settings-groups#18'), ('tabs#20', 'settings-groups#19'), ('tabs#21',))
# a row that others wait for, and the choice of it that they need
NEEDS = {'solc': ('light', 'sol'), 'snow': ('low', 'on')}
# what a number typed under each slider is tried with
NUMBERS = {'fov': '2.2', 'voice': '65', 'farz': '7500', 'see-far': '1.3', 'see-smooth': '90', 'see-fxfar': '5000'}
# keys of the picks that no press on a made-up PC changes: read from it, or a row that only sets others
UNCHANGED = ('fresh', 'now', 'hz', 'dropped', 'preset')
# s: a second press on one place within this time is a double click, and a tab hears only the first one of it
DOUBLE = 0.45
# the spot that opens a panel, and closes it again when it is pressed once more
OPENS = {**{f'tabs#{n}': panel for panel, n in TABS.items()}, 'title-about': 'about'}
# the rows with a slider behind their picked choice: the tab and the part of it
DRAWERS = {'fov': ('graphics', 'main'), 'voice': ('sound', None), 'farz': ('graphics', 'detail'), 'see-far': ('graphics', 'detail'),
           'see-smooth': ('graphics', 'detail'), 'see-fxfar': ('graphics', 'detail')}
# lines of the program's log that are a fault wherever they come from
CRASHED = re.compile(r'panicked at|The app crashed|RUST_BACKTRACE|already (mutably )?borrowed|overflow')
# words that show that something behind them was empty, or a pick as the program writes it
ODD = re.compile(r'^[.,;:)]|\bNaN\b|\bundefined\b|\bnull\b|\{\}|\(\)| ,| \.(\s|$)|\.\.(?!\.)(?<!\.\.\.)|=\d')
# notes an install writes that hold the time and the place
DATED = re.compile(r'deadlockpack_\w+\.json$')


class Fault(Exception):
    """A rule is broken. `rule`: its short name, by which a shorter run counts as the same fault."""

    def __init__(self, rule, words):
        super().__init__(f'{rule}: {words}')
        self.rule, self.words = rule, words


class Gone(Exception):
    """The program is not there any more."""


class Play:
    """One window on one PC, and what is known of both. `plan`: kind, scale, screen, server, later (the pack that is
    planned), lang, seed, steps."""

    def __init__(self, place, plan):
        self.place, self.plan = place, plan
        self.base = place.base / 'run'
        shutil.rmtree(self.base, ignore_errors=True)
        self.base.mkdir(parents=True)
        self.pc = self.base / 'pc'
        self.log = self.base / 'log.txt'
        self.log.touch()
        self.read_to = 0
        which = 'later' if plan.get('later') else 'now'
        self.pack = place.packs[which]
        self.manifest = place.manifests[which]
        self.shas = place.shas[which]
        self.pack_files = place.pack_files[which]
        self.rows = oracle.stretches(self.manifest)
        self.marks = self.manifest.get('risky', [])
        self.app, self.hand = None, None
        self.done, self.faults = [], []
        self.seen = collections.Counter()
        self.last, self.stopped = None, False
        # what the files must be, what each install or removal found, and what the last one was given
        self.expected, self.found, self.installed = None, [], None
        self.shadow, self.going = None, None
        self.asked = 'back'
        # the press that may open a question, what the open question is about, and what is being done to the files
        self.asking, self.question, self.running = None, None, None
        self.states = []
        self.net_was_good = True
        self.runs = self.base / 'deadlock-runs'
        self.github = None
        self.may_differ = False
        # the game or the pack was changed by another hand since the window read them
        self.outside = False
        # an install, an undo or a removal since the window was started; a newer pack was offered
        self.wrote, self.offered = False, False
        # the new version of the app has taken over: this one is at its end
        self.over, self.new_app = False, None
        # marked values: those that were ever installed, those agreed to since the start, those in the game now
        self.had_marks, self.agreed, self.game_marks = set(), set(), None
        self.copied = None

    # -- setting up --

    def begin(self):
        plan, place = self.plan, self.place
        pcs.make_pc(place.repo, self.pack, self.pc, plan['kind'])
        cache = self.pc / 'sol-cache'
        cache.mkdir()
        if plan.get('sol', True):
            for zipped in self.pack.parent.glob('*.zip'):
                shutil.copy(zipped, cache)
        self.github = pcs.GitHub()
        self.github.offer_app('0.0.1', None)
        self.github.offer_pictures(place.repo)
        self.github.mood = plan.get('mood', 'good')
        self.spoiled = False
        self.net_was_good = self.github.mood == 'good' and plan.get('sol', True)
        self.exe = place.exe
        if plan.get('own_exe'):
            # a new version of the app is put in the place of this file
            self.exe = self.base / 'DeadlockPack'
            shutil.copy(place.exe, self.exe)
        if plan.get('server'):
            self.github.offer_pack(self.pack, '9.9.9', 9)
        before = None
        if plan['kind'] in ('had', 'older'):
            # the PC as its player left it: what is theirs, and what an undo of this install gives back
            before = pcs.Files(self.pc).look()
            self.install_first(place.older if plan['kind'] == 'older' else self.pack)
        self.files = pcs.Files(self.pc)
        self.first = self.expected = self.files.look()
        # what is the player's own, by its contents
        self.own = set((before or self.first).values()) - self.pack_files
        if before:
            self.found.append(before)
        self.start()

    def screen(self):
        return self.place.screens[self.plan.get('screen', 'high')]

    def environment(self):
        tmp = self.base / 'tmp'
        tmp.mkdir(exist_ok=True)
        environment = dict(os.environ, DISPLAY=self.screen().name, GPUI_X11_SCALE_FACTOR=self.plan['scale'], TMPDIR=str(tmp),
                           LANG='C.UTF-8', TZ='UTC',
                           # several programs draw side by side, each with one core
                           LP_NUM_THREADS='1',
                           # the big download of Project Sol goes straight to GitHub: not from here
                           HTTPS_PROXY='http://127.0.0.1:9', https_proxy='http://127.0.0.1:9', NO_PROXY='127.0.0.1',
                           no_proxy='127.0.0.1', DLP_GAME_RUNNING=str(self.runs), DLP_UPDATE_SERVER=self.github.address,
                           DLP_START_MENU=str(self.base))
        environment.pop('WAYLAND_DISPLAY', None)
        return environment

    def arguments(self, pack):
        return ['--sandbox', str(self.pc), *(['--pack', str(pack)] if pack else []),
                *(['--lang', self.plan['lang']] if self.plan.get('lang') else [])]

    def install_first(self, pack):
        """The window itself installs what it offers, and is closed: a PC with the pack on it."""
        first = program.App(self.exe, self.arguments(pack), self.environment(), self.log)
        try:
            first.send('painted')
            first.send({'act': {'flow': 'go'}})
            end = time.time() + 60
            while first.send({'wait': 100})['main']['state'] != 'done':
                if time.time() > end:
                    raise screen.Broken('the first install did not end')
            # "Close" takes no press for a second
            first.send({'wait': 1100})
            first.write('close')
            first.process.wait(20)
        finally:
            if first.process.poll() is None:
                first.kill()
            else:
                first.gone()

    def start(self):
        self.wrote = False
        self.app = program.App(self.exe, self.arguments(None if self.plan.get('server') else self.pack), self.environment(), self.log)
        self.stopped, self.last = False, None
        self.send('painted')
        self.hand = self.hand or hand.Hand(self.screen().name)
        self.hand.find()
        if self.hand.held:
            self.hand.rest()
        self.keep_on_screen()
        self.look()

    def keep_on_screen(self):
        """Windows moves a window up when it grows past the edge of the screen, here nobody does: it starts at the
        top, and comes back there when it was pulled over the edge."""
        left, top, wide, tall = self.hand.geometry(self.hand.window)
        size = self.screen().size
        if top or left < 0 or left + wide > size[0]:
            self.hand.place((size[0] - wide) // 2, 0)
            for _ in range(20):
                if self.send('painted')['window']['y'] == 0:
                    break

    @property
    def says(self):
        return f'{self.plan["name"]}: ' if 'name' in self.plan else ''

    # -- talking --

    def send(self, word):
        try:
            answer = self.app.send(word)
        except screen.Broken as why:
            # its output ends a moment before the program does
            if self.app.over:
                self.app.process.wait(20)
            self.crashed()
            if self.app.process.poll() is None:
                self.stacks()
                raise Fault('hang', f'no answer within 20 s to {json.dumps(word)}') from None
            raise Gone(str(why)) from None
        for one in [*self.app.news]:
            self.app.news.popleft()
            self.hear(one)
        return answer

    def hear(self, answer):
        for act in answer.get('acts', ()):
            self.acted(act)
        state = (answer.get('main') or {}).get('state')
        if state and (not self.states or self.states[-1] != state):
            confirmed = state == 'installing' and self.states and self.states[-1] == 'ask'
            # "Install anyway": what the question named is agreed to from now on
            if confirmed and answer.get('picks'):
                self.agreed |= set(self.marked(answer['picks']).items())
            if state == 'ask':
                self.question = self.asking
            elif state == 'installing':
                self.running = self.question if confirmed else 'install'
            # noted as it is heard: a window closed by its own button right after an install is not looked at in between
            self.wrote = self.wrote or state == 'installing'
            self.states.append(state)
            self.seen[f'state {state}'] += 1
        for ask in answer.get('asks') or ():
            self.answer_ask(ask)

    def stacks(self):
        """Where every thread of a program that hangs stands, into its log."""
        if shutil.which('gdb'):
            with open(self.log, 'ab') as log:
                subprocess.run(['gdb', '-p', str(self.app.process.pid), '-batch', '-ex', 'thread apply all bt 25'], stdout=log,
                               stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL, timeout=60)

    def acted(self, act):
        self.acts.append(act)
        self.seen[f'act {name_of(act)}'] += 1
        link = act.get('flow', {}) if isinstance(act, dict) else {}
        link = link.get('link') if isinstance(link, dict) else None
        if link in ('back', 'out', 'tidy'):
            self.asked = self.asking = link
        elif act == {'flow': 'go'}:
            self.asking = 'install'

    def answer_ask(self, ask):
        name = ask if isinstance(ask, str) else next(iter(ask))
        self.seen[f'ask {name}'] += 1
        if name.lower() == 'pickfolder':
            self.folder_wanted = True
        if name == 'copy':
            self.copied = ask['copy']['text']

    def look(self):
        self.last = self.send('spots')
        if self.hand:
            self.hand.listen()
        for spot in self.last['spots']:
            self.seen[f'spot {short(spot["name"])}'] += 1
        self.seen[f'panel {self.last.get("open")}'] += 1
        return self.last

    def view(self):
        return self.send('view')['view']

    def row(self, id_):
        rows = (self.view().get('rows') or {}).get('rows') or ()
        return next((row for row in rows if row['key'].get('setting') == id_), None)

    def marked(self, picks):
        return oracle.marked(picks, self.rows, self.marks)

    # -- the steps --

    def spot(self, name):
        for spot in self.last['spots']:
            if spot['name'] == name:
                sides = shown(spot)
                return sides if sides[2] > 0 and sides[3] > 0 else None
        return None

    def wait_for(self, name, seconds=5):
        """A written case presses what is there or on its way, and turns the wheel to it if it must."""
        end = time.time() + seconds
        while time.time() < end and self.spot(name) is None:
            if any(s['name'] == name for s in self.last['spots']):
                self.settle()
                self.reveal(name)
                return
            self.send({'adv': 200} if self.stopped else {'wait': 50})
            self.look()

    def reveal(self, name):
        """Turns the wheel until the spot is on the screen whole."""
        for _ in range(40):
            spot = next((s for s in self.last['spots'] if s['name'] == name), None)
            if not spot:
                return False
            room = shown(spot)
            if room[3] >= spot['room'][3] - 1:
                return True
            down = spot['room'][1] + spot['room'][3] > spot['clip'][1] + spot['clip'][3]
            self.do_wheel(0.5, 0.7, -1 if down else 1)
            self.settle()
        return self.spot(name) is not None

    def to_screen(self, x, y):
        window = self.last['window']
        return window['x'] + x * window['scale'], window['y'] + y * window['scale']

    def step(self, step):
        """Does one step, then holds the rules that cost nothing. False: there is nothing to do it on, which in a
        written case is a fault."""
        if self.over:
            return True
        strict = self.plan.get('strict')
        if strict and step[0] == 'click':
            self.wait_for(step[1])
        # a start places the window anew
        self.acts, self.folder_wanted, self.restarted = [], False, False
        kind, *rest = step
        before = self.last
        if self.app.process.poll() is not None:
            if self.new_app == 'app':
                return self.taken_over() or True
            raise Fault('ended', 'the program is gone')
        presses = None
        starts = self.op_may_start(kind, rest)
        if starts or (kind in ('kill', 'close', 'cut_back', 'patch', 'foreign', 'spoil') and self.last['main']['state'] not in BUSY):
            # so that what the last one did is looked at before the next begins
            self.whole_look()
            before = self.last
            if before['main']['state'] in ('ready', 'failed') and self.lit_go(before):
                presses = before, len(self.states)
            # what the engine without a window starts from, whatever the button says and in whatever language
            if starts and before.get('picks'):
                self.keep_shadow()
        self.done.append(step)
        try:
            did = getattr(self, f'do_{kind}')(*rest)
            if did is False:
                if strict:
                    raise Fault('case', self.says + f'there is nothing to do {json.dumps(step)} on')
                # a step of several presses may have pressed some: it stays in the run, so that a replay does too
                if kind not in ('typed', 'slide', 'drawer', 'roundtrip', 'cut_back'):
                    self.done.pop()
                return False
            if kind in ('click', 'at', 'key', 'drag', 'hold') and self.target(kind, rest, before) == 'title-close':
                # the window closes a moment later, once what is picked is kept
                self.send({'wait': 1300})
            if not self.over:
                self.look()
                if self.folder_wanted:
                    self.send({'picked': self.pick_folder()})
                    self.look()
                if presses:
                    self.risk_rules(*presses)
        except Gone:
            self.ended(kind, rest, before)
        self.crashed()
        if self.over:
            return True
        self.cheap_rules(kind, rest, before)
        return True

    def lit_go(self, answer):
        button = answer['main']['button']
        return button['label'] in INSTALLS and not button['inert'] and not button.get('spent') and bool(answer.get('picks'))

    def pick_folder(self):
        self.folders = getattr(self, 'folders', 0) + 1
        return [None, str(self.base), str(self.pc / 'game')][self.folders % 3]

    def op_may_start(self, kind, rest):
        """Whether this step presses the big button, which begins an install or what a question asked about."""
        if self.last['main']['state'] in BUSY or (kind == 'key' and rest[0] not in ('Return', 'space')):
            return False
        return self.target(kind, rest, self.last) == 'go'

    def inside(self, fx, fy):
        window = self.last['window']
        return fx * window['width'] / window['scale'], fy * window['height'] / window['scale']

    def press(self, x, y, n, gap, which=1):
        self.hand.go(*self.to_screen(x, y))
        for i in range(n):
            if i:
                time.sleep(gap / 1000)
            self.hand.press(which)
            self.hand.let_go(which)

    def do_click(self, name, fx=0.5, fy=0.5, n=1, gap=20, which=1):
        room = self.spot(name)
        if not room:
            return False
        self.seen[f'click {short(name)}'] += 1
        self.press(room[0] + room[2] * fx, room[1] + room[3] * fy, n, gap, which)

    def one_click(self, name, fx=0.5):
        """A press that leads somewhere, and is not to be the second one of a double click."""
        time.sleep(max(0.0, self.hand.pressed + DOUBLE - time.time()))
        return self.do_click(name, fx)

    def do_at(self, fx, fy, n=1, gap=20):
        self.press(*self.inside(fx, fy), n, gap)

    def do_hover(self, name, fx=0.5, fy=0.5):
        room = self.spot(name)
        if not room:
            return False
        self.hand.go(*self.to_screen(room[0] + room[2] * fx, room[1] + room[3] * fy))

    def do_drag(self, name, fx, fy, dx, dy, moves=6):
        """Pulls from a place in a spot (or in the window, without a name) by so many px."""
        if name:
            room = self.spot(name)
            if not room:
                return False
            x, y = room[0] + room[2] * fx, room[1] + room[3] * fy
        else:
            x, y = self.inside(fx, fy)
        was, moved = self.last['window'], self.hand.moves
        x, y = self.to_screen(x, y)
        scale = was['scale']
        inside = (y - was['y']) / scale
        place = (x - was['x']) / scale, inside
        on = [s['name'] for s in self.last['spots'] if within(shown(s), *place)]
        self.hand.go(x, y)
        self.send('painted')
        self.hand.press()
        self.send('painted')
        for n in range(1, moves + 1):
            self.hand.go(x + dx * scale * n / moves, y + dy * scale * n / moves)
            self.send('painted')
            self.hand.listen()
        self.hand.let_go()
        later = self.send('spots')
        now = later['window']
        # the last look can be old: an install that has ended since brings the round arrow back to the bar
        on += [s['name'] for s in later['spots'] if s['name'] in BUTTONS and within(shown(s), *place)]
        by_title = inside < TITLE and not any(name in BUTTONS for name in on)
        far = max(abs(dx), abs(dy)) >= 12
        at = (now['x'] - was['x'], now['y'] - was['y'])
        if self.hand.moves > moved and not inside < TITLE:
            raise Fault('drag', f'the window was pulled along by a place that is not its title bar ({on or "nothing there"})')
        if by_title and far:
            if self.hand.moves == moved:
                raise Fault('drag', f'the title bar does not pull the window at {on or "a free place"}')
            left = (dx * scale - at[0], dy * scale - at[1])
            # it is taken where the pointer was when the window asked
            if max(map(abs, left)) > max(abs(dx), abs(dy)) * scale / moves * 2 + 6:
                raise Fault('drag', f'the window moved by {at} when it was pulled by {(dx * scale, dy * scale)}')
            # a press anywhere ends a name or a number that is being typed
            if any(not (name_of(act) in ('touched', 'renameLeft', 'fovTyped', 'sizeDone') or name_of(act).startswith('exactTyped'))
                   for act in self.acts):
                raise Fault('drag', f'pulling the title bar also did {self.acts}')
        if self.hand.moves > moved:
            self.keep_on_screen()

    def do_drag_late(self, ms, *drag):
        """A drag with nothing looked at for `ms` before it: the app has moved on since the last look."""
        time.sleep(ms / 1000)
        return self.do_drag(*drag)

    def do_hold(self, name, ms):
        room = self.spot(name)
        if not room:
            return False
        self.hand.go(*self.to_screen(room[0] + room[2] / 2, room[1] + room[3] / 2))
        self.hand.press()
        time.sleep(ms / 1000)
        self.send('painted')
        self.hand.let_go()

    def do_wheel(self, fx, fy, notches):
        self.hand.go(*self.to_screen(*self.inside(fx, fy)))
        self.hand.wheel(notches)

    def do_key(self, name, n=1):
        for _ in range(n):
            self.hand.key(name)
            # GPUI takes a key that comes again within 20 ms for one that is held
            time.sleep(0.025)

    def do_type(self, text):
        for letter in text:
            self.hand.key(letter)
            time.sleep(0.005)

    def do_clip(self, text):
        run = subprocess.run(['xclip', '-selection', 'clipboard', '-in', '-loops', '0'], input=text.encode(), timeout=5,
                             env=dict(os.environ, DISPLAY=self.screen().name), stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
        if run.returncode:
            raise screen.Broken('xclip did not take the text')

    def do_clock(self, pace):
        self.stopped = pace == 'stopped'
        self.send({'clock': pace})

    def do_adv(self, ms):
        if self.stopped:
            self.send({'adv': ms})
        else:
            self.send({'wait': min(ms, 300)})

    def do_wait(self, ms):
        if self.stopped:
            self.send({'adv': ms})
        else:
            self.send({'wait': ms})

    def do_settle(self):
        self.whole_look()

    def do_pictures(self):
        """Waits until the app has the setting pictures: they come from GitHub after the first look for updates."""
        wanted = len({hashlib.sha256(body).digest() for path, body in self.github.files.items() if '/previews/' in path})
        for _ in range(150):
            if len(list((self.pc / 'previews').glob('*.webp'))) >= wanted:
                break
            self.do_wait(100)
        else:
            raise Fault('pictures', 'the setting pictures never came from GitHub')
        self.settle()

    def do_game(self, runs):
        self.runs.touch() if runs else self.runs.unlink(missing_ok=True)
        time.sleep(0.05)

    def do_net(self, mood):
        self.github.mood = mood
        self.net_was_good = self.net_was_good and mood == 'good'

    # -- rows with a slider --

    def current_part(self):
        parts = (self.view().get('rows') or {}).get('parts') or {}
        return next((tab['part'] for tab in parts.get('tabs', ()) if tab['open']), None)

    def open_drawer(self, id_):
        """Goes to the row and presses its picked choice until the slider under it is out. False: this pack or this
        PC has no slider there."""
        panel, part = DRAWERS[id_]
        self.settle()
        if self.last['open'] != panel:
            if not self.press_shown(f'tabs#{TABS[panel]}'):
                return False
        if part and self.current_part() != part:
            if not self.press_shown(f'settings-parts#{PARTS[part]}'):
                return False
        row = self.row(id_)
        if not row or not row.get('shown', True) or row.get('waits'):
            return False
        choice = row['control'].get('choice') or {}
        tune = choice.get('tune')
        if not tune:
            return False
        if tune['open']:
            return True
        picked = next((n for n, option in enumerate(choice['options']) if option['picked']), None)
        if picked is None or not self.press_shown(f'settings-set-{id_}-pick#{16 + picked}'):
            return False
        row = self.row(id_)
        return bool(row and ((row['control'].get('choice') or {}).get('tune') or {}).get('open'))

    def press_shown(self, name, fx=0.5):
        if not self.reveal(name) or self.one_click(name, fx) is False:
            return False
        self.settle()
        return True

    def do_drawer(self, id_):
        return self.open_drawer(id_)

    def tune_of(self, id_):
        row = self.row(id_)
        return row and (row['control'].get('choice') or {}).get('tune')

    def held(self, id_):
        picks = self.last.get('picks') or {}
        return picks.get(id_) if id_ in ('fov', 'voice') else self.rows[id_].held(picks)

    def do_typed(self, id_, text):
        """A number typed into the box of a row's slider, and Enter: the pick must follow it, or the box say why not."""
        if not self.open_drawer(id_):
            return False
        before, shown_before = self.held(id_), self.tune_of(id_)['text']
        if not self.press_shown(f'settings-set-{id_}-box'):
            return False
        self.do_key('ctrl+a')
        self.do_type(text)
        self.do_key('Return')
        self.settle()
        after = self.held(id_)
        wanted, refused = oracle.typed(id_, text, before, shown_before, self.rows)
        self.seen[f'typed {id_}'] += 1
        if after != wanted:
            self.report(Fault('typed', f'{text!r} typed into the box of {id_} (it showed {shown_before!r}) made it {after!r}, not {wanted!r}'))
        tune = self.tune_of(id_)
        if tune and refused is not None and bool(tune['refused']) != refused:
            self.report(Fault('typed', f'{text!r} typed into the box of {id_}: it says {tune["refused"]!r}'))

    def do_slide(self, id_, to):
        """The knob of a row's slider pulled to this share of its track; under 0 or over 1: past an end."""
        if not self.open_drawer(id_):
            return False
        name = f'settings-set-{id_}-slide'
        if not self.reveal(name):
            return False
        room = self.spot(name)
        if self.do_drag(name, 0.5, 0.5, (to - 0.5) * room[2], 0) is False:
            return False
        self.settle()
        self.seen[f'slid {id_}'] += 1
        if -0.05 <= to <= 1.05:
            return
        right = to > 1
        if id_ == 'fov':
            wanted = oracle.FOV[right]
        else:
            row = self.rows[id_]
            end = row.number(row.places - 1 if right else 0)
            wanted = row.last if right and row.last else int(end) if id_ == 'voice' else row.value(end)
        if self.held(id_) != wanted:
            self.report(Fault('slide', f'the slider of {id_} pulled past its {"right" if right else "left"} end stands at '
                              f'{self.held(id_)!r}, not {wanted!r}'))

    def do_roundtrip(self):
        """The setup is copied, everything put back to what is recommended, and the copy pasted and used again: the
        same values must be picked."""
        self.settle()
        if self.last['main']['state'] != 'ready' or not self.last.get('picks'):
            return False
        before = code_part(self.last['picks'])
        self.copied = None
        self.send({'act': {'flow': {'link': 'copy'}}})
        if not self.copied:
            return False
        for link in ('reset', 'paste', 'use'):
            if link == 'paste':
                self.do_clip(self.copied)
            self.send({'act': {'flow': {'link': link}}})
            self.settle()
        after = code_part(self.last['picks'])
        other = {key: (before.get(key), after.get(key)) for key in {*before, *after} if before.get(key) != after.get(key)}
        if other:
            self.report(Fault('code', f'the setup copied and pasted again is another: {other}'))
        self.installed = self.game_marks = None

    def do_cut_back(self, which, ms):
        """An undo ('back') or a removal ('out'), and the power goes so many ms after the button was pressed."""
        if self.last['main']['state'] in BUSY or self.may_differ:
            return False
        self.settle()
        if self.last['open'] != 'about' and not self.press_shown('title-about'):
            return False
        if not self.press_shown({'back': 'text-link Back', 'out': 'text-link Out'}[which]) or self.last['main']['state'] != 'ask':
            return False
        switches = [b['switch'] for b in (self.view()['main']['panel'] or {}).get('blocks', ()) if 'switch' in b]
        keep_own = switches[0]['on'] if switches else True
        # a button that just appeared takes no press for a second
        self.do_wait(1100)
        before = self.files.look()
        saved, killed = self.base / 'saved', self.base / 'killed'
        for folder in (saved, killed):
            shutil.rmtree(folder, ignore_errors=True)
        shutil.copytree(self.pc, saved, symlinks=True)
        self.do_click('go')
        end = time.time() + 5
        while self.send('painted')['main']['state'] == 'ask':
            if time.time() > end:
                return False
        time.sleep(ms / 1000)
        self.app.kill()
        # the same done to the PC as it was, by the engine without the window
        self.pc.rename(killed)
        try:
            shutil.copytree(saved, self.pc, symlinks=True)
            answer = self.reference(self.pc, {'undo': None} if which == 'back' else {'remove': keep_own})
            whole = pcs.Files(self.pc).look()
            shutil.rmtree(self.pc)
        finally:
            if killed.exists() and not self.pc.exists():
                killed.rename(self.pc)
        self.states, self.agreed = [], set()
        self.start_again()
        self.settle()
        now = self.files.look()
        self.seen[f'cut {which}'] += 1
        if not (answer.get('ok') or {}).get('ok'):
            self.report(Fault('cut-back', f'the engine without the window would not do it: {json.dumps(answer)[:200]}'))
        elif plain(now) not in (plain(before), plain(whole)):
            self.report(Fault('cut-back', f'{"an undo" if which == "back" else "a removal"} that was cut off left the game halfway: '
                                          + '; '.join(pcs.differences(plain(before), plain(now)))))
        self.temp_rules()
        self.expected, self.may_differ = now, True
        self.installed, self.game_marks, self.found = None, None, []
        self.running = None

    def do_offer(self, what):
        """GitHub has something new: a pack, an app, or an app that does not start."""
        if what == 'pack':
            self.github.offer_pack(self.place.newer, '9.9.10', 10)
            # the program without a window would have to know which of the two is in use
            self.may_differ = True
            self.outside = self.offered = True
        else:
            program_ = '#!/bin/sh\n' + ('exit 1\n' if 'broken' in what else f"""touch "{self.base / 'new-app-ran'}"
while [ $# -gt 0 ]; do [ "$1" = --drawn ] && printf 9.9.9 >"$2"; shift; done
sleep 2
""")
            self.github.offer_app('9.9.9', program_.encode())
            self.new_app = what

    def do_update(self):
        """The link in the title bar that restarts into the new version."""
        self.settle()
        link = next((s['name'] for s in self.last['spots'] if 'Restart' in s['name'] or s['name'] == 'title-link'), None)
        if not link:
            raise Fault('case', self.says + f'no way to restart into the new version: {self.last["main"]["title"]}')
        self.do_click(link)
        # what becomes of it is seen when the program ends
        end = time.time() + 25
        while time.time() < end:
            self.send('painted')
            time.sleep(0.1)
        raise Fault('update', 'the app did not restart into the new version')

    def taken_over(self):
        """The app ended because a new version is there: that one must have been started, or the old one again."""
        end = time.time() + 25
        self.app.gone()
        while not (self.base / 'new-app-ran').exists():
            if time.time() > end:
                raise Fault('update', 'the new version was not started')
            time.sleep(0.1)
        self.over = True

    def do_kill(self):
        """The power goes: nothing is finished, nothing is put away."""
        busy = self.last['main']['state'] == 'installing'
        kept = None
        if not busy:
            # picks are written after a quiet moment: a power cut sooner than that may lose them
            self.rest(700)
            self.look()
            kept = self.set_in(self.last)
        self.app.kill()
        self.states, self.agreed = [], set()
        self.start_again()
        if busy:
            self.after_cut()
        else:
            self.settle()
            self.outlasted(kept)

    def do_close(self):
        """The X of the window as Windows sends it, then the next start."""
        kept = self.set_in(self.last)
        self.app.write('close')
        try:
            self.app.process.wait(3)
        except subprocess.TimeoutExpired:
            # while the game's files are written the X does nothing
            self.app.answers.get(timeout=1)
            if self.send('painted') and not any(state == 'installing' for state in self.states):
                raise Fault('hang', 'the window did not close within 3 s') from None
            return
        self.crashed()
        self.app.gone()
        self.states, self.agreed = [], set()
        self.start_again()
        self.settle()
        self.finished_unseen()
        self.outlasted(kept)

    def do_foreign(self, name):
        """The player puts a mod in by hand while the app is open."""
        if self.last['main']['state'] == 'installing' or self.plan['kind'] == 'none':
            return False
        addons = self.pc / 'game' / 'game' / 'citadel' / 'addons'
        addons.mkdir(exist_ok=True)
        free = [n for n in range(1, 100) if not (addons / f'pak{n:02}_dir.vpk').exists()]
        if not free:
            return False
        path = addons / f'pak{free[-1]:02}_dir.vpk'
        path.write_bytes(pcs.vpk(pcs.OWN[name], b'put in later'))
        self.own.add(pcs.sha(path.read_bytes()))
        self.changed_outside()

    def do_seen(self, version):
        """The next start is the first one after an update from this version of the app."""
        for path in self.pc.rglob('memory.json'):
            path.write_text(json.dumps({**json.loads(path.read_text()), 'seen': version}))
            return None
        return False

    def do_spoil(self):
        """The newest backup is gone, thrown away by hand."""
        folders = sorted(path for path in (self.pc / 'backup').iterdir() if path.is_dir())
        if not folders:
            return False
        folders[-1].rename(self.base / folders[-1].name)
        self.spoiled = True

    def do_patch(self):
        """A game update puts Valve's own gameinfo.gi back and raises the build."""
        if self.last['main']['state'] == 'installing' or self.plan['kind'] == 'none':
            return False
        citadel = self.pc / 'game' / 'game' / 'citadel'
        (citadel / 'gameinfo.gi').write_bytes(pcs.GAMEINFO.replace('\n', '\r\n').encode())
        (citadel / 'steam.inf').write_text('ClientVersion=6001\n')
        self.changed_outside()

    def do_cut(self, ms):
        """Install, and the power goes so many ms after it began."""
        self.whole_look()
        self.keep_shadow()
        self.do_click('go')
        end = time.time() + 5
        while self.send('painted')['main']['state'] != 'installing':
            if time.time() > end:
                return False
        time.sleep(ms / 1000)
        self.last['main']['state'] = 'installing'
        self.do_kill()

    def do_names(self):
        """The mouse on every mod of the player's own: a name that is cut on its row stands whole at the foot."""
        self.settle()
        for name in [s['name'] for s in self.last['spots'] if re.fullmatch('settings-skin-.*-name', s['name'])]:
            self.reveal(name)
            self.do_hover(name)
            self.settle()
            self.text_rules()
            room = self.spot(name)
            full = next((row['name'] for row in self.view()['rows']['rows']
                         if name == f'settings-skin-{row["key"].get("skin")}-name'), None)
            on_row = [b for b in self.last['boxes'] if room and within(room, b['ink'][0] + 1, b['ink'][1] + b['ink'][3] / 2)]
            foot = ''.join(b['words'] for b in self.last['boxes'] if room and b['room'][1] > room[1] + room[3])
            cut = not any(b['words'] == full and b['ink'][2] <= b['room'][2] + 0.6 for b in on_row)
            bare = lambda words: re.sub(r'\s', '', words)
            if full and cut and bare(full) not in bare(foot):
                self.report(Fault('name', f'"{full}" is cut on its row and stands nowhere whole'))

    def do_reveal(self, name):
        self.settle()
        return self.reveal(name)

    def inner(self, step):
        """A step done as part of another: judged as any, and not written down by itself."""
        written = len(self.done)
        did = self.step(step)
        del self.done[written:]
        return did

    def settings_row(self, key):
        rows = (self.view().get('rows') or {}).get('rows') or ()
        return next((row for row in rows if row['key'] == key), None)

    def rows_here(self, order):
        """The keys of the rows of the screen that is open, those of `order` in that order after the others."""
        rows = (self.view().get('rows') or {}).get('rows') or ()
        return sorted((row['key'] for row in rows if row['key'].get('setting') != 'preset'),
                      key=lambda key: order.index(key.get('setting')) + 1 if key.get('setting') in order else 0)

    def spot_of(self, key, option=None):
        kind, id_ = next(iter(key.items()))
        name = f'settings-{"set" if kind == "setting" else kind}-{id_}'
        return name if option is None else f'{name}-pick#{16 + option}'

    def value_in(self, key, picks):
        """What these picks hold for a row. A row that stands for a mod is "off" where the mod is."""
        kind, id_ = next(iter(key.items()))
        if kind != 'setting':
            return (picks.get('own' if kind == 'own' else f'{kind}s') or {}).get(id_)
        table = {'flash': 'flashVariants', 'thick': 'widthVariants'}.get(id_)
        if table and not picks['mods'].get(next(mod['name'] for mod in self.manifest['mods'] if mod.get(table))):
            return 'off'
        if id_ == 'snow':
            return self.shown_snow(picks)
        return (picks.get('see') or {}).get(id_[4:]) if id_.startswith('see-') else picks.get(id_)

    def shown_snow(self, picks):
        """Where the pack keeps snow under Project Sol, a "None" picked for another lighting stays in the picks, and
        the row shows and the game gets "On the ground" (rules.rs). The next start reads the game."""
        kept = (self.manifest.get('sol') or {}).get('snowStays') and picks.get('light') == 'sol'
        return 'ground' if kept and picks.get('snow') == 'off' else picks.get('snow')

    def choices_of(self, key, row):
        """What a row can be set to, and where to press for each."""
        control = row['control']
        if 'choice' in control:
            return {option['value']: self.spot_of(key, n) for n, option in enumerate(control['choice']['options'])}
        if 'switch' in control:
            return {value: self.spot_of(key) for value in (('on', 'off') if 'setting' in key else (True, False))}
        return {}

    def choose_on_row(self, key, value, spots):
        """Presses a row until the picks hold this value. A custom picture size is typed, too."""
        spot = spots[value]
        # a switch sits at the right of its row: the middle of a row may hold a name that takes a press itself
        if not self.press_shown(spot, 0.95 if value in (True, False, 'on', 'off') and '-pick#' not in spot else 0.5):
            return
        if value == 'custom' and key == {'setting': 'res'}:
            for step in (('key', 'ctrl+a'), ('type', '1600'), ('key', 'Tab'), ('key', 'ctrl+a'), ('type', '900'),
                         ('key', 'Return')):
                self.inner(list(step))
            self.settle()
        if self.value_in(key, self.last['picks']) != value:
            self.report(Fault('press', f'a press on "{spot}" leaves {self.value_in(key, self.last["picks"])!r} picked'))

    def do_change_every_pick(self):
        """On every screen of settings, presses each row away from what it stands at, so that a restart after it
        shows whether every one of them was kept. A key of the picks that no press changes is a fault: a new one
        is then seen."""
        self.settle()
        start = self.last['picks']
        if any(spot['name'] == 'intro-clean' for spot in self.last['spots']):
            self.press_shown('intro-clean')
        clean = self.last['picks']
        for page in EVERY:
            if not self.follow(page):
                continue
            # what waits for a row is pressed before the row goes away, and after the row has brought it
            for key in self.rows_here(('light', 'solc', 'snow', 'low')):
                row = self.settings_row(key)
                if not row or not row.get('shown', True) or row.get('waits'):
                    continue
                spots = self.choices_of(key, row)
                here = {spot['name'] for spot in self.last['spots']}
                was, is_ = self.value_in(key, clean), self.value_in(key, self.last['picks'])
                if not spots or not set(spots.values()) & here or was != is_:
                    continue
                # a row with a slider may have nothing else to press: a number is typed, as far as the pack has one
                if (row['control'].get('choice') or {}).get('tune') and key.get('setting') in DRAWERS:
                    self.do_typed(key['setting'], NUMBERS[key['setting']])
                    continue
                values = list(spots)
                after = values[values.index(is_) + 1:] + values[:values.index(is_)] if is_ in values else values
                # "off" of a row that stands for a mod keeps the row's value: another is picked first
                switch = 'switch' in row['control']
                new = next((value for value in after if switch or value not in (was, 'off')), None)
                if key.get('setting') in ('light', 'res'):
                    new = 'sol' if key['setting'] == 'light' else 'custom'
                if new is None:
                    self.report(Fault('key', f'{json.dumps(key)} at {is_!r} has nothing else to pick: {list(spots)}'))
                    continue
                self.choose_on_row(key, new, spots)
                if not switch and 'off' in spots:
                    self.choose_on_row(key, 'off', spots)
        same = sorted(name for name, value in flat(self.last['picks']).items()
                      if flat(start).get(name, self) == value and name.split('.')[0] not in UNCHANGED)
        if same:
            self.report(Fault('key', f'no press changed {same}: a restart cannot show whether they are kept'))
        self.seen['changed every pick'] += 1

    def install_now(self):
        """Install, and past the question where the picks ask for one."""
        self.inner(['click', 'go'])
        if self.last['main']['state'] == 'ask':
            self.inner(['wait', 1100])
            self.inner(['click', 'go'])
        self.inner(['expect', 'state', 'done'])
        self.inner(['settle'])

    def do_every_choice(self, clean):
        """Installs until every choice of every row has been in the game, every switch both on and off, and a number
        typed under every slider: the rules after an install hold what each of them writes. `clean`: how "Start
        clean" stands for the first of them."""
        self.settle()
        if any(spot['name'] == 'intro-clean' for spot in self.last['spots']) and self.last['picks'].get('clean') != clean:
            self.press_shown('intro-clean')
        wanted, held, keys, pages = {}, collections.defaultdict(set), {}, {}
        typed = False
        for round_ in range(14):
            pressed = False
            for page in EVERY:
                # after the first round only the screens with something left are gone to, and the map's, where one
                # row brings another
                if round_ and page != EVERY[0] and not any(
                        at == page and wanted[name] - held[name] for name, at in pages.items()):
                    continue
                if not self.follow(page):
                    continue
                for key in self.rows_here(('light', 'solc', 'low', 'snow')):
                    row = self.settings_row(key)
                    if not row or not row.get('shown', True) or row.get('waits'):
                        continue
                    spots = self.choices_of(key, row)
                    if not spots or not set(spots.values()) & {spot['name'] for spot in self.last['spots']}:
                        continue
                    name = json.dumps(key)
                    keys[name], pages[name] = key, page
                    wanted.setdefault(name, set()).update(spots)
                    pending = [value for value in spots if value not in held[name]]
                    # a row that others wait for goes to what they need while they have choices left
                    needed = next((value for id_, (other, value) in NEEDS.items() if key == {'setting': other}
                                   and wanted.get(json.dumps({'setting': id_}), {None}) - held[json.dumps({'setting': id_})]), None)
                    is_ = self.value_in(key, self.last['picks'])
                    own_value = isinstance(is_, str) and is_.startswith('=') and is_ in pending
                    new = is_ if own_value else pending[0] if pending else needed
                    if new is not None and self.value_in(key, self.last['picks']) != new:
                        self.choose_on_row(key, new, spots)
                        pressed = True
            left = {name: values - held[name] for name, values in wanted.items() if values - held[name]}
            if not left and not typed:
                for id_, text in NUMBERS.items():
                    if self.do_typed(id_, text) is not False:
                        pressed = True
                typed = True
            if not pressed:
                break
            picks = self.last['picks']
            self.install_now()
            for name, key in keys.items():
                held[name].add(self.value_in(key, picks))
            if typed and not left:
                break
            self.inner(['close'])
            self.inner(['settle'])
        missing = {name: sorted(map(str, values - held[name])) for name, values in wanted.items() if values - held[name]}
        if missing:
            self.report(Fault('choice', f'never in the game, so nobody knows what they write: {missing}'))
        # the pack's own list says which mods there are: each needs its switch, or the row that stands for it
        rows = {key.get('mod') for key in keys.values()}
        stands = {'flash': 'flashVariants', 'thick': 'widthVariants', 'voice': 'variants', 'low': 'groundSnow',
                  'light': 'lighting'}
        rows |= {mod['name'] for id_, table in stands.items() if json.dumps({'setting': id_}) in keys
                 for mod in self.manifest['mods'] if mod.get(table)}
        lacking = sorted(mod['name'] for mod in self.manifest['mods'] if mod['name'] not in rows)
        if self.manifest.get('bind') and json.dumps({'setting': 'bind'}) not in keys:
            lacking.append('the keybind')
        if lacking:
            self.report(Fault('switch', f'no switch anywhere for {lacking}'))
        self.seen['installed every choice'] += 1

    def follow(self, route):
        """The steps of a way to a screen: a spot to press, or a step of its own."""
        for one in route:
            self.settle()
            if isinstance(one, str):
                if OPENS.get(one) == self.last['open']:
                    continue
                if not self.reveal(one) or self.one_click(one) is False:
                    return False
            elif getattr(self, f'do_{one[0]}')(*one[1:]) is False:
                return False
        self.settle()
        return True

    def do_crawl(self, *route):
        """Every control of the screen this leads to: each must do something when it is pressed, and Tab must come
        by all of them."""
        def lost(after):
            # this PC has all there is: a screen it can't be led to any more is gone, or its way has changed
            has_all = self.plan['kind'] in ('own', 'older')
            if has_all:
                self.report(Fault('crawl', f'no way to the screen of {json.dumps(route)}{after}'))
            return has_all

        if not self.follow(route):
            # it stays in the run where it found a fault, so that a replay comes here too
            return lost('')
        open_ = self.last['open']
        names = [s['name'] for s in self.last['spots']
                 if not s['name'].startswith(('title-', 'tabs', 'frame-panel')) and s['name'] != 'go']
        self.tab_through()
        # of ninety mods of the player's own a few stand for all
        like = collections.defaultdict(list)
        for name in names:
            like[short(name)].append(name)
        names = [name for name in names if name in like[short(name)][:3] + like[short(name)][-1:]]
        pressed = None
        for name in names:
            # an earlier press may have led away, to another screen or another part of this one
            if (self.last['open'] != open_ or not any(s['name'] == name for s in self.last['spots'])) \
                    and not self.follow(route):
                lost(f' once "{pressed}" was pressed')
                break
            pressed = name
            if not self.reveal(name):
                continue
            self.settle()
            before = self.view(), self.last.get('focus')
            self.acts = []
            for _ in range(2):
                if not self.spot(name):
                    break
                self.do_click(name)
                self.whole_look()
            after = self.view(), self.last.get('focus')
            # a choice that is picked, the knob where it stands and the stop it stands on may do nothing
            # the line of a picture stands where it is pressed in the middle
            may = re.search(r'-pick#\d+$|-slide(#\d+)?$|-game$', name)
            if not [a for a in self.acts if a != {'flow': 'touched'}] and before == after and not may:
                self.report(Fault('dead', f'"{name}" on "{open_}" does nothing when it is pressed'))
            self.do_key('Escape')
            self.settle()

    def tab_through(self):
        """Tab goes through every stop in its order, and each is on the screen when it has the keyboard."""
        self.do_key('Tab')
        self.settle()
        for _ in range(min(len(self.last['stops']) + 2, 60)):
            stops, focus = self.last['stops'], self.last.get('focus')
            if focus not in stops:
                self.report(Fault('tab', f'after Tab on "{self.last["open"]}" the keyboard is at {focus!r}'))
                return
            spot = next((s for s in self.last['spots'] if s['name'] == focus), None)
            if spot and shown(spot)[3] < min(spot['room'][3], 8):
                self.report(Fault('tab', f'{focus} on "{self.last["open"]}" has the keyboard and is not on the screen'))
            self.do_key('Tab')
            self.settle()
            # a row of choices is one stop: inside it the arrows lead on
            group = lambda name: re.sub(r'(-pick)?#\d+$|-pick$', '', name or '')
            at = next((n for n in range(stops.index(focus), len(stops)) if group(stops[n]) != group(focus)), 0)
            wanted = stops[at]
            if self.last.get('focus') != stops[(stops.index(focus) + 1) % len(stops)] and group(self.last.get('focus')) != group(wanted):
                self.report(Fault('tab', f'Tab on "{self.last["open"]}" went from {focus} to {self.last.get("focus")}, not to {wanted}'))
                return
            if self.last.get('focus') == stops[0]:
                return

    def do_tab_to(self, name):
        """Tab until this has the keyboard."""
        for _ in range(len(self.last['stops']) + 2):
            if self.last.get('focus') == name:
                return
            self.do_key('Tab')
            self.look()
        raise Fault('tab', f'Tab never came to {name}')

    def do_expect(self, what, wanted):
        """A written case says here what it must have come to. A state is waited for."""
        if what == 'state':
            end = time.time() + 40
            while self.last['main']['state'] != wanted and time.time() < end:
                self.last = self.send({'adv': 200} if self.stopped else {'wait': 50})
            is_ = self.last['main']['state']
            self.look()
        else:
            self.settle()
            view = self.view()
            if self.plan.get('lang') == 'ru':
                # a case names things in English; the window says them in Russian
                if isinstance(wanted, list):
                    wanted = [WORDS.get(word, word) for word in wanted]
                elif what in ('button', 'heading'):
                    wanted = WORDS.get(wanted, wanted)
            is_ = {'open': lambda: self.last['open'],
                   'changes': lambda: sum(len([t for t in tab['tip'] if not t.startswith('New')]) for tab in view['tabs']),
                   'said': lambda: int((re.search(r'(\d+) (?:change|изменени)', json.dumps(view['main']['sub'], ensure_ascii=False)) or [0, 0])[1]),
                   'button': lambda: view['main']['button']['label'],
                   'heading': lambda: view['main']['heading'],
                   'focus': lambda: self.last.get('focus'),
                   'marked': lambda: sorted(self.marked(self.last['picks'])),
                   'named': lambda: sorted(typed_names(self.last).values()),
                   'risks': lambda: [b['risk']['name'] for b in (view['main']['panel'] or {}).get('blocks', ()) if 'risk' in b],
                   **{id_: lambda id_=id_: self.held(id_) for id_ in DRAWERS if id_ in ('fov', 'voice') or id_ in self.rows}}[what]()
        if is_ != wanted:
            raise Fault('case', self.says + f'{what} is {is_!r}, wanted {wanted!r}')

    def changed_outside(self):
        """The files changed by another hand: what an undo gives back is that file's affair, not a rule of here."""
        self.may_differ, self.game_marks = True, None
        self.outside = True
        self.expected = self.files.look()

    def start_again(self):
        self.app, self.restarted = None, True
        self.start()

    # -- what outlasts a restart --

    def rest(self, ms):
        """So long nothing is done: what waits for a quiet moment happens."""
        self.send({'adv': ms} if self.stopped else {'wait': ms})
        # and the file is written beside the window
        self.send({'wait': 150})

    def set_in(self, answer):
        """What the player has set, which the next start must still show: the game's files as they are, the picks and
        the names of their own mods. None where that cannot be told."""
        picks = answer.get('picks')
        if self.outside or answer['main']['state'] not in SET or not picks:
            return None
        # after an install the window reads the picks back from the game, which has some of them in other words:
        # then what they mean is held, else every key as it stands
        return self.files.look(), {**self.as_read(picks), 'clean': picks.get('clean')}, typed_names(answer), \
            None if self.wrote else picks

    def as_read(self, picks):
        """What picks mean, as an install and a reading of the game give them back."""
        out = settings_of(picks)
        # The flash style and the snow are read from the files in the game, so there is nothing to read while their mod
        # or map is off. (The outline width is noted by the install, so it is compared as it stands.)
        flash = next(m['name'] for m in self.manifest['mods'] if m.get('flashVariants'))
        if 'flash' in out and not (out.get('mods') or {}).get(flash):
            out['flash'] = 'off'
        if out.get('low') == 'off':
            out.pop('snow', None)
        elif 'snow' in out:
            out['snow'] = self.shown_snow(picks)
        # a processor type that "auto" writes too is read as "auto": a made-up PC names no processor, so that is the
        # pack's own number
        pack = oracle.lines_of((self.pack / 'gameinfo.gi').read_text(errors='replace'))
        if out.get('cpu') == pack['thread_pool_option'][-1]:
            out['cpu'] = 'auto'
        # after an install with the pack's own value there is no setting of the player's own left to ask about
        out['own'] = {key: keep for key, keep in (out.get('own') or {}).items() if keep}
        return out

    def outlasted(self, kept):
        """After a restart with the game as it was, everything set before it is still set."""
        # a new start has read the game as it is
        self.outside = False
        now = kept and self.set_in(self.last)
        if not now or now[0] != kept[0]:
            return
        self.seen['compared after a restart'] += 1
        _, picks, names, whole = kept
        picks, after = (picks, now[1]) if whole is None else (whole, self.last['picks'])
        other = {key: (picks.get(key), after.get(key)) for key in {*picks, *after} if picks.get(key) != after.get(key)}
        # The note of mods switched by hand is not compared: a restart keeps it only for a mod left different from the game
        # and writes it anew (memory.rs, recall). What each mod is set to is compared, under "mods".
        other.pop('touched', None)
        if other:
            self.report(Fault('restart', f'not as it was set, before and after a restart: {dict(sorted(other.items()))}'))
        gone = sorted(name for key, name in names.items() if now[2].get(key) != name)
        if gone:
            self.report(Fault('restart', f'a name the player gave is gone after a restart: {gone}'))

    # -- the rules --

    def crashed(self):
        with open(self.log, 'rb') as file:
            file.seek(self.read_to)
            new = file.read()
        self.read_to += len(new)
        for line in new.decode(errors='replace').splitlines():
            if CRASHED.search(line):
                raise Fault('panic', line.strip()[:300])
        crash = self.pc / 'backup' / 'install-log.txt'
        if crash.exists() and b'The app crashed' in crash.read_bytes():
            raise Fault('panic', 'the log says the app crashed')

    @staticmethod
    def under(fx, fy, before):
        window = before['window']
        x, y = fx * window['width'] / window['scale'], fy * window['height'] / window['scale']
        return next((s['name'] for s in before['spots'] if within(shown(s), x, y)), None)

    @staticmethod
    def target(kind, rest, before):
        """The spot a step pressed."""
        if kind == 'click':
            return rest[0]
        if kind == 'at':
            return Play.under(rest[0], rest[1], before)
        if kind in ('drag', 'hold'):
            return rest[0] or Play.under(rest[1], rest[2], before)
        return before.get('focus') if kind == 'key' or (kind == 'type' and ' ' in rest[0]) else None

    def ended(self, kind, rest, before):
        """The program ended during a step. It may only where the player asked for it."""
        if self.new_app == 'app':
            return self.taken_over()
        code = self.app.process.wait(10)
        self.app.gone()
        self.crashed()
        if code:
            raise Fault('ended', f'the program ended with {code}')
        label = before['main']['button']['label']
        target = self.target(kind, rest, before)
        asked = [name_of(act) for act in self.acts]
        meant = target == 'title-close' or (target == 'go' and label in CLOSES) or 'link restart' in asked or \
            (kind == 'key' and rest[0] in ('Return', 'space')) or (kind == 'type' and ' ' in rest[0] and label in CLOSES)
        if not meant:
            raise Fault('closed', f'{kind} on "{target}" closed the app; its button said "{label}" when the pressing began')
        self.seen['closed by the player'] += 1
        kept = self.set_in(before)
        self.states, self.agreed = [], set()
        self.start_again()
        self.settle()
        self.finished_unseen()
        self.outlasted(kept)

    def cheap_rules(self, kind, rest, before):
        now = self.last
        window = now['window']
        if abs(window['width'] - round(560 * window['scale'])) > 2:
            raise Fault('window', f'the window is {window["width"]} wide at scale {window["scale"]}')
        if window['height'] > self.screen().size[1]:
            raise Fault('window', f'the window is {window["height"]} high on a screen of {self.screen().size[1]}')
        if before and kind not in ('drag', 'slide', 'kill', 'close', 'cut_back', 'crawl', 'typed', 'drawer') \
                and (window['x'], window['y']) != (before['window']['x'], before['window']['y']) and not self.restarted:
            raise Fault('window', f'the window moved by itself at {kind}')
        picks = now.get('picks') or {}
        for word in oracle.legal(picks, self.manifest, self.rows):
            self.report(Fault('limits', word))
        new = oracle.unknown(picks, self.manifest)
        if new:
            self.report(Fault('key', f'the picks hold {new}, of which the tester knows nothing: each needs a rule in '
                              'oracle.py, or its reason there'))

    def risk_rules(self, before, since):
        """After a press on a lit Install: with a marked value that is new to the game the question comes first,
        without one it does not."""
        went = self.states[since:]
        picks = before['picks']
        marks = self.marked(picks)
        new = {i: v for i, v in marks.items()
               if not oracle.covered(i, v, self.had_marks | self.agreed) and (v != 'off' or picks.get('fresh'))}
        if 'installing' in went and 'ask' not in went:
            if new:
                self.report(Fault('risk', f'installed without asking about {new}'))
        elif self.last['main']['state'] == 'ask':
            risks = [b['risk'] for b in (self.view()['main']['panel'] or {}).get('blocks', ()) if 'risk' in b]
            if not risks:
                return
            self.seen['asked about a marked value'] += 1
            if not marks:
                self.report(Fault('risk', f'asks about {[r["name"] for r in risks]} and nothing is marked'))
            elif self.game_marks is not None and all(self.game_marks.get(i) == v for i, v in marks.items()):
                self.report(Fault('risk', f'asks again about what is in the game: {marks}'))
            elif len(risks) < len(new):
                self.report(Fault('risk', f'asks about {[r["name"] for r in risks]} and {new} are new'))

    def settle(self, seconds=25):
        """Lets everything come to its end: movements, an install, a wait for an answer."""
        end = time.time() + seconds
        same, was = 0, None
        while True:
            answer = self.send({'adv': 3000} if self.stopped else {'wait': 30})
            main = answer['main']
            now = json.dumps([main, answer['open'], answer['window']['design']])
            running = main['state'] in BUSY and not main['waits']
            # a clock that runs needs a longer quiet: what the desk was asked for comes later than the click
            same = same + 1 if now == was and not answer['moving'] and not running else 0
            was = now
            if same >= (2 if self.stopped else 5):
                return self.look()
            if time.time() > end:
                if running:
                    raise Fault('hang', f'still {main["state"]} after {seconds} s: "{main["heading"]}"')
                raise Fault('restless', f'the window does not come to rest: "{main["heading"]}"')

    def whole_look(self):
        """Everything at rest, then all rules: the words on the screen, the counts, the sliders, the files."""
        self.settle()
        self.text_rules()
        self.count_rules()
        self.box_rules()
        self.file_rules()
        self.temp_rules()

    def text_rules(self):
        answer = self.last
        picture = self.screen().picture(answer['window'])
        faults = screen.rules(answer['boxes'], answer['window'], picture, scrolls=answer['open'] is not None)
        # a row whose switch is off is dim on purpose, and so is a button that can't be pressed
        dim = ''
        view = None
        if any(fault.startswith('contrast') for fault in faults):
            view = self.view()
            dim = json.dumps([row for row in (view.get('rows') or {}).get('rows', ()) if row['waits']]
                             + [view['main']['button'] if view['main']['button']['inert'] else ''], ensure_ascii=False)
        for box in answer['boxes']:
            words = box['words']
            # a sentence set in pieces, "... the same" and ", as in your game now", begins a piece with its comma
            if words[:1] in '.,;:' and follows(box, answer['boxes']):
                words = 'x' + words
            if ODD.search(words):
                self.report(Fault('words', f'on "{answer["open"] or answer["main"]["state"]}": "{box["words"][:80]}"'))
        tips = tips_of(self.view()) if faults else []
        for fault in faults:
            rule, _, words = fault.partition(': ')
            if rule == 'overlap' and any(f'"{line[:57]}' in words for line in tips):
                # what a tab, or a part of one, says when it is pointed at lies over the screen
                continue
            line = json.dumps(view['main']['title']['line'], ensure_ascii=False) if rule == 'contrast' else ''
            if words.strip('"')[:18] in line and '" has 1.' in words:
                # the news in the title bar has faded away
                continue
            if rule == 'contrast' and words.split('" has ')[0].strip('"') in dim:
                continue
            if rule == 'cut' and answer['open'] == 'yours' and words.endswith('shortened to fit'):
                # a name of the player's own may be: `do_names` looks whether it stands somewhere whole
                continue
            self.report(Fault(f'text-{rule}', f'on "{answer["open"] or answer["main"]["state"]}"'
                              f'{" in " + self.plan["lang"] if self.plan.get("lang") else ""}: {words}'))
        if 'could not be read' in answer['main']['heading']:
            self.report(Fault('unreadable', answer['main']['heading']))

    def count_rules(self):
        if self.plan.get('lang', 'en') != 'en':
            return
        answer = self.send('view')
        view, main = answer['view'], answer['main']
        if main['state'] != 'ready' or not main['tabs']:
            return
        words = ''.join(json.dumps(piece, ensure_ascii=False) for piece in main['sub'])
        said = re.search(r'"(\d+) changes? from recommended', words)
        if not said and 'recommended' not in words.lower():
            return
        said = int(said[1]) if said else 0
        tips = {tab['panel']: [line for line in tab['tip'] if not line.startswith('New')] for tab in view['tabs']}
        told = sum(map(len, tips.values()))
        if said != told:
            self.report(Fault('count', f'the heading says {said} changes from recommended, the tabs tell of {told}: {tips}'))
        # said by the pack, not by the app: a mod it does not recommend, and has no row with choices for
        picked = (self.last.get('picks') or {}).get('mods') or {}
        extra = [mod['name'] for mod in self.manifest['mods']
                 if mod.get('recommended') is False and not mod.get('group') and picked.get(mod['name'])]
        if len(extra) > said:
            self.report(Fault('count', f'{extra} are on though not recommended, and the heading says {said} changes'))
        rows = view.get('rows')
        if rows and rows['panel'] == 'mods':
            marked = [row['name'] for row in rows['rows'] if any(note['kind'] == 'recommended' for note in row['notes'])]
            # a mod with choices has a row that says its choice, "Outline width: Off"
            # an optional mod that is on is a change, and its row carries no mark: the recommended setup does not have it
            optional = [f'{mod["name"]} on' for mod in self.manifest['mods']
                        if mod.get('recommended') is False and not mod.get('default') and not mod.get('group')]
            # the tab says "HUD++ off" of a mod and "Hideout fix: Off" of a setting; only a row with a switch is marked
            told = {line.split(': ')[0] if ': ' in line else re.sub(' (on|off)$', '', line)
                    for line in tips['mods'] if line not in optional}
            switches = {row['name'] for row in rows['rows'] if 'switch' in row['control']}
            if set(marked) != told & switches:
                self.report(Fault('count', f'the rows marked are {marked}, the tab tells of {tips["mods"]}'))

    def box_rules(self):
        """A slider that is out says in its box what is picked, and its knob stands there."""
        rows = (self.view().get('rows') or {}).get('rows') or ()
        for row in rows:
            id_ = row['key'].get('setting')
            tune = (row['control'].get('choice') or {}).get('tune') if id_ in DRAWERS else None
            if not tune or not tune['open']:
                continue
            pick = self.held(id_)
            wanted = oracle.shown(id_, pick, self.rows)
            said = tune['text']
            # the window may have been switched to Russian on the way
            if re.search('[а-яё]', self.last['main']['heading'], re.I):
                said = 'Own' if said in OWNS else said.replace(',', '.')
            if wanted is not None and said != wanted:
                self.report(Fault('box', f'the box of {id_} says {tune["text"]!r} and {pick!r} is picked'))
            if id_ in self.rows and id_ != 'voice':
                place = self.rows[id_].place_of(pick)
                if place is not None and place != tune['at']:
                    self.report(Fault('box', f'the knob of {id_} stands at place {tune["at"]} and {pick!r} is picked (place {place})'))

    def temp_rules(self):
        if self.last['main']['state'] in BUSY:
            return
        left = oracle.leftovers(self.pc)
        if left:
            self.report(Fault('temp', f'left over when the app is at rest: {left[:4]}'))

    def report(self, fault):
        """A fault after which the run can go on."""
        if not any(fault.rule == had.rule and alike(fault.words) == alike(had.words) for had, _ in self.faults):
            self.faults.append((fault, len(self.done)))

    # -- the files --

    def file_rules(self):
        now = self.files.look()
        states, self.states = self.states, self.states[-1:]
        state = self.last['main']['state']
        went = 'installing' in states and state not in BUSY
        if not went:
            if now != self.expected and state not in BUSY:
                self.report(Fault('files', 'files of the game changed without an install: ' + '; '.join(pcs.differences(self.expected, now))))
                self.expected = now
            return self.install_says(now)
        before = self.expected
        # what was started, not the link pressed last: another can be pressed before this one's end is looked at
        asked = self.running if self.running in ('back', 'out') else self.asked
        end = next((s for s in reversed(states) if s in ('done', 'failed', 'went', 'nope')), 'ready')
        self.expected = now
        if end == 'ready' and now != before:
            # it was done, and the next press left the finished screen before anybody looked
            end = 'done'
        if end in ('failed', 'nope', 'ready'):
            if now != before:
                self.report(Fault('files', f'an install that ended as "{end}" left: ' + '; '.join(pcs.differences(before, now))))
            if end in ('failed', 'nope') and self.net_was_good and self.plan['kind'] not in ('none', 'full') \
                    and not self.spoiled:
                self.report(Fault('failed', self.last['main']['heading'] + ' ' + words_of(self.last['main']['sub'])))
        elif end == 'done':
            self.found.append(before)
            self.check_install(before, now)
        elif end == 'went' and asked in ('back', 'out'):
            # what the game holds now is not what the last install was given
            self.installed, self.game_marks = None, None
            if asked == 'back':
                self.check_undo(now, before)
            else:
                self.found.append(before)
                self.check_removal(before, now)
        self.nothing_lost(before, now)
        self.shadow, self.going = None, None
        self.running = None
        self.install_says(now)

    def nothing_lost(self, before, now):
        """No file of the player's own is ever gone: it is in the game or in the backup."""
        kept = set(now.values()) | set(self.files.look('backup').values())
        for name, sha in before.items():
            if sha not in kept and sha in self.own:
                self.report(Fault('lost', f'{name} is neither in the game nor in the backup'))

    def check_undo(self, now, before):
        """`before`: the files as the undo found them."""
        if self.may_differ:
            return
        while self.found:
            was = self.found.pop()
            if was == now:
                return
            # an install that changed nothing leaves nothing to undo: the one before it is undone
            if plain(was) == plain(before) and self.found:
                continue
            self.report(Fault('undo', 'after the undo it is not as before: ' + '; '.join(pcs.differences(was, now))))
            return

    def check_removal(self, before, now):
        if self.may_differ:
            return
        left = [name for name, sha in now.items() if sha in self.pack_files and self.first.get(name) != sha]
        if left:
            self.report(Fault('removal', f'left of the pack: {left[:5]}'))
        ours = {name: sha for name, sha in self.first.items() if name.endswith(('.cfg', '.txt', '.vcfg'))}
        for name, sha in ours.items():
            if self.plan['kind'] not in ('had', 'older') and now.get(name) != sha:
                self.report(Fault('removal', f'{name} is not as it was before the pack'))

    def check_install(self, before, now):
        # what was picked when the button was pressed
        picks = self.going or self.last.get('picks') or {}
        self.installed = settings_of(picks)
        marks = self.marked(picks)
        self.had_marks |= set(marks.items())
        self.game_marks = marks
        self.seen['installed'] += 1
        if self.plan['kind'] != 'none':
            packs = [self.pack, *([self.place.newer] if self.offered else [])]
            before = self.shadow[0] if self.shadow else None
            for rule, words in oracle.written(picks, self.manifest, self.rows, packs, self.pc, before, self.own):
                self.report(Fault(rule, words))
        if self.shadow and not self.may_differ:
            self.against_reference(now, self.shadow)

    def keep_shadow(self):
        """A second copy of the game as it is before an install, for the engine without a window."""
        shadow = self.base / 'shadow'
        shutil.rmtree(shadow, ignore_errors=True)
        shadow.mkdir()
        for name in ('game', 'steam', 'sol-cache', '.oracle-sandbox'):
            if (self.pc / name).is_dir():
                shutil.copytree(self.pc / name, shadow / name)
            elif (self.pc / name).exists():
                shutil.copy(self.pc / name, shadow / name)
        self.shadow, self.going = (shadow, oracle_choices(self.last['picks'])), self.last['picks']

    def reference(self, folder, line):
        """The engine alone does `line` to the PC in `folder` (program/examples/reference.rs)."""
        run = subprocess.run([str(self.place.reference), '--sandbox', str(folder), '--pack', str(self.pack)],
                             input=json.dumps(line) + '\n', capture_output=True, text=True, timeout=60,
                             env=dict(os.environ, TMPDIR=str(self.base)))
        try:
            return json.loads(run.stdout.splitlines()[-1])
        except (IndexError, ValueError):
            raise screen.Broken(f'the engine without a window ended: {run.stderr.strip()[-300:]}') from None

    def against_reference(self, now, shadow):
        folder, picks = shadow
        answer = self.reference(folder, {'install': picks})
        if not (answer.get('ok') or {}).get('ok', False):
            self.report(Fault('install', f'the window installed what the engine refuses: {json.dumps(answer)[:200]}'))
            return
        there = pcs.Files(folder).look()
        if plain(there) != plain(now):
            self.report(Fault('install', 'the game does not hold what the picks say: ' + '; '.join(pcs.differences(plain(there), plain(now)))))

    def install_says(self, now):
        """The Install button is lit where, and only where, there is something to install."""
        main, picks = self.last['main'], settings_of(self.last.get('picks') or {})
        button = main['button']
        if main['state'] != 'ready' or button['label'] not in LIT or self.installed is None or self.may_differ:
            return
        same = picks == self.installed
        if same and not button.get('spent') and not button['inert']:
            self.report(Fault('lit', 'Install is lit though everything picked is in the game'))
        if not same and button.get('spent'):
            other = {key: (self.installed.get(key), picks.get(key)) for key in {*picks, *self.installed} if picks.get(key) != self.installed.get(key)}
            self.report(Fault('lit', f'Install is grey though something else is picked than was installed: {other}'))

    def ended_well(self):
        """Whether the last install the log tells of came to its end."""
        log = self.pc / 'backup' / 'install-log.txt'
        if not log.is_file():
            return False
        last = log.read_text(encoding='utf-8', errors='replace').rsplit('Install started.', 1)
        return len(last) == 2 and 'Install finished. Failed: False' in last[1]

    def finished_unseen(self):
        """An install can end just before the app is gone, seen by nobody: it is judged as any other."""
        now = self.files.look()
        if now == self.expected:
            return False
        if self.running in ('back', 'out'):
            # an undo or a removal: it is whole once nothing of it is left to finish
            if any((self.pc / 'backup').glob('unfinished*.json')):
                return False
            before, self.expected = self.expected, now
            self.installed, self.game_marks = None, None
            if self.running == 'back':
                self.check_undo(now, before)
            else:
                self.found.append(before)
                self.check_removal(before, now)
            self.nothing_lost(before, now)
            self.shadow, self.going = None, None
            self.running = None
            return True
        if not self.shadow or not self.ended_well():
            return False
        before, self.expected = self.expected, now
        self.found.append(before)
        self.check_install(before, now)
        self.nothing_lost(before, now)
        self.shadow, self.going = None, None
        self.running = None
        return True

    def after_cut(self):
        """The app was ended in the middle of an install: the game must be whole, one way or the other."""
        self.settle()
        if self.finished_unseen():
            return self.temp_rules()
        now = self.files.look()
        if self.running in ('back', 'out'):
            # the next start finishes it, unless not a file had moved yet
            if now != self.expected or any((self.pc / 'backup').glob('unfinished*.json')):
                self.report(Fault('cut', 'an undo or removal that was cut off was not finished: ' + '; '.join(pcs.differences(self.expected, now))))
                self.expected, self.may_differ = now, True
            return self.temp_rules()
        # as the interrupted install would have ended
        whole = None
        if self.shadow:
            folder, picks = self.shadow
            self.reference(folder, {'install': picks})
            whole = pcs.Files(folder).look()
        if now != self.expected and (whole is None or plain(now) != plain(whole)):
            self.report(Fault('cut', 'an install that was cut off left the game halfway: ' + '; '.join(pcs.differences(self.expected, now))))
        self.temp_rules()
        self.expected, self.may_differ = now, True
        self.installed, self.game_marks = None, None

    def end(self):
        if self.hand:
            self.hand.close()
        if self.app and self.app.process.poll() is None:
            self.app.process.kill()
            self.app.process.wait(10)
        if self.github:
            self.github.close()


# ---- small words ----

def flat(picks):
    """Every key of the picks by itself, and each of a key that holds several by its own name."""
    out = {}
    for key, value in picks.items():
        if isinstance(value, dict):
            out.update({f'{key}.{name}': one for name, one in value.items()})
        else:
            out[key] = value
    return out


def typed_names(answer):
    """The names the player has given their own mods, by the name the picks know each by."""
    return {key: title for key, (title, source) in (answer.get('names') or {}).items() if source == 'typed'}


def plain(files):
    return {name: sha for name, sha in files.items() if not DATED.search(name)}


def name_of(act):
    """An Action in a few letters: "pick light", "link back"."""
    if isinstance(act, str):
        return act
    kind, rest = next(iter(act.items()))
    if kind == 'flow':
        return name_of(rest)
    if isinstance(rest, dict):
        first = rest.get('id') or rest.get('side') or (next(iter(rest)) if len(rest) == 1 else '')
        return f'{kind} {first}'.strip()
    if kind in ('toggle', 'group', 'part', 'link', 'flip', 'own', 'tune'):
        return f'{kind} {rest}'
    return kind


def short(name):
    """A spot without what is only this PC's: every own mod counts as one."""
    return re.sub(r'(settings-skin-).*?(-name)?$', lambda m: m[1] + '*' + (m[2] or ''), name)


def alike(words):
    return re.sub(r'\d+', '0', words)


def words_of(pieces):
    return ' '.join(str(value.get('label', '') if isinstance(value, dict) else value) for piece in pieces for value in piece.values())


def tips_of(part):
    """Every line a tooltip of this view can say."""
    if isinstance(part, dict):
        lines = []
        for name, inner in part.items():
            if name == 'tip' or name.endswith('_tip'):
                lines += [inner] if isinstance(inner, str) else inner or []
            else:
                lines += tips_of(inner)
        return lines
    return [line for inner in part for line in tips_of(inner)] if isinstance(part, list) else []


def follows(box, boxes):
    """Whether another piece of the same line ends where this one begins."""
    left, top = box['ink'][0], box['ink'][1]
    return any(other is not box and abs(other['ink'][0] + other['ink'][2] - left) < 4 and abs(other['ink'][1] - top) < 4
               for other in boxes)


def shown(spot):
    """The part of a spot that is on the screen."""
    room, clip = spot['room'], spot['clip']
    left, top = max(room[0], clip[0]), max(room[1], clip[1])
    return (left, top, min(room[0] + room[2], clip[0] + clip[2]) - left, min(room[1] + room[3], clip[1] + clip[3]) - top)


def within(room, x, y):
    return room[0] <= x < room[0] + room[2] and room[1] <= y < room[1] + room[3]


def oracle_choices(picks):
    """As `Picks::for_engine`."""
    out = {key: value for key, value in picks.items() if key not in ('fresh', 'now', 'hz', 'dropped', 'touched')}
    if out.get('textures') == -1:
        out['textures'] = 'yours'
    return out


def settings_of(picks):
    """What an install puts into the game, without what is only noted beside it. A mod of the player's own that was
    taken out is on no list any more."""
    out = {key: value for key, value in oracle_choices(picks).items() if key not in ('clean', 'cw', 'ch')}
    out['skins'] = sorted(name for name, on in (picks.get('skins') or {}).items() if on)
    # the same picture size has several names: as it is in the game, by its numbers, typed
    size = {'keep': picks.get('now') or '', 'custom': f'{picks.get("cw")}x{picks.get("ch")}'}
    out['res'] = size.get(picks.get('res'), str(picks.get('res'))).replace('\u00d7', 'x')
    return out


def code_part(picks):
    """What a setup code carries: the settings and the pack's mods. Not what belongs to the player or the PC: their
    own mods, the resolution, the processor type and the keybind (setup-code/src/lib.rs, OWN)."""
    out = {key: value for key, value in oracle_choices(picks).items()
           if key not in ('skins', 'own', 'clean', 'res', 'cw', 'ch', 'cpu', 'bind')}
    # Project Sol's snow stays on the ground, whatever was picked: the code carries what the game gets
    if out.get('light') == 'sol' and out.get('snow') == 'off':
        out['snow'] = 'ground'
    return out


# ---- random steps ----

TEXTS = ['0', '9', '2.4', '1.6', '3', '2,5', '2.357', '99999', '-1', 'abc', '1280', '960', '25', '30', '50', '100', '105', '7500',
         '7550', '3500', '4400', '4500', '12000', '12100', '0.5', '0.7', '0.75', '1', '2', '120', '2500', '10000', '1e9', '1e3', '6000x',
         'My mod', 'a very long name that goes on and on and never ends', ' ', '', '<b>', '%s', '16385', '479']
CLIPS = ['no setup code at all', '', 'DLP2:AAAA', '\u0444\u043e\u043d ' * 200, '{"fov": 9}', '\x00\x01', 'DLP1' + 'A' * 140]
KEYS = ['Tab'] * 8 + ['shift+Tab'] * 3 + ['Return', 'space'] * 4 + ['Escape'] * 3 + ['Left', 'Right', 'Up', 'Down'] * 2 + \
    ['Home', 'End', 'Prior', 'Next', 'ctrl+v', 'ctrl+a', 'ctrl+c', 'ctrl+x', 'ctrl+z', 'BackSpace', 'Delete', 'F5'] + list('0123456789.')


def choose(play, rng):
    """The next step, from what is on the screen now. What was pressed seldom so far is pressed sooner."""
    spots = [spot['name'] for spot in play.last['spots'] if shown(spot)[2] > 2 and shown(spot)[3] > 2]
    state = play.last['main']['state']

    def one(names):
        weights = []
        for name in names:
            weight = 1 / (1 + play.seen[f'click {short(name)}']) ** 1.5
            if name == 'go':
                weight = 0.6 if state in ('ready', 'failed') else 1
            if name.startswith('title-'):
                weight = min(weight, 0.05)
            weights.append(weight)
        return rng.choices(names, weights)[0]

    focus = play.last.get('focus') or ''
    if state == 'installing' and rng.random() < 0.5:
        return rng.choice([['click', 'go', 0.5, 0.5, rng.randint(1, 4), 30], ['kill'], ['wait', 50], ['key', 'Escape'], ['settle'],
                           ['click', one(spots)], ['at', rng.random(), rng.random()], ['drag', None, 0.5, 0.02, 60, 30]])
    if state == 'ask' and rng.random() < 0.6:
        return rng.choice([['wait', 1100], ['click', 'go'], ['click', one(spots)], ['key', 'Escape'], ['settle']])
    if (focus.endswith(('-box', '-name')) or 'size' in focus) and rng.random() < 0.6:
        return rng.choice([['type', rng.choice(TEXTS)], ['key', 'ctrl+a'], ['key', 'Return'], ['key', 'Escape'], ['key', 'ctrl+v']])
    sliders = [name for name in spots if 'slide' in name]
    drawers = [id_ for id_ in DRAWERS if id_ == 'fov' or id_ in play.rows]
    roll = rng.random()
    spread = lambda: round(rng.uniform(0.02, 0.98), 3)
    for share, step in (
            (0.42, lambda: ['click', one(spots)] if rng.random() < 0.6 else ['click', one(spots), spread(), spread()]),
            (0.06, lambda: ['click', one(spots), spread(), spread(), rng.randint(2, 7), rng.choice([1, 10, 40, 120, 300])]),
            (0.04, lambda: ['at', spread(), spread(), rng.choice([1, 1, 2, 3])]),
            (0.05, lambda: ['drag', rng.choice(sliders or spots), spread(), 0.5, rng.randint(-300, 300), rng.randint(-40, 40)]),
            (0.03, lambda: ['drag', None, spread(), 0.03, rng.randint(-150, 150), rng.randint(-100, 100)]),
            (0.02, lambda: ['drag', None, spread(), spread(), rng.randint(-200, 200), rng.randint(-200, 200)]),
            (0.03, lambda: ['wheel', spread(), spread(), rng.choice([-20, -5, -1, 1, 5, 20])]),
            (0.07, lambda: ['key', rng.choice(KEYS), rng.choice([1, 1, 2, 4])]),
            (0.01, lambda: ['type', rng.choice(TEXTS)]),
            (0.02, lambda: ['hover', one(spots)]),
            (0.01, lambda: ['hold', one(spots), 300]),
            (0.01, lambda: ['clip', rng.choice(CLIPS)]),
            (0.02, lambda: ['clock', rng.choice(['stopped', 'running'])]),
            (0.02, lambda: ['adv', rng.choice([0, 16, 60, 150, 400, 5000])]),
            (0.04, lambda: ['settle']),
            (0.035, lambda: ['typed', rng.choice(drawers), rng.choice(TEXTS)]),
            (0.025, lambda: ['slide', rng.choice(drawers), rng.choice([-0.5, 1.5, round(rng.random(), 3)])]),
            (0.015, lambda: ['drawer', rng.choice(drawers)]),
            (0.006, lambda: ['roundtrip']),
            (0.004, lambda: ['cut_back', rng.choice(['back', 'out']), rng.choice([0, 3, 8, 15, 30, 60, 120])]),
            (0.004, lambda: ['kill']),
            (0.005, lambda: ['close']),
            (0.006, lambda: ['game', rng.random() < 0.4]),
            (0.004, lambda: ['foreign', rng.choice(list(pcs.OWN))]),
            (0.003, lambda: ['patch'])):
        if roll < share:
            return step()
        roll -= share
    return ['click', one(spots), 0.5, 0.5, 1, 20, rng.choice([2, 3])]


def random_plan(seed):
    rng = random.Random(seed)
    plan = {'seed': seed, 'kind': rng.choice(pcs.KINDS + ('none',)), 'scale': rng.choice(['1', '1', '1', '1.25', '1.25', '1.5', '2']),
            'screen': rng.choices(list(SCREENS), [0.65, 0.2, 0.15])[0], 'server': rng.random() < 0.15,
            'later': rng.random() < 0.65, 'steps': []}
    if rng.random() < 0.15:
        plan['lang'] = 'ru'
    return plan


def run(place, plan, seconds=None, count=None, known=(), only=None):
    """Plays a plan's steps, then random ones for as long as asked. Gives the play and the faults that are not
    known. `only`: ends as soon as a fault of this rule is there."""
    play = Play(place, plan)
    rng = random.Random(plan.get('seed', 0))
    end = time.time() + (seconds or 0)
    fresh = lambda: [fault for fault, _ in play.faults if not is_known(fault, known) and (only is None or fault.rule == only)]
    try:
        play.begin()
        for step in plan['steps']:
            play.step(step)
            if only and fresh():
                break
        n = 0
        while (seconds or count) and not fresh() and (count is None or n < count) and (seconds is None or time.time() < end):
            n += 1
            play.step(choose(play, rng))
        if not fresh() and not play.over:
            play.whole_look()
            play.crashed()
    except Fault as fault:
        play.report(fault)
    except Gone as gone:
        play.report(Fault('ended', str(gone)))
    finally:
        play.end()
    return play, fresh()


def is_known(fault, known):
    return any(rule == fault.rule and re.search(words, fault.words) for rule, words in known)
