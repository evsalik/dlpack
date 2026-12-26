#!/usr/bin/env python3
"""Runs detect-secrets over every version of every file in the whole history, all branches and tags.

Fails when it finds something that .secrets.baseline does not list. Binary files are skipped.
Nothing found is ever printed: detect-secrets reports a kind, a place and a hash.

  python secrets_check.py                      check (exit 0 nothing new, 1 new findings)
  python secrets_check.py --write FILE         write every finding as a baseline, to be reviewed
  --repo DIR                                   the repository (default: the current folder)
  --share 2/4                                  search only the second quarter of the versions: the quarters together
                                               are every version, once
"""
import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile

# Checksums and commit ids are not secrets. Only these values are left out, never the rest of their line, so that a
# file written on one line is still searched. previews.json also names files of the pack with their checksum:
# "addons/pak05_dir.vpk": "<sha256>".
PUBLIC_VALUES = re.compile(
    rb'"sha256"\s*:\s*"([0-9a-f]{64})"|"commit"\s*:\s*"([0-9a-f]{40})"|^\s*checksum = "([0-9a-f]{64})"'
    rb'|"[\w/.-]+\.vpk"\s*:\s*"([0-9a-f]{64})"', re.M)

# The app knows an installed "classic" flash by its checksum: manifest.json lists the old ones, one on a line.
OLD_FILES = re.compile(rb'^\s*"([0-9A-F]{64})",?\s*$', re.M)


def git(repo, *args, data=None):
    return subprocess.run(['git', '-C', repo, *args], input=data, check=True, capture_output=True).stdout


def versions(repo):
    """{object id: path} of every file in every commit."""
    listed = {}
    for line in git(repo, 'rev-list', '--all', '--objects').decode('utf-8', 'surrogateescape').splitlines():
        oid, _, path = line.partition(' ')
        if path and path != '.secrets.baseline':   # it holds only hashes of findings
            listed[oid] = path
    kinds = git(repo, 'cat-file', '--batch-check=%(objectname) %(objecttype)',
                data=''.join(oid + '\n' for oid in listed).encode()).decode().split('\n')
    return {oid: listed[oid] for oid, kind in (k.split(' ') for k in kinds if k) if kind == 'blob'}


def shared(files, share):
    """The versions of share "i/n". The object id alone says whose a version is, so that machines that do not see the
    same history (a branch was pushed while they started) still deal out every version they all see to exactly one.
    """
    part, parts = (int(n) for n in share.split('/'))
    if not 1 <= part <= parts:
        raise SystemExit(f'no such share: {share}')
    return {oid: path for oid, path in files.items() if int(oid, 16) % parts == part - 1}


def export(repo, files, folder):
    """Writes each text version to <folder>/<object id>/<its path>, so that rules about file names still apply.

    Returns {object id: hashes of its checksums and commit ids, as detect-secrets names what it finds}.
    """
    out = git(repo, 'cat-file', '--batch', data=''.join(oid + '\n' for oid in files).encode())
    at = 0
    written = {}
    while at < len(out):
        end = out.index(b'\n', at)
        oid, _, size = out[at:end].decode().split(' ')
        body = out[end + 1:end + 1 + int(size)]
        at = end + 2 + int(size)
        if b'\0' in body[:8000]:
            continue
        target = os.path.join(folder, oid, *files[oid].split('/'))
        os.makedirs(os.path.dirname(target), exist_ok=True)
        with open(target, 'wb') as handle:
            handle.write(body)
        written[oid] = {hashlib.sha1(value).hexdigest()
                        for match in PUBLIC_VALUES.finditer(body) for value in match.groups() if value}
        if files[oid] == 'pack/manifest.json':
            written[oid] |= {hashlib.sha1(value).hexdigest() for value in OLD_FILES.findall(body)}
    return written


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--repo', default='.')
    parser.add_argument('--write')
    parser.add_argument('--share')
    args = parser.parse_args()
    if args.write and args.share:
        parser.error('a baseline is written from a search of everything: leave out --share')

    files = versions(args.repo)
    if args.share:
        every = files
        files = shared(every, args.share)
        print(f'share {args.share}: {len(files)} of {len(every)} file versions')
        # for the job that adds the shares up: how many this one searches, how many there are, and which
        out = os.environ.get('GITHUB_OUTPUT')
        if out:
            with open(out, 'a', encoding='utf-8') as handle:
                whole = hashlib.sha256(' '.join(sorted(every)).encode()).hexdigest()[:16]
                handle.write(f"share{args.share.split('/')[0]}={len(files)} {len(every)} {whole}\n")
    with tempfile.TemporaryDirectory() as folder:
        public = export(args.repo, files, folder)
        # --no-verify: a finding is never sent to the service it belongs to
        run = subprocess.run(['detect-secrets', 'scan', '--all-files', '--no-verify', '.'],
                             cwd=folder, check=True, capture_output=True)
    report = json.loads(run.stdout)

    found = {}
    for name, hits in report['results'].items():
        oid = name.replace('\\', '/').removeprefix('./').split('/')[0]
        path = files[oid]
        for hit in hits:
            if hit['hashed_secret'] in public[oid]:
                continue
            key = (path, hit['type'], hit['hashed_secret'])
            found.setdefault(key, dict(hit, filename=path, blob=oid))
    print(f'{len(public)} text file versions checked, {len(found)} findings')

    def line(hit):
        commits = git(args.repo, 'log', '--all', '--reverse', '--format=%h %as',
                      '--find-object=' + hit['blob']).decode().split('\n')
        return (f"  {hit['type']}: {hit['filename']} line {hit['line_number']}, "
                f"first in {commits[0] or '?'}, hash {hit['hashed_secret'][:10]}")

    if args.write:
        results = {}
        for hit in found.values():
            entry = {k: v for k, v in hit.items() if k != 'blob'}
            results.setdefault(hit['filename'], []).append(entry)
        report['results'] = {name: results[name] for name in sorted(results)}
        report.pop('generated_at', None)
        with open(args.write, 'w', encoding='utf-8', newline='\n') as handle:
            json.dump(report, handle, indent=2)
            handle.write('\n')
        for hit in found.values():
            print(line(hit))
        return 0

    known = set()
    baseline = os.path.join(args.repo, '.secrets.baseline')
    if os.path.exists(baseline):
        with open(baseline, encoding='utf-8') as handle:
            for hits in json.load(handle)['results'].values():
                known.update(hit['hashed_secret'] for hit in hits if not hit.get('is_secret'))
    new = [hit for hit in found.values() if hit['hashed_secret'] not in known]
    for hit in new:
        print(line(hit))
    print(f'{len(new)} not in the baseline')
    return 1 if new else 0


if __name__ == '__main__':
    sys.exit(main())
