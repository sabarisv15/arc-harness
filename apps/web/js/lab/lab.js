// ARCNAVE Lab engine: runs inside the locked picture sandbox (js/sandbox.js) and plays one hand-built simulation
// from js/lab/sims.js, chosen by the model with a ```widget:lab JSON block ({"sim": id, "lang": "ta"|"en", "set": {...}}).
//
// Design sources (proven practice, not invented):
// - PhET Interactive Simulations design guidelines (University of Colorado Boulder): the student controls the thing
//   directly (sliders), the invisible made visible (current, force, air flow as moving marks), real-world look,
//   minimal text, immediate feedback (readouts change while dragging).
// - Mayer's multimedia learning principles: segmenting (learner-paced steps: Back / Next, auto-play once),
//   signalling (the active part highlighted, the rest dimmed), spatial contiguity (labels next to the object with a
//   leader line), coherence (nothing decorative), temporal contiguity (caption says what moves now).
// The model never writes code here: it picks a sim and starting values, so the drawing is always the checked one.
(function () {
  'use strict';
  var NS = 'http://www.w3.org/2000/svg';
  var C = {                                   // real-world palette (light card; the picture keeps it in dark mode)
    sky: '#cfe9fb', sky2: '#eaf6ff', dusk: '#f7b267', night: '#1f2a44', sun: '#ffc531', sunEdge: '#f29e0c',
    sea: '#3c8dd6', seaDeep: '#2f6fb0', land: '#c9a46a', grass: '#79b851', hill: '#5f9b4d', road: '#5d6866',
    ink: '#1d2724', ink2: '#4a5753', paper: '#ffffff', line: '#d6dedb',
    blue: '#2f7fd8', red: '#e0483c', green: '#2e9a5b', orange: '#f08a24', yellow: '#f5c518', purple: '#7d5bc4',
    teal: '#1f9e9a', grey: '#8d9a96', skin: '#c98a5e', shirt: '#3c78c8', blood: '#d33b3b', bloodBlue: '#4a63c9'
  };
  function clamp(x, a, b) { return x < a ? a : x > b ? b : x; }
  function lerp(a, b, p) { return a + (b - a) * p; }
  function ease(p) { p = clamp(p, 0, 1); return p < .5 ? 4 * p * p * p : 1 - Math.pow(-2 * p + 2, 3) / 2; }
  function smooth(p) { p = clamp(p, 0, 1); return p * p * (3 - 2 * p); }
  function el(tag, attrs, parent) {
    var n = document.createElementNS(NS, tag);
    for (var k in attrs || {}) if (attrs[k] != null) n.setAttribute(k, attrs[k]);
    if (parent) parent.appendChild(n);
    return n;
  }
  function set(n, attrs) { for (var k in attrs) n.setAttribute(k, attrs[k]); return n; }
  function h(tag, cls, text, parent) {
    var n = document.createElement(tag);
    if (cls) n.className = cls;
    if (text != null) n.textContent = text;
    if (parent) parent.appendChild(n);
    return n;
  }
  function fmt(x, d) { return (+x).toFixed(d == null ? 0 : d); }

  var CSS = [
    '.lab{font-family:"Noto Sans Tamil","Nirmala UI",system-ui,sans-serif;color:' + C.ink + ';background:' + C.paper + ';',
    'border-radius:14px;overflow:hidden;user-select:none}',
    '.lab-cap{display:flex;align-items:flex-start;gap:10px;padding:12px 14px 8px;min-height:52px}',
    '.lab-n{flex:none;width:26px;height:26px;border-radius:50%;background:' + C.blue + ';color:#fff;font:700 14px/26px system-ui;text-align:center}',
    '.lab-say{font-size:17px;line-height:1.45;font-weight:600}',
    '.lab-stage{display:block;width:100%;height:auto;background:' + C.sky2 + '}',
    '.lab-stage text{font-family:inherit}',
    '.lab-bar{display:flex;align-items:center;gap:8px;padding:8px 12px;border-top:1px solid ' + C.line + '}',
    '.lab button{all:unset;box-sizing:border-box;cursor:pointer}',
    '.lab button:focus-visible{outline:3px solid ' + C.blue + ';outline-offset:2px}',
    '.lab-bar .b{font:600 14px system-ui;border:1px solid ' + C.line + ';background:#fff;color:' + C.ink + ';border-radius:999px;',
    'padding:0 14px;height:36px;line-height:34px;white-space:nowrap}',
    '.lab-bar .b.ic{width:36px;padding:0;text-align:center;font-size:18px}',
    '.lab-bar .b.pri{background:' + C.blue + ';border-color:' + C.blue + ';color:#fff;min-width:118px;text-align:center}',
    '.lab-bar .b:disabled{opacity:.35;cursor:default}',
    '.lab-dots{display:flex;gap:6px;flex:1;justify-content:center}',
    '.lab .lab-dot{width:12px;height:12px;border-radius:50%;background:' + C.line + '}',
    '.lab .lab-dot.on{background:' + C.blue + ';transform:scale(1.3)}',
    '.lab-ctl{display:flex;flex-wrap:wrap;gap:10px 22px;padding:4px 14px 12px}',
    '.lab-row{display:flex;align-items:center;gap:10px;flex:1 1 260px}',
    '.lab-row label{font-size:14px;font-weight:600;min-width:90px}',
    '.lab-row input{flex:1;accent-color:' + C.blue + ';height:28px}',
    '.lab-row .v{font:700 14px system-ui;min-width:70px;text-align:right;color:' + C.blue + '}',
    '.lab-out{display:flex;flex-wrap:wrap;gap:8px;padding:0 14px 12px}',
    '.lab-card{background:#f3f7f6;border-radius:10px;padding:6px 12px;font-size:13px}',
    '.lab-card b{display:block;font:700 18px system-ui;color:' + C.ink + '}',
    '.lab .lab-ask{display:block;margin:0 14px 12px;font-size:13px;color:' + C.blue + ';text-decoration:underline}',
    '@media (prefers-reduced-motion: reduce){.lab-dot.on{transform:none}}'
  ].join('');

  // Labels: text in a white pill next to a point, with a leader line; placed so no two pills overlap.
  function Labels(svg) {
    var g = el('g', { 'class': 'lab-labels' }, svg), placed = [];
    return {
      clear: function () { while (g.firstChild) g.removeChild(g.firstChild); placed = []; },
      add: function (text, x, y, side, opt) {
        opt = opt || {};
        var gap = opt.gap == null ? 34 : opt.gap;
        var t = el('text', { 'font-size': opt.size || 15, 'font-weight': 700, fill: opt.color || C.ink }, g);
        t.textContent = text;
        var bb = t.getBBox(), w = bb.width + 14, hh = bb.height + 6, vb = svg.viewBox.baseVal;
        function at(sd, gp) {
          var dx = { right: 1, left: -1, top: 0, bottom: 0 }[sd], dy = { top: -1, bottom: 1, right: 0, left: 0 }[sd];
          return { x: clamp(x + dx * gp - (dx < 0 ? w : dx > 0 ? 0 : w / 2), 6, vb.width - w - 6),
                   y: clamp(y + dy * gp - (dy < 0 ? hh : dy > 0 ? 0 : hh / 2), vb.y + 4, vb.y + vb.height - hh - 4) };
        }
        function hit(p) { return placed.some(function (r) { return p.x < r.x + r.w + 4 && p.x + w + 4 > r.x && p.y < r.y + r.h + 3 && p.y + hh + 3 > r.y; }); }
        // the asked side first, then the other sides close to the object, then farther out: the label stays next to
        // its own object (Mayer: spatial contiguity) instead of sliding away along one direction
        var first = side || 'right', order = [first].concat(['right', 'top', 'left', 'bottom'].filter(function (q) { return q !== first; }));
        var pos = null;
        for (var ring = 0; ring < 3 && !pos; ring++) {
          for (var k = 0; k < order.length; k++) { var c = at(order[k], gap + ring * (hh + 6)); if (!hit(c)) { pos = c; break; } }
        }
        pos = pos || at(first, gap);
        var bx = pos.x, by = pos.y;
        placed.push({ x: bx, y: by, w: w, h: hh });
        var ax = clamp(x, bx, bx + w), ay = clamp(y, by, by + hh);
        if (Math.hypot(ax - x, ay - y) > 6) g.insertBefore(el('line', { x1: x, y1: y, x2: ax, y2: ay, stroke: opt.color || C.ink2, 'stroke-width': 1.5 }), t);
        g.insertBefore(el('rect', { x: bx, y: by, width: w, height: hh, rx: 8, fill: '#fff', stroke: opt.color || C.line, 'stroke-width': 1.5, opacity: .96 }), t);
        set(t, { x: bx + 7, y: by + 3 - bb.y });          // bb.y is the text's ascent above its baseline (negative)
        g.appendChild(t);
        return t;
      }
    };
  }

  function arrow(parent, color, width) {
    var g = el('g', {}, parent);
    var line = el('line', { stroke: color, 'stroke-width': width || 5, 'stroke-linecap': 'round' }, g);
    var head = el('path', { fill: color }, g);
    return {
      g: g,
      to: function (x1, y1, x2, y2, op) {
        var a = Math.atan2(y2 - y1, x2 - x1), L = Math.hypot(x2 - x1, y2 - y1), s = Math.min(16, L * .5) + (width || 5);
        set(line, { x1: x1, y1: y1, x2: x2 - Math.cos(a) * s * .6, y2: y2 - Math.sin(a) * s * .6 });
        var p = [[x2, y2], [x2 - Math.cos(a - .45) * s, y2 - Math.sin(a - .45) * s], [x2 - Math.cos(a + .45) * s, y2 - Math.sin(a + .45) * s]];
        set(head, { d: 'M' + p.map(function (q) { return q[0].toFixed(1) + ' ' + q[1].toFixed(1); }).join('L') + 'Z' });
        g.setAttribute('opacity', op == null ? 1 : op);
        g.style.display = L < 2 || op === 0 ? 'none' : '';
      }
    };
  }

  function run(spec, sims) {
    var sim = sims[spec.sim];
    var root = document.getElementById('lab') || document.body;
    var lang = spec.lang === 'en' ? 'en' : 'ta';
    function T(o) { return o == null ? '' : typeof o === 'string' ? o : (o[lang] || o.en || ''); }
    var st = document.createElement('style'); st.textContent = CSS; document.head.appendChild(st);
    if (!sim) { h('p', 'lab-cap', 'Unknown simulation: ' + spec.sim, root); return; }
    var box = h('div', 'lab', null, root);
    var cap = h('div', 'lab-cap', null, box), num = h('span', 'lab-n', '1', cap), say = h('span', 'lab-say', '', cap);
    var W = 680, H = sim.h || 360;
    var svg = el('svg', { viewBox: '0 0 ' + W + ' ' + H, 'class': 'lab-stage', role: 'img' }, box);
    el('title', {}, svg).textContent = T(sim.title);
    var layer = el('g', {}, svg);
    var labels = Labels(svg);
    var bar = h('div', 'lab-bar', null, box);
    var back = h('button', 'b ic', '‹', bar); back.setAttribute('aria-label', lang === 'ta' ? 'முந்தைய படி' : 'Previous step');
    var dots = h('div', 'lab-dots', null, bar);
    var play = h('button', 'b pri', '', bar);
    var next = h('button', 'b ic', '›', bar); next.setAttribute('aria-label', lang === 'ta' ? 'அடுத்த படி' : 'Next step');
    var ctl = h('div', 'lab-ctl', null, box), out = h('div', 'lab-out', null, box);

    // parameters: the sim's own ranges; the model may only choose a starting value inside them
    var P = {}, inputs = {};
    (sim.params || []).forEach(function (q) {
      var v = spec.set && typeof spec.set[q.id] === 'number' ? spec.set[q.id] : q.value;
      P[q.id] = clamp(v, q.min, q.max);
      var row = h('div', 'lab-row', null, ctl);
      var lb = h('label', '', T(q.label), row);
      var inp = h('input', '', null, row);
      inp.type = 'range'; inp.min = q.min; inp.max = q.max; inp.step = q.step || 1; inp.value = P[q.id];
      inp.id = 'p_' + q.id; lb.setAttribute('for', inp.id);
      var val = h('span', 'v', '', row);
      function show() { val.textContent = fmt(P[q.id], q.digits || 0) + (q.unit ? ' ' + T(q.unit) : ''); }
      inp.addEventListener('input', function () { P[q.id] = +inp.value; show(); if (!playing) frame(); });
      show(); inputs[q.id] = { inp: inp, show: show };
    });
    var cards = {};
    (sim.readouts || []).forEach(function (r) {
      var c = h('div', 'lab-card', null, out); h('span', '', T(r.label), c); cards[r.id] = h('b', '', '', c);
    });
    if (!sim.params || !sim.params.length) ctl.style.display = 'none';
    if (!sim.readouts || !sim.readouts.length) out.style.display = 'none';

    var api = { C: C, W: W, H: H, svg: svg, layer: layer, el: el, set: set, arrow: arrow, lerp: lerp, ease: ease,
      smooth: smooth, clamp: clamp, fmt: fmt, T: T, lang: lang, P: P,
      label: function (text, x, y, side, opt) { return labels.add(T(text), x, y, side, opt); },
      out: function (id, text) { if (cards[id]) cards[id].textContent = text; },
      setP: function (id, v) { if (!(id in P)) return; var q = inputs[id]; P[id] = v; if (q) { q.inp.value = v; q.show(); } } };
    var draw = sim.build(api);
    var steps = sim.steps, n = steps.length, cur = 0, t0 = 0, playing = false, auto = true, clock = 0, last = 0;
    var reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
    steps.forEach(function (s, i) {
      var d = h('button', 'lab-dot', null, dots); d.title = String(i + 1);
      d.addEventListener('click', function () { go(i, false); });
    });
    function stepP() { var d = (steps[cur].dur || 3) * 1000; return reduce ? 1 : clamp((performance.now() - t0) / d, 0, 1); }
    function frame() {
      labels.clear();
      draw({ step: cur, p: playing || auto ? stepP() : 1, time: clock / 1000, P: P });
      var s = steps[cur];
      num.textContent = String(cur + 1);
      say.textContent = typeof s.say === 'function' ? s.say(api) : T(s.say);
      Array.prototype.forEach.call(dots.children, function (d, i) { d.className = 'lab-dot' + (i === cur ? ' on' : ''); });
      back.disabled = cur === 0; next.disabled = cur === n - 1;
      play.textContent = playing ? (lang === 'ta' ? '❚❚ நிறுத்து' : '❚❚ Pause') : (cur === n - 1 && stepP() >= 1 ? (lang === 'ta' ? '↺ மீண்டும்' : '↺ Replay') : (lang === 'ta' ? '▶ இயக்கு' : '▶ Play'));
    }
    function go(i, keepPlaying) { cur = clamp(i, 0, n - 1); t0 = performance.now(); playing = !!keepPlaying; auto = true; frame(); }
    function tick(now) {
      var dt = Math.min(100, now - (last || now)); last = now;
      if (!reduce) clock += dt;
      if (playing && stepP() >= 1) {
        if (cur < n - 1 && now - t0 > (steps[cur].dur || 3) * 1000 + (steps[cur].hold || 900)) go(cur + 1, true);
        else if (cur === n - 1) { playing = false; applySet(); }   // demo done: the sliders take the answer's numbers
      }
      frame();
      requestAnimationFrame(tick);
    }
    // the model's starting values ("set") are the numbers in its answer; scripted demo steps may move the sliders,
    // so after the demo the sliders go back to those numbers and the student starts from what the text says
    function applySet() {
      (sim.params || []).forEach(function (q) { if (spec.set && typeof spec.set[q.id] === 'number') api.setP(q.id, clamp(spec.set[q.id], q.min, q.max)); });
      frame();
    }
    back.onclick = function () { go(cur - 1, false); };
    next.onclick = function () { go(cur + 1, false); };
    play.onclick = function () {
      if (playing) { playing = false; frame(); return; }
      if (cur === n - 1 && stepP() >= 1) go(0, true); else { playing = true; t0 = performance.now() - stepP() * (steps[cur].dur || 3) * 1000; }
    };
    var ask = h('button', 'lab-ask', lang === 'ta' ? 'இந்தப் படி புரியவில்லையா? கேளுங்கள்' : 'Not clear? Ask about this step', box);
    ask.onclick = function () {
      var s = steps[cur], txt = typeof s.say === 'function' ? s.say(api) : T(s.say);
      if (window.arcnaveAsk) window.arcnaveAsk((lang === 'ta' ? 'இதை இன்னும் எளிமையாக விளக்குங்கள்: ' : 'Please explain this step more simply: ') + txt);
    };
    // start playing once the picture is in view (video convention: autoplay in view), paused for reduced motion
    go(0, !reduce);
    requestAnimationFrame(tick);
  }
  window.ArcnaveLab = { run: run, C: C };
})();
