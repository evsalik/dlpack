// The window's side of the app. It reads this PC's setup and installs through Tauri commands, and hands both to
// the design in the shape it expects. The installer itself is in Rust; nothing here touches a file.
(() => {
  const P = window.PACK, invoke = window.__TAURI__.core.invoke;
  const esc = t => String(t).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  // the design's own list and rows, to start from again on every read
  const designMods = P.mods.map(m => ({ ...m }));
  const designRows = P.settings.map(d => ({ rec: undefined, ...d, opts: d.opts.slice() }));   // with every key: a later pack may not have what this one put there
  const designOpts = Object.fromEntries(designRows.map(d => [d.id, d.opts]));
  // text from the pack that goes into the page's HTML: no markup of its own
  const plain = t => String(t).replace(/[<>"]/g, '');
  // the map rows belong to a mod each, though they are choices of their own
  let rowMod = { low: 'Low detail map', light: 'Brighter lighting', voice: 'Voice lines' };
  const YOURS_MIP = -1;   // the design holds mip bias as a number; -1 stands for a value the pack has no step for
  let found = null, last = null, sol = [], about = { version: '', appNews: [], updatedFrom: '', picks: null };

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
    d.opts.push({ id: value, label, tip: d.see ? 'as you have it now.' : 'As you have it now.' });
  }

  // a figure as a label, '' for none: "-6%"
  const percent = n => { const x = Math.round(n * 10) / 10; return x ? `${x > 0 ? '+' : ''}${x}%` : ''; };

  // The figures of the choices in a row, all from the pack: what was measured as nothing has none. The design's stand only where the pack says nothing at all.
  function figures(r) {
    const row = P.by, label = (n, measured) => (n = percent(n)) && (measured ? n : '~' + n);
    P.measured = r.measured !== null;
    P.source = r.measured || "From CompLock's tests and our estimate for the settings, not measured on this PC";
    // what the pack gives no figure for counts nothing, as in gain.rs
    const given = k => (r.estimate || {})[k], known = k => Number.isFinite(given(k)) && given(k) > -100;
    for (const k of Object.keys(P.estimate)) P.estimate[k] = known(k) ? given(k) : 0;
    P.figures = r.figures;
    if (known('farz') || known('ext')) row.farz.opts = row.farz.opts.map(o => o.id === '6000' ? { ...o, fps: label(P.estimate.farz + P.estimate.ext) } : o);
    for (const [id, all] of Object.entries(r.rowFigures)) {
      row[id].opts = row[id].opts.map(o => {
        const f = all[o.id];
        // a text that says it in words is for a pack without a number
        return f === undefined ? o : { ...o, fps: label(f.fps, f.measured), cost: f.fps, measured: f.measured, tip: o.tip.replace(/ (Most FPS|FPS not measured)\.$/, '') };
      });
    }
    // a switch has room for one figure: what having it on does. The Hideout fix is the only one with choices that have figures
    const [on, off] = ['on', 'off'].map(k => 1 + (row.hide.opts.find(o => o.id === k).cost || 0) / 100);
    row.hide.fps = label(100 * (on / off - 1), true);
    // a preset is its three parts
    row.preset.opts = row.preset.opts.map(o => {
      const parts = Object.entries(P.PRESETS[o.id]).map(([id, v]) => row[id].opts.find(x => x.id === v)).filter(x => x && x.cost);
      return { ...o, fps: label(100 * (parts.reduce((f, x) => f * (1 + x.cost / 100), 1) - 1), parts.every(x => x.measured)) };
    });
  }

  // The rows as the pack describes them. Without a description (an older pack) the design's stand.
  function rows(r) {
    for (const id of Object.keys(P.by)) if (!designOpts[id]) delete P.by[id];
    P.settings.splice(0, P.settings.length, ...designRows.map(d => Object.assign(P.by[d.id], d, { opts: d.opts.slice() })));
    // what the pack hides for FPS, a switch each, behind the draw distance
    const switches = (r.switches || []).map(x => ({
      id: `see-${plain(x.id)}`, see: x.id, topic: 'graphics', name: plain(x.name), about: x.tip, start: 'off', rec: 'off', toggle: true, cost: x.fps || 0,
      fps: Number.isFinite(x.fps) ? percent(x.fps) || '0' : undefined, opts: [{ id: 'off', label: 'Off', tip: x.off }, { id: 'on', label: 'On', tip: x.on }]
    }));
    for (const d of switches) P.by[d.id] = d;
    P.settings.splice(P.settings.indexOf(P.by.farz) + 1, 0, ...switches);

    const named = m => designMods.find(x => x.name === m.name);
    P.mods.splice(0, P.mods.length, ...r.mods.map(m => {
      // a pack that says which tab a mod is in also says its group and its text
      const d = m.tab === undefined && named(m);
      return { name: m.name, group: d ? d.group : m.group, tip: d ? d.tip : m.tip, fps: plain(m.fps), old: r.old.includes(m.name), tab: m.tab || 'mods',
        about: m.about, start: m.start, rec: m.recommended ?? undefined, at: m.at };
    }));

    rowMod = { low: 'Low detail map', light: 'Brighter lighting', voice: 'Voice lines' };
    for (const c of r.choiceMods || []) {
      const num = c.id === 'voice';   // the voice volume is a number everywhere
      const start = num ? +c.rec : c.rec;
      const given = {
        name: plain(c.name), about: c.about || '', more: c.more, start, rec: c.recommended ? start : undefined,
        opts: c.options.map(o => ({ id: num ? +o.id : plain(o.id), label: plain(o.label), tip: o.tip || '', fps: o.fps && !/^[~+-]*0%?$/.test(o.fps) ? plain(o.fps) : undefined }))
      };
      let d = P.by[c.id];
      if (!d) {
        d = { id: plain(c.id), generic: true, topic: 'mods', group: 'qol', mod: c.mod };
        P.settings.push(d);
        P.by[d.id] = d;
      }
      Object.assign(d, given, { topic: c.tab || d.topic, group: c.group || d.group });
      if (d.mod) d.mod = c.mod; else rowMod[c.id] = c.mod;
    }
    for (const name of Object.keys(P.asChoice)) delete P.asChoice[name];
    for (const d of P.settings) if (d.mod) P.asChoice[d.mod] = d.id;

    const { low, light } = r.mapMods, row = P.by;
    figures(r);
    if (low.name) rowMod.low = low.name;
    if (light.name) rowMod.light = light.name;
    row.light.opts = row.light.opts.map(o => o.id === 'brighter' ? { ...o, tip: light.about || o.tip, fps: light.fps === null ? o.fps : light.fps === '0' ? '' : plain(light.fps) } : o);
    if (low.fps !== null) row.low.fps = plain(low.fps);
    row.low.more = low.about;
    row.low.old = r.old.includes(rowMod.low);
    if (light.recommended) row.light.rec = row.light.start;
    if (low.recommended) row.low.rec = row.low.start;
    // the rows that are no mod: nothing recommended, or a range where the value is a number. Anything else is for a later app
    for (const [id, x] of Object.entries(r.rows || {})) {
      const d = designOpts[id] && row[id], to = x && x.recommended;
      if (!d) continue;
      if (to === false) d.rec = undefined;
      else if (id === 'fov' && Array.isArray(to) && to.length === 2 && to.every(Number.isFinite) && to[0] < to[1]) d.rec = to;
    }
    row.solc.about = r.solColorsAbout || row.solc.about;
  }

  // Reads the setup. False when there is nothing to read yet: the mods are still to be downloaded.
  async function load() {
    const r = await invoke('setup');
    if (!r) return false;
    rows(r);
    P.skins = r.skins;
    P.version = r.practice ? `${about.version} · Practice` : about.version;
    P.pack = r.pack;
    P.packInGame = r.packInGame;
    P.fpsNow = r.fpsNow;   // what the game has now against the plain game, a share. null: nothing of the pack is in it
    P.newer = r.newer;
    P.solStale = r.solStale;   // a Sol map in the game is for an older version of the game's map
    P.whatsNew = r.whatsNew || [];
    P.updatedFrom = about.updatedFrom;
    P.NEWS = { app: about.appNews, pack: r.changelog };   // [version, [line, line], day], newest first
    P.path = r.path;
    P.backup = r.backup;
    P.fpsLimit = r.fpsLimit;
    P.busyText = r.practice ? 'A practice copy. Your game is not touched.' : '';
    P.doneTitle = r.practice ? 'Practice install done' : '';
    P.doneText = '';
    sol = r.solColors;

    offered('solv', r.solVersions, v => ({ id: v, label: esc(v), tip: `Project Sol ${v}.` }));
    const colour = c => ({ id: c.id, label: esc(c.name), tip: c.tip || `${c.name}.` });
    // a pack that explains the row has words for players in it, before that the design's are better
    if (r.solColorsAbout) P.by.solc.opts = r.solColors.map(colour);
    else offered('solc', r.solColors.map(c => c.id), v => colour(r.solColors.find(c => c.id === v)));
    const sizes = r.resolutions;
    offered('res', sizes.length ? ['keep', ...sizes, 'custom'] : [], v => ({ id: v, label: v.replace('x', '×'), tip: '' }));
    if (!r.sol) P.by.light.opts = P.by.light.opts.filter(o => o.id !== 'sol');

    found = last = null;
    if (!r.found) return true;
    last = r.lastPicks;
    const c = r.choices;
    if (c.textures === 'yours') c.textures = YOURS_MIP;
    offer('textures', c.textures, r.yours.textures);
    offer('filter', c.filter, r.yours.filter);
    offer('shader', c.shader, r.yours.shader);
    offer('farz', c.farz, r.yours.farz);
    // lines of the player's own are neither off nor on: such a switch is a row of choices until one is picked
    for (const d of P.settings) if (d.see && c.see[d.see] === 'yours') { offer(d.id, 'yours'); d.toggle = false; }
    found = c;
    return true;
  }

  // the choices as the Rust side takes them
  function choices(s) {
    const { fresh, now, hz, dropped, touched, ...rest } = s;
    if (rest.textures === YOURS_MIP) rest.textures = 'yours';
    return rest;
  }

  // what an install of `s` writes, in plain words: the list behind the line under the headline
  P.plan = s => {
    const on = P.mods.filter(m => s.mods[m.name]).map(m => m.name), extra = [], l = id => P.label(s, id);
    if (s.low === 'on') extra.push('Low detail map');
    if (s.light === 'brighter') extra.push('Brighter lighting');
    if (s.voice < 100) extra.push(`Hero voices at ${s.voice}%`);
    const colours = (sol.find(c => c.id === s.solc) || { name: '' }).name;
    const screen = [['Resolution', l('res') + (s.res === 'keep' ? ', kept' : '')], ...(s.hz ? [['Refresh rate', `${s.hz} Hz, kept`]] : []), ['Field of view', l('fov')],
      ['Processor type', l('cpu')], ['Draw distance', l('farz')],
      ...(s.own.fps === undefined ? [] : [['FPS limit', s.own.fps ? `${P.fpsLimit}, yours` : 'none']])];
    return {
      on, extra, kept: P.skins.filter(k => s.skins[k.name]), gone: P.skins.filter(k => s.skins[k.name] === false), count: on.length + extra.length,
      screen,
      look: [['Graphics', l('preset')], ['Mip bias', l('textures')], ['Filtering', l('filter')], ['Shader detail', l('shader')],
        ['Lighting', s.light === 'sol' ? `Project Sol ${s.solv}, ${P.by.solc.opts.length ? l('solc') : colours}` : l('light')],
        ['Snow', s.low === 'on' ? l('snow') : "The game's own"], ['Hideout fix', l('hide')], ...P.settings.filter(d => d.see && P.value(s, d.id) !== 'off').map(d => [d.name, l(d.id)])],
      fight: [['Headshot flash', l('flash')], ['Outline width', l('thick')], ['IAD keybind', l('bind')], ...P.settings.filter(d => d.generic).map(d => [d.name, l(d.id)])]
    };
  };

  const call = (name, args) => invoke(name, args).catch(e => console.error(e));

  // The window follows the page, and while rows open it is asked once a frame. One call is under way at a time: what
  // is wanted meanwhile goes when it returns, and only the newest height counts, so the window never falls behind.
  // A taller page gets its room at once. A shorter one has to be on the screen first, or the window would cut off its
  // last line: the old height counts until the frame after it (`drawn`: this frame already draws it, a click comes
  // before one) and for the moment Windows needs to show it.
  const SHOWN = 4, wants = [], most = () => Math.max(...wants);
  const after = (frames, then) => frames ? requestAnimationFrame(() => after(frames - 1, then)) : setTimeout(then, SHOWN);
  let sizing = false;
  function height(px, drawn) {
    const old = wants.at(-1);
    wants.push(px);
    if (old !== undefined) {
      after(drawn ? 1 : 2, () => {
        const before = most();
        wants.splice(wants.indexOf(old), 1);
        if (most() !== before) size();
      });
    }
    size();
  }
  async function size() {
    if (sizing) return;
    sizing = true;
    let sent;
    do {
      sent = most();
      await call('fit_height', { height: sent });
    } while (most() !== sent);
    sizing = false;
  }

  // Picks that are not in the game yet are kept for the next start: a moment after the last change, so that a slider
  // writes once. Closing, installing and another folder don't wait for that moment.
  let unkept = null, soon = 0, keeping = Promise.resolve();
  function keep(picks) {
    // an own mod is known by its name here, and another one may have that name next time
    const files = picks && picks.skins && Object.fromEntries(P.skins.filter(k => k.name in picks.skins).map(k => [k.name, k.file]));
    unkept = { picks: picks && { ...picks, files } };
    clearTimeout(soon);
    soon = setTimeout(kept, 400);
  }
  function kept() {
    clearTimeout(soon);
    if (unkept) { const x = unkept; unkept = null; keeping = keeping.then(() => call('keep_picks', x)); }
    return keeping;
  }
  function lastPicks() {
    if (!last) return null;
    const { files = {}, ...picks } = last;
    return { ...picks, skins: Object.fromEntries(Object.entries(picks.skins || {}).filter(([name]) => P.skins.some(k => k.name === name && k.file === files[name]))) };
  }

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

  // the first download's events are passed on in order; the window reads the setup when there is something to read
  function fetchPack(on) {
    const events = new window.__TAURI__.core.Channel();
    let turn = Promise.resolve();
    const pass = ev => {
      turn = turn.then(async () => {
        if (ev.state === 'view' || ev.state === 'ready') {
          try {
            if (!await load()) throw new Error('The downloaded mods could not be read.');
          } catch (e) {
            ev = { state: 'failed', why: String(e.message ?? e) };
          }
        }
        on(ev);
      }).catch(e => console.error(e));
    };
    events.onmessage = pass;
    invoke('fetch', { events }).catch(e => pass({ state: 'failed', why: String(e) }));
  }

  let waits = 0;   // the number of the newest wait for the game

  window.HOST = {
    empty: false,   // true at the start when no mods are on this PC yet
    fetch: fetchPack,
    rowMod: id => (P.by[id] && P.by[id].mod) || rowMod[id],
    // `asked`: a press of the round arrow. It gets the newest lists, not the copies GitHub keeps for some minutes;
    // the page's own checks (on start, after a download) leave it out.
    async check(asked) {
      const pressed = asked === true || window.event?.type === 'click';
      const events = new window.__TAURI__.core.Channel();
      events.onmessage = u => u.state === 'pack' ? takePack(u) : tell(u);
      try {
        await invoke('check', { events, asked: pressed });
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

    keep, last: lastPicks,   // see app.js, "picks that are not in the game yet"
    read: () => found && JSON.parse(JSON.stringify(found)),
    height,
    minimise: () => { call('minimise'); },
    close: async () => { await Promise.race([kept(), new Promise(r => setTimeout(r, 1000))]); call('close'); },
    open: what => { call('open_path', { which: what }); },
    // puts the app into the Start menu or takes it out. False when Windows didn't allow it
    async startMenu(on) {
      try {
        P.startMenu = await invoke('set_start_menu', { on });
        return true;
      } catch (e) {
        console.error(e);
        return false;
      }
    },
    // The clipboard. False or null when Windows doesn't let the page at it.
    async copy(text) {
      try {
        await navigator.clipboard.writeText(text);
        return true;
      } catch (e) {
        console.error(e);
        return false;
      }
    },
    // what somebody who helps needs to know, without names. `said` is what the window says; Rust adds the rest
    async details(said) {
      try {
        return await window.HOST.copy(await invoke('details', { said }));
      } catch (e) {
        console.error(e);
        return false;
      }
    },
    async pasted() {
      try {
        return await navigator.clipboard.readText();
      } catch (e) {
        console.error(e);
        return null;
      }
    },
    // true, false when nothing was picked, or why the picked folder is not the game's
    async chooseFolder() {
      await kept();
      try {
        if (!await invoke('choose_folder')) return false;
        await load();
        return !!found;
      } catch (e) {
        return String(e);
      }
    },
    // what can be undone, taken out and cleaned up; null when it can't be read. Rust compares files for it: up to a second
    goingBack: () => invoke('going_back').catch(e => { console.error(e); return null; }),
    undo: step => back('undo', {}, step),
    remove: (own, step) => back('remove', { own }, step),
    cleanBackups: names => invoke('clean_backups', { names }).catch(e => ({ removed: 0, freed: 0, left: names.length, why: String(e) })),
    // starts Steam's own check. '' or why it did not
    steamCheck: () => invoke('steam_check').then(() => '', String),
    // Resolves to true once Deadlock is closed, at once when it isn't running, or to false when the wait was called off.
    // `on` is called if there is something to wait for. `seen`: an install, an undo or a removal has just found the game running.
    async gameClosed(on, seen) {
      const turn = ++waits;
      try {
        if (seen || await invoke('game_running')) {
          on();
          if (!await invoke('wait_for_game', { turn })) return false;
        }
      } catch (e) {
        console.error(e);
        await new Promise(r => setTimeout(r, 2000));   // the install looks for the game itself, so it may go on
      }
      await reading;   // a pack that came in meanwhile is the one that is installed
      return true;
    },
    stopWaiting: () => { call('stop_waiting', { turn: waits }); },
    async install(setup, step) {
      await reading;
      await kept();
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

  // Undo and remove: Rust answers as for an install, and the game is read again afterwards
  async function back(name, args, step) {
    await reading;
    installing = true;
    const channel = new window.__TAURI__.core.Channel();
    let share = 0;
    channel.onmessage = x => { share = Math.max(share, x.share); step(x.name, share, 300); };
    try {
      const r = await invoke(name, { ...args, steps: channel });
      if (r.ok) {
        P.gain = null;
        await load().catch(e => console.error(e));
      }
      return r;
    } catch (e) {
      return { ok: false, title: 'Nothing was changed', why: String(e), fault: true };
    } finally {
      installing = false;
      if (waiting) { const u = waiting; waiting = null; setTimeout(takePack, 900, u); }
    }
  }

  async function run(setup, step) {
    const channel = new window.__TAURI__.core.Channel();
    let share = 0;
    channel.onmessage = x => { share = Math.max(share, x.share); step(x.name, share, 300, x.left); };
    P.gain = null;
    let r;
    try {
      r = await invoke('install', { choices: choices(setup), steps: channel });
    } catch (e) {
      return { ok: false, title: 'Nothing was changed', why: String(e), fault: true };
    }
    if (!r.ok) {
      // the saved mods may have turned out damaged and been thrown away: then they are fetched again first
      try {
        r.lost = !!r.refetch || !await invoke('setup');
      } catch (e) {
        console.error(e);
      }
      return r;
    }
    startMenu();   // the first install makes the entry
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
    // what the game gains now and what this install changed, by the pack's figures (see gain.rs)
    P.gain = r.gain || null;
    P.doneText = r.notes.length ? `${r.notes.map(esc).join(' ')} <button class="link" data-act="backup">Your old files are in the backup</button>` : '';
    return r;
  }

  // whether the app is in the Start menu: 'in', 'out', or null where the versions panel says nothing about it
  async function startMenu() { P.startMenu = await call('start_menu') || null; }

  document.addEventListener('contextmenu', e => e.preventDefault());

  const painted = stage => requestAnimationFrame(() => requestAnimationFrame(() => call('painted', { stage })));

  async function start() {
    painted('page');
    try {
      about = await invoke('about');
      if (about.framed) document.body.dataset.framed = '';   // Windows draws the window's edge
      if (!await load()) {
        window.HOST.empty = true;
        P.version = about.version;
        P.updatedFrom = about.updatedFrom;
        P.NEWS = { app: about.appNews, pack: [] };
      }
    } catch (e) {
      const title = 'The pack could not be read', sub = document.querySelector('#sub'), copy = document.createElement('button');
      document.querySelector('h1').textContent = title;
      sub.textContent = `${e} `;
      copy.className = 'link';
      copy.textContent = 'Copy details';
      copy.onclick = async () => { copy.textContent = await window.HOST.details(`${title}. ${e}`) ? 'Copied' : 'Could not copy'; };
      sub.append(copy);
      document.querySelector('#go').hidden = true;
      const main = document.querySelector('main');
      height(main.offsetTop + main.offsetHeight + 28);
      document.querySelectorAll('[data-win]').forEach(b => b.addEventListener('click', () => window.HOST[b.dataset.win]()));
      return;
    }
    const script = document.createElement('script');
    script.src = 'app.js';   // starts once the setup is known
    script.onload = async () => {
      painted('ready');
      await startMenu();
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
