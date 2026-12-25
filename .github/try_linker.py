"""A trial, never to be merged: how long our own code takes to compile and link on GitHub's Windows machine
with other link settings. One machine does them all, so that they can be compared.

  try_linker.py app|window
"""
import os
import subprocess
import sys
import time
from pathlib import Path

import ci

NO_PDB = {'CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS': '-C link-arg=/DEBUG:NONE'}
LLD = {'CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER': 'rust-lld'}
VARIANTS = {'as today': {}, 'no PDB': NO_PDB, 'rust-lld': LLD, 'rust-lld, no PDB': {**NO_PDB, **LLD}}


def main():
    what = sys.argv[1]
    place = ci.WINDOW if what == 'window' else ci.APP
    command = ['cargo', 'test', *(['--workspace'] if what == 'window' else ci.TESTS), '--tests', '--no-run']
    ours = [f for f in ci.git('ls-files', '-z', '--', 'app').split('\0') if f.endswith('.rs') and '/vendor/' not in f]
    rows = []
    for number, (name, settings) in enumerate(VARIANTS.items()):
        env = ci.window_env() if what == 'window' else dict(os.environ)
        env.update(settings, CARGO_TARGET_DIR=str(Path(os.environ.get('RUNNER_TEMP', place)) / f'try-{number}'))

        def build():
            started = time.monotonic()
            failed = subprocess.run(command, cwd=place, env=env).returncode
            return None if failed else time.monotonic() - started

        first = build()
        again = []
        for _ in range(2):
            # our own code anew, what comes from others stays: a run that found its dependencies
            for file in ours:
                os.utime(ci.REPO / file)
            again.append(None if first is None else build())
        rows.append(f'| {name} | ' + ' | '.join('failed' if s is None else f'{s:.0f}' for s in [first, *again]) + ' |')
        print(rows[-1], flush=True)
    table = '\n'.join([f'{what}: seconds to compile the test programs', '',
                       '| link settings | from nothing | our code only | again |', '|---|---|---|---|', *rows])
    print(table)
    with open(os.environ.get('GITHUB_STEP_SUMMARY', os.devnull), 'a', encoding='utf-8') as out:
        out.write(table + '\n\n')


if __name__ == '__main__':
    main()
