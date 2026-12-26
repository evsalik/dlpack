"""The written cases of fuzz.py: what a player does on purpose, one line of steps each. The steps are the methods
`do_...` of `Play`. A name says what must be true afterwards; what must always be true is held by itself.

(name, PC, options, steps). Options: `screen` "low", `scale`, `server` (the pack comes from GitHub and not from a
folder), `long` (only in the long run), `mood` (how GitHub is at the start), `sol` False: the download of Project Sol is not there.
"""
INSTALL = [['click', 'go'], ['expect', 'state', 'done'], ['settle']]
AGAIN = [['close'], ['settle']]
FULL = ['click', 'tabs#22']


def tab(n):
    return ['click', f'tabs#{n}']


MAP, GRAPHICS, NETWORK, SOUND, MODS, YOURS = (tab(n) for n in range(16, 22))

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
    ('every place of the title bar pulls the window', 'own', {}, [
        ['drag', 'title-about', 0.1, 0.5, 80, 40], ['drag', 'title-about', 0.6, 0.3, -90, 50], ['drag', 'title-about', 0.95, 0.5, 60, -30],
        ['drag', None, 0.6, 0.03, 80, 40], ['drag', None, 0.02, 0.01, 120, 60], ['drag', None, 0.6, 0.6, 90, 40],
        ['click', 'title-about'], ['expect', 'open', 'about']]),
    ('nothing to install after a restart', 'own', {}, [*INSTALL, *AGAIN]),
    ('a mod that is not recommended counts', 'new', {}, [
        ['settle'], ['expect', 'said', 0], MODS, ['click', 'settings-groups#18'], ['click', 'settings-mod-Parry seconds'], ['expect', 'said', 1],
        ['click', 'settings-mod-Parry seconds'], ['expect', 'said', 0]]),
    ('rows, tabs and the top count the same', 'new', {}, [
        ['settle'], MODS, ['click', 'settings-groups#18'], ['settle'], ['click', 'settings-mod-Parry seconds'], ['settle']]),
    ('a skin by itself is no choice of the draw distance', 'skin', {}, [['expect', 'changes', 0]]),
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
    # ---- PCs ----
    ('an older pack is updated', 'older', {}, [['settle'], *INSTALL, *AGAIN]),
    ('a mod of the pack put in by hand', 'hand', {}, [['settle'], *INSTALL, *AGAIN]),
    ('a weak PC keeps its picture size', 'weak', {}, [['settle'], *INSTALL, *AGAIN]),
    ('a 4:3 picture', 'narrow', {}, [['settle'], MODS, ['settle'], *INSTALL, *AGAIN]),
    ('own commands and keys', 'config', {}, [['settle'], GRAPHICS, ['settle'], *INSTALL, *AGAIN]),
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
    # ---- typing ----
    ('field of view: outside its limits, a comma, nothing', 'new', {}, [GRAPHICS, ['settle'], *[
        step for text in ('9', '2,5', '', 'abc', '1.6') for step in (
            ['click', 'settings-set-fov-box'], ['key', 'ctrl+a'], ['type', text], ['key', 'Return'], ['settle'])]]),
    ('the slider pulled past both ends', 'new', {}, [
        GRAPHICS, ['settle'], ['drag', 'settings-set-fov-slide', 0.5, 0.5, -600, 0], ['settle'], ['drag', 'settings-set-fov-slide', 0.05, 0.5, 700, 30], ['settle'],
        SOUND, ['settle'], ['drag', 'settings-set-voice-slide', 0.9, 0.5, -600, 0], ['settle']]),
    ('an own mod gets a name', 'own', {}, [
        YOURS, ['settle'], ['click', 'settings-skin-Vindicta skin-name'], ['settle'], ['key', 'ctrl+a'], ['type', 'My green one'], ['key', 'Return'], ['settle'],
        *AGAIN, YOURS, ['settle']]),
    ('a pasted setup that is none', 'new', {}, [['clip', 'no setup code at all'], ['key', 'ctrl+v'], ['expect', 'open', 'paste']]),
    ('the own setup copied and pasted', 'own', {}, [
        FULL, ['settle'], ['click', 'text-link Copy'], ['settle'], ['click', 'text-link Paste'], ['settle']]),
    ('another setup pasted, used, and mine again', 'own', {}, [
        FULL, ['settle'], ['click', 'text-link Copy'], MAP, ['click', 'settings-set-low'], FULL, ['settle'], ['click', 'text-link Paste'], ['settle'],
        ['click', 'text-link Use'], ['settle'], FULL, ['settle'], ['click', 'text-link Mine'], ['settle']]),
    ('everything put back, and mine again', 'new', {}, [
        MODS, ['click', 'settings-all'], ['settle'], ['click', 'head-link Plan'], ['settle'], ['click', 'text-link Reset'], ['expect', 'said', 0],
        ['click', 'text-link Undo'], ['settle']]),
    ('changes that were not installed are kept', 'new', {}, [
        *INSTALL, ['click', 'text-link Again'], MAP, ['click', 'settings-set-low'], ['settle'], ['wait', 600], *AGAIN, ['expect', 'said', 1]]),
    ('a setup looked at and left', 'own', {}, [
        FULL, ['settle'], ['click', 'text-link Copy'], MAP, ['click', 'settings-set-low'], FULL, ['settle'], ['click', 'text-link Paste'], ['settle'],
        ['click', 'text-link Leave'], ['settle'], ['expect', 'said', 2]]),
    ('a picture size of ones own', 'new', {}, [
        GRAPHICS, ['settle'], ['click', 'settings-set-res-pick#19'], ['settle'], *[step for text in ('1600', '900', '0', '99999', '') for step in (
            ['click', 'settings-set-res-width'], ['key', 'ctrl+a'], ['type', text], ['key', 'Tab'], ['key', 'ctrl+a'], ['type', text], ['key', 'Return'],
            ['settle'])], ['key', 'ctrl+a'], ['type', '1200'], ['key', 'Return'], ['settle'], *INSTALL, *AGAIN]),
    # ---- rare buttons ----
    ('from the list of changes to each of them', 'own', {}, [
        MAP, ['settle'], ['click', 'settings-set-low'], YOURS, ['settle'], ['click', 'settings-skin-Vindicta skin'], ['settle'], *[
            step for n in (3, 4, 7) for step in (['click', 'head-link Plan'], ['settle'], ['click', f'text-link Go({n})'], ['settle'])]]),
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
    # ---- low screen, large text ----
    ('every tab on a low screen', 'own', {'screen': 'low', 'scale': '1.5'}, [
        step for one in (MAP, GRAPHICS, NETWORK, SOUND, MODS, YOURS, FULL) for step in (one, ['settle'], ['wheel', 0.5, 0.7, -20], ['settle'])]),
    # ---- GitHub ----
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

# The ways to every screen whose controls are pressed one by one.
ROUTES = [['tabs#16'], ['tabs#17'], ['tabs#17', 'settings-parts#17'], ['tabs#17', 'settings-parts#18'], ['tabs#18'], ['tabs#19'], ['tabs#20'],
          ['tabs#20', 'settings-groups#17'], ['tabs#20', 'settings-groups#18'], ['tabs#21'], ['tabs#22'], ['title-about'], ['head-link Plan'],
          ['title-about', 'text-link Changes']]
