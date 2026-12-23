// Every choice of DeadlockPack in one place: what it is called, its one-line explanation and what the pack recommends.
// Nothing about any player or PC is in here: version, folders, skins, the setup and the plan come from host.js.
// The rows that belong to a mod come from the pack (host.js puts its names, texts and choices here); what is written
// below is what the window starts from, and what it uses when the pack says nothing.
// fps = the gain or cost; '~' in front marks an estimate and is shown as "about".
// about = the line shown for the whole row; each option's own tip is shown when that option is pointed at.
// rec = the pack's recommended pick. A setting that differs from it is one of "your changes".
window.PACK = (() => {
  const opt = (id, label, tip, fps) => ({ id, label, tip, fps });
  const settings = [
    // two mods that are a choice instead of a switch: value() and put() translate between the choice and s.mods
    { id: 'flash', topic: 'mods', group: 'qol', mod: 'Headshot-only hit flash', name: 'Headshot-only hit flash', about: 'Body hits never flash, headshots do.', rec: 'full', opts: [
      opt('off', 'Off', "The game's own hit flashes."), opt('full', 'Whole body', 'A headshot turns the whole enemy yellow for 0.3 s.'), opt('classic', 'Classic', "A headshot gives the game's orange burst at the hit spot, at half size.")] },
    { id: 'thick', topic: 'mods', group: 'qol', mod: 'Thicker outlines', name: 'Outline width', about: 'Colour: in the game, Accessibility > Custom UI colors.', rec: '1.5', opts: [
      opt('off', 'Off', "The game's own outlines."), opt('1', '1x', "About twice the game's own width. DX11 only."), opt('1.5', '1.5x', "Almost three times the game's own width. DX11 only."), opt('2', '2x', "About four times the game's own width, softer edges. DX11 only.")] },

    { id: 'light', topic: 'map', name: 'Lighting', about: 'How the streets are lit.', rec: 'brighter', opts: [
      opt('game', 'Game default', "Valve's own lighting."), opt('brighter', 'Brighter', "CompLock's brighter, clearer map lighting.", '+2.1%'),
      opt('sol', 'Project Sol', 'Daytime maps by Mesh82023. 1 GB, once. FPS not measured.')] },
    { id: 'solv', topic: 'map', name: 'Sol version', about: 'Which release of Project Sol goes in.', rec: '1.2', only: ['light', 'sol'], opts: [
      opt('1.2', '1.2', 'The current release: a flat, overcast sky.'), opt('1.1', '1.1', 'The release before: a cloudy sky and warmer light.')] },
    { id: 'solc', topic: 'map', name: 'Sol colours', about: 'How strong the colours in Project Sol are.', rec: 'today', only: ['light', 'sol'], opts: [
      opt('today', "Sol's own", "Sol's own colours."), opt('vibrant', 'Vibrant', 'More colour, slightly darker greys.')] },
    { id: 'low', topic: 'map', name: 'Low detail map', about: 'Simpler textures on the map, with the same shapes.', rec: 'on', toggle: true, old: true, fps: '+1.4%', opts: [
      opt('on', 'On', 'Simpler textures on the map. The shapes stay the same.'), opt('off', 'Off', "The game's full map textures.")] },
    { id: 'snow', topic: 'map', name: 'Snow', about: 'How much snow there is on the map.', rec: 'ground', needs: 'low', opts: [
      opt('off', 'None', 'No snow at all. Most FPS.'), opt('ground', 'On the ground', 'Plain snow, without sparkle or footprints.'), opt('falling', 'Snow + falling', "Ground snow plus the game's falling flakes.")] },
    { id: 'hide', topic: 'map', name: 'Hideout fix', about: 'Fixes the lights in the first Hideout after launch.', rec: 'on', toggle: true, fine: true, opts: [
      opt('on', 'On', 'Normal lights and sky in the first Hideout after launch.'), opt('off', 'Off', 'Turn it off if you lose FPS.')] },

    { id: 'res', topic: 'graphics', name: 'Resolution', about: 'The picture size the game runs at.', rec: 'keep', opts: [
      opt('keep', 'Keep yours', 'The resolution and refresh rate you play at now.'), opt('1920x1080', '1920×1080', '16:9.'), opt('1440x1080', '1440×1080', '4:3, stretched to the full screen.'), opt('custom', 'Custom', 'Type any size.')] },
    { id: 'fov', topic: 'graphics', name: 'Field of view', about: 'Higher shows more.', rec: 2.4, range: [1.6, 3, .05], opts: [] },
    { id: 'preset', topic: 'graphics', name: 'Preset', about: 'Texture resolution, filtering and shader detail in one.', rec: 'comp', opts: [
      opt('comp', 'Competitive', 'Most FPS, least video memory.'), opt('bal', 'Balanced', 'Sharper skins and distant floors. Little or no FPS cost.'), opt('qual', 'Quality', 'Sharpest picture, richer light. Costs some FPS and video memory.')] },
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
      opt('6000', '6000', 'Far Z 6000: the far skyline is not drawn.', '~+2%'), opt('default', "Game's own", 'Everything is drawn, however far.')] },
    { id: 'ext', topic: 'graphics', name: 'Map extents', about: 'The area the game handles for shadows and culling.', rec: '3500', fine: true, opts: [
      opt('3500', '3500', 'A smaller area for shadows and culling.', '~+1%'), opt('default', "Game's own", "The game's own area for shadows and culling.")] },

    { id: 'voice', topic: 'sound', name: 'Hero voices', about: 'Voice lines and pain sounds. Pings stay as they are.', rec: 100, opts: [
      opt(25, '25%', 'Voice lines and pain sounds only. Pings stay as they are.'), opt(50, '50%', 'Voice lines and pain sounds only. Pings stay as they are.'),
      opt(75, '75%', 'Voice lines and pain sounds only. Pings stay as they are.'), opt(100, '100%', "Valve's own volume.")] },
    { id: 'bind', topic: 'sound', name: 'IAD (instant air dash) keybind', about: 'Mouse wheel down does an instant air dash and bhop.', rec: 'off', toggle: true, opts: [
      opt('on', 'On', 'One notch down on the mouse wheel does an instant air dash and bhop.'), opt('off', 'Off', 'Your mouse wheel stays as you have it.')] }
  ];
  const PRESETS = { comp: { textures: 4, filter: 'bi', shader: 'low' }, bal: { textures: 2, filter: 'a4', shader: 'low' }, qual: { textures: 0, filter: 'a16', shader: 'high' } };

  // group: fps = named FPS gain, fix = must-have fixes, qol = quality of life. old = files the game has updated since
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
    ['No music, quieter guns', 'qol', 'No music, quieter deaths, your own gun 5 dB quieter.'],
    ['Kill sounds', 'qol', 'Quake kill sounds.'],
    ['4:3 menu fixes', 'qol', 'Builds editor, draft, profile, Watch page, scoreboard.']
  ].map(([name, group, tip, fps, old]) => ({ name, group, tip, fps, old: !!old }));
  const groups = { fps: 'More FPS', fix: 'Must-have fixes', qol: 'Quality of life' };
  
  const by = Object.fromEntries(settings.map(s => [s.id, s]));
  // a row the pack adds (generic) keeps its pick in s.options, under its mod's name
  const rec = () => ({ ...Object.fromEntries(settings.filter(s => !s.generic).map(s => [s.id, s.rec])),
    mods: Object.fromEntries([...mods.map(m => [m.name, m.on !== false]), ...settings.filter(s => s.generic).map(s => [s.mod, s.rec !== 'off'])]),
    options: Object.fromEntries(settings.filter(s => s.generic && s.rec !== 'off').map(s => [s.mod, s.rec])) });
  // the recommended setup on its own, for a PC where nothing could be read. The keys below the first line are what host.js fills in:
  // now and hz = how the game runs today, own = settings of the player's own, skins = their own mods (name: keep it), cw and ch = the custom size,
  // fresh = the pack was never installed here, so there is nothing of its own to compare with
  const empty = () => ({ ...rec(), fresh: true, now: '1920×1080', hz: 0, own: {}, skins: {}, cw: '1920', ch: '1080' });
  const presetOf = s => Object.keys(PRESETS).find(k => Object.entries(PRESETS[k]).every(([a, b]) => s[a] === b)) || 'mix';
  const usable = (s, id) => shown(s, id) && (by[id].needs !== 'low' || s.low === 'on');
  const shown = (s, id) => { const d = by[id]; return !(d.only && s[d.only[0]] !== d.only[1]); };
  const value = (s, id) => { const d = by[id];
    if (d.generic) return !s.mods[d.mod] && d.opts.some(o => o.id === 'off') ? 'off' : (s.options || {})[d.mod] || d.rec;
    return id === 'preset' ? presetOf(s) : !d.mod ? s[id] : !s.mods[d.mod] ? d.opts[0].id : id === 'thick' ? s.thick || d.rec : s[id]; };
  const changed = (s, id) => usable(s, id) && (id === 'res' ? label(s, 'res') !== s.now : value(s, id) !== by[id].rec);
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
  const off = s => mods.filter(m => m.on !== false && !s.mods[m.name] && !asChoice[m.name]);
  const added = s => mods.filter(m => m.on === false && s.mods[m.name] && !asChoice[m.name]);
  const label = (s, id) => { const d = by[id], v = value(s, id); if (id === 'fov') return String(+s.fov.toFixed(2)); if (id === 'res') return s.res === 'keep' ? s.now : s.res === 'custom' ? `${s.cw}×${s.ch}` : s.res.replace('x', '×');
    return id === 'preset' && v === 'mix' ? 'Your own mix' : (d.opts.find(o => String(o.id) === String(v)) || {}).label || String(v); };
  const recLabel = id => id === 'fov' ? String(by.fov.rec) : by[id].opts.find(o => o.id === by[id].rec).label;
  function put(s, id, v) { const d = by[id];
    if (d.generic) { s.mods[d.mod] = v !== 'off'; if (v !== 'off') s.options = { ...s.options, [d.mod]: v }; }
    else if (id === 'preset') Object.assign(s, PRESETS[v]); else if (d.mod) { s.mods[d.mod] = v !== d.opts[0].id; if (v !== d.opts[0].id) s[id] = v; } else s[id] = v; return s; }
  function reset(s) { const k = rec(); for (const d of settings) if (d.id !== 'preset' && !d.generic) s[d.id] = d.rec; s.mods = k.mods; s.options = k.options; return s; }
  // PROVISIONAL, waiting for the app thread's check: 90° across at 4:3, widened by the game's r_aspectratio
  const degrees = v => Math.round(2 * Math.atan(v * 3 / 4) * 180 / Math.PI);
  // the pack's own estimate for its settings: so much, plus so much for draw distance and map extents
  const estimate = { base: 12, farz: 2, ext: 1 };
  const configFps = s => estimate.base + (s.farz === '6000' ? estimate.farz : 0) + (s.ext === '3500' ? estimate.ext : 0);

  // the steps of an install and roughly how long each takes in ms, for a pretend run
  const steps = s => [['Backing up your files', 700], ['Adding mods', 1500], ['Writing settings', 1000], ...(s.light === 'sol' ? [['Placing the Project Sol maps', 1500]] : []), ['Checking every file', 900]];

  return { settings, by, mods, groups, PRESETS, empty, topicOf, asChoice, estimate, presetOf, usable, shown, value, changed, changes, off, added, label, recLabel, put, reset, degrees, configFps, steps,
    version: '', path: '', backup: '', skins: [], LOG: { items: [], older: [] }, plan: () => ({ on: [], extra: [], kept: [], gone: [], count: 0, screen: [], look: [], fight: [] }) };   // from host.js
})();
