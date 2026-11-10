/*
 * ArcNave offline widget renderer (prototype v1) - vanilla JS + SVG, no libraries.
 *   ArcNaveWidgets.render(container, specObjectOrJsonString)
 *   ArcNaveWidgets.validate(spec) -> null | "error message"
 *   ArcNaveWidgets.compileExpr(src) -> function(env) -> number   (safe evaluator, no eval/Function)
 * Draws ONLY validated declarative JSON. All text goes through textContent. File must be served as UTF-8.
 */
(function (global) {
  'use strict';

  var SVGNS = 'http://www.w3.org/2000/svg';
  var COLORS = ['#2563eb', '#dc2626', '#16a34a', '#d97706', '#7c3aed', '#0891b2', '#db2777', '#65a30d', '#ea580c', '#4f46e5', '#0d9488', '#a16207'];
  var INK = '#1f2937', MUTED = '#6b7280', GRID = '#e5e7eb', AXIS = '#374151';
  var uid = 0;

  var I18N = {
    en: { play: 'Play', pause: 'Pause', replay: 'Replay', next: 'Next', back: 'Back', step: 'Step', unavailable: 'Diagram unavailable',
          range: 'Range R', maxh: 'Max height H', tof: 'Time of flight T', height: 'Height h₀', dist: 'Distance s', disp: 'Displacement s',
          time: 'Time t', speed: 'speed', impact: 'Impact speed', shown: 'Time shown t', full: 'full flight', xshown: 'Distance x', vat: 'Speed at end',
          fit: 'Fit to screen', fullsize: 'Full size', scroll: 'Swipe sideways to see all' },
    ta: { play: 'இயக்கு', pause: 'நிறுத்து', replay: 'மீண்டும்', next: 'அடுத்து', back: 'பின்', step: 'படி', unavailable: 'படம் கிடைக்கவில்லை',
          range: 'வீச்சு R', maxh: 'பெரும உயரம் H', tof: 'பறப்பு நேரம் T', height: 'உயரம் h₀', dist: 'தொலைவு s', disp: 'இடப்பெயர்ச்சி s',
          time: 'நேரம் t', speed: 'வேகம்', impact: 'தரையைத் தொடும் வேகம்', shown: 'காட்டப்படும் நேரம் t', full: 'முழுப் பறப்பு', xshown: 'தொலைவு x', vat: 'இறுதி வேகம்',
          fit: 'திரைக்கு ஏற்ப', fullsize: 'முழு அளவு', scroll: 'முழுவதும் காண பக்கவாட்டில் நகர்த்தவும்' }
  };
  function langOf(spec, hint) {
    if (spec && (spec.lang === 'ta' || spec.lang === 'en')) return I18N[spec.lang];
    return /[஀-௿]/.test(hint || '') ? I18N.ta : I18N.en;
  }

  /* ------------------------------------------------------------------ DOM helpers */
  // Plain-text exponents ("x^2", "10^-3", "a^n") are shown as real superscripts in titles, captions, legends and labels.
  var SUPRE = /\^([+\-\u2212]?\d{1,3}|[nm])/g, SUPTEST = /\^([+\-\u2212]?\d{1,3}|[nm])/;
  function supParts(str) {
    var out = [], last = 0, m;
    SUPRE.lastIndex = 0;
    while ((m = SUPRE.exec(str))) {
      if (m.index > last) out.push([0, str.slice(last, m.index)]);
      out.push([1, m[1].replace('-', '\u2212')]);
      last = m.index + m[0].length;
    }
    if (last < str.length) out.push([0, str.slice(last)]);
    return out;
  }
  function S(tag, attrs, parent, text) {
    var n = document.createElementNS(SVGNS, tag);
    if (attrs) for (var k in attrs) if (Object.prototype.hasOwnProperty.call(attrs, k)) n.setAttribute(k, attrs[k]);
    if (text !== undefined && text !== null) {
      var str = String(text);
      if (tag === 'text' && SUPTEST.test(str)) {
        supParts(str).forEach(function (pt) {
          var ts = document.createElementNS(SVGNS, 'tspan');
          if (pt[0]) { ts.setAttribute('baseline-shift', 'super'); ts.setAttribute('font-size', '72%'); }
          ts.textContent = pt[1]; n.appendChild(ts);
        });
      } else n.textContent = str;
    }
    if (parent) parent.appendChild(n);
    return n;
  }
  function H(tag, cls, parent, text) {
    var n = document.createElement(tag);
    if (cls) n.className = cls;
    if (text !== undefined && text !== null) {
      var str = String(text);
      if (SUPTEST.test(str)) {
        supParts(str).forEach(function (pt) {
          if (pt[0]) { var sp = document.createElement('sup'); sp.textContent = pt[1]; n.appendChild(sp); }
          else n.appendChild(document.createTextNode(pt[1]));
        });
      } else n.textContent = str;
    }
    if (parent) parent.appendChild(n);
    return n;
  }
  function clear(n) { while (n.firstChild) n.removeChild(n.firstChild); }
  function btn(parent, text, onclick) {
    var b = H('button', 'arn-btn', parent, text);
    b.type = 'button';
    b.addEventListener('click', onclick);
    return b;
  }
  function makeSvg(wrap, w, h, spec) {
    return S('svg', { viewBox: '0 0 ' + w + ' ' + h, 'class': 'arn-svg', role: 'img', 'aria-label': spec.title + '. ' + spec.caption }, wrap);
  }
  // Put the svg in a scroller. If fitting to the width would shrink it below 75% the figure is shown at 1:1 (text stays readable)
  // and scrolls sideways; a button toggles "fit to screen". vw = viewBox width.
  function placeSvg(wrap, svg, vw, L) {
    var sc = H('div', 'arn-scroll'), bar = H('div', 'arn-controls'), fitOnly = false, b, hint;
    wrap.insertBefore(sc, svg); sc.appendChild(svg); wrap.insertBefore(bar, sc.nextSibling);
    hint = H('span', 'arn-hint', bar, L.scroll);
    b = btn(bar, L.fit, function () { fitOnly = !fitOnly; apply(); });
    bar.insertBefore(b, hint);
    function apply() {
      var wide = (sc.clientWidth || 336) / vw < 0.75;
      bar.style.display = wide ? '' : 'none';
      if (!wide) { svg.style.width = '100%'; svg.style.maxWidth = Math.round(vw * 1.5) + 'px'; svg.style.margin = '0 auto'; return; }
      svg.style.margin = '0';
      if (fitOnly) { svg.style.width = '100%'; svg.style.maxWidth = 'none'; b.textContent = L.fullsize; hint.style.display = 'none'; }
      else { svg.style.width = vw + 'px'; svg.style.maxWidth = 'none'; b.textContent = L.fit; hint.style.display = ''; }
    }
    function onResize() { if (!wrap.isConnected) window.removeEventListener('resize', onResize); else apply(); }
    window.addEventListener('resize', onResize);
    apply();
  }
  function addMarker(defs, id, color) {
    var m = S('marker', { id: id, markerWidth: 8, markerHeight: 8, refX: 7, refY: 4, orient: 'auto-start-reverse', markerUnits: 'userSpaceOnUse' }, defs);
    S('path', { d: 'M0 0 L8 4 L0 8 z', fill: color }, m);
    return 'url(#' + id + ')';
  }
  function injectCss() {
    if (document.getElementById('arn-css')) return;
    var st = document.createElement('style');
    st.id = 'arn-css';
    st.textContent = [
      '.arn-widget{box-sizing:border-box;max-width:640px;margin:0 auto 12px;padding:10px 12px;background:#fff;color:#1f2937;border:1px solid #d1d5db;border-radius:10px;',
      'font-family:"Noto Sans Tamil","Latha","Nirmala UI","Tamil Sangam MN","Noto Sans","Segoe UI",system-ui,sans-serif;font-size:14px;line-height:1.45}',
      '.arn-title{font-weight:700;font-size:15px;margin:0 0 6px}',
      '.arn-widget sup{font-size:.72em;line-height:0}',
      '.arn-svg{display:block;width:100%;height:auto;max-width:100%}',
      '.arn-svg text{font-family:inherit;fill:#1f2937}',
      '.arn-caption{margin:8px 0 0;color:#374151;font-size:13px}',
      '.arn-controls{display:flex;flex-wrap:wrap;align-items:center;gap:8px;margin:8px 0 0}',
      '.arn-btn{min-height:36px;padding:4px 14px;border:1px solid #2563eb;background:#eff6ff;color:#1d4ed8;border-radius:8px;font:inherit;font-size:13px;cursor:pointer}',
      '.arn-btn:disabled{opacity:.4;cursor:default}',
      '.arn-range{flex:1 1 120px;min-width:100px}',
      '.arn-note{margin:8px 0 0;padding:6px 10px;background:#f3f4f6;border-radius:6px;font-size:13px}',
      '.arn-readout{margin:6px 0 0;font-size:12.5px;color:#374151;display:flex;flex-wrap:wrap;gap:4px 14px}',
      '.arn-unavail{margin:6px 0 0;font-size:11px;color:#9ca3af;font-style:italic}',
      '.arn-scroll{overflow-x:auto;-webkit-overflow-scrolling:touch}',
      '.arn-hint{font-size:11px;color:#6b7280}',
      '.arn-hide{opacity:0}',
      '.arn-fade{transition:opacity .45s}'
    ].join('');
    document.head.appendChild(st);
  }

  /* ------------------------------------------------------------------ numeric helpers */
  function isNum(v) { return typeof v === 'number' && isFinite(v); }
  function r2(v) { return Math.round(v * 100) / 100; }
  function fmt(v) {
    if (Math.abs(v) < 1e-12) return '0';
    var s = String(parseFloat(v.toPrecision(6)));
    return s.replace('-', '−');
  }
  function niceStep(range, target) {
    var raw = range / target, mag = Math.pow(10, Math.floor(Math.log(raw) / Math.LN10)), n = raw / mag;
    return (n < 1.5 ? 1 : n < 3 ? 2 : n < 7 ? 5 : 10) * mag;
  }
  function ticks(min, max, step) {
    if ((max - min) / step > 60) step = (max - min) / 60;
    var out = [], start = Math.ceil(min / step - 1e-9);
    for (var i = start; i * step <= max + step * 1e-9; i++) out.push(parseFloat((i * step).toPrecision(12)));
    return out;
  }
  function clamp(v, a, b) { return Math.max(a, Math.min(b, v)); }

  /* ------------------------------------------------------------------ safe expression evaluator */
  // Grammar: expr = term {(+|-) term}; term = unary {(*|/|implicit) unary}; unary = [+|-] unary | power;
  //          power = primary [^ unary]; primary = number | const | var | func(expr) | (expr)
  var FUNCS = { sin: Math.sin, cos: Math.cos, tan: Math.tan, sqrt: Math.sqrt, abs: Math.abs, ln: Math.log,
                log: function (v) { return Math.log(v) / Math.LN10; }, exp: Math.exp };
  var CONSTS = { pi: Math.PI, e: Math.E };
  var VARS = { x: 1, a: 1, b: 1, c: 1, d: 1 };

  function tokenize(src) {
    var toks = [], i = 0, m;
    while (i < src.length) {
      var c = src.charAt(i);
      if (/\s/.test(c)) { i++; continue; }
      if (/[0-9.]/.test(c)) {
        m = /^(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?/.exec(src.slice(i));
        if (!m) throw new Error('bad number');
        toks.push({ t: 'num', v: parseFloat(m[0]) }); i += m[0].length; continue;
      }
      if (/[A-Za-z]/.test(c)) {
        m = /^[A-Za-z]+/.exec(src.slice(i));
        toks.push({ t: 'id', v: m[0] }); i += m[0].length; continue;
      }
      if ('+-*/^()'.indexOf(c) >= 0) { toks.push({ t: 'op', v: c }); i++; continue; }
      throw new Error('illegal character');
    }
    return toks;
  }

  function compileExpr(src) {
    if (typeof src !== 'string' || src.length === 0 || src.length > 80) throw new Error('bad expression length');
    var toks = tokenize(src), pos = 0, used = {};
    function peek() { return toks[pos]; }
    function isOp(v) { var t = toks[pos]; return t && t.t === 'op' && t.v === v; }
    function startsPrimary() { var t = toks[pos]; return t && (t.t === 'num' || t.t === 'id' || (t.t === 'op' && t.v === '(')); }

    function expr() {
      var left = term();
      while (isOp('+') || isOp('-')) {
        var op = toks[pos++].v, right = term();
        left = bin(op, left, right);
      }
      return left;
    }
    function term() {
      var left = unary();
      for (;;) {
        if (isOp('*') || isOp('/')) { var op = toks[pos++].v; left = bin(op, left, unary()); }
        else if (startsPrimary()) left = bin('*', left, unary()); // implicit multiplication: 2x, 3(x+1), (x)(x)
        else break;
      }
      return left;
    }
    function unary() {
      if (isOp('-')) { pos++; var u = unary(); return function (env) { return -u(env); }; }
      if (isOp('+')) { pos++; return unary(); }
      return power();
    }
    function power() {
      var base = primary();
      if (isOp('^')) { pos++; var ex = unary(); return function (env) { return Math.pow(base(env), ex(env)); }; }
      return base;
    }
    function primary() {
      var t = toks[pos++];
      if (!t) throw new Error('unexpected end');
      if (t.t === 'num') { var v = t.v; return function () { return v; }; }
      if (t.t === 'op' && t.v === '(') {
        var inner = expr();
        if (!isOp(')')) throw new Error('missing )');
        pos++; return inner;
      }
      if (t.t === 'id') {
        var name = t.v;
        if (Object.prototype.hasOwnProperty.call(FUNCS, name)) {
          if (!isOp('(')) throw new Error('function needs (');
          pos++;
          var arg = expr();
          if (!isOp(')')) throw new Error('missing )');
          pos++;
          var f = FUNCS[name];
          return function (env) { return f(arg(env)); };
        }
        if (Object.prototype.hasOwnProperty.call(CONSTS, name)) { var cv = CONSTS[name]; return function () { return cv; }; }
        if (Object.prototype.hasOwnProperty.call(VARS, name)) { used[name] = 1; return function (env) { return env[name]; }; }
        throw new Error('unknown name ' + name);
      }
      throw new Error('unexpected token');
    }
    function bin(op, l, r) {
      if (op === '+') return function (env) { return l(env) + r(env); };
      if (op === '-') return function (env) { return l(env) - r(env); };
      if (op === '*') return function (env) { return l(env) * r(env); };
      return function (env) { return l(env) / r(env); };
    }
    var ast = expr();
    if (pos < toks.length) throw new Error('unexpected token');
    ast.vars = Object.keys(used);                   // variables used, e.g. ['x','a']
    return ast;
  }

  /* ------------------------------------------------------------------ minimal validation */
  var NAME = /^[A-Z][0-9]?$/;
  function need(cond, msg) { if (!cond) throw new Error(msg); }
  function str(v, max, what) { need(typeof v === 'string' && v.length >= 1 && v.length <= max, what + ' must be a string of 1-' + max + ' chars'); }
  function optStr(v, max, what) { need(v === undefined || (typeof v === 'string' && v.length <= max), what + ' too long / not a string'); }
  function arr(v, min, max, what) { need(Array.isArray(v) && v.length >= min && v.length <= max, what + ' must be an array of ' + min + '-' + max + ' items'); }
  function pt(p, what) { need(Array.isArray(p) && p.length === 2 && isNum(p[0]) && isNum(p[1]), what + ' must be [number, number]'); }
  function obj(v, what) { need(v && typeof v === 'object' && !Array.isArray(v), what + ' must be an object'); }
  function axis(a, what) {
    obj(a, what); need(isNum(a.min) && isNum(a.max) && a.min < a.max, what + ' needs numeric min < max');
    need(a.step === undefined || (isNum(a.step) && a.step > 0), what + '.step must be > 0');
  }
  function inRange(v, lo, hi, what) { need(v === undefined || (isNum(v) && v >= lo && v <= hi), what + ' out of range'); }

  var CHECKS = {
    graph: function (s) {
      axis(s.x, 'x'); axis(s.y, 'y'); arr(s.series, 1, 4, 'series');
      s.series.forEach(function (se) {
        obj(se, 'series item'); optStr(se.label, 40, 'label');
        if (se.kind === 'function') {
          var cf = compileExpr(se.expr);
          cf.vars.forEach(function (v) { if (v !== 'x') need(s.animate && s.animate.param === v, 'parameter ' + v + ' is used but not animated'); });
          if (se.domain !== undefined) { pt(se.domain, 'domain'); need(se.domain[0] < se.domain[1], 'domain min < max'); }
        } else if (se.kind === 'points') {
          arr(se.points, 2, 40, 'points'); se.points.forEach(function (p) { pt(p, 'point'); });
        } else throw new Error('unknown series kind');
      });
      if (s.marks !== undefined) { arr(s.marks, 0, 8, 'marks'); s.marks.forEach(function (m) { need(isNum(m.x) && isNum(m.y), 'mark x,y'); optStr(m.label, 30, 'mark label'); }); }
      if (s.animate !== undefined) {
        var a = s.animate; obj(a, 'animate');
        need(/^[a-d]$/.test(a.param) && isNum(a.min) && isNum(a.max), 'animate needs param a-d, min, max');
        need(a.steps === undefined || (a.steps >= 2 && a.steps <= 40 && a.steps % 1 === 0), 'animate.steps 2-40');
      }
    },
    geometry: function (s) {
      obj(s.points, 'points');
      var names = Object.keys(s.points);
      need(names.length >= 1 && names.length <= 10, 'points: 1-10');
      names.forEach(function (n) { need(NAME.test(n), 'bad point name ' + n); pt(s.points[n], 'point ' + n); });
      function ref(n) { need(typeof n === 'string' && Object.prototype.hasOwnProperty.call(s.points, n), 'undefined point ' + n); }
      if (s.segments) { arr(s.segments, 0, 16, 'segments'); s.segments.forEach(function (g) { arr(g, 2, 2, 'segment'); g.forEach(ref); }); }
      if (s.circles) { arr(s.circles, 0, 4, 'circles'); s.circles.forEach(function (c) { ref(c.center); need(isNum(c.radius) && c.radius > 0, 'radius > 0'); optStr(c.label, 20, 'circle label'); }); }
      if (s.polygons) { arr(s.polygons, 0, 4, 'polygons'); s.polygons.forEach(function (g) { arr(g, 3, 8, 'polygon'); g.forEach(ref); }); }
      if (s.angles) {
        arr(s.angles, 0, 6, 'angles');
        s.angles.forEach(function (a) {
          ref(a.at); ref(a.from); ref(a.to); optStr(a.label, 16, 'angle label');
          var V = s.points[a.at], A = s.points[a.from], B = s.points[a.to];
          need(a.from !== a.at && a.to !== a.at && (A[0] !== V[0] || A[1] !== V[1]) && (B[0] !== V[0] || B[1] !== V[1]), 'degenerate angle');
        });
      }
      if (s.labels) { arr(s.labels, 0, 8, 'labels'); s.labels.forEach(function (l) { pt(l.at, 'label.at'); str(l.text, 24, 'label text'); }); }
      var known = {};                               // ids a step may reveal (contract 5b.1)
      names.forEach(function (n) { known[n] = 1; });
      (s.segments || []).forEach(function (g) { known[g[0] + g[1]] = 1; });
      (s.polygons || []).forEach(function (g) { known[g.join('')] = 1; });
      (s.circles || []).forEach(function (c) { known.circle = 1; if (c.label) known[c.label] = 1; });
      (s.angles || []).forEach(function (a) { known.angle = 1; if (a.label) known[a.label] = 1; });
      (s.labels || []).forEach(function (l) { known[l.text] = 1; });
      if (s.steps) {
        arr(s.steps, 0, 8, 'steps');
        s.steps.forEach(function (st) {
          str(st.note, 160, 'step note');
          if (st.reveal !== undefined) { arr(st.reveal, 0, 12, 'reveal'); st.reveal.forEach(function (k) { need(typeof k === 'string' && k.length <= 24 && known[k], 'reveal id matches no element: ' + k); }); }
        });
      }
    },
    numberline: function (s) {
      need(isNum(s.min) && isNum(s.max) && s.min < s.max, 'min < max');
      need(s.step === undefined || (isNum(s.step) && s.step > 0), 'step > 0');
      if (s.marks) { arr(s.marks, 0, 12, 'marks'); s.marks.forEach(function (m) { need(isNum(m.value), 'mark value'); optStr(m.label, 20, 'mark label'); }); }
      var ends = ['open', 'closed', 'arrow'];
      if (s.intervals) {
        arr(s.intervals, 0, 4, 'intervals');
        s.intervals.forEach(function (v) {
          need(isNum(v.from) && isNum(v.to), 'interval from/to');
          need(v.left === undefined || ends.indexOf(v.left) >= 0, 'interval.left'); need(v.right === undefined || ends.indexOf(v.right) >= 0, 'interval.right');
          optStr(v.label, 24, 'interval label');
        });
      }
      if (s.jumps) { arr(s.jumps, 0, 8, 'jumps'); s.jumps.forEach(function (j) { need(isNum(j.from) && isNum(j.to), 'jump from/to'); optStr(j.label, 16, 'jump label'); }); }
    },
    chart: function (s) {
      need(['bar', 'line', 'pie', 'histogram'].indexOf(s.kind) >= 0, 'unknown chart kind');
      arr(s.labels, 2, 12, 'labels'); s.labels.forEach(function (l) { need(typeof l === 'string' && l.length <= 24, 'label'); });
      arr(s.series, 1, 4, 'series');
      s.series.forEach(function (se) {
        obj(se, 'series'); optStr(se.name, 30, 'series name'); arr(se.values, 2, 12, 'values');
        need(se.values.length === s.labels.length, 'every series needs one value per label');
        se.values.forEach(function (v) { need(isNum(v), 'value must be a number'); });
      });
      optStr(s.x_label, 40, 'x_label'); optStr(s.y_label, 40, 'y_label'); optStr(s.unit, 16, 'unit');
      if (s.kind === 'pie') {
        need(s.series.length === 1, 'pie takes one series');
        var tot = 0; s.series[0].values.forEach(function (v) { need(v >= 0, 'pie values must be >= 0'); tot += v; });
        need(tot > 0, 'pie total must be > 0');
      }
    },
    timeline: function (s) {
      arr(s.events, 2, 10, 'events');
      need(s.orientation === undefined || s.orientation === 'vertical' || s.orientation === 'horizontal', 'orientation');
      s.events.forEach(function (e) { str(e.when, 24, 'when'); str(e.label, 60, 'label'); optStr(e.detail, 140, 'detail'); });
    },
    flow: function (s) {
      arr(s.nodes, 2, 12, 'nodes'); arr(s.edges, 1, 20, 'edges');
      need(s.direction === undefined || s.direction === 'LR' || s.direction === 'TB', 'direction');
      var ids = {};
      s.nodes.forEach(function (n) {
        need(typeof n.id === 'string' && /^[a-z0-9_]{1,12}$/.test(n.id), 'bad node id'); need(!ids[n.id], 'duplicate node id');
        ids[n.id] = 1; str(n.label, 40, 'node label');
        need(n.shape === undefined || ['box', 'circle', 'diamond'].indexOf(n.shape) >= 0, 'node shape');
      });
      s.edges.forEach(function (e) { need(ids[e.from] && ids[e.to], 'edge refers to missing node'); optStr(e.label, 24, 'edge label'); });
    },
    motion: function (s) {
      var k = s.kind, p = s.params;
      need(['projectile', 'free_fall', 'uniform', 'uniform_accel'].indexOf(k) >= 0, 'unknown motion kind');
      obj(p, 'params');
      inRange(p.u, 0, 200, 'u'); inRange(p.angle_deg, 0, 90, 'angle_deg'); inRange(p.g, 1, 30, 'g'); inRange(p.h0, 0, 500, 'h0');
      inRange(p.v, -100, 100, 'v'); inRange(p.a, -50, 50, 'a'); inRange(p.t_max, 1e-9, 120, 't_max');
      var req = { projectile: ['u', 'angle_deg'], free_fall: ['h0'], uniform: ['v', 't_max'], uniform_accel: ['u', 'a', 't_max'] }[k];
      req.forEach(function (n) { need(isNum(p[n]), 'motion ' + k + ' needs param ' + n); });
      if (k === 'free_fall') need(p.h0 > 0, 'free_fall needs h0 > 0');
      if (k === 'projectile') need(p.u > 0 || (p.h0 || 0) > 0, 'projectile needs u > 0');
      if (s.show !== undefined) {
        arr(s.show, 0, 5, 'show');
        s.show.forEach(function (v) { need(['path', 'velocity_vectors', 'range', 'max_height', 'time_of_flight'].indexOf(v) >= 0, 'unknown show item'); });
        if (k === 'uniform' || k === 'uniform_accel') need(s.show.indexOf('max_height') < 0, 'max_height only applies to projectile / free_fall');
      }
    },
    circuit: function (s) {
      obj(s.battery, 'battery'); str(s.battery.voltage, 12, 'battery.voltage');
      need(s.battery.orientation === undefined || s.battery.orientation === 'normal' || s.battery.orientation === 'reversed', 'battery.orientation');
      arr(s.branches, 1, 3, 'branches');
      var parts = 0;
      function item(it, depth) {                    // part | {series:[...]} | {parallel:[[...],[...]]}, groups nest at most 2 deep
        obj(it, 'circuit item');
        need(['part', 'series', 'parallel'].filter(function (k) { return it[k] !== undefined; }).length === 1, 'circuit item must be exactly one of part / series / parallel');
        if (it.part !== undefined) {
          need(['resistor', 'bulb', 'switch', 'ammeter', 'voltmeter', 'led'].indexOf(it.part) >= 0, 'unknown part');
          optStr(it.label, 12, 'part label'); optStr(it.value, 12, 'part value');
          need(it.closed === undefined || typeof it.closed === 'boolean', 'closed must be boolean');
          parts++;
        } else {
          need(depth < 2, 'series/parallel groups nested deeper than 2 levels');
          if (it.series !== undefined) { arr(it.series, 1, 4, 'series'); it.series.forEach(function (x) { item(x, depth + 1); }); }
          else { arr(it.parallel, 2, 3, 'parallel'); it.parallel.forEach(function (br) { arr(br, 1, 3, 'parallel branch'); br.forEach(function (x) { item(x, depth + 1); }); }); }
        }
      }
      s.branches.forEach(function (b) { arr(b, 1, 4, 'branch'); b.forEach(function (x) { item(x, 0); }); });
      need(parts <= 12, 'more than 12 parts in one circuit');
    }
  };

  function validate(spec) {
    try {
      obj(spec, 'spec');
      need(typeof spec.type === 'string' && Object.prototype.hasOwnProperty.call(CHECKS, spec.type), 'unknown widget type');
      str(spec.title, 80, 'title'); str(spec.caption, 240, 'caption');
      CHECKS[spec.type](spec);
      return null;
    } catch (e) { return e.message || 'invalid'; }
  }

  /* ------------------------------------------------------------------ text measuring / wrapping inside SVG */
  function makeMeasurer(svg) {
    var t = S('text', { x: 0, y: 0, visibility: 'hidden' }, svg);
    return function (s, fs, bold) {
      t.setAttribute('font-size', fs); t.setAttribute('font-weight', bold ? 700 : 400); t.textContent = s;
      var w = 0;
      try { w = t.getComputedTextLength(); } catch (e) { w = 0; }
      return w > 0 ? w : s.length * fs * 0.6;
    };
  }
  function wrapText(meas, text, maxW, fs, bold) {
    var words = String(text).split(/\s+/), lines = [], cur = '';
    words.forEach(function (w) {
      var test = cur ? cur + ' ' + w : w;
      if (!cur || meas(test, fs, bold) <= maxW) cur = test; else { lines.push(cur); cur = w; }
    });
    if (cur) lines.push(cur);
    var out = [];
    lines.forEach(function (ln) { // break words that are still too wide
      while (meas(ln, fs, bold) > maxW && ln.length > 1) {
        var cut = ln.length - 1;
        while (cut > 1 && meas(ln.slice(0, cut), fs, bold) > maxW) cut--;
        out.push(ln.slice(0, cut)); ln = ln.slice(cut);
      }
      out.push(ln);
    });
    return out;
  }
  function textLines(parent, lines, x, y0, lh, attrs) {
    lines.forEach(function (ln, i) {
      var a = { x: x, y: y0 + i * lh };
      for (var k in attrs) a[k] = attrs[k];
      S('text', a, parent, ln);
    });
  }

  /* ------------------------------------------------------------------ small controllers */
  function ticker(wrap, ms, tick, onState) {
    var id = null;
    function stop() { if (id !== null) { clearInterval(id); id = null; } if (onState) onState(false); }
    function start() {
      if (id !== null) return;
      if (onState) onState(true);
      id = setInterval(function () { if (!wrap.isConnected || tick() === false) stop(); }, ms);
    }
    return { start: start, stop: stop, running: function () { return id !== null; } };
  }
  // Ordered reveal (timeline / flow): apply(k) shows the first k items. Starts fully visible; Play replays.
  function addReveal(wrap, L, count, apply) {
    var bar = H('div', 'arn-controls', wrap), k = count, b;
    var t = ticker(wrap, 900, function () { k++; apply(k); return k < count; },
      function (on) { b.textContent = on ? L.pause : (k >= count ? L.replay : L.play); });
    b = btn(bar, L.play, function () {
      if (t.running()) { t.stop(); return; }
      if (k >= count) { k = 1; apply(1); }
      t.start();
    });
  }

  /* ================================================================== GRAPH */
  function buildGraph(wrap, spec, L) {
    // legend: laid out in rows ABOVE the plot area so it can never cover the curve (about 6.4 px per character at 11 px)
    var W = 400, ml = 46, mr = 14, mb = 40, legItems = [], legRows = 0, lx = 0;
    spec.series.forEach(function (se, i) { if (se.label) legItems.push({ label: se.label, color: COLORS[i % COLORS.length] }); });
    legItems.forEach(function (it) {
      var w = 22 + String(it.label).replace(/\^/g, '').length * 6.4 + 14;
      if (lx > 0 && lx + w > W - ml - mr) { legRows++; lx = 0; }
      it.row = legRows; it.x = lx; lx += w;
    });
    if (legItems.length) legRows++;
    var mt = 12 + legRows * 17, HT = 300 + legRows * 17, pw = W - ml - mr, ph = HT - mt - mb;
    var svg = makeSvg(wrap, W, HT, spec), X = spec.x, Y = spec.y;
    function px(x) { return ml + (x - X.min) / (X.max - X.min) * pw; }
    function py(y) { return mt + ph - (y - Y.min) / (Y.max - Y.min) * ph; }
    var clipId = 'arn-clip' + (++uid), defs = S('defs', null, svg);
    S('rect', { x: ml, y: mt, width: pw, height: ph }, S('clipPath', { id: clipId }, defs));

    ticks(X.min, X.max, X.step || niceStep(X.max - X.min, 7)).forEach(function (v) {
      S('line', { x1: px(v), y1: mt, x2: px(v), y2: mt + ph, stroke: GRID }, svg);
      S('text', { x: px(v), y: mt + ph + 14, 'text-anchor': 'middle', 'font-size': 11, fill: MUTED }, svg, fmt(v));
    });
    ticks(Y.min, Y.max, Y.step || niceStep(Y.max - Y.min, 6)).forEach(function (v) {
      S('line', { x1: ml, y1: py(v), x2: ml + pw, y2: py(v), stroke: GRID }, svg);
      S('text', { x: ml - 6, y: py(v) + 3.8, 'text-anchor': 'end', 'font-size': 11, fill: MUTED }, svg, fmt(v));
    });
    S('rect', { x: ml, y: mt, width: pw, height: ph, fill: 'none', stroke: '#9ca3af' }, svg);
    if (X.min < 0 && X.max > 0) S('line', { x1: px(0), y1: mt, x2: px(0), y2: mt + ph, stroke: AXIS, 'stroke-width': 1.6 }, svg);
    if (Y.min < 0 && Y.max > 0) S('line', { x1: ml, y1: py(0), x2: ml + pw, y2: py(0), stroke: AXIS, 'stroke-width': 1.6 }, svg);
    if (X.label) S('text', { x: ml + pw / 2, y: HT - 6, 'text-anchor': 'middle', 'font-size': 12, 'font-style': 'italic' }, svg, X.label);
    if (Y.label) S('text', { x: 12, y: mt + ph / 2, 'text-anchor': 'middle', 'font-size': 12, 'font-style': 'italic', transform: 'rotate(-90 12 ' + (mt + ph / 2) + ')' }, svg, Y.label);

    var g = S('g', { 'clip-path': 'url(#' + clipId + ')' }, svg);
    var env = { x: 0, a: 1, b: 1, c: 1, d: 1 }, fns = [], yr = Y.max - Y.min, lim = yr * 10;

    function fnPath(f, d0, d1) {
      var N = 640, out = '', pen = false, prev = null;                                   // dense sampling: smooth curves at any width
      for (var i = 0; i <= N; i++) {
        var x = d0 + (d1 - d0) * i / N; env.x = x;
        var y = f(env);
        if (!isFinite(y)) { pen = false; prev = null; continue; }
        y = clamp(y, Y.min - lim, Y.max + lim);
        if (pen && prev !== null && ((prev > 0) !== (y > 0) && Math.abs(y - prev) > 2 * yr || Math.abs(y - prev) > 6 * yr)) pen = false; // asymptote / jump: break the line
        out += (pen ? 'L' : 'M') + r2(px(x)) + ' ' + r2(py(y));
        pen = true; prev = y;
      }
      return out || 'M0 0';
    }
    // a few points joined with `connect` are drawn as a smooth monotone curve (no overshoot) when x increases, straight segments otherwise
    function smoothPath(pp) {
      var n = pp.length, d = [], m = [], k, i;
      for (i = 0; i < n - 1; i++) d.push((pp[i + 1][1] - pp[i][1]) / (pp[i + 1][0] - pp[i][0]));
      m.push(d[0]);
      for (i = 1; i < n - 1; i++) m.push(d[i - 1] * d[i] <= 0 ? 0 : (d[i - 1] + d[i]) / 2);
      m.push(d[n - 2]);
      for (i = 0; i < n - 1; i++) {                                    // Fritsch-Carlson limiter
        if (d[i] === 0) { m[i] = 0; m[i + 1] = 0; continue; }
        var a = m[i] / d[i], b = m[i + 1] / d[i], h = a * a + b * b;
        if (h > 9) { k = 3 / Math.sqrt(h); m[i] = k * a * d[i]; m[i + 1] = k * b * d[i]; }
      }
      var out = 'M' + r2(px(pp[0][0])) + ' ' + r2(py(pp[0][1]));
      for (i = 0; i < n - 1; i++) {
        var dx = (pp[i + 1][0] - pp[i][0]) / 3;
        out += 'C' + r2(px(pp[i][0] + dx)) + ' ' + r2(py(pp[i][1] + m[i] * dx)) + ' ' + r2(px(pp[i + 1][0] - dx)) + ' ' + r2(py(pp[i + 1][1] - m[i + 1] * dx)) +
          ' ' + r2(px(pp[i + 1][0])) + ' ' + r2(py(pp[i + 1][1]));
      }
      return out;
    }
    function increasing(pp) { for (var i = 1; i < pp.length; i++) if (!(pp[i][0] > pp[i - 1][0])) return false; return true; }
    spec.series.forEach(function (se, i) {
      var color = COLORS[i % COLORS.length];
      if (se.kind === 'function') {
        var d = se.domain || [X.min, X.max];
        var path = S('path', { fill: 'none', stroke: color, 'stroke-width': 2.2, 'stroke-linejoin': 'round' }, g);
        if (se.dashed) path.setAttribute('stroke-dasharray', '6 4');
        fns.push({ f: compileExpr(se.expr), d: d, path: path });
      } else {
        var pts = se.points.map(function (p) { return r2(px(p[0])) + ',' + r2(py(p[1])); });
        if (se.connect) {
          if (se.points.length >= 3 && increasing(se.points)) S('path', { d: smoothPath(se.points), fill: 'none', stroke: color, 'stroke-width': 2.2, 'stroke-linejoin': 'round' }, g);
          else S('polyline', { points: pts.join(' '), fill: 'none', stroke: color, 'stroke-width': 2.2, 'stroke-linejoin': 'round' }, g);
        }
        se.points.forEach(function (p) { S('circle', { cx: px(p[0]), cy: py(p[1]), r: 3.6, fill: color, stroke: '#fff', 'stroke-width': 1 }, g); });
      }
    });
    function drawFns() { fns.forEach(function (o) { o.path.setAttribute('d', fnPath(o.f, o.d[0], o.d[1])); }); }

    (spec.marks || []).forEach(function (m) {
      S('circle', { cx: px(m.x), cy: py(m.y), r: 4.5, fill: '#fff', stroke: INK, 'stroke-width': 2 }, svg);
      if (m.label) {
        var right = px(m.x) < ml + pw - 40;
        S('text', { x: px(m.x) + (right ? 7 : -7), y: py(m.y) - 7, 'font-size': 11.5, 'font-weight': 700, 'text-anchor': right ? 'start' : 'end',
                    stroke: '#fff', 'stroke-width': 3.5, 'stroke-linejoin': 'round', 'paint-order': 'stroke' }, svg, m.label);   // halo keeps the label readable over the curve
      }
    });
    legItems.forEach(function (it) {
      var y = 8 + it.row * 17 + 10, x = ml + it.x;
      S('rect', { x: x, y: y - 5, width: 16, height: 4, rx: 2, fill: it.color }, svg);
      S('text', { x: x + 22, y: y, 'font-size': 11 }, svg, it.label);
    });

    var an = spec.animate;
    if (!an) { drawFns(); return; }
    var steps = an.steps || 20, idx = 0, label = S('text', { x: ml + pw - 6, y: mt + 16, 'text-anchor': 'end', 'font-size': 12, 'font-weight': 700, fill: '#b45309' }, svg);
    function setIdx(i) {
      idx = i; var v = an.min + (an.max - an.min) * i / (steps - 1);
      env[an.param] = v; label.textContent = an.param + ' = ' + fmt(r2(v)); slider.value = i; drawFns();
    }
    var bar = H('div', 'arn-controls', wrap), b;
    var slider = H('input', 'arn-range', bar); slider.type = 'range'; slider.min = 0; slider.max = steps - 1; slider.step = 1;
    slider.setAttribute('aria-label', an.param);
    var t = ticker(wrap, 350, function () { setIdx((idx + 1) % steps); }, function (on) { b.textContent = on ? L.pause : L.play; });
    b = btn(bar, L.play, function () { if (t.running()) t.stop(); else t.start(); });
    bar.insertBefore(b, slider);
    slider.addEventListener('input', function () { t.stop(); setIdx(parseInt(slider.value, 10)); });
    setIdx(0);
  }

  /* ================================================================== GEOMETRY */
  function buildGeometry(wrap, spec, L) {
    var W = 400, HT = 320, pad = 42, P = spec.points, names = Object.keys(P);
    var svg = makeSvg(wrap, W, HT, spec);
    var xs = [], ys = [];
    names.forEach(function (n) { xs.push(P[n][0]); ys.push(P[n][1]); });
    (spec.circles || []).forEach(function (c) { var o = P[c.center]; xs.push(o[0] - c.radius, o[0] + c.radius); ys.push(o[1] - c.radius, o[1] + c.radius); });
    (spec.labels || []).forEach(function (l) { xs.push(l.at[0]); ys.push(l.at[1]); });
    var minX = Math.min.apply(null, xs), maxX = Math.max.apply(null, xs), minY = Math.min.apply(null, ys), maxY = Math.max.apply(null, ys);
    var dx = (maxX - minX) || 1, dy = (maxY - minY) || 1, sc = Math.min((W - 2 * pad) / dx, (HT - 2 * pad) / dy);
    function X(x) { return (W - dx * sc) / 2 + (x - minX) * sc; }
    function Y(y) { return HT - ((HT - dy * sc) / 2 + (y - minY) * sc); }
    var cx = 0, cy = 0;
    names.forEach(function (n) { cx += X(P[n][0]) / names.length; cy += Y(P[n][1]) / names.length; });

    var els = [];                                  // {node, keys, needs}
    function add(node, keys, needs) { els.push({ node: node, keys: keys.filter(Boolean), needs: needs || [] }); }

    (spec.polygons || []).forEach(function (pg, i) {
      var pts = pg.map(function (n) { return r2(X(P[n][0])) + ',' + r2(Y(P[n][1])); }).join(' ');
      add(S('polygon', { points: pts, fill: COLORS[i % COLORS.length], 'fill-opacity': 0.13, stroke: COLORS[i % COLORS.length], 'stroke-width': 1.5 }, svg),
        [pg.join('')], pg);
    });
    (spec.circles || []).forEach(function (c) {
      var o = P[c.center], g = S('g', null, svg);
      S('circle', { cx: X(o[0]), cy: Y(o[1]), r: c.radius * sc, fill: 'none', stroke: '#2563eb', 'stroke-width': 1.8 }, g);
      if (c.label) S('text', { x: X(o[0]) + c.radius * sc * 0.72 + 4, y: Y(o[1]) - c.radius * sc * 0.72 - 3, 'font-size': 11, fill: '#2563eb', 'font-style': 'italic' }, g, c.label);
      add(g, [c.label, 'circle'], [c.center]);
    });
    (spec.segments || []).forEach(function (sg) {
      var a = P[sg[0]], b = P[sg[1]];
      add(S('line', { x1: X(a[0]), y1: Y(a[1]), x2: X(b[0]), y2: Y(b[1]), stroke: INK, 'stroke-width': 2, 'stroke-linecap': 'round' }, svg),
        [sg[0] + sg[1]], sg);
    });
    (spec.angles || []).forEach(function (an) {
      var V = P[an.at], A = P[an.from], B = P[an.to], vx = X(V[0]), vy = Y(V[1]);
      var a1 = Math.atan2(Y(A[1]) - vy, X(A[0]) - vx), a2 = Math.atan2(Y(B[1]) - vy, X(B[0]) - vx);
      var diff = a2 - a1; while (diff > Math.PI) diff -= 2 * Math.PI; while (diff <= -Math.PI) diff += 2 * Math.PI;
      var l1 = Math.hypot(X(A[0]) - vx, Y(A[1]) - vy), l2 = Math.hypot(X(B[0]) - vx, Y(B[1]) - vy);
      var r = Math.max(10, Math.min(26, 0.4 * Math.min(l1, l2))), deg = Math.abs(diff) * 180 / Math.PI, g = S('g', null, svg);
      if (Math.abs(deg - 90) < 0.6) {
        var s = Math.min(14, r), p1 = [vx + s * Math.cos(a1), vy + s * Math.sin(a1)], p2 = [vx + s * Math.cos(a2), vy + s * Math.sin(a2)];
        var p3 = [p1[0] + s * Math.cos(a2), p1[1] + s * Math.sin(a2)];
        S('path', { d: 'M' + r2(p1[0]) + ' ' + r2(p1[1]) + 'L' + r2(p3[0]) + ' ' + r2(p3[1]) + 'L' + r2(p2[0]) + ' ' + r2(p2[1]), fill: 'none', stroke: '#dc2626', 'stroke-width': 1.5 }, g);
      } else {
        S('path', { d: 'M' + r2(vx + r * Math.cos(a1)) + ' ' + r2(vy + r * Math.sin(a1)) + 'A' + r2(r) + ' ' + r2(r) + ' 0 0 ' + (diff > 0 ? 1 : 0) + ' ' +
          r2(vx + r * Math.cos(a2)) + ' ' + r2(vy + r * Math.sin(a2)), fill: 'none', stroke: '#dc2626', 'stroke-width': 1.8 }, g);
      }
      var shownLabel = an.label || (Math.round(deg * 10) / 10) + '\u00b0';        // no label given: show the value computed from the coordinates
      var mid = a1 + diff / 2, lr = r + 13;
      S('text', { x: vx + lr * Math.cos(mid), y: vy + lr * Math.sin(mid) + 4, 'text-anchor': 'middle', 'font-size': 11, 'font-weight': 700, fill: '#b91c1c' }, g, shownLabel);
      add(g, [an.label, 'angle'], [an.at, an.from, an.to]);
    });
    var pointEls = {};
    var nbrs = {};                                 // incident directions (screen angles) per point
    names.forEach(function (n) { nbrs[n] = []; });
    function link(a, b) {
      if (a === b) return;
      nbrs[a].push(Math.atan2(Y(P[b][1]) - Y(P[a][1]), X(P[b][0]) - X(P[a][0])));
      nbrs[b].push(Math.atan2(Y(P[a][1]) - Y(P[b][1]), X(P[a][0]) - X(P[b][0])));
    }
    (spec.segments || []).forEach(function (sg) { link(sg[0], sg[1]); });
    (spec.circles || []).forEach(function (c) { if (nbrs[c.center].length === 0) nbrs[c.center].push(Math.atan2(-1, 0)); });
    function labelAngle(n, x, y) {
      var a = nbrs[n].slice().sort(function (p, q) { return p - q; });
      if (!a.length) return Math.atan2(y - cy, x - cx);
      var best = -1, mid = 0;
      for (var i = 0; i < a.length; i++) {
        var nx = i + 1 < a.length ? a[i + 1] : a[0] + 2 * Math.PI, gap = nx - a[i];
        if (gap > best + 1e-9) { best = gap; mid = a[i] + gap / 2; }
      }
      return mid;
    }
    names.forEach(function (n) {
      var x = X(P[n][0]), y = Y(P[n][1]), g = S('g', null, svg), ang = labelAngle(n, x, y);
      S('circle', { cx: x, cy: y, r: 3.8, fill: INK }, g);
      S('text', { x: x + Math.cos(ang) * 13, y: y + Math.sin(ang) * 13 + 4.5, 'text-anchor': 'middle', 'font-size': 14, 'font-weight': 700 }, g, n);
      pointEls[n] = { node: g, keys: [n], needs: [] };
      els.push(pointEls[n]);
    });
    (spec.labels || []).forEach(function (l) {
      add(S('text', { x: X(l.at[0]), y: Y(l.at[1]), 'text-anchor': 'middle', 'font-size': 12, fill: '#374151' }, svg, l.text), [l.text], []);
    });

    var steps = spec.steps || [];
    if (!steps.length) return;
    var mentioned = {}, cur = 0;
    steps.forEach(function (s) { (s.reveal || []).forEach(function (k) { mentioned[k] = true; }); });
    var bar = H('div', 'arn-controls', wrap), prev = btn(bar, '◀ ' + L.back, function () { go(cur - 1); });
    var ind = H('span', null, bar), next = btn(bar, L.next + ' ▶', function () { go(cur + 1); });
    var note = H('div', 'arn-note', wrap);
    function own(el, seen) {
      var gated = false, shown = false;
      el.keys.forEach(function (k) { if (mentioned[k]) { gated = true; if (seen[k]) shown = true; } });
      return !gated || shown;
    }
    function go(i) {
      cur = clamp(i, 0, steps.length - 1);
      var seen = {};
      for (var j = 0; j <= cur; j++) (steps[j].reveal || []).forEach(function (k) { seen[k] = true; });
      var pvis = {};
      names.forEach(function (n) { pvis[n] = own(pointEls[n], seen); });
      els.forEach(function (el) {
        var v = own(el, seen) && el.needs.every(function (n) { return pvis[n]; });
        el.node.style.display = v ? '' : 'none';
      });
      ind.textContent = L.step + ' ' + (cur + 1) + ' / ' + steps.length;
      note.textContent = steps[cur].note;
      prev.disabled = cur === 0; next.disabled = cur === steps.length - 1;
    }
    go(0);
  }

  /* ================================================================== NUMBER LINE */
  function buildNumberline(wrap, spec, L) {
    var W = 400, HT = 150, m = 26, ly = 88, pw = W - 2 * m, mn = spec.min, mx = spec.max;
    var svg = makeSvg(wrap, W, HT, spec), defs = S('defs', null, svg);
    var idm = 'arn-nl' + (++uid), mk = addMarker(defs, idm, AXIS), mkJump = addMarker(defs, idm + 'j', '#7c3aed');
    if (!(spec.jumps && spec.jumps.length)) svg.setAttribute('viewBox', '0 36 ' + W + ' ' + (HT - 36));   // no arcs: trim the empty top
    function X(v) { return m + (clamp(v, mn, mx) - mn) / (mx - mn) * pw; }
    S('line', { x1: 8, y1: ly, x2: W - 8, y2: ly, stroke: AXIS, 'stroke-width': 2, 'marker-end': mk, 'marker-start': mk }, svg);
    ticks(mn, mx, spec.step || niceStep(mx - mn, 8)).forEach(function (v) {
      S('line', { x1: X(v), y1: ly - 5, x2: X(v), y2: ly + 5, stroke: AXIS, 'stroke-width': 1.5 }, svg);
      S('text', { x: X(v), y: ly + 21, 'text-anchor': 'middle', 'font-size': 11, fill: MUTED }, svg, fmt(v));
    });
    (spec.intervals || []).forEach(function (iv, i) {
      var color = COLORS[i % COLORS.length], lo = Math.min(iv.from, iv.to), hi = Math.max(iv.from, iv.to);
      var left = iv.left || 'closed', right = iv.right || 'closed', x1 = X(lo), x2 = X(hi);
      var xa = left === 'arrow' ? 17 : x1, xb = right === 'arrow' ? W - 17 : x2;
      S('line', { x1: xa, y1: ly, x2: xb, y2: ly, stroke: color, 'stroke-width': 6, 'stroke-opacity': 0.85 }, svg);
      function end(kind, x, dir) {
        if (kind === 'arrow') S('polygon', { points: (x + dir * 17) + ',' + ly + ' ' + x + ',' + (ly - 7) + ' ' + x + ',' + (ly + 7), fill: color }, svg);
        else S('circle', { cx: x, cy: ly, r: 5.8, fill: kind === 'open' ? '#fff' : color, stroke: color, 'stroke-width': 2.5 }, svg);
      }
      end(left, left === 'arrow' ? 17 : x1, -1); end(right, right === 'arrow' ? W - 17 : x2, 1);
      if (iv.label) S('text', { x: (xa + xb) / 2, y: ly - 16 - (i % 2) * 14, 'text-anchor': 'middle', 'font-size': 12, 'font-weight': 700, fill: color }, svg, iv.label);
    });
    (spec.jumps || []).forEach(function (j, i) {
      var x1 = X(j.from), x2 = X(j.to), h = Math.min(46, 16 + 0.15 * Math.abs(x2 - x1)), cxm = (x1 + x2) / 2, y0 = ly - 7;
      S('path', { d: 'M' + x1 + ' ' + y0 + ' Q' + cxm + ' ' + (y0 - 2 * h) + ' ' + x2 + ' ' + y0, fill: 'none', stroke: '#7c3aed', 'stroke-width': 2, 'marker-end': mkJump }, svg);
      if (j.label) S('text', { x: cxm, y: y0 - h - 5, 'text-anchor': 'middle', 'font-size': 12, 'font-weight': 700, fill: '#7c3aed' }, svg, j.label);
    });
    (spec.marks || []).forEach(function (mkd) {
      S('circle', { cx: X(mkd.value), cy: ly, r: 5, fill: '#dc2626', stroke: '#fff', 'stroke-width': 1.5 }, svg);
      S('text', { x: X(mkd.value), y: ly + 40, 'text-anchor': 'middle', 'font-size': 12, 'font-weight': 700, fill: '#dc2626' }, svg, mkd.label || fmt(mkd.value));
    });
  }

  /* ================================================================== CHART */
  function buildChart(wrap, spec, L) {
    var kind = spec.kind, W = 400, svg = makeSvg(wrap, W, 300, spec), meas = makeMeasurer(svg), n = spec.labels.length;
    var unit = spec.unit ? ' ' + spec.unit : '';

    if (kind === 'pie') {
      var vals = spec.series[0].values, tot = vals.reduce(function (a, b) { return a + b; }, 0), cx = W / 2, cy = 104, R = 86, ang = -Math.PI / 2;
      vals.forEach(function (v, i) {
        if (v <= 0) return;
        var a2 = ang + v / tot * 2 * Math.PI, color = COLORS[i % COLORS.length];
        if (v / tot > 0.9999) S('circle', { cx: cx, cy: cy, r: R, fill: color, stroke: '#fff', 'stroke-width': 2 }, svg);
        else S('path', { d: 'M' + cx + ' ' + cy + 'L' + r2(cx + R * Math.cos(ang)) + ' ' + r2(cy + R * Math.sin(ang)) + 'A' + R + ' ' + R + ' 0 ' + (a2 - ang > Math.PI ? 1 : 0) + ' 1 ' +
          r2(cx + R * Math.cos(a2)) + ' ' + r2(cy + R * Math.sin(a2)) + 'Z', fill: color, stroke: '#fff', 'stroke-width': 2 }, svg);
        if (v / tot >= 0.06) {
          var mid = (ang + a2) / 2;
          S('text', { x: cx + R * 0.62 * Math.cos(mid), y: cy + R * 0.62 * Math.sin(mid) + 4, 'text-anchor': 'middle', 'font-size': 12, 'font-weight': 700, fill: '#fff' }, svg, Math.round(v / tot * 100) + '%');
        }
        ang = a2;
      });
      var ly0 = 218;
      spec.labels.forEach(function (lb, i) {
        var y = ly0 + i * 18;
        S('rect', { x: 60, y: y - 10, width: 12, height: 12, rx: 2, fill: COLORS[i % COLORS.length] }, svg);
        S('text', { x: 80, y: y, 'font-size': 12 }, svg, lb + ': ' + fmt(vals[i]) + unit + ' (' + Math.round(vals[i] / tot * 100) + '%)');
      });
      svg.setAttribute('viewBox', '0 0 ' + W + ' ' + (ly0 + n * 18 + 4));
      return;
    }

    // axes charts: bar / line / histogram
    var ns = spec.series.length, legendH = ns > 1 ? 24 : 0, ml = 48, mr = 14, mt = 12 + legendH, pw = W - ml - mr;
    var slot = pw / n, rotate = spec.labels.some(function (l) { return meas(l, 11, false) > slot - 4; });
    var mb = rotate ? 70 : 40, ph = 300 - mt - mb;
    var lo = 0, hi = 0;
    spec.series.forEach(function (se) { se.values.forEach(function (v) { lo = Math.min(lo, v); hi = Math.max(hi, v); }); });
    if (hi === lo) hi = lo + 1;
    var step = niceStep(hi - lo, 5);
    lo = Math.floor(lo / step + 1e-9) * step; hi = Math.ceil(hi / step - 1e-9) * step;
    function py(v) { return mt + ph - (v - lo) / (hi - lo) * ph; }
    ticks(lo, hi, step).forEach(function (v) {
      S('line', { x1: ml, y1: py(v), x2: ml + pw, y2: py(v), stroke: GRID }, svg);
      S('text', { x: ml - 6, y: py(v) + 3.5, 'text-anchor': 'end', 'font-size': 10, fill: MUTED }, svg, fmt(v));
    });
    S('line', { x1: ml, y1: mt, x2: ml, y2: mt + ph, stroke: AXIS }, svg);
    S('line', { x1: ml, y1: py(0), x2: ml + pw, y2: py(0), stroke: AXIS, 'stroke-width': 1.5 }, svg);

    var gap = kind === 'histogram' ? 0 : slot * 0.2, bw = (slot - gap) / ns;
    spec.series.forEach(function (se, si) {
      var color = COLORS[si % COLORS.length];
      if (kind === 'line') {
        var pts = se.values.map(function (v, i) { return r2(ml + (i + 0.5) * slot) + ',' + r2(py(v)); });
        S('polyline', { points: pts.join(' '), fill: 'none', stroke: color, 'stroke-width': 2.2, 'stroke-linejoin': 'round' }, svg);
        se.values.forEach(function (v, i) {
          S('circle', { cx: ml + (i + 0.5) * slot, cy: py(v), r: 3.8, fill: color, stroke: '#fff', 'stroke-width': 1 }, svg);
          if (ns === 1 && n <= 8) S('text', { x: ml + (i + 0.5) * slot, y: py(v) - 8, 'text-anchor': 'middle', 'font-size': 10 }, svg, fmt(v));
        });
      } else {
        se.values.forEach(function (v, i) {
          var x = ml + i * slot + gap / 2 + si * bw, y0 = py(0), y1 = py(v);
          S('rect', { x: x, y: Math.min(y0, y1), width: Math.max(bw, 1), height: Math.abs(y0 - y1), fill: color, stroke: kind === 'histogram' ? '#fff' : 'none', 'fill-opacity': 0.92 }, svg);
          if (ns * n <= 10) S('text', { x: x + bw / 2, y: v >= 0 ? y1 - 4 : y1 + 12, 'text-anchor': 'middle', 'font-size': 10 }, svg, fmt(v));
        });
      }
    });
    spec.labels.forEach(function (lb, i) {
      var x = ml + (i + 0.5) * slot, y = mt + ph + 14;
      if (rotate) S('text', { x: x, y: y - 2, 'text-anchor': 'end', 'font-size': 11, transform: 'rotate(-40 ' + x + ' ' + (y - 2) + ')' }, svg, lb);
      else S('text', { x: x, y: y, 'text-anchor': 'middle', 'font-size': 11 }, svg, lb);
    });
    if (spec.x_label) S('text', { x: ml + pw / 2, y: 294, 'text-anchor': 'middle', 'font-size': 12, 'font-style': 'italic' }, svg, spec.x_label);
    var yl = spec.y_label ? spec.y_label + (spec.unit ? ' (' + spec.unit + ')' : '') : (spec.unit || '');
    if (yl) S('text', { x: 12, y: mt + ph / 2, 'text-anchor': 'middle', 'font-size': 12, 'font-style': 'italic', transform: 'rotate(-90 12 ' + (mt + ph / 2) + ')' }, svg, yl);
    if (ns > 1) { // legend row
      var x = ml;
      spec.series.forEach(function (se, i) {
        S('rect', { x: x, y: 8, width: 12, height: 12, rx: 2, fill: COLORS[i % COLORS.length] }, svg);
        S('text', { x: x + 17, y: 18, 'font-size': 11 }, svg, se.name);
        x += 17 + meas(se.name, 11, false) + 16;
      });
    }
  }

  /* ================================================================== TIMELINE */
  function buildTimeline(wrap, spec, L) {
    if (spec.orientation === 'horizontal') return buildTimelineH(wrap, spec, L);
    var W = 400, whenX = 96, lineX = 108, textX = 124, textW = W - textX - 8;
    var svg = makeSvg(wrap, W, 100, spec), meas = makeMeasurer(svg), y = 14, items = [], first = null, last = null;
    var line = S('line', { stroke: '#9ca3af', 'stroke-width': 2 }, svg);
    spec.events.forEach(function (ev, i) {
      var g = S('g', { 'class': 'arn-fade' }, svg);
      var wl = wrapText(meas, ev.when, whenX - 6, 12, true), ll = wrapText(meas, ev.label, textW, 13, true);
      var dl = ev.detail ? wrapText(meas, ev.detail, textW, 11.5, false) : [];
      var h = Math.max(ll.length * 17 + dl.length * 15, wl.length * 15);
      textLines(g, wl, whenX, y + 13, 15, { 'text-anchor': 'end', 'font-size': 12, 'font-weight': 700, fill: COLORS[i % COLORS.length] });
      textLines(g, ll, textX, y + 13, 17, { 'font-size': 13, 'font-weight': 700 });
      textLines(g, dl, textX, y + 13 + ll.length * 17 - 2, 15, { 'font-size': 11.5, fill: '#4b5563' });
      S('circle', { cx: lineX, cy: y + 8, r: 6, fill: COLORS[i % COLORS.length], stroke: '#fff', 'stroke-width': 2 }, g);
      if (first === null) first = y + 8; last = y + 8;
      items.push(g);
      y += h + 16;
    });
    line.setAttribute('x1', lineX); line.setAttribute('x2', lineX); line.setAttribute('y1', first); line.setAttribute('y2', last);
    svg.setAttribute('viewBox', '0 0 ' + W + ' ' + Math.ceil(y));
    finishReveal(wrap, spec, L, items);
  }

  // Horizontal timeline: one column per event. Wide ones are shown at 1:1 and scroll sideways (see placeSvg).
  function buildTimelineH(wrap, spec, L) {
    var n = spec.events.length, m = 8, vw = Math.max(n * 132 + 2 * m, 300), step = (vw - 2 * m) / n, tw = step - 14;
    var svg = makeSvg(wrap, vw, 100, spec), meas = makeMeasurer(svg);
    var prep = spec.events.map(function (ev) {
      return { wl: wrapText(meas, ev.when, tw, 12, true), ll: wrapText(meas, ev.label, tw, 12.5, true), dl: ev.detail ? wrapText(meas, ev.detail, tw, 11, false) : [] };
    });
    var whenH = Math.max.apply(null, prep.map(function (p) { return p.wl.length; })) * 15;
    var lineY = 10 + whenH + 12, textH = Math.max.apply(null, prep.map(function (p) { return p.ll.length * 16 + p.dl.length * 14; }));
    S('line', { x1: m + step / 2, y1: lineY, x2: vw - m - step / 2, y2: lineY, stroke: '#9ca3af', 'stroke-width': 2 }, svg);
    var items = [];
    prep.forEach(function (p, i) {
      var cx = m + step * (i + 0.5), color = COLORS[i % COLORS.length], g = S('g', { 'class': 'arn-fade' }, svg);
      textLines(g, p.wl, cx, lineY - 14 - (p.wl.length - 1) * 15, 15, { 'text-anchor': 'middle', 'font-size': 12, 'font-weight': 700, fill: color });
      S('circle', { cx: cx, cy: lineY, r: 6, fill: color, stroke: '#fff', 'stroke-width': 2 }, g);
      textLines(g, p.ll, cx, lineY + 24, 16, { 'text-anchor': 'middle', 'font-size': 12.5, 'font-weight': 700 });
      textLines(g, p.dl, cx, lineY + 23 + p.ll.length * 16, 14, { 'text-anchor': 'middle', 'font-size': 11, fill: '#4b5563' });
      items.push(g);
    });
    var vh = Math.ceil(lineY + 24 + textH + 8);
    svg.setAttribute('viewBox', '0 0 ' + vw + ' ' + vh);
    placeSvg(wrap, svg, vw, L);
    finishReveal(wrap, spec, L, items);
  }

  function finishReveal(wrap, spec, L, items) {
    if (spec.animate) addReveal(wrap, L, items.length, function (k) {
      items.forEach(function (g, i) { g.setAttribute('class', 'arn-fade' + (i < k ? '' : ' arn-hide')); });
    });
  }

  /* ================================================================== FLOW */
  function flowLayers(spec) {
    var nodes = spec.nodes, n = nodes.length, idx = {}, out = [], indeg = [], i;
    nodes.forEach(function (nd, k) { idx[nd.id] = k; out.push([]); indeg.push(0); });
    spec.edges.forEach(function (e) { out[idx[e.from]].push(idx[e.to]); indeg[idx[e.to]]++; });
    var state = [], back = {};
    function dfs(u) {
      state[u] = 1;
      out[u].forEach(function (v) { if (state[v] === 1) back[u + '>' + v] = true; else if (!state[v]) dfs(v); });
      state[u] = 2;
    }
    for (i = 0; i < n; i++) if (indeg[i] === 0 && !state[i]) dfs(i);
    for (i = 0; i < n; i++) if (!state[i]) dfs(i);
    var layer = [];
    for (i = 0; i < n; i++) layer.push(0);
    for (var pass = 0; pass < n; pass++) {
      spec.edges.forEach(function (e) {
        var u = idx[e.from], v = idx[e.to];
        if (!back[u + '>' + v] && u !== v && layer[v] < layer[u] + 1) layer[v] = layer[u] + 1;
      });
    }
    var hasIn = [], mnOut = [];                      // pull pure sources next to their first successor (avoids long edges)
    for (i = 0; i < n; i++) { hasIn.push(false); mnOut.push(Infinity); }
    spec.edges.forEach(function (e) {
      var u = idx[e.from], v = idx[e.to];
      if (back[u + '>' + v] || u === v) return;
      hasIn[v] = true; mnOut[u] = Math.min(mnOut[u], layer[v]);
    });
    for (i = 0; i < n; i++) if (!hasIn[i] && mnOut[i] < Infinity && mnOut[i] - 1 > layer[i]) layer[i] = mnOut[i] - 1;
    var maxL = Math.max.apply(null, layer), cols = [];
    for (i = 0; i <= maxL; i++) cols.push([]);
    for (i = 0; i < n; i++) cols[layer[i]].push(i);
    var order = {};
    cols.forEach(function (c) { c.forEach(function (v, k) { order[v] = k; }); });
    for (var l = 1; l <= maxL; l++) { // barycentre ordering
      var bc = {};
      cols[l].forEach(function (v) {
        var s = 0, c = 0;
        spec.edges.forEach(function (e) { var a = idx[e.from], b = idx[e.to]; if (b === v && layer[a] < l && !back[a + '>' + b]) { s += order[a]; c++; } });
        bc[v] = c ? s / c : order[v];
      });
      cols[l].sort(function (p, q) { return bc[p] - bc[q] || p - q; });
      cols[l].forEach(function (v, k) { order[v] = k; });
    }
    return { idx: idx, layer: layer, cols: cols, order: order, back: back, maxL: maxL };
  }

  function buildFlow(wrap, spec, L) {
    function shapeDims(nd) {
      var s = nd.shape || 'box';
      return s === 'diamond' ? { w: 120, h: 70, tw: 78 } : s === 'circle' ? { w: 76, h: 76, tw: 60 } : { w: 100, h: 46, tw: 88 };
    }
    var lay = flowLayers(spec), nodes = spec.nodes, n = nodes.length, CW = 108, CH = 62, widest = 0;
    nodes.forEach(function (nd) { CH = Math.max(CH, shapeDims(nd).h + 4); });
    lay.cols.forEach(function (c) { widest = Math.max(widest, c.length); });
    var dir = spec.direction || 'TB';               // LR / TB are always honoured; wide graphs scroll sideways (placeSvg)
    var lab = spec.edges.some(function (e) { return e.label; }), gx = dir === 'LR' ? (lab ? 68 : 40) : 22, gy = dir === 'LR' ? 20 : (lab ? 46 : 38), m = 16;   // more room when edges carry labels
    var svg = makeSvg(wrap, 400, 300, spec), meas = makeMeasurer(svg), defs = S('defs', null, svg);
    var mk = addMarker(defs, 'arn-fl' + (++uid), AXIS);

    var pos = [];                                   // node centres
    var span = Math.max(widest, 1);
    nodes.forEach(function (nd, i) {
      var l = lay.layer[i], cnt = lay.cols[l].length, o = lay.order[i] + (span - cnt) / 2;
      if (dir === 'LR') pos.push([m + CW / 2 + l * (CW + gx), m + CH / 2 + o * (CH + gy)]);
      else pos.push([m + CW / 2 + o * (CW + gx), m + CH / 2 + l * (CH + gy)]);
    });
    var bb = { x0: Infinity, y0: Infinity, x1: -Infinity, y1: -Infinity };
    function grow(x, y, pad) { bb.x0 = Math.min(bb.x0, x - pad); bb.y0 = Math.min(bb.y0, y - pad); bb.x1 = Math.max(bb.x1, x + pad); bb.y1 = Math.max(bb.y1, y + pad); }
    pos.forEach(function (p) { grow(p[0] - CW / 2, p[1] - CH / 2, m); grow(p[0] + CW / 2, p[1] + CH / 2, m); });
    var edgeLayer = S('g', null, svg), nodeLayer = S('g', null, svg), nodeEls = [], edgeEls = [];

    nodes.forEach(function (nd, i) {
      var g = S('g', { 'class': 'arn-fade' }, nodeLayer), s = nd.shape || 'box', d = shapeDims(nd), c = pos[i], color = COLORS[i % COLORS.length];
      var common = { fill: '#f8fafc', stroke: color, 'stroke-width': 2 };
      if (s === 'diamond') S('polygon', { points: c[0] + ',' + (c[1] - d.h / 2) + ' ' + (c[0] + d.w / 2) + ',' + c[1] + ' ' + c[0] + ',' + (c[1] + d.h / 2) + ' ' + (c[0] - d.w / 2) + ',' + c[1], fill: common.fill, stroke: color, 'stroke-width': 2 }, g);
      else if (s === 'circle') S('circle', { cx: c[0], cy: c[1], r: d.w / 2, fill: common.fill, stroke: color, 'stroke-width': 2 }, g);
      else S('rect', { x: c[0] - d.w / 2, y: c[1] - d.h / 2, width: d.w, height: d.h, rx: 7, fill: common.fill, stroke: color, 'stroke-width': 2 }, g);
      var fs = 11.5, lines = wrapText(meas, nd.label, d.tw, fs, false);
      for (; fs > 8.5; fs -= 0.5) {            // shrink until no word is broken and at most 3 lines
        lines = wrapText(meas, nd.label, d.tw, fs, false);
        if (lines.length <= 3 && nd.label.split(/\s+/).every(function (w) { return meas(w, fs, false) <= d.tw; })) break;
      }
      var lh = fs * 1.2;
      textLines(g, lines, c[0], c[1] - (lines.length - 1) * lh / 2 + fs * 0.35, lh, { 'text-anchor': 'middle', 'font-size': fs });
      nodeEls.push(g);
    });
    function edgeT(nd, ux, uy) {                    // distance from node centre to its border along unit vector (ux,uy)
      var s = nd.shape || 'box', d = shapeDims(nd), ax = Math.abs(ux) + 1e-9, ay = Math.abs(uy) + 1e-9;
      if (s === 'circle') return d.w / 2;
      if (s === 'diamond') return 1 / (ax / (d.w / 2) + ay / (d.h / 2));
      return Math.min((d.w / 2) / ax, (d.h / 2) / ay);
    }
    function norm(vx, vy) { var l = Math.hypot(vx, vy) || 1; return [vx / l, vy / l]; }
    function edgeLabel(g, e, x, y, anchor) {
      S('text', { x: x, y: y + 4, 'text-anchor': anchor || 'middle', 'font-size': 11, 'font-weight': 700, fill: '#b45309', stroke: '#fff', 'stroke-width': 4, 'paint-order': 'stroke' }, g, e.label);
    }
    spec.edges.forEach(function (e) {
      var u = lay.idx[e.from], v = lay.idx[e.to], g = S('g', { 'class': 'arn-fade' }, edgeLayer);
      if (u === v) {                                // self-loop: a small loop on top (LR) or on the right (TB)
        var nd = nodes[u], c0 = pos[u], ob = dir === 'LR' ? [0, -1] : [1, 0], ang = Math.atan2(ob[1], ob[0]), R = 44;
        var ua = [Math.cos(ang - 0.55), Math.sin(ang - 0.55)], ub = [Math.cos(ang + 0.55), Math.sin(ang + 0.55)];
        var ta = edgeT(nd, ua[0], ua[1]) + 1, tb = edgeT(nd, ub[0], ub[1]) + 3;
        var s1 = [c0[0] + ua[0] * ta, c0[1] + ua[1] * ta], s2 = [c0[0] + ub[0] * tb, c0[1] + ub[1] * tb];
        S('path', { d: 'M' + r2(s1[0]) + ' ' + r2(s1[1]) + 'C' + r2(s1[0] + ob[0] * R) + ' ' + r2(s1[1] + ob[1] * R) + ' ' + r2(s2[0] + ob[0] * R) + ' ' + r2(s2[1] + ob[1] * R) + ' ' + r2(s2[0]) + ' ' + r2(s2[1]),
          fill: 'none', stroke: AXIS, 'stroke-width': 1.6, 'marker-end': mk }, g);
        var apex = [(s1[0] + s2[0]) / 2 + ob[0] * R * 0.75, (s1[1] + s2[1]) / 2 + ob[1] * R * 0.75];
        grow(apex[0], apex[1], 12);
        if (e.label) {
          var lw0 = meas(e.label, 11, true);
          if (dir === 'LR') { edgeLabel(g, e, apex[0], apex[1] - 10, 'middle'); grow(apex[0] - lw0 / 2, apex[1] - 24, 8); grow(apex[0] + lw0 / 2, apex[1], 8); }
          else { edgeLabel(g, e, apex[0] + 6, apex[1], 'start'); grow(apex[0] + 6 + lw0, apex[1], 8); }
        }
        edgeEls.push({ g: g, at: u });
        return;
      }
      var A = pos[u], B = pos[v], dl = Math.abs(lay.layer[u] - lay.layer[v]), isBack = !!lay.back[u + '>' + v];
      var opposite = spec.edges.some(function (o) { return o.from === e.to && o.to === e.from; });
      var curved = dl >= 2 || isBack || opposite || (dl === 0 && Math.abs(lay.order[u] - lay.order[v]) > 1), d, lx, ly;
      if (!curved) {
        var dv = norm(B[0] - A[0], B[1] - A[1]), t1 = edgeT(nodes[u], dv[0], dv[1]) + 2, t2 = edgeT(nodes[v], dv[0], dv[1]) + 3;
        var p1 = [A[0] + dv[0] * t1, A[1] + dv[1] * t1], p2 = [B[0] - dv[0] * t2, B[1] - dv[1] * t2];
        d = 'M' + r2(p1[0]) + ' ' + r2(p1[1]) + 'L' + r2(p2[0]) + ' ' + r2(p2[1]); lx = (p1[0] + p2[0]) / 2; ly = (p1[1] + p2[1]) / 2;
      } else {
        var mx = (A[0] + B[0]) / 2, my = (A[1] + B[1]) / 2, side = isBack || opposite ? 1 : -1, dist = (dir === 'LR' ? CH : CW) / 2 + 24 + 14 * Math.max(0, dl - 1);
        if (dl <= 1 && !isBack && opposite) dist = 22;
        if (dl === 1 && opposite) dist = 22;
        var cp = dir === 'LR' ? [mx, my + side * 2 * dist] : [mx + side * 2 * dist, my];
        if (dl === 0) cp = dir === 'LR' ? [mx + side * 2 * dist, my] : [mx, my + side * 2 * dist];
        var da = norm(cp[0] - A[0], cp[1] - A[1]), db = norm(cp[0] - B[0], cp[1] - B[1]);
        var q1 = [A[0] + da[0] * (edgeT(nodes[u], da[0], da[1]) + 2), A[1] + da[1] * (edgeT(nodes[u], da[0], da[1]) + 2)];
        var q2 = [B[0] + db[0] * (edgeT(nodes[v], db[0], db[1]) + 3), B[1] + db[1] * (edgeT(nodes[v], db[0], db[1]) + 3)];
        d = 'M' + r2(q1[0]) + ' ' + r2(q1[1]) + 'Q' + r2(cp[0]) + ' ' + r2(cp[1]) + ' ' + r2(q2[0]) + ' ' + r2(q2[1]);
        lx = (q1[0] + 2 * cp[0] + q2[0]) / 4; ly = (q1[1] + 2 * cp[1] + q2[1]) / 4;
        var lw = e.label ? meas(e.label, 11, true) / 2 : 0;
        grow(lx - lw, ly - 8, 8); grow(lx + lw, ly + 8, 8);
      }
      S('path', { d: d, fill: 'none', stroke: AXIS, 'stroke-width': 1.6, 'marker-end': mk }, g);
      if (e.label) edgeLabel(g, e, lx, ly);
      edgeEls.push({ g: g, at: Math.max(u, v) });
    });
    var vw = r2(bb.x1 - bb.x0), vh = r2(bb.y1 - bb.y0);
    svg.setAttribute('viewBox', [r2(bb.x0), r2(bb.y0), vw, vh].join(' '));
    placeSvg(wrap, svg, vw, L);
    if (spec.animate) addReveal(wrap, L, n, function (k) {
      nodeEls.forEach(function (g, i) { g.setAttribute('class', 'arn-fade' + (i < k ? '' : ' arn-hide')); });
      edgeEls.forEach(function (o) { o.g.setAttribute('class', 'arn-fade' + (o.at < k ? '' : ' arn-hide')); });
    });
  }

  /* ================================================================== MOTION */
  // m.T = simulated time span (honours t_max); m.Tf = natural flight time of projectile / free_fall.
  function motionModel(spec) {
    var p = spec.params, k = spec.kind, g = p.g !== undefined ? p.g : 9.8, m = { kind: k, g: g, R: 0, Hmax: 0, xApex: null };
    var tmax = p.t_max !== undefined ? p.t_max : Infinity;
    if (k === 'projectile') {
      var th = p.angle_deg * Math.PI / 180, h0 = p.h0 || 0, ux = p.u * Math.cos(th), uy = p.u * Math.sin(th);
      m.Tf = (uy + Math.sqrt(uy * uy + 2 * g * h0)) / g; m.T = Math.min(m.Tf, tmax); m.h0 = h0;
      m.pos = function (t) { return [ux * t, h0 + uy * t - 0.5 * g * t * t]; };
      m.vel = function (t) { return [ux, uy - g * t]; };
      var ta = uy > 0 ? uy / g : 0;                 // time of the apex
      if (ta <= m.T + 1e-9) { m.xApex = ux * ta; m.Hmax = m.pos(ta)[1]; } else m.Hmax = Math.max(h0, m.pos(m.T)[1]);
      m.R = m.pos(m.T)[0];
    } else if (k === 'free_fall') {
      m.Tf = Math.sqrt(2 * p.h0 / g); m.T = Math.min(m.Tf, tmax); m.Hmax = p.h0; m.h0 = p.h0; m.xApex = 0;
      m.pos = function (t) { return [0, Math.max(0, p.h0 - 0.5 * g * t * t)]; };
      m.vel = function (t) { return [0, -g * t]; };
    } else if (k === 'uniform') {
      m.T = m.Tf = p.t_max; m.R = p.v * p.t_max;
      m.pos = function (t) { return [p.v * t, 0]; };
      m.vel = function () { return [p.v, 0]; };
    } else {
      m.T = m.Tf = p.t_max; m.R = p.u * p.t_max + 0.5 * p.a * p.t_max * p.t_max;
      m.pos = function (t) { return [p.u * t + 0.5 * p.a * t * t, 0]; };
      m.vel = function (t) { return [p.u + p.a * t, 0]; };
    }
    m.truncated = m.T < m.Tf - 1e-9;
    return m;
  }

  function buildMotion(wrap, spec, L) {
    var m = motionModel(spec), kind = spec.kind, show = spec.show || ['path'], has = function (s) { return show.indexOf(s) >= 0; };
    var two = kind === 'projectile' || kind === 'free_fall', W = 400, HT = two ? 270 : 160;
    var ml = 46, mr = 16, mt = 16, mb = 32, pw = W - ml - mr, ph = HT - mt - mb;
    var svg = makeSvg(wrap, W, HT, spec), defs = S('defs', null, svg), id = 'arn-mo' + (++uid);
    var mkV = { x: addMarker(defs, id + 'x', '#2563eb'), y: addMarker(defs, id + 'y', '#dc2626'), r: addMarker(defs, id + 'r', INK) };

    // world -> pixel mapping
    var X, Y, groundY;
    if (two) {
      var xExt = kind === 'projectile' ? Math.max(m.R, m.Hmax * 0.2, 1e-6) * 1.04 : 1, yExt = Math.max(m.Hmax, 1e-6) * 1.12;
      var sc = kind === 'projectile' ? Math.min(pw / xExt, ph / yExt) : ph / yExt, x0 = ml + (kind === 'free_fall' ? pw / 2 : 0);
      X = function (x) { return x0 + x * sc; }; Y = function (y) { return mt + ph - y * sc; }; groundY = mt + ph;
      ticks(0, ph / sc, niceStep(ph / sc, 5)).forEach(function (v) {
        S('line', { x1: ml, y1: Y(v), x2: ml + pw, y2: Y(v), stroke: GRID }, svg);
        S('text', { x: ml - 6, y: Y(v) + 3.5, 'text-anchor': 'end', 'font-size': 10, fill: MUTED }, svg, fmt(v));
      });
      if (kind === 'projectile') ticks(0, pw / sc, niceStep(pw / sc, 6)).forEach(function (v) {
        S('line', { x1: X(v), y1: groundY, x2: X(v), y2: groundY + 4, stroke: AXIS }, svg);
        S('text', { x: X(v), y: groundY + 15, 'text-anchor': 'middle', 'font-size': 10, fill: MUTED }, svg, fmt(v));
      });
      S('line', { x1: ml, y1: mt, x2: ml, y2: groundY, stroke: AXIS }, svg);
      S('line', { x1: ml, y1: groundY, x2: ml + pw, y2: groundY, stroke: AXIS, 'stroke-width': 2 }, svg);
      S('text', { x: ml + pw, y: HT - 4, 'text-anchor': 'end', 'font-size': 10, fill: MUTED }, svg, kind === 'projectile' ? 'x (m)' : '');
      S('text', { x: 4, y: mt + 4, 'font-size': 10, fill: MUTED }, svg, 'y (m)');
    } else {
      var lo = 0, hi = 0;
      for (var i = 0; i <= 60; i++) { var xx = m.pos(m.T * i / 60)[0]; lo = Math.min(lo, xx); hi = Math.max(hi, xx); }
      if (hi - lo < 1e-6) hi = lo + 1;
      var span = hi - lo, sc1 = pw / (span * 1.04);
      groundY = 106; X = function (x) { return ml + (x - lo) * sc1; }; Y = function () { return groundY - 10; };
      S('line', { x1: ml - 10, y1: groundY, x2: W - 6, y2: groundY, stroke: AXIS, 'stroke-width': 2 }, svg);
      ticks(lo, lo + pw / sc1, niceStep(span, 6)).forEach(function (v) {
        S('line', { x1: X(v), y1: groundY, x2: X(v), y2: groundY + 5, stroke: AXIS }, svg);
        S('text', { x: X(v), y: groundY + 17, 'text-anchor': 'middle', 'font-size': 10, fill: MUTED }, svg, fmt(v));
      });
      S('text', { x: W - 8, y: groundY + 30, 'text-anchor': 'end', 'font-size': 10, fill: MUTED }, svg, 'x (m)');
    }

    // static annotations
    if (has('path')) {
      if (two) {
        var pts = [];
        for (var j = 0; j <= 80; j++) { var q = m.pos(m.T * j / 80); pts.push(r2(X(q[0])) + ',' + r2(Y(q[1]))); }
        S('polyline', { points: pts.join(' '), fill: 'none', stroke: '#9ca3af', 'stroke-width': 2, 'stroke-dasharray': '5 4' }, svg);
        if (kind === 'free_fall') for (var s = 1; s < m.T - 1e-6 || (m.truncated && s <= m.T + 1e-6); s++) {   // position every second
          var qy = m.pos(s)[1];
          S('circle', { cx: X(0), cy: Y(qy), r: 3, fill: '#9ca3af' }, svg);
          S('text', { x: X(0) + 10, y: Y(qy) + 3.5, 'font-size': 10, fill: MUTED }, svg, s + ' s');
        }
      } else {
        // one dot per second; labels go to the first free row so a body that turns back does not overprint them
        var rows = [[], [], []], stepS = m.T > 12 ? Math.ceil(m.T / 12) : 1;
        for (var s2 = 0; s2 <= m.T + 1e-9; s2 += stepS) {
          var sx = X(m.pos(s2)[0]), row = -1;
          S('circle', { cx: sx, cy: groundY - 10, r: 2.6, fill: '#9ca3af' }, svg);
          for (var r = 0; r < rows.length && row < 0; r++) if (rows[r].every(function (px) { return Math.abs(px - sx) >= 26; })) row = r;
          if (row >= 0) {
            rows[row].push(sx);
            var ty = groundY - 24 - row * 13;
            if (row > 0) S('line', { x1: sx, y1: groundY - 13, x2: sx, y2: ty + 2, stroke: '#d1d5db' }, svg);
            S('text', { x: sx, y: ty, 'text-anchor': 'middle', 'font-size': 9, fill: MUTED }, svg, s2 + ' s');
          }
        }
      }
    }
    if (kind === 'projectile' && has('range')) {
      var ry = groundY - 14;
      S('line', { x1: X(0), y1: ry, x2: X(m.R), y2: ry, stroke: '#16a34a', 'stroke-width': 1.6, 'marker-end': 'url(#' + id + 'x)', 'marker-start': 'url(#' + id + 'x)' }, svg);
      S('text', { x: X(m.R / 2), y: ry - 5, 'text-anchor': 'middle', 'font-size': 11, 'font-weight': 700, fill: '#15803d' }, svg, (m.truncated ? 'x = ' : 'R = ') + fmt(r2(m.R)) + ' m');
    }
    if ((kind === 'projectile' || kind === 'free_fall') && has('max_height') && m.xApex !== null) {
      var hx = X(m.xApex);
      S('line', { x1: hx, y1: Y(m.Hmax), x2: hx, y2: groundY, stroke: '#d97706', 'stroke-width': 1.5, 'stroke-dasharray': '4 3' }, svg);
      S('circle', { cx: hx, cy: Y(m.Hmax), r: 3.5, fill: '#d97706' }, svg);
      var leftSide = kind === 'free_fall' || hx > ml + pw - 70;      // keep the label inside the plot
      S('text', { x: leftSide ? hx - 8 : hx + 6, y: (Y(m.Hmax) + groundY) / 2, 'text-anchor': leftSide ? 'end' : 'start', 'font-size': 11, 'font-weight': 700, fill: '#b45309' }, svg, (kind === 'free_fall' ? 'h₀ = ' : 'H = ') + fmt(r2(m.Hmax)) + ' m');
    }
    if (!two && has('range')) {
      var e1 = X(0), e2 = X(m.R);
      S('line', { x1: e1, y1: groundY - 68, x2: e2, y2: groundY - 68, stroke: '#16a34a', 'stroke-width': 1.6, 'marker-end': 'url(#' + id + 'x)' }, svg);
      S('text', { x: (e1 + e2) / 2, y: groundY - 74, 'text-anchor': 'middle', 'font-size': 11, 'font-weight': 700, fill: '#15803d' }, svg, 's = ' + fmt(r2(m.R)) + ' m');
    }

    // moving ball + vectors
    var vecG = S('g', null, svg), ball = S('circle', { r: 7, fill: '#f59e0b', stroke: INK, 'stroke-width': 1.5 }, svg);
    var vmax = 1e-9;
    for (var k2 = 0; k2 <= 40; k2++) { var vv = m.vel(m.T * k2 / 40); vmax = Math.max(vmax, Math.hypot(vv[0], vv[1])); }
    var vs = 52 / vmax;
    function arrow(x, y, vx, vy, marker, color) {
      var dx = vx * vs, dy2 = -vy * vs;
      if (Math.hypot(dx, dy2) < 3) return;
      S('line', { x1: x, y1: y, x2: x + dx, y2: y + dy2, stroke: color, 'stroke-width': 2, 'marker-end': marker }, vecG);
    }
    var readout = H('div', 'arn-readout', wrap), live = H('span', null, readout);
    function setT(t) {
      var p = m.pos(t), v = m.vel(t), bx = X(p[0]), by = two ? Y(p[1]) : Y(0);
      ball.setAttribute('cx', bx); ball.setAttribute('cy', by);
      clear(vecG);
      if (has('velocity_vectors')) {
        if (two) { arrow(bx, by, v[0], 0, mkV.x, '#2563eb'); arrow(bx, by, 0, v[1], mkV.y, '#dc2626'); }
        arrow(bx, by, v[0], v[1], mkV.r, INK);
      }
      var sp = Math.hypot(v[0], v[1]);
      live.textContent = 't = ' + fmt(r2(t)) + ' s  |  ' + (two ? 'y = ' + fmt(r2(p[1])) + ' m' : 'x = ' + fmt(r2(p[0])) + ' m') + '  |  ' + L.speed + ' = ' + fmt(r2(sp)) + ' m/s';
    }
    // computed results (when t_max cuts a projectile / free fall short, they describe the shown part)
    var res = [], tof = function () {
      return (m.truncated ? L.shown + ' = ' + fmt(r2(m.T)) + ' s (' + L.full + ' ' + fmt(r2(m.Tf)) + ' s)' : L.tof + ' = ' + fmt(r2(m.T)) + ' s');
    };
    if (kind === 'projectile') {
      if (has('range')) res.push((m.truncated ? L.xshown : L.range) + ' = ' + fmt(r2(m.R)) + ' m');
      if (has('max_height')) res.push(L.maxh + ' = ' + fmt(r2(m.Hmax)) + ' m');
      if (has('time_of_flight')) res.push(tof());
    } else if (kind === 'free_fall') {
      if (has('max_height')) res.push(L.height + ' = ' + fmt(r2(m.Hmax)) + ' m');
      if (has('time_of_flight')) res.push(tof(), (m.truncated ? L.vat : L.impact) + ' = ' + fmt(r2(m.g * m.T)) + ' m/s');
    } else {
      if (has('range')) res.push((kind === 'uniform' ? L.dist : L.disp) + ' = ' + fmt(r2(m.R)) + ' m');
      if (has('time_of_flight')) res.push(L.time + ' = ' + fmt(r2(m.T)) + ' s');
    }
    res.forEach(function (r) { var sp = H('span', null, readout, r); sp.style.fontWeight = '700'; });

    // controls: play / pause + time slider
    var bar = H('div', 'arn-controls', wrap), tNow = 0, playing = false, startWall = 0, dur = clamp(m.T, 2.5, 6), b;
    var slider = H('input', 'arn-range', bar); slider.type = 'range'; slider.min = 0; slider.max = 1000; slider.value = 0; slider.setAttribute('aria-label', 't');
    function frame(ts) {
      if (!playing) return;
      if (!wrap.isConnected) { playing = false; return; }
      var f = (ts - startWall) / 1000 / dur;
      if (f >= 1) { f = 1; playing = false; b.textContent = L.replay; }
      tNow = f * m.T; slider.value = Math.round(f * 1000); setT(tNow);
      if (playing) requestAnimationFrame(frame);
    }
    b = btn(bar, L.play, function () {
      if (playing) { playing = false; b.textContent = L.play; return; }
      if (tNow >= m.T - 1e-9) tNow = 0;
      startWall = performance.now() - tNow / m.T * dur * 1000; playing = true; b.textContent = L.pause;
      requestAnimationFrame(frame);
    });
    bar.insertBefore(b, slider);
    slider.addEventListener('input', function () { playing = false; b.textContent = L.play; tNow = m.T * slider.value / 1000; setT(tNow); });
    setT(0);
  }

  /* ================================================================== CIRCUIT */
  // Symbols are drawn horizontally in a 44px slot centred on (cx,cy); terminals at cx-22 / cx+22.
  function drawPart(svg, part, cx, cy) {
    var g = S('g', null, svg), st = { fill: 'none', stroke: INK, 'stroke-width': 2, 'stroke-linejoin': 'round', 'stroke-linecap': 'round' };
    function line(x1, y1, x2, y2) { var a = {}; for (var k in st) a[k] = st[k]; a.x1 = cx + x1; a.y1 = cy + y1; a.x2 = cx + x2; a.y2 = cy + y2; S('line', a, g); }
    function shape(tag, attrs) { var a = {}; for (var k in st) a[k] = st[k]; for (var k2 in attrs) a[k2] = attrs[k2]; return S(tag, a, g); }
    var p = part.part;
    if (p === 'resistor') {
      shape('polyline', { points: [[-22, 0], [-14, 0], [-10, -8], [-3, 8], [4, -8], [10, 8], [14, 0], [22, 0]].map(function (q) { return (cx + q[0]) + ',' + (cy + q[1]); }).join(' ') });
    } else if (p === 'bulb') {
      line(-22, 0, -11, 0); line(11, 0, 22, 0);
      shape('circle', { cx: cx, cy: cy, r: 11, fill: '#fef9c3' }); line(-7.8, -7.8, 7.8, 7.8); line(-7.8, 7.8, 7.8, -7.8);
    } else if (p === 'switch') {
      line(-22, 0, -14, 0); line(14, 0, 22, 0);
      shape('circle', { cx: cx - 14, cy: cy, r: 2.6, fill: INK }); shape('circle', { cx: cx + 14, cy: cy, r: 2.6, fill: INK });
      if (part.closed === false) line(-14, 0, 12, -14); else line(-14, 0, 14, 0);
    } else if (p === 'ammeter' || p === 'voltmeter') {
      line(-22, 0, -12, 0); line(12, 0, 22, 0);
      shape('circle', { cx: cx, cy: cy, r: 12, fill: '#fff' });
      S('text', { x: cx, y: cy + 5, 'text-anchor': 'middle', 'font-size': 14, 'font-weight': 700 }, g, p === 'ammeter' ? 'A' : 'V');
    } else { // led
      line(-22, 0, -8, 0); line(8, 0, 22, 0);
      shape('polygon', { points: (cx - 8) + ',' + (cy - 10) + ' ' + (cx - 8) + ',' + (cy + 10) + ' ' + (cx + 8) + ',' + cy, fill: '#fecaca' });
      line(8, -10, 8, 10); line(0, -14, 8, -22); line(7, -14, 15, -22);
    }
    return g;
  }

  // Layout model. Every element is measured as {w, a, b}: width, height above and below its wire line.
  //   part     -> one symbol slot;  series -> items side by side;  parallel -> sub-branches stacked, joined by two rails.
  var PART_W = 56, JUNC = 14;
  function measureItem(it) {
    if (it.series) return measureSeries(it.series);
    if (it.parallel) {
      var subs = it.parallel.map(measureSeries), offs = [0], i;
      for (i = 1; i < subs.length; i++) offs.push(offs[i - 1] + subs[i - 1].b + subs[i].a + 4);
      return { w: Math.max.apply(null, subs.map(function (s) { return s.w; })) + 2 * JUNC, a: subs[0].a, b: offs[offs.length - 1] + subs[subs.length - 1].b, subs: subs, offs: offs };
    }
    return { w: PART_W, a: it.label ? (it.part === 'led' ? 36 : 26) : 14, b: it.value ? 34 : 14 };
  }
  function measureSeries(items) {
    var ms = items.map(measureItem);
    return { items: items, ms: ms, w: ms.reduce(function (s, q) { return s + q.w; }, 0),
             a: Math.max.apply(null, ms.map(function (q) { return q.a; })), b: Math.max.apply(null, ms.map(function (q) { return q.b; })) };
  }
  function conducts(it) {                           // false if an open switch breaks the path
    if (it.series) return it.series.every(conducts);
    if (it.parallel) return it.parallel.some(function (br) { return br.every(conducts); });
    return !(it.part === 'switch' && it.closed === false);
  }

  function buildCircuit(wrap, spec, L) {
    var rev = spec.battery.orientation === 'reversed', rows = spec.branches.map(measureSeries);
    var Wn = Math.max(340, Math.max.apply(null, rows.map(function (r) { return r.w; }))), Lr = 30, Rr = Lr + Wn, W = Rr + 30;
    var top = 8 + rows[0].a, ys = [top];
    for (var i = 1; i < rows.length; i++) ys.push(ys[i - 1] + rows[i - 1].b + rows[i].a + 6);
    var yb = ys[ys.length - 1] + rows[rows.length - 1].b + 34, HT = yb + 44;
    var svg = makeSvg(wrap, W, HT, spec), wire = { stroke: INK, 'stroke-width': 2, fill: 'none', 'stroke-linecap': 'round' };
    var rowDir = rev ? 'r' : 'l';
    function wl(x1, y1, x2, y2) { var a = { x1: x1, y1: y1, x2: x2, y2: y2 }; for (var k in wire) a[k] = wire[k]; S('line', a, svg); }
    function arrow(x, y, dir) {                        // small current arrowhead; dir: 'l','r','u','d'
      var pts = { l: [[x - 6, y], [x + 4, y - 5], [x + 4, y + 5]], r: [[x + 6, y], [x - 4, y - 5], [x - 4, y + 5]],
                  u: [[x, y - 6], [x - 5, y + 4], [x + 5, y + 4]], d: [[x, y + 6], [x - 5, y - 4], [x + 5, y - 4]] }[dir];
      S('polygon', { points: pts.map(function (q) { return q.join(','); }).join(' '), fill: '#ea580c' }, svg);
    }
    function dot(x, y) { S('circle', { cx: x, cy: y, r: 3, fill: INK }, svg); }

    function drawSeries(ser, x0, y, w) {
      var slack = Math.max(0, (w - ser.w) / ser.items.length), x = x0, segs = [];
      ser.items.forEach(function (it, i) {
        var iw = ser.ms[i].w + slack;
        drawItem(it, ser.ms[i], x, y, iw, segs);
        x += iw;
      });
      if (spec.show_current && ser.items.every(conducts)) {   // one arrow on the longest free piece of wire
        var best = null, merged = [];
        segs.forEach(function (sg) {                       // join wire pieces that touch (the gap between two parts)
          var last = merged[merged.length - 1];
          if (last && Math.abs(last[1] - sg[0]) < 1e-6) last[1] = sg[1]; else merged.push([sg[0], sg[1]]);
        });
        segs = merged;
        segs.forEach(function (sg) { if (sg[1] - sg[0] >= 18 && (!best || sg[1] - sg[0] > best[1] - best[0])) best = sg; });
        if (best) arrow((best[0] + best[1]) / 2, y, rowDir);
      }
    }
    function drawItem(it, mi, x0, y, w, segs) {
      if (it.series) { drawSeries(mi, x0, y, w); return; }
      if (it.parallel) {
        var xl = x0 + JUNC, xr = x0 + w - JUNC, last = mi.offs[mi.offs.length - 1];
        wl(x0, y, xl, y); wl(xr, y, x0 + w, y); wl(xl, y, xl, y + last); wl(xr, y, xr, y + last);
        dot(xl, y); dot(xr, y);
        mi.subs.forEach(function (sub, i) { drawSeries(sub, xl, y + mi.offs[i], xr - xl); });
        return;
      }
      var cx = x0 + w / 2;
      wl(x0, y, cx - 22, y); wl(cx + 22, y, x0 + w, y);
      segs.push([x0, cx - 22], [cx + 22, x0 + w]);
      drawPart(svg, it, cx, y);
      if (it.label) S('text', { x: cx, y: y - (it.part === 'led' ? 28 : 19), 'text-anchor': 'middle', 'font-size': 12, 'font-weight': 700 }, svg, it.label);
      if (it.value) S('text', { x: cx, y: y + 27, 'text-anchor': 'middle', 'font-size': 11, fill: '#4b5563' }, svg, it.value);
    }

    wl(Lr, top, Lr, yb); wl(Rr, top, Rr, yb);          // rails
    rows.forEach(function (row, i) { drawSeries(row, Lr, ys[i], Wn); });
    // battery row: the long plate is positive. "normal": positive on the right; "reversed": on the left
    var bx = (Lr + Rr) / 2, pl = rev ? 5 : -5, ps = rev ? -5 : 5;     // short plate / long plate offsets
    wl(Lr, yb, bx - 8, yb); wl(bx + 8, yb, Rr, yb);
    S('line', { x1: bx + pl, y1: yb - 8, x2: bx + pl, y2: yb + 8, stroke: INK, 'stroke-width': 4 }, svg);
    S('line', { x1: bx + ps, y1: yb - 15, x2: bx + ps, y2: yb + 15, stroke: INK, 'stroke-width': 2 }, svg);
    S('text', { x: bx + (rev ? -17 : 14), y: yb - 8, 'font-size': 13, 'font-weight': 700 }, svg, '+');
    S('text', { x: bx + (rev ? 14 : -17), y: yb - 8, 'font-size': 13, 'font-weight': 700 }, svg, '−');
    S('text', { x: bx, y: yb + 32, 'text-anchor': 'middle', 'font-size': 12, 'font-weight': 700 }, svg, spec.battery.voltage);
    if (spec.show_current && spec.branches.some(function (b) { return b.every(conducts); })) {
      arrow(bx + (rev ? -80 : 80), yb, rev ? 'l' : 'r');
      arrow(Rr, (top + yb) / 2, rev ? 'd' : 'u'); arrow(Lr, (top + yb) / 2, rev ? 'u' : 'd');
    }
    placeSvg(wrap, svg, W, L);
  }

  /* ================================================================== entry point */
  var BUILDERS = { graph: buildGraph, geometry: buildGeometry, numberline: buildNumberline, chart: buildChart,
                   timeline: buildTimeline, flow: buildFlow, motion: buildMotion, circuit: buildCircuit };

  function fallback(wrap, spec, raw, err) {
    clear(wrap);
    wrap.setAttribute('data-arn-error', err);
    var cap = spec && typeof spec.caption === 'string' ? spec.caption : '';
    if (!cap && raw) { // salvage the caption from broken JSON text
      var m = /"caption"\s*:\s*("(?:[^"\\]|\\.)*")/.exec(raw);
      if (m) { try { cap = JSON.parse(m[1]); } catch (e) { cap = ''; } }
    }
    var L = langOf(spec, cap);
    wrap.className = 'arn-widget arn-fallback';
    if (cap) H('p', 'arn-caption', wrap, cap).style.marginTop = '0';
    H('div', 'arn-unavail', wrap, '(' + L.unavailable + ')');
  }

  function render(container, input) {
    if (!container) return null;
    injectCss();
    clear(container);
    var wrap = H('div', 'arn-widget', container), spec = input, raw = null, err = null;
    if (typeof input === 'string') {
      raw = input;
      try { spec = JSON.parse(input); } catch (e) { spec = null; err = 'not valid JSON'; }
    }
    if (!err) err = validate(spec);
    if (err) { fallback(wrap, spec, raw, err); return wrap; }
    try {
      var L = langOf(spec, spec.caption);
      H('div', 'arn-title', wrap, spec.title);
      BUILDERS[spec.type](wrap, spec, L);
      H('p', 'arn-caption', wrap, spec.caption);
    } catch (e) {
      fallback(wrap, spec, raw, 'render error: ' + (e && e.message));
    }
    return wrap;
  }

  global.ArcNaveWidgets = { render: render, validate: validate, compileExpr: compileExpr, version: '0.1' };
  if (typeof module !== 'undefined' && module.exports) module.exports = global.ArcNaveWidgets;
})(typeof window !== 'undefined' ? window : globalThis);
