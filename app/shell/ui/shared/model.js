// Every choice of DeadlockPack in one place: what it is called, its one-line explanation and what the pack recommends.
// Nothing about any player or PC is in here: version, folders, skins, the setup and the plan come from host.js.
// The rows that belong to a mod come from the pack (host.js puts its names, texts and choices here); what is written
// below is what the window starts from, and what it uses when the pack says nothing.
// fps = the gain or cost; '~' in front marks an estimate and is shown as "about", '0' is one that was measured as nothing. The figures below are only for a pack that has none of its own.
// cost = the pack's figure for a choice or a switch, in percent: what the total counts with.
// about = the line shown for the whole row; each option's own tip is shown when that option is pointed at.
// start = what a first install starts with. rec = what the pack recommends, a value or [from, to]. A setting that differs from it is one of "your changes".
// Without a rec the pack recommends nothing there: no mark, never one of "your changes", and "Use everything recommended" leaves it as it is.
window.PACK = (() => {
  const opt = (id, label, tip, fps) => ({ id, label, tip, fps });
  const settings = [
    // two mods that are a choice instead of a switch: value() and put() translate between the choice and s.mods
    { id: 'flash', topic: 'mods', group: 'qol', mod: 'Headshot-only hit flash', name: 'Headshot-only hit flash', about: 'Body hits never flash, headshots do.', start: 'classic', rec: 'classic', opts: [
      opt('off', 'Off', "The game's own hit flashes."), opt('full', 'Whole body', 'A headshot turns the whole enemy yellow for 0.3 s.'), opt('classic', 'Classic', "A headshot gives the game's orange burst at the hit spot, at half size.")] },
    { id: 'thick', topic: 'mods', group: 'qol', mod: 'Thicker outlines', name: 'Outline width', about: 'Colour: in the game, Accessibility > Custom UI colors.', start: '1', rec: '1', opts: [
      opt('off', 'Off', "The game's own outlines."), opt('1', '1x', "About twice the game's own width. DX11 only."), opt('1.5', '1.5x', "Almost three times the game's own width. DX11 only."), opt('2', '2x', "About four times the game's own width, softer edges. DX11 only.")] },

    { id: 'light', topic: 'map', name: 'Lighting', about: 'How the streets are lit.', start: 'brighter', opts: [
      opt('game', 'Game default', "Valve's own lighting."), opt('brighter', 'Brighter', "CompLock's brighter, clearer map lighting.", '+2.1%'),
      opt('sol', 'Project Sol', 'Daytime maps by Mesh82023. 1 GB, once. FPS not measured.')] },
    { id: 'solv', topic: 'map', name: 'Sol version', about: 'Which release of Project Sol goes in.', rec: '1.2', only: ['light', 'sol'], opts: [
      opt('1.2', '1.2', 'The current release: a flat, overcast sky.'), opt('1.1', '1.1', 'The release before: a cloudy sky and warmer light.')] },
    { id: 'solc', topic: 'map', name: 'Sol colours', about: "How strong the map's colours are. The textures stay the same.", explained: true, rec: 'today', only: ['light', 'sol'], opts: [
      opt('today', "Sol's own", "The colours as Sol's author made them."), opt('richer', 'Richer', "Halfway between Sol's own and Vibrant."), opt('vibrant', 'Vibrant', 'The most colour, with slightly darker greys.')] },
    { id: 'low', topic: 'map', name: 'Low detail map', about: 'Simpler textures on the map, with the same shapes.', start: 'on', toggle: true, old: true, fps: '+1.4%', opts: [
      opt('on', 'On', 'Simpler textures on the map. The shapes stay the same.'), opt('off', 'Off', "The game's full map textures.")] },
    { id: 'snow', topic: 'map', name: 'Snow', about: 'How much snow there is on the map.', rec: 'ground', needs: 'low', opts: [
      opt('off', 'None', 'No snow at all. Most FPS.'), opt('ground', 'On the ground', 'Plain snow, without sparkle or footprints.'), opt('falling', 'Snow + falling', "Ground snow plus the game's falling flakes.")] },
    { id: 'hide', topic: 'map', name: 'Hideout fix', about: 'Fixes the lights in the first Hideout after launch.', rec: 'on', toggle: true, fine: true, opts: [
      opt('on', 'On', 'Normal lights and sky in the first Hideout after launch.'), opt('off', 'Off', 'Turn it off if you lose FPS.')] },

    { id: 'res', topic: 'graphics', name: 'Resolution', about: 'The picture size the game runs at.', start: 'keep', opts: [
      opt('keep', 'Keep yours', 'The resolution and refresh rate you play at now.'), opt('1920x1080', '1920×1080', '16:9.'), opt('1440x1080', '1440×1080', '4:3, stretched to the full screen.'), opt('custom', 'Custom', 'Type any size.')] },
    { id: 'fov', topic: 'graphics', name: 'Field of view', about: 'Higher shows more.', start: 2.4, rec: [1.9, 2.5], opts: [] },
    { id: 'preset', topic: 'graphics', name: 'Preset', about: 'Texture resolution, filtering and shader detail in one.', rec: 'comp', opts: [
      opt('comp', 'Competitive', 'Most FPS, least video memory.'), opt('bal', 'Balanced', 'Sharper skins and distant floors. More video memory.'), opt('qual', 'Quality', 'Sharpest picture, richer light. The most video memory.')] },
    { id: 'textures', topic: 'graphics', name: 'Texture resolution (mip bias)', about: 'Lower is sharper. 4 uses the least video memory.', rec: 4, fine: true, opts: [
      opt(4, '4 lowest', 'Softest skins, props and signs. Least video memory.'), opt(3, '3', "A bit sharper, still below the game's Low."),
      opt(2, '2', "The game's Low. Skins and signs clearly sharper."), opt(1, '1', "The game's Medium. Much more video memory."), opt(0, '0 highest', 'Sharpest. Some 8 GB cards lose FPS after about 20 minutes.')] },
    { id: 'filter', topic: 'graphics', name: 'Filtering', about: 'How sharp floors and walls stay at a distance.', rec: 'bi', fine: true, opts: [
      opt('bi', 'Bilinear', 'Floors and walls blur far away.'), opt('a4', '4x', 'Distant floors and walls stay sharper.'), opt('a16', '16x', 'Sharpest at an angle.', '~-1%')] },
    { id: 'shader', topic: 'graphics', name: 'Shader detail', about: 'How detailed light and reflections are.', rec: 'low', fine: true, opts: [
      opt('low', 'Low', 'The simplest light on surfaces.'), opt('med', 'Medium', 'Better light and reflections.', '~-2%'), opt('high', 'High', 'Adds area lights and reflections on rough surfaces.', '~-4%')] },

    { id: 'cpu', topic: 'graphics', name: 'Processor type', about: 'Not a thread count. Effect unproven: keep Auto.', rec: 'auto', fine: true, opts: [
      opt('auto', 'Auto', 'Picks the right one for the processor in this PC.'), opt('-1', 'Older Intel', 'thread_pool_option -1. For Intel before the 12th gen.'), opt('0', 'Newer Intel', 'thread_pool_option 0. For Intel 12th to 14th gen and Core Ultra.'), opt('4', 'AMD', 'thread_pool_option 4. For AMD processors.')] },
    { id: 'farz', topic: 'graphics', name: 'Draw distance', about: 'How far away the game still draws.', rec: '6000', fine: true, opts: [
      opt('6000', '6000', 'Far Z 6000: the far skyline is not drawn.', '~+3%'), opt('default', "Game's own", 'Everything is drawn, however far.')] },

    { id: 'voice', topic: 'sound', name: 'Hero voices', about: 'Voice lines and pain sounds. Pings stay as they are.', start: 100, opts: [
      opt(25, '25%', 'Voice lines and pain sounds only. Pings stay as they are.'), opt(50, '50%', 'Voice lines and pain sounds only. Pings stay as they are.'),
      opt(75, '75%', 'Voice lines and pain sounds only. Pings stay as they are.'), opt(100, '100%', "Valve's own volume.")] },
    { id: 'bind', topic: 'sound', name: 'IAD (instant air dash) keybind', about: 'Mouse wheel down does an instant air dash and bhop.', start: 'off', toggle: true, opts: [
      opt('on', 'On', 'One notch down on the mouse wheel does an instant air dash and bhop.'), opt('off', 'Off', 'Your mouse wheel stays as you have it.')] }
  ].map(d => 'start' in d ? d : { ...d, start: d.rec });
  // What the pack hides for FPS and a switch shows again. Only the pack names them: host.js puts one row for each here, behind the draw distance. see = its id, the pick is in s.see
  const PRESETS = { comp: { textures: 4, filter: 'bi', shader: 'low' }, bal: { textures: 2, filter: 'a4', shader: 'low' }, qual: { textures: 0, filter: 'a16', shader: 'high' } };

  // group: fps = named FPS gain, fix = must-have fixes, qol = quality of life. old = files the game has updated since.
  // start and rec as above, true or false. at = the shapes of the picture both are for; at any other one it starts off and nothing is recommended
  const mods = [
    ['Sound update cap', 'fps', 'Updates positional sound less often. Not audible.', '+9.7%'],
    ['HUD++', 'fps', "CompLock's faster HUD, with 4:3 fixes.", '+7.9%', 1],
    ['Particle Pruning', 'fps', 'Warnings stay; glow, smoke and sparks go.', '+7.7%', 1],
    ['Flat HP bars', 'fps', 'Flat bars, yellow for enemies, with a large HP number.', '~+1%'],
    ['Bigger damage numbers', 'fix', 'A third bigger, and clear of the crosshair and HP bars.'],
    ['Smooth soul orb glow', 'fix', 'The glow stays visible at high FPS.'],
    ['Vindicta scope', 'fix', 'A plain round scope with thin crosshair lines.'],
    ['Clean teleporter wall', 'fix', 'A simpler teleporter model.'],
    ["Sinner's Sacrifice lights fix", 'fix', "Fixes the lights on Sinner's Sacrifice machines."],
    ['Headshot-only hit flash', 'qol', 'Body hits never flash, headshots do.'],
    ['Thicker outlines', 'qol', 'Thicker outlines. DX11 only.'],
    ['Alive counter (R6 style)', 'qol', 'Shows "4 v 3" for 4 s when a hero dies or respawns.'],
    ['No camera shake', 'qol', 'No screen shake from abilities, bosses and objectives.'],
    ['No UI blur', 'qol', 'No blur behind menus and HUD, which can cut stutter.'],
    ['No air move indicator', 'qol', 'Hides the air jump and dash pips by the stamina bar.'],
    ['No music, quieter guns', 'qol', 'No music, quieter deaths, your own gun 5 dB quieter.', '', 0, { start: false, rec: undefined }],
    ['Kill sounds', 'qol', 'Quake kill sounds.', '', 0, { start: false, rec: undefined }],
    ['4:3 menu fixes', 'qol', 'Builds editor, draft, profile, Watch page, scoreboard.', '', 0, { at: ['4:3', '5:4'] }]
  ].map(([name, group, tip, fps, old, own]) => ({ name, group, tip, fps, old: !!old, start: true, rec: true, ...own }));
  const groups = { fps: 'More FPS', fix: 'Must-have fixes', qol: 'Quality of life' };
  
  const by = Object.fromEntries(settings.map(s => [s.id, s]));
  // what a first install starts with, for a PC where nothing could be read. A row the pack adds (generic) keeps its pick in s.options, under its mod's name.
  // The keys from `fresh` on are what host.js fills in: now and hz = how the game runs today, own = settings of the player's own, skins = their own mods
  // (name: keep it), cw and ch = the custom size, fresh = the pack was never installed here, so there is nothing of its own to compare with.
  // touched = the mods with `at` that were switched by hand
  const empty = x => { const s = { ...Object.fromEntries(settings.filter(d => !d.generic && !d.see).map(d => [d.id, d.start])), see: Object.fromEntries(settings.filter(d => d.see).map(d => [d.see, d.start])),
    options: Object.fromEntries(settings.filter(d => d.generic && d.start !== 'off').map(d => [d.mod, d.start])), fresh: true, now: '1920×1080', hz: 0, own: {}, skins: {}, cw: '1920', ch: '1080', touched: {}, ...x };
    s.mods = Object.fromEntries([...mods.map(m => [m.name, m.start && fits(s, m)]), ...settings.filter(d => d.generic).map(d => [d.mod, d.start !== 'off'])]); return s; };
  // whether the picture the game will run at has one of the mod's shapes. 1360×1024 and 1776×1332 are not quite 4:3
  const fits = (s, m) => { if (!(m.at || []).length) return true; const [w, h] = label(s, 'res').split('×'); return m.at.some(x => { const [a, b] = x.split(':'); return Math.abs(w / h - a / b) < .02; }); };
  // true or false = recommended on or off, undefined = neither
  const advice = (s, m) => fits(s, m) ? m.rec : undefined;
  // before the first install such a mod goes with the resolution that is picked, until someone switches it by hand
  function follow(s) { if (s.fresh) for (const m of mods) if ((m.at || []).length && !s.touched[m.name]) s.mods[m.name] = m.start && fits(s, m); }
  const good = (d, v) => d.rec === undefined || (Array.isArray(d.rec) ? v >= d.rec[0] && v <= d.rec[1] : v === d.rec);
  const presetOf = s => Object.keys(PRESETS).find(k => Object.entries(PRESETS[k]).every(([a, b]) => s[a] === b)) || 'mix';
  const usable = (s, id) => shown(s, id) && (by[id].needs !== 'low' || s.low === 'on');
  const shown = (s, id) => { const d = by[id]; return !(d.only && s[d.only[0]] !== d.only[1]); };
  const value = (s, id) => { const d = by[id]; if (d.see) return (s.see || {})[d.see] || d.start;
    if (d.generic) return !s.mods[d.mod] && d.opts.some(o => o.id === 'off') ? 'off' : (s.options || {})[d.mod] || d.start;
    return id === 'preset' ? presetOf(s) : !d.mod ? s[id] : !s.mods[d.mod] ? d.opts[0].id : id === 'thick' ? s.thick || d.start : s[id]; };
  const changed = (s, id) => usable(s, id) && !good(by[id], value(s, id));
  const topicOf = { map: 'Map', graphics: 'Graphics', sound: 'Sound and keys', mods: 'Mods', yours: 'Your mods' };
  // the changes a person made, in the order they matter. Textures, filtering and shader count as one when a preset covers them
  function changes(s) {
    const out = [];
    for (const d of settings) {
      if (['textures', 'filter', 'shader'].includes(d.id)) { if (presetOf(s) === 'mix' && changed(s, d.id)) out.push(d.id); continue; }
      if (d.id === 'preset') { if (!['comp', 'mix'].includes(presetOf(s))) out.push('preset'); continue; }
      if (changed(s, d.id)) out.push(d.id);
    }
    return out;
  }
  const asChoice = Object.fromEntries(settings.filter(d => d.mod).map(d => [d.mod, d.id]));
  // switched off though recommended, and the other way round
  const off = s => mods.filter(m => advice(s, m) === true && !s.mods[m.name] && !asChoice[m.name]);
  const added = s => mods.filter(m => advice(s, m) === false && s.mods[m.name] && !asChoice[m.name]);
  const label = (s, id) => { const d = by[id], v = value(s, id); if (id === 'fov') return String(+s.fov.toFixed(2)); if (id === 'res') return s.res === 'keep' ? s.now : s.res === 'custom' ? `${s.cw}×${s.ch}` : s.res.replace('x', '×');
    return id === 'preset' && v === 'mix' ? 'Your own mix' : (d.opts.find(o => String(o.id) === String(v)) || {}).label || String(v); };
  const recLabel = id => { const r = by[id].rec; return Array.isArray(r) ? r.join(' to ') : String((by[id].opts.find(o => o.id === r) || { label: r }).label); };
  function put(s, id, v) { const d = by[id];
    if (d.see) s.see = { ...s.see, [d.see]: v };
    else if (d.generic) { s.mods[d.mod] = v !== 'off'; if (v !== 'off') s.options = { ...s.options, [d.mod]: v }; }
    else if (id === 'preset') Object.assign(s, PRESETS[v]); else if (d.mod) { s.mods[d.mod] = v !== d.opts[0].id; if (v !== d.opts[0].id) s[id] = v; } else s[id] = v; return s; }
  function reset(s) { for (const d of settings) if (d.id !== 'preset' && !good(d, value(s, d.id))) put(s, d.id, Array.isArray(d.rec) ? Math.min(d.rec[1], Math.max(d.rec[0], d.start)) : d.rec);
    for (const m of mods) if (!asChoice[m.name] && advice(s, m) !== undefined) s.mods[m.name] = advice(s, m); return s; }
  // PROVISIONAL, waiting for the app thread's check: 90° across at 4:3, widened by the game's r_aspectratio
  const degrees = v => Math.round(2 * Math.atan(v * 3 / 4) * 180 / Math.PI);
  // what the settings give together, in percent: the pack's own lines, the draw distance (two lines in the game, farz and ext), and every switch and choice with a figure. They multiply, as in gain.rs. `but`: rows to leave out
  const estimate = { base: 12, farz: 2, ext: 1 };
  const costOf = (s, d) => d.see ? (value(s, d.id) === 'on' ? d.cost : 0) : usable(s, d.id) ? (d.opts.find(o => String(o.id) === String(value(s, d.id))) || {}).cost : 0;
  const configFps = (s, but = []) => 100 * (settings.filter(d => !but.includes(d.id)).reduce((f, d) => f * (1 + (costOf(s, d) || 0) / 100), (1 + estimate.base / 100) * (s.farz === '6000' ? 1 + (estimate.farz + estimate.ext) / 100 : 1)) - 1);

  // the steps of an install and roughly how long each takes in ms, for a pretend run
  const steps = s => [['Backing up your files', 700], ['Adding mods', 1500], ['Writing settings', 1000], ...(s.light === 'sol' ? [['Placing the Project Sol maps', 1500]] : []), ['Checking every file', 900]];

  return { settings, by, mods, groups, PRESETS, empty, topicOf, asChoice, estimate, presetOf, usable, shown, value, good, advice, follow, changed, changes, off, added, label, recLabel, put, reset, degrees, configFps, steps,
    figures: [], fpsNow: null, source: '', measured: false, version: '', path: '', backup: '', skins: [], LOG: { items: [], older: [] }, plan: () => ({ on: [], extra: [], kept: [], gone: [], count: 0, screen: [], look: [], fight: [] }) };   // from host.js
})();
