#!/usr/bin/env python3
"""What the jobs of checks.yml do besides cargo's and npm's own commands.

  ci.py plan                      which jobs this change needs (written to $GITHUB_OUTPUT)
  ci.py keys app|window|style     the names of that job's caches (written to $GITHUB_OUTPUT)
  ci.py build                     compiles the test programs and dlp-ship and puts them in app/target/ci-programs
  ci.py run [--package] [--part]  runs those test programs, side by side but for one
  ci.py docs                      runs the examples in the comments, built as the test programs are
  ci.py lists                     checks release.json and app.json against the program on the release page
  ci.py tidy app|window           before the dependencies are saved: takes out what is built from this repository
  ci.py verdict                   runs selftest.py, then says whether every job this change needs is green ($NEEDS)
  ci.py searched                  whether all four shares of the passwords check are green and add up ($NEEDS)
"""
import argparse
import concurrent.futures
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
APP = REPO / 'app'
PROGRAMS = APP / 'target' / 'ci-programs'
# The window of app 2.0: a workspace of its own, with a Rust of its own (rust-toolchain.toml there).
WINDOW = APP / 'window'
# What the job "style" checks the code for. On Linux it has this Windows target, not Microsoft's.
WINDOWS = 'x86_64-pc-windows-gnu'

# The two release lists and the texts. No test reads any of them, and the program is not built from them.
LISTS = re.compile(r'release\.json$|app\.json$|docs/|(app/([a-z-]+/)?)?README\.md$')
# The pack and the setting pictures. The app is not built from them: the test programs read them when they run.
PACK = re.compile(r'pack/|pack\.json$|mods\.json$|previews/|previews\.json$|\.secrets\.baseline$')

# What the window is not built from, of all that is in app/: the tool for the pack.
NOT_WINDOW = re.compile(r'app/cli/')

# How the test programs are built. They are never handed out. What comes from others is compiled once and then kept,
# so it is built for speed, and so is the core, which does most of the work in the tests. Everything else changes with
# every commit and is built as fast as it can be. Set here and not in the workflow: the caches are named after it.
BUILT = {
    'profile.release.lto': 'false',
    'profile.release.codegen-units': '16',
    'profile.release.opt-level': '0',
    'profile.release.package."*".opt-level': '3',
    'profile.release.package.dlpack-core.opt-level': '1',
}
# test-server: the update tests play GitHub on this PC
TESTS = ['--release', '--workspace', '--features', 'dlpack-shell/test-server',
         *(word for key, value in BUILT.items() for word in ('--config', f'{key}={value}'))]

# Test programs whose tests take turns (installs share one lock file in the temp folder), run in this many parts,
# each with a temp folder of its own.
PARTS = {'session': 8, 'dlp-ship': 3}
# About how many seconds a test program takes on GitHub's Windows machine, all its parts together (medians of the runs
# of 25 Dec 2026). The longest start first, and three machines share them out by it. One that is not here counts as 5.
SECONDS = {'dlp-ship': 250, 'session': 205, 'compat': 180, 'ship': 110, 'engine': 40, 'dlpack_core': 28, 'progress': 22, 'step': 18,
           'trouble': 11, 'swap': 10, 'fetch': 7, 'wait': 6}
# On how many machines the passwords check searches the history: the matrix of the job "keys" in checks.yml.
SHARES = 4
# Run by itself, before all others: it starts a stand-in for the game, and every program on the PC can see that.
ALONE = 'wait'


def git(*args):
    return subprocess.run(['git', '-C', str(REPO), *args], check=True, capture_output=True).stdout.decode()


def dependencies():
    """Cargo.lock without our own version numbers: a new app version alone brings no new dependency."""
    lock = (APP / 'Cargo.lock').read_bytes().replace(b'\r\n', b'\n')
    return re.sub(rb'(name = "(?:dlpack-core|dlpack-shell|dlp-plan)"\nversion = )"[^"]*"', rb'\1""', lock)


def built_as(folder):
    """All that says how the dependencies are built, apart from Cargo.lock: the features and profiles in every
    Cargo.toml of the workspace (without our own version numbers) and what a job sets for cargo. A name without them
    would be found again after such a change, so nothing new would be saved and every run would build it again."""
    place = 'app/window' if folder == WINDOW else 'app'
    files = [f for f in git('ls-files', '-z', '--', place).split('\0')
             if f.endswith('Cargo.toml') and (folder == WINDOW or not f.startswith('app/window/'))]
    said = [re.sub(r'(?m)^version = "[^"]*"\r?$', '', (REPO / f).read_text(encoding='utf-8')) for f in files]
    said += [f'{k}={v}' for k, v in sorted(os.environ.items()) if k.startswith(('CARGO_PROFILE_', 'CARGO_TARGET_'))]
    return '\n'.join(said).encode()


def short(data, length=12):
    return hashlib.sha256(data).hexdigest()[:length]


def app_needed(files, mode, event):
    """Whether the app's own tests run. Nothing in app/ outside app/window is built from that folder or reads it."""
    if mode == 'lists':
        return False
    if event == 'schedule' or not files:
        return True
    return not all(f.startswith('app/window/') or LISTS.match(f) for f in files)


def window_needed(files, mode, event):
    """Whether the steps of app/window run. As with the mode: left out only when the change is known not to reach it."""
    if mode != 'app' or not (WINDOW / 'Cargo.toml').is_file():
        return False
    if event == 'schedule' or not files:
        return True
    return not all(LISTS.match(f) or PACK.match(f) or NOT_WINDOW.match(f) for f in files)


def window_env():
    """cargo and rustc for the window obey its own rust-toolchain.toml, whatever Rust this run was told to use."""
    return {k: v for k, v in os.environ.items() if k != 'RUSTUP_TOOLCHAIN'}


def window_rust():
    """Brings the Rust that app/window names, if it is not here yet, and says which one it is."""
    wanted = (WINDOW / 'rust-toolchain.toml').read_text(encoding='utf-8')
    channel = re.search(r'^channel\s*=\s*"([^"]+)"', wanted, re.M)
    parts = re.search(r'^components\s*=\s*\[([^\]]*)\]', wanted, re.M)
    if not channel:
        sys.exit('app/window/rust-toolchain.toml names no channel')
    command = ['rustup', 'toolchain', 'install', channel.group(1), '--profile', 'minimal', '--no-self-update']
    for part in re.findall(r'"([^"]+)"', parts.group(1) if parts else ''):
        command += ['--component', part]
    # a download: three tries, each with a limit, so that one that hangs does not take the job with it
    for left in (2, 1, 0):
        try:
            subprocess.run(command, check=True, stdout=subprocess.DEVNULL, timeout=240)
            break
        except (subprocess.CalledProcessError, subprocess.TimeoutExpired):
            if not left:
                raise
    return subprocess.run(['rustc', '-vV'], cwd=WINDOW, env=window_env(), check=True, capture_output=True).stdout


def window_dependencies():
    """The window's Cargo.lock without our own version numbers, as dependencies() for the app."""
    lock = (WINDOW / 'Cargo.lock').read_bytes().replace(b'\r\n', b'\n')
    return re.sub(rb'(name = "(?:dlpack-[a-z-]+|dlp-[a-z-]+)"\nversion = )"[^"]*"', rb'\1""', lock)


def mode_of(files, event):
    """'lists', 'mods' or 'app'. Anything not known to be harmless is 'app', which checks everything."""
    # the run on a timer keeps the caches filled, so it goes the whole way
    if event == 'schedule' or not files:
        return 'app'
    if all(LISTS.match(f) for f in files):
        return 'lists'
    if all(LISTS.match(f) or PACK.match(f) for f in files):
        return 'mods'
    return 'app'


def plan(_):
    # HEAD is a merge (the pull request's test merge, or the merge on main) and HEAD^1 is main before it.
    # --no-renames: a file moved out of app/ must count as a change in app/.
    files = [f for f in git('diff', '--name-only', '--no-renames', '-z', 'HEAD^1', 'HEAD').split('\0') if f]
    mode = mode_of(files, os.environ.get('GITHUB_EVENT_NAME', ''))
    event = os.environ.get('GITHUB_EVENT_NAME', '')
    tests, window = app_needed(files, mode, event), window_needed(files, mode, event)
    say({
        'mode': mode,
        'app': tests,
        'window': window,
        'style': mode == 'app',
        'lists': mode == 'lists' or bool({'release.json', 'app.json'} & set(files)),
    }, f'{len(files)} changed file(s), so: {mode}')


def say(out, title=''):
    print(title)
    with open(os.environ.get('GITHUB_OUTPUT', os.devnull), 'a', encoding='utf-8') as f:
        for key, value in out.items():
            value = str(value).lower() if isinstance(value, bool) else value
            print(f'  {key}={value}')
            f.write(f'{key}={value}\n')


def keys(args):
    """The names say what the saved files depend on, and nothing else: a name that holds more is a cache lost."""
    system = os.environ.get('ImageOS', sys.platform)
    rustc = short(subprocess.run(['rustc', '-vV'], check=True, capture_output=True).stdout)
    built = short(json.dumps(BUILT).encode(), 8)
    if args.what == 'app':
        # the app without its window and its README: the tests are not built from them
        tree = '\n'.join(line for line in git('ls-tree', 'HEAD:app').splitlines()
                         if not line.endswith(('\twindow', '\tREADME.md')))
        # .github too: this file says what lies beside the programs
        ci = git('rev-parse', 'HEAD:.github').strip()[:12]
        rust = f'app-{system}-{rustc}-{built}-'
        say({
            # the programs hold the folder they were built in, to find pack/ there
            'programs': f'programs-{system}-{rustc}-{ci}-{short(str(REPO).encode(), 8)}-{short(tree.encode(), 40)}',
            'deps': f'{rust}{short(dependencies() + built_as(APP), 16)}',
            'deps-prefix': rust,
        })
    elif args.what == 'window':
        rust = f'window2-{system}-{short(window_rust())}-'
        # the window is built from crates of app/ too
        said = window_dependencies() + built_as(WINDOW) + built_as(APP)
        say({'deps': f'{rust}{short(said, 16)}', 'deps-prefix': rust})
    else:
        rust = f'style-{system}-{rustc}-{short(window_rust())}-'
        both = dependencies() + window_dependencies() + built_as(APP) + built_as(WINDOW)
        say({'deps': f'{rust}{short(both, 16)}', 'deps-prefix': rust})


def build(_):
    shutil.rmtree(PROGRAMS, ignore_errors=True)
    # --tests: without it cargo also links every example, which holds no test. clippy still looks at them.
    command = ['cargo', 'test', *TESTS, '--tests', '--no-run', '--message-format=json-render-diagnostics']
    done = subprocess.run(command, cwd=APP, stdout=subprocess.PIPE)
    if done.returncode:
        sys.exit(done.returncode)
    PROGRAMS.mkdir(parents=True)
    tests, tool = [], None
    for line in done.stdout.decode('utf-8', 'replace').splitlines():
        if not line.startswith('{'):
            continue
        said = json.loads(line)
        if said.get('reason') != 'compiler-artifact' or not said.get('executable'):
            continue
        exe, target = Path(said['executable']), said['target']
        if said['profile']['test']:
            package = Path(said['manifest_path']).parent.name
            tests.append({'file': exe.name, 'name': target['name'], 'package': package})
        elif target['name'] == 'dlp-ship':
            tool = 'dlp-ship' + exe.suffix
            shutil.copy2(exe, PROGRAMS / tool)
            continue
        else:
            continue
        shutil.copy2(exe, PROGRAMS / exe.name)
    if not tests or not tool:
        sys.exit('cargo built no test programs, or no dlp-ship')
    # cargo would have them on the PATH for its tests; beside the programs Windows finds them by itself
    for library in (APP / 'target' / 'release').glob('*.dll'):
        shutil.copy2(library, PROGRAMS / library.name)
    (PROGRAMS / 'programs.json').write_text(json.dumps(tests, indent=1), encoding='utf-8')
    print(f'{len(tests)} test programs and {tool} are in {PROGRAMS}')


def docs(_):
    sys.exit(subprocess.run(['cargo', 'test', *TESTS, '--doc'], cwd=APP).returncode)


def jobs_of(program):
    """The runs of one test program: (label, arguments, how many tests must report, or None)."""
    name = program['name']
    parts = PARTS.get(name, 1)
    if parts == 1:
        return [(f'{program["package"]} {name}', [], None)]
    listed = subprocess.run([str(PROGRAMS / program['file']), '--list', '--format', 'terse'], check=True,
                            capture_output=True).stdout.decode()
    names = [line[:-len(': test')] for line in listed.splitlines() if line.endswith(': test')]
    if not names:
        sys.exit(f'{name} lists no tests')
    return [(f'{program["package"]} {name} {i + 1}/{parts}', ['--exact', *names[i::parts]], len(names[i::parts]))
            for i in range(min(parts, len(names)))]


def cost(job):
    name = job[0]['name']
    return SECONDS.get(name, 5) / PARTS.get(name, 1)


def share(jobs, parts):
    """Deals the runs out to `parts` machines: every run to exactly one, longest first, to whoever has least."""
    dealt = [[] for _ in range(parts)]
    for job in sorted(jobs, key=lambda job: (-cost(job), job[0]['package'], job[1])):
        min(dealt, key=lambda mine: sum(map(cost, mine))).append(job)
    return dealt


def one(program, label, arguments, expected, temp):
    temp.mkdir()
    env = dict(os.environ, TMP=str(temp), TEMP=str(temp), TMPDIR=str(temp))
    # The app looks for this file, which nobody makes, and not for the game itself. So a game or a stand-in that runs
    # on this PC changes no result. Only ALONE is there to look for the real thing.
    env['DLP_GAME_RUNNING'] = str(temp / 'the-game-runs')
    if program['name'] == ALONE:
        del env['DLP_GAME_RUNNING']
    started = time.monotonic()
    done = subprocess.run([str(PROGRAMS / program['file']), *arguments], cwd=APP / program['package'], env=env,
                          stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    said = done.stdout.decode('utf-8', 'replace')
    ok = done.returncode == 0
    if ok and expected is not None:
        counted = re.findall(r'^test result: ok\. (\d+) passed; 0 failed; (\d+) ignored', said, re.M)
        if sum(int(n) for pair in counted[-1:] for n in pair) != expected:
            ok, said = False, said + f'\nexpected {expected} tests to report\n'
    return label, ok, done.returncode, time.monotonic() - started, said


def run(args):
    listed = json.loads((PROGRAMS / 'programs.json').read_text(encoding='utf-8'))
    chosen = [p for p in listed if not args.package or p['package'] == args.package]
    if not chosen:
        sys.exit('no test programs to run')
    part, _, parts = args.part.partition('/')
    if not 1 <= int(part) <= int(parts):
        sys.exit(f'no such part: {args.part}')
    every = [(p, *job) for p in chosen for job in jobs_of(p)]
    jobs = share(every, int(parts))[int(part) - 1]
    print(f'part {args.part}: {len(jobs)} of {len(every)} test runs')
    failed = []
    started = time.monotonic()

    def report(label, ok, code, seconds, said):
        print(f'::group::{"ok    " if ok else "FAILED"} {label} ({seconds:.0f} s)')
        print(said.rstrip())
        print('::endgroup::', flush=True)
        if not ok:
            failed.append((label, code, said))

    # GitHub's own temp folder lies on the machine's own, fast disk. The one Windows names lies on a slow one (C:),
    # and an install waits until each file is on the disk. The run on the timer still takes that one: its path has a
    # short name in it (RUNNER~1), as a player's can.
    fast = None if os.environ.get('GITHUB_EVENT_NAME') == 'schedule' else os.environ.get('RUNNER_TEMP')
    with tempfile.TemporaryDirectory(prefix='dlp-ci-', dir=fast, ignore_cleanup_errors=True) as base:
        places = [(*job, Path(base) / str(i)) for i, job in enumerate(jobs)]
        for job in places:
            if job[0]['name'] == ALONE:
                report(*one(*job))
        with concurrent.futures.ThreadPoolExecutor(max_workers=os.cpu_count() or 4) as pool:
            waiting = [pool.submit(one, *job) for job in places if job[0]['name'] != ALONE]
            for finished in concurrent.futures.as_completed(waiting):
                report(*finished.result())
    # outside the folded groups, where it is seen
    for label, code, said in failed:
        print(f'\n===== FAILED: {label} (exit {code})')
        print(said.rstrip())
    print(f'\n{len(jobs) - len(failed)} of {len(jobs)} test runs passed in {time.monotonic() - started:.0f} s')
    sys.exit(1 if failed else 0)


RELEASES = 'https://github.com/evsalik/dlpack/releases/download/'


def download(url):
    for attempt in range(1, 4):
        try:
            with urllib.request.urlopen(url, timeout=60) as answer:
                return answer.read(200 * 1024 * 1024 + 1)
        except OSError as error:
            if attempt == 3:
                sys.exit(f'{url} could not be downloaded: {error}')
            time.sleep(5 * attempt)


def lists(_):
    """An app must never be told about a program that is not there, or is not the one the list describes."""
    fetched, problems = {}, []
    for name in ('release.json', 'app.json'):
        data = json.loads((REPO / name).read_text(encoding='utf-8-sig'))
        entries = [(key, data[key]) for key in ('stable', 'beta') if data.get(key) is not None]
        if data.get('schema') != 1 or not entries:
            problems.append(f'{name}: not schema 1, or it names no program')
            continue
        for key, entry in entries:
            where = f'{name}, {key}'
            url, size, sha = entry.get('url'), entry.get('size'), entry.get('sha256')
            # release.json names the program by its own number, app.json by the one beta.3 takes
            number = re.escape(str(entry.get('version'))) if name == 'release.json' else r'[0-9A-Za-z.-]+'
            address = re.escape(RELEASES) + 'app-v' + number + r'/DeadlockPack\.exe'
            if entry.get('file') != 'DeadlockPack.exe' or not re.fullmatch(address, str(url)):
                problems.append(f'{where}: the file or address is not a release of this repository')
                continue
            if not isinstance(entry.get('version'), str) or not isinstance(entry.get('date'), str):
                problems.append(f'{where}: version or date is missing')
                continue
            if url not in fetched:
                fetched[url] = download(url)
            program = fetched[url]
            if len(program) != size or hashlib.sha256(program).hexdigest() != sha:
                problems.append(f'{where}: size or SHA256 is not that of the program at {url}')
            else:
                print(f'{where}: {entry["version"]}, {size} bytes, matches the release')
    if problems:
        sys.exit('\n'.join(problems))


def tidy(args):
    """What is built from this repository changes with every commit: it is not worth saving."""
    place, env = (WINDOW, window_env()) if args.what == 'window' else (APP, None)
    said = subprocess.run(['cargo', 'metadata', '--format-version', '1', '--locked'], cwd=place, env=env,
                          check=True, stdout=subprocess.PIPE).stdout
    # no source: it lies in this repository
    ours = sorted({package['name'] for package in json.loads(said)['packages'] if package['source'] is None})
    if not ours:
        sys.exit(f'cargo names no package of this repository in {place}')
    names = [word for name in ours for word in ('-p', name)]
    target = place / 'target'
    for folder in (target, target / WINDOWS):
        for profile in ('debug', 'release'):
            if (folder / profile).is_dir():
                command = ['cargo', 'clean', *names, '--profile', 'dev' if profile == 'debug' else profile]
                command += ['--target', WINDOWS] if folder.name == WINDOWS else []
                subprocess.run(command, cwd=place, env=env, check=True)
    shutil.rmtree(target / 'ci-programs', ignore_errors=True)
    print(f'taken out of {target.relative_to(REPO).as_posix()}: {", ".join(ours)}')


def verdict(_):
    """The one job main asks for. A job that was left out is fine only when the plan left it out."""
    needs = json.loads(os.environ['NEEDS'])
    plan_said = needs.pop('plan')
    bad = [] if plan_said['result'] == 'success' else [f'plan: {plan_said["result"]}']
    wanted = plan_said.get('outputs') or {}
    for job, said in sorted(needs.items()):
        # what the plan says about a job of this name; anything but a clear no counts as yes
        left_out = wanted.get(job) == 'false' and (job != 'style' or wanted.get('lists') == 'false')
        print(f'{job}: {said["result"]}{", not needed" if left_out else ""}')
        if said['result'] != 'success' and not (left_out and said['result'] == 'skipped'):
            bad.append(f'{job}: {said["result"]}')
    if bad:
        sys.exit('\nNOT GREEN: ' + ', '.join(bad))


def searched(_):
    """The job main asks for by the passwords check's name. Red unless every share ran, was green and, together, they
    searched as many versions as there are."""
    keys = json.loads(os.environ['NEEDS'])['keys']
    if keys['result'] != 'success':
        sys.exit(f'NOT GREEN: the search: {keys["result"]}')
    said = [(keys.get('outputs') or {}).get(f'share{part}', '').split() for part in range(1, SHARES + 1)]
    if any(len(share) != 3 for share in said):
        sys.exit(f'NOT GREEN: not all {SHARES} shares said what they searched: {said}')
    for part, (own, every, _whole) in enumerate(said, 1):
        print(f'share {part} of {SHARES}: {own} of {every} file versions')
    if len({(every, whole) for _own, every, whole in said}) == 1:
        total, every = sum(int(own) for own, _every, _whole in said), int(said[0][1])
        if total != every:
            sys.exit(f'NOT GREEN: the shares searched {total} of {every} file versions')
        print(f'all {every} file versions were searched')
    else:
        # a branch was pushed while the shares started: each dealt out what it saw, by the object id alone
        print('::notice::the shares saw different histories, so their counts are not added up')


def main():
    # a test can print what the runner's own character set has no place for
    sys.stdout.reconfigure(encoding='utf-8', errors='replace')
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(required=True)
    for command in (plan, keys, build, run, docs, lists, tidy, verdict, searched):
        p = sub.add_parser(command.__name__)
        p.set_defaults(command=command)
        if command is run:
            p.add_argument('--package', help='only this folder of app/')
            p.add_argument('--part', default='1/1', help='which share of the test runs, such as 2/2')
        elif command is keys:
            p.add_argument('what', choices=['app', 'window', 'style'])
        elif command is tidy:
            p.add_argument('what', choices=['app', 'window'])
    args = parser.parse_args()
    # The verdict is what main asks for, so it does not speak before these scripts have been tried themselves.
    if args.command is verdict and subprocess.run([sys.executable, str(REPO / '.github' / 'selftest.py')]).returncode:
        sys.exit('\nNOT GREEN: the tests of the CI scripts failed')
    args.command(args)


if __name__ == '__main__':
    main()
