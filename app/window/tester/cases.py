"""The written cases of fuzz.py: what a player does on purpose, one line of steps each. The steps are the methods
`do_...` of `Play` in play.py. A name says what must be true afterwards; what must always be true is held by itself.

(name, PC, options, steps). Options: `screen` "low" or "small", `scale`, `lang`, `server` (the pack comes from GitHub
and not from a folder), `later` (the pack that is planned, with every row of values and the marks), `long` (only in
the long run), `mood` (how GitHub is at the start), `sol` False: the download of Project Sol is not there.
"""
INSTALL = [['click', 'go'], ['expect', 'state', 'done'], ['settle']]
AGAIN = [['close'], ['settle']]
FULL = ['click', 'tabs#22']


def tab(n):
    return ['click', f'tabs#{n}']


MAP, GRAPHICS, NETWORK, SOUND, MODS, YOURS = (tab(n) for n in range(16, 22))
# the groups of the mods
FPS, FIXES, QOL, EXTRAS = (['click', f'settings-groups#{n}'] for n in range(16, 20))
MORE = [GRAPHICS, ['click', 'settings-parts#18']]
# the question before an install is open, and "Install anyway" takes its press
ASKED = [['click', 'go'], ['expect', 'state', 'ask'], ['settle']]
ANYWAY = [['wait', 1100], *INSTALL]
LATER = {'later': True}


def typed(row, *texts):
    return [['typed', row, text] for text in texts]


CASES = [
    # ---- faults the app had once ----
    ('clicks on Install that go on do not close the app', 'new', {}, [['click', 'go', 0.5, 0.5, 14, 250], ['settle']]),
    ('clicks on Undo that go on do not close the app', 'had', {}, [
        ['click', 'title-about'], ['click', 'text-link Back'], ['expect', 'state', 'ask'], ['settle'], ['click', 'go', 0.5, 0.5, 12, 250], ['settle']]),
    ('clicks on Remove that go on do not close the app', 'had', {}, [
        ['click', 'title-about'], ['click', 'text-link Out'], ['expect', 'state', 'ask'], ['settle'], ['click', 'go', 0.5, 0.5, 12, 250], ['settle']]),
    ('a double click on Install is one install', 'own', {}, [['click', 'go', 0.5, 0.5, 2, 90], ['expect', 'state', 'done'], ['settle']]),
    *[(f'power cut {ms} ms into an install', 'own', {}, [['cut', ms], *INSTALL]) for ms in (0, 30, 60, 100, 160)],
    ('names of own mods, a letter longer each', 'names', {}, [YOURS, ['names']]),
    ('names of own mods at 125 %', 'names', {'scale': '1.25'}, [YOURS, ['names']]),
    ('names of own mods in Russian', 'names', {'lang': 'ru'}, [YOURS, ['names']]),
    ('every place of the title bar pulls the window', 'own', {}, [
        ['drag', 'title-about', 0.1, 0.5, 80, 40], ['drag', 'title-about', 0.6, 0.3, -90, 50], ['drag', 'title-about', 0.95, 0.5, 60, -30],
        ['drag', None, 0.6, 0.03, 80, 40], ['drag', None, 0.02, 0.01, 120, 60], ['drag', None, 0.6, 0.6, 90, 40],
        ['click', 'title-about'], ['expect', 'open', 'about']]),
    ('nothing to install after a restart', 'own', {}, [*INSTALL, *AGAIN]),
    ('a mod that is not recommended counts', 'new', {}, [
        ['settle'], ['expect', 'said', 0], MODS, EXTRAS, ['click', 'settings-mod-Parry seconds'], ['expect', 'said', 1],
        ['click', 'settings-mod-Parry seconds'], ['expect', 'said', 0]]),
    ('rows, tabs and the top count the same', 'new', {}, [
        ['settle'], MODS, EXTRAS, ['settle'], ['click', 'settings-mod-Parry seconds'], ['settle']]),
    ('a skin by itself is no choice of the draw distance', 'skin', {}, [['expect', 'changes', 0]]),

    # ---- numbers (2.6): typed into the box, and the knob ----
    ('field of view: outside its limits, a comma, nothing, three digits', 'new', {}, typed(
        'fov', '9', '2,5', '', 'abc', '1.6', '3', '3.01', '1.59', ' 2.2 ', '2.357', '1.605', '2.125', '-2', '1e0')),
    ('voices: outside their limits, between two steps', 'new', {}, typed(
        'voice', '0', '105', '55', '', 'abc', '27', '28', '25', '100', '99.9', '2,6', '-30')),
    ('the draw distance of today\'s pack, typed', 'new', {}, typed(
        'farz', '7500', '7550', '6000', '5900', '12000', '12100', 'abc', '', '9999.9', '11,000', 'Own')),
    ('every row of values of the later pack, typed', 'new', LATER, [
        *typed('farz', '7500', '3500', '3450', '12000', '12100', '4449', '4500', '6000', 'Own'),
        *typed('see-far', '0.5', '0.55', '0.45', '2', '2.5', '1', '0,8', '1.25', 'x'),
        *typed('see-smooth', '30', '45', '125', '120', '29', '60', '95'),
        *typed('see-fxfar', '2500', '2550', '10000', '10100', '2449', '')]),
    ('every slider pulled past both ends', 'new', LATER, [
        step for row in ('fov', 'voice', 'farz', 'see-far', 'see-smooth', 'see-fxfar')
        for step in (['slide', row, -0.5], ['slide', row, 1.5], ['slide', row, 0.5], ['slide', row, 1.5], ['slide', row, -0.5])]),
    ('the draw distance slider of today\'s pack, past both ends', 'new', {}, [
        ['slide', 'farz', -0.5], ['slide', 'farz', 1.5], ['slide', 'farz', -0.5], *INSTALL, *AGAIN]),
    ('numbers of ones own go into the game', 'own', LATER, [
        *typed('fov', '2.2'), *typed('farz', '7500'), *typed('see-far', '0.9'), *typed('see-smooth', '40'), *typed('see-fxfar', '5000'),
        *typed('voice', '65'), *INSTALL, *AGAIN, ['expect', 'farz', '=7500'], ['expect', 'fov', 2.2]]),
    ('numbers of ones own, installed and undone', 'own', LATER, [
        *typed('farz', '7500'), *typed('see-far', '0.9'), *INSTALL, ['click', 'text-link Again'], *typed('farz', '9000'),
        *typed('see-smooth', '40'), *INSTALL, ['click', 'text-link Back'], ['expect', 'state', 'ask'], ['settle'], ['click', 'go'],
        ['expect', 'state', 'went'], ['settle'], *AGAIN, ['expect', 'farz', '=7500']]),
    ('the game\'s own draw distance, and numbers again', 'new', LATER, [
        ['slide', 'farz', 1.5], ['expect', 'farz', 'default'], *INSTALL, ['click', 'text-link Again'], ['slide', 'farz', -0.5],
        ['expect', 'farz', '3500'], *ASKED, *ANYWAY]),
    ('a setup with numbers of ones own, copied and pasted', 'own', LATER, [
        *typed('fov', '2.21'), *typed('farz', '7500'), *typed('see-far', '0.9'), *typed('see-smooth', '40'), *typed('voice', '65'),
        ['roundtrip'], *typed('farz', '3600'), *typed('see-far', '2'), *typed('see-smooth', '120'), ['roundtrip'],
        ['slide', 'farz', 1.5], ['slide', 'see-smooth', 1.5], ['roundtrip']]),

    # ---- the question before values highly not recommended (2.6) ----
    ('a draw distance below 4500 is asked about, and Cancel changes nothing', 'own', LATER, [
        *typed('farz', '3500'), *ASKED, ['expect', 'risks', ['Draw distance']], ['click', 'head-link Stay'], ['expect', 'state', 'ready'],
        ['expect', 'farz', '3500'], *ASKED, ['key', 'Escape'], ['expect', 'state', 'ready'], ['expect', 'farz', '3500']]),
    ('Install anyway puts it in, and it is not asked again', 'own', LATER, [
        *typed('farz', '3500'), *ASKED, *ANYWAY, ['click', 'text-link Again'], MAP, ['click', 'settings-set-low'], *INSTALL, *AGAIN,
        MAP, ['click', 'settings-set-low'], *INSTALL]),
    ('a double click on Install does not answer the question', 'new', LATER, [
        *typed('farz', '4400'), ['click', 'go', 0.5, 0.5, 3, 90], ['settle'], ['expect', 'state', 'ask'], *ANYWAY]),
    ('the plate takes the recommended value and gives the marked one back', 'new', LATER, [
        *typed('farz', '3500'), *ASKED, ['click', 'text-link Rec(0)'], ['settle'], ['expect', 'farz', '6000'],
        ['click', 'text-link Rec(0)'], ['settle'], ['expect', 'farz', '3500'], ['click', 'text-link Rec(0)'], ['settle'], *ANYWAY]),
    ('two marked values are asked about together', 'new', LATER, [
        *typed('farz', '4000'), *typed('see-far', '0.5'), *ASKED, ['expect', 'risks', ['Draw distance', 'Small things far away']],
        ['click', 'text-link Rec(1)'], ['settle'], ['click', 'text-link Rec(0)'], ['settle'], ['expect', 'marked', []], *INSTALL]),
    ('far things from 0.8 on need no question, below it they do', 'new', LATER, [
        *typed('see-far', '0.8'), *INSTALL, ['click', 'text-link Again'], *typed('see-far', '0.7'), *ASKED, *ANYWAY,
        ['click', 'text-link Again'], *typed('see-far', '0.8'), *INSTALL]),
    ('further down is asked again, back up is not', 'new', LATER, [
        *typed('farz', '4000'), *ASKED, *ANYWAY, ['click', 'text-link Again'], *typed('farz', '4400'), *INSTALL,
        ['click', 'text-link Again'], *typed('farz', '3800'), *ASKED, *ANYWAY]),
    ('a mod that is marked when it is off', 'new', LATER, [
        ['settle'], MODS, QOL, ['click', 'settings-mod-No UI blur'], ['settle'], *ASKED, ['expect', 'risks', ['No UI blur']],
        ['click', 'head-link Stay'], ['settle'], ['click', 'settings-mod-No UI blur'], *INSTALL]),
    ('the question in Russian at 125 %', 'own', {'later': True, 'lang': 'ru', 'scale': '1.25'}, [
        *typed('farz', '3500'), *typed('see-far', '0.5'), *ASKED, ['click', 'text-link Rec(0)'], ['settle'], ['key', 'Escape'],
        ['expect', 'state', 'ready']]),
    ('the question on a small screen with large text', 'own', {'later': True, 'screen': 'small', 'scale': '2'}, [
        *typed('farz', '3500'), *typed('see-far', '0.5'), MAP, ['click', 'settings-set-low'], *ASKED, ['wheel', 0.5, 0.7, -20],
        ['settle'], ['wheel', 0.5, 0.7, 20], ['settle'], ['key', 'Escape']]),
    ('a marked value and a game that runs', 'own', LATER, [
        *typed('farz', '3500'), ['game', True], *ASKED, ['wait', 1100], ['click', 'go'], ['wait', 300], ['settle'], ['game', False],
        ['expect', 'state', 'done'], ['settle']]),

    # ---- there and back ----
    ('install, undo, again, remove', 'own', {}, [
        *INSTALL, ['click', 'text-link Back'], ['expect', 'state', 'ask'], ['settle'], ['click', 'go'], ['expect', 'state', 'went'], ['settle'],
        ['click', 'text-link Again'], *INSTALL, ['click', 'title-about'], ['click', 'text-link Out'], ['expect', 'state', 'ask'], ['settle'],
        ['click', 'go'], ['expect', 'state', 'went'], ['settle']]),
    ('remove, own mods too, and undo the removal', 'own', {}, [
        *INSTALL, *AGAIN, ['click', 'title-about'], ['click', 'text-link Out'], ['expect', 'state', 'ask'], ['settle'], ['click', 'panel-switch'],
        ['settle'], ['click', 'go'], ['expect', 'state', 'went'], ['settle'], ['click', 'text-link Back'], ['settle'], ['click', 'go'], ['settle']]),
    ('two installs, undone one after the other', 'own', {}, [
        *INSTALL, ['click', 'text-link Again'], MAP, ['click', 'settings-set-low'], *INSTALL,
        ['click', 'text-link Back'], ['expect', 'state', 'ask'], ['settle'], ['click', 'go'], ['expect', 'state', 'went'], ['settle'],
        ['click', 'text-link Again'], ['click', 'title-about'], ['click', 'text-link Back'], ['settle'], ['click', 'go'], ['settle']]),
    ('a question answered with Cancel', 'had', {}, [
        ['click', 'title-about'], ['click', 'text-link Out'], ['expect', 'state', 'ask'], ['settle'], ['key', 'Escape'], ['expect', 'state', 'ready'], ['settle']]),
    ('install by the keyboard alone', 'own', {}, [
        ['tab_to', 'go'], ['key', 'Return'], ['expect', 'state', 'done'], ['settle']]),
    *[(f'power cut {ms} ms into an undo', 'had', {}, [['cut_back', 'back', ms]]) for ms in (0, 4, 10, 25, 60)],
    *[(f'power cut {ms} ms into a removal', 'had', {}, [['cut_back', 'out', ms]]) for ms in (0, 4, 10, 25, 60)],
    *[(f'power cut {ms} ms into a removal with own mods', 'own', LATER, [
        *typed('farz', '7500'), *INSTALL, *AGAIN, ['cut_back', 'out', ms]]) for ms in (2, 8, 20)],

    # ---- PCs ----
    ('an older pack is updated', 'older', {}, [['settle'], *INSTALL, *AGAIN]),
    ('a mod of the pack put in by hand', 'hand', {}, [['settle'], *INSTALL, *AGAIN]),
    ('a weak PC keeps its picture size', 'weak', {}, [['settle'], *INSTALL, *AGAIN]),
    ('a 4:3 picture', 'narrow', {}, [['settle'], MODS, ['settle'], *INSTALL, *AGAIN]),
    ('own commands and keys', 'config', {}, [['settle'], GRAPHICS, ['settle'], *INSTALL, *AGAIN]),
    ('own commands and keys, with the later pack', 'config', LATER, [['settle'], GRAPHICS, ['settle'], *INSTALL, *AGAIN]),
    ('files that are no mods', 'broken', {}, [['settle'], YOURS, ['settle'], *INSTALL, *AGAIN]),
    ('no number is free for a mod', 'full', {}, [['settle'], ['click', 'go'], ['expect', 'state', 'failed'], ['settle']]),
    ('no Deadlock', 'none', {}, [['settle'], ['click', 'go'], ['settle']]),
    ('Project Sol and back', 'own', {}, [
        MAP, ['click', 'settings-set-light-pick#18'], ['settle'], *INSTALL, ['click', 'text-link Again'], MAP, ['click', 'settings-set-light-pick#17'],
        *INSTALL, ['click', 'text-link Back'], ['settle'], ['click', 'go'], ['settle']]),
    ('Project Sol without a connection', 'new', {'sol': False, 'mood': 'gone', 'long': True}, [
        MAP, ['click', 'settings-set-light-pick#18'], ['settle'], ['click', 'go'], ['expect', 'state', 'failed'], ['settle']]),
    # ---- while something else goes on ----
    ('Deadlock runs, then is closed', 'own', {}, [
        ['game', True], ['click', 'go'], ['wait', 300], ['settle'], ['game', False], ['expect', 'state', 'done'], ['settle']]),
    ('the wait for Deadlock is called off', 'own', {}, [
        ['game', True], ['click', 'go'], ['wait', 300], ['settle'], ['click', 'head-link Hold'], ['settle'], ['game', False], ['wait', 300], ['settle']]),
    ('the window is closed during an install', 'own', {}, [['click', 'go'], ['wait', 30], ['close'], ['settle']]),
    ('pressing everywhere during an install', 'own', {}, [
        ['click', 'go'], ['at', 0.5, 0.4, 3], ['key', 'Escape'], ['drag', None, 0.6, 0.03, 60, 40], ['key', 'Tab', 4], ['click', 'title-about'], ['settle']]),
    ('a game update takes the config out', 'had', {}, [['patch'], *AGAIN, *INSTALL]),
    ('a mod put in by hand while the app is open', 'own', {}, [['foreign', 'skin'], *INSTALL, *AGAIN]),
    # ---- typing and pasting ----
    ('a number typed on a slider goes on in its box', 'new', {}, [
        ['drawer', 'farz'], ['click', 'settings-set-farz-slide'], ['type', '8000'], ['key', 'Return'], ['settle']]),
    ('the field of view typed by hand: outside, a comma, nothing', 'new', {}, [GRAPHICS, ['settle'], ['drawer', 'fov'], *[
        step for text in ('9', '2,5', '', 'abc', '1.6') for step in (
            ['click', 'settings-set-fov-box'], ['key', 'ctrl+a'], ['type', text], ['key', 'Return'], ['settle'])]]),
    ('an own mod gets a name', 'own', {}, [
        YOURS, ['settle'], ['click', 'settings-skin-Vindicta skin-name'], ['settle'], ['key', 'ctrl+a'], ['type', 'My green one'], ['key', 'Return'], ['settle'],
        ['expect', 'named', ['My green one']], *AGAIN, ['expect', 'named', ['My green one']], YOURS, ['settle']]),
    # every key of the picks, on a PC where each can be changed: all of it outlasts a restart, and each choice of each
    # row goes into the game at least once, where the rules after an install hold what it writes
    ('every key of the picks is changed and outlasts the X', 'all', {}, [['change_every_pick'], ['wait', 600], *AGAIN]),
    ('every key of the picks is changed and outlasts a power cut', 'all', LATER, [['change_every_pick'], ['kill'], ['settle']]),
    ('every choice of the pack goes into the game', 'all', {}, [['every_choice', 'off']]),
    ('every choice of the planned pack goes into the game, started clean', 'all', LATER, [['every_choice', 'on']]),
    # what must outlast a restart is held by itself: these set much of it, some of it twice, and restart
    *[(f'what is set and not installed outlasts {how}', 'own', {}, [
        *typed('voice', '65'), ['wait', 600], *typed('voice', '40'), *typed('fov', '2.2'), *typed('farz', '7500'), MAP,
        ['click', 'settings-set-low'], MODS, EXTRAS, ['click', 'settings-mod-Parry seconds'], YOURS, ['settle'],
        ['click', 'settings-skin-Vindicta skin'], ['click', 'settings-skin-Vindicta skin-name'], ['settle'], ['key', 'ctrl+a'],
        ['type', 'My green one'], ['key', 'Return'], ['settle'], ['wait', 600], *end])
      for how, end in (('the X', AGAIN), ('a power cut', [['kill'], ['settle']]))],
    # the row shows "On the ground" with "None" kept behind it, and the next start reads the game
    ('no snow picked, then Project Sol with its snow', 'all', {}, [
        MAP, ['click', 'settings-set-snow-pick#16'], ['settle'], ['click', 'settings-set-light-pick#18'], ['settle'], *INSTALL, *AGAIN]),
    # the round arrow is gone while it installs, and back when the install has ended
    ('the title bar is pulled where the arrow has just come back', 'all', {}, [
        ['click', 'go'], ['drag_late', 4000, None, 0.778, 0.03, 19, -5]]),
    ('a pasted setup that is none', 'new', {}, [['clip', 'no setup code at all'], ['key', 'ctrl+v'], ['expect', 'open', 'paste']]),
    ('the own setup copied and pasted', 'own', {}, [
        FULL, ['settle'], ['click', 'text-link Copy'], ['settle'], ['click', 'text-link Paste'], ['settle']]),
    ('another setup pasted, used, and mine again', 'own', {}, [
        FULL, ['settle'], ['click', 'text-link Copy'], MAP, ['click', 'settings-set-low'], FULL, ['settle'], ['click', 'text-link Paste'], ['settle'],
        ['click', 'text-link Use'], ['settle'], FULL, ['settle'], ['click', 'text-link Mine'], ['settle']]),
    ('everything put back, and mine again', 'new', {}, [
        MODS, ['click', 'settings-what'], ['settle'], ['click', 'settings-mod-HUD++'], MAP, ['click', 'settings-set-low'], ['settle'],
        ['click', 'head-link Plan'], ['settle'], ['click', 'text-link Reset'], ['expect', 'said', 0], ['click', 'text-link Undo'], ['settle']]),
    ('changes that were not installed are kept', 'new', {}, [
        *INSTALL, ['click', 'text-link Again'], MAP, ['click', 'settings-set-low'], ['settle'], ['wait', 600], *AGAIN, ['expect', 'said', 1]]),
    ('a setup looked at and left', 'own', {}, [
        FULL, ['settle'], ['click', 'text-link Copy'], MAP, ['click', 'settings-set-low'], FULL, ['settle'], ['click', 'text-link Paste'], ['settle'],
        ['click', 'text-link Leave'], ['settle'], ['expect', 'said', 1]]),
    ('a picture size of ones own', 'new', {}, [
        GRAPHICS, ['settle'], ['click', 'settings-set-res-pick#19'], ['settle'], *[step for text in ('1600', '900', '0', '99999', '') for step in (
            ['click', 'settings-set-res-width'], ['key', 'ctrl+a'], ['type', text], ['key', 'Tab'], ['key', 'ctrl+a'], ['type', text], ['key', 'Return'],
            ['settle'])], ['key', 'ctrl+a'], ['type', '1200'], ['key', 'Return'], ['settle'], *INSTALL, *AGAIN]),
    # ---- rare buttons ----
    ('from the list of changes to each of them', 'own', {}, [
        MAP, ['settle'], ['click', 'settings-set-low'], YOURS, ['settle'], ['click', 'settings-skin-Vindicta skin'], ['settle'], *[
            step for n in (4, 8) for step in (['click', 'head-link Plan'], ['settle'], ['click', f'text-link Go({n})'], ['settle'])]]),
    ('the Start menu', 'new', {}, [
        ['click', 'title-about'], ['settle'], ['click', 'text-link Menu'], ['settle'], ['click', 'text-link Menu'], ['settle']]),
    ('Steam asked to check the files after a removal', 'had', {}, [
        ['click', 'title-about'], ['click', 'text-link Out'], ['expect', 'state', 'ask'], ['settle'], ['click', 'go'], ['expect', 'state', 'went'], ['settle'],
        ['click', 'text-link Steam'], ['settle']]),
    ('an undo whose backup is gone', 'had', {}, [
        ['click', 'title-about'], ['click', 'text-link Back'], ['expect', 'state', 'ask'], ['settle'], ['spoil'], ['click', 'go'],
        ['expect', 'state', 'nope'], ['settle'], ['click', 'head-link Log'], ['settle']]),
    ('old backups cleaned up', 'own', {'long': True}, [
        *[step for _ in range(8) for step in (MAP, ['click', 'settings-set-low'], *INSTALL, ['click', 'text-link Again'])],
        ['click', 'title-about'], ['settle'], ['click', 'text-link Tidy'], ['expect', 'state', 'ask'], ['settle'], ['click', 'go'], ['settle'], ['settle']]),
    ('the news after an update of the app', 'new', {'server': True}, [
        ['settle'], ['seen', '2.0.0'], *AGAIN, ['expect', 'open', 'news'], ['click', 'text-link Shut'], ['settle'], *AGAIN]),
    # ---- low screens, large text, Russian ----
    ('every tab on a low screen', 'own', {'screen': 'low', 'scale': '1.5', 'later': True}, [
        step for one in (MAP, GRAPHICS, NETWORK, SOUND, MODS, YOURS, FULL) for step in (one, ['settle'], ['wheel', 0.5, 0.7, -20], ['settle'])]),
    ('every tab on a small screen at 200 %', 'own', {'screen': 'small', 'scale': '2', 'later': True}, [
        step for one in (MAP, GRAPHICS, NETWORK, SOUND, MODS, YOURS, FULL) for step in (one, ['settle'], ['wheel', 0.5, 0.7, -20], ['settle'])]),
    ('every tab in Russian on a low screen', 'own', {'screen': 'low', 'scale': '1.5', 'later': True, 'lang': 'ru'}, [
        step for one in (MAP, GRAPHICS, NETWORK, SOUND, MODS, YOURS, FULL) for step in (one, ['settle'], ['wheel', 0.5, 0.7, -20], ['settle'])]),
    # ---- GitHub ----
    ('every row keeps its name when the Low detail map is off, in Russian', 'own', {'server': True, 'lang': 'ru'}, [
        ['pictures'], MAP, ['click', 'settings-set-low'], ['settle']]),
    ('a picture opens, its line goes to both ends by hand and by key, and it closes', 'own', {'server': True}, [
        ['pictures'], MAP, ['click', 'settings-set-light-eye'], ['settle'], ['drag', 'settings-set-light-game', 0.5, 0.5, -400, 0],
        ['drag', 'settings-set-light-game', 0.5, 0.5, 400, 0], ['click', 'settings-set-light-game', 0.1, 0.5], ['key', 'Left', 3],
        ['key', 'Right', 30], ['click', 'settings-set-light-pick#18'], ['settle'], ['click', 'settings-set-light-eye'], ['settle']]),
    ('the first mods come, then an install', 'new', {'server': True}, [['settle'], *INSTALL]),
    ('the first mods with a slow connection', 'new', {'server': True, 'mood': 'slow'}, [['settle'], ['click', 'title-about'], ['settle']]),
    ('no connection at the first start, then one', 'own', {'server': True, 'mood': 'gone'}, [
        ['expect', 'state', 'nonet'], ['settle'], ['net', 'good'], ['click', 'go'], ['expect', 'state', 'ready'], ['settle']]),
    ('files come damaged at the first start', 'new', {'server': True, 'mood': 'damaged'}, [['expect', 'state', 'nonet'], ['settle']]),
    ('the connection ends halfway', 'new', {'server': True, 'mood': 'cut'}, [['expect', 'state', 'nonet'], ['settle']]),
    ('GitHub has nothing there', 'new', {'server': True, 'mood': 'missing'}, [['expect', 'state', 'nonet'], ['settle']]),
    ('Install pressed while the first mods come', 'new', {'server': True, 'mood': 'slow'}, [
        ['click', 'go'], ['net', 'good'], ['settle'], ['settle']]),
    ('a new pack comes while the app is open', 'new', {'server': True}, [
        ['settle'], *INSTALL, ['offer', 'pack'], ['click', 'title-check'], ['settle'], ['settle'], ['click', 'title-about'], ['settle']]),
    ('looking for updates without a connection', 'new', {'server': True}, [
        ['settle'], ['wait', 500], ['settle'], ['net', 'gone'], ['click', 'title-check'], ['settle'], ['click', 'title-about'], ['settle'], ['net', 'nonsense'],
        ['click', 'title-check'], ['settle'], ['net', 'good'], ['click', 'text-link Check'], ['settle']]),
    ('a new app comes and takes over', 'new', {'server': True, 'own_exe': True}, [
        ['settle'], ['wait', 500], ['settle'], ['offer', 'app'], ['click', 'title-check'], ['settle'], ['settle'], ['update']]),
    ('a new app that does not start', 'new', {'server': True, 'own_exe': True}, [
        ['settle'], ['wait', 500], ['settle'], ['offer', 'broken app'], ['click', 'title-check'], ['settle'], ['click', 'title-link-0'], ['settle'], ['expect', 'open', 'about'],
        ['click', 'text-link UpdateDetails'], ['settle']]),
]

# The ways to every screen whose controls are pressed one by one: its name, the way, and what it needs: 'later' the
# later pack, 'server' the pack from GitHub, 'older' a PC with an older pack in its game.
ROUTES = [
    ('Map', ['tabs#16'], ''),
    ('Graphics', ['tabs#17', 'settings-parts#16'], ''),
    ('Graphics, detail', ['tabs#17', 'settings-parts#17'], ''),
    ('Graphics, more', ['tabs#17', 'settings-parts#18'], ''),
    ('Network', ['tabs#18'], ''),
    ('Sound', ['tabs#19'], ''),
    ('Mods, FPS', ['tabs#20', 'settings-groups#16'], ''),
    ('Mods, fixes', ['tabs#20', 'settings-groups#17'], ''),
    ('Mods, comfort', ['tabs#20', 'settings-groups#18'], ''),
    ('Mods, extras', ['tabs#20', 'settings-groups#19'], ''),
    ('your mods', ['tabs#21'], ''),
    ('the full list', ['tabs#22'], ''),
    ('about', ['title-about'], ''),
    # the link is there where an older pack is in the game
    ('what is new', ['head-link Changes'], 'older'),
    ('the plan', [['typed', 'farz', '7500'], 'head-link Plan'], ''),
    ('the field of view slider', [['drawer', 'fov']], ''),
    ('the voices slider', [['drawer', 'voice']], ''),
    ('the draw distance slider', [['drawer', 'farz']], ''),
    ('the far things slider', [['drawer', 'see-far']], 'later'),
    ('the effect smoothness slider', [['drawer', 'see-smooth']], 'later'),
    ('the far effects slider', [['drawer', 'see-fxfar']], 'later'),
    ('the question about marked values', [['typed', 'farz', '3500'], ['typed', 'see-far', '0.5'], 'go'], 'later'),
    # the setting pictures come from GitHub: these run with the pack from there
    ('a picture on the map', ['tabs#16', 'settings-set-light-eye'], 'server'),
    ('the picture of the field of view', ['tabs#17', 'settings-parts#16', 'settings-set-fov-eye'], 'server'),
    ('a picture in the detail part', ['tabs#17', 'settings-parts#17', 'settings-set-textures-eye'], 'server'),
    ('a picture of a mod', ['tabs#20', 'settings-groups#16', 'settings-mod-HUD++-eye'], 'server'),
]
