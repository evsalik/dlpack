// The app window. Plain DOM, no framework. `s` is the setup as picked, `was` is what is in the game now.
// shared/model.js says what each setting is, host.js is the world outside.
// A panel is built once when it opens. sync() then only updates what changed, so plates and switches slide on their own.
{
const P = window.PACK, HOST = window.HOST, $ = q => document.querySelector(q), $$ = (q, r = document) => [...r.querySelectorAll(q)];
const body = document.body, nav = $('nav'), line = $('#line'), panel = $('#panel'), rows = $('#rows'), hint = $('#hint'), go = $('#go');
const esc = t => String(t).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c])), copy = x => JSON.parse(JSON.stringify(x));
const byKey = document.documentElement.classList; for (const [n, on] of [['keydown', true], ['pointerdown', false]]) addEventListener(n, () => byKey.toggle('keys', on), true);   // a key press changes things at once, see app.css
// the ring around what has the focus is for people who walk through the window with keys. Chrome also shows it after a mouse click as soon as any key is pressed, Shift for a screenshot is enough
for (const n of ['keydown', 'pointerdown']) addEventListener(n, e => { if (n === 'pointerdown') byKey.remove('walk'); else if (/^(Tab|Arrow|Home|End|Page)/.test(e.key)) byKey.add('walk'); }, true);
const move = (e, from, ms = 180) => byKey.contains('keys') || e.animate([from, {}], { duration: ms, easing: 'cubic-bezier(.22,1,.36,1)' });
const FINE = ['textures', 'filter', 'shader', 'cpu', 'farz'], isFine = id => FINE.includes(id) || !!P.by[id].see;   // behind "Fine-tune", with the switches for what the pack hides
let s, was, aside = null, state, open = null, older = 0, fine = false, group = 'fps', led = false, why = '', ended = '', noLog = false, fault = false, mixed = false, undoable = false, run = 0, raf = 0;
// the first start, until the mods are on this PC: share of the download, the mods still coming, whether the setup can be read already, what went wrong
const nothing = () => ({ view: false, share: 0, pending: [], size: 0, problem: null });
// a typed number outside these is not taken. `refused` is the row that says so, until something is typed there again
const LIMITS = { fov: [1.6, 3], res: [480, 16384] }, limits = id => `${LIMITS[id][0]} to ${LIMITS[id][1]} only`, allowed = (id, v) => v >= LIMITS[id][0] && v <= LIMITS[id][1]; let refused = '';
let given = null, swap = null;   // the setup that was pasted last, and what it took the place of
let turned = null;   // what the last install changed, for the finished screen
let first = HOST.empty ? nothing() : null, trying = 0, tries = 0, brought = '';   // trying: when Try again was pressed. brought: what the last install put in the game
// `x` is the setup as read from the game. A key it leaves out is something this player's pack didn't have yet: that starts as on a first install and is marked "New"
const full = x => { const { now, res, cw, ch } = { ...P.empty(), ...x }, r = P.empty({ now, res, cw, ch }); return { ...r, ...x, fresh: !!x.fresh, mods: { ...r.mods, ...x.mods }, see: { ...r.see, ...x.see }, options: { ...r.options, ...x.options } }; };
const take = x => { s = full(x); was = x.fresh || x.dropped ? null : copy(x); read = copy(x); aside = swap = null; last = false; };   // `dropped`: the game loads none of the pack, so nothing of it is in the game
const notes = (...l) => l.filter(Boolean).map(t => `<span>${t}</span>`).join('');
const isNew = id => { const d = P.by[id]; return !!was && !(d && d.see) && (!d ? !(id in was.mods) : d.mod ? !(d.mod in was.mods) : !d.only && id !== 'preset' && !(id in was)); };
const inGame = id => was && !isNew(id) && P.usable(was, id) ? String(P.value(was, id)) : null;   // the choice that is in the game now
// picks from an app before this one: a switch it didn't know stands as it is in the game, its row for the map extents is gone
const seeing = ({ ext, ...x }) => { const now = HOST.read() || {}; return { ...x, dropped: x.dropped ?? now.dropped, see: { ...now.see, ...x.see } }; };
let kept = null;   // what was picked before the app restarted into this version
/* picks that are not in the game yet: HOST.keep() gets them after every change, the next start finds them in HOST.last() */
let read, last = false, sent = 'null';   // read: the setup as it was read, without any picks. last: picks from the last start are in `s`
const OWN = ['fresh', 'now', 'hz', 'dropped'];   // what a setup says besides the picks
const follows = name => s.fresh && !s.touched[name] && ((P.mods.find(m => m.name === name) || {}).at || []).length > 0;   // that switch goes with the resolution, nobody picked it
function unsaved() {
  const from = full(read), out = {};
  for (const [k, v] of Object.entries(s)) { if (OWN.includes(k) || k === 'touched') continue;
    if (v && typeof v === 'object') { const l = Object.entries(v).filter(([j, x]) => x !== (from[k] || {})[j] && !(k === 'mods' && follows(j))); if (l.length) out[k] = Object.fromEntries(l); } else if (v !== from[k]) out[k] = v; }
  return Object.keys(out).length ? out : null;
}
function keep() {
  if (!/ready|failed|done/.test(state)) return; const x = unsaved(), t = JSON.stringify(x); if (!x) last = false;
  if (t !== sent) { sent = t; if (HOST.keep) HOST.keep(x); }
}
// brings them back, as far as they can still be picked
function recall() {
  const x = HOST.last && HOST.last(); if (!x) return; sent = ''; const out = {}, some = (o, ok) => Object.fromEntries(Object.entries(o || {}).filter(([k, v]) => ok(k, v))), yes = v => typeof v === 'boolean';
  for (const [k, v] of Object.entries(x)) { const o = P.by[k] && !P.by[k].generic && opt(P.by[k], v); if (o) out[k] = o.id; else if (k === 'fov' && allowed('fov', v) || /^c[wh]$/.test(k) && allowed('res', +v)) out[k] = v; }
  out.mods = some(x.mods, (k, v) => yes(v) && k in s.mods); out.skins = some(x.skins, (k, v) => yes(v) && k in s.skins); out.own = some(x.own, (k, v) => yes(v) && k in s.own);
  out.options = some(x.options, (k, v) => P.settings.some(d => d.generic && d.mod === k && opt(d, v)));
  out.see = some(x.see, (k, v) => k in s.see && P.by['see-' + k] && opt(P.by['see-' + k], v));
  out.touched = Object.fromEntries(Object.keys(out.mods).map(k => [k, true])); s = merge(out, {}, s); last = !!unsaved();
}
// "Drop them": the setup as it was read
function forget() { s = full(read); aside = null; last = false; sync(); move($('h1'), { opacity: 0, transform: 'translateY(4px)' }); if (byKey.contains('keys')) go.focus(); }
const begin = () => { const found = HOST.read(); kept = HOST.picks(); take(found || P.empty()); if (kept) s = full(seeing(kept)); else if (found) recall(); state = first ? 'getting' : found ? 'ready' : 'lost'; };

/* ---------- what differs from the recommended setup ---------- */
const skinsOff = (x = s) => kinds(Object.keys(x.skins).filter(k => !x.skins[k]));
// mods without a name of their own are called "HUD, 3 files", the second one like it "HUD, 3 files 2". In a list with commas: one "HUD (6 files)" for all of that kind
const kinds = names => { const n = {}; return names.map(k => { const [, kind, files] = k.match(/^(.+), (\d+) files?( \d+)?$/) || []; if (!kind) return k; const seen = kind in n; n[kind] = (n[kind] || 0) + +files; return seen ? null : { kind }; })
  .filter(Boolean).map(k => k.kind ? `${k.kind} (${n[k.kind]} file${n[k.kind] > 1 ? 's' : ''})` : k); };
const tabOf = m => m.tab || 'mods';
const mine = t => [...P.changes(s).filter(id => P.by[id].topic === t).map(id => `${P.by[id].name}: ${P.label(s, id)}`), ...P.off(s).filter(m => tabOf(m) === t).map(m => m.name + ' off'), ...P.added(s).filter(m => tabOf(m) === t).map(m => m.name + ' on'), ...(t === 'yours' ? skinsOff().map(k => k + ' off') : [])];
// a mustard dot = something new in here that hasn't been on the screen yet. It goes when its tab or its kind of mod is left again; the word "New" stays in the row until the install.
// `met` holds what has been seen, thing by thing, so a pack that brings something else brings the dot back
const met = new Set();
const news = (t, g) => [...P.settings.filter(d => d.topic === t && (!g || d.group === g) && isNew(d.id)), ...P.mods.filter(m => tabOf(m) === t && (!g || m.group === g) && !P.asChoice[m.name] && isNew(m.name))].map(x => x.name).filter(n => !met.has(n));
const meet = () => { for (const e of $$('[data-row],[data-mod]', rows)) if (e.offsetParent) { const id = e.dataset.row || e.dataset.mod; if (isNew(id)) met.add(e.dataset.row ? P.by[id].name : id); } };
const all = () => Object.keys(P.topicOf).flatMap(mine);

/* ---------- pieces ---------- */
const opt = (d, v) => d.opts.find(o => String(o.id) === String(v)), typed = (d, v) => typeof d.start === 'number' ? +v : v;
const OLD = 'partly outdated', BEHIND = 'Deadlock has updated a few of these files since. It still works.';
const gain = (f, none) => f === '0' ? none ? `<em>${none}</em>` : '' : f ? `<em>${f.replace('~', 'about ').replace('-', '\u2212')} FPS</em>` : '';   // none: what the row says when the figure was measured as nothing. Only where one expects FPS from it
const link = (act, t) => `<button class="link" data-act="${act}">${t}</button>`;
const COPY = link('details', 'Copy details');   // not where nothing is wrong: no connection, another install running
const row = (d, control) => `<div class="row${control.includes('class="flip"') ? '' : ' lit'}" data-row="${d.id}"${d.group && d.topic === 'mods' ? ` data-in="${d.group}"` : ''}>${control}</div>`;
const head = d => `<span class="nm" id="n-${d.id}">${d.name}<i class="get"></i><small></small></span>`;
const choice = (d, o) => { const [name, note] = String(o.label).split(/ (?=lowest$|highest$)/); return `<button role="radio"${d.rec !== undefined && P.good(d, o.id) ? ' class="rec"' : ''} data-id="${d.id}" data-v="${o.id}">${o.id === 'keep' ? esc(s.now) : name}${note ? `<em>${note}</em>` : ''}${gain(o.fps)}</button>`; };
const choices = d => `<div class="seg" role="radiogroup" aria-labelledby="n-${d.id}"><i></i>${d.opts.filter(o => d.id !== 'res' || o.id.replace('x', '×') !== s.now).map(o => choice(d, o)).join('')}</div>`;   // no size twice
const seg = id => row(P.by[id], head(P.by[id]) + choices(P.by[id]) + (P.by[id].explained ? does(P.by[id].about, 'always') : P.by[id].topic === 'mods' ? does(tellOf(P.by[id])) : ''));
const tellOf = d => (P.mods.find(m => m.name === d.mod) || {}).tip || d.about;
const does = (t, always = '') => t ? `<span class="what ${always}">${esc(t)}</span>` : '';   // one line on what a mod does, only seen after "What they do". `always`: a row that needs its explanation
const flip = (attr, name, fps, note, text, none) => `<button class="flip" role="switch" ${attr}><span class="nm">${esc(name)}<i class="get"></i><small>${notes(note)}</small>${does(text)}</span>${gain(fps, none)}<i class="sw"></i></button>`;
const track = input => `<span class="track"><span class="fill"><span></span></span><i class="ring"></i><i class="best"></i>${input}<i class="knob"></i></span>`;   // a slider carries the same two marks as the choices, a recommended range the same line as they do
const tog = id => row(P.by[id], flip(`data-tog="${id}"`, P.by[id].name, P.by[id].fps, P.by[id].old && OLD, '', P.by[id].see ? 'no FPS cost' : 'no FPS gain'));
const only = (html, attr = '', cls = '') => `<div class="row ${cls}" ${attr}>${html}</div>`;
const box = (attr, name) => `<input class="box" ${attr} inputmode="decimal" aria-label="${name}">`;
const say = (name, t, extra = '', cls = '') => `<div class="say ${cls}"><b>${name}</b><span>${t}${extra}</span></div>`;
// the most files one of the pack's mods shares with this one
const shared = note => { const n = Math.max(0, ...(note.match(/\d+(?= shared)/g) || [])); return n ? `${n} shared file${n > 1 ? 's' : ''}` : ''; };
// the rows the pack puts into a tab: its mods that are a choice, then its mods that are a switch
const picks = t => P.settings.filter(d => d.mod && d.topic === t).map(d => seg(d.id)).join('');
const flips = t => P.mods.filter(m => !P.asChoice[m.name] && tabOf(m) === t).map(m => only(flip(`data-mod="${esc(m.name)}"`, m.name, m.fps, m.old && OLD, t === 'mods' && m.tip, m.group === 'fps' && 'no FPS gain'), t === 'mods' ? `data-in="${m.group}"` : '', t === 'mods' && m.group !== 'fps' ? 'half' : '')).join('');

const sees = () => { const l = P.settings.filter(d => d.see); return l.length ? only(l.some(d => d.fps && !d.fps.includes('-')) ? 'Show more' : 'Show more (costs FPS)', 'id="seen"', 'part') + l.map(d => d.toggle ? tog(d.id) : seg(d.id)).join('') : ''; };

const PANELS = {
  map: () => seg('light') + (P.solStale ? only("Project Sol isn't updated for this Deadlock build yet. Online matches are untested.", 'id="solnote"', 'aside') : '') + seg('solv') + seg('solc') + tog('low') + seg('snow') + tog('hide') + picks('map') + flips('map'),
  graphics: () => row(P.by.res, head(P.by.res) + choices(P.by.res) + `<div class="size"><small class="only"></small>${box('data-size="cw"', 'Width')}×${box('data-size="ch"', 'Height')}</div>`)
    + row(P.by.fov, `${head(P.by.fov)}<div class="sl">${track('<input type="range" min="1.6" max="3" step=".05" data-fov aria-labelledby="n-fov">')}${box('id="fov"', 'Field of view')}</div>`)
    + (s.own.fps === undefined ? '' : only(flip('data-own="fps"', `Keep your FPS limit of ${P.fpsLimit || 240}`))) + seg('preset') + only(link('fine', 'Fine-tune'), 'id="more"') + FINE.map(seg).join('') + sees() + picks('graphics') + flips('graphics'),
  sound: () => row(P.by.voice, `${head(P.by.voice)}<div class="sl">${track(`<input type="range" min="0" max="${P.by.voice.opts.length - 1}" data-slide="voice" aria-labelledby="n-voice">`)}<output></output></div>`) + tog('bind') + picks('sound') + flips('sound'),
  mods: () => only(`<div class="tabs" role="tablist" aria-label="Kind of mod"><i></i>${Object.entries(P.groups).map(([g, t]) => `<button role="tab" data-group="${g}">${t}</button>`).join('')}</div>${link('what', 'What they do')}${link('group', '')}`, 'id="groups"')
    + picks('mods') + flips('mods'),
  yours: () => P.skins.map(k => only(flip(`data-skin="${esc(k.name)}"`, k.name, '', shared(k.note)))).join(''),
  // only what differs from the recommended setup, and the way back to it
  plan: () => changesOf(s, 'Your picks', link('reset', 'Use everything recommended')) + (wasPicked() ? changesOf(aside.mine, 'Your old picks', link('undo', 'Put mine back'), 'past') : ''),
  // everything an install puts into the game: first what it changes in there, then what stays, sorted like the tabs. Nothing stands in both
  full: () => { const t = turns(), changes = t ? installs(t) : '', kv = l => l.map(([a, b]) => `<span class="kv">${esc(a)} <b>${esc(b)}</b></span>`).join(' '), line = (name, t) => t ? say(name, t) : '', here = id => !t || !t.ids.has(id);
    const mods = (tab, g) => [...P.settings.filter(d => d.mod && d.topic === tab && (!g || d.group === g) && here(d.id) && P.value(s, d.id) !== d.opts[0].id).map(d => { const l = P.label(s, d.id); return `${d.name} (${l[0].toLowerCase() + l.slice(1)})`; }), ...P.mods.filter(m => tabOf(m) === tab && (!g || m.group === g) && !P.asChoice[m.name] && s.mods[m.name] && here(m.name)).map(m => m.name)].map(esc).join(', ');
    const sets = tab => { const mix = P.presetOf(s) === 'mix', l = P.settings.filter(d => !d.mod && d.topic === tab && P.usable(s, d.id) && here(d.id) && !(d.toggle && P.value(s, d.id) === 'off') && (mix ? d.id !== 'preset' : !PARTS.includes(d.id))).map(d => [d.name, P.label(s, d.id) + (d.id === 'res' && !was && s.res === 'keep' ? ', kept' : '')]);
      if (tab === 'graphics' && s.hz) l.splice(1, 0, ['Refresh rate', `${s.hz} Hz${was ? '' : ', kept'}`]); if (tab === 'graphics' && s.own.fps) l.push(['Your FPS limit', String(P.fpsLimit || 240)]); const m = mods(tab); return kv(l) + (m ? `<span class="kv line"><b>${m}</b></span>` : ''); };
    const skins = kinds(P.skins.filter(k => s.skins[k.name]).map(k => k.name)).map(esc).join(', '), gone = was ? '' : skinsOff().map(esc).join(', ');
    return totalLine() + (!was ? '' : changes ? `<p class="lead">This install changes</p>${changes}<p class="lead">The rest stays as it is</p>` : '<p class="lead">Your game already has all of this</p>')
      + Object.entries(P.groups).map(([g, name]) => line(name, mods('mods', g))).join('') + ['map', 'graphics', 'sound'].map(x => line(P.topicOf[x], sets(x))).join('')
      + line('Your mods', skins) + line('To the backup', gone) + ownShare() + say('Backup', esc(P.backup)) + say('Share', link('copy', 'Copy setup') + link('paste', 'Paste setup') + (swap ? link('mine', 'Put mine back') : ''), '', 'pair'); },
  paste: () => offered(),
  // only what the next install brings: each mod that changed, with its version and its own lines. The pack's own changelog follows when its version is new
  changes: () => (P.whatsNew || []).map(m => newsOf(m.name, 'v' + m.version, m.lines, m.name in was.mods || !P.mods.some(x => x.name === m.name))).join('') + (P.pack !== P.packInGame || !(P.whatsNew || []).length ? since(P.NEWS.pack, P.packInGame).map(([v, lines]) => newsOf('Pack', v, lines, true)).join('') : ''),
  about: () => `<div class="say"><b>Updates</b><span id="upd">${status()}</span></div>` + versions()
      + (P.path ? say('Game folder', esc(P.path) + (wrong ? `<span class="kv line">${esc(wrong)}</span>` : ''), link('folder', 'Change')) : '')
      + (P.startMenu ? say('Start menu', `<span id="menu">${inMenu()}</span>`, link('menu', menuAct())) : '') + ways(),
  // once, on the first start after the app has updated itself: everything new since the version it came from
  news: () => `<p class="lead">The app is now ${esc(P.version)}${link('shut', 'Close')}</p>` + since(P.NEWS.app, P.updatedFrom).flatMap(x => x[1]).map(t => `<p class="item">${esc(t)}</p>`).join(''),
  // the finished screen: what this install changed for the FPS, big, and what the pack gives in all, small
  done: () => { const k = Object.values(s.skins).filter(Boolean).length;
    return (P.gain ? gained(P.gain) : '')
      + `<p class="facts"><span>${P.plan(s).count} mods in place</span>${k ? `<span>Your ${k} own mod${k > 1 ? 's' : ''} kept</span>` : ''}${P.gain ? against(P.gain) : ''}</p><p class="facts end"><span>${P.doneText || link('backup', 'Your old files are in the backup')}</span><span id="undone">${link('back', 'Undo this install')}</span>${link('again', 'Change something')}</p>`; },
  ask: () => ASK[ask.what][1](), went: () => wentPanel()
};

// P.startMenu comes from host.js: 'in', 'out', or nothing where the app has no say in it. The link stays where it is, only the words change
const inMenu = () => P.startMenu === 'in' ? 'Deadlock Pack is in there.' : 'Deadlock Pack is not in there.', menuAct = () => P.startMenu === 'in' ? 'Remove' : 'Add it';
async function setMenu() {
  const done = await HOST.startMenu(P.startMenu !== 'in'), t = $('#menu'); if (!t || !P.startMenu) return;
  t.textContent = done ? inMenu() : 'Windows did not allow that.'; $('[data-act=menu]').textContent = menuAct(); move(t.parentNode, { opacity: 0 });
}

// what `x` has other than recommended, line by line
function changesOf(x, name, act, cls) {
  const c = P.changes(x), off = [...P.off(x).map(m => m.name), ...skinsOff(x)], on = P.added(x).map(m => m.name), names = (w, l) => l.length ? `<span class="kv line">${w} <b>${l.map(esc).join(', ')}</b></span>` : '';
  return c.length + off.length + on.length ? say(name, c.map(id => `<span class="kv line">${P.by[id].name} <b>${esc(P.label(x, id))}</b>, recommended <b>${esc(P.recLabel(id))}</b></span>`).join('') + names('Off', off) + names('On', on), act, cls) : '';
}

// what Install changes in the game, against what is in there now. A setting that only counts with another one is part of that one. null on a first install: there everything is new
function turns() {
  if (!was) return null; const t = { from: [], on: [], off: [], fresh: [], gone: skinsOff(), ids: new Set() }, whole = [was, s].every(x => P.presetOf(x) !== 'mix');
  for (const d of P.settings) {
    const id = d.id, now = P.label(s, id); if (!P.usable(s, id) || (whole ? PARTS.includes(id) : id === 'preset')) continue;
    if (isNew(id)) { if (now !== 'Off') { t.ids.add(id); t.fresh.push(d.toggle ? d.name : `${d.name} ${low(now)}`); } continue; }
    const old = P.label(was, id); if (!P.usable(was, id) || old === now) continue; t.ids.add(id);
    if (d.toggle) t[P.value(s, id)].push(d.name); else t.from.push([d.name, low(old), low(now), id]);
  }
  for (const m of P.mods) if (!P.asChoice[m.name]) { const on = s.mods[m.name]; if (isNew(m.name)) { if (on) { t.ids.add(m.name); t.fresh.push(m.name); } } else if (on !== was.mods[m.name]) { t.ids.add(m.name); t[on ? 'on' : 'off'].push(m.name); } }
  if (was.own.fps && !s.own.fps) t.off.push('Your FPS limit'); return t;
}
const PARTS = ['textures', 'filter', 'shader'];
// the same, line by line. '' when the game already has all of it
function installs(t) {
  const names = (w, l) => l.length ? say(w, l.map(esc).join(', ')) : '', news = !first && newer() ? (P.whatsNew || []).filter(m => m.name in was.mods && s.mods[m.name]) : []; news.forEach(m => t.ids.add(m.name));
  const some = t.from.map(([n, a, b]) => `<span class="kv ${t.from.length > 5 ? 'from' : 'line'}">${esc(n)} from ${esc(a)} to <b>${esc(b)}</b></span>`).join(' ');
  return (some ? say('Settings', some) : '') + names('New', t.fresh) + names('On', t.on) + names('Off', t.off) + names('Updated', news.length || first || !newer() ? news.map(m => `${m.name} v${m.version}`) : ['Pack ' + P.pack]) + names('To the backup', t.gone);
}

// P.gain comes from host.js after every install, all as fractions: { first, change, total, changeLow, totalLow, rows: [{ name, how: 'on' | 'off' | 'updated' | 'settings', avg }] }, the biggest first.
// A changed setting stands there with its own name, the first install has one row for all of them.
// The figures are the pack's, never a measurement of this PC: P.source says whose. A mod without a figure has avg null and gets no number.
// The big figure is always what this install changed. Nothing changed: words in its place. The total against the plain game is a small line further down (against), and only on a first install the two are the same.
// Mustard is only what this install has added. A loss, and the words for no change, are white
const FLAT = .0005, pct = x => { const n = Math.abs(x) * 100; return [x < 0 ? '\u2212' : '+', n.toFixed(n < 9.95 ? 1 : 0).replace('.0', '')]; }, points = x => pct(x).join('') + '%';
const still = g => Math.abs(g.change) < FLAT;
function gained(g) {
  const more = turned ? [...turned.from.map(([n, a, b, id]) => [n, `from ${a} to ${b}`, HOST.rowMod(id)]), ...turned.on.map(n => [n, 'on']), ...turned.off.map(n => [n, 'off']), ...turned.fresh.map(n => [n, 'new']), ...turned.gone.map(n => [n, 'in the backup'])] : [];
  const same = still(g), [sign, n] = pct(g.change), low = g.first ? g.totalLow : g.changeLow, what = brought ? 'update' : 'install';
  const parts = turned && turned.from.some(x => x[3] === 'preset') ? g.rows.filter(r => PARTS.some(id => r.name === P.by[id].name)) : [];   // the preset was changed, so it is one row
  const list = parts.length ? [...g.rows.filter(r => !parts.includes(r)), { name: P.by.preset.name, how: 'settings', avg: parts.reduce((f, r) => f * (1 + (r.avg || 0)), 1) - 1 }].sort((a, b) => Math.abs(b.avg || 0) - Math.abs(a.avg || 0)) : g.rows;
  const fps = list.filter(r => !g.first || r.avg).map(r => ({ ...r, word: r.how !== 'settings' ? r.how : Math.abs(r.avg || 0) >= FLAT ? '' : (more.find(x => x[0] === r.name) || ['', 'changed'])[1] })), rest = more.filter(x => !list.some(r => r.name === x[0] || r.name === x[2])).map(([name, word]) => ({ name, word }));
  // six lines at most. What has nothing to do with the FPS gets two of them, more when there is room
  const all = fps.length + rest.length, room = all > 6 ? 5 : 6, rows = [...fps.slice(0, Math.max(room - rest.length, room - 2)), ...rest].slice(0, room), most = Math.max(.15, ...fps.map(r => Math.abs(r.avg || 0)));
  return `<div class="big${same ? ' same' : g.change < 0 ? ' less' : ''}">${same ? '<b>FPS is as before</b>' : `<b>${sign}<span>${n}</span>%</b><p>${g.first ? 'About this much more FPS than the plain game' : `FPS from this ${what}`}${low ? `<br>1% low about ${points(low)}` : ''}</p>`}</div>`
    + `<ul class="bars">${rows.map((r, i) => { const some = Math.abs(r.avg || 0) >= FLAT, word = g.first || !r.word ? '' : `<small>${esc(r.word)}</small>`;
      return `<li class="${r.avg < 0 ? 'less' : ''}"><span>${esc(r.name)}${word}</span>${some ? `<i style="--w:${Math.abs(r.avg) / most * 100}%;--n:${i}"></i><em>${r.how === 'settings' ? 'about ' : ''}${points(r.avg)}</em>` : ''}</li>`; }).join('')}`
    + `${all > rows.length ? `<li><span class="more">and ${all - rows.length} more</span></li>` : ''}<p>${esc(P.source)}</p></ul>`;
}
// what the pack gives in all. Not said where the big figure is that very number, nor where there is nothing to say
const against = g => g.first && !still(g) || still(g) && flat(g.total) ? '' : `<span id="against">About ${flat(g.total) ? 'the same FPS as' : `${points(g.total)} FPS against`} the plain game${g.totalLow ? `, 1% low ${points(g.totalLow)}` : ''}</span>`;

/* ---------- the FPS of what is picked right now, while choosing: what Install would change ---------- */
// The sum gain.rs makes of what is in the game, made of what Install will put in: the finished screen then shows this very number. The figures come from host.js, [name, percent], those of a newer pack as soon as it is here.
// null when nothing that is picked has a figure: then there is no number anywhere. Only a pack that was measured can say that it makes no difference
const goesIn = name => name === HOST.rowMod('low') ? s.low === 'on' : name === HOST.rowMod('light') ? s.light === 'brighter' : name === HOST.rowMod('voice') ? s.voice < 100 : !!s.mods[name];
function sum() {
  const sets = P.configFps(s), l = P.figures.filter(([name]) => goesIn(name)); if (!sets && !l.length && !P.measured) return null;
  return l.reduce((f, [, v]) => f * (1 + v / 100), 1 + sets / 100) - 1;
}
const four = x => x === null ? x : Math.sign(x) * Math.round(Math.abs(x) * 10000) / 10000;   // as gain.rs rounds
const total = () => four(sum());
// What Install would change against the game as it is now (P.fpsNow, null when nothing of the pack is in there: then the plain game is what it counts from).
// With nothing left of what had a figure it is a loss, not no number
const change = () => { const x = sum(), now = P.fpsNow || 0; return four(x === null && !now ? x : (1 + (x || 0)) / (1 + now) - 1); };
const packIn = () => typeof P.fpsNow === 'number';
const flat = x => Math.abs(x) < FLAT;
// the first lines of "Full list": the change, then the total, quieter. Further down the part of the total that no switch shows
const totalLine = () => {
  const x = total(), d = change(), kv = t => `<span class="kv line">About ${t}</span>`, all = x === null ? '' : kv(`${flat(x) ? 'the same as' : `${packIn() ? points(x) : `<b>${points(x)}</b>`} against`} the plain game`);
  return d === null ? '' : say('FPS', (packIn() ? kv(flat(d) ? '<b>the same</b> as in your game now' : `<b>${points(d)}</b> against your game as it is now`) : '') + all + `<span class="kv line">${esc(P.source)}</span>`); };
const ownShare = () => { const x = P.configFps(s, ['snow', 'light']) / 100; return x ? say('Config files', `<span class="kv line">About ${points(x)} FPS by themselves, part of the total above</span>`) : ''; };
// The change behind the line under the headline, on every tab, and the total for whoever points at it. Beside a pack that is switched off there is no room for it
const counts = () => state === 'ready' && !(first ? first.problem : s.dropped) && change() !== null;
function tally() {
  const e = $('#total'), x = counts() ? change() : null, all = total(), t = x === null ? '' : flat(x) ? packIn() ? 'same FPS as now' : 'about the same FPS' : `about <span class="tick">${points(x)}</span> FPS`, old = e.of; e.of = x;
  e.title = packIn() ? 'Against your game as it is now' + (all === null || flat(all) ? '' : `. In all about ${points(all)} against the plain game`) : 'Against the plain game';
  if (e.is === t) return; e.is = t; e.innerHTML = t; const n = e.querySelector('.tick'); if (n && typeof old === 'number') move(n, { transform: `translateY(${x > old ? 6 : -6}px)`, opacity: 0 });
}

const newsOf = (name, v, lines, known) => `<div class="mod"><b>${esc(name)}</b><small>${notes(esc(v), !known && '<b>New</b>')}</small>${lines.map(t => `<p>${esc(t)}</p>`).join('')}</div>`;
// the two changelogs, newest first: [version, [line, line], day]
const version = (name, [v, lines]) => `<div class="say"><b>${name}<i>${esc(v)}</i></b><span>${lines.map(t => `<span class="kv line"><b>${esc(t)}</b></span>`).join('')}</span></div>`;
// two lists, each newest first, as one by the day they came out, the app first on the same day. A day has no year: of two days the later one is less than half a year ahead.
// An entry without a day counts as old as the next one in its list
const dayOf = l => { for (const [, [, , day]] of l) { const m = /^(\d+) (\w{3})/.exec(day); if (m) return 'JanFebMarAprMayJunJulAugSepOctNovDec'.indexOf(m[2]) / 3 * 31 + +m[1]; } };
const byDay = (a, b) => { const out = []; while (a.length && b.length) { const older = (dayOf(a) - dayOf(b) + 558) % 372 < 186; out.push(older ? b[0] : a[0]); if (older) b = b.slice(1); else a = a.slice(1); } return [...out, ...a, ...b]; };
// the newest app and the newest pack, then the link. After it was pressed: all of them in a list as high as this was (`older`), the two newest still on top
function versions() {
  const all = ['app', 'pack'].map(k => P.NEWS[k].map(x => [k === 'app' ? 'App' : 'Pack', x])), row = ([name, x]) => version(name, x), rest = byDay(...all.map(l => l.slice(1))), top = all.map(l => l[0] ? row(l[0]) : '').join('');
  return older ? `<div id="log" style="height:${older}px"><div tabindex="0" role="region" aria-label="All versions">${top}${rest.map(row).join('')}</div></div>` : `<div id="log">${top}${rest.length ? say('', link('older', 'Earlier versions')) : ''}</div>`;
}
// "Earlier versions": the window keeps its height. The part with the versions becomes a list that scrolls, and moves up just far enough to show the first earlier one.
// On a screen too low for the whole panel the list takes only the room there is, so nothing around it scrolls as well, and what was in sight stays there (`from`)
function allVersions() {
  const low = panel.matches('.scroll'), from = low ? panel.scrollTop : 0;
  older = Math.max(140, $('#log').offsetHeight - (low ? panel.scrollHeight - panel.clientHeight : 0)); $('#log').outerHTML = versions();
  const l = $('#log>div'), next = l.children[Math.min(2, l.children.length - 1)], to = Math.min(l.scrollHeight - l.clientHeight, Math.max(0, next.offsetTop + Math.min(next.offsetHeight, l.clientHeight * .6) - l.clientHeight + 26));
  l.scrollTop = from; l.focus({ preventScroll: true }); sync(); if (byKey.contains('keys')) { l.scrollTop = to; return; }
  let held = false; for (const n of ['wheel', 'pointerdown', 'keydown']) l.addEventListener(n, () => { held = true; }, { once: true, passive: true });
  const t0 = performance.now(), tick = t => { if (held || !l.isConnected) return; const k = Math.min(1, Math.max(0, (t - t0) / 320)); l.scrollTop = from + (to - from) * (1 - (1 - k) ** 3); if (k < 1) requestAnimationFrame(tick); }; requestAnimationFrame(tick);   // our own movement: Chrome's stands still when Windows' animation effects are off
}
// a soft edge where there is more to read
const edges = () => { const l = $('#log>[tabindex]'); if (l) l.parentNode.className = [l.scrollTop > 2 && 'up', l.scrollTop < l.scrollHeight - l.clientHeight - 2 && 'down'].filter(Boolean).join(' '); };
rows.addEventListener('scroll', edges, true);
const since = (list, v) => list.slice(0, Math.max(1, list.findIndex(x => x[0] === v)));

// the foot of the panel explains the choice pointed at, or the row around it: [the text, what is added right now, what a pick can add]
const NEW = ' New in the pack.', LATE = ' Still downloading.', low = t => /^O(n|ff)$/.test(t) ? t.toLowerCase() : t, capital = t => t.charAt(0).toUpperCase() + t.slice(1);   // capital: a switch's texts (`see`) start small, because they mostly stand behind "On: "
function explain(e) {
  const o = e.closest('[data-id]'), f = e.closest('.flip'), r = e.closest('[data-row]'), small = e.closest('.nm small');
  if (small && small.textContent.includes(OLD)) return [BEHIND];
  if (o) { const d = P.by[o.dataset.id], v = o.dataset.v, best = o.matches('.rec'); return [v === 'keep' ? `As you play now${s.hz ? `, at ${s.hz} Hz` : ''}.` : d.see ? capital(opt(d, v).tip) : opt(d, v).tip, best ? ' Recommended.' : v !== 'keep' && v === inGame(d.id) ? ' In your game now.' : '', best ? [] : [' In your game now.']]; }
  if (r) { const d = P.by[r.dataset.row]; if (d.see) { const now = o => ` ${o.label}: ${o.tip}`; return [d.about, now(opt(d, P.value(s, d.id))), d.opts.map(now)]; } const best = d.rec === undefined ? '' : ` Recommended ${low(P.recLabel(d.id))}.`, t = d.id === 'fov' ? `${P.label(s, 'fov')} is about ${P.degrees(s.fov)}° wide. ${d.about}` : d.more || (d.explained || said(r) && tellOf(d) === d.about ? '' : d.about);
    return [t, d.needs && !P.usable(s, d.id) ? ` It is part of ${P.by[d.needs].name}, which is off.` : r.matches('.coming') ? LATE : isNew(d.id) ? NEW : P.changed(s, d.id) && !f ? best : '', [best]]; }
  if (f && f.dataset.mod) { const m = P.mods.find(m => m.name === f.dataset.mod); return [m.about || (said(f) ? '' : m.tip), f.closest('.coming') ? LATE : isNew(m.name) ? NEW : '']; }
  if (f && f.dataset.skin) { const k = P.skins.find(k => k.name === f.dataset.skin); return [s.skins[k.name] ? k.note || 'Stays as it is.' : 'Moves to the backup.']; }
  if (f && f.dataset.own) return ['The pack itself sets no limit.']; if (e.closest('#more')) return [`${P.settings.some(d => d.see) ? 'More settings, and switches for what the pack hides' : 'Five more settings, for when the preset is not enough'}.`]; if (e.closest('[data-act=group]')) return ['Switches this whole group.']; if (e.closest('[data-act=what]')) return [telling ? 'Hides the explanations.' : 'Explains every mod under its name.'];
}
function tip(e) {
  const l = explain(e); if (!l) return; const t = (l[0] + (l[1] || '')).trim(); aimed = true; if (hint.textContent !== t) { hint.textContent = t; fit(); } if (!t) legend();
}
// the foot has room for the longest text of what is listed above it, whatever is pointed at: the window keeps its height while the mouse goes down the list
let roomFor = '';
function room() {
  const l = $$('[data-row],[data-mod]', rows).filter(e => fine || !e.dataset.row || !isFine(e.dataset.row)).filter(e => (e.closest('[data-in]') || { dataset: { in: group } }).dataset.in === group).flatMap(e => [e, ...$$('[data-id]', e)]).map(explain).flatMap(([t, now = '', add = []]) => [now, ...add].map(x => t + x));
  const p = document.createElement('div'); p.className = 'gauge'; p.style.width = hint.clientWidth + 'px'; p.innerHTML = l.map(t => `<p>${esc(t)}</p>`).join(''); panel.append(p);
  const high = Math.max(18, ...$$('p', p).map(x => x.offsetHeight)); p.remove(); hint.style.minHeight = l.length ? high + 14 + 'px' : '';
}

// while nothing is pointed at, the foot line says what the two marks mean. Only the marks that are on the screen
let aimed = false;
function legend() {
  const seen = q => $$(q, rows).some(e => e.offsetParent); aimed = false;
  const key = (l, t) => { const on = l.filter(([q]) => seen(q)); return on.length ? `<span class="key" aria-hidden="true">${on.map(([, c]) => `<i class="${c}"></i>`).join('')}${t}</span>` : ''; };
  const t = key([['.rec,.best.range', 'bar'], ['.best:not(.off,.range)', 'dot']], 'Recommended') + key([['.now', 'box'], ['.ring:not(.off)', 'ball']], 'In your game now'); if ((t || hint.querySelector('.key')) && hint.innerHTML !== t) hint.innerHTML = t;
}

/* ---------- keeping the screen true to `s` ---------- */
const check = (e, on) => e.setAttribute('aria-checked', String(!!on));
const fill = (i, share) => i.style.setProperty('--p', share * 100 + '%');
const note = (r, t) => { const e = r.querySelector('small'); if (e.innerHTML !== t) e.innerHTML = t; };
function slide(i, share) {
  const t = i.parentNode, x = `(100cqw - 16px)*${share}`; for (const [e, to] of [[t.querySelector('.knob'), `calc(${x} - 50%) -50%`], [t.querySelector('.fill>span'), `calc(${x} + 8px - 100%)`]]) e.style.translate = to;
}
// an elastic thing gets its new place: see --l and --r in app.css
function travel(e, l, r) { const d = e.at === undefined ? 0 : l - e.at; e.at = l; e.classList.toggle('back', d < 0); e.style.setProperty('--give', Math.min(1, 40 / Math.max(40, Math.abs(d)))); e.style.setProperty('--l', l + 'px'); e.style.setProperty('--r', r + 'px'); }
function pickIn(seg, on) {
  const l = $$('[role=radio],[role=tab]', seg), b = l.find(on), i = seg.firstElementChild; l.forEach((x, n) => { if (x.matches('[role=tab]')) x.setAttribute('aria-selected', String(x === b)); else check(x, x === b); x.tabIndex = x === b || (!b && !n) ? 0 : -1; });
  i.hidden = !b; if (b) { travel(i, b.offsetLeft, b.offsetLeft + b.offsetWidth); i.style.setProperty('--t', b.offsetTop + 'px'); i.style.setProperty('--b', b.offsetTop + b.offsetHeight + 'px'); }
}
let late = 0;   // rows that open together come one after the other
function show(r, on, first) { const was = r.hidden; r.hidden = !on; if (was && on && !first) r.style.setProperty('--m', Math.min(late++, 5)); r.classList.toggle('new', !first && on && (was && !byKey.contains('keys') || r.classList.contains('new'))); }
// a small ring behind the name of a mod that is still being downloaded. When it is here the ring fades, and its room stays until the panel is opened again, so nothing moves
const coming = name => !!first && first.view && !first.problem && first.pending.includes(name);   // no mark while nothing is coming
function marks() {
  const set = (r, on) => { const g = r.querySelector('.get'); r.classList.toggle('coming', on); if (on) g.classList.add('on'); g.classList.toggle('here', !on); };
  for (const r of $$('[data-row]', rows)) set(r, coming(HOST.rowMod(r.dataset.row)));
  for (const f of $$('[data-mod]', rows)) set(f.parentNode, coming(f.dataset.mod));
}
function sync(first) {
  P.follow(s);
  late = 0; keep(); if (first) rows.classList.add('still');   // on opening, everything is simply there. It only slides when something changes
  for (const b of $$('button', nav)) { const c = mine(b.dataset.t), n = news(b.dataset.t); b.classList.toggle('mine', c.length > 0); b.classList.toggle('fresh', n.length > 0); b.title = [...n.map(x => 'New: ' + x), ...c].join('\n'); b.hidden = b.dataset.t === 'yours' && !Object.keys(s.skins).length; b.setAttribute('aria-expanded', String(open === b.dataset.t)); }
  const t = nav.querySelector('[aria-expanded=true]'); if (t) { const z = $$('button:not([hidden])', nav).pop(); line.style.width = z.offsetLeft + z.offsetWidth + 4 + 'px'; travel(line, t.offsetLeft, t.offsetLeft + t.offsetWidth); } line.offsetWidth; line.classList.toggle('on', !!t);
  $('#about').setAttribute('aria-expanded', String(open === 'about' || open === 'news')); words(); panel.classList.toggle('text', /plan|full|about|changes|done|ask|went|paste/.test(open)); if (/plan|full|paste/.test(open)) rows.innerHTML = PANELS[open]();
  for (const r of $$('[data-in]', rows)) r.hidden = r.dataset.in !== group;
  for (const r of $$('[data-row]', rows)) { const id = r.dataset.row, d = P.by[id];
    if (d.topic !== 'mods') show(r, P.shown(s, id) && (fine || !isFine(id)), first); if (r.hidden) continue;
    const f = r.querySelector('.flip'), g = r.querySelector('.seg'), i = r.querySelector('[data-slide]'), z = r.querySelector('.size'), can = P.usable(s, id);
    r.classList.toggle('waits', !can); if (g) g.inert = !can;   // what needs another switch keeps its place while that is off, so nothing below it moves
    const here = inGame(id), v = String(P.value(s, id)); note(r, notes(isNew(id) && '<b>New</b>', id === 'fov' && refused === id && `<i class="only">${limits(id)}</i>`, !can && 'needs ' + P.by[d.needs].name, f && (P.changed(s, id) ? 'recommended ' + low(P.recLabel(id)) : d.old && v === 'on' && OLD))); if (f) check(f, v === 'on'); if (g) { pickIn(g, b => b.dataset.v === v); for (const b of $$('[role=radio]', g)) { const n = b.dataset.v === here; b.classList.toggle('now', n && here !== v); b.setAttribute('aria-description', [b.matches('.rec') ? 'recommended' : '', n ? 'in your game now' : ''].filter(Boolean).join(', ')); } } if (z) { const was = z.hidden; z.hidden = s.res !== 'custom'; z.firstElementChild.textContent = refused === id ? limits(id) : ''; if (was && !z.hidden && !first) move(z, { opacity: 0, transform: 'translateY(-4px)' }, 200); }
    const at = x => id === 'fov' ? Math.min(1, Math.max(0, (x - 1.6) / 1.4)) : d.opts.findIndex(o => String(o.id) === String(x)) / (d.opts.length - 1), ring = r.querySelector('.ring');
    if (ring) { const b = r.querySelector('.best'), range = Array.isArray(d.rec), [from, to] = range ? d.rec : [d.rec]; b.hidden = from === undefined; b.classList.toggle('range', range); b.classList.toggle('off', v === String(from) && !range); b.style.setProperty('--x', at(from)); if (range) b.style.setProperty('--to', at(to)); ring.classList.toggle('off', here === null || here === v); if (here !== null) ring.style.setProperty('--x', at(here)); }
    if (i) { const n = d.opts.findIndex(o => o.id === s[id]); i.value = n; slide(i, n / (d.opts.length - 1)); i.setAttribute('aria-valuetext', d.opts[n].label); r.querySelector('output').textContent = d.opts[n].label; }
    if (id === 'fov') { const f = r.querySelector('[data-fov]'), n = $('#fov'); f.value = s.fov; if (d.rec !== undefined) for (const i of [f, n]) i.setAttribute('aria-description', 'recommended ' + P.recLabel(id)); slide(f, (s.fov - 1.6) / 1.4); if (document.activeElement !== n) n.value = P.label(s, 'fov'); }
  }
  if ($('#more')) show($('#more'), !fine, first); if ($('#seen')) show($('#seen'), fine, first); if ($('#solnote')) show($('#solnote'), s.light === 'sol', first);
  if (open === 'mods') { pickIn($('#groups .tabs'), b => b.dataset.group === group); for (const b of $$('#groups [role=tab]')) { const n = news('mods', b.dataset.group); b.classList.toggle('fresh', n.length > 0); b.title = n.map(x => 'New: ' + x).join('\n'); } $('#groups [data-act=group]').textContent = groupOn() ? 'All off' : 'All on'; $('#groups [data-act=what]').setAttribute('aria-expanded', String(telling)); }
  for (const f of $$('[data-mod]', rows)) { const on = s.mods[f.dataset.mod], m = P.mods.find(m => m.name === f.dataset.mod), best = P.advice(s, m); check(f, on); note(f, notes(isNew(m.name) && '<b>New</b>', on ? best === false ? 'recommended off' : m.old && OLD : best && 'recommended on')); }
  for (const f of $$('[data-skin]', rows)) check(f, s.skins[f.dataset.skin]); for (const f of $$('[data-own]', rows)) check(f, s.own[f.dataset.own]);
  for (const i of $$('[data-size]', rows)) if (document.activeElement !== i) i.value = s[i.dataset.size];
  marks(); edges(); const where = [open, group, fine, innerWidth].join(); if (first || where !== roomFor) { roomFor = where; room(); } if (first) { rows.offsetWidth; rows.classList.remove('still'); } if (!aimed) legend(); fit();
}
const inGroup = () => P.mods.filter(m => m.group === group && tabOf(m) === 'mods'), groupOn = () => inGroup().every(m => s.mods[m.name]);
let counted = null, wrong = '';   // wrong: why the folder that was just picked is not the game's
const DROPPED = { gameinfo: ['The pack is switched off', 'Install puts it back.'], mods: ["The pack's mods are gone", 'Install adds them.'] };   // see `dropped` in keep.rs
const wasPicked = () => aside && changesOf(mineAgain()) !== changesOf(s);   // picks that "Use everything recommended" has set aside and that can come back
// how this setup differs from the recommended one. With nothing to show it is plain text, not a link
const setup = n => n || wasPicked() ? link('plan', `<span class="tick">${n}</span> change${n === 1 ? '' : 's'} from recommended`) : `<span>${P.plan(s).count} mods, recommended settings</span>`;
// the line under the heading when Install is there. It stays one line: next to two other things, the FPS among them, the changes are only counted, and next to the FPS and two links they are left out. Words that are no link make room, too
function subs(n) {
  const l = [!first && newer() && link('changes', "What's new"), s.dropped && `<span>${DROPPED[s.dropped][1]}</span>`, last && link('forget', s.fresh || s.dropped || newer() ? 'Drop last picks' : 'Drop them')].filter(Boolean), full = setup(n), sum = counts();
  return l.join('') + (sum && l.length > 1 ? '' : l.length > 1 || l.length && sum ? full.replace(' from recommended', '').replace(/^<span>.*/, '') : s.dropped && full.startsWith('<span>') ? '' : full);
}
// what went wrong, under the heading, and what helps
const broke = r => { ended = r.title || ''; why = r.why || ''; noLog = !!r.nolog; fault = !!r.fault; mixed = !!r.mixed; undoable = !!r.undo; }, broken = () => ({ title: ended, why, nolog: noLog, fault, mixed, undo: undoable });
const failure = () => `${esc(why)} <span class="one">${undoable ? link('back', 'Undo this install') : mixed ? link('backup', 'Open backup') : noLog ? '' : link('log', 'Open log')}${fault ? COPY : ''}</span>`;
function words() {
  tally(); if (state === 'installing') return; const n = all().length, h = $('h1'), p = $('#sub'), bad = first && first.problem, what = bad && esc(bad.text) + (bad.fault ? ' ' + COPY : '');
  const [title, sub, act] = {
    getting: ['Getting the mods', `Only the first time${first && first.size ? `, about ${Math.max(1, Math.round(first.size / 1e6))} MB` : ''}.`, first && percent(first.share)],
    nonet: [bad && bad.title, what, trying ? 'Checking' : 'Try again'],
    ready: bad ? [bad.title, what, trying ? 'Checking' : 'Try again'] : [s.fresh ? 'Ready to install' : s.dropped ? DROPPED[s.dropped][0] : (!first && newer() ? arrival().join(' ') + ' ready' : last ? 'Your last picks are back' : 'Your setup is ready'), subs(n), 'Install'],
    done: [P.doneTitle || 'Ready to play', `Your game now has ${esc(brought || 'pack ' + P.pack)}`, 'Close'],
    failed: [ended || 'Nothing was changed', failure(), 'Try again'],
    lost: ['Deadlock not found', esc(wrong) || 'Choose the folder named Deadlock.', 'Choose folder'],
    ask: state === 'ask' && ASK[ask.what][0](), went: went && wentWords(), nope: [ended || 'Nothing was changed', failure(), 'Try again']
  }[state]; if (h.textContent !== title) h.textContent = title; const word = go.lastElementChild; if (word.textContent !== act) { if (word.textContent && state !== 'getting') move(word, { transform: 'translateY(6px)', opacity: 0 }); word.textContent = act; }
  if (p.is !== sub) { p.is = sub; p.innerHTML = sub; const t = p.querySelector('.tick'); if (t && counted !== null && counted !== n) move(t, { transform: `translateY(${n > counted ? 6 : -6}px)`, opacity: 0 }); } counted = state === 'ready' ? n : null;
  for (const t of ['plan', 'changes']) { const l = p.querySelector(`[data-act=${t}]`); if (l) l.setAttribute('aria-expanded', String(open === t)); }
  paintGet();
}

/* ---------- "What they do": every mod's line under its name ---------- */
let telling = false, roll = null;   // roll: the movement while it runs
const said = e => telling && !!e.closest('[data-in]');   // the foot line doesn't repeat what stands under the name
// One clock moves everything. Each line of rows opens its own room, a moment after the line above it, and pushes what is below it down by just that much, the window's foot too.
// Every line is a spring without a bounce: clicked again halfway it turns round from where it is, with the speed it has. Only position, mask and opacity change until it is over
const OPEN = 21, SHUT = 29, NEXT = 16, SOFT = 14;   // how quick (per second), how long after the line above (ms), and how soft the edge is that uncovers the text (px)
function tell() {
  telling = !telling; if (byKey.contains('keys')) { unrolled(); rows.classList.toggle('told', telling); return sync(); }
  if (!roll) {
    const l = $$('#rows>[data-in]:not([hidden])'), look = on => { rows.classList.toggle('told', on); return [...l.map(r => r.offsetTop), rows.offsetHeight]; }, shut = look(false), open = look(true), lines = [];
    l.forEach((r, i) => { let q = lines[lines.length - 1]; if (!q || q.top !== open[i]) lines.push(q = { top: open[i], push: open[i] - shut[i], rows: [], p: telling ? 0 : 1, v: 0, to: telling ? 0 : 1 }); const w = r.querySelector('.what'); q.rows.push({ r, w, n: r.matches('.half') ? r.querySelector('small') : null, h: w ? w.offsetHeight : 0 }); });
    lines.forEach((q, i) => { q.room = (lines[i + 1] ? lines[i + 1].push : open[l.length] - shut[l.length]) - q.push; }); rows.classList.add('rolling'); roll = { lines, t: performance.now(), rest: 0, id: 0, late: 0, full: panel.offsetTop + 14 + rows.offsetHeight + hint.offsetHeight };
  }
  const now = performance.now(); roll.lines.forEach((q, i) => { q.at = now + i * NEXT; }); cancelAnimationFrame(roll.id); unroll(now, true); sync(); tip($('#groups [data-act=what]'));
}
const spring = ({ p, v }, to, ms) => { const w = telling ? OPEN : SHUT, dt = ms / 1000, e = p - to, c = v + w * e, k = Math.exp(-w * dt); return { p: Math.min(1, Math.max(0, to + (e + c * dt) * k)), v: (v - w * c * dt) * k }; };
// how much is still shut `ms` from now. A line whose turn has not come goes on as it was until then
const shutIn = ms => roll.lines.reduce((n, q) => { const to = telling ? 1 : 0, wait = q.to === to ? 0 : Math.min(ms, Math.max(0, q.at - roll.t)); return n + q.room * (1 - spring(spring(q, q.to, wait), to, ms - wait).p); }, 0);
// WebView2 needs about 9 ms to make the page taller, and shows that with a whole frame. So the window is asked for the height the page will have by then
const EARLY = 9;
function unroll(t, click) {
  const to = telling ? 1 : 0, frame = Math.min(34, Math.max(0, t - roll.t)), early = frame ? Math.ceil(EARLY / frame) * frame : 2 * EARLY; let dt = frame, rest = 0, over = true;
  // on a slower PC the rows wait for the window, or they would push the last line out of it. Not for long: it may be as tall as it gets
  while (dt && roll.late < 400 && Math.min(screenful(), roll.full - shutIn(dt)) > innerHeight + 2) { const less = dt > 1 ? dt / 2 : 0; roll.late += dt - less; dt = less; }
  roll.t = Math.max(t, roll.t);
  for (const q of roll.lines) {
    if (t >= q.at) q.to = to; Object.assign(q, spring(q, q.to, dt)); if (q.to !== to || Math.abs(q.p - to) > .002) over = false;
    for (const { r, w, n, h } of q.rows) { r.style.translate = `0 ${-rest}px`; if (w) { const edge = q.p * h + q.p ** 6 * SOFT; w.style.maskImage = `linear-gradient(#000 ${edge - SOFT}px,#0000 ${edge}px)`; w.style.opacity = q.p; w.style.translate = `0 ${(q.p - 1) * 6}px`; } if (n) n.style.translate = `0 ${(q.p - 1) * h}px`; }
    rest += q.room * (1 - q.p);
  }
  roll.rest = Math.min(rest, ...[.25, .5, .75, 1].map(k => shutIn(k * early))); hint.style.translate = `0 ${-rest}px`; if (over) { unrolled(); return fit(!click); } fit(!click); roll.id = requestAnimationFrame(unroll);
}
// it is over, or something else was opened meanwhile: everything is where it belongs
function unrolled() {
  if (!roll) return; cancelAnimationFrame(roll.id); for (const q of roll.lines) for (const { r, w, n } of q.rows) for (const e of [r, w, n]) if (e?.hasAttribute('style')) e.removeAttribute('style');   // asked first: without that Chrome can leave an empty style="" behind
  hint.style.translate = ''; roll = null; rows.classList.remove('rolling'); rows.classList.toggle('told', telling);
}
const end = e => e.offsetTop + e.offsetHeight;
let settle = 0, tall = 0; const screenful = () => screen.availHeight - 48;
function fit(drawn) {
  tall = Math.ceil(Math.min(screenful(), open ? panel.offsetTop + 14 + rows.offsetHeight + hint.offsetHeight - (roll ? roll.rest : 0) : nav.offsetHeight ? end(nav) + 8 : end($('main')) + 28));
  if (!roll || roll.high !== tall) HOST.height(tall, drawn); if (roll) roll.high = tall; soon();   // while rows move this runs every frame: the window is only asked when it has to change
  clearTimeout(settle); settle = setTimeout(() => { soon(true); panel.classList.toggle('scroll', panel.scrollHeight > panel.clientHeight + 2); }, 450);   // only on a screen too low for the whole panel
}
// a taller page is there before its window is: the last line comes when there is room for all of it
const soon = over => hint.classList.toggle('soon', !over && !roll && tall > innerHeight + 2);
function enter(dir, list) {
  rows.style.setProperty('--dx', dir * 10 + 'px'); rows.style.setProperty('--dy', dir ? '0px' : '-4px'); rows.classList.remove('in'); $$('.come', rows).forEach(r => r.classList.remove('come')); list().forEach((r, i) => { r.classList.add('come'); r.style.setProperty('--n', dir ? 0 : Math.min(i, 5)); }); rows.offsetWidth; if (!byKey.contains('keys')) rows.classList.add('in');
}
function build(t) {
  meet(); const order = [...Object.keys(P.topicOf), 'full'], dir = order.includes(open) && order.includes(t) ? Math.sign(order.indexOf(t) - order.indexOf(open)) : 0; open = t; refused = ''; if (state !== 'lost') wrong = ''; panel.hidden = !t; panel.scrollTop = 0; panel.classList.remove('scroll'); hint.textContent = ''; aimed = false; if (t === 'graphics') fine = P.settings.some(d => isFine(d.id) && P.changed(s, d.id));
  if (t === 'mods' && !led) { const n = P.mods.find(m => isNew(m.name)); led = true; if (n) group = n.group; }   // the first time, it opens where the new one is
  unrolled(); rows.classList.toggle('told', telling && t === 'mods'); rows.innerHTML = t ? PANELS[t]() : ''; sync(true); enter(dir, () => $$('#rows>:not([hidden])')); if (t === 'about') look(); else tidied = '';
}
function toggle(t) { if (state === 'installing') return; older = 0; if (!['lost', 'getting', 'nonet'].includes(state)) state = body.dataset.state = 'ready'; build(open === t ? null : t); }   // the title opens "about" at any time, but never interrupts an install
function become(n, to = n === 'done' ? 'done' : null) { state = body.dataset.state = n; if (n === 'installing') { back = undefined; looks++; }/* a look that is still under way saw the files from before */ bar(told()); run++; cancelAnimationFrame(raf); go.firstElementChild.style.removeProperty('--p'); build(to); }

/* ---------- the first start: the mods are downloaded while the window is already there ---------- */
const percent = v => Math.round(v * 100) + '%';
let fetching = false, waits = null, seenView = null, later = false;   // waits: an Install that was pressed early
// before anything can be shown the button fills with the download. After that Install is there as always, and the title bar says how far the rest is
function paintGet() {
  const i = go.firstElementChild; if (state === 'getting' && first) { fill(i, first.share); i.textContent = percent(first.share); } else if (i.textContent) { i.style.removeProperty('--p'); i.textContent = ''; }
}
const onTheWay = () => { if (first && first.view && fetching && !first.problem && state !== 'getting') report({ state: 'downloading', what: 'mods', share: first.share }); else if (up.what === 'mods') report({ state: '' }); };
function fetchMods() {
  if (!first) return; if (first.problem && !waits) { if (trying) return; trying = performance.now(); tries++; go.inert = true; } else first.problem = null;   // the message stays until something comes in
  words(); marks(); fit(); if (fetching) return; fetching = true; HOST.fetch(fetched);
}
// something came in: the message goes
function online() { first.problem = null; trying = tries = 0; go.inert = false; if (state === 'nonet') state = body.dataset.state = 'getting'; }
// there is something to read now: take it, and keep what the player has picked meanwhile
const merge = (mine, before, found) => { const out = full(found);
  for (const [k, v] of Object.entries(mine)) { if (OWN.includes(k)) continue;
    if (v && typeof v === 'object') { for (const [j, x] of Object.entries(v)) if (x !== (before[k] || {})[j]) out[k] = { ...out[k], [j]: x }; } else if (v !== before[k]) out[k] = v; }
  return out; };
function adopt() {
  const found = HOST.read(), picked = seenView ? merge(s, seenView, found || P.empty()) : kept && full(seeing(kept));
  const mine = aside, old = swap; take(found || P.empty()); aside = mine; swap = old; seenView = copy(s); if (picked) s = picked; else if (found) recall(); kept = null; known = P.settings.length + P.mods.length;
  return !!found;
}
const PROBLEMS = { offline: () => [tries ? 'Still no connection' : 'No connection', first.view ? missing() : 'The first start needs one to get the mods.'],
  failed: why => ['The download failed', why], needsApp: why => ['A new app is needed', why] };
const missing = () => { const n = first.pending.length; return n > 1 ? `${n} mods are still missing.` : n ? 'One mod is still missing.' : 'Some mods are still missing.'; };
function fetched(e) {
  if (!first) return; if (/view|ready/.test(e.state) || e.share > first.share) online();
  if (e.state === 'getting') {
    first.share = Math.max(first.share, e.share || 0); first.pending = e.pending || []; first.size = e.size || first.size;
    if (waits) return waits.paint(first.share);
    words(); marks(); onTheWay(); return $('#upd') && ($('#upd').innerHTML = status());
  }
  if (e.state === 'view' || e.state === 'ready') {
    const shown = first.view, found = adopt(), ready = e.state === 'ready';
    if (ready) { first = null; fetching = false; } else first.view = true;
    if (waits) { if (ready) { onTheWay(); const w = waits; waits = null; later = true; w.done({ ok: true }); } return; }
    // an open panel is already there when the last mods arrive: only its marks go
    if (state !== 'installing') { if (state !== 'done') state = body.dataset.state = found ? 'ready' : 'lost'; if (shown) sync(); else build(open === 'done' ? null : open); if (!ready) onTheWay(); }
    if (ready) { onTheWay(); words(); if (state === 'ready' && newer()) arrived($('h1')); if (open === null) welcome(); HOST.check(); }
    return;
  }
  const left = trying ? 700 - performance.now() + trying : 0; if (left > 0) return setTimeout(fetched, left, e);   // an answer that comes at once would only flicker
  const [title, text] = (PROBLEMS[e.state] || PROBLEMS.failed)(e.why || '');
  fetching = false; const again = trying; trying = 0; go.inert = false; if (!again) tries = 0; first.problem = { title, text, fault: e.state === 'failed' }; onTheWay();
  if (e.state === 'needsApp') HOST.check();
  if (waits) { const w = waits; waits = null; return w.done({ ok: false, title, why: text + ' Your game was not changed.', fault: first.problem.fault }); }
  if (state === 'getting') state = body.dataset.state = 'nonet';
  words(); if (again) move($('h1'), { opacity: 0, transform: 'translateY(4px)' }); marks(); fit();
}

/* ---------- installing ---------- */
const STAY = 600, STILL = 10000;   // how long a step's name stays at least, and the time left without news, ms
const timeLeft = n => n < 1 ? 'Less than a minute left.' : n < 90 ? `About ${n} min left.` : `About ${Math.round(n / 60)} hours left.`;
// what waits, and the way out of it
const then = what => `The ${what} then starts by itself. ${link('hold', what === 'install' ? 'Install later' : 'Cancel')}`;
const calm = () => { delete body.dataset.waits; if ($('#sub').contains(document.activeElement)) go.focus(); };   // the link goes: the focus doesn't go with it
// Deadlock runs: an install, an undo and a removal wait until it is closed. It may also have been started meanwhile (`seen`), as Project Sol was downloading: then Rust stops before the first change and this waits again.
// `still` stops what would go on writing into the headline. False when the wait was called off
async function closed(what, leave, seen, still) {
  const me = run;
  await HOST.gameClosed(() => {
    if (me !== run) return; cancelAnimationFrame(raf); if (still) still(); waits = { leave, done: HOST.stopWaiting }; body.dataset.waits = ''; const h = $('h1'), p = $('#sub'), i = go.firstElementChild; h.textContent = 'Close Deadlock first'; move(h, { opacity: 0, transform: 'translateY(4px)' });
    p.innerHTML = p.is = then(what); fill(i, 0); i.textContent = ''; go.lastElementChild.textContent = 'Waiting';   // nobody knows how long: no share
  }, seen);
  if (me !== run) return false; waits = null; calm(); return true;
}
async function install() {
  const from = open; become('installing'); const me = run; let at = 0; const paint = v => { at = v; fill(go.firstElementChild, v); go.firstElementChild.textContent = go.lastElementChild.textContent = percent(v); };
  const p = $('#sub'), leave = () => { become('ready', from); move($('h1'), { opacity: 0, transform: 'translateY(4px)' }); if (byKey.contains('keys')) go.focus(); };
  if (first) {   // pressed before the mods are all here: it waits for them, then installs
    body.dataset.waits = ''; $('h1').textContent = 'Getting the last mods'; p.innerHTML = p.is = then('install'); paint(first.share);
    const got = await new Promise(done => { waits = { done, leave, paint }; fetchMods(); });
    if (me !== run) return; calm(); if (!got.ok) { broke({ ...got, nolog: true }); return become('failed'); }   // nothing was installed: there is no log
  }
  const quiet = P.busyText || 'Keep Deadlock closed.';
  // the headline names the step and moves only when another one begins, the number is on the button. A step that is over before it can be read is left out
  let since = 0, wait = 0; const title = name => { clearTimeout(wait); const h = $('h1'), left = since + STAY - performance.now(); if (me !== run || waits || h.textContent === name) return; if (left > 0) wait = setTimeout(title, left, name); else { since = performance.now(); h.textContent = name; move(h, { opacity: 0, transform: 'translateY(4px)' }); } };
  // how long a long download still takes, behind the quiet line, so nothing in front of it moves. It goes when the line stands still for a while
  let gone = 0; const ahead = left => { clearTimeout(gone); if (me !== run || waits) return; const t = left === undefined ? quiet : `${P.busyText ? 'A practice copy.' : quiet} ${timeLeft(left)}`; if (p.textContent !== t) p.textContent = p.is = t; if (left !== undefined) gone = setTimeout(ahead, STILL); };
  p.textContent = p.is = quiet;
  let r; do {
    if (!await closed('install', leave, !!r, () => { clearTimeout(wait); clearTimeout(gone); })) return;
    brought = !newer() || P.pack !== P.packInGame ? '' : /^\d|^An /.test(arrival()[0]) ? 'the latest mods' : arrival()[0]; paint(0); p.textContent = p.is = quiet;
    r = await HOST.install(copy(s), (name, share, ms, left) => { if (me !== run || waits) return; title(name); ahead(left); const from = at, t0 = performance.now(); cancelAnimationFrame(raf);
      const tick = t => { const k = ms ? Math.min(1, Math.max(0, (t - t0) / ms)) : 1; paint(from + (share - from) * k); if (k < 1) raf = requestAnimationFrame(tick); }; raf = requestAnimationFrame(tick); });
  } while (me === run && r.running);
  if (later) { later = false; HOST.check(); }
  if (me !== run) return; if (!r.ok) { broke(r); if (r.lost && !first) first = nothing(); return become('failed'); }
  cancelAnimationFrame(raf); paint(1); await new Promise(r => setTimeout(r, 180)); if (me !== run) return; finish();
}
// "Install later": back to the settings, to the tab that was open. The download goes on, and the title bar says how far it is
function hold() {
  const w = waits; if (!w) return; waits = null; delete body.dataset.waits; w.leave(); onTheWay(); w.done({ ok: true }); if (later) { later = false; HOST.check(); }   // become() has ended that install
}
// the good part, seen once per install: the figure counts up as it comes in, the bars run out one after another
function finish() {
  turned = turns();
  Object.assign(s, { fresh: false, dropped: '', now: P.label(s, 'res'), res: 'keep' }); was = copy(s); for (const [k, on] of Object.entries(was.skins)) if (!on) { delete was.skins[k]; delete s.skins[k]; }
  read = copy(s); last = false;
  aside = swap = null; become('done'); move($('h1'), { opacity: 0, transform: 'translateY(4px)' }, 200); const b = rows.querySelector('.big > b'); if (!b) return;
  move(b, { opacity: 0, transform: 'translateY(6px)' }, 300); if (b.closest('.same')) return;   // nothing new to count
  const n = b.querySelector('span'), end = n.textContent, to = +end, tenths = to < 10 ? 1 : 0, from = tenths ? 0 : 10, t0 = performance.now();   // from 10, or in tenths from 0.0, so the % stays where it is
  const tick = t => { const k = Math.min(1, Math.max(0, (t - t0) / 600)); n.textContent = k < 1 ? (from + (to - from) * (1 - (1 - k) ** 3)).toFixed(tenths) : end; if (k < 1 && n.isConnected) requestAnimationFrame(tick); }; n.textContent = from.toFixed(tenths); requestAnimationFrame(tick);
}

/* ---------- going back: undo the last install, take everything out, delete old backups. Rust does it, HOST.goingBack() says what is possible ---------- */
// back: its last answer, undefined before there is one (an install makes it old), null when it could not be read. ask: the question on the screen. went: what was done, for the finished screen
let back, ask = null, went = null, looks = 0, tidied = '';
const room4 = b => b < 9.995e8 ? Math.max(1, Math.round(b / 1e6)) + ' MB' : (b / 1e9).toFixed(1) + ' GB', count = (n, what) => `${n} ${what}${n === 1 ? '' : 's'}`, lines = l => l.map(t => `<span class="line">${t}</span>`).join('');
// "2026-12-24_03-12-05", the name of a backup's folder, as "24 Dec" and "24 Dec, 03:12"
const dayIn = t => { const [y, m, d] = t.split(/\D/); return `${+d} ${'JanFebMarAprMayJunJulAugSepOctNovDec'.substr(m * 3 - 3, 3)}${+y === new Date().getFullYear() ? '' : ' ' + y}`; }, timeIn = t => `${dayIn(t)}, ${t.split(/\D/).slice(3, 5).join(':')}`;
// the two rows at the end of the versions panel. What is possible is asked when the panel opens and takes a moment: their room is there before the answer
const waysIn = () => {
  if (first) return ['', 'Possible once the mods are here.']; if (back === undefined) return ['', '']; if (!back) return [link('backup', 'Open folder'), 'That could not be read just now.'];
  const { undo: u, remove: r, backups: b } = back, name = u && u.what === 'removal' ? 'Undo the removal' : 'Undo the last install';
  return [`<span>${b.count ? `${count(b.count, 'backup')}, ${room4(b.bytes)}` : 'None yet'}${tidied ? `. ${esc(tidied)}` : ''}</span>` + (b.count ? ' ' + link('backup', 'Open folder') : '') + (b.old ? ' ' + link('tidy', 'Clean up') : ''),
    lines([u && (u.blocked ? esc(u.blocked) : link('back', name) + ` <i>${timeIn(u.when)}</i>`), r && link('out', 'Remove everything')].filter(Boolean)) || 'Nothing of the pack is in the game.'];
};
const ways = () => { const [b, g] = waysIn(); return `<div class="say ways" id="backups"><b>Backups</b><span>${b}</span></div><div class="say ways" id="ways"><b>Go back</b><span>${g}</span></div>`; };
// asks what is possible now. False when another answer was asked for meanwhile
async function look() {
  if (first) return false; const me = ++looks, r = await HOST.goingBack(); if (me !== looks) return false; back = r;
  if (open === 'about') waysIn().forEach((t, i) => { const e = $(['#backups>span', '#ways>span'][i]); if (e.is === t) return; const was = e.is === undefined && !e.innerHTML; if (e.innerHTML !== t) { e.innerHTML = t; if (was) move(e, { opacity: 0 }); } e.is = t; });
  fit(); return true;
}
// one question before anything happens. It says what goes and what stays, Cancel and Esc lead back to where it was asked
const cancel = t => `<span>${t}</span> ${link('stay', 'Cancel')}`;
const ASK = {
  undo: [() => [back.undo.what === 'removal' ? 'Undo the removal?' : 'Undo the last install?', cancel('From ' + timeIn(back.undo.when)), 'Undo'], () => {
    const u = back.undo, out = u.what === 'removal', same = u.pack && u.pack === u.to, to = u.to && 'Pack ' + esc(u.to);
    return (out ? '' : say('Goes out', same ? 'Your picks from that install' : u.pack ? `Pack ${esc(u.pack)}` : 'What that install put in'))
      + say('Comes back', out ? `${to || 'The pack'}, with your picks` : same ? `Your picks from before, still with pack ${esc(u.to)}` : u.first ? 'The game without the pack' : to ? `${to}, with your picks from then` : 'What was in the game before')
      + (u.changed.length ? say('Changed since', `${u.changed.map(esc).join(', ')}. What ${u.changed.length > 1 ? 'they hold' : 'it holds'} now goes to the backup.`) : '')
      + (u.stays.length ? say('Not undone', lines(u.stays.map(esc))) : ''); }],
  remove: [() => ['Remove everything?', cancel('The whole pack leaves the game'), 'Remove'], () => {
    const r = back.remove;
    return say('Goes out', `${r.mods ? count(r.mods, 'mod') + ' and all' : 'All'} settings of the pack`) + (r.sol ? say('Project Sol', `Its maps, ${room4(r.sol)}, are not copied. ${r.solBack ? 'The saved download can bring them back.' : 'Getting them back means a new download.'}`) : '')
      + say('Stays', 'Your keybinds and your own lines in autoexec.cfg') + (r.own ? say('Your mods', `<span id="mods">${ownText()}</span>`) : '') + say('Backup', `A copy of about ${room4(r.size)} is made first, so you can undo this`)
      + (r.own ? only(flip(`data-act="own" aria-checked="${ask.own}"`, 'Keep your own mods', '', String(r.own))) : ''); }],
  clean: [() => { const o = back.backups.old; return [`Delete ${count(o.count, 'old backup')}?`, cancel(`Frees ${room4(o.bytes)}`), ask.busy ? 'Deleting' : 'Delete']; }, () => {
    const b = back.backups, o = b.old, n = o.names;
    return say('Goes', n.length < 9 ? n.map(t => `<span class="day">${timeIn(t)}</span>`).join(' ') : `${o.count} backups from ${dayIn(o.first)} to ${dayIn(o.last)}`) + say('Stays', `The first backup and the newest ones, ${b.count - o.count} in all`) + say('Folder', `${esc(b.dir)}<span class="line">Nothing else in there is touched</span>`); }]
};
const ownText = () => ask.own ? 'They stay and keep loading' : 'They go to the backup too';
async function question(what) {
  const from = ask && state === 'nope' ? ask.from : open, at = state; if (from !== 'about' || at === 'nope' || !back) { if (!await look() || state !== at) return; }
  const can = back && { undo: back.undo && !back.undo.blocked, remove: back.remove, clean: back.backups.old }[what];
  if (!can) { if (at === 'nope') return become('ready', 'about'); if (at === 'failed') { broke({ ...broken(), undo: false, why: `${(back && back.undo && back.undo.blocked) || "This install can't be undone."} Follow HOW TO RESTORE.txt in the backup folder.` }); return words(); } const e = $('#undone'); if (e) { e.textContent = (back && back.undo && back.undo.blocked) || "This can't be undone."; fit(); } return; }
  ask = { what, from, at: at === 'nope' ? ask.at : at, said: at === 'nope' ? ask.said : broken(), own: true }; become('ask', 'ask'); move($('h1'), { opacity: 0, transform: 'translateY(4px)' }); if (byKey.contains('keys')) $('[data-act=stay]').focus();
}
function stay() {
  if (ask.busy) return; if (ask.at === 'failed') broke(ask.said); become(ask.from === 'about' ? 'ready' : ask.at, ask.from); move($('h1'), { opacity: 0, transform: 'translateY(4px)' });
  if (byKey.contains('keys')) { const b = $(ask.at === 'failed' && ask.from === null ? '#sub [data-act=back]' : `#rows [data-act=${{ undo: 'back', remove: 'out', clean: 'tidy' }[ask.what]}]`); if (b) b.focus(); }
}
function keepOwn() { ask.own = !ask.own; check(rows.querySelector('[data-act=own]'), ask.own); $('#mods').textContent = ownText(); }
async function goBack() {
  const q = ask, u = back.undo, own = back.remove ? back.remove.own : 0; if (q.busy) return; if (q.what === 'clean') return clean();
  const had = back, undo = q.what === 'undo', leave = () => { delete body.dataset.back; back = had; stay(); }, quiet = P.busyText || 'Keep Deadlock closed.';
  become('installing'); body.dataset.back = ''; const me = run, p = $('#sub'), h = $('h1'), i = go.firstElementChild; let at = 0; const paint = v => { at = v; fill(i, v); i.textContent = go.lastElementChild.textContent = percent(v); };
  p.textContent = p.is = quiet;
  const step = (name, share, ms) => { if (me !== run || waits) return; if (h.textContent !== name) { h.textContent = name; move(h, { opacity: 0, transform: 'translateY(4px)' }); } const from = at, t0 = performance.now(); cancelAnimationFrame(raf);
    const tick = t => { const k = ms ? Math.min(1, Math.max(0, (t - t0) / ms)) : 1; paint(from + (share - from) * k); if (k < 1) raf = requestAnimationFrame(tick); }; raf = requestAnimationFrame(tick); };
  let r; do {
    if (!await closed(undo ? 'undo' : 'removal', leave, !!r)) return;
    paint(0); h.textContent = undo ? 'Undoing' : 'Removing the pack'; p.textContent = p.is = quiet; r = await (undo ? HOST.undo(step) : HOST.remove(q.own, step));
  } while (me === run && r.running);
  delete body.dataset.back; if (me !== run) return;
  if (!r.ok) { broke(r); return become('nope'); }
  went = { ...q, u, kept: q.what === 'remove' && q.own && own > 0, notes: r.notes || [], check: !!r.check, steam: '' }; met.clear(); brought = ''; take(HOST.read() || P.empty()); known = P.settings.length + P.mods.length;
  become('went', 'went'); move(h, { opacity: 0, transform: 'translateY(4px)' }, 200);
}
async function clean() {
  ask.busy = true; go.inert = true; words(); const r = await HOST.cleanBackups(back.backups.old.names); go.inert = false; back = undefined;
  tidied = r.freed ? room4(r.freed) + ' freed' : 'nothing freed'; if (r.why) tidied += `. ${r.why}`; const t = tidied; become('ready', 'about'); tidied = t;
}
const wentWords = () => went.what === 'remove' ? ['The pack is out', went.kept ? 'Only your own mods load now' : went.check ? 'One step left: let Steam check the files' : 'The game is as Valve ships it', 'Close']
  : ['Undone', went.u.what === 'removal' ? 'The pack is back in your game' : went.u.first ? 'The game is as it was before the pack' : went.u.to ? `Your game has pack ${esc(went.u.to)} again` : 'Your game is as it was before', 'Close'];
const wentPanel = () => (went.notes.length ? `<p class="facts"><span>${went.notes.map(esc).join(' ')}</span></p>` : '')
  + (went.what === 'remove' ? `<div class="say ways" id="steam">${steamRow()}</div>` : '')
  + `<p class="facts${went.what === 'remove' || went.notes.length ? '' : ' end'}"><span>${link('backup', 'Your old files are in the backup')}</span>${went.what === 'remove' ? `<span id="undone">${link('back', 'Undo')}</span>` : link('again', 'Change something')}</p>`;
// Steam's own check only ever starts with a press of this link. check: nothing shows that the gameinfo.gi put in is the one of the installed game version
const steamRow = () => `<b>${went.check ? 'Recommended' : 'Optional'}</b><span>${went.steam ? esc(went.steam) : link('steam', went.check ? 'Let Steam check the game files' : 'Let Steam check the game files too')}<span class="line">${went.check ? 'gameinfo.gi may be from an older version of the game. Steam then puts the right one in' : 'Steam puts changed game files back'}. It may take a few minutes.${went.kept ? ' Your own mods stop loading then.' : ''}</span></span>`;
async function steamCheck() { const w = went, r = await HOST.steamCheck(); w.steam = r || 'Steam is checking now. You can close this app.'; if (open === 'went') { $('#steam').innerHTML = steamRow(); fit(); } }

/* ---------- updates: the app and the pack have a version each. host.js does the work and reports it with APP.update() ---------- */
const now = $('#now'), turning = $('#check svg'); let known = P.settings.length + P.mods.length, up = { state: '' }, seen = '', next = null, timer = 0, bye = 0, idle = true;
for (const n of ['pointerdown', 'keydown']) addEventListener(n, () => { idle = false; }, true);
// a newer pack is on this PC than in the game. Its version may be the same: one mod changed
const newer = () => !s.fresh && !s.dropped && (P.newer ?? (!!P.packInGame && P.pack !== P.packInGame));
// what is waiting for Install, by name. The version of the pack stays the same when only mods changed; a name that is too long for one line is counted instead
const arrival = () => { const l = P.whatsNew || [], one = l.length === 1 && `${l[0].name} v${l[0].version}`; return P.pack !== P.packInGame ? [`Pack ${P.pack}`, 'is'] : one && one.length < 21 ? [one, 'is'] : l.length > 1 ? [`${l.length} mod updates`, 'are'] : [l.length ? '1 mod update' : 'An update', 'is']; };
const one = v => `<span class="one">${esc(v)}</span>`;   // a version never breaks at its hyphen
const share = u => Math.round((u.share || 0) * 100) + '%';
// the line in the versions panel: the same in a full sentence
const status = () => (({ checking: 'Checking now.', current: up.stale ? `GitHub gave an older answer. ${seen ? `Last checked at ${esc(seen)}` : 'Try again in five minutes'}.` : P.pack ? `Nothing newer than pack ${one(P.pack)}, checked at ${esc(up.at)}.` : `No pack for this app yet, checked at ${esc(up.at)}.`, downloading: `Downloading ${up.what === 'mods' ? 'mods' : up.what + ' ' + one(up.version)}, ${share(up)}.`, offline: `No connection at ${esc(up.at)}. The app works with the pack it has.`, closed: `The pack's page on GitHub is still private, so the app can't check yet. It works with the pack it has.`,
  restart: `App ${one(up.version)} is downloaded and starts the next time you open the app. ${link('restart', 'Restart now')}`, pack: `${one(arrival()[0])} downloaded at ${esc(up.at)}.`, failed: `${esc(up.why)} <span class="one">${link('check', 'Try again')}${COPY}</span>` }[up.state] || (first && fetching ? `Getting the mods, ${percent(first.share)}.` : 'Not checked yet.')) + (newer() ? P.pack !== P.packInGame ? ` Your game has pack ${one(P.packInGame)} until you press Install.` : ' Not in your game until you press Install.' : ''));
// the same in the title bar, in as few words as possible. Downloaded and installed are never mixed up
const told = () => ({ checking: 'Checking', current: state === 'installing' ? '' : up.stale ? seen ? `Last checked at ${esc(seen)}` : 'Try again in 5 minutes' : !newer() && !s.dropped ? `You have the latest pack, ${esc(P.pack)}` : s.dropped || P.pack !== P.packInGame ? `Pack ${esc(P.pack)} is the latest` : 'The latest mods are downloaded',
  downloading: `${up.what === 'app' ? 'New app version' : up.what === 'mods' ? 'Mods' : up.version && up.version !== P.pack ? 'Pack ' + esc(up.version) : 'New mods'} <span aria-hidden="true">${share(up)}</span>`, restart: link('restart', 'Restart to update the app'),
  pack: state === 'ready' ? `${esc(arrival()[0])} downloaded` : newer() ? link('again', esc(arrival().join(' ')) + ' ready') : '', offline: 'No connection', failed: link('about', 'Update failed'), closed: 'Updates are off' }[up.state] || '');
// beside a long version number (a beta, a practice copy) "You have the latest pack" doesn't fit: then it says the same in fewer words. Every other line keeps its link and its share
function bar(t) { now.innerHTML = t; if (t.startsWith('You have the latest pack,') && now.scrollWidth > now.clientWidth) now.textContent = now.textContent.replace('You have the latest', 'Latest'); }
// a pack has been downloaded while the window is open, also one that takes the place of another that was waiting: the heading comes up in mustard and cools down
const arrived = h => h.animate([{ transform: 'translateY(8px)', opacity: 0, color: '#c08f1f', easing: 'cubic-bezier(.22,1,.36,1)' }, { transform: 'none', opacity: 1, color: '#c08f1f', offset: .16 }, { color: '#c08f1f', offset: .6 }, {}], 1800);
function update(u) {   // the arrow always finishes its turn, so a quick answer doesn't flicker
  next = u; if (timer) return; const a = turning.getAnimations()[0], wait = up.state === 'checking' && u.state !== 'checking' && a ? 900 - a.currentTime % 900 : 0;
  if (wait) timer = setTimeout(() => { timer = 0; report(next); }, wait); else report(u);
}
function report(u) {
  const same = up.state === u.state && up.what === u.what; up = u; if (u.state === 'current' && !u.stale || u.state === 'pack') seen = u.at; body.dataset.up = u.state; $('#check').style.setProperty('--p', u.share || 0); clearTimeout(bye); now.classList.remove('bye');
  if (u.state === 'pack') { s = full(seeing(s)); read = seeing(read); if (was) was = seeing(was); const n = P.settings.length + P.mods.length; if (n !== known) { known = n; led = false; if (open && open !== 'news') build(open); } else if (/changes|paste/.test(open)) rows.innerHTML = PANELS[open](); }   // picks stay; what the new pack adds starts as on a first install and is marked "New"
  const alone = u.state === 'restart' && idle && !open && (state === 'ready' || !!first && state !== 'installing'), t = alone ? 'Restarting' : told();
  if (same && now.querySelector('span')) now.querySelector('span').textContent = share(u); else { bar(t); if (t) move(now, { opacity: 0 }); }
  if (/current|closed/.test(u.state) || u.state === 'pack' && state === 'ready') bye = setTimeout(() => now.classList.add('bye'), u.state === 'pack' ? 6000 : 3000);
  if ($('#upd')) $('#upd').innerHTML = status(); const h = $('h1'), old = h.textContent; words(); if (u.state === 'pack' && state === 'ready' && newer()) arrived(h); else if (h.textContent !== old) move(h, { opacity: 0, transform: 'translateY(4px)' });
  if (alone) HOST.restart(copy(s)); else fit();
}
// the first start of a new version: its number rolls over in the title bar and its changelog is open, this one time
function welcome() {
  const v = $('#about span'); v.textContent = P.version; if (!P.updatedFrom || state !== 'ready') return; build('news'); hint.textContent = 'To read this again, click Deadlock Pack at the top.'; fit(); HOST.seen();
  v.textContent = P.updatedFrom; setTimeout(() => { v.textContent = P.version; v.animate([{ transform: 'translateY(6px)', opacity: 0, color: '#c08f1f' }, { transform: 'none', opacity: 1, color: '#c08f1f', offset: .25 }, { color: '#c08f1f', offset: .6 }, {}], { duration: 1000, easing: 'ease-out' }); }, 600);
}

/* ---------- input ---------- */
nav.insertAdjacentHTML('beforeend', Object.entries(P.topicOf).map(([t, n]) => `<button data-t="${t}">${n}</button>`).join('') + '<button data-t="full">Full list</button>');
// "Use everything recommended" keeps what was picked, own mods too, so it can come back: every line of the list as it stands there. What is picked meanwhile in other rows stays
const mineAgain = () => merge(aside.mine, aside.after, s);
function useRecommended() { const mine = aside ? merge(s, aside.after, aside.mine) : copy(s); P.reset(s); Object.keys(s.skins).forEach(k => s.skins[k] = true); aside = { mine, after: copy(s) }; sync(); swapped('undo', '#dedede'); }
function putBack() { s = mineAgain(); aside = null; sync(); swapped('reset', '#a0a0a0'); }
// the list stays where it is: its lines change their colour, the link under them its words
function swapped(act, from) {
  const b = rows.querySelector(`[data-act=${act}]`); if (!b) return; if (byKey.contains('keys')) return b.focus();
  move(b, { opacity: 0, transform: 'translateY(6px)' }); $$('.kv b', b.parentNode).forEach(e => e.animate([{ color: from }, {}], 180));
}
// "Copy details", for somebody who helps. The answer stands in the link itself, which has room for the longest one, so nothing moves
async function details(b) {
  const ok = await HOST.details(b.closest('#upd') ? up.why : `${$('h1').textContent}. ${$('#sub').firstChild.textContent.trim()}`), say = t => { b.textContent = t; };
  say(ok ? 'Copied' : 'Could not copy'); clearTimeout(b.back); b.back = setTimeout(say, ok ? 2000 : 4000, 'Copy details');
}

/* ---------- a setup to share: the picks as a line of text, and what a pasted one would change. shared/setup-code.js has the text ---------- */
const CODE = window.SETUPCODE; let cameFrom = null, copied = 0;
async function copySetup() {
  const b = rows.querySelector('[data-act=copy]'), done = await HOST.copy(CODE.write(P, s, LIMITS.fov));
  b.style.minWidth = b.offsetWidth + 'px'; b.textContent = done ? 'Copied' : 'Not copied'; clearTimeout(copied); copied = setTimeout(() => { b.textContent = 'Copy setup'; }, 1500);
}
// null: the page wasn't let at the clipboard. With Ctrl+V the player hands it over
function pasted(text) {
  if (/getting|nonet|lost|installing|ask/.test(state)) return; if (open !== 'paste') cameFrom = nav.querySelector(`[data-t="${open}"]`) ? open : null;
  given = text === null ? { problem: 'shut' } : CODE.read(text); older = 0; state = body.dataset.state = 'ready'; build('paste'); const b = rows.querySelector('.link'); if (b && byKey.contains('keys')) b.focus();
}
function leave() { const b = nav.querySelector(`[data-t="${cameFrom}"]`), keys = byKey.contains('keys'); build(cameFrom); if (keys && b) (rows.querySelector('[data-act=paste]') || b).focus(); }
const PROBLEM = { none: 'There is no setup in the clipboard. Copy the line your friend sent, then try again.', broken: 'This setup is incomplete. Copy the whole line again.', newer: 'This setup is from a newer app. Update the app first.', shut: 'Press Ctrl+V to paste the setup.' };
function offered() {
  if (given.problem) return say('Paste setup', PROBLEM[given.problem], /none|broken/.test(given.problem) ? link('paste', 'Try again') : '');
  if (given.used) return `<p class="lead">Picked. Now press Install</p>${given.used}${say('', link('mine', 'Put mine back'), '', 'pair')}`;
  const x = CODE.use(P, s, given, LIMITS.fov), t = between(s, x.next); if (t.ids.length) return `<p class="lead">This setup changes</p>${differs(t, x)}${say('', link('use', 'Use this setup') + link('leave', 'Leave it'), '', 'pair')}`;
  const out = leftOut(x); return say('Paste setup', `You already have ${out ? 'the rest of ' : ''}this setup picked.`, out ? '' : link('leave', 'Close')) + (out && out + say('', link('leave', 'Close'), '', 'pair'));
}
// the picks of `a` that are others in `b`. Texture resolution, filtering and shader detail are one line when both have a preset
function between(a, b) {
  const t = { from: [], on: [], off: [], ids: [] }, whole = [a, b].every(x => P.presetOf(x) !== 'mix');
  for (const d of P.settings) { const id = d.id, old = P.label(a, id), now = P.label(b, id); if (old === now) continue; if (id !== 'preset') t.ids.push(id); if (whole ? PARTS.includes(id) : id === 'preset') continue; if (d.toggle) t[P.value(b, id)].push(d.name); else t.from.push([d.name, low(old), low(now), id]); }
  for (const { name } of P.mods) if (!P.asChoice[name] && !a.mods[name] !== !b.mods[name]) { t.ids.push(name); t[b.mods[name] ? 'on' : 'off'].push(name); }
  return t;
}
function differs(t, x) {
  const names = (w, l) => l.length ? say(w, l.map(esc).join(', ')) : '', big = id => id === 'light' && x.next.light === 'sol' && !(was && was.light === 'sol') ? ', a download of 1 GB' : '';
  const own = [...x.kept.length > 4 ? [`${x.kept.length} picks that are not in this setup`] : x.kept, 'resolution', 'processor type', 'IAD keybind', ...P.mods.filter(CODE.byShape).map(m => m.name), ...s.own.fps === undefined ? [] : ['FPS limit'], ...P.skins.length ? ['your own mods'] : []];
  return (t.from.length ? say('Settings', t.from.map(([n, a, b, id]) => `<span class="kv line">${esc(n)} from ${esc(a)} to <b>${esc(b)}</b>${big(id)}</span>`).join('')) : '') + names('On', t.on) + names('Off', t.off) + leftOut(x) + say('Stays as it is', `<span class="kv line">${esc(own[0][0].toUpperCase() + own.join(', ').slice(1))}</span>`);
}
// what this pack or this PC can't do
function leftOut(x) {
  const n = x.unknown, l = [n && `${n} pick${n > 1 ? 's' : ''} ${x.newer ? `from the newer pack ${x.version}. Yours is ${P.pack}` : `your pack doesn't have`}.`, x.noSol && "Project Sol can't be picked on this PC right now."].filter(Boolean);
  return l.length ? say('Left out', esc(l.join(' '))) : '';
}
function putAll(x, to, ids) { for (const id of ids) if (P.by[id]) P.put(x, id, P.value(to, id)); else if (id in x.mods) x.mods[id] = to.mods[id]; return x; }
// "Put mine back" gives back every pick the setup has changed, as it was before the first of several that were tried. The rest stays as it is by then
function useSetup() {
  const x = CODE.use(P, s, given, LIMITS.fov), mine = swap ? putAll(copy(s), swap.mine, swap.ids) : copy(s); given.used = differs(between(s, x.next), x);
  swap = { mine, ids: between(mine, x.next).ids, aside: swap ? swap.aside : aside, given }; s = x.next; aside = null; sync(); swapped('mine');
}
function mineBack() { putAll(s, swap.mine, swap.ids); aside = swap.aside; given = swap.given; given.used = ''; swap = null; if (open === 'paste') sync(); else { cameFrom = open; build('paste'); } swapped('use'); }
addEventListener('paste', e => { if (e.target.closest?.('.box')) return; e.preventDefault(); pasted(e.clipboardData.getData('text/plain')); });

const ACTS = {
  copy: copySetup, paste: async () => pasted(await HOST.pasted()), use: useSetup, mine: mineBack, leave,
  plan: () => toggle('plan'), about: () => toggle('about'), changes: () => toggle('changes'), shut: () => toggle(open), older: allVersions, check: () => HOST.check(), restart: () => state !== 'installing' && HOST.restart(copy(s)), fine: () => { fine = true; sync(); rows.querySelector('[data-row=textures] [tabindex="0"]').focus({ focusVisible: false }); }, reset: useRecommended, undo: putBack, forget, again: () => become('ready'), hold,
  what: tell, group: () => { const to = !groupOn(); inGroup().forEach(m => { s.mods[m.name] = to; s.touched[m.name] = true; }); sync(); },
  back: () => question('undo'), out: () => question('remove'), tidy: () => question('clean'), stay, own: keepOwn, steam: steamCheck,
  details, menu: setMenu, backup: () => HOST.open('backup'), log: () => HOST.open('log'), folder: async () => { const r = await HOST.chooseFolder(); if (!r) return; if (r === true) { met.clear(); take(HOST.read() || s); recall(); return become('ready'); }
    wrong = r; words(); if (open === 'about') rows.innerHTML = PANELS.about(); fit(); move(state === 'lost' ? $('#sub') : rows.querySelector('[data-act=folder]').parentNode.querySelector('.line'), { opacity: 0, transform: 'translateY(4px)' }); }
};
document.addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b) return; const d = b.dataset;
  if (b.id === 'check') return first ? !fetching && fetchMods() : up.state !== 'checking' && up.state !== 'downloading' && HOST.check(); if (d.win) return HOST[d.win](); if (d.t) return toggle(d.t); if (b.id === 'about') return toggle('about'); if (d.act) return ACTS[d.act](b);
  if (b === go) { if (first && first.problem && state === 'ready') return fetchMods(); return { ready: install, failed: install, done: () => HOST.close(), lost: ACTS.folder, getting: () => {}, nonet: fetchMods, ask: goBack, went: () => HOST.close(), nope: () => question(ask.what), installing: () => {} }[state](); }
  if (d.group) { meet(); const l = Object.keys(P.groups), dir = Math.sign(l.indexOf(d.group) - l.indexOf(group)); group = d.group; unrolled(); hint.textContent = ''; aimed = false; sync(); return dir && enter(dir, () => $$('#rows>[data-in]:not([hidden])')); }
  if (d.id && d.id === refused) refused = '';
  if (d.id) P.put(s, d.id, typed(P.by[d.id], d.v)); else if (d.tog) P.put(s, d.tog, P.value(s, d.tog) === 'on' ? 'off' : 'on'); else if (d.mod) { s.mods[d.mod] = !s.mods[d.mod]; s.touched[d.mod] = true; } else if (d.skin) s.skins[d.skin] = !s.skins[d.skin]; else if (d.own) s.own[d.own] = !s.own[d.own];
  sync(); tip(b); if (d.v === 'custom') { const w = $('[data-size=cw]'); w.focus(); w.select(); }
});
for (const n of ['pointerover', 'focusin']) rows.addEventListener(n, e => e.pointerType !== 'touch' && tip(e.target));
rows.addEventListener('pointerleave', legend);
// while a slider is dragged its marks are out of the way; they come back where they still differ
let held = null; const letGo = () => { if (held) held.track.classList.remove('moving', 'quick'); held = null; };
rows.addEventListener('pointerdown', e => { if (e.target.type === 'range') held = { track: e.target.parentNode, n: 0 }; }); for (const n of ['pointerup', 'pointercancel', 'blur']) addEventListener(n, letGo);
rows.addEventListener('input', e => { const i = e.target, d = i.dataset; if (refused) { refused = ''; if (i.type !== 'range') sync(); } if (held && i.type === 'range') { held.track.classList.add('moving'); held.track.classList.toggle('quick', ++held.n > 1); } if (d.size) { s[d.size] = i.value.replace(/\D/g, '').slice(0, 5); sync(); return tip(i); } if (d.slide) s[d.slide] = P.by[d.slide].opts[+i.value].id; else if ('fov' in d) s.fov = +(+i.value).toFixed(2); else return; sync(); tip(i); });
rows.addEventListener('change', e => { const i = e.target, k = i.dataset.size;
  const accept = (id, v) => { const ok = allowed(id, v); refused = ok || !i.value.trim() ? '' : id; return ok; };   // an emptied box just gets its number back
  if (i.id === 'fov') { const v = parseFloat(i.value.replace(',', '.')); if (accept('fov', v)) s.fov = v; i.value = P.label(s, 'fov'); tip(i); }
  if (k) { if (!accept('res', +s[k])) s[k] = s.now.split(/\D+/)[k === 'cw' ? 0 : 1] || (k === 'cw' ? '1920' : '1080'); i.value = s[k]; } sync(); if (k) tip(i); if (refused) move(rows.querySelector(`[data-row=${refused}] .only`), { opacity: 0, transform: 'translateX(-4px)' }); });
document.addEventListener('keydown', e => {
  if (e.key === 'Escape' && open === 'paste') return leave();
  if (e.key === 'Escape' && open && /ready|lost|getting|nonet/.test(state)) { const b = nav.querySelector(`[data-t="${open}"]`); toggle(open); return b && b.focus(); }
  if (e.key === 'Enter' && e.target.matches('.box')) return e.target.blur();
  if (e.key === 'Escape' && state === 'ask') return stay();
  const r = e.target.closest('[role=radio],[role=tab]'); if (!r || !/^Arrow/.test(e.key)) return; e.preventDefault();
  const l = $$('[role=radio],[role=tab]', r.parentNode), n = l[(l.indexOf(r) + (/Right|Down/.test(e.key) ? 1 : l.length - 1)) % l.length]; n.focus(); if (n.dataset.v !== 'custom') return n.click(); s.res = 'custom'; sync(); tip(n);
});
let wide = innerWidth; addEventListener('resize', () => { soon(); if (innerWidth !== wide) { wide = innerWidth; sync(true); } });
begin(); document.fonts.ready.then(() => sync(true)); body.dataset.state = state; sync(true);
window.APP = { update, sync }; if (first) { $('#about span').textContent = P.version; fetchMods(); } else { welcome(); if (!HOST.scenes) HOST.check(); }   // the check on every launch, once the window is there

/* ---------- for the preview page and the tests; the real app can drop the lines below ---------- */
Object.assign(APP, { show: toggle, at(x) { P.updatedFrom = ''; Object.assign(P, x); clearTimeout(timer); timer = 0; idle = true; older = 0; fine = led = false; met.clear(); group = 'fps'; up = { state: '' }; seen = ''; body.dataset.up = ''; now.innerHTML = ''; first = HOST.empty ? nothing() : null; fetching = later = go.inert = false; waits = seenView = null; trying = tries = 0; brought = ''; delete body.dataset.waits; begin(); become(state); if (first) { $('#about span').textContent = P.version; fetchMods(); } else welcome(); } });
Object.defineProperties(APP, Object.getOwnPropertyDescriptors({ get up() { return up; }, get s() { return s; }, get was() { return was; }, get open() { return open; }, get state() { return state; }, sync, go(who, what) {
  if (who) { take(HOST.samples[who]()); fine = led = false; group = 'fps'; } if (what === 'done') { state = body.dataset.state = 'installing'; finish(); } else if (PANELS[what]) { become('ready'); toggle(what); } else if (what === 'installing') install(); else { broke({ why: 'Deadlock is running. Close it, then try again.' }); become(what || 'ready'); } } }));
const go2 = (who, what) => HOST.scenes[what] ? HOST.scenes[what]() : (HOST.scenes.none(), APP.go(who, what));
addEventListener('message', e => { const m = e.data; if (m && m.dlp) go2(m.start, m.state); });
const [who, what] = location.hash.slice(1).split('/'); if (HOST.scenes) go2(HOST.samples[who] ? who : 'yours', what || 'current');
}
