"""The made-up PCs a test of the window starts from, and a GitHub of its own on this PC.

Every PC is a practice folder (`.oracle-sandbox`): the app writes nowhere else.
"""
import gzip
import hashlib
import http.server
import json
import re
import shutil
import struct
import threading
import time
import zipfile
import zlib

LONG = 'panorama/styles/a_very_long_folder_name_of_somebody_who_likes_them/hud_of_mine_with_a_long_name.vcss_c'
# Mods as players have them: one hero's looks, HUD, sounds, a map, scripts, many heroes, the same files as a mod of
# the pack, names in other alphabets.
OWN = {
    'skin': ['models/heroes_staging/hornet/hornet.vmdl_c'],
    'hud': ['panorama/layout/hud_mine.vxml_c', 'sounds/ui/click.vsnd_c'],
    'styles': ['panorama/styles/hud_minimap.vcss_c', LONG],
    'heroes': ['models/heroes/kelvin/a.vmdl_c', 'models/heroes/yamato/a.vmdl_c', 'models/heroes_staging/haze/a.vmdl_c'],
    'music': ['sounds/music/a.vsnd_c'],
    'map': ['maps/dl_midtown.vmap_c'],
    'script': ['scripts/heroes.vdata_c'],
    'letters': ['materials/\u0444\u043e\u043d/\u0442\u0435\u043c\u0430.vtex_c'],
    'nothing': [],
}

# Names around the width a row has room for, a letter longer each time, and words without a place to go on in the
# next line.
NAMES = ['A name of my own mod that is as long as a row and longer sti' + 'l' * more for more in range(8, 20)] + \
    ['W' * 60, 'Pneumonoultramicroscopicsilicovolcanoconiosis_final_version_2', '\u041c\u043e\u0439 \u0441\u043a\u0438\u043d ' * 9]


def sha(data):
    return hashlib.sha256(data).hexdigest()


def vpk(names, body=b'', title=None):
    """A mod file that holds these names, each with `body`. `title`: what its addoninfo.txt calls it."""
    files = {name: body for name in names}
    if title:
        files['root/addoninfo.txt'] = f'"AddonInfo"\n{{\n\t"addontitle"\t"{title}"\n}}\n'.encode()
    tree, data, folders = b'', b'', {}
    for name in files:
        folder, leaf = name.rsplit('/', 1)
        leaf, ext = leaf.rsplit('.', 1)
        folders.setdefault(ext, {}).setdefault(' ' if folder == 'root' else folder, []).append((leaf, files[name]))
    for ext, inside in folders.items():
        tree += ext.encode() + b'\0'
        for folder, leaves in inside.items():
            tree += folder.encode() + b'\0'
            for leaf, content in leaves:
                tree += leaf.encode() + b'\0' + struct.pack('<IHHIIH', zlib.crc32(content), 0, 0x7FFF, len(data),
                                                            len(content), 0xFFFF)
                data += content
            tree += b'\0'
        tree += b'\0'
    tree += b'\0'
    return struct.pack('<III', 0x55AA1234, 1, len(tree)) + tree + data


def vpk_entries(data):
    """The files a mod or map file holds: path to the checksum of its bytes."""
    _, version, _ = struct.unpack_from('<III', data)
    at, out = 12 if version == 1 else 28, {}

    def word():
        nonlocal at
        end = data.index(b'\0', at)
        said, at = data[at:end].decode('utf-8', 'replace'), end + 1
        return said

    while ext := word():
        while folder := word():
            while leaf := word():
                crc, preload, _, _, _, _ = struct.unpack_from('<IHHIIH', data, at)
                at += 18 + preload
                out[('' if folder == ' ' else folder + '/') + f'{leaf}.{ext}'] = crc
    return out


# ---- the pack ----

# The marks of values highly not recommended: the three the pack side has written down, and one on a mod, so that the
# question is also asked about a mod. The numbers of the rows below are for tests only.
FAR_TIP = 'Enemy heroes and their health bars vanish from about {} m. Only to squeeze out the most FPS.'
MARKS = [
    {'id': 'farz', 'below': 4500, 'word': 'Barely playable', 'tip': 'Buildings and streets go missing. Only to squeeze out the most FPS.'},
    {'id': 'far', 'below': 0.6, 'word': 'Hides far enemies', 'tip': FAR_TIP.format(40)},
    {'id': 'far', 'below': 0.8, 'word': 'Hides far enemies', 'tip': FAR_TIP.format(50)},
    {'id': 'No UI blur', 'is': ['off'], 'word': 'Stutter', 'tip': 'The blur can cost frames.'},
]


def gain(fps, margin=0.8):
    return {'fps': fps, 'fpsKind': 'measured', 'margin': margin}


def row(id_, name, tip, default, lines, positions, **more):
    """A row of values in "Detail": `lines` are what its choices write, `positions` (id, label, tip, values, more)."""
    return {'id': id_, 'name': name, 'part': 'detail', 'default': default, 'tip': tip, 'match': list(lines),
            'positions': [{'id': i, 'label': label, 'tip': says, 'video': {}, 'gameinfo': dict(zip(lines, values)), **extra}
                          for i, label, says, values, extra in positions], **more}


def ahead(manifest):
    """The pack as a later one is planned to be: every row of values app 2.6 can show, their sliders, and the marks.
    Today's pack has only the draw distance with a slider, so most of what is new in 2.6 is only seen with this."""
    controls = manifest['quality']['controls']
    far = next(c for c in controls if c['id'] == 'far')
    off, on = (next(p for p in far['positions'] if p['id'] == i) for i in ('off', 'on'))
    lines = ['r_size_cull_threshold', 'r_propsmaxdist', 'citadel_camera_see_distance_max']
    controls.remove(far)
    controls.append(row('far', 'Small things far away', far['tip'], 'off', lines, [
        ('half', '0.5x', 'far things go sooner. Most FPS.', ['3.2', '600', '7000'], gain('+6')),
        ('off', '1.0x', off['tip'], [off['gameinfo'][n] for n in lines], {}),
        ('on', "Game's own", on['tip'], [on['gameinfo'][n] for n in lines], {'end': True, **gain('-6', 0)}),
    ]))
    controls.append(row('smooth', 'Effect smoothness', 'How often effects move.', '60', ['r_particle_min_timestep'], [
        ('30', '30', 'effects move 30 times a second.', ['0.03333'], gain('+3')),
        ('60', '60', 'effects move 60 times a second.', ['0.01667'], {}),
        ('full', "Game's own", 'as often as the game draws.', [None], {'end': True, **gain('-4', 0)}),
    ], adds=['r_particle_min_timestep']))
    controls.append(row('fxfar', 'Effects far away', 'How far effects are drawn.', '2500', ['r_particle_max_draw_distance'], [
        ('2500', '2500', 'only the near ones.', ['2500'], {}),
        ('all', "Game's own", 'every effect.', ['300000'], {'end': True, **gain('-3', 0)}),
    ]))
    manifest.setdefault('rows', {})['farz'] = {'end': True, 'named': [{'id': '3500', 'tip': 'Only the nearest streets.', **gain('+5.8')}]}
    manifest['exact'] = [
        {'id': 'farz', 'line': 'r_farz', 'from': 3500, 'to': 12000, 'step': 100, 'codeFrom': 6000, 'unit': '',
         'at': {'3500': 3500, '6000': 6000}, 'last': 'default'},
        {'id': 'far', 'line': 'r_size_cull_threshold', 'inverse': 1.6, 'from': 0.5, 'to': 2, 'step': 0.1, 'unit': 'x',
         'at': {'half': 0.5, 'off': 1, 'on': 2}, 'gains': {'0.7': 5.1}},
        {'id': 'smooth', 'line': 'r_particle_min_timestep', 'inverse': 1, 'from': 30, 'to': 120, 'step': 10, 'unit': '',
         'at': {'30': 30, '60': 60}, 'last': 'full'},
        {'id': 'fxfar', 'line': 'r_particle_max_draw_distance', 'from': 2500, 'to': 10000, 'step': 100, 'unit': '',
         'at': {'2500': 2500}, 'last': 'all'},
    ]
    manifest['risky'] = MARKS
    manifest['overlap'] = 0.4


def make_pack(repo, where, version='9.9.9', serial=9, words='- The pack of the tests.', later=False):
    """The pack of the repository under a version of its own, with maps of Project Sol a test can hold: the real
    ones are 2 GB. Gives the folder and Sol's download. `later`: with what a later pack is planned to bring."""
    pack = where / 'pack'
    shutil.copytree(repo / 'pack', pack)
    for packed in pack.rglob('*.gz'):
        packed.with_suffix('').write_bytes(gzip.decompress(packed.read_bytes()))
        packed.unlink()
    manifest = json.loads((pack / 'manifest.json').read_text(encoding='utf-8-sig'))
    manifest['version'] = version
    if later:
        ahead(manifest)
    sol = manifest['sol']
    # a made-up map holds what the colours change, so that a test can see which colours went into it
    colored = list(vpk_entries((pack / sol['colors'][0]['file']).read_bytes()))
    for release in [sol, *sol.get('otherVersions', [])]:
        zipped = where / release['zipName']
        with zipfile.ZipFile(zipped, 'w') as z:
            for place, map_ in zip(sol['maps'], release['maps']):
                body = vpk([f'maps/{map_["id"]}.vmap_c', *sol['sharedFiles'][:5], *colored],
                           release['version'].encode() * 400)
                map_['md5'] = hashlib.md5(body).hexdigest().upper()
                map_['bytes'] = len(body)
                z.writestr(place['zipPath'], body)
                z.writestr(place['buildInfo'], json.dumps({'build_name': release['build'], 'md5': map_['md5'], 'size_bytes': len(body)}))
                if 'signature' in map_:
                    # what the game's own map must be for this one to fit
                    map_['signature'] = signature(game_map(map_['id']))
        release['zipBytes'] = zipped.stat().st_size
    (pack / 'manifest.json').write_text(json.dumps(manifest, indent=2), encoding='utf-8')
    (pack / 'CHANGELOG.txt').write_text(f'{version} (1 Jan)\n{words}\n\n9.0.0 (30 Dec)\n- An earlier one.\n', encoding='utf-8')
    return pack


def game_map(name):
    return f'the game\'s own {name}'.encode() * 200


def signature(data):
    return f'{hashlib.md5(data[:1 << 20]).hexdigest()}_{len(data)}'


# ---- the PCs ----

GAMEINFO = '''"GameInfo"
{
\tgame \t\t"citadel"
\tFileSystem
\t{
\t\tSearchPaths
\t\t{
\t\t\tGame\t\t\t\tcitadel
\t\t\tGame\t\t\t\tcore
\t\t}
\t}
\tConVars
\t{
\t\t"rate"
\t\t{
\t\t\t"min"\t"98304"
\t\t}
\t}
}
'''
WITH_ADDONS = GAMEINFO.replace('\t\t\tGame\t\t\t\tcitadel\n', '\t\t\tGame\t\t\t\tcitadel/addons\n\t\t\tGame\t\t\t\tcitadel\n')

KINDS = ('new', 'skin', 'own', 'hand', 'weak', 'narrow', 'config', 'had', 'older', 'full', 'broken', 'names')
# Not among them: the one PC on which there is something to change under every key of the picks. Own mods, own lines
# in the game's files, an own frame limit and render scale, and no install yet. The written cases use it.
ALL = 'all'


def video(repo, **values):
    text = (repo / 'pack' / 'video.txt').read_text()
    for key, value in values.items():
        text, n = re.subn(rf'("setting\.{key}"\s+)"[^"]*"', rf'\g<1>"{value}"', text)
        if not n:
            text = re.sub(r'\}\s*$', f'\t"setting.{key}"\t\t"{value}"\n}}\n', text)
    return text


# the name one of the player's own mods says for itself
HUD_TITLE = 'My very own hud with a title that goes on for longer than any row has room'


def make_pc(repo, pack, where, kind):
    """A PC with Deadlock on it. 'none': without. The kinds 'had' and 'older' are an install on top of 'own'
    ('older': by an older pack), which whoever calls this makes."""
    game = where / 'game' / 'game' / 'citadel'
    (where / 'steam').mkdir(parents=True)
    # the mark without which the app does not write into a folder
    (where / '.oracle-sandbox').touch()
    if kind == 'none':
        return
    addons = game / 'addons'
    addons.mkdir(parents=True)
    (game / 'cfg').mkdir()
    (game / 'maps').mkdir()
    for name in ('dl_midtown', 'dl_hideout'):
        (game / 'maps' / f'{name}.vpk').write_bytes(game_map(name))
    (game / 'steam.inf').write_text('ClientVersion=6000\n')
    info, settings = GAMEINFO, video(repo)
    if kind != 'new':
        info = WITH_ADDONS
    if kind == 'skin':
        (addons / 'pak01_dir.vpk').write_bytes(vpk(OWN['skin'], b'skin'))
    if kind in ('own', 'had', 'older', 'broken', ALL):
        for number, name in enumerate(OWN, start=1):
            title = HUD_TITLE if name == 'hud' else None
            (addons / f'pak{number * 9:02}_dir.vpk').write_bytes(vpk(OWN[name], name.encode(), title))
        # a mod in more than one file
        (addons / 'pak09_000.vpk').write_bytes(b'more of the skin')
    if kind == 'names':
        for number, name in enumerate(NAMES, start=30):
            (addons / f'pak{number}_dir.vpk').write_bytes(vpk([f'models/heroes/h{number}/a.vmdl_c'], b'%d' % number, name))
    if kind == 'broken':
        (addons / 'pak90_dir.vpk').write_bytes(b'this is no mod')
        (addons / 'pak91_dir.vpk').write_bytes(b'')
        (addons / 'pak92_dir.vpk').write_bytes(vpk(OWN['skin'], b'skin')[:40])
        (addons / 'readme of a mod.txt').write_text('put this somewhere')
        info = info.replace('citadel/addons', 'citadel/addons  // mods')
    if kind == 'hand':
        shutil.copy(pack / 'addons' / 'pak02_dir.vpk', addons / 'pak02_dir.vpk')
        shutil.copy(pack / 'addons' / 'pak13_dir.vpk', addons / 'pak33_dir.vpk')
    if kind == 'full':
        # no number is free
        for number in range(1, 100):
            (addons / f'pak{number:02}_dir.vpk').write_bytes(vpk([f'models/heroes/h{number}/a.vmdl_c'], str(number).encode()))
    if kind == 'weak':
        settings = video(repo, defaultres=1366, defaultresheight=768, mat_viewportscale='0.6', r_citadel_upscaling=2, gpu_level=0)
    if kind == 'narrow':
        settings = video(repo, defaultres=1280, defaultresheight=960, aspectratiomode=0)
    if kind == ALL:
        settings = video(repo, fps_max=144, mat_viewportscale='0.6')
    if kind in ('config', ALL):
        info = info.replace('\t\t"rate"', '\t\t"r_farz"\t"9000"\n\t\t"rate"')
        (game / 'cfg' / 'autoexec.cfg').write_bytes(b'// mine\r\nfps_max 237\r\nbind "x" "+attack"\r\nr_shadows 0\r\n')
        (game / 'cfg' / 'machine_convars.vcfg').write_text('"config"\n{\n}\n')
    (game / 'gameinfo.gi').write_bytes(info.replace('\n', '\r\n').encode())
    # the game keeps its settings with the Steam account, and in its own folder where gameinfo.gi says so
    settings = re.sub(r'\{\s*\n', '{\n\t"VendorID"\t\t"4318"\n\t"DeviceID"\t\t"9988"\n', settings, count=1)
    account = where / 'steam' / 'userdata' / '11111111' / '1422450' / 'local' / 'cfg'
    account.mkdir(parents=True)
    for folder in (game / 'cfg', account):
        (folder / 'video.txt').write_text(settings)


class Files:
    """What lies in a PC's game and Steam folders. Files that were not written since the last look are not read
    again."""

    def __init__(self, pc):
        self.pc, self.known = pc, {}

    def look(self, *parts):
        out = {}
        for part in parts or ('game', 'steam'):
            for path in sorted((self.pc / part).rglob('*')):
                if path.is_symlink() or path.is_dir():
                    continue
                try:
                    at = path.stat()
                    stamp = (at.st_size, at.st_mtime_ns, at.st_ino, at.st_ctime_ns)
                    old = self.known.get(path)
                    if not old or old[0] != stamp:
                        old = self.known[path] = (stamp, sha(path.read_bytes()))
                except FileNotFoundError:
                    # an install is at it
                    continue
                out[str(path.relative_to(self.pc))] = old[1]
        return out


def differences(was, now, most=6):
    said = [f'{name} is gone' for name in was if name not in now]
    said += [f'{name} is there, and was not' for name in now if name not in was]
    said += [f'{name} is another' for name in was if name in now and was[name] != now[name]]
    return said[:most] + ([f'and {len(said) - most} more'] if len(said) > most else [])


# ---- GitHub ----

class GitHub:
    """The lists and files the app asks GitHub for, from this PC. `mood` says how it goes: 'good', 'gone' (no
    connection), 'missing' (404), 'slow', 'cut' (the connection ends halfway), 'damaged' (wrong bytes),
    'nonsense' (a page of words where a list should be)."""

    def __init__(self):
        self.mood = 'good'
        self.lists, self.files, self.asked = {}, {}, []
        github = self

        class Answer(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                github.answer(self)

            def log_message(self, *_):
                pass

        self.server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Answer)
        self.server.daemon_threads = True
        self.server.handle_error = lambda *_: None
        self.address = f'http://127.0.0.1:{self.server.server_port}/'
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def answer(self, request):
        path, mood = request.path.lstrip('/'), self.mood
        self.asked.append(path)
        if mood == 'gone':
            request.close_connection = True
            return
        kind, _, name = path.partition('/')
        body = self.lists.get(name) if kind in ('raw', 'api') else self.files.get(path)
        if body is None or mood == 'missing':
            request.send_error(404)
            return
        if mood == 'nonsense' and kind in ('raw', 'api'):
            body = b'<html>something else</html>'
        if mood == 'damaged' and kind not in ('raw', 'api'):
            body = body[:-1] + bytes([body[-1] ^ 1])
        request.send_response(200)
        request.send_header('Content-Length', str(len(body)))
        request.end_headers()
        if mood == 'cut':
            request.wfile.write(body[:len(body) // 2])
            request.close_connection = True
            return
        if mood == 'slow':
            time.sleep(0.3)
        request.wfile.write(body)

    def offer_pictures(self, repo):
        """The setting pictures of the repository, as GitHub has them: with them the rows get their eye."""
        listed = (repo / 'previews.json').read_bytes()
        data = json.loads(listed)
        self.lists['previews.json'] = listed
        for entry in data['files']:
            file = repo / 'previews' / entry['path']
            if file.is_file():
                self.files[f'commit/{data["commit"]}/previews/{entry["path"]}'] = file.read_bytes()

    def offer_pack(self, pack, version, serial, least=None):
        commit = hashlib.sha1(f'{version} {serial}'.encode()).hexdigest()
        entries = []
        # the heads of big mods, `.tree`, are read from the pack's folder only
        for path in sorted(p for p in pack.rglob('*') if p.is_file() and p.suffix != '.tree'):
            name, data = path.relative_to(pack).as_posix(), path.read_bytes()
            entries.append({'path': name, 'size': len(data), 'sha256': sha(data)})
            self.files[f'commit/{commit}/pack/{name}'] = data
        self.lists['mods.json'] = json.dumps({'schema': 1, 'serial': serial, 'commit': commit, 'pack': version,
                                              'files': entries, **({'minApp': least} if least else {})}).encode()

    def offer_app(self, version, program):
        """`program` None: the app that is there is the newest."""
        entry = None
        if program is not None:
            self.files[f'releases/app-v{version}/DeadlockPack.exe'] = program
            entry = {'version': version, 'date': '2026-01-01', 'file': 'DeadlockPack.exe', 'size': len(program), 'sha256': sha(program),
                     'url': f'https://github.com/evsalik/dlpack/releases/download/app-v{version}/DeadlockPack.exe'}
        self.lists['release.json'] = json.dumps({'schema': 1, 'stable': entry, 'beta': None}).encode()

    def close(self):
        self.server.shutdown()
        self.server.server_close()
