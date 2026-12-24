// The picks as one short text for a chat, and back. "DLP", the number of the format, then letters and digits only: no chat
// turns those into a link or bold text, and a double-click selects all of it.
//
// A pick stands in it as a hash of its name and a hash of its value, never as a place in a list, so a code keeps its meaning
// when a pack adds, removes or moves mods and choices. Every pick is carried, also a recommended one, because what is
// recommended changes. What belongs to the player or the PC is left out: OWN below, their own values and their own mods.
//
// The bits, from the front: a 1, the pack's version (3 x 6), the field of view x 100 (10, 0 = not in it), how many mods (7),
// each mod (16 its name, 1 on or off), each row (16 its id, 8 its value) up to the check sum (20). Written in base 58.
// Never change any of this, nor `hash`, without a new number: there are codes in chats.
window.SETUPCODE = (() => {
  const VERSION = 1, LETTERS = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz', LONGEST = 700, LOOK = 20000, TRIES = 60;   // no text, however odd, keeps the window waiting
  // the keybind is one of them: it takes the mouse wheel away from whatever the player has on it
  const OWN = ['res', 'cpu', 'bind'], APART = ['preset', 'fov'];   // the preset is its three rows, the field of view a number
  const yours = v => ['keep', 'yours', '-1'].includes(String(v));   // "as you have it": means nothing on another PC

  function hash(text, bits) {
    let h = 0x811c9dc5; for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 0x01000193);
    h = Math.imul(h ^ h >>> 16, 0x85ebca6b); h = Math.imul(h ^ h >>> 13, 0xc2b2ae35); return (h ^ h >>> 16) >>> 32 - bits;
  }
  const PIECE = new RegExp(`[${LETTERS}]+`, 'g'), nameOf = t => hash(t, 16), valueOf = v => hash(String(v), 8), sum = n => BigInt(hash(n.toString(), 20));
  // hash -> thing. Two things with the same hash are both left out: such a pick isn't shared, but never taken for the other one
  function known(list, key) {
    const out = new Map(), twice = new Set();
    for (const x of list) { const h = key(x); if (out.has(h)) twice.add(h); out.set(h, x); }
    for (const h of twice) out.delete(h);
    return out;
  }
  // a mod that goes with the shape of the picture stays with the player's own resolution
  const byShape = m => (m.at || []).length > 0;
  const mods = P => P.mods.filter(m => !P.asChoice[m.name] && !byShape(m)), rows = P => P.settings.filter(d => !OWN.includes(d.id) && !APART.includes(d.id));
  const modsBy = P => known(mods(P), m => nameOf(m.name)), rowsBy = P => known(rows(P), d => nameOf(d.id)), choicesBy = d => known(d.opts.filter(o => !yours(o.id)), o => valueOf(o.id));
  const numbers = v => { const m = /^(\d+)\.(\d+)\.(\d+)/.exec(v || ''); return m ? m.slice(1).map(x => Math.min(63, +x)) : [0, 0, 0]; };
  const inside = (v, [from, to]) => v >= from && v <= to;

  // `range`: what the field of view may be
  function write(P, s, range) {
    let n = 1n; const put = (v, bits) => { n = n << BigInt(bits) | BigInt(v); }, l = [...modsBy(P)].slice(0, 127);
    for (const x of numbers(P.pack)) put(x, 6);
    put(inside(s.fov, range) ? Math.round(s.fov * 100) : 0, 10); put(l.length, 7);
    for (const [h, m] of l) { put(h, 16); put(s.mods[m.name] ? 1 : 0, 1); }
    for (const [h, d] of rowsBy(P)) { const v = valueOf(P.value(s, d.id)), o = choicesBy(d).get(v); if (o && String(o.id) === String(P.value(s, d.id)) && P.usable(s, d.id)) { put(h, 16); put(v, 8); } }   // a row that counts for nothing in this setup says nothing about it
    put(sum(n), 20); let text = ''; for (; n; n /= 58n) text = LETTERS[Number(n % 58n)] + text;
    return `DLP${VERSION}${text}`;
  }

  // null when it isn't whole
  function decode(text) {
    let n = 0n; for (const c of text) n = n * 58n + BigInt(LETTERS.indexOf(c));
    const body = n >> 20n; if (!body || sum(body) !== (n & 0xfffffn)) return null;
    let left = body.toString(2).length - 1; const get = bits => { left -= bits; return left < 0 ? 0 : Number(body >> BigInt(left) & (1n << BigInt(bits)) - 1n); };
    const code = { pack: [get(6), get(6), get(6)], fov: get(10) / 100, mods: new Map(), rows: new Map() };
    for (let i = get(7); i > 0; i--) { const h = get(16); code.mods.set(h, get(1) === 1); }
    if (left < 0 || left % 24) return null;
    while (left) { const h = get(16); code.rows.set(h, get(8)); }
    return code;
  }

  // The first whole code anywhere in a text, or { problem: 'none' | 'broken' | 'newer' }. A chat may have broken it into lines or
  // put quote marks into it, and there may be words right behind it: piece after piece is added until the check sum is right
  function read(text) {
    const t = String(text).slice(0, LOOK); let problem = 'none', starts = 0;
    for (const m of t.matchAll(/DLP([1-9])(?=[^A-Za-z0-9]*[A-Za-z0-9]{4})/g)) {
      if (+m[1] !== VERSION) { problem = 'newer'; continue; }
      if (problem === 'none') problem = 'broken'; if (++starts > TRIES) break; let all = '';
      for (const [piece] of [...t.slice(m.index + 4, m.index + 4 + 2 * LONGEST).matchAll(PIECE)].slice(0, TRIES)) {
        all += piece; if (all.length > LONGEST) break; const code = all.length > 20 && decode(all); if (code) return code;
      }
    }
    return { problem };
  }

  // What `s` would be with the picks of a code: { next, unknown: how many of them this pack doesn't have, newer: made with a later pack,
  // kept: the names of what the code says nothing about, so it stays, noSol: it wants Project Sol, which can't be picked here }
  function use(P, s, code, range) {
    const next = JSON.parse(JSON.stringify(s)), m = modsBy(P), r = rowsBy(P), set = new Set(), shapes = new Set(P.mods.filter(byShape).map(x => nameOf(x.name))), own = new Set(OWN.map(nameOf)); let unknown = 0;
    const light = nameOf('light'), sol = valueOf('sol'), noSol = code.rows.get(light) === sol && !choicesBy(P.by.light).has(sol);
    for (const [h, on] of code.mods) { const x = m.get(h); if (x) { next.mods[x.name] = on; set.add(x.name); } else if (on && !shapes.has(h)) unknown++; }   // one that is off is no loss
    for (const [h, v] of code.rows) {
      const d = r.get(h), o = d && choicesBy(d).get(v);
      if (o) { P.put(next, d.id, o.id); set.add(d.id); } else if (!own.has(h) && !(noSol && d && (h === light || d.only)) && (d || v !== valueOf('off'))) unknown++;
    }
    // two digits behind the point, as an install writes it
    if (inside(code.fov, range)) { set.add('fov'); if (Math.round(s.fov * 100) !== Math.round(code.fov * 100)) next.fov = code.fov; }
    for (const d of rows(P)) if (!P.usable(next, d.id)) P.put(next, d.id, P.value(s, d.id));   // nothing changes that isn't seen
    const here = numbers(P.pack), at = code.pack.findIndex((x, i) => x !== here[i]);
    const kept = [...P.settings.filter(d => !OWN.includes(d.id) && d.id !== 'preset' && !set.has(d.id) && P.usable(next, d.id)), ...mods(P).filter(x => !set.has(x.name))].map(x => x.name);
    return { next, unknown, newer: at >= 0 && code.pack[at] > here[at], version: code.pack.join('.'), kept, noSol };
  }

  return { write, read, use, nameOf, valueOf, mods, rows, byShape };
})();
