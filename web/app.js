'use strict';
/* Astra — direct port of the SwiftUI sources (see swift-src/).
   Every Swift view maps to one function here. */

/* ============================== Icons (SF Symbols stand-ins) ==============================
   Exact Tabler Icons vectors (MIT), 24x24, stroke 2, round caps — same grid and weight as SF Symbols.
   House, cursorarrow.click.2, diamond, wrench.and.screwdriver, figure.run, command, music.note,
   gearshape, info.circle, chevron.down, arrow.left/right, power, shuffle, repeat, gamecontroller.fill,
   play.fill, pause.fill, backward.fill, forward.fill, minus, xmark. */
const ICONS = {
  house:   { p: ['M5 12l-2 0l9 -9l9 9l-2 0', 'M5 12v7a2 2 0 0 0 2 2h10a2 2 0 0 0 2 -2v-7', 'M9 21v-6a2 2 0 0 1 2 -2h2a2 2 0 0 1 2 2v6'] },
  clicker: { p: ['M3 12l3 0', 'M12 3l0 3', 'M7.8 7.8l-2.2 -2.2', 'M16.2 7.8l2.2 -2.2', 'M7.8 16.2l-2.2 2.2', 'M12 12l9 3l-4 2l-2 4l-3 -9'] },
  diamond: { p: ['M6 5h12l3 5l-8.5 9.5a.7 .7 0 0 1 -1 0l-8.5 -9.5l3 -5', 'M10 12l-2 -2.2l.6 -1'] },
  tweaks:  { p: ['M3 21h4l13 -13a1.5 1.5 0 0 0 -4 -4l-13 13v4', 'M14.5 5.5l4 4', 'M12 8l-5 -5l-4 4l5 5', 'M7 8l-1.5 1.5', 'M16 12l5 5l-4 4l-5 -5', 'M16 17l-1.5 1.5'] },
  movement:{ p: ['M13 4m-1 0a1 1 0 1 0 2 0a1 1 0 1 0 -2 0', 'M4 17l5 1l.75 -1.5', 'M15 21l0 -4l-4 -3l1 -6', 'M7 12l0 -3l5 -1l3 3l3 1'] },
  macros:  { p: ['M7 9a2 2 0 1 1 2 -2v10a2 2 0 1 1 -2 -2h10a2 2 0 1 1 -2 2v-10a2 2 0 1 1 2 2h-10'] },
  music:   { p: ['M3 17a3 3 0 1 0 6 0a3 3 0 0 0 -6 0', 'M13 17a3 3 0 1 0 6 0a3 3 0 0 0 -6 0', 'M9 17v-13h10v13', 'M9 8h10'] },
  settings:{ p: ['M10.325 4.317c.426 -1.756 2.924 -1.756 3.35 0a1.724 1.724 0 0 0 2.573 1.066c1.543 -.94 3.31 .826 2.37 2.37a1.724 1.724 0 0 0 1.065 2.572c1.756 .426 1.756 2.924 0 3.35a1.724 1.724 0 0 0 -1.066 2.573c.94 1.543 -.826 3.31 -2.37 2.37a1.724 1.724 0 0 0 -2.572 1.065c-.426 1.756 -2.924 1.756 -3.35 0a1.724 1.724 0 0 0 -2.573 -1.066c-1.543 .94 -3.31 -.826 -2.37 -2.37a1.724 1.724 0 0 0 -1.065 -2.572c-1.756 -.426 -1.756 -2.924 0 -3.35a1.724 1.724 0 0 0 1.066 -2.573c-.94 -1.543 .826 -3.31 2.37 -2.37c1 .608 2.296 .07 2.572 -1.065z', 'M9 12a3 3 0 1 0 6 0a3 3 0 0 0 -6 0'] },
  about:   { p: ['M3 12a9 9 0 1 0 18 0a9 9 0 0 0 -18 0', 'M12 9h.01', 'M11 12h1v4h1'] },
  chevronDown: { p: ['M6 9l6 6l6 -6'] },
  arrowLeft:  { p: ['M5 12l14 0', 'M5 12l6 6', 'M5 12l6 -6'] },
  arrowRight: { p: ['M5 12l14 0', 'M13 18l6 -6', 'M13 6l6 6'] },
  pause:   { p: ['M6 5m0 1a1 1 0 0 1 1 -1h2a1 1 0 0 1 1 1v12a1 1 0 0 1 -1 1h-2a1 1 0 0 1 -1 -1z', 'M14 5m0 1a1 1 0 0 1 1 -1h2a1 1 0 0 1 1 1v12a1 1 0 0 1 -1 1h-2a1 1 0 0 1 -1 -1z'] },
  play:    { p: ['M6 4v16a1 1 0 0 0 1.524 .852l13 -8a1 1 0 0 0 0 -1.704l-13 -8a1 1 0 0 0 -1.524 .852z'], f: true },
  pauseFill: { p: ['M9 4h-2a2 2 0 0 0 -2 2v12a2 2 0 0 0 2 2h2a2 2 0 0 0 2 -2v-12a2 2 0 0 0 -2 -2z', 'M17 4h-2a2 2 0 0 0 -2 2v12a2 2 0 0 0 2 2h2a2 2 0 0 0 2 -2v-12a2 2 0 0 0 -2 -2z'], f: true },
  backward:{ p: ['M20.341 4.247l-8 7a1 1 0 0 0 0 1.506l8 7c.647 .565 1.659 .106 1.659 -.753v-14c0 -.86 -1.012 -1.318 -1.659 -.753z', 'M9.341 4.247l-8 7a1 1 0 0 0 0 1.506l8 7c.647 .565 1.659 .106 1.659 -.753v-14c0 -.86 -1.012 -1.318 -1.659 -.753z'], f: true },
  forward: { p: ['M2 5v14c0 .86 1.012 1.318 1.659 .753l8 -7a1 1 0 0 0 0 -1.506l-8 -7c-.647 -.565 -1.659 -.106 -1.659 .753z', 'M13 5v14c0 .86 1.012 1.318 1.659 .753l8 -7a1 1 0 0 0 0 -1.506l-8 -7c-.647 -.565 -1.659 -.106 -1.659 .753z'], f: true },
  shuffle: { p: ['M18 4l3 3l-3 3', 'M18 20l3 -3l-3 -3', 'M3 7h3a5 5 0 0 1 5 5a5 5 0 0 0 5 5h5', 'M21 7h-5a4.978 4.978 0 0 0 -3 1m-4 8a4.984 4.984 0 0 1 -3 1h-3'] },
  repeat:  { p: ['M4 12v-3a3 3 0 0 1 3 -3h13m-3 -3l3 3l-3 3', 'M20 12v3a3 3 0 0 1 -3 3h-13m3 3l-3 -3l3 -3'] },
  power:   { p: ['M7 6a7.75 7.75 0 1 0 10 0', 'M12 4l0 8'] },
  minus:   { p: ['M5 12l14 0'] },
  xmark:   { p: ['M18 6l-12 12', 'M6 6l12 12'] },
  /* gamecontroller.fill: Material Symbols Rounded "sports_esports" (Apache 2.0), filled silhouette with cut-out d-pad and buttons. */
  gamepad: { vb: '0 -960 960 960', f: true, p: ['M182-200q-51 0-79-35.5T82-322l42-300q9-60 53.5-99T282-760h396q60 0 104.5 39t53.5 99l42 300q7 51-21 86.5T778-200q-21 0-39-7.5T706-230l-90-90H344l-90 90q-15 15-33 22.5t-39 7.5Zm498-240q17 0 28.5-11.5T720-480q0-17-11.5-28.5T680-520q-17 0-28.5 11.5T640-480q0 17 11.5 28.5T680-440Zm-80-120q17 0 28.5-11.5T640-600q0-17-11.5-28.5T600-640q-17 0-28.5 11.5T560-600q0 17 11.5 28.5T600-560Zm-290 50v40q0 13 8.5 21.5T340-440q13 0 21.5-8.5T370-470v-40h40q13 0 21.5-8.5T440-540q0-13-8.5-21.5T410-570h-40v-40q0-13-8.5-21.5T340-640q-13 0-21.5 8.5T310-610v40h-40q-13 0-21.5 8.5T240-540q0 13 8.5 21.5T270-510h40Z'] },
};

function icon(name, size = 13, sw = 2) {
  const d = ICONS[name];
  if (!d) return '';
  const paint = d.f
    ? 'fill="currentColor" stroke="none"'
    : `fill="none" stroke="currentColor" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round"`;
  return `<svg class="ic" width="${size}" height="${size}" viewBox="${d.vb || '0 0 24 24'}" aria-hidden="true" ${paint}>${d.p.map(x => `<path d="${x}"/>`).join('')}</svg>`;
}

/* ============================== Model / state (App.swift) ============================== */
const TABS = [
  { id: 'home', title: 'Home', icon: 'house' },
  { id: 'clicker', title: 'Autoclicker', icon: 'clicker' },
  { id: 'gen', title: 'Gen', icon: 'diamond' },
  { id: 'performance', title: 'Tweaks', icon: 'tweaks' },
  { id: 'movement', title: 'Movement', icon: 'movement' },
  { id: 'macros', title: 'Macros', icon: 'macros' },
  { id: 'music', title: 'Music', icon: 'music' },
  { id: 'settings', title: 'Settings', icon: 'settings' },
  { id: 'about', title: 'About', icon: 'about' },
];

const M = {
  tab: 'home', running: false, cps: 12.0, duty: 45.0, jitter: 8.0, mode: 0, button: 0,
  accuracyMode: 'normal', accuracy: 80.0, frameSync: true, precision: false, robloxOnly: true,
  bind: 'F6', panic: 'F8', vks: [0x75], panicVks: [0x77], recording: false, recordingPanic: false,
  launched: Date.now(),
};
const Home = { open: null };
/* Gen: lowest/highest CPS (range) and the rolled CPS + CDC (click duty cycle, %). Defaults match 60-110 ms (9.09-16.67 CPS). */
const GEN_SCALE = [1, 100];
const CDC_SCALE = [5, 95];
const G = { lo: 9.09, hi: 16.67, cps: 12.05, cdc: 45, cdcLo: 5, cdcHi: 95, rolling: false, history: [], applied: false };
const P = {
  gameMode: false, priority: false, cap: 3, lowGfx: false,
  noAccel: false, noDVR: false, background: false, power: false,
  mmcss: false, foreground: false, netThrottle: false, powerThrottle: false, hags: false, xboxServices: false, keepAwake: false,
  procs: [], dns: null,
};
const Mem = { totalMB: 16384, usedMB: 8192, availMB: 8192, load: 50, lastTrim: null, lastTrimFreed: 0 };
const RBX = { open: null, known: false, busy: false, detail: 'A tested set of FastFlags for the highest FPS.' };
const V = { socd: false, socdMode: 0, socdHorizontalRule: 'last', socdVerticalRule: 'last', socdCustomPairs: [], socdCapturing: null, sens: 1.0, dpi: 1, raw: false, accel: false, smooth: 20.0 };
const Mac = { sel: 0, on: [false, false, false], keys: ['Z', 'X', 'C'], modes: [0, 0, 1], recording: null };
const Mu = { playing: false, track: 0, vol: 60, shuffle: false, loop: false, start: Date.now(), offset: 0 };
const St = {
  theme: 0, font: 0, bg: 0, limit: 100, login: false, hidden: false, profile: 0,
  profiles: [], profileNames: [], confirmReset: false,
  compact: false, minimal: false, auto: false, checking: false, checked: false, newName: '',
  version: '0.1.1',
};
const Act = { busy: {}, done: {} };
const ACTIONS = {
  dns: () => `Cloudflare 1.1.1.1 · ${randInt(9, 16)} ms`,
  clean: () => `Freed ${randInt(300, 1400)} MB`,
  ram: () => `Freed ${(0.6 + Math.random() * 1.8).toFixed(1)} GB`,
};

const tracks = [
  { name: 'Lobby', artist: 'astra', len: 168 },
  { name: 'Night bridge', artist: 'astra', len: 192 },
  { name: 'Final kill', artist: 'astra', len: 125 },
  { name: 'Void', artist: 'astra', len: 241 },
];
const kits = ['Davey', 'Taliyah', 'Lumen'];
const MOUSE_NAMES = ['Left', 'Right', 'Middle'];
/* Clicking accuracy modes: normal releases the timer when idle, ultimate holds the 1 ms timer. */
const ACCURACY_DESC = {
  normal: 'Normal clicks, like speed auto. About 80% timing accuracy.',
  ultimate: 'Holds the 1 ms system timer for max accuracy. About 98% accuracy.',
};
if (window.ASTRA_OS === 'macos') {
  ACCURACY_DESC.normal = 'Standard timing.';
  ACCURACY_DESC.ultimate = 'macOS timing is already precise, so this clicks the same as Normal.';
}

/* ============================== Platform ============================== */
/* Set by the app before this script runs. The page is shared; only wording and the OS-specific rows differ. */
const IS_MAC = window.ASTRA_OS === 'macos';
const OS_NAME = IS_MAC ? 'macOS' : 'Windows';
document.documentElement.dataset.os = IS_MAC ? 'macos' : 'windows';

/* macOS sends no clicks for an app until the user allows it in System Settings. */
const Perm = { granted: true, pane: 'Accessibility' };
function permissionCard() {
  if (!IS_MAC || Perm.granted) return '';
  return `<div class="permCard">
    <div class="info">
      <div class="title">Allow Astra to click</div>
      <div class="detail">In System Settings, open Privacy &amp; Security, then ${escAttr(Perm.pane)}, and turn on Astra.</div>
    </div>
    <button class="btn solid" data-permission><span class="shine"></span>Open Settings</button>
  </div>`;
}
function applyPermission(r) {
  if (!r || typeof r.granted !== 'boolean') return;
  const changed = r.granted !== Perm.granted;
  Perm.granted = r.granted;
  if (r.pane) Perm.pane = r.pane;
  if (!changed) return;
  if (r.granted) {
    toast('Astra can click now.');
    if (V.socd) clickApi('socd_set_enabled', true);
  }
  renderPage(false);
}
function permissionCall(name) {
  if (!IS_MAC) return;
  const p = clickApi(name);
  if (p && p.then) p.then(applyPermission).catch(() => {});
}
setInterval(() => permissionCall('permission_status'), 2000);

/* ============================== Helpers ============================== */
const $ = id => document.getElementById(id);
const randInt = (a, b) => a + Math.floor(Math.random() * (b - a + 1));
function escAttr(s) {
  return String(s == null ? '' : s)
    .replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}
let _toastTimer = 0;
function toast(msg) {
  if (!msg) return;
  const el = $('toast');
  if (!el) return;
  el.textContent = String(msg);
  el.classList.add('show');
  clearTimeout(_toastTimer);
  _toastTimer = setTimeout(() => el.classList.remove('show'), 2800);
}
function cpsText() { return M.cps.toFixed(2); }
function mmss(s) { return Math.floor(s / 60) + ':' + String(Math.floor(s % 60)).padStart(2, '0'); }
function pop(d = 0) { return `class="pop" style="transition-delay:${d}s"`; }
function noise(i) {
  let x = BigInt.asUintN(64, BigInt(i) * 0x9E3779B97F4A7C15n);
  x ^= x >> 29n;
  x = BigInt.asUintN(64, x * 0xBF58476D1CE4E5B9n);
  x ^= x >> 32n;
  return Number(x % 10000n) / 10000;
}

/* ============================== Components.swift ports ============================== */
const LAMBDA = 'M4 96L42 4Q50-1 58 4L96 96L77 96L50 30L23 96Z';
const MARK = 'M0 -50Q8 -8 50 0Q8 8 0 50Q-8 8-50 0Q-8-8 0-50Z';
let _uid = 0;

/* AstraLogo: sharp Lambda in the metal gradient, with the Mark where the crossbar sits.
   Swift: Mark frame = size*0.3, offset y = size*0.17, shadow radius = glow ? size*0.08 : 2. */
function astraLogo(size = 20, glow = false) {
  const id = 'lg' + (++_uid);
  // shadow radius -> gaussian stdDeviation, converted into the 100-unit viewBox of the Mark group (scale 0.3)
  const sd = ((glow ? size * 0.08 : 2) * 0.5) / 0.3;
  return `<svg class="logoMark" width="${size}" height="${size}" viewBox="0 0 100 100">
    <defs>
      <linearGradient id="${id}" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color="#fff"/><stop offset=".45" stop-color="#fff"/>
        <stop offset=".7" stop-color="#c9cad2"/><stop offset="1" stop-color="#fff"/>
      </linearGradient>
      <filter id="${id}f" x="-200%" y="-200%" width="500%" height="500%"><feGaussianBlur stdDeviation="${sd.toFixed(3)}"/></filter>
    </defs>
    <path d="${LAMBDA}" fill="url(#${id})"/>
    <g transform="translate(50 67) scale(0.3)">
      <path d="${MARK}" fill="#fff" opacity="${glow ? 0.9 : 0.5}" filter="url(#${id}f)"/>
      <path d="${MARK}" fill="#fff"/>
    </g>
  </svg>`;
}

/* LogoStage: gentle sway and bob with a soft floor shadow.
   Swift: 6 Lambda layers, fill gradient #5a5a62 -> #16161a top to bottom,
   offset x = (6-k)*size*0.014*sin(a), y = (6-k)*size*0.004; rotateY(a) with perspective 0.6;
   bob = sin(t*2pi/6)*size*0.04, offset y = -abs(bob)*2; shadow ellipse size*0.8 x max(6, size*0.1). */
function logoStage(size = 56) {
  const gid = 'sl' + (++_uid);
  const layers = Array.from({ length: 6 }, (_, k) =>
    `<svg class="lamLayer" data-k="${k}" width="${size}" height="${size}" viewBox="0 0 100 100">
      <defs><linearGradient id="${gid}_${k}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5a5a62"/><stop offset="1" stop-color="#16161a"/></linearGradient></defs>
      <path d="${LAMBDA}" fill="url(#${gid}_${k})"/></svg>`).join('');
  return `<div class="logoStage" data-size="${size}">
    <div class="stage3d" style="width:${size}px;height:${size}px;perspective:${(size / 0.6).toFixed(2)}px">
      <div class="stageStack" style="width:${size}px;height:${size}px">${layers}<div class="stageFront">${astraLogo(size, true)}</div></div>
    </div>
    <div class="stageShadow" style="width:${size * 0.8}px;height:${Math.max(6, size * 0.1)}px;margin-top:${size * 0.2}px"></div>
  </div>`;
}

/* GlowDot + SitePill */
function sitePill(text, dot = false, dotOn = true, live = null) {
  return `<span class="pill">${dot ? `<span class="dot${dotOn ? ' on' : ''}"></span>` : ''}<span${live ? ` data-live="${live}"` : ''}>${text}</span></span>`;
}

/* PopButton / FlowButton */
function popBtn(id, label, attrs = '') {
  return `<button class="btn solid" id="${id}" ${attrs}><span class="shine"></span>${label}</button>`;
}
function flowBtn(label, attrs = '') {
  return `<button class="btn flow" ${attrs}>${label}</button>`;
}

/* SiteHead */
function siteHead(title, sub) {
  return `<div class="siteHead"><div class="title">${title}</div>${sub ? `<div class="sub">${sub}</div>` : ''}</div>`;
}

/* RowGroup */
function rowGroup(title, rows) {
  return `<div class="rowGroupTitle">${title}</div><div class="rowGroup">${rows.join('')}</div>`;
}

/* SiteRow */
function siteRow(title, detail, trailing, detailId) {
  return `<div class="siteRow">
    <div class="info"><div class="title">${title}</div>${detail ? `<div class="detail"${detailId ? ` id="${detailId}"` : ''}>${detail}</div>` : ''}</div>
    <div class="trailing">${trailing || ''}</div>
  </div>`;
}

/* Switch + SwitchRow */
function switchHtml(key, on) {
  return `<button class="switch${on ? ' on' : ''}" data-switch="${key}" aria-pressed="${on}"><span class="knob"></span></button>`;
}
function switchRow(key, title, on, detail) {
  return siteRow(title, detail, switchHtml(key, on));
}

/* OptionPills */
function optionPills(key, options, sel) {
  return `<div class="pills"><span class="pillsGoo"><span class="pillsPill"></span></span>${options.map((o, i) =>
    `<button class="pillOpt${i === sel ? ' active' : ''}" data-opt="${key}" data-idx="${i}">${o}</button>`).join('')}</div>`;
}
/* Custom UI: liquid capsule. On a switch the single solid white body flies as one liquid drop: the leading
   edge shoots ahead, the trailing edge drags behind, the drop stretches and thins, then plumps back and
   bounces with a small spring. No piece stays behind, and no SVG filter (it turned the capsule gray mid-flight). */
const pillAnim = new Set();
function pillsGeo(g) {
  const act = g.querySelector('.pillOpt.active');
  if (!act) return null;
  const sc = appScale();
  const gr = g.getBoundingClientRect(), ar = act.getBoundingClientRect();
  return { x: (ar.left - gr.left) / sc, w: ar.width / sc, top: (ar.top - gr.top) / sc };
}
/* Place the capsule under the active option with no animation (used after each render). */
function placePills(root) {
  (root || document).querySelectorAll('.pills').forEach(g => {
    const pill = g.querySelector('.pillsPill'), geo = pillsGeo(g);
    if (!pill || !geo) return;
    pill.style.top = geo.top.toFixed(2) + 'px';
    pill.style.width = geo.w.toFixed(3) + 'px';
    pill.style.transform = `translateX(${geo.x.toFixed(3)}px)`;
    pill.style.opacity = '1';
    g.querySelectorAll('.pillOpt').forEach(b => b.classList.remove('gooHit'));
    g._phys = {
      L: geo.x, R: geo.x + geo.w, vL: 0, vR: 0, tL: geo.x, tR: geo.x + geo.w,
      kL: 0, dL: 0, kR: 0, dR: 0, dir: 1, top: geo.top, sy: 1, vsy: 0, opts: null,
    };
  });
}
function stepPills(dt) {
  for (const g of pillAnim) {
    if (!g.isConnected) { pillAnim.delete(g); continue; }
    const pill = g.querySelector('.pillsPill'), p = g._phys;
    if (!pill || !p) { pillAnim.delete(g); continue; }
    /* Two substeps keep the stiff leading edge stable. */
    for (let i = 0; i < 2; i++) {
      const h = dt / 2;
      p.vL += (p.kL * (p.tL - p.L) - p.dL * p.vL) * h;
      p.L += p.vL * h;
      p.vR += (p.kR * (p.tR - p.R) - p.dR * p.vR) * h;
      p.R += p.vR * h;
      /* Vertical plump: the drop thins while it stretches, then swells back with a small bounce. */
      p.vsy += (-360 * (p.sy - 1) - 9 * p.vsy) * h;
      p.sy += p.vsy * h;
    }
    const w = Math.max(10, p.R - p.L);
    pill.style.transform = `translateX(${p.L.toFixed(3)}px) scaleY(${p.sy.toFixed(4)})`;
    pill.style.width = w.toFixed(3) + 'px';
    /* Chips mostly covered by the liquid turn transparent with dark text; the rest keep their normal look. */
    if (p.opts) {
      for (const o of p.opts) {
        const cov = Math.min(p.R, o.x + o.w) - Math.max(p.L, o.x);
        const want = cov > o.w * 0.42;
        if (want !== o.hit) { o.hit = want; o.el.classList.toggle('gooHit', want); }
      }
    }
    const rest = Math.abs(p.tL - p.L) < 0.1 && Math.abs(p.vL) < 1.2 && Math.abs(p.tR - p.R) < 0.1 && Math.abs(p.vR) < 1.2
      && Math.abs(p.sy - 1) < 0.004 && Math.abs(p.vsy) < 0.05;
    if (rest) {
      p.L = p.tL; p.R = p.tR; p.vL = 0; p.vR = 0; p.sy = 1; p.vsy = 0;
      pill.style.transform = `translateX(${p.tL.toFixed(3)}px)`;
      pill.style.width = (p.tR - p.tL).toFixed(3) + 'px';
      if (p.opts) p.opts.forEach(o => { o.hit = false; o.el.classList.remove('gooHit'); });
      pillAnim.delete(g);
    }
  }
}
/* Send the liquid capsule from the old option to the new one. */
function slidePills(g, act) {
  const pill = g && g.querySelector('.pillsPill');
  if (!pill || !act) return;
  const sc = appScale();
  const gr = g.getBoundingClientRect(), ar = act.getBoundingClientRect();
  const to = { x: (ar.left - gr.left) / sc, w: ar.width / sc, top: (ar.top - gr.top) / sc };
  const tL = to.x, tR = to.x + to.w;
  let p = g._phys;
  if (!p) {
    const cs = getComputedStyle(pill);
    let cx = 0, cw = to.w;
    try { const m = new DOMMatrixReadOnly(cs.transform); cx = m.m41; cw = parseFloat(cs.width) || to.w; } catch (e) {}
    p = g._phys = {
      L: cx, R: cx + cw, vL: 0, vR: 0, tL: cx, tR: cx + cw,
      kL: 0, dL: 0, kR: 0, dR: 0, dir: 1, top: to.top, sy: 1, vsy: 0, opts: null,
    };
  }
  const sameTarget = Math.abs(p.tL - tL) < 0.05 && Math.abs(p.tR - tR) < 0.05;
  pill.style.top = to.top.toFixed(2) + 'px';
  if (sameTarget && !pillAnim.has(g)) return;
  const oldC = (p.tL + p.tR) / 2, newC = (tL + tR) / 2;
  const moving = Math.abs(newC - oldC) > 0.05;
  p.tL = tL; p.tR = tR; p.top = to.top;
  p.opts = [...g.querySelectorAll('.pillOpt')].map(el => {
    const r = el.getBoundingClientRect();
    return { el, x: (r.left - gr.left) / sc, w: r.width / sc, hit: el.classList.contains('gooHit') };
  });
  if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
    p.L = tL; p.R = tR; p.vL = 0; p.vR = 0; p.sy = 1; p.vsy = 0;
    pill.style.width = to.w.toFixed(3) + 'px';
    pill.style.transform = `translateX(${tL.toFixed(3)}px)`;
    p.opts.forEach(o => { o.hit = false; o.el.classList.remove('gooHit'); });
    p.opts = null;
    pillAnim.delete(g);
    return;
  }
  if (moving) {
    p.dir = newC > oldC ? 1 : -1;
    /* One liquid body: no piece stays behind. The leading edge shoots to the new option while the
       trailing edge drags (stretch), the drop thins in the middle, then it plumps back and bounces. */
    if (p.dir > 0) { p.kR = 520; p.dR = 34; p.kL = 165; p.dL = 18; }
    else { p.kL = 520; p.dL = 34; p.kR = 165; p.dR = 18; }
    p.vsy = -2.8; /* takeoff squash; the spring gives a small bounce on landing */
    pillAnim.add(g);
  } else {
    p.kL = p.kR = 300; p.dL = p.dR = 26;
    pillAnim.add(g);
  }
}

/* Slider: title, value pill on the right, slider underneath. */
function sliderRow(id, title, detail, value, range, step, unit, decimals, editable) {
  const d = decimals || 0;
  const k = Math.max(0, Math.min(1, (value - range[0]) / (range[1] - range[0])));
  const kk = +k.toFixed(4);
  const text = Number(value).toFixed(d);
  const valueHtml = editable
    ? `<div class="editField"><div class="editDisplay" id="${id}ValueDisplay">${text}</div><input class="editInput" id="${id}ValueInput" data-edit="${id}" type="text" inputmode="decimal" autocomplete="off" spellcheck="false" value="${text}" /></div>${unit ? `<span class="unit">${unit}</span>` : ''}`
    : `<span class="num">${text}</span>${unit ? `<span class="unit">${unit}</span>` : ''}`;
  return `<div class="sliderRow" data-slider="${id}">
    <div class="head">
      <div class="info"><div class="title">${title}</div>${detail ? `<div class="detail">${detail}</div>` : ''}</div>
      <div class="valueBox${editable ? ' editValue' : ''}">${valueHtml}</div>
    </div>
    <div class="sliderTrack"><div class="track"></div>
      <div class="fill" style="width:calc(9px + (100% - 18px) * ${kk})"></div>
      <div class="knob" style="left:calc(9px + (100% - 18px) * ${kk})"></div>
    </div>
  </div>`;
}

/* FeatureRow: hairline, 17 px title, muted status, plus that turns into ×. */
function featureRow(id, title, status, open, trailing, detail, live) {
  return `<div class="featureRow${open ? ' open' : ''}">
    <div class="head" data-feature="${id}">
      <div class="info">
        <div class="title">${title}</div>
        <div class="status"${live ? ` data-live="${live}"` : ''}>${status}</div>
      </div>
      <div class="ftrail">${trailing || ''}</div>
      <span class="chev">${icon('chevronDown', 12, 2)}</span>
    </div>
    ${open ? `<div class="featureDetail">${detail}</div>` : ''}
  </div>`;
}

function bindPill(which, label, recording) {
  return `<button class="bindPill${recording ? ' recording' : ''}" data-bind="${which}">${recording ? 'Press a key' : label}</button>`;
}

/* Kbd */
function kbd(key) { return `<span class="kbd">${key}</span>`; }

/* ============================== Visuals.swift ports ============================== */

/* ClickWave: one second of the click pattern. Scrolls while running. */
function clickWave() {
  return `<div class="clickWave">
    <canvas id="waveCanvas" width="704" height="96"></canvas>
    <div class="foot"><span>1 second</span><span id="waveLive">${M.running ? 'live' : 'preview'}</span></div>
  </div>`;
}

/* MousePicker: a mouse you click to pick the button. */
function mousePicker() {
  return `<div class="mousePicker">
    <div class="mouseBody">
      <button class="part${M.button === 0 ? ' sel' : ''}" data-opt="button" data-idx="0" title="Left"></button>
      <button class="part${M.button === 1 ? ' sel' : ''}" data-opt="button" data-idx="1" title="Right"></button>
      <button class="scroll${M.button === 2 ? ' sel' : ''}" data-opt="button" data-idx="2" title="Middle"></button>
      <div class="line"></div>
    </div>
    <div class="mouseLabel" id="mouseLabel">${MOUSE_NAMES[M.button]} click</div>
  </div>`;
}

/* RangeBar: where a value sits inside its allowed range, on the full scale. */
function rangeBar(lo, hi, value, scale) {
  const span = scale[1] - scale[0];
  const f = v => ((v - scale[0]) / span * 100).toFixed(3) + '%';
  const w = Math.max(0, ((hi - lo) / span * 100)).toFixed(3) + '%';
  return `<div class="rangeBar"><div class="track"></div>
    <div class="fill" style="left:${f(lo)};width:${w}"></div>
    <div class="dot" style="left:${f(value)}"></div></div>`;
}

/* SnapTapDemo: looping demo of snap tap. */
function snapTapDemo() {
  return `<div class="snapTap" id="snapTap">
    <div class="row">
      <div class="keyBox" id="keyA"><span>A</span></div>
      <div class="mid"><span class="arrow" id="snapArrow"></span><span class="label" id="snapLabel">still</span></div>
      <div class="keyBox" id="keyD"><span>D</span></div>
    </div>
  </div>`;
}

/* KitBadge */
const MACRO_AVATARS = {
  Davey: 'data:image/webp;base64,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',
  Taliyah: 'data:image/webp;base64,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',
  Lumen: 'data:image/webp;base64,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',
};
function kitBadge(name, on) {
  const src = MACRO_AVATARS[name];
  if (src) {
    return `<img class="kitBadgeImg${on ? ' on' : ''}" src="${src}" alt="${name}" onerror="this.style.opacity='.35'" />`;
  }
  return `<div class="kitBadge${on ? ' on' : ''}">${name[0]}</div>`;
}

/* ============================== Pages.swift ports ============================== */

/* ---- Home ---- */
function pageHome() {
  const onCount = Mac.on.filter(Boolean).length;
  const autoDetail = `
    <div class="featureBtns">
      ${popBtn('homeStart', M.running ? 'Stop clicker' : 'Start clicker', 'data-toggle-run')}
      ${flowBtn('Clicker settings', 'data-go="clicker"')}
    </div>
    ${sliderRow('cps', 'Rate', null, M.cps, [1, St.limit], 0.01, 'CPS', 2)}`;
  const gameModeDetail = `
    <div class="featureBtns">${flowBtn('Open Tweaks', 'data-go="performance"')}</div>`;
  const macDetail = `
    <div class="kitRow">${kits.map((k, i) =>
      `<button class="kitChip${Mac.on[i] ? ' on' : ''}" data-macquick="${i}"><span class="kitDot"></span>${k}<span class="kitKey">${Mac.keys[i]}</span></button>`).join('')}</div>
    <div class="featureBtns">${flowBtn('Open Macros', 'data-go="macros"')}</div>`;

  return `
  ${permissionCard()}
  <div ${pop(0)}>
    <div class="hero">
      <div class="left">
        <div class="brand metal">astra</div>
        <div class="tag">Every click, right on time.</div>
        <div class="heroPills">
          ${sitePill(M.running ? 'Clicking' : 'Clicker off', true, M.running)}
          ${sitePill(`${cpsText()} CPS on ${M.bind}`, false, true, 'cpsOnBind')}
        </div>
        <div class="heroBtns">
          ${popBtn('homeToggle', M.running ? 'Stop clicker' : 'Start clicker', 'data-toggle-run')}
          ${flowBtn('Clicker settings', 'data-go="clicker"')}
        </div>
      </div>
      <div class="right">${logoStage(120)}</div>
    </div>
  </div>
  <div ${pop(0.12)}>
    <div class="rowGroupTitle quickTitle">Quick look</div>
    <div class="quickGroup">
      ${featureRow('auto', 'Auto clicker', `Sword · ${cpsText()} CPS`, Home.open === 'auto',
        switchHtml('run', M.running), autoDetail, 'autoStatus')}
      ${featureRow('gameMode', 'Game mode', P.gameMode ? GAME_MODE_ON : 'Off. Turn it on before you queue.', Home.open === 'gameMode', switchHtml('gameMode', P.gameMode), gameModeDetail, 'gmHomeStatus')}
      ${featureRow('mac', 'Macros', `${onCount} of ${kits.length} on`, Home.open === 'mac', '', macDetail, 'macCount')}
    </div>
  </div>`;
}

/* ---- Autoclicker ---- */
function powerButton(on) {
  return `<div class="powerBtn${on ? ' on' : ''}" id="powerBtn" data-toggle-run>
    <div class="ring" id="powerRing"></div>
    <div class="circle" id="powerCircle">${icon('power', 22, 2.2)}<span class="lbl">${on ? 'Stop' : 'Start'}</span></div>
  </div>`;
}

function pageClicker() {
  return `
  <div ${pop(0)}>${siteHead('Autoclicker', 'How and when it clicks.')}</div>
  ${permissionCard()}
  <div ${pop(0.05)}>
    <div class="clickerHero${M.running ? ' on' : ''}">
      <div class="left">
        <div class="cpsLine"><span class="cpsBig metal" data-live="cpsBig">${M.cps.toFixed(2)}</span><span class="cpsLabel">CPS</span></div>
        <div class="stats">
          <div class="stat"><span class="v" data-live="msBetween">${Math.round(1000 / M.cps)} ms</span><span class="l">between clicks</span></div>
          <div class="stat"><span class="v" data-live="msHeld">${Math.round(1000 / M.cps * M.duty / 100)} ms</span><span class="l">held down</span></div>
          <div class="stat"><span class="v" data-live="mouseName">${MOUSE_NAMES[M.button]}</span><span class="l">button</span></div>
        </div>
      </div>
      ${powerButton(M.running)}
    </div>
  </div>
  <div ${pop(0.07)}>${clickWave()}</div>
  <div ${pop(0.1)}>
    ${rowGroup('Activation', [
      siteRow('Trigger', M.mode === 0 ? 'Press once to start, again to stop' : 'Clicks while the key is held',
        optionPills('mode', ['Toggle', 'Hold'], M.mode), 'triggerDetail'),
      siteRow('Keybind', M.recording ? 'Press a key, mouse side button or combo. Esc cancels.' : IS_MAC ? 'On a Mac keyboard, hold fn for F1 to F12' : null, bindPill('bind', M.bind, M.recording)),
      siteRow('Panic key', M.recordingPanic ? 'Press a key, mouse side button or combo. Esc cancels.' : 'Stops clicking instantly', bindPill('panic', M.panic, M.recordingPanic)),
    ])}
  </div>
  <div ${pop(0.12)}>
    ${rowGroup('Clicking', [
      sliderRow('cps', 'Rate', null, M.cps, [1, St.limit], 0.01, 'CPS', 2, true),
      sliderRow('duty', 'Click duty cycle', 'How long each click is held', M.duty, [5, 95], 0.01, '%', 2, true),
      siteRow('Mouse button', null, optionPills('button', ['Left', 'Right', 'Middle'], M.button)),
      `<div class="pickWrap">${mousePicker()}</div>`,
      siteRow('Clicking accuracy', ACCURACY_DESC[M.accuracyMode], optionPills('accuracyMode', ['Normal', 'Ultimate'], M.accuracyMode === 'ultimate' ? 1 : 0), 'accuracyDetail'),
    ])}
  </div>`;
}

/* ---- Gen ---- */
function pageGen() {
  return `
  <div ${pop(0)}>${siteHead('Gen', 'Generate a random CPS and CDC (click duty cycle).')}</div>
  <div ${pop(0.05)}>
    <div class="genCard${G.rolling ? ' rolling' : ''}">
      <div class="genSlots">
        <div class="genSlot">
          <span class="genSlotLabel">CPS</span>
          <span class="genSlotValue${G.rolling ? ' rolling' : ''}" id="genCps">${G.cps.toFixed(2)}</span>
        </div>
        <div class="genSlot">
          <span class="genSlotLabel">CDC</span>
          <span class="genSlotValue${G.rolling ? ' rolling' : ''}" id="genCdc">${G.cdc.toFixed(2)}%</span>
        </div>
      </div>
      <div class="rangeWrap" id="genRange">${rangeBar(G.lo, G.hi, G.cps, GEN_SCALE)}</div>
      <div class="rangeLabels"><span id="genLo">${G.lo.toFixed(2)} CPS</span><span id="genHi">${G.hi.toFixed(2)} CPS</span></div>
      <div class="rangeWrap" id="genCdcRange">${rangeBar(G.cdcLo, G.cdcHi, G.cdc, CDC_SCALE)}</div>
      <div class="rangeLabels"><span id="genCdcLo">${G.cdcLo.toFixed(2)}%</span><span id="genCdcHi">${G.cdcHi.toFixed(2)}%</span></div>
      <div class="btns">
        <button class="btn solid" id="genRoll" data-gen="roll"${G.rolling ? ' disabled' : ''}><span class="shine"></span>${G.rolling ? 'Rolling…' : 'Generate'}</button>
        <button class="btn flow" data-gen="apply">${G.applied ? 'Applied' : 'Apply'}</button>
      </div>
    </div>
  </div>
  <div ${pop(0.08)}>
    ${rowGroup('Range', [
      sliderRow('lo', 'Lowest CPS', null, G.lo, GEN_SCALE, 0.01, 'CPS', 2),
      sliderRow('hi', 'Highest CPS', null, G.hi, GEN_SCALE, 0.01, 'CPS', 2),
      sliderRow('cdcLo', 'Lowest CDC', null, G.cdcLo, CDC_SCALE, 0.01, '%', 2),
      sliderRow('cdcHi', 'Highest CDC', null, G.cdcHi, CDC_SCALE, 0.01, '%', 2),
    ])}
  </div>
  ${G.history.length ? `<div class="pop in noanim">${rowGroup('Recent', [
    `<div class="histRow">${G.history.map((h, i) => `<button class="pill histBtn" data-hist="${i}">${h.cps.toFixed(2)} CPS · ${h.cdc.toFixed(2)}%</button>`).join('')}</div>`,
  ])}</div>` : ''}`;
}

/* ---- Tweaks ---- */
function actionRow(id, title, detail, btnText) {
  const busy = !!Act.busy[id];
  const d = Act.done[id] || detail;
  return `<div class="siteRow">
    <div class="info"><div class="title">${title}</div><div class="detail">${d}</div></div>
    <div class="trailing"><button class="btn flow" data-action="${id}"${busy ? ' disabled' : ''}>${busy ? '<span class="spinner"></span>Working…' : btnText}</button></div>
  </div>`;
}

const GAME_MODE_ON = IS_MAC ? 'On. Chat and music apps are paused.' : 'On. Roblox gets the CPU first.';
function gameModeCard() {
  const on = P.gameMode;
  return `<div class="gameModeCard${on ? ' on' : ''}" id="gameModeCard">
    <div class="gmTop">
      <div class="gmLeft">
        <div class="gmTitle">Game Mode</div>
        <div class="gmSub" id="gameModeSub">${on ? GAME_MODE_ON : 'Off. Turn it on before you queue.'}</div>
      </div>
      ${switchHtml('gameMode', on)}
    </div>
    <div class="gmStatus${on ? ' on' : ''}" id="gameModeStatus"><span class="gmDot"></span><span id="gameModeStatusText">${on ? 'Game Mode is active' : 'Game Mode is inactive'}</span></div>
    <div class="gmMetrics">
      <div class="gmMetric"><span class="gmMetricLabel">RAM USED</span><strong class="gmMetricValue" id="memUsed">${(Mem.usedMB / 1024).toFixed(2)} GB</strong></div>
      <div class="gmMetric"><span class="gmMetricLabel">AVAILABLE</span><strong class="gmMetricValue" id="memAvail">${(Mem.availMB / 1024).toFixed(2)} GB</strong></div>
      <div class="gmMetric"><span class="gmMetricLabel">LOAD</span><strong class="gmMetricValue" id="memLoad">${Mem.load}%</strong></div>
      ${IS_MAC ? '' : `<div class="gmMetric"><span class="gmMetricLabel">LAST TRIM</span><strong class="gmMetricValue" id="memLastTrim">${Mem.lastTrim || 'Never'}</strong></div>`}
    </div>
    <div class="gmImpact" id="gameModeImpact">${Mem.lastTrim ? 'Last trim ' + Mem.lastTrim : 'Live system memory. Values update automatically.'}</div>
    ${IS_MAC ? '' : `<div class="gmActions">
      <button class="btn flow" data-trim ${Act.busy.ram ? 'disabled' : ''}>${Act.busy.ram ? '<span class="spinner"></span>Working…' : 'Free RAM'}</button>
    </div>`}
  </div>`;
}

/* ---- Roblox FastFlags ---- */
let toastTimer = 0;
function showToast(msg) {
  const el = $('toast');
  if (!el || !msg) return;
  el.textContent = msg;
  el.classList.remove('show');
  void el.offsetWidth;
  el.classList.add('show');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.remove('show'), 3200);
}
function showRbxModal() {
  const m = $('rbxModal');
  if (!m) return;
  m.classList.add('show');
  m.setAttribute('aria-hidden', 'false');
}
function hideRbxModal() {
  const m = $('rbxModal');
  if (!m) return;
  m.classList.remove('show');
  m.setAttribute('aria-hidden', 'true');
}
function wireRbxModal() {
  const cancel = $('rbxModalCancel'), confirm = $('rbxModalConfirm'), scrim = document.querySelector('.rbxModalScrim');
  if (cancel) cancel.addEventListener('click', hideRbxModal);
  if (scrim) scrim.addEventListener('click', hideRbxModal);
  if (confirm) confirm.addEventListener('click', () => { hideRbxModal(); applyFflags(true); });
}
function syncRobloxUI() {
  const pill = $('rbxPill'), txt = $('rbxPillText');
  if (pill) {
    pill.classList.toggle('open', !!RBX.open);
    const dot = pill.querySelector('.dot');
    if (dot) dot.classList.toggle('on', !!RBX.open);
  }
  if (txt) txt.textContent = !RBX.known ? 'Checking' : RBX.open ? 'Roblox open' : 'Roblox closed';
  const det = $('fflagsDetail');
  if (det) det.textContent = RBX.detail;
}
function refreshRobloxStatus() {
  if (M.tab !== 'performance') return;
  const p = clickApi('get_roblox_status');
  if (!p || typeof p.then !== 'function') return;
  p.then(r => {
    if (!r) return;
    RBX.open = !!r.open;
    RBX.known = true;
    syncRobloxUI();
  }).catch(() => {});
}
function fflagsRow() {
  return `<div class="siteRow">
    <div class="info"><div class="title">FPS FastFlags</div><div class="detail" id="fflagsDetail">${RBX.detail}</div></div>
    <div class="trailing">
      <span class="pill rbxPill${RBX.open ? ' open' : ''}" id="rbxPill"><span class="dot${RBX.open ? ' on' : ''}"></span><span id="rbxPillText">${!RBX.known ? 'Checking' : RBX.open ? 'Roblox open' : 'Roblox closed'}</span></span>
      <button class="btn flow" data-fflags${RBX.busy ? ' disabled' : ''}>${RBX.busy ? '<span class="spinner"></span>Applying…' : 'Apply'}</button>
    </div>
  </div>`;
}
function applyFflags(closeNow) {
  if (RBX.busy) return;
  RBX.busy = true;
  RBX.detail = 'Applying FastFlags…';
  if (M.tab === 'performance') renderPage(false);
  const p = clickApi('apply_roblox_fflags', !!closeNow, { cap: P.cap, low_gfx: P.lowGfx });
  const done = r => {
    RBX.busy = false;
    if (r && r.ok) {
      RBX.detail = 'Applied. Reopen Roblox to use them.';
    } else {
      RBX.detail = r && r.message ? r.message : 'Could not apply FastFlags.';
    }
    if (r && typeof r.open === 'boolean') { RBX.open = r.open; RBX.known = true; }
    showToast(r && r.message ? r.message : RBX.detail);
    if (M.tab === 'performance') renderPage(false);
    refreshRobloxStatus();
  };
  if (p && typeof p.then === 'function') p.then(done).catch(() => done(null));
  else done(null);
}
function requestFflags() {
  if (RBX.busy) return;
  const p = clickApi('get_roblox_status');
  const go = st => {
    if (st && typeof st.open === 'boolean') { RBX.open = st.open; RBX.known = true; syncRobloxUI(); }
    if (st && st.open) { showRbxModal(); return; }
    applyFflags(false);
  };
  if (p && typeof p.then === 'function') p.then(go).catch(() => go(null));
  else go(null);
}
function openRbxSettings() {
  const p = clickApi('open_roblox_client_settings');
  if (p && typeof p.then === 'function') {
    p.then(r => { if (r && r.message) showToast(r.message); }).catch(() => {});
  }
}

function pagePerformance() {
  return `
  <div ${pop(0)}>${siteHead('Tweaks', `Make Roblox and ${OS_NAME} run their best.`)}</div>
  <div ${pop(0.05)}>${gameModeCard()}</div>
  <div ${pop(0.08)}>
    ${rowGroup('Roblox Performance', [
      siteRow('FPS cap', null, optionPills('cap', ['60', '144', '240', 'Max'], P.cap)),
      ...(IS_MAC ? [] : [switchRow('priority', 'High priority', P.priority)]),
      switchRow('lowGfx', 'Lowest graphics', P.lowGfx),
      fflagsRow(),
      siteRow('Client settings folder', 'Where Roblox reads the FastFlags', flowBtn('Open folder', 'data-openrbx')),
    ])}
    ${rowGroup(`${OS_NAME} Tweaks`, IS_MAC ? [
      switchRow('keepAwake', 'Keep the display awake', P.keepAwake, 'While Astra is open'),
    ] : [
      switchRow('noAccel', 'Turn off mouse acceleration', P.noAccel),
      switchRow('noDVR', 'Turn off Game DVR', P.noDVR),
      switchRow('power', 'High performance power plan', P.power),
      switchRow('background', 'Pause background apps', P.background),
      switchRow('mmcss', 'Raise game task priority', P.mmcss, 'Asks for administrator rights'),
      switchRow('foreground', 'Raise foreground app priority', P.foreground, 'Asks for administrator rights'),
      switchRow('netThrottle', 'Turn off network throttling', P.netThrottle, 'Asks for administrator rights'),
      switchRow('powerThrottle', 'Turn off power throttling', P.powerThrottle, 'Asks for administrator rights'),
      switchRow('hags', 'Hardware-accelerated GPU scheduling', P.hags, 'Asks for administrator rights'),
      switchRow('xboxServices', 'Turn off Xbox background services', P.xboxServices, 'Asks for administrator rights'),
    ])}
    ${rowGroup('Network', [actionRow('dns', 'Best DNS check', 'Find the fastest DNS for you', 'Run check')])}
    ${rowGroup('Cleanup', [
      actionRow('clean', IS_MAC ? 'Roblox cleaner' : 'Roblox + Windows cleaner', IS_MAC ? 'Old Roblox logs and caches' : 'Logs, caches and temp files', 'Clean'),
    ])}
    ${rowGroup('Game launcher', [siteRow('Roblox', 'Launch with the tweaks above', popBtn('launchBtn', 'Launch', 'data-launch'))])}
    ${rowGroup('Processes', P.procs.length ? P.procs.map((pr, i) => siteRow(escAttr(pr.name), pr.mb + ' MB',
      pr.locked ? '<span class="rowVal">Protected</span>' : `<button class="btn flow" data-endproc="${i}">End</button>`)) : [siteRow('Processes', 'Reading the list…', '')])}
  </div>`;
}

function saveSocdSettings() {
  clickApi('socd_set_settings', {
    horizontal_rule: V.socdMode === 1 ? 'first' : 'last',
    vertical_rule: 'last',
    custom_pairs: V.socdCustomPairs.filter(p => p[0] && p[1]),
  });
}

/* ---- Movement ---- */
function pageMovement() {
  return `
  <div ${pop(0)}>${siteHead('Movement', 'SOCD and tracking.')}</div>
  <div ${pop(0.05)}>${snapTapDemo()}</div>
  <div ${pop(0.08)}>
    ${rowGroup('SOCD', [
      switchRow('socd', 'SOCD', V.socd, V.socd ? 'A and D held together never cancel out' : 'A and D held together stop you'),
      siteRow('When both are held', null, optionPills('socdMode', ['Last wins', 'First wins'], V.socdMode)),
    ])}
    ${rowGroup('Custom SOCD pairs', [
      `<div class="socdPairs">
        ${V.socdCustomPairs.map((p, i) => `
          <div class="socdPair">
            <button class="btn flow socdCapture${V.socdCapturing && V.socdCapturing.index === i && V.socdCapturing.side === 0 ? ' listening' : ''}" data-socdcapture="${i},0">${p[0] || 'Press a key…'}</button>
            <span class="socdVs">↔</span>
            <button class="btn flow socdCapture${V.socdCapturing && V.socdCapturing.index === i && V.socdCapturing.side === 1 ? ' listening' : ''}" data-socdcapture="${i},1">${p[1] || 'Press a key…'}</button>
            <button class="btn flow socdRemove" data-socdremove="${i}" title="Remove pair">×</button>
          </div>`).join('')}
        <button class="btn flow socdAdd" data-socdadd ${V.socdCustomPairs.length >= 12 ? 'disabled' : ''}>${V.socdCustomPairs.length >= 12 ? 'PAIR LIMIT REACHED' : '＋ ADD PAIR'}</button>
      </div>`,
    ])}
    ${rowGroup('Tracking Helper', [
      sliderRow('sens', 'Sensitivity', IS_MAC ? 'Works with mouse acceleration on; macOS has no speed setting without it' : null, V.sens, [0.1, 3], 0.05, '×', 2),
      siteRow('DPI', `${Math.round([400, 800, 1600, 3200][V.dpi] * V.sens)} effective`, optionPills('dpi', ['400', '800', '1600', '3200'], V.dpi), 'dpiDetail'),
      switchRow('raw', 'Raw input', V.raw),
      switchRow('accel', 'Mouse acceleration', V.accel),
      ...(IS_MAC ? [] : [siteRow('Smoothing', 'Windows cannot apply smoothing; kept for reference', '')]),
      siteRow('Restore', `Put ${OS_NAME} mouse settings back`, flowBtn('Restore', 'data-trkrestore')),
    ])}
  </div>`;
}

/* ---- Macros ---- */
function pageMacros() {
  const sel = Mac.sel;
  return `
  <div ${pop(0)}>${siteHead('Macros', 'Kit macros, one hotkey each.')}</div>
  <div ${pop(0.05)}>
    <div class="macroCards">
      ${kits.map((k, i) => `<button class="macroCard${i === sel ? ' sel' : ''}" data-macrosel="${i}">
        ${kitBadge(k, Mac.on[i])}
        <span class="name">${k} Macro</span>
        ${sitePill(Mac.on[i] ? `On · ${Mac.keys[i]}` : 'Off', true, Mac.on[i])}
      </button>`).join('')}
    </div>
  </div>
  <div ${pop(0.08)}>
    ${rowGroup(`${kits[sel]} Macro`, [
      switchRow('macOn', 'Enabled', Mac.on[sel]),
      siteRow('Hotkey', Mac.recording === sel ? 'Press any key or mouse side button. Esc cancels.' : null, bindPill('macro', Mac.keys[sel], Mac.recording === sel)),
      siteRow('Activation mode', Mac.modes[sel] === 0 ? 'Press once to run' : 'Runs while held',
        optionPills('macMode', ['Toggle', 'Hold'], Mac.modes[sel]), 'macModeDetail'),
    ])}
  </div>`;
}

/* ---- Music ---- */
function pageMusic() {
  return `
  <div ${pop(0)}>${siteHead('Music', 'Music player.')}</div>
  <div ${pop(0.05)}>
    <div class="comingSoon">
      <div class="title">Coming soon</div>
      <div class="detail">The music player is not ready yet.</div>
    </div>
  </div>`;
}

/* ---- Settings ---- */
function note(v, text) {
  return `<div class="note"><span class="v">${v}</span><span class="t">${text}</span></div>`;
}

function pageSettings() {
  return `
  <div ${pop(0)}>${siteHead('Settings', 'Look, limits, profiles and updates.')}</div>
  <div ${pop(0.05)}>
    ${rowGroup('Appearance', [
      siteRow('Theme', null, optionPills('theme', ['Dark', 'Darker', 'OLED'], St.theme)),
      siteRow('Interface font', null, optionPills('font', ['Satoshi', 'System', 'Mono'], St.font)),
      siteRow('Custom background', null, `<div style="display:flex;gap:8px;align-items:center">${optionPills('bg', ['Stars', 'Plain', 'Image'], St.bg)}<span id="chooseBg" class="${St.bg === 2 ? '' : 'hidden'}">${flowBtn('Choose…', 'data-choosebg')}</span></div>`),
      switchRow('compact', 'Compact dock', St.compact, 'Icons only in the bottom bar'),
      switchRow('minimal', 'Minimal mode', St.minimal, 'Only show the Autoclicker and Settings tabs'),
    ])}
    ${rowGroup('Autoclicker limit', [
      sliderRow('limit', 'Max CPS', "The rate slider can't go above this", St.limit, [5, 400], 1, 'CPS', 0),
    ])}
    ${rowGroup('Startup', [
      switchRow('login', 'Open at login', St.login),
      switchRow('hidden', 'Start hidden', St.hidden),
    ])}
    ${rowGroup('Profiles', [
      siteRow('Active profile', null, optionPills('profile', St.profileNames.length ? St.profileNames : ['(none)'], St.profile)),
      siteRow('Manage', null, `<div style="display:flex;gap:8px;align-items:center"><div class="profileInput" id="profNameBox"><div class="profileInputDisplay" id="profNameDisplay"></div><input class="profileInputNative" id="profName" type="text" value="${escAttr(St.newName)}" placeholder="Profile name" autocomplete="off" /></div><button class="btn flow" data-prof-new>Save</button><button class="btn flow" data-prof-export>Export</button><button class="btn flow" data-prof-import>Import</button></div>`),
      St.profileNames.map((n, i) => siteRow(n, null, `<button class="btn flow" data-prof-apply="${i}">Apply</button><button class="btn flow" data-prof-delete="${i}">Remove</button>`)).join(''),
    ])}
    ${rowGroup('Backup & reset', [
      siteRow('Backup', 'Save every setting to a file', flowBtn('Back up', 'data-backup')),
      siteRow('Reset', St.confirmReset ? 'Click again to reset everything' : 'Back to defaults', flowBtn(St.confirmReset ? 'Confirm reset' : 'Reset', 'data-reset')),
      siteRow('App data folder', 'Open the folder with config and backups', flowBtn('Open', 'data-opendata')),
    ])}
    ${rowGroup('App', [
      siteRow('Version', null, `<span class="rowVal">${St.version}</span>`),
    ])}
    ${rowGroup('Release notes', [
      note('0.1.1', 'Minimal mode, exact CPS and CDC input with 2 decimals, and mouse side buttons as hotkeys.'),
      note('0.1.0', 'First preview: autoclicker, ms gen, tweaks, SOCD, kit macros, music player.'),
    ])}
  </div>`;
}

/* ---- About ---- */
function pageAbout() {
  return `
  <div ${pop(0)}>
    <div class="aboutHero">
      ${logoStage(64)}
      <div><div class="name">astra</div><div class="sub">Autoclicker for Roblox BedWars</div></div>
    </div>
  </div>
  <div ${pop(0.05)}>
    ${rowGroup('Version info', [
      siteRow('Version', null, '<span class="rowVal">0.1.1 (preview)</span>'),
      siteRow('Channel', null, '<span class="rowVal">Stable</span>'),
      siteRow('Built', null, '<span class="rowVal">25 December 2026</span>'),
    ])}
    ${rowGroup('Credits', [
      siteRow('Design and development', null, '<span class="rowVal">astra team</span>'),
      siteRow('Typeface', null, '<span class="rowVal">Satoshi, Indian Type Foundry</span>'),
    ])}
    <div class="footNote">Not affiliated with Roblox Corporation.</div>
  </div>`;
}

const PAGES = {
  home: pageHome, clicker: pageClicker, gen: pageGen, performance: pagePerformance,
  movement: pageMovement, macros: pageMacros, music: pageMusic, settings: pageSettings, about: pageAbout,
};

/* ============================== Sliders (SiteSlider) ============================== */
const SLIDERS = {
  cps: { range: () => [1, St.limit], step: 0.01, dec: 2, get: () => M.cps, set: v => { M.cps = v; }, sync: syncCps },
  duty: { range: () => [5, 95], step: 0.01, dec: 2, get: () => M.duty, set: v => { M.duty = v; }, sync: syncCps },
  lo: { range: () => GEN_SCALE, step: 0.01, dec: 2, get: () => G.lo, set: v => { G.lo = v; if (G.hi < v) G.hi = v; }, sync: syncGen },
  hi: { range: () => GEN_SCALE, step: 0.01, dec: 2, get: () => G.hi, set: v => { G.hi = v; if (G.lo > v) G.lo = v; }, sync: syncGen },
  cdcLo: { range: () => CDC_SCALE, step: 0.01, dec: 2, get: () => G.cdcLo, set: v => { G.cdcLo = v; if (G.cdcHi < v) G.cdcHi = v; }, sync: syncGen },
  cdcHi: { range: () => CDC_SCALE, step: 0.01, dec: 2, get: () => G.cdcHi, set: v => { G.cdcHi = v; if (G.cdcLo > v) G.cdcLo = v; }, sync: syncGen },
  sens: { range: () => [0.1, 3], step: 0.05, dec: 2, get: () => V.sens, set: v => { V.sens = v; }, sync: () => { syncDpi(); trackingSet(); } },
  smooth: { range: () => [0, 100], step: 1, dec: 0, get: () => V.smooth, set: v => { V.smooth = v; } },
  vol: { range: () => [0, 100], step: 1, dec: 0, get: () => Mu.vol, set: v => { Mu.vol = v; } },
  limit: { range: () => [5, 400], step: 1, dec: 0, get: () => St.limit, set: v => { St.limit = v; if (M.cps > v) M.cps = v; }, sync: syncCps },
};

function sliderSet(id, v) {
  const s = SLIDERS[id];
  s.set(v);
  s.sync && s.sync();
  if (id === 'cps' || id === 'duty') syncClicker();
}

function paintSliderRow(row, id) {
  const s = SLIDERS[id];
  const r = s.range();
  const v = s.get();
  const k = Math.max(0, Math.min(1, (v - r[0]) / (r[1] - r[0])));
  const text = v.toFixed(s.dec);
  const num = row.querySelector('.num');
  if (num) num.textContent = text;
  const inp = row.querySelector('.editInput');
  const dis = row.querySelector('.editDisplay');
  if (inp && dis && document.activeElement !== inp) {
    inp.value = text;
    dis.innerHTML = typedCharsHtml(sliderPrev[id], text, '0');
    sliderPrev[id] = text;
  }
  row.querySelector('.fill').style.width = `calc(9px + (100% - 18px) * ${k.toFixed(4)})`;
  row.querySelector('.knob').style.left = `calc(9px + (100% - 18px) * ${k.toFixed(4)})`;
}

function wireSliders(root) {
  root.querySelectorAll('.sliderTrack').forEach(track => {
    const row = track.closest('[data-slider]');
    const id = row.dataset.slider;
    if (!SLIDERS[id]) return;
    const knob = track.querySelector('.knob');
    let dragging = false;
    const fromX = clientX => {
      const s = SLIDERS[id];
      const r = track.getBoundingClientRect();
      const w = Math.max(r.width - 18, 1);
      const k = Math.min(1, Math.max(0, (clientX - r.left - 9) / w));
      const range = s.range();
      const span = range[1] - range[0];
      let v = range[0] + k * span;
      v = Math.round(v / s.step) * s.step;
      v = Math.min(range[1], Math.max(range[0], v));
      sliderSet(id, +v.toFixed(4));
      paintSliderRow(row, id);
    };
    track.addEventListener('pointerdown', e => {
      dragging = true;
      try { track.setPointerCapture(e.pointerId); } catch (_) {}
      knob.classList.add('drag');
      fromX(e.clientX);
    });
    track.addEventListener('pointermove', e => { if (dragging) fromX(e.clientX); });
    const end = e => {
      if (!dragging) return;
      dragging = false;
      knob.classList.remove('drag');
      try { track.releasePointerCapture(e.pointerId); } catch (_) {}
      saveConfig();
    };
    track.addEventListener('pointerup', end);
    track.addEventListener('pointercancel', end);
  });
  /* Editable value pills (Autoclicker Rate and duty cycle). */
  root.querySelectorAll('.editInput').forEach(inp => {
    const id = inp.dataset.edit;
    const s = SLIDERS[id];
    const row = inp.closest('[data-slider]');
    const dis = row && row.querySelector('.editDisplay');
    if (!s || !row || !dis || inp.dataset.wired) return;
    inp.dataset.wired = '1';
    sliderPrev[id] = s.get().toFixed(s.dec);
    inp.addEventListener('focus', () => { setTimeout(() => { try { inp.select(); } catch (_) {} }, 0); });
    inp.addEventListener('input', () => {
      let clean = inp.value.replace(/[^\d.]/g, '');
      const dot = clean.indexOf('.');
      if (dot >= 0) clean = clean.slice(0, dot + 1) + clean.slice(dot + 1).replace(/\./g, '');
      if (clean !== inp.value) inp.value = clean;
      dis.innerHTML = typedCharsHtml(sliderPrev[id], clean, '0');
      sliderPrev[id] = clean;
      const n = parseFloat(clean);
      const range = s.range();
      if (isFinite(n) && n >= range[0] && n <= range[1]) {
        sliderSet(id, Math.round(n / s.step) * s.step);
        paintSliderRow(row, id);
      }
    });
    const commit = () => {
      const range = s.range();
      let n = parseFloat(inp.value);
      if (!isFinite(n)) n = s.get();
      n = Math.min(range[1], Math.max(range[0], n));
      n = +((Math.round(n / s.step) * s.step).toFixed(4));
      sliderSet(id, n);
      inp.value = n.toFixed(s.dec);
      dis.innerHTML = typedCharsHtml(sliderPrev[id], inp.value, '0');
      sliderPrev[id] = inp.value;
      paintSliderRow(row, id);
      syncClicker();
      saveConfig();
    };
    inp.addEventListener('blur', commit);
    inp.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); inp.blur(); } });
  });
}

/* ============================== Live text sync ============================== */
let liveCps = 0;
function statusLabel() {
  if (!M.running) return 'Idle';
  if (liveCps > 0) return `${liveCps.toFixed(2)} CPS`;
  return `${cpsText()} CPS`;
}
const LIVE = {
  cpsBig: () => M.cps.toFixed(2),
  msBetween: () => `${Math.round(1000 / M.cps)} ms`,
  msHeld: () => `${Math.round(1000 / M.cps * M.duty / 100)} ms`,
  mouseName: () => MOUSE_NAMES[M.button],
  cpsOnBind: () => `${cpsText()} CPS on ${M.bind}`,
  autoStatus: () => `Sword · ${cpsText()} CPS`,
  macCount: () => `${Mac.on.filter(Boolean).length} of ${kits.length} on`,
  status: () => statusLabel(),
};
function syncLive() {
  document.querySelectorAll('[data-live]').forEach(el => {
    const f = LIVE[el.dataset.live];
    if (f) el.textContent = f();
  });
  const st = $('statusText');
  if (st) st.classList.toggle('idle', !M.running);
}
function syncCps() {
  syncLive();
  const row = document.querySelector('[data-slider="cps"]');
  if (row) paintSliderRow(row, 'cps');
  if (M.tab === 'gen') return;
  // slider rows on the current page that use cps/duty
  const duty = document.querySelector('[data-slider="duty"]');
  if (duty) paintSliderRow(duty, 'duty');
}
function syncGen() {
  const wrap = $('genRange');
  if (wrap) wrap.innerHTML = rangeBar(G.lo, G.hi, G.cps, GEN_SCALE);
  const lo = $('genLo'), hi = $('genHi');
  if (lo) lo.textContent = `${G.lo.toFixed(2)} CPS`;
  if (hi) hi.textContent = `${G.hi.toFixed(2)} CPS`;
  const cwrap = $('genCdcRange');
  if (cwrap) cwrap.innerHTML = rangeBar(G.cdcLo, G.cdcHi, G.cdc, CDC_SCALE);
  const clo = $('genCdcLo'), chi = $('genCdcHi');
  if (clo) clo.textContent = `${G.cdcLo.toFixed(2)}%`;
  if (chi) chi.textContent = `${G.cdcHi.toFixed(2)}%`;
  ['lo', 'hi', 'cdcLo', 'cdcHi'].forEach(id => {
    const row = document.querySelector(`[data-slider="${id}"]`);
    if (row) paintSliderRow(row, id);
  });
}
function syncDpi() {
  const el = $('dpiDetail');
  if (el) el.textContent = `${Math.round([400, 800, 1600, 3200][V.dpi] * V.sens)} effective`;
}
function syncGameMode() {
  const on = P.gameMode;
  const card = $('gameModeCard'); if (card) card.classList.toggle('on', on);
  const sub = $('gameModeSub'); if (sub) sub.textContent = on ? GAME_MODE_ON : 'Off. Turn it on before you queue.';
  const status = $('gameModeStatus'); if (status) status.classList.toggle('on', on);
  const statusText = $('gameModeStatusText'); if (statusText) statusText.textContent = on ? 'Game Mode is active' : 'Game Mode is inactive';
  const sw = document.querySelector('[data-switch="gameMode"]'); if (sw) { sw.classList.toggle('on', on); sw.setAttribute('aria-pressed', on); }
}

/* ============================== Top chrome / dock ============================== */
function renderTop() {
  const t = TABS.find(x => x.id === M.tab);
  $('brandLogo').innerHTML = astraLogo(17, M.running);
  const onHome = M.tab === 'home';
  $('brandSlash').style.display = onHome ? 'none' : '';
  const tn = $('tabName');
  tn.style.display = onHome ? 'none' : '';
  if (tn.textContent !== t.title) { tn.textContent = t.title; tn.style.animation = 'none'; void tn.offsetWidth; tn.style.animation = ''; }
  const btn = $('statusBtn');
  btn.classList.toggle('lit', M.running);
  btn.title = M.running ? 'Stop' : 'Start';
  const st = $('statusText');
  st.textContent = statusLabel();
  st.classList.toggle('idle', !M.running);
  $('statusKbd').textContent = M.bind;
}

function renderDock(instant) {
  const dock = $('dock');
  const mode = St.minimal ? 'minimal' : 'all';
  if (!dock.dataset.built || dock.dataset.mode !== mode) {
    dock.querySelectorAll('button').forEach(b => b.remove());
    const tabs = TABS.filter(t => tabAllowed(t.id));
    dock.insertAdjacentHTML('beforeend', tabs.map(t =>
      `<button data-tab="${t.id}" aria-label="${t.title}">${icon(t.icon, 13, 2)}<span class="lbl">${t.title}</span></button>`).join(''));
    dock.dataset.built = '1';
    dock.dataset.mode = mode;
    pillGeo = null;
    if (!dock.dataset.dots) {
      const dots = $('winDots');
      dots.querySelectorAll('.dot').forEach(d => {
        const sym = d.querySelector('.sym');
        sym.innerHTML = icon(d.dataset.win === 'min' ? 'minus' : 'xmark', 9, 3.6);
      });
      dock.dataset.dots = '1';
    }
  }
  /* Fractional measuring keeps the end of the slide pixel-exact (offsetLeft/offsetWidth round to whole px and cause a 1 px snap). */
  const sc = appScale();
  const btns = [...dock.querySelectorAll('button')];
  const dr0 = dock.getBoundingClientRect();
  const prev = btns.map(b => {
    const r = b.getBoundingClientRect();
    return { x: (r.left - dr0.left) / sc, w: r.width / sc };
  });
  const prevDockW = dr0.width / sc;
  if (dock._wAnim) { dock._wAnim.cancel(); dock._wAnim = null; }
  /* Back to natural width so the new layout is measured exactly, not from the old fixed px. */
  dock.style.width = '';
  btns.forEach(b => { if (b._flip) { b._flip.cancel(); b._flip = null; } });
  btns.forEach(b => b.classList.toggle('on', b.dataset.tab === M.tab));
  const dr1 = dock.getBoundingClientRect();
  const next = btns.map(b => {
    const r = b.getBoundingClientRect();
    return { x: (r.left - dr1.left) / sc, w: r.width / sc };
  });
  const nextDockW = dr1.width / sc;
  positionDockPill(instant, btns, prev, next, prevDockW, nextDockW);
}
const DOCK_EASE = 'cubic-bezier(.25, .8, .25, 1)', DOCK_MS = 460;
let pillGeo = null;
function appScale() {
  const app = document.querySelector('.app');
  if (!app) return 1;
  const t = getComputedStyle(app).transform;
  if (!t || t === 'none') return 1;
  try { return new DOMMatrixReadOnly(t).m11 || 1; } catch (e) { return 1; }
}
function positionDockPill(instant, btns, prev, next, prevDockW, nextDockW) {
  const dock = $('dock'), pill = $('dockPill');
  const active = dock.querySelector('button.on');
  if (!active) return;
  const to = next[btns.indexOf(active)];
  const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  /* if the pill is mid-flight, start the new slide from where it is right now */
  let from = pillGeo;
  if (pill._anims && pill._anims.length) {
    try {
      const cs = getComputedStyle(pill);
      const m = new DOMMatrixReadOnly(cs.transform);
      from = { x: m.m41, w: parseFloat(cs.width) || to.w };
    } catch (e) {}
    pill._anims.forEach(a => a.cancel());
    pill._anims = null;
  }
  const commitPill = () => {
    pill.style.width = to.w.toFixed(3) + 'px';
    pill.style.transform = `translateX(${to.x.toFixed(3)}px)`;
  };
  const commitDock = () => { dock.style.width = nextDockW.toFixed(3) + 'px'; };
  if (instant || !from || reduce) { commitPill(); commitDock(); pillGeo = to; return; }
  pillGeo = to;
  commitPill();
  commitDock();
  /* The dock capsule itself changes width when the active label changes; glide it instead of jumping. */
  if (prevDockW != null && nextDockW != null && Math.abs(prevDockW - nextDockW) > 0.05) {
    const da = dock.animate([
      { width: prevDockW.toFixed(3) + 'px' },
      { width: nextDockW.toFixed(3) + 'px' },
    ], { duration: DOCK_MS, easing: DOCK_EASE });
    dock._wAnim = da;
    da.onfinish = () => { if (dock._wAnim === da) dock._wAnim = null; };
  }
  /* Custom UI: neighbours glide over by the same amount, the pill glides from old to new in one motion. */
  if (btns && prev && next) btns.forEach((b, i) => {
    const dx = prev[i].x - next[i].x;
    if (Math.abs(dx) > 0.05) {
      const fa = b.animate([{ transform: `translateX(${dx.toFixed(3)}px)` }, { transform: 'translateX(0px)' }], { duration: DOCK_MS, easing: DOCK_EASE });
      b._flip = fa;
      fa.onfinish = () => { if (b._flip === fa) b._flip = null; };
    }
  });
  if (Math.abs(from.x - to.x) < 0.05 && Math.abs(from.w - to.w) < 0.05) return;
  /* Two separate animations: the x slide stays on the compositor, the width stretch follows the dock capsule. */
  const ax = pill.animate([
    { transform: `translateX(${from.x.toFixed(3)}px)` },
    { transform: `translateX(${to.x.toFixed(3)}px)` },
  ], { duration: DOCK_MS, easing: DOCK_EASE });
  const aw = pill.animate([
    { width: from.w.toFixed(3) + 'px' },
    { width: to.w.toFixed(3) + 'px' },
  ], { duration: DOCK_MS, easing: DOCK_EASE });
  const anims = [ax, aw];
  pill._anims = anims;
  ax.onfinish = () => { if (pill._anims === anims) pill._anims = null; };
}

/* ============================== Page render ============================== */
let R = {};
function cacheRefs() {
  ticksKey = '';
  pillAnim.clear();
  R = {
    sky: $('sky'),
    ticks: [...document.querySelectorAll('#clickTicks i')],
    logos: [...document.querySelectorAll('.logoStage')].map(el => {
      const layers = [...el.querySelectorAll('.lamLayer')];
      return {
        size: +el.dataset.size,
        stack: el.querySelector('.stageStack'),
        layers,
        k: layers.map(l => +l.dataset.k),
        sh: el.querySelector('.stageShadow'),
      };
    }),
    snap: $('snapTap'),
    keyA: $('keyA'), keyD: $('keyD'), snapArrow: $('snapArrow'), snapLabel: $('snapLabel'),
    wave: $('waveCanvas'),
    powerRing: $('powerRing'), powerCircle: $('powerCircle'),
    pile: [...document.querySelectorAll('.bindPill.recording')],
    musicFill: $('musicFill'), musicPos: $('musicPos'),
    timers: [...document.querySelectorAll('[data-timer]')],
    waveLive: $('waveLive'),
  };
}

function renderPage(animate) {
  const wrap = $('page');
  wrap.innerHTML = PAGES[M.tab]();
  if (animate) {
    requestAnimationFrame(() => wrap.querySelectorAll('.pop').forEach(el => el.classList.add('in')));
  } else {
    wrap.querySelectorAll('.pop').forEach(el => { el.classList.add('noanim', 'in'); });
  }
  cacheRefs();
  wireSliders(wrap);
  placePills(wrap);
  wireProfileInput();
}

function renderAll(opts) {
  const animate = !!(opts && opts.animate);
  renderTop();
  renderDock(animate);
  renderPage(animate);
}

let navTimer = 0, navSeq = 0;
const scrollMem = {}; /* Custom UI: remember each tab's scroll position */
function go(tab) {
  if (!tabAllowed(tab)) tab = 'clicker';
  if (tab === M.tab) return;
  const from = TABS.findIndex(t => t.id === M.tab), to = TABS.findIndex(t => t.id === tab);
  const dir = to > from ? 'R' : 'L';
  const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const wrap = $('page');
  scrollMem[M.tab] = $('scrollArea').scrollTop;
  M.tab = tab;
  renderTop();
  renderDock(false);
  /* Custom UI: old page slides out, new page slides in from the side it lives on in the dock. */
  const seq = ++navSeq;
  clearTimeout(navTimer);
  const swap = () => {
    if (seq !== navSeq) return;
    renderPage(true);
    if (M.tab === 'performance') { refreshMemory(); refreshRobloxStatus(); }
    $('scrollArea').scrollTop = scrollMem[tab] || 0;
    wrap.classList.remove('inR', 'inL', 'outR', 'outL');
    void wrap.offsetWidth;
    wrap.classList.add('in' + dir);
    const bp = document.querySelector('.brandPill');
    bp.classList.remove('crumbR', 'crumbL');
    void bp.offsetWidth;
    bp.classList.add('crumb' + dir);
  };
  wrap.classList.remove('inR', 'inL', 'outR', 'outL');
  void wrap.offsetWidth;
  if (reduce) { swap(); return; }
  wrap.classList.add('out' + dir);
  navTimer = setTimeout(swap, 150);
}

/* ============================== Actions ============================== */
function toggleRun() {
  if (IS_MAC && !Perm.granted && !M.running) { permissionCall('permission_request'); return; }
  M.running = !M.running;
  clickApi('set_active', M.running);
  renderAll();
  if (M.tab === 'performance') refreshMemory();
}

function toggleSwitch(key) {
  if (key === 'run') { toggleRun(); return; }
  if (key === 'unlock') P.unlock = !P.unlock;
  else if (key === 'priority') P.priority = !P.priority;
  else if (key === 'lowGfx') P.lowGfx = !P.lowGfx;
  else if (key === 'noAccel') P.noAccel = !P.noAccel;
  else if (key === 'noDVR') P.noDVR = !P.noDVR;
  else if (key === 'power') P.power = !P.power;
  else if (key === 'background') P.background = !P.background;
  else if (key === 'mmcss') P.mmcss = !P.mmcss;
  else if (key === 'foreground') P.foreground = !P.foreground;
  else if (key === 'netThrottle') P.netThrottle = !P.netThrottle;
  else if (key === 'powerThrottle') P.powerThrottle = !P.powerThrottle;
  else if (key === 'hags') P.hags = !P.hags;
  else if (key === 'xboxServices') P.xboxServices = !P.xboxServices;
  else if (key === 'keepAwake') P.keepAwake = !P.keepAwake;
  else if (key === 'gameMode') P.gameMode = !P.gameMode;
  else if (key === 'socd') V.socd = !V.socd;
  else if (key === 'raw') V.raw = !V.raw;
  else if (key === 'accel') V.accel = !V.accel;
  else if (key === 'login') St.login = !St.login;
  else if (key === 'hidden') St.hidden = !St.hidden;
  else if (key === 'auto') St.auto = !St.auto;
  else if (key === 'compact') St.compact = !St.compact; /* Custom UI */
  else if (key === 'minimal') St.minimal = !St.minimal;
  else if (key === 'macOn') Mac.on[Mac.sel] = !Mac.on[Mac.sel];
}
function currentSwitch(key) {
  return {
    unlock: P.unlock, priority: P.priority, lowGfx: P.lowGfx, noAccel: P.noAccel, noDVR: P.noDVR, power: P.power,
    background: P.background, mmcss: P.mmcss, foreground: P.foreground, netThrottle: P.netThrottle,
    powerThrottle: P.powerThrottle, hags: P.hags, xboxServices: P.xboxServices, keepAwake: P.keepAwake,
    gameMode: P.gameMode, socd: V.socd, raw: V.raw, accel: V.accel,
    login: St.login, hidden: St.hidden, auto: St.auto, compact: St.compact, minimal: St.minimal, macOn: Mac.on[Mac.sel],
  }[key];
}
const TWEAK_TOGGLES = {
  noAccel: 'mouse_accel', noDVR: 'game_dvr', power: 'power', background: 'background_apps',
  mmcss: 'mmcss', foreground: 'foreground', netThrottle: 'network', powerThrottle: 'power_throttle',
  hags: 'hags', xboxServices: 'xbox_services', keepAwake: 'keep_awake',
};
function afterSwitch(key) {
  if (TWEAK_TOGGLES[key]) {
    const want = currentSwitch(key);
    const p = clickApi('tweak_set', TWEAK_TOGGLES[key], want);
    if (p && typeof p.then === 'function') {
      p.then(r => {
        if (r && r.ok) return;
        if (currentSwitch(key) !== want) return;
        toggleSwitch(key);
        const sw = document.querySelector(`[data-switch="${key}"]`);
        if (sw) { sw.classList.toggle('on', currentSwitch(key)); sw.setAttribute('aria-pressed', currentSwitch(key)); }
      }).catch(() => {});
    }
    return;
  }
  if (key === 'gameMode') {
    syncGameMode();
    const set = clickApi('game_mode_set', P.gameMode);
    clickApi('set_process_priority', 'RobloxPlayerBeta.exe', P.gameMode && P.priority);
    if (IS_MAC) {
      if (set && set.then) set.then(r => {
        const impact = $('gameModeImpact');
        if (impact && r && r.message) impact.textContent = r.message;
      }).catch(() => {});
    } else if (P.gameMode) {
      const impact = $('gameModeImpact');
      if (impact) impact.textContent = 'Game Mode enabled. Roblox priority set to HIGH; trimming background apps…';
      const cp = clickApi('game_mode_cleanup_fields');
      if (cp && typeof cp.then === 'function') {
        cp.then(f => {
          if (!f || !P.gameMode) return;
          const mb = (f.last_trimmed || 0) / 1048576;
          Mem.lastTrim = mb > 0 ? mb.toFixed(1) + ' MB' : 'Done';
          updateMemoryUI();
          const imp = $('gameModeImpact');
          if (imp) {
            const parts = [];
            parts.push('Trimmed ' + mb.toFixed(1) + ' MB');
            if (f.last_paused) parts.push(f.last_paused + ' app(s) paused');
            imp.textContent = parts.join(' • ');
          }
        }).catch(() => {});
      }
    } else {
      const impact = $('gameModeImpact');
      if (impact) impact.textContent = 'Game Mode disabled. Background apps resumed.';
    }
    refreshMemory();
    syncGameMode();
    const homeStatus = $('gmHomeStatus');
    if (homeStatus) homeStatus.textContent = P.gameMode ? GAME_MODE_ON : 'Off. Turn it on before you queue.';
  }
  if (key === 'priority') {
    if (P.gameMode) clickApi('set_process_priority', 'RobloxPlayerBeta.exe', P.priority);
  }
  if (key === 'macOn') { /* switch already updated in place */ }
  if (key === 'compact') { applyCompact(); renderDock(false); }
  if (key === 'minimal') {
    if (!tabAllowed(M.tab)) M.tab = 'clicker';
    renderTop();
    renderDock(false);
    renderPage(false);
  }
  if (key === 'socd') {
    const p = clickApi('socd_set_enabled', V.socd);
    if (p && p.then) p.then(r => {
      if (!r || r.ok || !V.socd) return;
      /* The hook did not start: show that instead of a switch that lies. */
      V.socd = false;
      if (r.message) toast(r.message);
      permissionCall('permission_request');
      renderPage(false);
    }).catch(() => {});
  }
  if (key === 'raw' || key === 'accel') { trackingSet(); }
  if (key === 'lowGfx') { requestFflags(); }
  if (key === 'run') { /* handled by toggleRun */ }
  saveConfig();
}

function toggleOpt(key, idx) {
  if (key === 'mode') M.mode = idx;
  else if (key === 'button') M.button = idx;
  else if (key === 'cap') P.cap = idx;
  else if (key === 'accuracyMode') { M.accuracyMode = idx === 1 ? 'ultimate' : 'normal'; M.accuracy = idx === 1 ? 98 : 80; syncClicker(); }
  else if (key === 'socdMode') { V.socdMode = idx; saveSocdSettings(); }
  else if (key === 'dpi') V.dpi = idx;
  else if (key === 'macMode') Mac.modes[Mac.sel] = idx;
  else if (key === 'theme') St.theme = idx;
  else if (key === 'font') St.font = idx;
  else if (key === 'bg') St.bg = idx;
  else if (key === 'profile') St.profile = idx;
}
function afterOpt(key) {
  if (key === 'mode') {
    syncClicker();
    const d = $('triggerDetail');
    if (d) d.textContent = M.mode === 0 ? 'Press once to start, again to stop' : 'Clicks while the key is held';
  } else if (key === 'button') {
    syncLive();
    syncClicker();
    const mp = document.querySelector('.mousePicker');
    if (mp) mp.querySelectorAll('[data-opt="button"]').forEach(b => b.classList.toggle('sel', +b.dataset.idx === M.button));
    const ml = $('mouseLabel');
    if (ml) ml.textContent = MOUSE_NAMES[M.button] + ' click';
  } else if (key === 'accuracyMode') {
    const d = $('accuracyDetail');
    if (d) d.textContent = ACCURACY_DESC[M.accuracyMode];
  } else if (key === 'dpi') {
    syncDpi();
    trackingSet();
  } else if (key === 'macMode') {
    const d = $('macModeDetail');
    if (d) d.textContent = Mac.modes[Mac.sel] === 0 ? 'Press once to run' : 'Runs while held';
    syncMacros();
  } else if (key === 'bg') {
    const c = $('chooseBg');
    if (c) c.classList.toggle('hidden', St.bg !== 2);
    applyLook();
  } else if (key === 'theme' || key === 'font') {
    applyLook();
  } else if (key === 'cap') {
    requestFflags();
  } else if (key === 'profile') {
    /* Apply the chosen profile and reload so the controls show its values. */
    const name = St.profileNames[St.profile];
    if (name) {
      const p = clickApi('profile_apply', name);
      if (p && p.then) p.then(r => {
        if (r && r.ok) { loadConfig(); toast(r.message || ('Applied ' + name)); }
        else if (r && r.message) toast(r.message);
      });
    }
    return;
  }
  saveConfig();
}

/* Gen roll / apply: flicker the slots, then land on the final CPS and CDC. */
function pickCps() { return Math.round((G.lo + Math.random() * (Math.max(G.hi, G.lo + 0.01) - G.lo)) * 100) / 100; }
/* CDC rolls inside the user's CDC range. */
function pickCdc() { return Math.round((G.cdcLo + Math.random() * (Math.max(G.cdcHi, G.cdcLo + 0.01) - G.cdcLo)) * 100) / 100; }
function paintGen() {
  const a = $('genCps'), b = $('genCdc');
  if (a) a.textContent = G.cps.toFixed(2);
  if (b) b.textContent = G.cdc.toFixed(2) + '%';
  const wrap = $('genRange');
  if (wrap) wrap.innerHTML = rangeBar(G.lo, G.hi, G.cps, GEN_SCALE);
  const cwrap = $('genCdcRange');
  if (cwrap) cwrap.innerHTML = rangeBar(G.cdcLo, G.cdcHi, G.cdc, CDC_SCALE);
}
function rollGen() {
  if (G.rolling) return;
  G.rolling = true;
  G.applied = false;
  renderPage(false);
  const old = { cps: G.cps, cdc: G.cdc };
  let count = 0;
  const iv = setInterval(() => {
    if (!G.rolling) { clearInterval(iv); return; }
    G.cps = pickCps(); G.cdc = pickCdc();
    paintGen();
    count++;
    if (count > 16) {
      clearInterval(iv);
      G.cps = pickCps(); G.cdc = pickCdc();
      G.history.unshift(old);
      if (G.history.length > 6) G.history.pop();
      G.rolling = false;
      renderAll();
    }
  }, 60);
}
function applyGen() {
  /* Keep the autoclicker inside its own limits. */
  M.cps = Math.min(St.limit, Math.max(1, Math.round(G.cps * 100) / 100));
  M.duty = G.cdc;
  syncClicker();
  G.applied = true;
  renderAll();
  setTimeout(() => { if (G.applied) { G.applied = false; if (M.tab === 'gen') renderPage(false); } }, 1100);
}

/* ActionRow (Tweaks) */
function runAction(id) {
  if (Act.busy[id]) return;
  Act.busy[id] = true;
  renderPage(false);
  const finish = (msg) => { Act.busy[id] = false; Act.done[id] = msg || 'Done'; renderPage(false); if (msg) toast(msg); };
  if (id === 'dns') {
    const p = clickApi('dns_test');
    if (p && p.then) p.then(r => finish(r && r.message ? r.message : (r && r.best ? r.best : 'DNS checked'))).catch(() => finish('Failed'));
    else finish('DNS checked');
  } else if (id === 'clean') {
    const p = clickApi('cleanup_temp');
    if (p && p.then) p.then(r => finish(r && r.message ? r.message : 'Cleaned')).catch(() => finish('Failed'));
    else finish('Cleaned');
  } else {
    setTimeout(() => finish('Done'), 600);
  }
}

/* Memory (Game Mode) */
function updateMemoryUI() {
  const set = (id, v) => { const e = $(id); if (e) e.textContent = v; };
  set('memUsed', (Mem.usedMB / 1024).toFixed(2) + ' GB');
  set('memAvail', (Mem.availMB / 1024).toFixed(2) + ' GB');
  set('memLoad', Mem.load + '%');
  set('memLastTrim', Mem.lastTrim || 'Never');
}
function updateTrimButton() {
  document.querySelectorAll('[data-trim]').forEach(b => {
    b.disabled = !!Act.busy.ram;
    b.innerHTML = Act.busy.ram ? '<span class="spinner"></span>Working…' : 'Free RAM';
  });
}
function refreshMemory() {
  const p = clickApi('get_memory');
  if (p && typeof p.then === 'function') {
    p.then(r => {
      if (r) {
        Mem.totalMB = r.totalMB || Mem.totalMB;
        Mem.usedMB = r.usedMB || 0;
        Mem.availMB = r.availMB || 0;
        Mem.load = r.load || 0;
        updateMemoryUI();
      }
    });
  } else {
    // browser fallback
    Mem.usedMB = Math.round(Mem.totalMB * (0.4 + Math.random() * 0.2));
    Mem.availMB = Mem.totalMB - Mem.usedMB;
    Mem.load = Math.round(Mem.usedMB / Mem.totalMB * 100);
    updateMemoryUI();
  }
}
function trimRam() {
  if (Act.busy.ram) return;
  Act.busy.ram = true;
  updateTrimButton();
  const p = clickApi('trim_ram');
  const finish = (r) => {
    Act.busy.ram = false;
    if (r) {
      Mem.availMB = r.availMB || Mem.availMB;
      Mem.usedMB = Math.max(0, Mem.totalMB - Mem.availMB);
      Mem.load = Mem.totalMB ? Math.round(Mem.usedMB / Mem.totalMB * 100) : Mem.load;
      Mem.lastTrim = (r.freedMB || 0) + ' MB';
      Mem.lastTrimFreed = r.freedMB || 0;
      Act.done.ram = `Freed ${r.freedMB || 0} MB`;
      const impact = $('gameModeImpact');
      if (impact) impact.textContent = `Trimmed ${r.trimmed || 0} processes · freed ${r.freedMB || 0} MB · available RAM ${((r.availMB || 0) / 1024).toFixed(2)} GB`;
    } else {
      Mem.lastTrim = new Date().toLocaleTimeString();
      Act.done.ram = 'Freed';
    }
    refreshMemory();
    updateTrimButton();
  };
  if (p && typeof p.then === 'function') p.then(finish).catch(() => finish(null));
  else setTimeout(() => finish(null), 900);
}

/* Music */
function playPauseMusic() {
  if (Mu.playing) Mu.offset += (Date.now() - Mu.start) / 1000;
  else Mu.start = Date.now();
  Mu.playing = !Mu.playing;
  renderAll();
}
function selectMusic(i) { Mu.track = i; Mu.offset = 0; Mu.start = Date.now(); renderAll(); }
function musicGo(d) { selectMusic((Mu.track + d + tracks.length) % tracks.length); }
function musicAction(el) {
  const a = el.dataset.music;
  if (a === 'play') playPauseMusic();
  else if (a === 'prev') musicGo(-1);
  else if (a === 'next') musicGo(1);
  else if (a === 'shuffle') { Mu.shuffle = !Mu.shuffle; renderPage(false); }
  else if (a === 'loop') { Mu.loop = !Mu.loop; renderPage(false); }
  else if (a === 'queue') selectMusic(+el.dataset.idx);
}

/* Settings */
function checkUpdates() {
  if (St.checking) return;
  St.checking = true;
  renderPage(false);
  setTimeout(() => { St.checking = false; St.checked = true; renderPage(false); }, 1200);
}

/* Poll memory while on Tweaks page */
setInterval(() => { if (M.tab === 'performance') refreshMemory(); }, 5000);
setInterval(() => { if (M.tab === 'performance') refreshRobloxStatus(); }, 3000);

/* ============================== Events ============================== */
const CLICKABLE = '[data-permission],[data-tab],[data-go],[data-win],[data-status],[data-toggle-run],[data-opt],[data-switch],[data-bind],[data-macrosel],[data-endproc],[data-action],[data-hist],[data-music],[data-feature],[data-prof-new],[data-prof-export],[data-prof-import],[data-prof-apply],[data-prof-delete],[data-reset],[data-check],[data-gen],[data-macquick],[data-trim],[data-socdadd],[data-socdcapture],[data-socdremove],[data-fflags],[data-openrbx],[data-choosebg],[data-backup],[data-opendata],[data-trkrestore],[data-launch]';

document.addEventListener('click', e => {
  const el = e.target.closest(CLICKABLE);
  if (!el) return;
  const d = el.dataset;

  if (d.tab !== undefined) { go(d.tab); return; }
  if (d.go !== undefined) { go(d.go); return; }
  if (d.status !== undefined) { toggleRun(); return; }
  if (d.toggleRun !== undefined) { toggleRun(); return; }

  if (d.win !== undefined) {
    if (d.win === 'close') winCall('close');
    else winCall('minimize');
    return;
  }
  if (d.opt !== undefined) {
    const key = d.opt, idx = +d.idx;
    toggleOpt(key, idx);
    /* Option pills and the mouse diagram share data-opt="button": keep every pill group on the page in sync. */
    document.querySelectorAll('.pills').forEach(g => {
      const opts = g.querySelectorAll(`[data-opt="${key}"]`);
      if (!opts.length) return;
      opts.forEach(b => b.classList.toggle('active', +b.dataset.idx === idx));
      const act = g.querySelector(`[data-opt="${key}"][data-idx="${idx}"]`);
      if (act) slidePills(g, act);
    });
    afterOpt(key);
    return;
  }
  if (d.switch !== undefined) {
    const key = d.switch;
    if (key === 'run') { toggleRun(); return; }
    toggleSwitch(key);
    el.classList.toggle('on', currentSwitch(key));
    el.setAttribute('aria-pressed', currentSwitch(key));
    afterSwitch(key);
    return;
  }
  if (d.bind !== undefined) {
    const w = d.bind;
    recKeys = []; recHeld.clear();
    if (w === 'bind') { M.recordingPanic = false; M.recording = !M.recording; clickApi('set_rebinding', M.recording || M.recordingPanic); }
    else if (w === 'panic') { M.recording = false; M.recordingPanic = !M.recordingPanic; clickApi('set_rebinding', M.recording || M.recordingPanic); }
    else if (w === 'macro') {
      if (Mac.recording === Mac.sel) {
        Mac.recording = null;
        recKeys = [];
        recHeld.clear();
        clickApi('set_rebinding', false);
      } else {
        Mac.recording = Mac.sel;
        recKeys = [];
        recHeld.clear();
        clickApi('set_rebinding', true);
      }
    }
    renderAll();
    return;
  }
  if (d.macrosel !== undefined) {
    if (Mac.sel !== +d.macrosel) { Mac.sel = +d.macrosel; renderAll(); }
    return;
  }
  if (d.macquick !== undefined) {
    const i = +d.macquick;
    Mac.on[i] = !Mac.on[i];
    el.classList.toggle('on', Mac.on[i]);
    syncLive();
    syncMacros();
    return;
  }
  if (d.feature !== undefined) {
    Home.open = Home.open === d.feature ? null : d.feature;
    renderPage(false);
    return;
  }
  if (d.gen !== undefined) {
    if (d.gen === 'roll') rollGen();
    else applyGen();
    return;
  }
  if (d.hist !== undefined) {
    const h = G.history[+d.hist];
    if (h) { G.cps = h.cps; G.cdc = h.cdc; G.applied = false; renderPage(false); }
    return;
  }
  if (d.endproc !== undefined) {
    const idx = +d.endproc;
    const pr = P.procs[idx];
    if (pr && pr.pid) {
      const p = clickApi('process_action', pr.pid, 'kill');
      if (p && p.then) p.then(r => { if (r && r.message) toast(r.message); setTimeout(refreshProcesses, 400); });
    } else {
      P.procs.splice(idx, 1); renderPage(false);
    }
    return;
  }
  if (d.action !== undefined) { runAction(d.action); return; }
  if (d.fflags !== undefined) { requestFflags(); return; }
  if (d.openrbx !== undefined) { openRbxSettings(); return; }
  if (d.trim !== undefined) { trimRam(); return; }
  if (d.socdadd !== undefined) {
    if (V.socdCustomPairs.length < 12) { V.socdCustomPairs.push(['', '']); renderPage(false); saveSocdSettings(); }
    return;
  }
  if (d.socdremove !== undefined) {
    V.socdCustomPairs.splice(+d.socdremove, 1); V.socdCapturing = null; renderPage(false); saveSocdSettings();
    return;
  }
  if (d.socdcapture !== undefined) {
    const parts = String(d.socdcapture).split(',');
    V.socdCapturing = { index: +parts[0], side: +parts[1] };
    renderPage(false);
    return;
  }
  if (d.music !== undefined) { musicAction(el); return; }
  if (d.profNew !== undefined) {
    const name = ($('profName') && $('profName').value) || St.newName || '';
    const p = clickApi('profile_save', name);
    if (p && p.then) p.then(r => {
      if (r && r.ok) { St.newName = ''; loadConfig(); if (r.message) toast(r.message); }
      else if (r && r.message) toast(r.message);
      renderPage(false);
    });
    return;
  }
  if (d.profExport !== undefined) {
    const p = clickApi('export_config');
    if (p && p.then) p.then(r => {
      if (r && r.ok) toast(r.message || ('Exported to ' + r.path));
      else if (r && !r.cancelled && r.message) toast(r.message);
    });
    return;
  }
  if (d.profImport !== undefined) {
    const p = clickApi('import_config');
    if (p && p.then) p.then(r => {
      if (r && r.ok) { loadConfig(); toast(r.message || 'Settings imported.'); }
      else if (r && !r.cancelled && r.message) toast(r.message);
    });
    return;
  }
  if (d.profApply !== undefined) {
    const names = St.profileNames.length ? St.profileNames : [];
    const name = names[+d.profApply];
    if (!name) return;
    const p = clickApi('profile_apply', name);
    if (p && p.then) p.then(r => {
      if (r && r.ok) { loadConfig(); toast(r.message || ('Applied ' + name)); }
      else if (r && r.message) toast(r.message);
    });
    return;
  }
  if (d.profDelete !== undefined) {
    const names = St.profileNames.length ? St.profileNames : [];
    const name = names[+d.profDelete];
    if (!name) return;
    const p = clickApi('profile_delete', name);
    if (p && p.then) p.then(r => { loadConfig(); if (r && r.message) toast(r.message); });
    return;
  }
  if (d.reset !== undefined) {
    if (!St.confirmReset) { St.confirmReset = true; renderPage(false); return; }
    St.confirmReset = false;
    const p = clickApi('reset_config');
    if (p && p.then) p.then(r => {
      if (r && r.ok) { St.newName = ''; loadConfig(); toast(r.message || 'Settings reset.'); }
      else if (r && r.message) toast(r.message);
    });
    return;
  }
  if (d.check !== undefined) { /* removed fake check */ return; }
  if (d.choosebg !== undefined) {
    const p = clickApi('pick_background');
    if (p && p.then) p.then(r => {
      if (r && r.ok) { St.bg = 2; St.bgStamp = Date.now(); loadConfig(); toast(r.message || 'Background set.'); }
      else if (r && !r.cancelled && r.message) toast(r.message);
    });
    return;
  }
  if (d.backup !== undefined) {
    const p = clickApi('export_config');
    if (p && p.then) p.then(r => {
      if (r && r.ok) toast(r.message || ('Backed up to ' + r.path));
      else if (r && !r.cancelled && r.message) toast(r.message);
    });
    return;
  }
  if (d.opendata !== undefined) { clickApi('open_app_data_folder'); return; }
  if (d.trkrestore !== undefined) {
    const p = clickApi('tracking_restore');
    if (p && p.then) p.then(r => { if (r && r.ok) { loadConfig(); toast('Restored'); } });
    return;
  }
  if (d.permission !== undefined) { permissionCall('permission_request'); return; }
  if (d.launch !== undefined) {
    clickApi('launch_game', 'uri', 'roblox://');
    return;
  }
});

/* Window controls: pywebview Api if present, browser fallback otherwise. */
function winCall(kind) {
  if (window.pywebview && window.pywebview.api) {
    const fn = window.pywebview.api[kind];
    if (fn) { fn(); return; }
  }
  if (kind === 'close') window.close();
}

/* Autoclicker backend: click settings and state go to the app through the bridge. */
function clickApi(name, ...args) {
  const api = window.pywebview && window.pywebview.api;
  if (api && api[name]) {
    try { return api[name](...args); } catch (_) { return null; }
  }
  return null;
}
function syncSocd() {
  const p = clickApi('socd_settings');
  if (p && typeof p.then === 'function') {
    p.then(sc => {
      if (!sc) return;
      V.socd = !!(sc.enabled || sc.active);
      V.socdMode = sc.horizontal_rule === 'first' ? 1 : 0;
      V.socdCustomPairs = Array.isArray(sc.custom_pairs) ? sc.custom_pairs.map(pp => [String(pp[0] || ''), String(pp[1] || '')]) : [];
      renderPage(false);
    });
  }
}
function syncClicker() {
  clickApi('configure', {
    cps: M.cps, duty: M.duty, accuracyMode: M.accuracyMode,
    mode: M.mode === 0 ? 'toggle' : 'hold',
    button: ['left', 'right', 'middle'][M.button],
    vks: M.vks, panicVks: M.panicVks,
  });
}
function syncMacros() {
  const names = ['davey', 'taliyah', 'lumen'];
  for (let i = 0; i < 3; i++) {
    clickApi('macros_set', names[i], Mac.keys[i], Mac.modes[i] === 0 ? 'toggle' : 'hold', Mac.on[i]);
  }
}
function trackingSet() {
  clickApi('tracking_set', { enabled: true, sens: V.sens, dpi: V.dpi, raw: V.raw, accel: V.accel, smooth: V.smooth, undo_on_close: true });
}
let SKY_BASE = '#060607';
function applyLook() {
  const themes = ['dark', 'darker', 'oled'];
  const fonts = ['satoshi', 'system', 'mono'];
  document.documentElement.setAttribute('data-theme', themes[St.theme] || 'dark');
  document.documentElement.setAttribute('data-font', fonts[St.font] || 'satoshi');
  SKY_BASE = (getComputedStyle(document.documentElement).getPropertyValue('--bg') || '').trim() || '#060607';
  if (!St.bgStamp) St.bgStamp = Date.now();
  const bg = document.getElementById('bgImage');
  if (bg) {
    if (St.bg === 2) {
      bg.style.display = 'block';
      /* Relative path resolves through the page's custom protocol on Windows. */
      bg.style.backgroundImage = `url("/bg?v=${St.bgStamp}")`;
    } else {
      bg.style.display = 'none';
      bg.style.backgroundImage = '';
    }
  }
  applyCompact();
}
function uiConfig() {
  return { theme: St.theme, font: St.font, bg: St.bg, compact: !!St.compact, minimal: !!St.minimal, max_cps: St.limit, profile: St.profile };
}
function applyConfig(cfg) {
  if (!cfg || typeof cfg !== 'object') return;
  const ac = cfg.autoclicker || {};
  if (ac.cps != null) M.cps = +ac.cps;
  if (ac.duty_cycle != null) M.duty = +ac.duty_cycle;
  else if (ac.duty != null) M.duty = +ac.duty;
  const acc = ac.accuracy_mode || ac.accuracyMode;
  if (acc) M.accuracyMode = acc;
  const trig = ac.trigger_mode || ac.mode;
  if (trig) M.mode = trig === 'hold' ? 1 : 0;
  if (ac.button) { const i = ['left','right','middle'].indexOf(ac.button); if (i >= 0) M.button = i; }
  if (Array.isArray(ac.keybind_vks)) M.vks = ac.keybind_vks;
  if (Array.isArray(ac.panic_vks)) M.panicVks = ac.panic_vks;
  const ui = cfg.ui || {};
  if (ui.theme != null) St.theme = +ui.theme;
  if (ui.font != null) St.font = +ui.font;
  if (ui.bg != null) St.bg = +ui.bg;
  if (ui.compact != null) St.compact = !!ui.compact;
  if (ui.minimal != null) St.minimal = !!ui.minimal;
  if (ui.max_cps != null) St.limit = +ui.max_cps;
  else if (ac.limit != null) St.limit = +ac.limit;
  if (ui.profile != null) St.profile = +ui.profile;
  St.bgImage = ui.bg_image || '';
  const su = cfg.startup || {};
  if (su.launch_at_login != null) St.login = !!su.launch_at_login;
  else if (ui.login != null) St.login = !!ui.login;
  if (su.start_hidden != null) St.hidden = !!su.start_hidden;
  else if (ui.hidden != null) St.hidden = !!ui.hidden;
  if (ui.auto != null) St.auto = !!ui.auto;
  const tw = cfg.tweaks || {};
  if (tw.game_mode != null) P.gameMode = !!tw.game_mode;
  if (tw.priority != null) P.priority = !!tw.priority;
  const tg = tw.toggles || {};
  for (const key in TWEAK_TOGGLES) {
    if (typeof tg[TWEAK_TOGGLES[key]] === 'boolean') P[key] = tg[TWEAK_TOGGLES[key]];
  }
  const ff = tw.fflags || {};
  if (ff.cap != null) P.cap = ff.cap;
  if (ff.low_gfx != null) P.lowGfx = !!ff.low_gfx;
  const mv = cfg.movement || {};
  const socd = mv.socd || {};
  if (socd.enabled != null) V.socd = socd.enabled;
  if (socd.horizontal_rule) V.socdMode = socd.horizontal_rule === 'first' ? 1 : 0;
  if (Array.isArray(socd.custom_pairs)) V.socdCustomPairs = socd.custom_pairs;
  const trk = mv.tracking || {};
  if (trk.sens != null) V.sens = trk.sens;
  if (trk.dpi != null) V.dpi = trk.dpi;
  if (trk.raw != null) V.raw = trk.raw;
  if (trk.accel != null) V.accel = trk.accel;
  if (trk.smooth != null) V.smooth = trk.smooth;
  const mc = cfg.macros || {};
  if (mc.davey_hotkey) Mac.keys[0] = prettyKey(mc.davey_hotkey);
  if (mc.davey_mode) Mac.modes[0] = mc.davey_mode === 'hold' ? 1 : 0;
  if (mc.davey_enabled != null) Mac.on[0] = mc.davey_enabled;
  if (mc.taliyah_hotkey) Mac.keys[1] = prettyKey(mc.taliyah_hotkey);
  if (mc.taliyah_mode) Mac.modes[1] = mc.taliyah_mode === 'hold' ? 1 : 0;
  if (mc.taliyah_enabled != null) Mac.on[1] = mc.taliyah_enabled;
  if (mc.lumen_hotkey) Mac.keys[2] = prettyKey(mc.lumen_hotkey);
  if (mc.lumen_mode) Mac.modes[2] = mc.lumen_mode === 'hold' ? 1 : 0;
  if (mc.lumen_enabled != null) Mac.on[2] = mc.lumen_enabled;
  const profs = cfg.profiles;
  if (profs && Array.isArray(profs.list)) St.profileNames = profs.list.map(p => p && p.name).filter(Boolean);
  else if (Array.isArray(profs)) St.profileNames = profs.map(p => (p && p.name) || p).filter(Boolean);
  if (St.profile >= St.profileNames.length) St.profile = 0;
  applyLook();
  if (!tabAllowed(M.tab)) M.tab = 'clicker';
  syncClicker();
}
let _saveTimer = null;
function saveConfig() {
  clearTimeout(_saveTimer);
  const patch = {
    autoclicker: {
      cps: M.cps,
      duty_cycle: M.duty,
      trigger_mode: M.mode === 0 ? 'toggle' : 'hold',
      accuracy_mode: M.accuracyMode,
      button: ['left','right','middle'][M.button],
      keybind_vks: M.vks,
      panic_vks: M.panicVks,
    },
    ui: uiConfig(),
    startup: { launch_at_login: St.login, start_hidden: St.hidden },
    tweaks: { game_mode: P.gameMode, priority: P.priority, fflags: { cap: P.cap, low_gfx: P.lowGfx } },
    movement: {
      socd: { enabled: V.socd, horizontal_rule: V.socdMode === 1 ? 'first' : 'last', vertical_rule: 'last', custom_pairs: V.socdCustomPairs },
      tracking: { sens: V.sens, dpi: V.dpi, raw: V.raw, accel: V.accel, smooth: V.smooth, undo_on_close: true },
    },
    macros: {
      davey_hotkey: Mac.keys[0], davey_mode: Mac.modes[0] === 0 ? 'toggle' : 'hold', davey_enabled: Mac.on[0],
      taliyah_hotkey: Mac.keys[1], taliyah_mode: Mac.modes[1] === 0 ? 'toggle' : 'hold', taliyah_enabled: Mac.on[1],
      lumen_hotkey: Mac.keys[2], lumen_mode: Mac.modes[2] === 0 ? 'toggle' : 'hold', lumen_enabled: Mac.on[2],
    },
  };
  /* Sent at once; Rust coalesces the disk writes for 400 ms. */
  return clickApi('save_config', patch);
}
async function loadConfig() {
  const r = await clickApi('get_config');
  if (r && r.config) {
    applyConfig(r.config);
    if (r.labels) {
      if (r.labels.bind) M.bind = r.labels.bind;
      if (r.labels.panic) M.panic = r.labels.panic;
    }
    if (r.version) St.version = r.version;
    renderAll();
  }
  refreshProcesses();
  syncMacros();
}
function refreshProcesses() {
  const p = clickApi('list_processes');
  if (p && p.then) p.then(r => {
    if (r && Array.isArray(r.items)) {
      P.procs = r.items.map(it => ({ name: it.name, mb: Math.round(it.mb || 0), pid: it.pid, locked: !!it.protected, game: /roblox/i.test(it.name) }));
      if (M.tab === 'performance') renderPage(false);
    }
  });
}
/* Virtual-key code of a key event, so the backend can poll it globally. */
function vkOf(e) {
  const c = e.code || '';
  if (/^Key[A-Z]$/.test(c)) return c.charCodeAt(3);
  if (/^Digit\d$/.test(c)) return 0x30 + Number(c[5]);
  if (/^F([1-9]|1[0-2])$/.test(c)) return 0x70 + Number(c.slice(1)) - 1;
  const map = {
    Space: 0x20, Tab: 0x09, Enter: 0x0D, Escape: 0x1B, Backspace: 0x08,
    MetaLeft: 0x5B, MetaRight: 0x5B,
    ShiftLeft: 0x10, ShiftRight: 0x10, ControlLeft: 0x11, ControlRight: 0x11, AltLeft: 0x12, AltRight: 0x12,
    ArrowLeft: 0x25, ArrowUp: 0x26, ArrowRight: 0x27, ArrowDown: 0x28,
    Insert: 0x2D, Delete: 0x2E, Home: 0x24, End: 0x23, PageUp: 0x21, PageDown: 0x22,
    Minus: 0xBD, Equal: 0xBB, BracketLeft: 0xDB, BracketRight: 0xDD, Backslash: 0xDC,
    Semicolon: 0xBA, Quote: 0xDE, Comma: 0xBC, Period: 0xBE, Slash: 0xBF, Backquote: 0xC0,
  };
  return map[c] || (e.keyCode || 0);
}

/* Key names (Model.keyName) */
function keyName(e) {
  if (/^F([1-9]|1[0-2])$/.test(e.key)) return e.key;
  if (e.code === 'Space' || e.key === ' ') return 'Space';
  if (e.key === 'Tab') return 'Tab';
  if (e.key && e.key.length === 1) return e.key.toUpperCase();
  return e.key || '?';
}

/* ---- Keybind recording: chords (for example Ctrl + F6) ---- */
let recKeys = []; /* { vk, label } held during a recording */
const recHeld = new Set();
function vkLabel(e) {
  const vk = vkOf(e);
  if (vk === 0x10) return 'Shift';
  if (vk === 0x11) return 'Ctrl';
  if (vk === 0x12) return 'Alt';
  if (vk === 0x5B) return 'Cmd';
  /* Option turns letters into symbols on a Mac, so name the key and not the character. */
  if (IS_MAC && /^(Key|Digit)/.test(e.code || '')) return e.code.slice(-1);
  return keyName(e);
}
function paintRecPill() {
  const el = document.querySelector('.bindPill.recording');
  if (el) el.textContent = recKeys.length ? recKeys.map(k => k.label).join(' + ') : 'Press a key';
}
function commitMacroRecord() {
  const sel = Mac.recording;
  const keys = recKeys.slice();
  const label = keys.map(k => k.label).join(' + ');
  Mac.keys[sel] = label;
  Mac.recording = null;
  recKeys = [];
  recHeld.clear();
  clickApi('set_rebinding', false);
  syncMacros();
  renderAll();
  saveConfig();
}
function endRecording(cancel) {
  if (!M.recording && !M.recordingPanic) return;
  const keys = cancel ? [] : recKeys.slice();
  if (keys.length) {
    const vks = keys.map(k => k.vk);
    const label = keys.map(k => k.label).join(' + ');
    if (M.recording) { M.vks = vks; M.bind = label; }
    else { M.panicVks = vks; M.panic = label; }
  }
  M.recording = false;
  M.recordingPanic = false;
  recKeys = [];
  recHeld.clear();
  syncClicker();
  saveConfig();
  renderAll();
  /* Keep the backend deaf for a moment so the released chord cannot fire at once. */
  setTimeout(() => clickApi('set_rebinding', false), 180);
}
/* Keys currently held, for the browser fallback hotkeys. */
const heldVks = new Set();
document.addEventListener('keydown', e => {
  if (e.key === 'Escape') { const m = $('rbxModal'); if (m && m.classList.contains('show')) { e.preventDefault(); hideRbxModal(); return; } }
  if (V.socdCapturing) {
    if (e.key === 'Escape') { e.preventDefault(); V.socdCapturing = null; renderPage(false); return; }
    if (e.key === 'Meta' || e.key === 'OS') return;
    e.preventDefault(); e.stopPropagation();
    const codeMap = {ShiftLeft:'left shift',ShiftRight:'right shift',ControlLeft:'left ctrl',ControlRight:'right ctrl',AltLeft:'left alt',AltRight:'right alt'};
    let val = (e.key === ' ' ? 'space' : e.key.toLowerCase());
    const normalized = codeMap[e.code] || ({space:'space',left:'left',right:'right',up:'up',down:'down',ctrl:'left ctrl',shift:'left shift',alt:'left alt'}[val] || val);
    const reserved = ['a','d','w','s'];
    const cap = V.socdCapturing;
    const other = V.socdCustomPairs[cap.index][1 - cap.side];
    const used = V.socdCustomPairs.some((p, i) => i !== cap.index && (p[0] === normalized || p[1] === normalized));
    if (!normalized || normalized.length > 20 || reserved.includes(normalized) || used || other === normalized) {
      // invalid; cancel capture without saving
      V.socdCapturing = null; renderPage(false); return;
    }
    V.socdCustomPairs[cap.index][cap.side] = normalized;
    V.socdCapturing = null;
    renderPage(false);
    saveSocdSettings();
    return;
  }
  if (M.recording || M.recordingPanic) {
    e.preventDefault();
    if (e.key === 'Escape') { endRecording(true); return; }
    if (e.repeat) return;
    const vk = vkOf(e);
    if (vk && !recKeys.some(k => k.vk === vk)) {
      recKeys.push({ vk, label: vkLabel(e) });
      recHeld.add(vk);
      paintRecPill();
    }
    return;
  }
  if (Mac.recording !== null) {
    e.preventDefault();
    if (e.key === 'Escape') {
      Mac.recording = null;
      recKeys = [];
      recHeld.clear();
      clickApi('set_rebinding', false);
      renderAll();
      return;
    }
    if (e.repeat) return;
    const vk = vkOf(e);
    if (vk && !recKeys.some(k => k.vk === vk)) {
      recKeys.push({ vk, label: vkLabel(e) });
      recHeld.add(vk);
      paintRecPill();
    }
    return;
  }
  if (e.key === 'Escape') return;
  if (M.tab === 'gen' && e.key === 'Enter') { e.preventDefault(); rollGen(); return; }
  heldVks.add(vkOf(e));
  /* With the backend running, hotkeys are polled globally (work while the game has focus), so the page must not toggle a second time. */
  if (window.pywebview && window.pywebview.api) return;
  const allDown = arr => arr.length > 0 && arr.every(v => heldVks.has(v));
  if (allDown(M.panicVks)) { if (M.running) { M.running = false; renderAll(); } return; }
  if (allDown(M.vks)) { M.running = !M.running; renderAll(); }
});
document.addEventListener('keyup', e => {
  heldVks.delete(vkOf(e));
  if (!(M.recording || M.recordingPanic || Mac.recording !== null)) return;
  if (e.key === 'Escape') return;
  if (!recKeys.length) return;
  e.preventDefault();
  if (Mac.recording !== null) {
    commitMacroRecord();
    return;
  }
  /* The chord is every key that was down together when the first one is released. */
  endRecording(false);
});

/* Mouse side buttons (Mouse 4 and Mouse 5) work as hotkeys too. */
function mouseSideVk(e) {
  if (e.button === 3) return 0x05;
  if (e.button === 4) return 0x06;
  return null;
}
function mouseSideLabel(vk) { return vk === 0x05 ? 'Mouse 4' : 'Mouse 5'; }
document.addEventListener('mousedown', e => {
  const vk = mouseSideVk(e);
  if (!vk) return;
  if (M.recording || M.recordingPanic || Mac.recording !== null) {
    e.preventDefault();
    e.stopPropagation();
    if (!recKeys.some(k => k.vk === vk)) {
      recKeys.push({ vk, label: mouseSideLabel(vk) });
      recHeld.add(vk);
      paintRecPill();
    }
    return;
  }
  if (V.socdCapturing) return;
  e.preventDefault();
  heldVks.add(vk);
  /* With the backend running, hotkeys are polled globally, so the page must not toggle a second time. */
  if (window.pywebview && window.pywebview.api) return;
  const allDown = arr => arr.length > 0 && arr.every(v => heldVks.has(v));
  if (allDown(M.panicVks)) { if (M.running) { M.running = false; renderAll(); } return; }
  if (allDown(M.vks)) { M.running = !M.running; renderAll(); }
});
document.addEventListener('mouseup', e => {
  const vk = mouseSideVk(e);
  if (!vk) return;
  heldVks.delete(vk);
  if (!(M.recording || M.recordingPanic || Mac.recording !== null)) return;
  if (!recKeys.length) return;
  e.preventDefault();
  if (Mac.recording !== null) { commitMacroRecord(); return; }
  endRecording(false);
});
document.addEventListener('auxclick', e => { if (mouseSideVk(e)) e.preventDefault(); });

/* ============================== StarSky (Components.swift) ============================== */
const STARS = (() => {
  const MASK = (1n << 64n) - 1n;
  let seed = 0x9E3779B97F4A7C15n;
  const rnd = () => {
    seed ^= (seed << 13n) & MASK;
    seed ^= seed >> 7n;
    seed ^= (seed << 17n) & MASK;
    seed &= MASK;
    return Number(seed % 100000n) / 100000;
  };
  const out = [];
  for (let i = 0; i < 420; i++) out.push({ x: rnd(), y: rnd(), r: 0.25 + rnd() * 0.5, a: 0.15 + rnd() * 0.45, speed: 0.6 + rnd() * 1.6, phase: rnd() * 6.28, layer: 0 });
  for (let i = 0; i < 120; i++) out.push({ x: rnd(), y: rnd(), r: 0.7 + rnd() * 0.7, a: 0.35 + rnd() * 0.45, speed: 0.5 + rnd() * 1.4, phase: rnd() * 6.28, layer: 1 });
  for (let i = 0; i < 30; i++) out.push({ x: rnd(), y: rnd(), r: 1.3 + rnd() * 0.9, a: 0.55 + rnd() * 0.4, speed: 0.4 + rnd(), phase: rnd() * 6.28, layer: 2 });
  for (let i = 0; i < 7; i++) out.push({ x: rnd(), y: rnd(), r: 2.2 + rnd() * 2.2, a: 0.8, speed: 0.3 + rnd() * 0.5, phase: rnd() * 6.28, layer: 3 });
  return out;
})();
let skyCtx = null, skyW = 0, skyH = 0;
const SKY_DRIFT = [2, 5, 9, 3];

function drawSky(t) {
  const c = R.sky;
  if (!c) return;
  if (!skyCtx) skyCtx = c.getContext('2d');
  const ctx = skyCtx, W = c.width, H = c.height;
  if (W !== skyW || H !== skyH) {
    skyW = W; skyH = H;
    for (let i = 0; i < STARS.length; i++) {
      const s = STARS[i];
      s.bx = s.x * W; s.by = s.y * H; s.r2 = s.r / 2;
      s.col = (i % 4 === 0) ? '#dce0f5' : '#ffffff';
    }
  }
  ctx.globalAlpha = 1;
  ctx.fillStyle = SKY_BASE;
  ctx.fillRect(0, 0, W, H);
  if (St.bg === 1 || St.bg === 2) { return; }
  const tt = t % 10000;
  let col = '';
  for (let i = 0; i < STARS.length; i++) {
    const s = STARS[i];
    const d = tt * SKY_DRIFT[s.layer];
    let x = (s.bx + d) % (W + 20);
    let y = (s.by + d * 0.35) % (H + 20);
    if (x < 0) x += W;
    if (y < 0) y += H;
    x -= 10; y -= 10;
    const tw = 0.55 + 0.45 * Math.sin(t * s.speed + s.phase);
    const alpha = s.a * (s.layer === 0 ? 0.6 + 0.4 * tw : tw);
    if (s.col !== col) { col = s.col; ctx.fillStyle = col; }
    ctx.globalAlpha = alpha < 0 ? 0 : alpha > 1 ? 1 : alpha;
    if (s.layer === 3) {
      const len = s.r * (2.6 + 1.6 * tw), w = Math.max(0.6, s.r * 0.16);
      ctx.beginPath();
      ctx.moveTo(x, y - len); ctx.lineTo(x + w, y - w); ctx.lineTo(x + len, y); ctx.lineTo(x + w, y + w);
      ctx.lineTo(x, y + len); ctx.lineTo(x - w, y + w); ctx.lineTo(x - len, y); ctx.lineTo(x - w, y - w);
      ctx.closePath();
      ctx.fill();
      ctx.beginPath();
      ctx.arc(x, y, 1.1, 0, Math.PI * 2);
      ctx.fillStyle = '#fff'; ctx.globalAlpha = 1; ctx.fill();
      col = '#fff';
    } else {
      ctx.beginPath();
      ctx.moveTo(x + s.r2, y);
      ctx.arc(x, y, s.r2, 0, Math.PI * 2);
      ctx.fill();
    }
  }
  ctx.globalAlpha = 1;
}

/* ============================== Animation loop (TimelineViews) ============================== */
let lastSky = -1000;
let lastLoop = 0;
let tickKey = '';
let snapKey = '';
let musicStamp = 0;

let ticksKey = '';
function updateTicks(t) {
  const bars = R.ticks;
  if (!bars || !bars.length) return;
  const k = M.running ? (Math.floor(t * M.cps) % 5) : -1;
  const key = k + '|' + M.running;
  if (key === ticksKey) return;
  ticksKey = key;
  bars.forEach((b, i) => {
    b.classList.toggle('active', i === k);
    b.classList.toggle('on', M.running);
  });
}

function updateLogos(t) {
  if (!R.logos) return;
  for (const lg of R.logos) {
    const size = lg.size;
    const a = Math.sin(t * 2 * Math.PI / 9) * 0.45;
    const bob = Math.sin(t * 2 * Math.PI / 6) * size * 0.04;
    lg.stack.style.transform = `translateY(${(-Math.abs(bob) * 2).toFixed(2)}px) rotateY(${a.toFixed(4)}rad)`;
    const sa = Math.sin(a);
    for (let i = 0; i < lg.layers.length; i++) {
      const k = lg.k[i];
      lg.layers[i].style.transform = `translate(${((6 - k) * size * 0.014 * sa).toFixed(2)}px, ${((6 - k) * size * 0.004).toFixed(2)}px)`;
    }
    lg.sh.style.transform = `scaleX(${(1 - Math.abs(bob) / size).toFixed(3)})`;
  }
}

function updateSnap(t) {
  if (!R.snap || !R.keyA) return;
  const step = Math.floor(t / 0.9) % 4;
  const key = step + '|' + V.socd + '|' + V.socdMode;
  if (key === snapKey) return;
  snapKey = key;
  const aHeld = step !== 2, dHeld = step === 1 || step === 2;
  const both = aHeld && dHeld;
  const aWins = !V.socd ? (aHeld && !dHeld) : (both ? V.socdMode === 1 : aHeld);
  const dWins = !V.socd ? (dHeld && !aHeld) : (both ? V.socdMode === 0 : dHeld);
  R.keyA.classList.toggle('held', aHeld);
  R.keyA.classList.toggle('wins', aWins);
  R.keyD.classList.toggle('held', dHeld);
  R.keyD.classList.toggle('wins', dWins);
  const arrowName = aWins ? 'arrowLeft' : dWins ? 'arrowRight' : 'pause';
  const arrowKey = arrowName + (aWins || dWins);
  if (R.snapArrow.dataset.k !== arrowKey) {
    R.snapArrow.dataset.k = arrowKey;
    R.snapArrow.innerHTML = icon(arrowName, 18, 2.2);
    R.snapArrow.classList.toggle('active', aWins || dWins);
  }
  const label = both ? (V.socd ? 'both held' : 'both held · stuck') : aWins ? 'moving left' : dWins ? 'moving right' : 'still';
  if (R.snapLabel.textContent !== label) R.snapLabel.textContent = label;
}

function drawWave(t) {
  const c = R.wave;
  if (!c) return;
  if (!c._ctx) c._ctx = c.getContext('2d');
  /* Idle preview does not change: draw it once, not every frame. */
  const idleKey = M.running ? null : `${M.cps}|${M.duty}|${M.accuracy}`;
  if (idleKey !== null && c._idleKey === idleKey) return;
  c._idleKey = idleKey;
  const ctx = c._ctx, w = c.width, h = c.height;
  ctx.clearRect(0, 0, w, h);
  for (let i = 1; i < 10; i++) {
    ctx.fillStyle = 'rgba(27,27,30,0.7)';
    ctx.fillRect(w * i / 10, 0, 1, h);
  }
  const tt = M.running ? t : 0;
  const lo = h - 10, hi = 12;
  const iv = 1 / M.cps, spread = (100 - M.accuracy) / 100 * 0.45;
  const xn = v => (v - (tt - 1)) * w;
  const wave = new Path2D(), fill = new Path2D();
  wave.moveTo(0, lo);
  const k0 = Math.floor((tt - 1) * M.cps) - 1, k1 = Math.ceil(tt * M.cps) + 1;
  for (let k = k0; k <= k1; k++) {
    const st = k * iv + (noise(k) - 0.5) * spread * iv;
    const en = st + iv * M.duty / 100;
    const xs = xn(st), xe = xn(en);
    if (xe < 0 || xs > w) continue;
    wave.lineTo(xs, lo); wave.lineTo(xs, hi); wave.lineTo(xe, hi); wave.lineTo(xe, lo);
    fill.rect(xs, hi, xe - xs, lo - hi);
  }
  wave.lineTo(w, lo);
  const grad = ctx.createLinearGradient(0, hi, 0, lo);
  grad.addColorStop(0, M.running ? 'rgba(255,255,255,0.16)' : 'rgba(255,255,255,0.08)');
  grad.addColorStop(1, 'rgba(255,255,255,0.01)');
  ctx.fillStyle = grad;
  ctx.fill(fill);
  ctx.strokeStyle = M.running ? '#f5f5f6' : '#8e8e94';
  ctx.lineWidth = 1.5;
  ctx.lineJoin = 'round';
  ctx.stroke(wave);
}

function updatePower(t) {
  if (!R.powerRing) return;
  if (!M.running) {
    if (R.powerRing._idle) return;
    R.powerRing._idle = true;
    R.powerRing.style.borderColor = 'rgba(255,255,255,0)';
    R.powerCircle.style.boxShadow = 'none';
    return;
  }
  R.powerRing._idle = false;
  const p = 0.5 + 0.5 * Math.sin(t * 3);
  R.powerRing.style.borderColor = `rgba(255,255,255,${(0.08 + 0.12 * p).toFixed(3)})`;
  R.powerCircle.style.boxShadow = `0 0 18px rgba(255,255,255,${(0.25 + 0.2 * p).toFixed(3)})`;
}

function updateRecording(t) {
  if (!R.pile || !R.pile.length) return;
  const b = 0.5 + 0.5 * Math.sin(t * 5);
  R.pile.forEach(el => { el.style.borderColor = `rgba(242,163,58,${(0.35 + 0.65 * b).toFixed(3)})`; });
}

function updateMusic() {
  if (!R.musicFill) return;
  const tr = tracks[Mu.track], len = tr.len;
  const pos = Math.min(len, Mu.offset + (Mu.playing ? (Date.now() - Mu.start) / 1000 : 0));
  R.musicFill.style.width = (pos / len * 100).toFixed(2) + '%';
  if (R.musicPos) R.musicPos.textContent = mmss(pos);
}

function updateTimers(t) {
  if (!R.timers || !R.timers.length) return;
  for (const el of R.timers) {
    const cycle = el.dataset.timer === 'diamond' ? 120 : 240;
    const txt = mmss(cycle - (t % cycle));
    if (el._txt !== txt) { el._txt = txt; el.textContent = txt; }
  }
}

let backendStamp = 0;
function pollBackend(now) {
  if (now - backendStamp < 120) return;
  backendStamp = now;
  const p = clickApi('get_stats');
  if (!p || !p.then) return;
  p.then(s => {
    if (!s || typeof s.active !== 'boolean') return;
    liveCps = (s.active && typeof s.cps === 'number') ? s.cps : 0;
    if (s.active !== M.running) {
      M.running = s.active;
      const keep = $('scrollArea') ? $('scrollArea').scrollTop : 0;
      renderAll();
      if ($('scrollArea')) $('scrollArea').scrollTop = keep;
    } else {
      const st = $('statusText');
      if (st) st.textContent = statusLabel();
    }
  }).catch(() => {});
}

function frame(now) {
  const t = now / 1000;
  pollBackend(now);
  /* Sky: 25 fps is plenty for slow stars and leaves main-thread room for transitions. */
  if (R.sky && now - lastSky > 40) { drawSky(t); lastSky = now; }
  updateTicks(t);
  updateLogos(t);
  updateSnap(t);
  drawWave(t);
  updatePower(t);
  updateRecording(t);
  updateTimers(t);
  if (now - musicStamp > 120) { updateMusic(); musicStamp = now; }
  const dt = lastLoop ? Math.min(0.033, (now - lastLoop) / 1000) : 0.016;
  lastLoop = now;
  if (pillAnim.size) stepPills(dt);
  requestAnimationFrame(frame);
}

/* ============================== Init ============================== */
/* Custom UI: scale the fixed 980x680 layout to fit the window (small screens, display scaling). */
function fitScale() {
  const app = document.querySelector('.app');
  const w = window.innerWidth;
  /* Custom UI: 1:1 at normal sizes; only tiny windows shrink the layout so the 760 px column still fits. */
  if (w >= 860) { app.style.transform = ''; return; }
  app.style.transform = `scale(${w / 860})`;
}
/* Custom UI: compact dock = icon-only dock. */
function applyCompact() {
  const app = document.querySelector('.app');
  if (app) app.classList.toggle('compactDock', !!St.compact);
}
/* Minimal mode: only the Autoclicker and Settings tabs stay visible. */
function tabAllowed(id) { return !St.minimal || id === 'clicker' || id === 'settings'; }
function prettyKey(key) {
  return String(key || '').split('+').map(part => {
    const raw = part.trim();
    const t = raw.toLowerCase().replace(/\s+/g, '');
    if (t === 'mouse4' || t === 'xbutton1' || t === 'xb1' || t === 'mousebutton4') return 'Mouse 4';
    if (t === 'mouse5' || t === 'xbutton2' || t === 'xb2' || t === 'mousebutton5') return 'Mouse 5';
    return raw.length === 1 ? raw.toUpperCase() : raw;
  }).join(' + ');
}
/* Typing animation shared by the editable value pills. */
const sliderPrev = {};
function typedCharsHtml(prev, value, placeholder) {
  const append = prev != null && value.startsWith(prev) && value.length >= prev.length;
  let html = '';
  for (let i = 0; i < value.length; i++) {
    const ch = value[i] === ' ' ? '&nbsp;' : escProfileChar(value[i]);
    const isNew = append && i >= prev.length;
    const delay = isNew ? (i - prev.length) * 0.035 : 0;
    html += `<span class="profileChar${isNew ? ' isNew' : ''}" style="animation-delay:${delay.toFixed(3)}s">${ch}</span>`;
  }
  if (!value) html = `<span class="profilePlaceholder">${placeholder}</span>`;
  return html;
}
/* Custom UI: animated profile name input. */
let profLastValue = '';
function escProfileChar(c) { return c === '&' ? '&amp;' : c === '<' ? '&lt;' : c === '>' ? '&gt;' : c; }
function renderProfileInput(value, animateNew) {
  const display = $('profNameDisplay');
  if (!display) return;
  const old = profLastValue;
  const append = animateNew && value.startsWith(old) && value.length >= old.length;
  let html = '';
  for (let i = 0; i < value.length; i++) {
    const ch = value[i] === ' ' ? '&nbsp;' : escProfileChar(value[i]);
    const isNew = append && i >= old.length;
    const delay = isNew ? (i - old.length) * 0.035 : 0;
    html += `<span class="profileChar${isNew ? ' isNew' : ''}" style="animation-delay:${delay.toFixed(3)}s">${ch}</span>`;
  }
  if (!value) html = `<span class="profilePlaceholder">Profile name</span>`;
  display.innerHTML = html;
  profLastValue = value;
}
function wireProfileInput() {
  const box = $('profNameBox');
  const inp = $('profName');
  const display = $('profNameDisplay');
  if (!box || !inp || !display) return;
  if (box.dataset.wired) return;
  box.dataset.wired = '1';
  profLastValue = St.newName || '';
  renderProfileInput(inp.value || '', false);
  inp.addEventListener('input', () => {
    St.newName = inp.value;
    renderProfileInput(inp.value, true);
  });
  inp.addEventListener('focus', () => box.classList.add('focused'));
  inp.addEventListener('blur', () => box.classList.remove('focused'));
}
/* Custom UI: name tooltip above a hovered dock tab. */
function wireDockTips() {
  const dock = $('dock'), tip = $('dockTip');
  if (!dock || !tip) return;
  const hide = () => tip.classList.remove('show');
  dock.addEventListener('pointerover', e => {
    const b = e.target.closest('button');
    if (!b || (b.classList.contains('on') && !St.compact)) { hide(); return; }
    const t = TABS.find(x => x.id === b.dataset.tab);
    tip.textContent = t ? t.title : '';
    tip.style.left = (b.offsetLeft + b.offsetWidth / 2) + 'px';
    tip.classList.add('show');
  });
  dock.addEventListener('pointerleave', hide);
  dock.addEventListener('pointerdown', hide);
}
function init() {
  fitScale();
  window.addEventListener('resize', fitScale);
  if (window.ResizeObserver) new ResizeObserver(fitScale).observe(document.documentElement);
  applyCompact();
  wireDockTips();
  wireRbxModal();
  applyLook();
  renderAll({ animate: true });
  loadConfig();
  permissionCall('permission_status');
  window.addEventListener('pywebviewready', loadConfig);
  setTimeout(loadConfig, 400);
  requestAnimationFrame(frame);


}
if (document.readyState === 'loading') window.addEventListener('DOMContentLoaded', init);
else init();
