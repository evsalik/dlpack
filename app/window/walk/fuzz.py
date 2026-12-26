#!/usr/bin/env python3
"""Presses, drags, turns the wheel and types at random in the real window, on made-up PCs, and holds after every
step what must always be true: see README.md, "The random one". With the same number it does the same again.

    python3 -I app/window/walk/fuzz.py                      build, the short run: the written cases, then random
    python3 -I app/window/walk/fuzz.py --long               for a release: every control on every PC, more random
    python3 -I app/window/walk/fuzz.py --seed 4711          one random run again
    python3 -I app/window/walk/fuzz.py --replay fault.json  the steps of a fault again

Ends with 0: all good. 1: a rule is broken; every fault with its number and the fewest steps that repeat it.
2: it could not be done.
"""
import argparse
import collections
import concurrent.futures
import importlib.util
import json
import os
import random
import re
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path


# the repository stays as it is
sys.dont_write_bytecode = True


def beside(name):
    """A file of this folder: with -I Python doesn't look here by itself."""
    if name not in sys.modules:
        spec = importlib.util.spec_from_file_location(name, Path(__file__).resolve().parent / f'{name}.py')
        sys.modules[name] = module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
    return sys.modules[name]


walk, hand, pcs, cases = beside('walk'), beside('hand'), beside('pcs'), beside('cases')
BASE = Path('/tmp/dlpack-fuzz')
SCREEN = (1400, 1300)
# the window is made for screens from 768 px on
LOW = (1366, 768)
TITLE = 36
# parts of the title bar that are buttons: the window is not pulled by them
BUTTONS = ('title-check', 'title-minimise', 'title-close')
BUSY = ('installing', 'getting')
# lines of the program's log that are a fault wherever they come from
CRASHED = re.compile(r'panicked at|The app crashed|RUST_BACKTRACE|already (mutably )?borrowed|overflow')
# words that show that something behind them was empty
ODD = re.compile(r'^[.,;:)]|\bNaN\b|\bundefined\b|\bnull\b|\{\}|\(\)| ,| \.(\s|$)|\.\.(?!\.)(?<!\.\.\.)')
# notes an install writes that hold the time and the place
DATED = re.compile(r'deadlockpack_\w+\.json$')


def tips_of(part):
    """Every line a tooltip of this view can say."""
    if isinstance(part, dict):
        return [line for name, inner in part.items() for line in (inner if name == 'tip' else tips_of(inner)) or ()]
    return [line for inner in part for line in tips_of(inner)] if isinstance(part, list) else []


class Fault(Exception):
    """A rule is broken. `rule`: its short name, by which a shorter run counts as the same fault."""

    def __init__(self, rule, words):
        super().__init__(f'{rule}: {words}')
        self.rule, self.words = rule, words


class App(walk.App):
    """The practice program, with what it says without being asked kept too."""

    def __init__(self, exe, screen, pc, pack, scale, log, tmp, env):
        tmp.mkdir(parents=True, exist_ok=True)
        environment = dict(os.environ, DISPLAY=screen.name, GPUI_X11_SCALE_FACTOR=scale, TMPDIR=str(tmp), LANG='C.UTF-8',
                           TZ='UTC',
                           # several programs draw side by side, each with one core
                           LP_NUM_THREADS='1',
                           # the big download of Project Sol goes straight to GitHub: not from here
                           HTTPS_PROXY='http://127.0.0.1:9', https_proxy='http://127.0.0.1:9', NO_PROXY='127.0.0.1', no_proxy='127.0.0.1', **env)
        environment.pop('WAYLAND_DISPLAY', None)
        self.news, self.over = collections.deque(), False
        self.log = open(log, 'ab')
        self.process = subprocess.Popen([str(exe), '--sandbox', str(pc), *(['--pack', str(pack)] if pack else []), '--test'],
                                        env=environment, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log)
        self.answers = walk.queue.Queue()
        walk.threading.Thread(target=self.read, daemon=True).start()

    def read(self):
        for line in self.process.stdout:
            try:
                answer = json.loads(line)
            except ValueError:
                # the program was ended in the middle of a line
                break
            self.news.append(answer)
            if answer.get('re') is not None:
                self.answers.put(answer)
        self.over = True
        self.answers.put(None)


    def gone(self):
        """The program has ended: nothing of it is kept."""
        self.log.close()
        try:
            self.process.stdin.close()
        except BrokenPipeError:
            pass


# ---- one run ----

class Play:
    """One window on one PC, and what is known of both. `plan`: kind, scale, screen, server, seed, steps."""

    def __init__(self, place, plan):
        self.place, self.plan = place, plan
        self.base = place.base / 'run'
        shutil.rmtree(self.base, ignore_errors=True)
        self.base.mkdir(parents=True)
        self.pc = self.base / 'pc'
        self.log = self.base / 'log.txt'
        self.log.touch()
        self.read_to = 0
        self.app, self.hand = None, None
        self.done, self.faults = [], []
        self.seen = collections.Counter()
        self.last, self.stopped = None, False
        self.steam_checked = False
        # what the files must be, what each install or removal found, and what the last one was given
        self.expected, self.found, self.installed = None, [], None
        self.shadow, self.going = None, None
        self.asked = 'back'
        self.states = []
        self.net_was_good = True
        self.runs = self.base / 'deadlock-runs'
        self.github = None
        # the state the last whole look saw
        self.calm_state = None
        self.may_differ = False
        # the new version of the app has taken over: this one is at its end
        self.over, self.new_app = False, None

    # -- setting up --

    def begin(self):
        plan, place = self.plan, self.place
        pcs.make_pc(place.repo, place.pack, self.pc, plan['kind'])
        cache = self.pc / 'sol-cache'
        cache.mkdir()
        if plan.get('sol', True):
            for zipped in place.pack.parent.glob('*.zip'):
                shutil.copy(zipped, cache)
        before = None
        if plan['kind'] in ('had', 'older'):
            # the PC as its player left it: what is theirs, and what an undo of this install gives back
            before = pcs.Files(self.pc).look()
            self.headless(self.pc, None, place.older if plan['kind'] == 'older' else place.pack)
        self.github = pcs.GitHub()
        self.github.offer_app('0.0.1', None)
        self.github.mood = plan.get('mood', 'good')
        self.spoiled = False
        self.net_was_good = self.github.mood == 'good' and plan.get('sol', True)
        self.exe = place.exe
        if plan.get('own_exe'):
            # a new version of the app is put in the place of this file
            self.exe = self.base / 'DeadlockPack'
            shutil.copy(place.exe, self.exe)
        if plan.get('server'):
            self.github.offer_pack(place.pack, '9.9.9', 9)
        self.files = pcs.Files(self.pc)
        self.first = self.expected = self.files.look()
        # what is the player's own, by its contents
        self.own = set((before or self.first).values()) - self.place.pack_files
        if before:
            self.found.append(before)
        self.start()

    def start(self):
        plan = self.plan
        self.app = App(self.exe, self.app_screen, self.pc,
                       None if plan.get('server') else self.place.pack, plan['scale'], self.log, self.base / 'tmp',
                       {'DLP_GAME_RUNNING': str(self.runs), 'DLP_UPDATE_SERVER': self.github.address,
                        'DLP_START_MENU': str(self.base)})
        self.stopped, self.last = False, None
        self.send('painted')
        self.hand = self.hand or hand.Hand(self.app_screen.name)
        self.hand.find()
        if self.hand.held:
            self.hand.rest()
        self.keep_on_screen()
        self.look()

    def keep_on_screen(self):
        """Windows moves a window up when it grows past the edge of the screen, here nobody does: it starts at the
        top, and comes back there when it was pulled over the edge."""
        left, top, wide, tall = self.hand.geometry(self.hand.window)
        size = self.app_screen.size
        if top or left < 0 or left + wide > size[0]:
            self.hand.place((size[0] - wide) // 2, 0)
            for _ in range(20):
                if self.send('painted')['window']['y'] == 0:
                    break

    @property
    def says(self):
        return f'{self.plan["name"]}: ' if 'name' in self.plan else ''

    @property
    def app_screen(self):
        return self.place.screens['low' if self.plan.get('screen') == 'low' else 'high']

    def headless(self, pc, picks, pack):
        """The install of the same picks by the program without a window, on this PC. None: as the app offers it."""
        lines = [{'cmd': 'setup'}] if picks is None else [{'cmd': 'install', 'choices': picks}]
        run = subprocess.Popen([str(self.place.engine), '--sandbox', str(pc), '--pack', str(pack)], text=True,
                               stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                               env=dict(os.environ, TMPDIR=str(self.base)))
        try:
            answer = None
            for line in lines:
                answer = self.ask(run, line)
            if picks is None:
                answer = self.ask(run, {'cmd': 'install', 'choices': for_engine(answer['ok']['choices'])})
            return answer
        finally:
            run.stdin.close()
            run.wait(20)

    @staticmethod
    def ask(run, line):
        run.stdin.write(json.dumps(line) + '\n')
        run.stdin.flush()
        for said in run.stdout:
            said = json.loads(said)
            if 'step' not in said:
                return said
        raise walk.Broken('the engine without a window ended')

    # -- talking --

    def send(self, word):
        try:
            answer = self.app.send(word)
        except walk.Broken as why:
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
            state = (one.get('main') or {}).get('state')
            if state and (not self.states or self.states[-1] != state):
                self.states.append(state)
                self.seen[f'state {state}'] += 1
            for act in one.get('acts', ()):
                self.acted(act, one)
            for ask in one.get('asks') or ():
                self.answer_ask(ask)
        return answer

    def stacks(self):
        """Where every thread of a program that hangs stands, into its log."""
        if shutil.which('gdb'):
            with open(self.log, 'ab') as log:
                subprocess.run(['gdb', '-p', str(self.app.process.pid), '-batch', '-ex', 'thread apply all bt 25'], stdout=log,
                               stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL, timeout=60)

    def acted(self, act, answer):
        self.acts.append(act)
        self.seen[f'act {name_of(act)}'] += 1
        link = act.get('flow', {}) if isinstance(act, dict) else {}
        link = link.get('link') if isinstance(link, dict) else None
        if link in ('back', 'out', 'tidy'):
            self.asked = link

    def answer_ask(self, ask):
        name = ask if isinstance(ask, str) else next(iter(ask))
        self.seen[f'ask {name}'] += 1
        if name.lower() == 'pickfolder':
            self.folder_wanted = True

    def look(self):
        self.last = self.send('spots')
        if self.hand:
            self.hand.listen()
        for spot in self.last['spots']:
            self.seen[f'spot {short(spot["name"])}'] += 1
        self.seen[f'panel {self.last.get("open")}'] += 1
        return self.last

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
        if self.op_may_start(kind, rest) or (kind in ('kill', 'close') and self.last['main']['state'] not in BUSY):
            # so that what the last one did is looked at before the next begins
            self.whole_look()
            before = self.last
            if before['main']['state'] != 'ask' and before['main']['button']['label'] in ('Install', 'Try again') and before.get('picks'):
                self.keep_shadow()
        self.done.append(step)
        try:
            did = getattr(self, f'do_{kind}')(*rest)
            if did is False:
                if strict:
                    raise Fault('case', self.says + f'there is nothing to do {json.dumps(step)} on')
                self.done.pop()
                return False
            if kind in ('click', 'at', 'key', 'drag', 'hold') and self.target(kind, rest, before) == 'title-close':
                # the window closes a moment later, once what is picked is kept
                self.send({'wait': 1300})
            if not self.over:
                self.look()
                if self.folder_wanted:
                    self.app.send({'picked': self.pick_folder()})
                    self.look()
        except Gone:
            self.ended(kind, rest, before)
        self.crashed()
        if self.over:
            return True
        self.cheap_rules(kind, rest, before)
        return True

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
        on = [s['name'] for s in self.last['spots'] if within(shown(s), (x - was['x']) / scale, inside)]
        self.hand.go(x, y)
        self.send('painted')
        self.hand.press()
        self.send('painted')
        for n in range(1, moves + 1):
            self.hand.go(x + dx * scale * n / moves, y + dy * scale * n / moves)
            self.send('painted')
            self.hand.listen()
        self.hand.let_go()
        now = self.send('painted')['window']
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
            if any(name_of(act) not in ('touched', 'renameLeft', 'fovTyped', 'sizeDone') for act in self.acts):
                raise Fault('drag', f'pulling the title bar also did {self.acts}')
        if self.hand.moves > moved:
            self.keep_on_screen()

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

    def do_clip(self, text):
        run = subprocess.run(['xclip', '-selection', 'clipboard', '-in', '-loops', '0'], input=text.encode(), timeout=5,
                             env=dict(os.environ, DISPLAY=self.app_screen.name), stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
        if run.returncode:
            raise walk.Broken('xclip did not take the text')

    def do_clock(self, pace):
        self.stopped = pace == 'stopped'
        self.send({'clock': pace})

    def do_adv(self, ms):
        if self.stopped:
            self.send({'adv': ms})
        else:
            self.send({'wait': min(ms, 300)})

    def do_wait(self, ms):
        self.send({'wait': ms})

    def do_settle(self):
        self.whole_look()

    def do_game(self, runs):
        self.runs.touch() if runs else self.runs.unlink(missing_ok=True)
        time.sleep(0.05)

    def do_net(self, mood):
        self.github.mood = mood
        self.net_was_good = self.net_was_good and mood == 'good'

    def do_offer(self, what):
        """GitHub has something new: a pack, an app, or an app that does not start."""
        if what == 'pack':
            self.github.offer_pack(self.place.newer, '9.9.10', 10)
            # the program without a window would have to know which of the two is in use
            self.may_differ = True
        else:
            program = '#!/bin/sh\n' + ('exit 1\n' if 'broken' in what else f"""touch "{self.base / 'new-app-ran'}"
while [ $# -gt 0 ]; do [ "$1" = --drawn ] && printf 9.9.9 >"$2"; shift; done
sleep 2
""")
            self.github.offer_app('9.9.9', program.encode())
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
        self.app.process.send_signal(signal.SIGKILL)
        self.app.process.wait(10)
        self.app.gone()
        self.states = []
        self.start_again()
        if busy:
            self.after_cut()

    def do_close(self):
        """The X of the window as Windows sends it, then the next start."""
        self.app.process.stdin.write(b'"close"\n')
        self.app.process.stdin.flush()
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
        self.states = []
        self.start_again()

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
        self.changed_outside(path)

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
        self.changed_outside(citadel / 'gameinfo.gi')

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
            full = next((row['name'] for row in self.send('view')['view']['rows']['rows']
                         if name == f'settings-skin-{row["key"].get("skin")}-name'), None)
            on_row = [b for b in self.last['boxes'] if room and within(room, b['ink'][0] + 1, b['ink'][1] + b['ink'][3] / 2)]
            foot = ''.join(b['words'] for b in self.last['boxes'] if b['room'][1] > room[1] + room[3])
            cut = not any(b['words'] == full and b['ink'][2] <= b['room'][2] + 0.6 for b in on_row)
            bare = lambda words: re.sub(r'\s', '', words)
            if full and cut and bare(full) not in bare(foot):
                self.report(Fault('name', f'"{full}" is cut on its row and stands nowhere whole'))

    def do_reveal(self, name):
        self.settle()
        return self.reveal(name)

    def do_crawl(self, *route):
        """Every control of the screen this leads to: each must do something when it is pressed, and Tab must come
        by all of them."""
        def there():
            for name in route:
                self.settle()
                if not self.reveal(name) or self.do_click(name) is False:
                    return False
            self.settle()
            return True

        if not there():
            return False
        open_, names = self.last['open'], [s['name'] for s in self.last['spots'] if not s['name'].startswith(('title-', 'tabs', 'frame-panel')) and s['name'] != 'go']
        self.tab_through()
        # of ninety mods of the player's own a few stand for all
        like = collections.defaultdict(list)
        for name in names:
            like[short(name)].append(name)
        names = [name for name in names if name in like[short(name)][:3] + like[short(name)][-1:]]
        for name in names:
            if self.last['open'] != open_ and not there():
                break
            if not self.reveal(name):
                continue
            self.settle()
            before = self.send('view')['view'], self.last.get('focus')
            self.acts = []
            for _ in range(2):
                if not self.spot(name):
                    break
                self.do_click(name)
                self.whole_look()
            after = self.send('view')['view'], self.last.get('focus')
            picked = re.search(r'-pick#(\d+)$', name)
            if not [a for a in self.acts if a != {'flow': 'touched'}] and before == after and not picked:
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
            view = self.send('view')['view']
            is_ = {'open': lambda: self.last['open'],
                   'changes': lambda: sum(len([t for t in tab['tip'] if not t.startswith('New')]) for tab in view['tabs']),
                   'said': lambda: int((re.search(r'(\d+) change', json.dumps(view['main']['sub'])) or [0, 0])[1]),
                   'button': lambda: view['main']['button']['label'],
                   'heading': lambda: view['main']['heading'],
                   'focus': lambda: self.last.get('focus')}[what]()
        if is_ != wanted:
            raise Fault('case', self.says + f'{what} is {is_!r}, wanted {wanted!r}')

    def changed_outside(self, path):
        """The files changed by another hand: what an undo gives back is that file's affair, not a rule of here."""
        self.may_differ = True
        self.expected = self.files.look()

    def start_again(self):
        self.app, self.restarted = None, True
        self.start()
        self.calm_state = None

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
        return before.get('focus') if kind == 'key' else None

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
        meant = target == 'title-close' or (target == 'go' and label == 'Close') or 'link restart' in asked or \
            (kind == 'key' and rest[0] in ('Return', 'space')) or (kind == 'type' and ' ' in rest[0] and label == 'Close')
        if not meant:
            raise Fault('closed', f'{kind} on "{target}" closed the app; its button said "{label}" when the pressing began')
        self.seen['closed by the player'] += 1
        self.start_again()

    def cheap_rules(self, kind, rest, before):
        now = self.last
        window = now['window']
        wide, tall = window['design']
        if abs(window['width'] - round(560 * window['scale'])) > 2:
            raise Fault('window', f'the window is {window["width"]} wide at scale {window["scale"]}')
        if window['height'] > self.app_screen.size[1]:
            raise Fault('window', f'the window is {window["height"]} high on a screen of {self.app_screen.size[1]}')
        if before and kind not in ('drag', 'kill', 'close') and (window['x'], window['y']) != \
                (before['window']['x'], before['window']['y']) and not self.restarted:
            raise Fault('window', f'the window moved by itself at {kind}')
        picks = now.get('picks') or {}
        fov = picks.get('fov')
        if fov is not None and not 1.6 <= fov <= 3:
            raise Fault('limits', f'the field of view stands at {fov}')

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
        """Everything at rest, then all rules: the words on the screen, the counts, the files."""
        self.settle()
        main = self.last['main']
        state = main['state']
        self.text_rules()
        self.count_rules()
        self.file_rules()
        self.calm_state = state

    def text_rules(self):
        answer = self.last
        picture = self.app_screen.picture(answer['window'])
        faults = walk.rules(answer['boxes'], answer['window'], picture, scrolls=answer['open'] is not None)
        # a row whose switch is off is dim on purpose, and so is a button that can't be pressed
        dim = ''
        if any(fault.startswith('contrast') for fault in faults):
            view = self.send('view')['view']
            dim = json.dumps([row for row in (view.get('rows') or {}).get('rows', ()) if row['waits']]
                             + [view['main']['button'] if view['main']['button']['inert'] else ''], ensure_ascii=False)
        for box in answer['boxes']:
            if ODD.search(box['words']):
                self.report(Fault('words', f'on "{answer["open"] or answer["main"]["state"]}": "{box["words"][:80]}"'))
        tips = tips_of(self.send('view')['view']) if faults else []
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
            self.report(Fault(f'text-{rule}', f'on "{answer["open"] or answer["main"]["state"]}": {words}'))
        if 'could not be read' in answer['main']['heading']:
            self.report(Fault('unreadable', answer['main']['heading']))

    def count_rules(self):
        view = self.send('view')
        view, main = view['view'], view['main']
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
        extra = [mod['name'] for mod in self.place.manifest['mods']
                 if mod.get('recommended') is False and not mod.get('group') and picked.get(mod['name'])]
        if len(extra) > said:
            self.report(Fault('count', f'{extra} are on though not recommended, and the heading says {said} changes'))
        rows = view.get('rows')
        if rows and rows['panel'] in ('mods',):
            marked = [row['name'] for row in rows['rows'] if any(note['kind'] == 'recommended' for note in row['notes'])]
            # a mod with choices has a row that says its choice, "Outline width: Off"
            # an optional mod that is on is a change, and its row carries no mark: the recommended setup does not have it
            optional = [f'{mod["name"]} on' for mod in self.place.manifest['mods']
                        if mod.get('recommended') is False and not mod.get('default') and not mod.get('group')]
            if len(marked) != len([line for line in tips['mods'] if ': ' not in line and line not in optional]):
                self.report(Fault('count', f'{len(marked)} mods are marked ({marked}), the tab tells of {tips["mods"]}'))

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
        elif end == 'went' and self.asked == 'back':
            self.check_undo(now)
        elif end == 'went' and self.asked == 'out':
            self.found.append(before)
            self.check_removal(before, now)
        self.nothing_lost(before, now)
        self.shadow = None
        self.install_says(now)

    def nothing_lost(self, before, now):
        """No file of the player's own is ever gone: it is in the game or in the backup."""
        kept = set(now.values()) | set(self.files.look('backup').values())
        for name, sha in before.items():
            if sha not in kept and sha in self.own:
                self.report(Fault('lost', f'{name} is neither in the game nor in the backup'))

    def check_undo(self, now):
        if self.may_differ:
            return
        while self.found:
            was = self.found.pop()
            if was == now:
                return
            if was != self.expected and self.found and self.found[-1] == now:
                continue
            self.report(Fault('undo', 'after the undo it is not as before: ' + '; '.join(pcs.differences(was, now))))
            return

    def check_removal(self, before, now):
        if self.may_differ:
            return
        left = [name for name, sha in now.items() if sha in self.place.pack_files and self.first.get(name) != sha]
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
        addons = {sha for name, sha in now.items() if '/addons/' in name}
        for mod in self.place.manifest['mods']:
            sha = self.place.shas.get(mod['file'])
            # a mod with choices of its own comes in one of several files: the program without a window says which
            if not sha or mod['name'] not in (picks.get('mods') or {}) or any('ariants' in key for key in mod):
                continue
            if picks['mods'][mod['name']] != (sha in addons):
                there = 'is not in the game though it is on' if picks['mods'][mod['name']] else 'is in the game though it is off'
                self.report(Fault('install', f'{mod["name"]} {there}'))
        if self.shadow and not self.may_differ:
            self.against_reference(now, self.shadow)

    def keep_shadow(self):
        """A second copy of the game as it is before an install, for the program without a window."""
        shadow = self.base / 'shadow'
        shutil.rmtree(shadow, ignore_errors=True)
        shadow.mkdir()
        for name in ('game', 'steam', 'sol-cache', '.oracle-sandbox'):
            if (self.pc / name).is_dir():
                shutil.copytree(self.pc / name, shadow / name)
            elif (self.pc / name).exists():
                shutil.copy(self.pc / name, shadow / name)
        self.shadow, self.going = (shadow, for_engine(self.last['picks'])), self.last['picks']

    def against_reference(self, now, shadow):
        folder, picks = shadow
        answer = self.headless(folder, picks, self.place.pack)
        if not (answer.get('ok') or {}).get('ok', True) or 'error' in answer:
            self.report(Fault('install', f'the window installed what the engine refuses: {json.dumps(answer)[:200]}'))
            return
        there = pcs.Files(folder).look()
        plain = lambda files: {name: sha for name, sha in files.items() if not DATED.search(name)}
        if plain(there) != plain(now):
            self.report(Fault('install', 'the game does not hold what the picks say: ' + '; '.join(pcs.differences(plain(there), plain(now)))))

    def install_says(self, now):
        """The Install button is lit where, and only where, there is something to install."""
        main, picks = self.last['main'], settings_of(self.last.get('picks') or {})
        button = main['button']
        if main['state'] != 'ready' or button['label'] != 'Install' or self.installed is None or self.may_differ:
            return
        same = picks == self.installed
        if same and not button.get('spent') and not button['inert']:
            self.report(Fault('lit', 'Install is lit though everything picked is in the game'))
        if not same and button.get('spent'):
            other = {key: (self.installed.get(key), picks.get(key)) for key in {*picks, *self.installed} if picks.get(key) != self.installed.get(key)}
            self.report(Fault('lit', f'Install is grey though something else is picked than was installed: {other}'))

    def after_cut(self):
        """The app was ended in the middle of an install: the game must be whole, one way or the other."""
        self.settle()
        now = self.files.look()
        # as the interrupted install would have ended
        whole = None
        if self.shadow:
            folder, picks = self.shadow
            self.headless(folder, picks, self.place.pack)
            whole = pcs.Files(folder).look()
        plain = lambda files: {name: sha for name, sha in files.items() if not DATED.search(name)}
        if now != self.expected and (whole is None or plain(now) != plain(whole)):
            self.report(Fault('cut', 'an install that was cut off left the game halfway: ' + '; '.join(pcs.differences(self.expected, now))))
        self.expected, self.may_differ = now, True
        self.installed = None

    def end(self):
        if self.hand:
            self.hand.close()
        if self.app:
            self.app.close()
            if self.app.process.poll() is None:
                self.app.process.kill()
            self.app.process.wait(10)
        if self.github:
            self.github.close()


class Gone(Exception):
    """The program is not there any more."""


# ---- small words ----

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
    if kind in ('toggle', 'group', 'part', 'link', 'flip', 'own'):
        return f'{kind} {rest}'
    return kind


def short(name):
    """A spot without what is only this PC's: every own mod counts as one."""
    name = re.sub(r'(settings-skin-).*?(-name)?$', lambda m: m[1] + '*' + (m[2] or ''), name)
    return name


def alike(words):
    return re.sub(r'\d+', '0', words)


def words_of(pieces):
    return ' '.join(str(value.get('label', '') if isinstance(value, dict) else value) for piece in pieces for value in piece.values())


def shown(spot):
    """The part of a spot that is on the screen."""
    room, clip = spot['room'], spot['clip']
    left, top = max(room[0], clip[0]), max(room[1], clip[1])
    return (left, top, min(room[0] + room[2], clip[0] + clip[2]) - left, min(room[1] + room[3], clip[1] + clip[3]) - top)


def within(room, x, y):
    return room[0] <= x < room[0] + room[2] and room[1] <= y < room[1] + room[3]


def for_engine(picks):
    """As `Picks::for_engine`."""
    out = {key: value for key, value in picks.items() if key not in ('fresh', 'now', 'hz', 'dropped', 'touched')}
    if out.get('textures') == -1:
        out['textures'] = 'yours'
    return out


def settings_of(picks):
    """What an install puts into the game, without what is only noted beside it. A mod of the player's own that was
    taken out is on no list any more."""
    out = {key: value for key, value in for_engine(picks).items() if key not in ('clean', 'cw', 'ch')}
    out['skins'] = sorted(name for name, on in (picks.get('skins') or {}).items() if on)
    # the same picture size has several names: as it is in the game, by its numbers, typed
    size = {'keep': picks.get('now') or '', 'custom': f'{picks.get("cw")}x{picks.get("ch")}'}
    out['res'] = size.get(picks.get('res'), str(picks.get('res'))).replace('\u00d7', 'x')
    return out


# ---- the place all runs of one worker share ----

class Place:
    """One worker's corner: its screens, and the pack and the programs all use."""

    def __init__(self, number, shared):
        self.base = BASE / f'w{number}'
        self.base.mkdir(parents=True)
        self.__dict__.update(shared)
        self.screens = {name: walk.Screen(name, size, self.base) for name, size in (('high', SCREEN), ('low', LOW))}

    def close(self):
        for screen in self.screens.values():
            screen.close()


def shared(exe, engine):
    folder = BASE / 'pack'
    folder.mkdir(parents=True)
    pack = pcs.make_pack(walk.REPO, folder)
    # an older one: some mods not in it yet, some with other contents
    older = BASE / 'older' / 'pack'
    shutil.copytree(pack, older)
    manifest = json.loads((older / 'manifest.json').read_text())
    manifest['version'] = '9.0.0'
    for mod in manifest['mods'][:3]:
        path = older / 'addons' / mod['file']
        if path.exists():
            path.write_bytes(path.read_bytes() + b'older')
    (older / 'manifest.json').write_text(json.dumps(manifest))
    newer = BASE / 'newer' / 'pack'
    shutil.copytree(pack, newer)
    manifest = json.loads((newer / 'manifest.json').read_text())
    manifest['version'] = '9.9.10'
    changed = next(mod for mod in manifest['mods'] if mod['name'] == 'Kill sounds')
    changed['version'] += 1
    changed['changes'].insert(0, {'version': changed['version'], 'lines': ['Another sound for the tests.']})
    path = newer / 'addons' / changed['file']
    path.write_bytes(path.read_bytes() + b'newer')
    (newer / 'manifest.json').write_text(json.dumps(manifest))
    (newer / 'CHANGELOG.txt').write_text('9.9.10 (2 Jan)\n- Another sound for the tests.\n\n' + (pack / 'CHANGELOG.txt').read_text())
    shas = {p.name: pcs.sha(p.read_bytes()) for p in (pack / 'addons').rglob('*') if p.is_file()}
    return {'exe': exe, 'engine': engine, 'repo': walk.REPO, 'pack': pack, 'older': older, 'newer': newer, 'shas': shas,
            'pack_files': {pcs.sha(p.read_bytes()) for p in pack.rglob('*') if p.is_file()},
            'manifest': json.loads((pack / 'manifest.json').read_text())}


# ---- random steps ----

TEXTS = ['0', '9', '2.4', '1.6', '3', '99999', '-1', 'abc', '1280', '960', 'My mod', 'a very long name that goes on and on and never ends',
         ' ', '', '2,5', '1e9', '<b>', '%s', '16385', '479']
CLIPS = ['no setup code at all', '', 'DLP2:AAAA', '\u0444\u043e\u043d ' * 200, '{"fov": 9}', '\x00\x01']
KEYS = ['Tab'] * 8 + ['shift+Tab'] * 3 + ['Return', 'space'] * 4 + ['Escape'] * 3 + ['Left', 'Right', 'Up', 'Down'] * 2 + \
    ['Home', 'End', 'Prior', 'Next', 'ctrl+v', 'ctrl+a', 'ctrl+c', 'ctrl+x', 'ctrl+z', 'BackSpace', 'Delete', 'F5']


def choose(play, rng):
    """The next step, from what is on the screen now. What was pressed seldom so far is pressed sooner."""
    spots = [spot['name'] for spot in play.last['spots'] if shown(spot)[2] > 2 and shown(spot)[3] > 2]
    state = play.last['main']['state']

    def one(names):
        weights = []
        for name in names:
            weight = 1 / (1 + play.seen[f'click {short(name)}']) ** 1.5
            if name == 'go':
                weight = 0.5 if state in ('ready', 'failed') else 1
            if name.startswith('title-'):
                weight = min(weight, 0.05)
            weights.append(weight)
        return rng.choices(names, weights)[0]

    focus = play.last.get('focus') or ''
    if state == 'installing' and rng.random() < 0.5:
        return rng.choice([['click', 'go', 0.5, 0.5, rng.randint(1, 4), 30], ['kill'], ['wait', 50], ['key', 'Escape'], ['settle'],
                           ['click', one(spots)], ['at', rng.random(), rng.random()], ['drag', None, 0.5, 0.02, 60, 30]])
    if (focus.endswith(('-box', '-name')) or 'size' in focus) and rng.random() < 0.6:
        return rng.choice([['type', rng.choice(TEXTS)], ['key', 'ctrl+a'], ['key', 'Return'], ['key', 'Escape'], ['key', 'ctrl+v']])
    sliders = [name for name in spots if 'slide' in name]
    roll = rng.random()
    spread = lambda: round(rng.uniform(0.02, 0.98), 3)
    for share, step in (
            (0.50, lambda: ['click', one(spots)] if rng.random() < 0.6 else ['click', one(spots), spread(), spread()]),
            (0.07, lambda: ['click', one(spots), spread(), spread(), rng.randint(2, 7), rng.choice([1, 10, 40, 120, 300])]),
            (0.05, lambda: ['at', spread(), spread(), rng.choice([1, 1, 2, 3])]),
            (0.06, lambda: ['drag', rng.choice(sliders or spots), spread(), 0.5, rng.randint(-300, 300), rng.randint(-40, 40)]),
            (0.03, lambda: ['drag', None, spread(), 0.03, rng.randint(-150, 150), rng.randint(-100, 100)]),
            (0.02, lambda: ['drag', None, spread(), spread(), rng.randint(-200, 200), rng.randint(-200, 200)]),
            (0.03, lambda: ['wheel', spread(), spread(), rng.choice([-20, -5, -1, 1, 5, 20])]),
            (0.07, lambda: ['key', rng.choice(KEYS), rng.choice([1, 1, 2, 4])]),
            (0.01, lambda: ['type', rng.choice(TEXTS)]),
            (0.02, lambda: ['hover', one(spots)]),
            (0.01, lambda: ['hold', one(spots), 300]),
            (0.01, lambda: ['clip', rng.choice(CLIPS)]),
            (0.02, lambda: ['clock', rng.choice(['stopped', 'running'])]),
            (0.03, lambda: ['adv', rng.choice([0, 16, 60, 150, 400, 5000])]),
            (0.05, lambda: ['settle']),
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
    return {'seed': seed, 'kind': rng.choice(pcs.KINDS + ('none',)), 'scale': rng.choice(['1', '1', '1.25', '1.5']),
            'screen': 'low' if rng.random() < 0.2 else 'high', 'server': rng.random() < 0.2, 'steps': []}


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


def shorter(place, plan, steps, rule, seconds):
    """The fewest steps that still break the same rule, by leaving steps out as long as it stays broken."""
    end = time.time() + seconds
    tries = 0

    def breaks(some):
        nonlocal tries
        tries += 1
        try:
            _, faults = run(place, {**plan, 'steps': some}, only=rule)
        except walk.Broken:
            return False
        return any(fault.rule == rule for fault in faults)

    size = max(len(steps) // 2, 1)
    while time.time() < end:
        at, changed = len(steps), False
        while at > 0 and time.time() < end:
            some = steps[:max(at - size, 0)] + steps[at:]
            if breaks(some):
                steps, changed = some, True
            at -= size
        if size == 1 and not changed:
            break
        size = max(size // 2, 1)
    return steps, tries


# ---- all of it ----

# What a player can do in the window, by the names of `name_of`: what the long run never did is said at its end.
WANTED = [f'toggle {p}' for p in ('map', 'graphics', 'network', 'sound', 'mods', 'yours', 'full', 'about')] + \
    [f'part {p}' for p in ('main', 'detail', 'more')] + [f'group {g}' for g in ('fps', 'qol', 'fix')] + \
    ['what', 'groupAll', 'mod', 'skin', 'peek', 'rename', 'typing', 'renamed', 'renameLeft', 'fov', 'fovTyped', 'size width', 'size height',
     'sizeDone', 'go', 'check', 'escape', 'paste', 'touched'] + \
    [f'link {name}' for name in ('copy', 'paste', 'use', 'mine', 'leave', 'plan', 'about', 'changes', 'shut', 'older', 'check', 'restart',
                                 'reset', 'undo', 'only', 'go', 'forget', 'again', 'hold', 'back', 'out', 'tidy', 'stay', 'own', 'steam',
                                 'details', 'updatedetails', 'menu', 'backup', 'log', 'folder', 'clean')]
STATES = ['getting', 'nonet', 'ready', 'lost', 'installing', 'done', 'failed', 'ask', 'went', 'nope']
PANELS = ['map', 'graphics', 'network', 'sound', 'mods', 'yours', 'full', 'plan', 'changes', 'paste', 'about', 'news', 'done', 'ask', 'went']


def built():
    """The program of the tests and the one without a window, for speed's sake not as small as the released one."""
    fast = dict(os.environ, CARGO_PROFILE_RELEASE_LTO='off', CARGO_PROFILE_RELEASE_CODEGEN_UNITS='16', CARGO_PROFILE_RELEASE_INCREMENTAL='true',
                CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS='true', CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS='true', CARGO_PROFILE_RELEASE_STRIP='none',
                CARGO_PROFILE_RELEASE_PANIC='unwind', CARGO_TARGET_DIR=str(walk.WINDOW / 'target' / 'fuzz'))
    window = subprocess.run(['cargo', 'build', '-q', '--release', '-p', 'dlpack-window', '--example', 'practice', '--features',
                             'dlpack-shell/test-server'], cwd=walk.WINDOW, env=fast)
    engine = subprocess.run(['cargo', 'build', '-q', '--release', '-p', 'dlpack-shell', '--features', 'dlpack-shell/test-server'],
                            cwd=walk.WINDOW.parent, env={**fast, 'CARGO_TARGET_DIR': str(walk.WINDOW.parent / 'target' / 'fuzz')})
    if window.returncode or engine.returncode:
        raise walk.Broken('the programs could not be built')
    return (walk.WINDOW / 'target' / 'fuzz' / 'release' / 'examples' / 'practice',
            walk.WINDOW.parent / 'target' / 'fuzz' / 'release' / 'DeadlockPack')


def read_known():
    """known.txt: faults there are for now, a line each: the rule, a colon, a pattern of its words."""
    lines = (Path(__file__).resolve().parent / 'known.txt').read_text(encoding='utf-8').splitlines()
    return [tuple(line.split(': ', 1)) for line in lines if line.strip() and not line.startswith('#')]


def works(asked):
    """What there is to do, in the order it is begun: (name, plan, how long random steps follow)."""
    if asked.replay:
        return [('replay', json.loads(Path(asked.replay).read_text()), 0)]
    if asked.seed is not None:
        return [(f'random {asked.seed}', random_plan(asked.seed), asked.steps)]
    todo = [(name, {'kind': kind, 'scale': '1', **more, 'name': name, 'strict': True, 'steps': steps}, 0) for name, kind, more, steps in cases.CASES
            if (asked.only or asked.long or not more.get('long')) and (not asked.only or asked.only in name)]
    if asked.only == '':
        return todo
    kinds = pcs.KINDS if asked.long else ('own',)
    for n, kind in enumerate(kinds):
        for m, route in enumerate(cases.ROUTES):
            # in a short run one way in four, another with every commit
            if asked.long or asked.only or m % 4 == asked.first % 4:
                scale = ('1', '1.25', '1.5')[(n + m) % 3]
                todo.append((f'every control of {route[-1]} on "{kind}"', {'kind': kind, 'scale': scale, 'steps': [['clock', 'stopped'], ['crawl', *route]]}, 0))
    return [one for one in todo if not asked.only or asked.only in one[0]]


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument('--long', action='store_true', help='the run for a release, 15 minutes')
    ask.add_argument('--minutes', type=float, help='how long all of it may take')
    ask.add_argument('--first', type=int, default=int(time.time()), help='the first number of the random runs (default: the time)')
    ask.add_argument('--seed', type=int, help='only the random run of this number')
    ask.add_argument('--steps', type=int, default=80, help='steps of one random run')
    ask.add_argument('--only', help='only what has this in its name, "" for all written cases')
    ask.add_argument('--random', action='store_true', help='only random runs')
    ask.add_argument('--replay', help='the file of a fault: its steps again')
    ask.add_argument('--exe', help='the practice program, built before')
    ask.add_argument('--engine', help='the program without a window, built before')
    ask.add_argument('--out', default=str(walk.WINDOW / 'target' / 'fuzz-out'), help='where faults and the report go')
    ask.add_argument('--times', action='store_true', help='say of every run how long it took')
    ask.add_argument('--jobs', type=int, default=os.cpu_count() or 4)
    asked = ask.parse_args()
    missing = [tool for tool in ('Xvfb', 'xclip') if not shutil.which(tool)]
    if missing:
        print(f'fuzz: missing {", ".join(missing)} (apt install xvfb xclip mesa-vulkan-drivers)', file=sys.stderr)
        return 2
    exe, engine = (Path(asked.exe).resolve(), Path(asked.engine).resolve()) if asked.exe and asked.engine else built()
    out = Path(asked.out).resolve()
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    lock = open('/tmp/dlpack-fuzz.lock', 'w')
    walk.fcntl.flock(lock, walk.fcntl.LOCK_EX)
    shutil.rmtree(BASE, ignore_errors=True)
    BASE.mkdir(parents=True)

    began = time.time()
    single = asked.seed is not None or asked.replay or asked.only is not None
    minutes = asked.minutes or (15 if asked.long else 1)
    # what is found at the end still has to be made shorter
    end = began + minutes * 60 * (0.9 if asked.long else 0.8)
    known = read_known()
    todo = collections.deque([] if asked.random else works(asked))
    numbers = iter(range(asked.first, asked.first + 10**9))
    all_, seen, had, broken, steps = shared(exe, engine), collections.Counter(), [], [], 0
    met, told = set(), {}
    guard = walk.threading.Lock()

    def worker(number):
        nonlocal steps
        place = Place(number, all_)
        try:
            while True:
                with guard:
                    if todo:
                        name, plan, count = todo.popleft()
                    elif single or time.time() > end:
                        return
                    else:
                        seed = next(numbers)
                        name, plan, count = f'random {seed}', random_plan(seed), asked.steps
                play, at_ = None, time.time()
                for again in range(2):
                    try:
                        play, faults = run(place, plan, count=count or None, known=known,
                                           seconds=None if single or not count else max(end - time.time(), 5))
                        break
                    except (walk.Broken, OSError, subprocess.SubprocessError) as why:
                        if again:
                            with guard:
                                broken.append(f'{name}: {why}')
                if not play:
                    continue
                with guard:
                    seen.update(play.seen)
                    steps += len(play.done)
                    if asked.times:
                        print(f'{time.time() - began:4.0f} s  {time.time() - at_:4.1f} s {len(play.done)} steps: {name}', file=sys.stderr, flush=True)
                    met.update((rule, words) for rule, words in known for fault, _ in play.faults
                               if rule == fault.rule and re.search(words, fault.words))
                for fault in faults:
                    kind = (fault.rule, alike(fault.words)[:60])
                    with guard:
                        if kind in told:
                            told[kind].append(name)
                            continue
                        told[kind] = [name]
                        print(f'{time.time() - began:4.0f} s  {name}: {fault}'[:400], file=sys.stderr, flush=True)
                        number = len(told)
                    at = next(n for f, n in play.faults if f is fault)
                    done = play.done[:at + 1] or plan['steps']
                    tries = 0
                    if count or asked.replay:
                        done, tries = shorter(place, plan, done, fault.rule, 180 if asked.long else 60 if single else 25)
                    file = out / f'fault-{number}.json'
                    file.write_text(json.dumps({**plan, 'steps': done}, indent=1), encoding='utf-8')
                    shutil.copy(play.log, out / f'fault-{number}.log')
                    with guard:
                        had.append((name, fault, done, file, plan, tries))
        finally:
            place.close()

    with concurrent.futures.ThreadPoolExecutor(asked.jobs) as pool:
        for one in [pool.submit(worker, n) for n in range(asked.jobs)]:
            one.result()

    lines = []
    for name, fault, done, file, plan, tries in had:
        lines.append(f'FAULT   {fault.rule}: {fault.words}')
        others = told[(fault.rule, alike(fault.words)[:60])][1:]
        lines.append(f'        in: {name}, on "{plan["kind"]}" at scale {plan["scale"]}' + (f', and {len(others)} more' if others else ''))
        if 'seed' in plan:
            lines.append(f'        again: fuzz.py --seed {plan["seed"]} --steps {asked.steps}')
        lines.append(f'        shortest, {len(done)} steps after {tries} tries: fuzz.py --replay {file}')
        lines += [f'          {json.dumps(step, ensure_ascii=False)}' for step in done[:30]]
    lines += [f'BROKEN  {why}' for why in broken]
    lines += [f'KNOWN   {rule}: {words}' for rule, words in sorted(met)]
    stale = [] if single or asked.random else [one for one in known if one not in met]
    lines += [f'STALE   known.txt names a fault that is gone, take the line out: {rule}: {words}' for rule, words in stale]
    if asked.long and not single and not asked.random:
        for what, names, before in (('act', WANTED, 'act '), ('state', STATES, 'state '), ('panel', PANELS, 'panel ')):
            never = [name for name in names if not any(key == before + name or key.startswith(f'{before}{name} ') for key in seen)]
            if never:
                lines.append(f'UNSEEN  {what}: {", ".join(never)}')
        pressed = {key[6:] for key in seen if key.startswith('click ')}
        never = sorted(key[5:] for key in seen if key.startswith('spot ') and key[5:] not in pressed)
        if never:
            lines.append(f'UNSEEN  controls shown and never pressed: {", ".join(never)}')
    (out / 'seen.json').write_text(json.dumps(dict(sorted(seen.items())), indent=1, ensure_ascii=False), encoding='utf-8')
    lines.append(f'{steps} steps, {len({k for k in seen if k.startswith("click ")})} controls pressed, {len(had)} faults, {len(met)} known ones, '
                 f'{len(broken)} runs broken. Random numbers from {asked.first} on. {time.time() - began:.0f} s.')
    report = '\n'.join(lines) + '\n'
    (out / 'report.txt').write_text(report, encoding='utf-8')
    print(report, end='')
    return 2 if broken else 1 if had or stale else 0


if __name__ == '__main__':
    sys.exit(main())
