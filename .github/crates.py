#!/usr/bin/env python3
"""The notices of the crates built into DeadlockPack.exe (app/.../licences/Rust-crates.txt).

  crates.py check    fails when a list no longer says what its Cargo.lock brings in
  crates.py write    writes the lists anew, with the licence files the crates ship (run it on Linux)

The list of the 1.3.x app and the list of the window of app 2.0; one that is not in this checkout is left out.
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
# (folder of the workspace, the package whose exe it is, its list)
LISTS = [
    ('app', 'dlpack-shell', 'app/shell/ui/licences/Rust-crates.txt'),
    ('app/window', 'dlpack-window', 'app/window/licences/Rust-crates.txt'),
]
RULE = '=' * 100
# Text that is in no crate's licence file is kept in the list itself, from this heading on.
KEPT = 'Microsoft WebView2 SDK'
ROW = re.compile(r'^([A-Za-z0-9_-]+) (\d\S*): (.+?)(?: \(\S+\))?$')


def crates(folder, root):
    """Every crate of somebody else that is linked into the Windows exe of `root`."""
    # the folder's own rust-toolchain.toml decides, whatever Rust this run was told to use
    env = {k: v for k, v in os.environ.items() if k not in ('RUSTUP_TOOLCHAIN', 'RUSTC', 'CARGO')}
    def cargo(*arguments):
        return subprocess.run(['cargo', *arguments, '--locked'], cwd=REPO / folder, env=env, check=True,
                              capture_output=True).stdout.decode()

    meta = json.loads(cargo('metadata', '--format-version', '1'))
    packages = {(p['name'], p['version']): p for p in meta['packages']}
    # cargo tree, not metadata's graph: metadata also switches on what only the tests ask for
    tree = cargo('tree', '--package', root, '--target', 'x86_64-pc-windows-msvc', '--edges', 'normal,no-proc-macro',
                 '--prefix', 'none', '--format', '{p}')
    linked = {(words[0], words[1].lstrip('v')) for words in (line.split() for line in tree.splitlines()) if words}
    # ours have no source; a copy of another's crate has none either, but lies in vendor/
    theirs = (packages[key] for key in linked
              if packages[key]['source'] or 'vendor' in Path(packages[key]['manifest_path']).parts)
    return sorted(theirs, key=lambda p: (p['name'], p['version']))


def row(package):
    return package['name'], package['version'], package['license'] or package.get('license_file') or 'not stated'


def listed(text):
    head = text.split(RULE, 1)[0]
    return {m.groups()[:3] for m in map(ROW.match, head.splitlines()) if m}


def notices(package):
    folder = Path(package['manifest_path']).parent
    found = sorted(f for f in folder.iterdir()
                   if re.match(r'(?i)(licen[sc]e|copying|notice|unlicense|copyright)', f.name))
    for entry in found:
        for file in sorted(entry.iterdir()) if entry.is_dir() else [entry]:
            text = file.read_text(encoding='utf-8', errors='replace').replace('\r\n', '\n').strip()
            if '\n' not in text and text.startswith('../'):
                sys.exit(f'{file} is a link that was not followed: run this on Linux')
            yield file.name, text


def document(packages, old):
    copied = [p for p in packages if not p['source']]
    out = ['Rust crates built into DeadlockPack.exe', '',
           f'DeadlockPack.exe is built from these {len(packages)} crates made by other people. Each stays under its own',
           'licence, not under the licence of this project. The list comes first, then the notices as the crates ship',
           'them.']
    for p in copied:
        out += ['', f'{p["name"]} is a changed copy: CHANGES.md in app/window/vendor/{p["name"]} says what was changed.']
    out.append('')
    for p in packages:
        name, version, licence = row(p)
        repository = p.get('repository')
        out.append(f'{name} {version}: {licence}' + (f' ({repository})' if repository else ''))
    texts, missing = {}, []
    for p in packages:
        who = f'{p["name"]} {p["version"]}'
        found = list(notices(p))
        if not found:
            missing.append(f'{who}: {p["license"]}; {", ".join(p["authors"])}')
        for file, text in found:
            texts.setdefault(text, []).append(f'{who} ({file})')
    for text, who in sorted(texts.items(), key=lambda entry: entry[1][0]):
        out += ['', RULE, *who, RULE, '', text]
    if missing:
        out += ['', RULE, 'These crates ship no licence file of their own. Their stated licence and authors:', RULE, '']
        out += missing
    text = '\n'.join(out) + '\n'
    at = old.find(f'\n{RULE}\n{KEPT}')
    return text + (old[at:] if at >= 0 else '')


def main():
    if sys.argv[1:] not in (['check'], ['write']):
        sys.exit(__doc__)
    write, stale, looked = sys.argv[1] == 'write', False, 0
    for folder, root, path in LISTS:
        file = REPO / path
        # the window's list has to be there; the 1.3.x one may not be on this branch yet
        if not (REPO / folder / 'Cargo.toml').is_file() or (folder == 'app' and not file.is_file()):
            continue
        looked += 1
        packages = crates(folder, root)
        old = file.read_text(encoding='utf-8') if file.is_file() else ''
        if write:
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(document(packages, old), encoding='utf-8', newline='\n')
            print(f'{path}: {len(packages)} crates written')
            continue
        now, then = {row(p) for p in packages}, listed(old)
        if now == then:
            print(f'{path}: {len(now)} crates, as {folder}/Cargo.lock has them')
            continue
        stale = True
        print(f'{path} is out of date. Run: python3 .github/crates.py write')
        for word, rows in (('missing', now - then), ('no longer built', then - now)):
            for name, version, licence in sorted(rows):
                print(f'  {word}: {name} {version} ({licence})')
    if not looked:
        print('no list in this checkout')
    sys.exit(1 if stale else 0)


if __name__ == '__main__':
    main()
