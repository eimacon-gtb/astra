/* Astra Setup / Uninstall front end. Same star sky, logo stage and chrome as the app. */
(function () {
  'use strict';

  var $ = function (id) { return document.getElementById(id); };
  var seq = 0, pending = new Map();
  var info = null, busy = false, view = '', lastView = 'viewWelcome', removeData = false;
  var currentProgress = null;

  /* ============================== IPC ============================== */
  function call(method) {
    var args = Array.prototype.slice.call(arguments, 1);
    return new Promise(function (resolve) {
      if (!window.ipc || !window.ipc.postMessage) { resolve(null); return; }
      var id = ++seq;
      pending.set(id, resolve);
      window.ipc.postMessage(JSON.stringify({ id: id, method: method, args: args }));
    });
  }
  window.__setupReply = function (id, json) {
    var resolve = pending.get(id);
    if (!resolve) return;
    pending.delete(id);
    var data = null;
    try { data = JSON.parse(json); } catch (e) {}
    resolve(data);
  };
  window.__setupProgress = function (json) {
    var p = null;
    try { p = JSON.parse(json); } catch (e) {}
    if (p) progressTo(p.percent, p.step, p.label);
  };

  /* ============================== Logo ============================== */
  var LAMBDA = 'M4 96L42 4Q50-1 58 4L96 96L77 96L50 30L23 96Z';
  var MARK = 'M0 -50Q8 -8 50 0Q8 8 0 50Q-8 8-50 0Q-8-8 0-50Z';
  var uid = 0;

  function astraLogo(size, glow) {
    var id = 'lg' + (++uid);
    var sd = ((glow ? size * 0.08 : 2) * 0.5) / 0.3;
    return '<svg class="logoMark" width="' + size + '" height="' + size + '" viewBox="0 0 100 100">' +
      '<defs>' +
      '<linearGradient id="' + id + '" x1="0" y1="0" x2="0" y2="1">' +
      '<stop offset="0" stop-color="#fff"/><stop offset=".45" stop-color="#fff"/>' +
      '<stop offset=".7" stop-color="#c9cad2"/><stop offset="1" stop-color="#fff"/>' +
      '</linearGradient>' +
      '<filter id="' + id + 'f" x="-200%" y="-200%" width="500%" height="500%">' +
      '<feGaussianBlur stdDeviation="' + sd.toFixed(3) + '"/></filter>' +
      '</defs>' +
      '<path d="' + LAMBDA + '" fill="url(#' + id + ')"/>' +
      '<g transform="translate(50 67) scale(0.3)">' +
      '<path d="' + MARK + '" fill="#fff" opacity="' + (glow ? 0.9 : 0.5) + '" filter="url(#' + id + 'f)"/>' +
      '<path d="' + MARK + '" fill="#fff"/>' +
      '</g></svg>';
  }

  function logoStage(size) {
    var gid = 'sl' + (++uid);
    var layers = '';
    for (var k = 0; k < 6; k++) {
      layers += '<svg class="lamLayer" data-k="' + k + '" width="' + size + '" height="' + size + '" viewBox="0 0 100 100">' +
        '<defs><linearGradient id="' + gid + '_' + k + '" x1="0" y1="0" x2="0" y2="1">' +
        '<stop offset="0" stop-color="#5a5a62"/><stop offset="1" stop-color="#16161a"/>' +
        '</linearGradient></defs>' +
        '<path d="' + LAMBDA + '" fill="url(#' + gid + '_' + k + ')"/></svg>';
    }
    return '<div class="logoStage" data-size="' + size + '">' +
      '<div class="stage3d" style="width:' + size + 'px;height:' + size + 'px;perspective:' + (size / 0.6).toFixed(2) + 'px">' +
      '<div class="stageStack" style="width:' + size + 'px;height:' + size + 'px">' + layers +
      '<div class="stageFront">' + astraLogo(size, true) + '</div></div></div>' +
      '<div class="stageShadow" style="width:' + (size * 0.8) + 'px;height:' + Math.max(6, size * 0.1) + 'px;margin-top:' + (size * 0.2) + 'px"></div>' +
      '</div>';
  }

  var LOGOS = [];
  function mountStages() {
    $('brandLogo').innerHTML = astraLogo(17, false);
    var stages = [
      ['stageWelcome', 88], ['stageInstalling', 64], ['stageDone', 86],
      ['stageUninstall', 88], ['stageRemoving', 64], ['stageRemoved', 86], ['stageError', 64]
    ];
    stages.forEach(function (s) { var el = $(s[0]); if (el) el.innerHTML = logoStage(s[1]); });
    LOGOS = Array.prototype.map.call(document.querySelectorAll('.logoStage'), function (el) {
      var layers = Array.prototype.slice.call(el.querySelectorAll('.lamLayer'));
      return {
        size: +el.dataset.size,
        stack: el.querySelector('.stageStack'),
        layers: layers,
        k: layers.map(function (l) { return +l.dataset.k; }),
        sh: el.querySelector('.stageShadow')
      };
    });
  }
  function updateLogos(t) {
    for (var i = 0; i < LOGOS.length; i++) {
      var lg = LOGOS[i], size = lg.size;
      var a = Math.sin(t * 2 * Math.PI / 9) * 0.45;
      var bob = Math.sin(t * 2 * Math.PI / 6) * size * 0.04;
      lg.stack.style.transform = 'translateY(' + (-Math.abs(bob) * 2).toFixed(2) + 'px) rotateY(' + a.toFixed(4) + 'rad)';
      var sa = Math.sin(a);
      for (var j = 0; j < lg.layers.length; j++) {
        var k = lg.k[j];
        lg.layers[j].style.transform = 'translate(' + ((6 - k) * size * 0.014 * sa).toFixed(2) + 'px, ' + ((6 - k) * size * 0.004).toFixed(2) + 'px)';
      }
      lg.sh.style.transform = 'scaleX(' + (1 - Math.abs(bob) / size).toFixed(3) + ')';
    }
  }

  /* ============================== Star sky ============================== */
  var STARS = (function () {
    var MASK = (1n << 64n) - 1n;
    var seed = 0x9E3779B97F4A7C15n;
    var rnd = function () {
      seed ^= (seed << 13n) & MASK;
      seed ^= seed >> 7n;
      seed ^= (seed << 17n) & MASK;
      seed &= MASK;
      return Number(seed % 100000n) / 100000;
    };
    var out = [], i;
    for (i = 0; i < 420; i++) out.push({ x: rnd(), y: rnd(), r: 0.25 + rnd() * 0.5, a: 0.15 + rnd() * 0.45, speed: 0.6 + rnd() * 1.6, phase: rnd() * 6.28, layer: 0 });
    for (i = 0; i < 120; i++) out.push({ x: rnd(), y: rnd(), r: 0.7 + rnd() * 0.7, a: 0.35 + rnd() * 0.45, speed: 0.5 + rnd() * 1.4, phase: rnd() * 6.28, layer: 1 });
    for (i = 0; i < 30; i++) out.push({ x: rnd(), y: rnd(), r: 1.3 + rnd() * 0.9, a: 0.55 + rnd() * 0.4, speed: 0.4 + rnd(), phase: rnd() * 6.28, layer: 2 });
    for (i = 0; i < 7; i++) out.push({ x: rnd(), y: rnd(), r: 2.2 + rnd() * 2.2, a: 0.8, speed: 0.3 + rnd() * 0.5, phase: rnd() * 6.28, layer: 3 });
    return out;
  })();
  var SKY_BASE = '#060607', SKY_DRIFT = [2, 5, 9, 3];
  var skyCtx = null, skyW = 0, skyH = 0;

  function drawSky(t) {
    var c = $('sky');
    if (!c) return;
    if (!skyCtx) skyCtx = c.getContext('2d');
    var ctx = skyCtx, W = c.width, H = c.height, i, s;
    if (W !== skyW || H !== skyH) {
      skyW = W; skyH = H;
      for (i = 0; i < STARS.length; i++) {
        s = STARS[i];
        s.bx = s.x * W; s.by = s.y * H; s.r2 = s.r / 2;
        s.col = (i % 4 === 0) ? '#dce0f5' : '#ffffff';
      }
    }
    ctx.globalAlpha = 1;
    ctx.fillStyle = SKY_BASE;
    ctx.fillRect(0, 0, W, H);
    var tt = t % 10000, col = '';
    for (i = 0; i < STARS.length; i++) {
      s = STARS[i];
      var d = tt * SKY_DRIFT[s.layer];
      var x = (s.bx + d) % (W + 20);
      var y = (s.by + d * 0.35) % (H + 20);
      if (x < 0) x += W;
      if (y < 0) y += H;
      x -= 10; y -= 10;
      var tw = 0.55 + 0.45 * Math.sin(t * s.speed + s.phase);
      var alpha = s.a * (s.layer === 0 ? 0.6 + 0.4 * tw : tw);
      if (s.col !== col) { col = s.col; ctx.fillStyle = col; }
      ctx.globalAlpha = alpha < 0 ? 0 : alpha > 1 ? 1 : alpha;
      if (s.layer === 3) {
        var len = s.r * (2.6 + 1.6 * tw), w = Math.max(0.6, s.r * 0.16);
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

  var lastSky = -1000;
  function frame(now) {
    var t = now / 1000;
    if (now - lastSky > 40) { drawSky(t); lastSky = now; }
    updateLogos(t);
    requestAnimationFrame(frame);
  }

  /* ============================== Views ============================== */
  function setTab(text) {
    var el = $('tabName');
    if (!el || el.textContent === text) return;
    el.textContent = text;
    el.style.animation = 'none';
    void el.offsetWidth;
    el.style.animation = '';
  }
  function show(id, title) {
    if (view === id) return;
    view = id;
    Array.prototype.forEach.call(document.querySelectorAll('.view'), function (v) {
      v.classList.toggle('show', v.id === id);
    });
    if (title) setTab(title);
  }
  function wait(ms) { return new Promise(function (r) { setTimeout(r, ms); }); }

  function startProgress(cfg) {
    currentProgress = {
      fill: $(cfg.fill), pct: $(cfg.pct), label: $(cfg.label),
      steps: Array.prototype.slice.call($(cfg.steps).children)
    };
  }
  function progressTo(pct, step, label) {
    if (!currentProgress) return;
    var c = currentProgress, p = Math.max(0, Math.min(100, +pct || 0));
    c.fill.style.width = p.toFixed(1) + '%';
    c.pct.textContent = Math.round(p) + '%';
    if (label) c.label.textContent = label;
    c.steps.forEach(function (el, i) {
      el.classList.toggle('done', i < step);
      el.classList.toggle('active', i === step);
    });
  }
  function fail(message) {
    busy = false;
    currentProgress = null;
    $('errorText').textContent = message || 'Something went wrong.';
    show('viewError', 'Setup');
  }

  /* ============================== Actions ============================== */
  function wire() {
    var ic = {
      minus: '<svg width="9" height="9" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.6" stroke-linecap="round"><path d="M5 12h14"/></svg>',
      xmark: '<svg width="9" height="9" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.6" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>'
    };
    Array.prototype.forEach.call(document.querySelectorAll('#winDots .dot'), function (b) {
      var sym = b.querySelector('.sym');
      if (sym) sym.innerHTML = ic[b.dataset.win === 'min' ? 'minus' : 'xmark'];
      b.addEventListener('click', function (e) {
        e.stopPropagation();
        if (b.dataset.win === 'close') call('close'); else call('minimize');
      });
    });
    var chrome = document.querySelector('.topChrome');
    chrome.addEventListener('mousedown', function (e) {
      if (e.button !== 0) return;
      if (e.target.closest('button')) return;
      call('drag');
    });

    $('btnInstall').addEventListener('click', async function () {
      if (busy) return;
      busy = true;
      lastView = 'viewWelcome';
      show('viewInstalling', 'Installing');
      startProgress({ fill: 'installFill', pct: 'installPct', label: 'installLabel', steps: 'installSteps' });
      progressTo(4, 0, 'Preparing…');
      await wait(260);
      var r = await call('install');
      if (r && r.ok) {
        progressTo(100, 4, 'Installed');
        await wait(560);
        busy = false;
        currentProgress = null;
        $('pathDone').textContent = info && info.installDir ? 'Installed to ' + info.installDir : '';
        show('viewDone', 'Installed');
      } else {
        fail((r && r.message) || 'Setup could not finish. Close Astra and try again.');
      }
    });
    $('btnCancel').addEventListener('click', function () { call('close'); });
    $('btnFinish').addEventListener('click', function () { call('close'); });
    $('btnLaunch').addEventListener('click', function () {
      if (busy) return;
      busy = true;
      call('launch');
    });

    $('swRemoveData').addEventListener('click', function () {
      removeData = !removeData;
      this.classList.toggle('on', removeData);
      this.setAttribute('aria-pressed', removeData ? 'true' : 'false');
    });
    $('btnKeep').addEventListener('click', function () { call('close'); });
    $('btnUninstall').addEventListener('click', async function () {
      if (busy) return;
      busy = true;
      lastView = 'viewUninstall';
      show('viewRemoving', 'Removing');
      startProgress({ fill: 'removeFill', pct: 'removePct', label: 'removeLabel', steps: 'removeSteps' });
      progressTo(4, 0, 'Closing Astra…');
      await wait(260);
      var r = await call('uninstall', removeData);
      if (r && r.ok) {
        progressTo(100, 4, 'Removed');
        await wait(560);
        busy = false;
        currentProgress = null;
        var kept = r.removedData
          ? 'Your settings and profiles were removed too.'
          : 'Your settings and profiles were kept.';
        $('removedSub').textContent = 'Astra and its shortcuts are gone from this PC. ' + kept;
        show('viewRemoved', 'Removed');
      } else {
        fail((r && r.message) || 'Uninstall could not finish. Close Astra and try again.');
      }
    });
    $('btnRemovedClose').addEventListener('click', function () { call('close'); });

    $('btnRetry').addEventListener('click', function () {
      busy = false;
      currentProgress = null;
      if (lastView === 'viewUninstall') { show('viewUninstall', 'Uninstall'); }
      else { show('viewWelcome', 'Setup'); }
    });
    $('btnErrorClose').addEventListener('click', function () { call('close'); });
  }

  /* ============================== Boot ============================== */
  function boot() {
    mountStages();
    wire();
    show('viewWelcome', 'Setup');
    lastView = 'viewWelcome';
    requestAnimationFrame(frame);
    call('info').then(function (i) {
      info = i || {};
      var dir = info.installDir || '';
      if (dir) {
        $('pathWelcome').textContent = 'Installs to ' + dir;
        $('pathUninstall').textContent = 'Removes ' + dir;
      }
      if (info.uninstall) {
        lastView = 'viewUninstall';
        show('viewUninstall', 'Uninstall');
      } else if (info.installed) {
        $('btnInstall').innerHTML = '<span class="shine"></span>Reinstall Astra';
      }
    });
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', boot);
  else boot();
})();
