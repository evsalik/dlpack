#!/usr/bin/env python3
"""Tests of the scripts that decide whether a change is green: ci.py, secrets_check.py and crates.py.

  python3 .github/selftest.py

"ci.py verdict", the job main asks for, runs this first. Without it a mistake in one of these scripts would leave
every check green. Needs git, no network and no cargo.
"""
import contextlib
import hashlib
import importlib.util
import io
import json
import os
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent


def load(name):
    spec = importlib.util.spec_from_file_location(name, HERE / f'{name}.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ci, secrets_check, crates = load('ci'), load('secrets_check'), load('crates')


def quiet(function, *arguments):
    """Runs it, and says how it ended: None, or what it left with."""
    with contextlib.redirect_stdout(io.StringIO()):
        try:
            function(*arguments)
        except SystemExit as end:
            return end.code
    return None


class Folder(unittest.TestCase):
    """A folder of its own for every test."""

    def setUp(self):
        self.folder = Path(tempfile.mkdtemp(prefix='selftest-')).resolve()
        self.addCleanup(shutil.rmtree, self.folder, ignore_errors=True)

    def put(self, path, content):
        file = self.folder / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(content if isinstance(content, bytes) else content.encode('utf-8'))
        return file

    def program(self, path, code):
        file = self.put(path, f'#!{sys.executable}\n{code}')
        file.chmod(file.stat().st_mode | stat.S_IXUSR)
        return file

    def git(self, *arguments):
        env = dict(os.environ, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM='1', GIT_AUTHOR_NAME='t',
                   GIT_AUTHOR_EMAIL='t@example.com', GIT_COMMITTER_NAME='t', GIT_COMMITTER_EMAIL='t@example.com')
        return subprocess.run(['git', '-C', str(self.folder), *arguments], env=env, check=True,
                              capture_output=True).stdout.decode()

    def commit(self, message):
        self.git('add', '-A')
        self.git('commit', '-q', '--allow-empty', '-m', message)


# What a change reaches, written out by hand from the top of checks.yml: files, then the kind of change, whether the
# app's own tests run and whether the window's do.
CHANGES = [
    (['README.md'], 'lists', False, False),
    (['app/README.md', 'app/window/README.md'], 'lists', False, False),
    (['release.json', 'app.json', 'docs/app-done.png'], 'lists', False, False),
    (['pack/manifest.json'], 'mods', True, False),
    (['mods.json', 'pack.json', 'previews/a.png', 'previews.json', '.secrets.baseline', 'README.md'],
     'mods', True, False),
    (['app/core/src/plan.rs'], 'app', True, True),
    (['app/core/src/docs/a.rs'], 'app', True, True),       # docs/ means the folder at the top
    (['app/core/src/pack/a.rs'], 'app', True, True),       # pack/ too
    (['app/shell/README.txt'], 'app', True, True),
    (['app/cli/src/main.rs'], 'app', True, False),         # the tool for the pack is not in the window
    (['app/window/kit/src/slider.rs'], 'app', False, True),
    (['app/window/kit/src/slider.rs', 'app/core/src/plan.rs'], 'app', True, True),
    (['app/cli/src/main.rs', 'app/window/program/src/frame.rs'], 'app', True, True),
    (['pack/manifest.json', 'app/core/src/plan.rs'], 'app', True, True),
    (['.github/ci.py'], 'app', True, True),
    (['LICENSE'], 'app', True, True),
    ([], 'app', True, True),
]


class Plan(Folder):
    def test_what_a_change_needs(self):
        with mock.patch.object(ci, 'WINDOW', self.folder):
            self.put('Cargo.toml', '')
            for files, mode, app, window in CHANGES:
                with self.subTest(files=files):
                    said = ci.mode_of(files, 'pull_request')
                    self.assertEqual(said, mode)
                    self.assertEqual(ci.app_needed(files, said, 'pull_request'), app)
                    self.assertEqual(ci.window_needed(files, said, 'pull_request'), window)

    def test_the_run_on_a_timer_goes_the_whole_way(self):
        with mock.patch.object(ci, 'WINDOW', self.folder):
            self.put('Cargo.toml', '')
            self.assertEqual(ci.mode_of(['README.md'], 'schedule'), 'app')
            self.assertTrue(ci.app_needed(['app/window/a.rs'], 'app', 'schedule'))
            self.assertTrue(ci.window_needed(['app/cli/a.rs'], 'app', 'schedule'))

    def planned(self, *files):
        """What the job says for a pull request that changes `files`."""
        self.git('init', '-q', '-b', 'main')
        self.put('app/window/Cargo.toml', '')
        self.put('app/core/src/a.rs', 'old')
        self.commit('before')
        for path in files:
            self.put(path, 'new')
        self.commit('after')
        out = self.folder.parent / f'{self.folder.name}.out'
        self.addCleanup(out.unlink, missing_ok=True)
        with mock.patch.object(ci, 'REPO', self.folder), mock.patch.object(ci, 'WINDOW', self.folder / 'app/window'), \
                mock.patch.dict(os.environ, {'GITHUB_OUTPUT': str(out), 'GITHUB_EVENT_NAME': 'pull_request'}):
            self.assertIsNone(quiet(ci.plan, None))
        return dict(line.split('=', 1) for line in out.read_text(encoding='utf-8').splitlines())

    def test_a_change_of_code_and_of_a_release_list_checks_both(self):
        self.assertEqual(self.planned('release.json', 'app/core/src/a.rs'),
                         {'mode': 'app', 'app': 'true', 'window': 'true', 'style': 'true', 'lists': 'true'})

    def test_the_list_beta_apps_read_is_checked_too(self):
        self.assertEqual(self.planned('app.json', 'pack/a'),
                         {'mode': 'mods', 'app': 'true', 'window': 'false', 'style': 'false', 'lists': 'true'})

    def test_a_readme_alone_is_checked_as_a_list(self):
        self.assertEqual(self.planned('README.md'),
                         {'mode': 'lists', 'app': 'false', 'window': 'false', 'style': 'false', 'lists': 'true'})

    def test_code_alone_needs_no_look_at_the_lists(self):
        self.assertEqual(self.planned('app/core/src/a.rs'),
                         {'mode': 'app', 'app': 'true', 'window': 'true', 'style': 'true', 'lists': 'false'})


def needs(plan='success', outputs=None, **results):
    out = {'plan': {'result': plan, 'outputs': outputs or {}}}
    out.update({job: {'result': result} for job, result in results.items()})
    return json.dumps(out)


ALL = {'app': 'true', 'window': 'true', 'style': 'true', 'lists': 'false'}


class Verdict(unittest.TestCase):
    def ended(self, text):
        with mock.patch.dict(os.environ, {'NEEDS': text}):
            return quiet(ci.verdict, None)

    def test_green_only_when_every_wanted_job_is(self):
        self.assertIsNone(self.ended(needs(outputs=ALL, app='success', window='success', style='success')))
        for job in ('app', 'window', 'style'):
            for result in ('failure', 'cancelled', 'skipped'):
                with self.subTest(job=job, result=result):
                    said = dict(app='success', window='success', style='success')
                    said[job] = result
                    self.assertIn(f'{job}: {result}', self.ended(needs(outputs=ALL, **said)))

    def test_a_job_the_plan_left_out_may_be_skipped_and_nothing_else(self):
        left = {'app': 'false', 'window': 'false', 'style': 'false', 'lists': 'false'}
        self.assertIsNone(self.ended(needs(outputs=left, app='skipped', window='skipped', style='skipped')))
        self.assertIsNotNone(self.ended(needs(outputs=left, app='failure', window='skipped', style='skipped')))
        self.assertIsNotNone(self.ended(needs(outputs=left, app='skipped', window='cancelled', style='skipped')))

    def test_the_style_job_also_checks_the_release_lists(self):
        outputs = {'app': 'false', 'window': 'false', 'style': 'false', 'lists': 'true'}
        self.assertIsNotNone(self.ended(needs(outputs=outputs, app='skipped', window='skipped', style='skipped')))

    def test_a_plan_that_said_nothing_leaves_nothing_out(self):
        self.assertIsNotNone(self.ended(needs(app='skipped', window='success', style='success')))

    def test_a_red_plan_is_red(self):
        left = {'app': 'false', 'window': 'false', 'style': 'false', 'lists': 'false'}
        said = self.ended(needs('failure', left, app='skipped', window='skipped', style='skipped'))
        self.assertIn('plan: failure', said)


class Itself(unittest.TestCase):
    def test_the_verdict_tries_the_scripts_first_and_is_red_when_they_fail(self):
        for code, green in ((0, True), (1, False)):
            with self.subTest(code=code):
                ran = []

                def stand_in(command, **_):
                    ran.append([Path(word).name for word in command[1:]])
                    return subprocess.CompletedProcess(command, code)

                out = io.TextIOWrapper(io.BytesIO(), encoding='utf-8')
                with mock.patch.object(ci.subprocess, 'run', stand_in), mock.patch.object(sys, 'stdout', out), \
                        mock.patch.object(sys, 'argv', ['ci.py', 'verdict']), \
                        mock.patch.dict(os.environ, {'NEEDS': needs(outputs=ALL, app='success', window='success',
                                                                    style='success')}):
                    if green:
                        ci.main()
                    else:
                        with self.assertRaises(SystemExit) as end:
                            ci.main()
                        self.assertIn('NOT GREEN', end.exception.code)
                self.assertEqual(ran, [['selftest.py']])


class Searched(unittest.TestCase):
    """Each share says: versions it searched, versions there are, and which history that was."""

    def ended(self, shares, result='success'):
        outputs = {f'share{i + 1}': said for i, said in enumerate(shares) if said is not None}
        with mock.patch.dict(os.environ, {'NEEDS': json.dumps({'keys': {'result': result, 'outputs': outputs}})}):
            return quiet(ci.searched, None)

    def test_green_when_the_four_shares_add_up(self):
        self.assertIsNone(self.ended(['3 10 ab', '2 10 ab', '4 10 ab', '1 10 ab']))

    def test_red_when_a_version_was_left_out_or_counted_twice(self):
        self.assertIsNotNone(self.ended(['3 10 ab', '2 10 ab', '3 10 ab', '1 10 ab']))
        self.assertIsNotNone(self.ended(['3 10 ab', '3 10 ab', '4 10 ab', '1 10 ab']))

    def test_red_when_a_share_said_nothing_or_the_search_was_not_green(self):
        self.assertIsNotNone(self.ended(['3 10 ab', '3 10 ab', '4 10 ab', None]))
        self.assertIsNotNone(self.ended(['3 10 ab', '3 10 ab', '4 10 ab', '10 ab']))
        for result in ('failure', 'cancelled', 'skipped'):
            with self.subTest(result=result):
                self.assertIsNotNone(self.ended(['3 10 ab', '2 10 ab', '4 10 ab', '1 10 ab'], result))

    def test_as_many_shares_as_the_workflow_starts(self):
        workflow = (HERE / 'workflows' / 'checks.yml').read_text(encoding='utf-8')
        parts = ', '.join(str(i) for i in range(1, ci.SHARES + 1))
        self.assertIn(f'part: [{parts}]', workflow)
        self.assertIn(f'--share ${{{{ matrix.part }}}}/{ci.SHARES}', workflow)
        for part in range(1, ci.SHARES + 1):
            self.assertIn(f'share{part}: ${{{{ steps.search.outputs.share{part} }}}}', workflow)


PROGRAM = b'MZ the released program'
ADDRESS = 'https://github.com/evsalik/dlpack/releases/download/app-v2.5.0/DeadlockPack.exe'


def entry(**changed):
    good = {'version': '2.5.0', 'date': '2026-12-29', 'file': 'DeadlockPack.exe', 'url': ADDRESS,
            'size': len(PROGRAM), 'sha256': hashlib.sha256(PROGRAM).hexdigest()}
    good.update(changed)
    return good


class Lists(Folder):
    def ended(self, release=None, app=None, served=PROGRAM):
        release = release or {'schema': 1, 'stable': entry(), 'beta': None}
        app = app or {'schema': 1, 'stable': None, 'beta': entry(version='7.0.0-beta.4')}
        self.put('release.json', json.dumps(release))
        self.put('app.json', json.dumps(app))
        with mock.patch.object(ci, 'REPO', self.folder), mock.patch.object(ci, 'download', lambda url: served):
            return quiet(ci.lists, None)

    def test_the_lists_as_a_release_writes_them(self):
        self.assertIsNone(self.ended())

    def test_a_list_that_names_another_program_is_red(self):
        wrong = {
            'size': len(PROGRAM) + 1,
            'sha256': '0' * 64,
            'file': 'Other.exe',
            'url': 'https://example.com/releases/download/app-v2.5.0/DeadlockPack.exe',
            'version': '2.4.0',
            'date': None,
        }
        for name, value in wrong.items():
            with self.subTest(wrong=name):
                self.assertIsNotNone(self.ended({'schema': 1, 'stable': entry(**{name: value}), 'beta': None}))

    def test_a_beta_and_the_second_list_are_read_too(self):
        bad = entry(sha256='0' * 64)
        self.assertIsNotNone(self.ended({'schema': 1, 'stable': entry(), 'beta': bad}))
        self.assertIsNotNone(self.ended(app={'schema': 1, 'stable': None, 'beta': bad}))

    def test_a_program_that_is_not_the_one_on_the_release_page(self):
        self.assertIsNotNone(self.ended(served=PROGRAM[:-1]))
        self.assertIsNotNone(self.ended(served=PROGRAM[:-1] + b'M'))

    def test_a_list_an_app_cannot_read(self):
        self.assertIsNotNone(self.ended({'schema': 2, 'stable': entry(), 'beta': None}))
        self.assertIsNotNone(self.ended({'schema': 1, 'stable': None, 'beta': None}))


# the stand-ins are scripts that start by themselves, which Windows has no use for; the verdict runs on Linux
@unittest.skipIf(os.name == 'nt', 'the stand-in programs are Linux scripts')
class Programs(Folder):
    """The test programs ci.py built: here each is a small script."""

    def setUp(self):
        super().setUp()
        (self.folder / 'app' / 'core').mkdir(parents=True)

    def script(self, name, tests, passing=None, code=0):
        passing = len(tests) if passing is None else passing
        return self.program(f'programs/{name}', f'''import sys
if '--list' in sys.argv:
    print({''.join(t + ': test' + chr(10) for t in tests)!r}, end='')
    sys.exit(0)
asked = sys.argv[sys.argv.index('--exact') + 1:] if '--exact' in sys.argv else {tests!r}
print('test result: ok. %d passed; 0 failed; 0 ignored' % (len(asked) if {passing} == {len(tests)} else {passing}))
sys.exit({code})
''')

    def test_every_run_goes_to_exactly_one_machine(self):
        jobs = [({'name': name, 'package': 'core'}, str(part)) for name, parts in
                (('session', 8), ('dlp-ship', 3), ('ship', 1), ('other', 1)) for part in range(parts)]
        for parts in (1, 2, 3, 5):
            with self.subTest(parts=parts):
                dealt = ci.share(jobs, parts)
                self.assertEqual(len(dealt), parts)
                every = sorted((job[0]['name'], job[1]) for mine in dealt for job in mine)
                self.assertEqual(every, sorted((job[0]['name'], job[1]) for job in jobs))

    def test_the_parts_of_a_program_hold_every_test_once(self):
        names = [f'a::test_{i}' for i in range(11)]
        self.script('session', names)
        with mock.patch.object(ci, 'PROGRAMS', self.folder / 'programs'):
            jobs = ci.jobs_of({'file': 'session', 'name': 'session', 'package': 'core'})
        self.assertEqual(len(jobs), 8)
        asked = []
        for _label, arguments, expected in jobs:
            self.assertEqual(arguments[0], '--exact')
            self.assertEqual(expected, len(arguments) - 1)
            asked += arguments[1:]
        self.assertEqual(sorted(asked), sorted(names))

    def run_all(self, *programs, part='1/1'):
        listed = [{'file': name, 'name': name, 'package': 'core'} for name in programs]
        self.put('programs/programs.json', json.dumps(listed))
        with mock.patch.object(ci, 'APP', self.folder / 'app'), \
                mock.patch.object(ci, 'PROGRAMS', self.folder / 'programs'), \
                mock.patch.dict(os.environ, {'RUNNER_TEMP': str(self.folder)}):
            return quiet(ci.run, mock.Mock(package=None, part=part))

    def test_the_machines_together_run_every_program_once(self):
        for name in 'abcde':
            self.program(f'programs/{name}', f'open({str(self.folder / name)!r}, "a").write("x")')
        for part in ('1/3', '2/3', '3/3'):
            self.assertEqual(self.run_all(*'abcde', part=part), 0)
        self.assertEqual({name: (self.folder / name).read_text() for name in 'abcde'}, dict.fromkeys('abcde', 'x'))

    def test_one_red_program_makes_the_run_red(self):
        self.script('good', ['a'])
        self.script('bad', ['a'], code=101)
        self.assertEqual(self.run_all('good'), 0)
        self.assertEqual(self.run_all('good', 'bad'), 1)

    def test_a_part_that_ran_fewer_tests_than_asked_is_red(self):
        self.script('dlp-ship', ['a', 'b', 'c', 'd'], passing=1)
        self.assertEqual(self.run_all('dlp-ship'), 1)

    def test_the_program_that_looks_for_a_running_game_is_the_only_one_that_can_see_one(self):
        for name, sees in (('wait', True), ('other', False)):
            with self.subTest(program=name):
                self.program(f'programs/{name}', 'import os, sys\nsys.exit(1 if "DLP_GAME_RUNNING" in os.environ '
                             'else 0)')
                with mock.patch.object(ci, 'APP', self.folder / 'app'), \
                        mock.patch.object(ci, 'PROGRAMS', self.folder / 'programs'), \
                        mock.patch.dict(os.environ):
                    os.environ.pop('DLP_GAME_RUNNING', None)
                    ok = ci.one({'file': name, 'name': name, 'package': 'core'}, name, [], None,
                                self.folder / f'temp-{name}')[1]
                self.assertEqual(ok, sees)


# A stand-in for detect-secrets: it "finds" every word that starts with FOUND-.
CHECKER = r'''import hashlib, json, os, re
results = {}
for folder, _, files in os.walk('.'):
    for name in files:
        path = os.path.join(folder, name)
        with open(path, 'rb') as handle:
            for number, line in enumerate(handle, 1):
                for word in re.findall(rb'FOUND-[\w]+|[0-9A-F]{64}|[0-9a-f]{40,64}', line):
                    results.setdefault(path, []).append({'type': 'stand-in', 'line_number': number,
                                                         'hashed_secret': hashlib.sha1(word).hexdigest()})
print(json.dumps({'version': '1.5.0', 'results': results, 'generated_at': 'now'}))
'''


@unittest.skipIf(os.name == 'nt', 'the stand-in checker is a Linux script')
class Passwords(Folder):
    def setUp(self):
        super().setUp()
        self.bin = self.folder.parent / f'{self.folder.name}-bin'
        self.addCleanup(shutil.rmtree, self.bin, ignore_errors=True)
        self.bin.mkdir()
        checker = self.bin / 'detect-secrets'
        checker.write_text(f'#!{sys.executable}\n{CHECKER}', encoding='utf-8')
        checker.chmod(0o755)
        self.git('init', '-q', '-b', 'main')

    def check(self, *arguments):
        path = str(self.bin) + os.pathsep + os.environ['PATH']
        with mock.patch.dict(os.environ, {'PATH': path, 'GIT_CONFIG_GLOBAL': os.devnull}), \
                mock.patch.object(sys, 'argv', ['secrets_check.py', '--repo', str(self.folder), *arguments]):
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                code = secrets_check.main()
        return code, out.getvalue()

    def test_a_secret_that_was_removed_again_is_still_found(self):
        self.put('a.txt', 'FOUND-old\n')
        self.commit('one')
        (self.folder / 'a.txt').unlink()
        self.commit('two')
        code, said = self.check()
        self.assertEqual(code, 1)
        self.assertIn('1 not in the baseline', said)

    def test_every_branch_and_tag_is_searched(self):
        self.put('a.txt', 'nothing\n')
        self.commit('one')
        self.git('checkout', '-q', '-b', 'side')
        self.put('b.txt', 'FOUND-on-a-branch\n')
        self.commit('two')
        self.git('checkout', '-q', 'main')
        self.assertEqual(self.check()[0], 1)

    def test_what_the_baseline_lists_passes_unless_it_is_marked_a_secret(self):
        self.put('a.txt', 'FOUND-known\n')
        self.commit('one')
        hashed = hashlib.sha1(b'FOUND-known').hexdigest()
        for marked, code in ((None, 0), (False, 0), (True, 1)):
            with self.subTest(is_secret=marked):
                hit = {'hashed_secret': hashed}
                if marked is not None:
                    hit['is_secret'] = marked
                self.put('.secrets.baseline', json.dumps({'results': {'a.txt': [hit]}}))
                self.assertEqual(self.check()[0], code)

    def test_nothing_found_is_green(self):
        self.put('a.txt', 'nothing\n')
        self.commit('one')
        self.assertEqual(self.check()[0], 0)

    def test_only_checksums_and_commit_ids_are_left_out(self):
        sha, commit = 'a' * 64, 'b' * 40
        other = 'c' * 64
        self.put('a.json', f'{{"sha256": "{sha}", "commit": "{commit}", "addons/pak05_dir.vpk": "{sha}"}}\n')
        self.put('Cargo.lock', f'checksum = "{sha}"\n')
        self.commit('one')
        self.assertEqual(self.check()[0], 0)
        self.put('b.json', f'{{"token": "{other}"}}\n')
        self.commit('two')
        code, said = self.check()
        self.assertEqual(code, 1)
        self.assertIn('b.json', said)

    def test_old_file_checksums_are_left_out_of_the_manifest_only(self):
        line = '    "' + 'D' * 64 + '",\n'
        self.put('pack/manifest.json', line)
        self.commit('one')
        self.assertEqual(self.check()[0], 0)
        self.put('other.json', line)
        self.commit('two')
        self.assertEqual(self.check()[0], 1)

    def test_the_shares_together_are_every_version_once(self):
        files = {hashlib.sha1(str(i).encode()).hexdigest(): str(i) for i in range(100)}
        shares = [secrets_check.shared(files, f'{i}/4') for i in range(1, 5)]
        self.assertEqual(sum(len(s) for s in shares), len(files))
        self.assertEqual({k: v for s in shares for k, v in s.items()}, files)
        for wrong in ('0/4', '5/4'):
            with self.assertRaises(SystemExit):
                secrets_check.shared(files, wrong)

    def test_a_share_says_what_it_searched(self):
        self.put('a.txt', 'one\n')
        self.put('b.txt', 'two\n')
        self.commit('one')
        out = self.bin / 'out'
        counts = []
        for share in range(1, 5):
            out.write_text('', encoding='utf-8')
            with mock.patch.dict(os.environ, {'GITHUB_OUTPUT': str(out)}):
                self.assertEqual(self.check('--share', f'{share}/4')[0], 0)
            name, said = out.read_text(encoding='utf-8').strip().split('=', 1)
            self.assertEqual(name, f'share{share}')
            counts.append(said.split())
        self.assertEqual(sum(int(own) for own, _, _ in counts), 2)
        self.assertEqual({(every, whole) for _, every, whole in counts}, {('2', counts[0][2])})


class Notices(Folder):
    PACKAGE = {'name': 'left-pad', 'version': '1.0.0', 'license': 'MIT', 'source': 'registry'}

    def ended(self, word, listed, packages):
        self.put('app/window/Cargo.toml', '')
        self.put('app/window/licences/Rust-crates.txt', listed)
        packages = [dict(p, manifest_path=str(self.put(f'{p["name"]}/Cargo.toml', ''))) for p in packages]
        with mock.patch.object(crates, 'REPO', self.folder), \
                mock.patch.object(crates, 'crates', lambda folder, root: packages), \
                mock.patch.object(sys, 'argv', ['crates.py', word]):
            return quiet(crates.main)

    def test_a_list_that_no_longer_says_what_is_built_is_red(self):
        row = 'left-pad 1.0.0: MIT (https://example.com/left-pad)\n'
        self.assertEqual(self.ended('check', row, [self.PACKAGE]), 0)
        self.assertEqual(self.ended('check', row, [self.PACKAGE, dict(self.PACKAGE, name='new')]), 1)
        self.assertEqual(self.ended('check', row + 'gone 2.0.0: MIT\n', [self.PACKAGE]), 1)
        self.assertEqual(self.ended('check', row, [dict(self.PACKAGE, license='Apache-2.0')]), 1)
        self.assertEqual(self.ended('check', row, [dict(self.PACKAGE, version='1.0.1')]), 1)

    def test_rows_of_the_notices_below_the_list_do_not_count(self):
        row = 'left-pad 1.0.0: MIT\n'
        below = crates.RULE + '\nother 1.0.0: MIT\n'
        self.assertEqual(self.ended('check', row + below, [self.PACKAGE]), 0)


if __name__ == '__main__':
    unittest.main()
