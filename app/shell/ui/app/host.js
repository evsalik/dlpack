// The window's side of the app. It reads this PC's setup and installs through Tauri commands, and hands both to
// the design in the shape it expects. The installer itself is in Rust; nothing here touches a file.
(() => {
  const P = window.PACK, invoke = window.__TAURI__.core.invoke;
  const esc = t => String(t).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  // the design's own list and rows, to start from again on every read
  const designMods = P.mods.map(m => ({ ...m }));
  const designOpts = Object.fromEntries(P.settings.map(d => [d.id, d.opts.slice()]));
  const YOURS_MIP = -1;   // the design holds mip bias as a number; -1 stands for a value the pack has no step for
  let found = null, sol = [], about = { version: '', appNews: [], updatedFrom: '', picks: null };

  // the pack's own choices, under the design's names and explanations where it has them
  function offered(id, ids, make) {
    if (!ids.length) return;
    P.by[id].opts = ids.map(v => designOpts[id].find(o => String(o.id) === String(v)) || make(v));
  }

  // a value the design has no choice for ("as you have it") gets one of its own, so it can be shown and kept
  function offer(id, value, raw) {
    const d = P.by[id];
    if (value === undefined || value === '' || d.opts.some(o => String(o.id) === String(value))) return;
    let label = raw === undefined || raw === 'own' ? 'Yours' : String(raw);
    if (id === 'filter' && /^\d+$/.test(label)) label += 'x';
    if (label !== 'Yours') label = `Yours: ${esc(label)}`;
    d.opts.push({ id: value, label, tip: 'As you have it now.' });
  }

  async function load() {
    const r = await invoke('setup');
    for (const d of P.settings) d.opts = designOpts[d.id].slice();

    P.mods.splice(0, P.mods.length, ...r.mods.map(m => {
      const d = designMods.find(x => x.name === m.name);
      return { name: m.name, group: d ? d.group : m.group, tip: d ? d.tip : m.tip, fps: m.fps, old: r.old.includes(m.name) };
    }));
    P.skins = r.skins;
    P.version = r.practice ? `${about.version} · Practice` : about.version;
    P.pack = r.pack;
    P.packInGame = r.packInGame;
    P.updatedFrom = about.updatedFrom;
    P.NEWS = { app: about.appNews, pack: r.changelog.map(([v, points]) => [v.split(' ')[0], points]) };
    P.path = r.path;
    P.backup = r.backup;
    P.fpsLimit = r.fpsLimit;
    P.busyText = r.practice ? 'A practice copy. Your game is not touched.' : '';
    P.doneTitle = r.practice ? 'Practice install done' : '';
    P.doneText = '';
    sol = r.solColors;

    offered('solv', r.solVersions, v => ({ id: v, label: esc(v), tip: `Project Sol ${v}.` }));
    offered('solc', r.solColors.map(c => c[0]), v => {
      const name = (r.solColors.find(c => c[0] === v) || [v, v])[1];
      return { id: v, label: esc(name), tip: `${name}.` };
    });
    const sizes = r.resolutions;
    offered('res', sizes.length ? ['keep', ...sizes, 'custom'] : [], v => ({ id: v, label: v.replace('x', '×'), tip: '' }));
    if (!r.sol) P.by.light.opts = P.by.light.opts.filter(o => o.id !== 'sol');

    found = null;
    if (!r.found) return;
    const c = r.choices;
    if (c.textures === 'yours') c.textures = YOURS_MIP;
    offer('textures', c.textures, r.yours.textures);
    offer('filter', c.filter, r.yours.filter);
    offer('shader', c.shader, r.yours.shader);
    offer('farz', c.farz, r.yours.farz);
    offer('ext', c.ext, r.yours.ext);
    found = c;
  }

  // the choices as the Rust side takes them
  function choices(s) {
    const { fresh, now, hz, ...rest } = s;
    if (rest.textures === YOURS_MIP) rest.textures = 'yours';
    return rest;
  }

  // what an install of `s` writes, in plain words: the list behind the line under the headline
  P.plan = s => {
    const on = P.mods.filter(m => s.mods[m.name]).map(m => m.name), extra = [], l = id => P.label(s, id);
    if (s.low === 'on') extra.push('Low detail map');
    if (s.light === 'brighter') extra.push('Brighter lighting');
    if (s.voice < 100) extra.push(`Hero voices at ${s.voice}%`);
    const colours = (sol.find(c => c[0] === s.solc) || ['', ''])[1];
    const screen = [['Resolution', l('res') + (s.res === 'keep' ? ', kept' : '')], ...(s.hz ? [['Refresh rate', `${s.hz} Hz, kept`]] : []), ['Field of view', l('fov')],
      ['Processor type', l('cpu')], ['Draw distance', l('farz')], ['Map extents', l('ext')],
      ...(s.own.fps === undefined ? [] : [['FPS limit', s.own.fps ? `${P.fpsLimit}, yours` : 'none']])];
    return {
      on, extra, kept: P.skins.filter(k => s.skins[k.name]), gone: P.skins.filter(k => s.skins[k.name] === false), count: on.length + extra.length,
      screen,
      look: [['Graphics', l('preset')], ['Mip bias', l('textures')], ['Filtering', l('filter')], ['Shader detail', l('shader')],
        ['Lighting', s.light === 'sol' ? `Project Sol ${s.solv}, ${P.by.solc.opts.length ? l('solc') : colours}` : l('light')],
        ['Snow', s.low === 'on' ? l('snow') : "The game's own"], ['Hideout fix', l('hide')]],
      fight: [['Headshot flash', l('flash')], ['Outline width', l('thick')], ['IAD keybind', l('bind')]]
    };
  };

  const call = (name, args) => invoke(name, args).catch(e => console.error(e));

  /* ---------- updates: Rust looks, downloads and checks; this passes on what it says ---------- */
  const clock = () => new Date().toTimeString().slice(0, 5);
  const tell = u => window.APP.update({ at: clock(), ...u });
  // a new pack is read in one go, and never while an install runs
  let reading = Promise.resolve(), installing = false, waiting = null;
  function takePack(u) {
    if (installing) { waiting = u; return; }
    reading = reading.then(async () => {
      try {
        await invoke('use_pack');
        await load();
        tell(u);
      } catch (e) {
        tell({ state: 'failed', why: `The new pack could not be read. ${e}` });
      }
    });
  }

  window.HOST = {
    async check() {
      const events = new window.__TAURI__.core.Channel();
      events.onmessage = u => u.state === 'pack' ? takePack(u) : tell(u);
      try {
        await invoke('check', { events });
      } catch (e) {
        tell({ state: 'failed', why: String(e) });
      }
    },
    // the app ends if the new version's window comes up; `picks` is what is picked right now
    async restart(picks) {
      try {
        await invoke('restart', { picks });
      } catch (e) {
        tell({ state: 'failed', why: String(e) });
      }
    },
    picks() { const p = about.picks; about.picks = null; return p; },
    seen: () => { call('seen'); },

    read: () => found && JSON.parse(JSON.stringify(found)),
    height: px => { call('fit_height', { height: px }); },
    minimise: () => { call('minimise'); },
    close: () => { call('close'); },
    open: what => { call('open_path', { which: what }); },
    async chooseFolder() {
      try {
        if (!await invoke('choose_folder')) return false;
        await load();
        return !!found;
      } catch (e) {
        console.error(e);
        return false;
      }
    },
    async install(setup, step) {
      await reading;
      installing = true;
      try {
        return await run(setup, step);
      } finally {
        installing = false;
        // one that arrived meanwhile is reported after the finished screen is there
        if (waiting) { const u = waiting; waiting = null; setTimeout(takePack, 900, u); }
      }
    }
  };

  async function run(setup, step) {
    const channel = new window.__TAURI__.core.Channel();
    let share = 0;
    channel.onmessage = x => { share = Math.max(share, x.share); step(x.name, share, 300); };
    let r;
    try {
      r = await invoke('install', { choices: choices(setup), steps: channel });
    } catch (e) {
      return { ok: false, title: 'Nothing was changed', why: String(e) };
    }
    if (!r.ok) return r;
    // read what is in the game now: the own mods that are left may be named differently than before
    const practice = P.doneTitle;
    try {
      await load();
      const skins = window.APP.s.skins;
      for (const name of Object.keys(skins)) delete skins[name];
      for (const k of P.skins) skins[k.name] = true;
    } catch (e) {
      console.error(e);
    }
    P.doneTitle = practice;
    P.doneText = r.notes.length ? `${r.notes.map(esc).join(' ')} <button class="link" data-act="backup">Your old files are in the backup</button>` : '';
    return r;
  }

  document.addEventListener('contextmenu', e => e.preventDefault());

  const painted = stage => requestAnimationFrame(() => requestAnimationFrame(() => call('painted', { stage })));

  async function start() {
    painted('page');
    try {
      about = await invoke('about');
      await load();
    } catch (e) {
      document.querySelector('h1').textContent = 'The pack could not be read';
      document.querySelector('#sub').textContent = String(e);
      document.querySelector('#go').hidden = true;
      document.querySelectorAll('[data-win]').forEach(b => b.addEventListener('click', () => window.HOST[b.dataset.win]()));
      return;
    }
    const script = document.createElement('script');
    script.src = 'app.js';   // starts once the setup is known
    script.onload = async () => {
      painted('ready');
      const want = await invoke('opening');
      if (!want) return;
      await document.fonts.ready;
      const button = want === 'install' ? document.querySelector('#go')
        : want === 'plan' ? document.querySelector('[data-act=plan]')
        : want === 'about' ? document.querySelector('#about')
        : document.querySelector(`nav [data-t="${want}"]`);
      if (button) button.click();
    };
    document.body.append(script);
  }
  start();
})();
