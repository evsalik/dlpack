#!/usr/bin/env python3
"""Presses, drags, turns the wheel and types at random in the real window, on made-up PCs, and holds after every
step what must always be true: see README.md beside this file. With the same number it does the same again.

    python3 -I app/window/tester/fuzz.py                     build, the written cases and random runs for 2 minutes
    python3 -I app/window/tester/fuzz.py --release           for every release: fixed cases, ways and numbers
    python3 -I app/window/tester/fuzz.py --release --long    the longer one: every way on every PC, many more numbers
    python3 -I app/window/tester/fuzz.py --minutes 120       random runs until the time is over
    python3 -I app/window/tester/fuzz.py --seed 4711         one random run again
    python3 -I app/window/tester/fuzz.py --replay fault.json the steps of a fault again

Ends with 0: all good. 1: a rule is broken; every fault with its number and the fewest steps that repeat it.
2: it could not be done.
"""
import argparse
import collections
import concurrent.futures
import fcntl
import json
import os
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path


# the repository stays as it is
sys.dont_write_bytecode = True


def beside(name):
    """A file of this folder: with -I Python doesn't look here by itself."""
    if name not in sys.modules:
        import importlib.util
        spec = importlib.util.spec_from_file_location(name, Path(__file__).resolve().parent / f'{name}.py')
        sys.modules[name] = module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
    return sys.modules[name]


screen, pcs, cases, play = (beside(name) for name in ('screen', 'pcs', 'cases', 'play'))
BASE = Path('/tmp/dlpack-fuzz')
WINDOW, REPO = screen.WINDOW, screen.REPO
# the numbers of the random runs of a release: the same every time
RELEASE_SEEDS = range(1000, 1024)
RELEASE_LONG_SEEDS = range(1000, 1240)

# What a player can do in the window, by the names of `name_of`: what a long run never did is said at its end.
WANTED = [f'toggle {p}' for p in ('map', 'graphics', 'network', 'sound', 'mods', 'yours', 'full')] + \
    [f'part {p}' for p in ('main', 'detail', 'more')] + [f'tune {id_}' for id_ in play.DRAWERS] + \
    ['what', 'mod', 'skin', 'peek', 'rename', 'typing', 'renamed', 'renameLeft', 'size width',
     'size height', 'sizeDone', 'exact', 'exactTyped', 'go', 'check', 'escape', 'paste', 'touched'] + \
    [f'link {name}' for name in ('copy', 'paste', 'use', 'mine', 'leave', 'plan', 'about', 'changes', 'shut', 'older', 'check',
                                 'restart', 'reset', 'undo', 'only', 'go', 'forget', 'again', 'hold', 'back', 'out', 'tidy',
                                 'stay', 'own', 'steam', 'details', 'updatedetails', 'menu', 'backup', 'log', 'folder', 'rec')]
STATES = ['getting', 'nonet', 'ready', 'lost', 'installing', 'done', 'failed', 'ask', 'went', 'nope']
PANELS = ['map', 'graphics', 'network', 'sound', 'mods', 'yours', 'full', 'plan', 'changes', 'paste', 'about', 'news', 'done',
          'ask', 'went']


class Place:
    """One worker's corner: its screens, and the packs and the programs all use."""

    def __init__(self, number, shared):
        self.base = BASE / f'w{number}'
        self.base.mkdir(parents=True)
        self.__dict__.update(shared)
        self.screens = {}
        for n, (name, size) in enumerate(play.SCREENS.items()):
            self.screens[name] = screen.Screen(f'{number}{n}', size, self.base)

    def close(self):
        for one in self.screens.values():
            one.close()


def a_pack(folder, later=False, **more):
    folder.mkdir(parents=True)
    return pcs.make_pack(REPO, folder, later=later, **more)


def shared(exe, reference):
    packs = {'now': a_pack(BASE / 'now'), 'later': a_pack(BASE / 'later', later=True)}
    # an older one: some mods not in it yet, some with other contents
    older = BASE / 'older' / 'pack'
    shutil.copytree(packs['now'], older)
    manifest = json.loads((older / 'manifest.json').read_text())
    manifest['version'] = '9.0.0'
    for mod in manifest['mods'][:3]:
        path = older / 'addons' / mod['file']
        if path.exists():
            path.write_bytes(path.read_bytes() + b'older')
    (older / 'manifest.json').write_text(json.dumps(manifest))
    newer = BASE / 'newer' / 'pack'
    shutil.copytree(packs['now'], newer)
    manifest = json.loads((newer / 'manifest.json').read_text())
    manifest['version'] = '9.9.10'
    changed = next(mod for mod in manifest['mods'] if mod['name'] == 'Quake kill sounds')
    changed['version'] = changed.get('version', 1) + 1
    changed.setdefault('changes', []).insert(0, {'version': changed['version'], 'lines': ['Another sound for the tests.']})
    path = newer / 'addons' / changed['file']
    path.write_bytes(path.read_bytes() + b'newer')
    (newer / 'manifest.json').write_text(json.dumps(manifest))
    (newer / 'CHANGELOG.txt').write_text('9.9.10 (2 Jan)\n- Another sound for the tests.\n\n' + (packs['now'] / 'CHANGELOG.txt').read_text())
    return {'exe': exe, 'reference': reference, 'repo': REPO, 'packs': packs, 'older': older, 'newer': newer,
            'manifests': {k: json.loads((v / 'manifest.json').read_text()) for k, v in packs.items()},
            'shas': {k: {p.name: pcs.sha(p.read_bytes()) for p in (v / 'addons').rglob('*') if p.is_file()} for k, v in packs.items()},
            'pack_files': {k: {pcs.sha(p.read_bytes()) for p in v.rglob('*') if p.is_file()} for k, v in packs.items()}}


def built():
    """The practice program and the engine without a window, for speed's sake not as small as the released ones."""
    fast = dict(os.environ, CARGO_PROFILE_RELEASE_LTO='off', CARGO_PROFILE_RELEASE_CODEGEN_UNITS='16',
                CARGO_PROFILE_RELEASE_INCREMENTAL='true', CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS='true',
                CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS='true', CARGO_PROFILE_RELEASE_STRIP='none',
                CARGO_PROFILE_RELEASE_PANIC='unwind', CARGO_TARGET_DIR=str(WINDOW / 'target' / 'fuzz'))
    done = subprocess.run(['cargo', 'build', '-q', '--release', '-p', 'dlpack-window', '--example', 'practice', '--example',
                           'reference', '--features', 'dlpack-shell/test-server'], cwd=WINDOW, env=fast)
    if done.returncode:
        raise screen.Broken('the programs could not be built')
    examples = WINDOW / 'target' / 'fuzz' / 'release' / 'examples'
    return examples / 'practice', examples / 'reference'


def read_known():
    """known.txt: faults there are for now, a line each: the rule, a colon, a pattern of its words. And those of them
    that begin with "~": they need not show on every machine, so a run without one does not call it stale."""
    lines = (Path(__file__).resolve().parent / 'known.txt').read_text(encoding='utf-8').splitlines()
    lines = [line for line in lines if line.strip() and not line.startswith('#')]
    known = [tuple(line.removeprefix('~').split(': ', 1)) for line in lines]
    return known, {one for one, line in zip(known, lines) if line.startswith('~')}


def written(name, kind, more, steps):
    return name, {'kind': kind, 'scale': '1', **more, 'name': name, 'strict': True, 'steps': steps}, 0


def ways(kinds, packs, every):
    """A crawl of the controls of a screen, for these PCs and packs. `every`: which of the ways."""
    out = []
    for n, on in enumerate(kinds):
        for m, (name, route, needs) in enumerate(cases.ROUTES):
            for pack in packs:
                if needs == 'later' and pack != 'later' or needs == 'older' and n:
                    continue
                if not every(m):
                    continue
                kind = 'older' if needs == 'older' else on
                scale = ('1', '1.25', '1.5')[(n + m) % 3]
                plan = {'kind': kind, 'scale': scale, 'later': pack == 'later', 'steps': [['clock', 'stopped'], ['crawl', *route]]}
                if needs == 'server':
                    plan['server'] = True
                    plan['steps'].insert(1, ['pictures'])
                out.append((f'every control of {name} on "{kind}" with the {pack} pack', plan, 0))
    return out


def works(asked):
    """What there is to do, in the order it is begun: (name, plan, how long random steps follow)."""
    if asked.replay:
        return [('replay', json.loads(Path(asked.replay).read_text()), 0)]
    if asked.seed is not None:
        return [(f'random {asked.seed}', play.random_plan(asked.seed), asked.steps)]
    todo = [written(name, kind, more, steps) for name, kind, more, steps in cases.CASES
            if (asked.only or asked.long or not more.get('long')) and (not asked.only or asked.only in name)]
    if asked.only == '':
        return todo
    if asked.release:
        todo += ways(pcs.KINDS if asked.long else ('own',), ('now', 'later') if asked.long else ('later',), lambda m: True)
        if asked.long:
            # every way once more in Russian: its words are longer
            todo += [(f'{name}, in Russian', {**plan, 'lang': 'ru'}, more)
                     for name, plan, more in ways(('own',), ('later',), lambda m: True)]
        seeds = RELEASE_LONG_SEEDS if asked.long else RELEASE_SEEDS
        todo += [(f'random {seed}', play.random_plan(seed), asked.steps) for seed in seeds]
    else:
        # in a short run one way in four, another with every commit
        todo += ways(pcs.KINDS if asked.long else ('own',), ('later',), lambda m: asked.long or asked.only or m % 4 == asked.first % 4)
    return [one for one in todo if not asked.only or asked.only in one[0]]


def shorter(place, plan, steps, rule, seconds):
    """The fewest steps that still break the same rule, by leaving steps out as long as it stays broken."""
    end = time.time() + seconds
    tries = 0

    def breaks(some):
        nonlocal tries
        tries += 1
        try:
            _, faults = play.run(place, {**plan, 'steps': some}, only=rule)
        except screen.Broken:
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


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument('--release', action='store_true', help='the run of a release: the same cases and numbers each time')
    ask.add_argument('--long', action='store_true', help='with --release: the longer one; without: 15 minutes')
    ask.add_argument('--minutes', type=float, help='how long all of it may take')
    ask.add_argument('--first', type=int, default=int(time.time()), help='the first number of the random runs (default: the time)')
    ask.add_argument('--seed', type=int, help='only the random run of this number')
    ask.add_argument('--steps', type=int, default=80, help='steps of one random run')
    ask.add_argument('--only', help='only what has this in its name, "" for all written cases')
    ask.add_argument('--random', action='store_true', help='only random runs')
    ask.add_argument('--replay', help='the file of a fault: its steps again')
    ask.add_argument('--exe', help='the practice program, built before')
    ask.add_argument('--reference', help='the engine without a window, built before')
    ask.add_argument('--out', default=str(WINDOW / 'target' / 'fuzz-out'), help='where faults and the report go')
    ask.add_argument('--times', action='store_true', help='say of every run how long it took')
    ask.add_argument('--jobs', type=int, default=os.cpu_count() or 4)
    asked = ask.parse_args()
    missing = [tool for tool in ('Xvfb', 'xclip') if not shutil.which(tool)]
    if missing:
        print(f'fuzz: missing {", ".join(missing)} (apt install xvfb xclip libxtst6 mesa-vulkan-drivers python3-pil)', file=sys.stderr)
        return 2
    exe, reference = (Path(asked.exe).resolve(), Path(asked.reference).resolve()) if asked.exe and asked.reference else built()
    out = Path(asked.out).resolve()
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    lock = open('/tmp/dlpack-fuzz.lock', 'w')
    fcntl.flock(lock, fcntl.LOCK_EX)
    shutil.rmtree(BASE, ignore_errors=True)
    BASE.mkdir(parents=True)

    began = time.time()
    single = asked.seed is not None or asked.replay or asked.only is not None
    # a release run is over when all of it is done, any other at its time
    endless = not asked.release
    minutes = asked.minutes or (15 if asked.long else 2)
    # what is found at the end still has to be made shorter
    end = began + minutes * 60 * (0.9 if minutes >= 15 else 0.8)
    known, at_times = read_known()
    todo = collections.deque([] if asked.random else works(asked))
    numbers = iter(range(asked.first, asked.first + 10**9))
    all_, seen, had, broken, steps = shared(exe, reference), collections.Counter(), [], [], 0
    met, told = set(), {}
    guard = threading.Lock()

    def worker(number):
        nonlocal steps
        place = Place(number, all_)
        try:
            while True:
                with guard:
                    if todo and (not endless or single or time.time() <= end):
                        name, plan, count = todo.popleft()
                    elif single or not endless or time.time() > end:
                        return
                    else:
                        seed = next(numbers)
                        name, plan, count = f'random {seed}', play.random_plan(seed), asked.steps
                one, at_ = None, time.time()
                for again in range(2):
                    try:
                        timed = count and endless and not single
                        one, faults = play.run(place, plan, count=count or None, known=known,
                                               seconds=max(end - time.time(), 5) if timed else None)
                        break
                    except (screen.Broken, OSError, subprocess.SubprocessError) as why:
                        if again:
                            with guard:
                                broken.append(f'{name}: {why}')
                if not one:
                    continue
                with guard:
                    seen.update(one.seen)
                    steps += len(one.done)
                    if asked.times:
                        print(f'{time.time() - began:4.0f} s  {time.time() - at_:4.1f} s {len(one.done)} steps: {name}', file=sys.stderr, flush=True)
                    met.update((rule, words) for rule, words in known for fault, _ in one.faults
                               if rule == fault.rule and play.re.search(words, fault.words))
                for fault in faults:
                    kind = (fault.rule, play.alike(fault.words)[:60])
                    with guard:
                        if kind in told:
                            told[kind].append(name)
                            continue
                        told[kind] = [name]
                        print(f'{time.time() - began:4.0f} s  {name}: {fault}'[:400], file=sys.stderr, flush=True)
                        number_ = len(told)
                    at = next(n for f, n in one.faults if f is fault)
                    done = one.done[:at + 1] or plan['steps']
                    tries = 0
                    if count or asked.replay:
                        done, tries = shorter(place, plan, done, fault.rule, 180 if asked.long else 60 if single else 25)
                    file = out / f'fault-{number_}.json'
                    file.write_text(json.dumps({**plan, 'steps': done}, indent=1), encoding='utf-8')
                    shutil.copy(one.log, out / f'fault-{number_}.log')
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
        others = told[(fault.rule, play.alike(fault.words)[:60])][1:]
        lines.append(f'        in: {name}, on "{plan["kind"]}" at scale {plan["scale"]}' + (f', and {len(others)} more' if others else ''))
        if 'seed' in plan:
            lines.append(f'        again: fuzz.py --seed {plan["seed"]} --steps {asked.steps}')
        lines.append(f'        shortest, {len(done)} steps after {tries} tries: fuzz.py --replay {file}')
        lines += [f'          {json.dumps(step, ensure_ascii=False)}' for step in done[:30]]
    lines += [f'BROKEN  {why}' for why in broken]
    lines += [f'KNOWN   {rule}: {words}' for rule, words in sorted(met)]
    whole = asked.release and not (single or asked.random)
    stale = [one for one in known if one not in met and one not in at_times] if whole else []
    lines += [f'STALE   known.txt names a fault that is gone, take the line out: {rule}: {words}' for rule, words in stale]
    if (asked.long or minutes >= 30) and not single:
        for what, names, before in (('act', WANTED, 'act '), ('state', STATES, 'state '), ('panel', PANELS, 'panel ')):
            never = [name for name in names if not any(key == before + name or key.startswith(f'{before}{name} ') for key in seen)]
            if never:
                lines.append(f'UNSEEN  {what}: {", ".join(never)}')
        pressed = {key[6:] for key in seen if key.startswith('click ')}
        never = sorted(key[5:] for key in seen if key.startswith('spot ') and key[5:] not in pressed)
        if never:
            lines.append(f'UNSEEN  controls shown and never pressed: {", ".join(never)}')
    (out / 'seen.json').write_text(json.dumps(dict(sorted(seen.items())), indent=1, ensure_ascii=False), encoding='utf-8')
    installs, asks_ = seen['installed'], seen['asked about a marked value']
    lines.append(f'{steps} steps, {len({k for k in seen if k.startswith("click ")})} controls pressed, {installs} installs, '
                 f'{asks_} questions about marked values, {sum(v for k, v in seen.items() if k.startswith("typed "))} typed numbers, '
                 f'{len(had)} faults, {len(met)} known ones, {len(broken)} runs broken. '
                 f'Random numbers from {asked.first} on. {time.time() - began:.0f} s.')
    report = '\n'.join(lines) + '\n'
    (out / 'report.txt').write_text(report, encoding='utf-8')
    print(report, end='')
    return 2 if broken else 1 if had or stale else 0


if __name__ == '__main__':
    sys.exit(main())
