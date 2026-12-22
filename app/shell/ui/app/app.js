// The app window. Plain DOM, no framework. `s` is the setup as picked, `was` is what is in the game now.
// shared/model.js says what each setting is, host.js is the world outside.
// A panel is built once when it opens. sync() then only updates what changed, so plates and switches slide on their own.
{
const P = window.PACK, HOST = window.HOST, $ = q => document.querySelector(q), $$ = (q, r = document) => [...r.querySelectorAll(q)];
const body = document.body, nav = $('nav'), line = $('#line'), panel = $('#panel'), rows = $('#rows'), hint = $('#hint'), go = $('#go');
const esc = t => String(t).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c])), copy = x => JSON.parse(JSON.stringify(x));
const byKey = document.documentElement.classList; for (const [n, on] of [['keydown', true], ['pointerdown', false]]) addEventListener(n, () => byKey.toggle('keys', on), true);   // a key press changes things at once, see app.css
const move = (e, from, ms = 180) => byKey.contains('keys') || e.animate([from, {}], { duration: ms, easing: 'cubic-bezier(.22,1,.36,1)' });
const FINE = ['textures', 'filter', 'shader', 'cpu', 'farz', 'ext'];   // behind "Fine-tune"
let s, was, state, open = null, older = false, fine = false, group = 'fps', led = false, why = '', ended = '', run = 0, raf = 0;
// `x` is the setup as read from the game. A key it leaves out is something this player's pack didn't have yet: that starts as recommended and is marked "New"
const full = x => { const r = P.empty(); return { ...r, ...x, fresh: !!x.fresh, mods: { ...r.mods, ...x.mods } }; };
const take = x => { s = full(x); was = x.fresh ? null : copy(x); };
const notes = (...l) => l.filter(Boolean).map(t => `<span>${t}</span>`).join('');
const isNew = id => { const d = P.by[id]; return !!was && (!d ? !(id in was.mods) : d.mod ? !(d.mod in was.mods) : !d.only && id !== 'preset' && !(id in was)); };
const inGame = id => was && !isNew(id) && P.usable(was, id) ? String(P.value(was, id)) : null;   // the choice that is in the game now
const begin = () => { const found = HOST.read(), kept = HOST.picks(); take(found || P.empty()); if (kept) s = kept; state = found ? 'ready' : 'lost'; }; begin();

/* ---------- what differs from the recommended setup ---------- */
const skinsOff = () => Object.keys(s.skins).filter(k => !s.skins[k]);
const mine = t => [...P.changes(s).filter(id => P.by[id].topic === t).map(id => `${P.by[id].name}: ${P.label(s, id)}`), ...(t === 'mods' ? P.off(s).map(m => m.name + ' off') : t === 'yours' ? skinsOff().map(k => k + ' off') : [])];
const news = t => [...P.settings.filter(d => d.topic === t && isNew(d.id)).map(d => d.name), ...(t === 'mods' ? P.mods.filter(m => !P.asChoice[m.name] && isNew(m.name)).map(m => m.name) : [])];
const all = () => Object.keys(P.topicOf).flatMap(mine);

/* ---------- pieces ---------- */
const opt = (d, v) => d.opts.find(o => String(o.id) === String(v)), typed = (d, v) => typeof d.rec === 'number' ? +v : v;
const OLD = 'partly outdated', BEHIND = 'Deadlock has updated a few of these files since. It still works.';
const gain = f => f ? `<em>${f.replace('~', 'about ')} FPS</em>` : '';
const link = (act, t) => `<button class="link" data-act="${act}">${t}</button>`;
const row = (d, control) => `<div class="row" data-row="${d.id}"${d.group ? ` data-in="${d.group}"` : ''}>${control}</div>`;
const head = d => `<span class="nm" id="n-${d.id}">${d.name}<small></small></span>`;
const choice = (d, o) => { const [name, note] = String(o.label).split(/ (?=lowest$|highest$)/); return `<button role="radio"${o.id === d.rec ? ' class="rec"' : ''} data-id="${d.id}" data-v="${o.id}">${o.id === 'keep' ? esc(s.now) : name}${note ? `<em>${note}</em>` : ''}${gain(o.fps)}</button>`; };
const choices = d => `<div class="seg" role="radiogroup" aria-labelledby="n-${d.id}"><i></i>${d.opts.filter(o => d.id !== 'res' || o.id.replace('x', '×') !== s.now).map(o => choice(d, o)).join('')}</div>`;   // no size twice
const seg = id => row(P.by[id], head(P.by[id]) + choices(P.by[id]));
const flip = (attr, name, fps, note) => `<button class="flip" role="switch" ${attr}><span class="nm">${esc(name)}<small>${notes(note)}</small></span>${gain(fps)}<i class="sw"></i></button>`;
const track = input => `<span class="track"><span class="fill"><span></span></span><i class="ring"></i><i class="best"></i>${input}<i class="knob"></i></span>`;   // a slider carries the same two marks as the choices
const tog = id => row(P.by[id], flip(`data-tog="${id}"`, P.by[id].name, P.by[id].fps, P.by[id].old && OLD));
const only = (html, attr = '', cls = '') => `<div class="row ${cls}" ${attr}>${html}</div>`;
const box = (attr, name) => `<input class="box" ${attr} inputmode="decimal" aria-label="${name}">`;
const say = (name, t, extra = '') => `<div class="say"><b>${name}</b><span>${t}${extra}</span></div>`;
// the most files one of the pack's mods shares with this one
const shared = note => { const n = Math.max(0, ...(note.match(/\d+(?= shared)/g) || [])); return n ? `${n} shared file${n > 1 ? 's' : ''}` : ''; };
const list = a => a.map(esc).join(', ') + '.';

const PANELS = {
  map: () => seg('light') + seg('solv') + seg('solc') + tog('low') + seg('snow') + tog('hide'),
  graphics: () => row(P.by.res, head(P.by.res) + choices(P.by.res) + `<div class="size">${box('data-size="cw"', 'Width')}×${box('data-size="ch"', 'Height')}</div>`)
    + row(P.by.fov, `${head(P.by.fov)}<div class="sl">${track('<input type="range" min="1.6" max="3" step=".05" data-fov aria-labelledby="n-fov">')}${box('id="fov"', 'Field of view')}</div>`)
    + (s.own.fps === undefined ? '' : only(flip('data-own="fps"', `Keep your FPS limit of ${P.fpsLimit || 240}`))) + seg('preset') + only(link('fine', 'Fine-tune'), 'id="more"') + FINE.map(seg).join(''),
  sound: () => row(P.by.voice, `${head(P.by.voice)}<div class="sl">${track(`<input type="range" min="0" max="${P.by.voice.opts.length - 1}" data-slide="voice" aria-labelledby="n-voice">`)}<output></output></div>`) + tog('bind'),
  mods: () => only(`<div class="seg" role="radiogroup" aria-label="Kind of mod"><i></i>${Object.entries(P.groups).map(([g, t]) => `<button role="radio" data-group="${g}">${t}</button>`).join('')}</div>${link('group', '')}`, 'id="groups"')
    + P.settings.filter(d => d.mod).map(d => seg(d.id)).join('') + P.mods.filter(m => !P.asChoice[m.name]).map(m => only(flip(`data-mod="${esc(m.name)}"`, m.name, m.fps, m.old && OLD), `data-in="${m.group}"`, m.group === 'fps' ? '' : 'half')).join(''),
  yours: () => P.skins.map(k => only(flip(`data-skin="${esc(k.name)}"`, k.name, '', shared(k.note)))).join(''),
  plan: () => { const p = P.plan(s), c = P.changes(s), off = [...P.off(s).map(m => m.name), ...skinsOff()], kv = (a, b, cls = '') => `<span class="kv ${cls}">${a} <b>${esc(b)}</b></span>`;
    return (c.length + off.length ? say('Your changes', c.map(id => `<span class="kv line">${P.by[id].name} <b>${esc(P.label(s, id))}</b>, recommended <b>${id === 'res' ? 'as you play now' : esc(P.recLabel(id))}</b></span>`).join('') + (off.length ? `<span class="kv line">Off <b>${off.map(esc).join(', ')}</b></span>` : ''), link('reset', 'Use everything recommended')) : '')
    + say(p.count + ' mods', list(p.on.concat(p.extra))) + (p.kept.length ? say('Yours stay', list(p.kept.map(k => k.name))) : '') + (p.gone.length ? say('Yours removed', list(p.gone.map(k => k.name))) : '')
    + say('Settings', [['About', `+${P.configFps(s)}% FPS`], ...p.screen, ...p.look, ...p.fight].map(([a, b]) => kv(a, b)).join(' ')) + say('Backup', esc(P.backup)); },
  about: () => { const app = P.NEWS.app, pack = P.NEWS.pack, k = newer(), now = k ? since(pack, P.packInGame) : pack.slice(0, 1), a = app.slice(0, 1).map(x => version('App', x)).join(''), p = now.map(x => version(k ? 'New pack' : 'Pack', x)).join('');
    return `<div class="say"><b>Updates</b><span id="upd">${status()}</span></div>` + (k ? p + a : a + p) + (older ? pack.slice(now.length).map(x => version('Pack', x)).join('') + app.slice(1).map(x => version('App', x)).join('') : say('', link('older', 'Earlier versions')))
      + say('Game folder', esc(P.path), link('folder', 'Change')); },
  // once, on the first start after the app has updated itself: everything new since the version it came from
  news: () => `<p class="lead">The app is now ${esc(P.version)}${link('shut', 'Close')}</p>` + since(P.NEWS.app, P.updatedFrom).flatMap(x => x[1]).map(t => `<p class="item">${esc(t)}</p>`).join(''),
  // the finished screen: what this setup gains. The figures are the pack's estimate and CompLock's tests, never a measurement of this PC
  done: () => { const g = P.gains(s), k = Object.values(s.skins).filter(Boolean).length;
    return `<div class="big"><b>+<span>${P.configFps(s)}</span>%</b><p>FPS from the settings, by the pack's estimate</p></div>` + (g.length ? `<ul class="bars">${g.map((x, i) => `<li><span>${esc(x.name)}</span><i style="--w:${Math.min(100, x.n * 10)}%;--n:${i}"></i><em>${x.fps}</em></li>`).join('')}<p>FPS in CompLock's tests, not on this PC</p></ul>` : '')
      + `<p class="facts"><span>${P.plan(s).count} mods in place</span>${k ? `<span>Your ${k} own mod${k > 1 ? 's' : ''} kept</span>` : ''}${link('again', 'Change something')}</p>`; }
};

// the two changelogs, newest first: [version, [line, line]]
const version = (name, [v, lines]) => `<div class="say"><b>${name}<i>${esc(v)}</i></b><span>${lines.map(t => `<span class="kv line"><b>${esc(t)}</b></span>`).join('')}</span></div>`;
const since = (list, v) => list.slice(0, Math.max(1, list.findIndex(x => x[0] === v)));

// one line at the foot of the panel explains the choice pointed at, or the row around it
function tip(e) {
  const o = e.closest('[data-id]'), f = e.closest('.flip'), r = e.closest('[data-row]'); let t = '';
  const small = e.closest('.nm small'); if (small && small.textContent.includes(OLD)) t = BEHIND;
  else if (o) { const d = P.by[o.dataset.id], v = o.dataset.v; t = (v === 'keep' ? `As you play now${s.hz ? `, at ${s.hz} Hz` : ''}.` : opt(d, v).tip) + mark(d.id, v); }
  else if (r) { const d = P.by[r.dataset.row]; t = d.id === 'fov' ? `${P.label(s, 'fov')} is about ${P.degrees(s.fov)}° wide. ${d.about}` : d.about; t += P.usable(s, d.id) ? about(d.id) : ` It is part of ${P.by[d.needs].name}, which is off.`; }
  else if (f && f.dataset.mod) { const m = P.mods.find(m => m.name === f.dataset.mod); t = m.tip + (isNew(m.name) ? NEW : !s.mods[m.name] ? ' Recommended on.' : was && was.mods[m.name] ? SAME : ' As recommended.'); }
  else if (f && f.dataset.skin) { const k = P.skins.find(k => k.name === f.dataset.skin); t = s.skins[k.name] ? k.note || 'Stays as it is.' : 'Moves to the backup.'; }
  else if (f && f.dataset.own) t = 'The pack itself sets no limit.'; else if (e.closest('#more')) t = 'Six more settings, for when the preset is not enough.'; else if (e.closest('[data-act=group]')) t = 'Switches this whole group.'; else return;
  aimed = true; if (hint.textContent !== t) { hint.textContent = t; fit(); }
}

// the same two marks in words, for the choice or the row pointed at
const SAME = ' In your game as recommended.', NEW = ' New in the pack.', low = t => /^O(n|ff)$/.test(t) ? t.toLowerCase() : t;
const mark = (id, v) => { const r = v === String(P.by[id].rec), n = v === inGame(id); return r && n ? SAME : r ? ' Recommended.' : n ? ' In your game now.' : ''; };
const about = id => isNew(id) ? NEW : P.changed(s, id) ? ` Recommended ${id === 'res' ? s.now : low(P.recLabel(id))}.` : id === 'res' && was || inGame(id) === String(P.value(s, id)) ? SAME : ' As recommended.';
// while nothing is pointed at, the foot line says what the two marks mean. Only the marks that are on the screen
let aimed = false;
function legend() {
  const seen = q => $$(q, rows).some(e => e.offsetParent); aimed = false; if (!seen('.rec,.best')) return;
  const key = (l, t) => { const on = l.filter(([q]) => seen(q)); return on.length ? `<span class="key" aria-hidden="true">${on.map(([, c]) => `<i class="${c}"></i>`).join('')}${t}</span>` : ''; };
  const t = key([['.rec', 'bar'], ['.best:not(.off)', 'dot']], 'Recommended') + key([['.now', 'box'], ['.ring:not(.off)', 'ball']], 'In your game now'); if (hint.innerHTML !== t) hint.innerHTML = t;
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
  const l = $$('[role=radio]', seg), b = l.find(on), i = seg.firstElementChild; l.forEach((x, n) => { check(x, x === b); x.tabIndex = x === b || (!b && !n) ? 0 : -1; });
  i.hidden = !b; if (b) { travel(i, b.offsetLeft, b.offsetLeft + b.offsetWidth); i.style.setProperty('--t', b.offsetTop + 'px'); i.style.setProperty('--b', b.offsetTop + b.offsetHeight + 'px'); }
}
let late = 0;   // rows that open together come one after the other
function show(r, on, first) { const was = r.hidden; r.hidden = !on; if (was && on && !first) r.style.setProperty('--m', Math.min(late++, 5)); r.classList.toggle('new', !first && on && (was && !byKey.contains('keys') || r.classList.contains('new'))); }
function sync(first) {
  late = 0; if (first) rows.classList.add('still');   // on opening, everything is simply there. It only slides when something changes
  for (const b of $$('button', nav)) { const c = mine(b.dataset.t), n = news(b.dataset.t); b.classList.toggle('mine', c.length > 0); b.classList.toggle('fresh', n.length > 0); b.title = [...n.map(x => 'New: ' + x), ...c].join('\n'); b.hidden = b.dataset.t === 'yours' && !Object.keys(s.skins).length; b.setAttribute('aria-expanded', String(open === b.dataset.t)); }
  const t = nav.querySelector('[aria-expanded=true]'); if (t) { const z = $$('button:not([hidden])', nav).pop(); line.style.width = z.offsetLeft + z.offsetWidth + 4 + 'px'; travel(line, t.offsetLeft, t.offsetLeft + t.offsetWidth); } line.offsetWidth; line.classList.toggle('on', !!t);
  $('#about').setAttribute('aria-expanded', String(open === 'about' || open === 'news')); words(); panel.classList.toggle('text', open === 'plan' || open === 'about' || open === 'done'); if (open === 'plan') rows.innerHTML = PANELS.plan();
  for (const r of $$('[data-in]', rows)) r.hidden = r.dataset.in !== group;
  for (const r of $$('[data-row]', rows)) { const id = r.dataset.row, d = P.by[id];
    if (d.topic !== 'mods') show(r, P.shown(s, id) && (fine || !FINE.includes(id)), first); if (r.hidden) continue;
    const f = r.querySelector('.flip'), g = r.querySelector('.seg'), i = r.querySelector('[data-slide]'), z = r.querySelector('.size'), can = P.usable(s, id);
    r.classList.toggle('waits', !can); if (g) g.inert = !can;   // what needs another switch keeps its place while that is off, so nothing below it moves
    const here = inGame(id), v = String(P.value(s, id)); note(r, notes(isNew(id) && '<b>New</b>', !can && 'needs ' + P.by[d.needs].name, f && (P.changed(s, id) ? 'recommended ' + low(P.recLabel(id)) : d.old && s[id] === 'on' && OLD))); if (f) check(f, s[id] === 'on'); if (g) { pickIn(g, b => b.dataset.v === v); for (const b of $$('[role=radio]', g)) { const n = b.dataset.v === here; b.classList.toggle('now', n && here !== v); b.setAttribute('aria-description', [b.matches('.rec') ? 'recommended' : '', n ? 'in your game now' : ''].filter(Boolean).join(', ')); } } if (z) { const was = z.hidden; z.hidden = s.res !== 'custom'; if (was && !z.hidden && !first) move(z, { opacity: 0, transform: 'translateY(-4px)' }, 200); }
    const at = x => id === 'fov' ? Math.min(1, Math.max(0, (x - 1.6) / 1.4)) : d.opts.findIndex(o => String(o.id) === String(x)) / (d.opts.length - 1), ring = r.querySelector('.ring');
    if (ring) { r.querySelector('.best').style.setProperty('--x', at(d.rec)); r.querySelector('.best').classList.toggle('off', v === String(d.rec)); ring.classList.toggle('off', here === null || here === v); if (here !== null) ring.style.setProperty('--x', at(here)); }
    if (i) { const n = d.opts.findIndex(o => o.id === s[id]); i.value = n; slide(i, n / (d.opts.length - 1)); i.setAttribute('aria-valuetext', d.opts[n].label); r.querySelector('output').textContent = d.opts[n].label; }
    if (id === 'fov') { const f = r.querySelector('[data-fov]'), n = $('#fov'); f.value = s.fov; slide(f, (s.fov - 1.6) / 1.4); if (document.activeElement !== n) n.value = P.label(s, 'fov'); }
  }
  if ($('#more')) show($('#more'), !fine, first);
  if (open === 'mods') { pickIn($('#groups .seg'), b => b.dataset.group === group); $('#groups .link').textContent = groupOn() ? 'All off' : 'All on'; }
  for (const f of $$('[data-mod]', rows)) { const on = s.mods[f.dataset.mod], m = P.mods.find(m => m.name === f.dataset.mod); check(f, on); note(f, notes(isNew(m.name) && '<b>New</b>', on ? m.old && OLD : 'recommended on')); }
  for (const f of $$('[data-skin]', rows)) check(f, s.skins[f.dataset.skin]); for (const f of $$('[data-own]', rows)) check(f, s.own[f.dataset.own]);
  for (const i of $$('[data-size]', rows)) if (document.activeElement !== i) i.value = s[i.dataset.size];
  if (first) { rows.offsetWidth; rows.classList.remove('still'); } if (!aimed) legend(); fit();
}
const inGroup = () => P.mods.filter(m => m.group === group), groupOn = () => inGroup().every(m => s.mods[m.name]);
let counted = null;
function words() {
  if (state === 'installing') return; const n = all().length, h = $('h1'), p = $('#sub');
  const [title, sub, act] = {
    ready: [s.fresh ? 'Ready to install' : newer() ? 'A new pack is ready' : 'Your setup is ready', (newer() ? link('about', "What's new") : '') + link('plan', n ? `<span class="tick">${n}</span> change${n > 1 ? 's' : ''} from recommended` : `${P.plan(s).count} mods, recommended settings`), 'Install'],
    done: [P.doneTitle || 'Ready to play', P.doneText || link('backup', 'Your old files are in the backup'), 'Close'],
    failed: [ended || 'Nothing was changed', `${esc(why)} ${link('log', 'Open log')}`, 'Try again'],
    lost: ['Deadlock not found', 'Choose the folder named Deadlock.', 'Choose folder']
  }[state]; if (h.textContent !== title) h.textContent = title; const word = go.lastElementChild; if (word.textContent !== act) { if (word.textContent) move(word, { transform: 'translateY(6px)', opacity: 0 }); word.textContent = act; }
  if (p.is !== sub) { p.is = sub; p.innerHTML = sub; const t = p.querySelector('.tick'); if (t && counted !== null && counted !== n) move(t, { transform: `translateY(${n > counted ? 6 : -6}px)`, opacity: 0 }); } counted = state === 'ready' ? n : null;
  for (const [q, t] of [['plan', 'plan'], ['about', 'about']]) { const l = p.querySelector(`[data-act=${q}]`); if (l) l.setAttribute('aria-expanded', String(open === t)); }
}
const end = e => e.offsetTop + e.offsetHeight;
let settle = 0;
function fit() {
  HOST.height(Math.ceil(Math.min(screen.availHeight - 48, open ? panel.offsetTop + 14 + rows.offsetHeight + hint.offsetHeight : nav.offsetHeight ? end(nav) + 8 : end($('main')) + 28)));
  clearTimeout(settle); settle = setTimeout(() => panel.classList.toggle('scroll', panel.scrollHeight > panel.clientHeight + 2), 450);   // only on a screen too low for the whole panel
}
function enter(dir, list) {
  rows.style.setProperty('--dx', dir * 10 + 'px'); rows.style.setProperty('--dy', dir ? '0px' : '-4px'); rows.classList.remove('in'); $$('.come', rows).forEach(r => r.classList.remove('come')); list().forEach((r, i) => { r.classList.add('come'); r.style.setProperty('--n', dir ? 0 : Math.min(i, 5)); }); rows.offsetWidth; if (!byKey.contains('keys')) rows.classList.add('in');
}
function build(t) {
  const order = Object.keys(P.topicOf), dir = order.includes(open) && order.includes(t) ? Math.sign(order.indexOf(t) - order.indexOf(open)) : 0; open = t; panel.hidden = !t; panel.scrollTop = 0; panel.classList.remove('scroll'); hint.textContent = ''; aimed = false; if (t === 'graphics') fine = FINE.some(id => P.changed(s, id));
  if (t === 'mods' && !led) { const n = P.mods.find(m => isNew(m.name)); led = true; if (n) group = n.group; }   // the first time, it opens where the new one is
  rows.innerHTML = t ? PANELS[t]() : ''; sync(true); enter(dir, () => $$('#rows>:not([hidden])'));
}
function toggle(t) { if (state === 'installing') return; older = false; if (state !== 'lost') state = body.dataset.state = 'ready'; build(open === t ? null : t); }   // the title opens "about" at any time, but never interrupts an install
function become(n) { state = body.dataset.state = n; now.innerHTML = told(); run++; cancelAnimationFrame(raf); go.firstElementChild.style.removeProperty('--p'); build(n === 'done' ? 'done' : null); }

/* ---------- installing ---------- */
async function install() {
  become('installing'); const me = run; let at = 0; const paint = v => { at = v; fill(go.firstElementChild, v); go.firstElementChild.textContent = go.lastElementChild.textContent = Math.round(v * 100) + '%'; };
  paint(0); const p = $('#sub'); p.textContent = p.is = P.busyText || 'Keep Deadlock closed.';
  const r = await HOST.install(copy(s), (name, share, ms) => { if (me !== run) return; const h = $('h1'); h.textContent = name; move(h, { opacity: 0, transform: 'translateY(4px)' }); const from = at, t0 = performance.now(); cancelAnimationFrame(raf);
    const tick = t => { const k = ms ? Math.min(1, Math.max(0, (t - t0) / ms)) : 1; paint(from + (share - from) * k); if (k < 1) raf = requestAnimationFrame(tick); }; raf = requestAnimationFrame(tick); });
  if (me !== run) return; if (!r.ok) { ended = r.title || ''; why = r.why || ''; return become('failed'); }
  cancelAnimationFrame(raf); paint(1); await new Promise(r => setTimeout(r, 180)); if (me !== run) return; finish();
}
// the good part, seen once per install: the figure counts up as it comes in, the bars run out one after another
function finish() {
  Object.assign(s, { fresh: false, now: P.label(s, 'res'), res: 'keep' }); was = copy(s); for (const [k, on] of Object.entries(was.skins)) if (!on) { delete was.skins[k]; delete s.skins[k]; }
  become('done'); const b = rows.querySelector('.big b'), n = b.querySelector('span'), to = +n.textContent, from = to < 10 ? 0 : 10, t0 = performance.now();
  move($('h1'), { opacity: 0, transform: 'translateY(4px)' }, 200); move(b, { opacity: 0, transform: 'translateY(6px)' }, 300);   // it counts from 10, so the % stays where it is
  const tick = t => { const k = Math.min(1, Math.max(0, (t - t0) / 600)); n.textContent = Math.round(from + (to - from) * (1 - (1 - k) ** 3)); if (k < 1 && n.isConnected) requestAnimationFrame(tick); }; n.textContent = from; requestAnimationFrame(tick);
}

/* ---------- updates: the app and the pack have a version each. host.js does the work and reports it with APP.update() ---------- */
const now = $('#now'), turning = $('#check svg'); let known = P.settings.length + P.mods.length, up = { state: '' }, next = null, timer = 0, bye = 0, idle = true;
for (const n of ['pointerdown', 'keydown']) addEventListener(n, () => { idle = false; }, true);
const newer = () => !s.fresh && !!P.packInGame && P.pack !== P.packInGame;   // a newer pack is on this PC than in the game
const share = u => Math.round((u.share || 0) * 100) + '%';
// the line in the versions panel: the same in a full sentence
const status = () => (({ checking: 'Checking now.', current: `Nothing newer, checked at ${esc(up.at)}.`, downloading: `Downloading ${up.what} ${esc(up.version)}, ${share(up)}.`, offline: `No connection at ${esc(up.at)}. The app works with the pack it has.`, closed: `The pack's page on GitHub is still private, so the app can't check yet. It works with the pack it has.`,
  restart: `App ${esc(up.version)} is downloaded and starts the next time you open the app. ${link('restart', 'Restart now')}`, pack: `New pack downloaded at ${esc(up.at)}.`, failed: `${esc(up.why)} ${link('check', 'Try again')}` }[up.state] || 'Not checked yet.') + (newer() ? ` Your game has pack ${esc(P.packInGame)}. Install brings it to ${esc(P.pack)}.` : ''));
// the same in the title bar, in as few words as possible
const told = () => ({ checking: 'Checking', current: newer() ? 'Nothing newer' : 'Up to date', downloading: `New ${up.what === 'app' ? 'app version' : 'pack'} <span aria-hidden="true">${share(up)}</span>`, restart: link('restart', 'Restart to update'),
  pack: state === 'ready' || !newer() ? '' : link('again', 'New pack ready'), offline: 'No connection', failed: link('about', 'Update failed'), closed: 'Updates are off' }[up.state] || '');
function update(u) {   // the arrow always finishes its turn, so a quick answer doesn't flicker
  next = u; if (timer) return; const a = turning.getAnimations()[0], wait = up.state === 'checking' && u.state !== 'checking' && a ? 900 - a.currentTime % 900 : 0;
  if (wait) timer = setTimeout(() => { timer = 0; report(next); }, wait); else report(u);
}
function report(u) {
  const same = up.state === u.state && up.what === u.what; up = u; body.dataset.up = u.state; $('#check').style.setProperty('--p', u.share || 0); clearTimeout(bye); now.classList.remove('bye');
  if (u.state === 'pack') { s = full(s); const n = P.settings.length + P.mods.length; if (n !== known) { known = n; led = false; if (open && open !== 'news') build(open); } }   // picks stay; what the new pack adds starts as recommended and is marked "New"
  const alone = u.state === 'restart' && idle && !open && state === 'ready', t = alone ? 'Restarting' : told();
  if (same && now.querySelector('span')) now.querySelector('span').textContent = share(u); else { now.innerHTML = t; if (t) move(now, { opacity: 0 }); }
  if (/current|closed/.test(u.state)) bye = setTimeout(() => now.classList.add('bye'), 3000);
  if ($('#upd')) $('#upd').innerHTML = status(); const h = $('h1'), was = h.textContent; words(); if (h.textContent !== was) move(h, { opacity: 0, transform: 'translateY(4px)' });
  if (alone) HOST.restart(copy(s)); else fit();
}
// the first start of a new version: its number rolls over in the title bar and its changelog is open, this one time
function welcome() {
  const v = $('#about span'); v.textContent = P.version; if (!P.updatedFrom || state !== 'ready') return; build('news'); hint.textContent = 'To read this again, click Deadlock Pack at the top.'; fit(); HOST.seen();
  v.textContent = P.updatedFrom; setTimeout(() => { v.textContent = P.version; v.animate([{ transform: 'translateY(6px)', opacity: 0, color: '#c08f1f' }, { transform: 'none', opacity: 1, color: '#c08f1f', offset: .25 }, { color: '#c08f1f', offset: .6 }, {}], { duration: 1000, easing: 'ease-out' }); }, 600);
}

/* ---------- input ---------- */
nav.insertAdjacentHTML('beforeend', Object.entries(P.topicOf).map(([t, n]) => `<button data-t="${t}">${n}</button>`).join(''));
const ACTS = {
  plan: () => toggle('plan'), about: () => toggle('about'), shut: () => toggle(open), older: () => { older = true; rows.innerHTML = PANELS.about(); fit(); }, check: () => HOST.check(), restart: () => state !== 'installing' && HOST.restart(copy(s)), fine: () => { fine = true; sync(); rows.querySelector('[data-row=textures] [tabindex="0"]').focus({ focusVisible: false }); }, reset: () => { P.reset(s); Object.keys(s.skins).forEach(k => s.skins[k] = true); sync(); }, again: () => become('ready'),
  group: () => { const to = !groupOn(); inGroup().forEach(m => s.mods[m.name] = to); sync(); },
  backup: () => HOST.open('backup'), log: () => HOST.open('log'), folder: async () => { if (await HOST.chooseFolder()) { take(HOST.read() || s); become('ready'); } }
};
document.addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b) return; const d = b.dataset;
  if (b.id === 'check') return up.state !== 'checking' && up.state !== 'downloading' && HOST.check(); if (d.win) return HOST[d.win](); if (d.t) return toggle(d.t); if (b.id === 'about') return toggle('about'); if (d.act) return ACTS[d.act]();
  if (b === go) return { ready: install, failed: install, done: () => HOST.close(), lost: ACTS.folder }[state]();
  if (d.group) { const l = Object.keys(P.groups), dir = Math.sign(l.indexOf(d.group) - l.indexOf(group)); group = d.group; hint.textContent = ''; aimed = false; sync(); return dir && enter(dir, () => $$('#rows>[data-in]:not([hidden])')); }
  if (d.id) P.put(s, d.id, typed(P.by[d.id], d.v)); else if (d.tog) s[d.tog] = s[d.tog] === 'on' ? 'off' : 'on'; else if (d.mod) s.mods[d.mod] = !s.mods[d.mod]; else if (d.skin) s.skins[d.skin] = !s.skins[d.skin]; else if (d.own) s.own[d.own] = !s.own[d.own];
  sync(); tip(b); if (d.v === 'custom') { const w = $('[data-size=cw]'); w.focus(); w.select(); }
});
for (const n of ['pointerover', 'focusin']) rows.addEventListener(n, e => e.pointerType !== 'touch' && tip(e.target));
rows.addEventListener('pointerleave', legend);
// while a slider is dragged its marks are out of the way; they come back where they still differ
let held = null; const letGo = () => { if (held) held.track.classList.remove('moving', 'quick'); held = null; };
rows.addEventListener('pointerdown', e => { if (e.target.type === 'range') held = { track: e.target.parentNode, n: 0 }; }); for (const n of ['pointerup', 'pointercancel', 'blur']) addEventListener(n, letGo);
rows.addEventListener('input', e => { const i = e.target, d = i.dataset; if (held && i.type === 'range') { held.track.classList.add('moving'); held.track.classList.toggle('quick', ++held.n > 1); } if (d.size) { s[d.size] = i.value.replace(/\D/g, '').slice(0, 5); return tip(i); } if (d.slide) s[d.slide] = P.by[d.slide].opts[+i.value].id; else if ('fov' in d) s.fov = +(+i.value).toFixed(2); else return; sync(); tip(i); });
rows.addEventListener('change', e => { const i = e.target, k = i.dataset.size;
  if (i.id === 'fov') { const v = parseFloat(i.value.replace(',', '.')); if (v >= 1.6 && v <= 3) s.fov = v; i.value = P.label(s, 'fov'); tip(i); }
  if (k) { if (!(+s[k] >= 480 && +s[k] <= 16384)) s[k] = s.now.split(/\D+/)[k === 'cw' ? 0 : 1] || (k === 'cw' ? '1920' : '1080'); i.value = s[k]; } sync(); if (k) tip(i); });
document.addEventListener('keydown', e => {
  if (e.key === 'Escape' && open && /ready|lost/.test(state)) { const b = nav.querySelector(`[data-t="${open}"]`); toggle(open); return b && b.focus(); }
  if (e.key === 'Enter' && e.target.matches('.box')) return e.target.blur();
  const r = e.target.closest('[role=radio]'); if (!r || !/^Arrow/.test(e.key)) return; e.preventDefault();
  const l = $$('[role=radio]', r.parentNode), n = l[(l.indexOf(r) + (/Right|Down/.test(e.key) ? 1 : l.length - 1)) % l.length]; n.focus(); if (n.dataset.v !== 'custom') return n.click(); s.res = 'custom'; sync(); tip(n);
});
let wide = innerWidth; addEventListener('resize', () => { if (innerWidth !== wide) { wide = innerWidth; sync(true); } });
document.fonts.ready.then(() => sync(true)); body.dataset.state = state; sync(true);
window.APP = { update, sync }; welcome(); if (!HOST.scenes) HOST.check();   // the check on every launch, once the window is there

/* ---------- for the preview page and the tests; the real app can drop the lines below ---------- */
Object.assign(APP, { show: toggle, at(x) { P.updatedFrom = ''; Object.assign(P, x); clearTimeout(timer); timer = 0; idle = true; older = fine = led = false; group = 'fps'; up = { state: '' }; body.dataset.up = ''; now.innerHTML = ''; begin(); become(state); welcome(); } });
Object.defineProperties(APP, Object.getOwnPropertyDescriptors({ get up() { return up; }, get s() { return s; }, get was() { return was; }, get open() { return open; }, get state() { return state; }, sync, go(who, what) {
  if (who) { take(HOST.samples[who]()); fine = led = false; group = 'fps'; } if (what === 'done') { state = body.dataset.state = 'installing'; finish(); } else if (PANELS[what]) { become('ready'); toggle(what); } else if (what === 'installing') install(); else { ended = ''; why = 'Deadlock is running. Close it, then try again.'; become(what || 'ready'); } } }));
const go2 = (who, what) => HOST.scenes[what] ? HOST.scenes[what]() : (HOST.scenes.none(), APP.go(who, what));
addEventListener('message', e => { const m = e.data; if (m && m.dlp) go2(m.start, m.state); });
const [who, what] = location.hash.slice(1).split('/'); if (HOST.scenes) go2(HOST.samples[who] ? who : 'yours', what || 'current');
}
