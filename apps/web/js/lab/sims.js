// ARCNAVE Lab simulations (hand-built, checked; see js/lab/lab.js for the engine and its design sources).
// Each sim: {title, h, params:[{id,min,max,step,value,unit,label,digits}], readouts:[{id,label}],
//            steps:[{say:{ta,en}|fn, dur, hold}], build(api) -> draw({step, p, time, P})}.
// Every Tamil word here is checked by scripts/check_lab_tamil.py against the Tamil-medium textbooks and glossary.
(function () {
  'use strict';
  var S = {};

  function sky(L, top, bottom) {
    var id = 'g' + Math.random().toString(36).slice(2, 7);
    var d = L.el('defs', {}, L.layer), g = L.el('linearGradient', { id: id, x1: 0, y1: 0, x2: 0, y2: 1 }, d);
    var s1 = L.el('stop', { offset: 0, 'stop-color': top }, g), s2 = L.el('stop', { offset: 1, 'stop-color': bottom }, g);
    var r = L.el('rect', { x: 0, y: 0, width: L.W, height: L.H, fill: 'url(#' + id + ')' }, L.layer);
    return { rect: r, set: function (a, b) { s1.setAttribute('stop-color', a); s2.setAttribute('stop-color', b); } };
  }
  function sunDisk(L, parent, r) {
    var g = L.el('g', {}, parent);
    var rays = L.el('g', { stroke: L.C.sunEdge, 'stroke-width': 4, 'stroke-linecap': 'round' }, g);
    for (var i = 0; i < 10; i++) {
      var a = i * Math.PI / 5;
      L.el('line', { x1: Math.cos(a) * (r + 8), y1: Math.sin(a) * (r + 8), x2: Math.cos(a) * (r + 18), y2: Math.sin(a) * (r + 18) }, rays);
    }
    var disk = L.el('circle', { r: r, fill: L.C.sun, stroke: L.C.sunEdge, 'stroke-width': 3 }, g);
    return { g: g, disk: disk, rays: rays };
  }
  function mix(a, b, p) {                       // '#rrggbb' colours
    var x = parseInt(a.slice(1), 16), y = parseInt(b.slice(1), 16), o = [16, 8, 0].map(function (s) {
      return Math.round(((x >> s) & 255) + ((((y >> s) & 255) - ((x >> s) & 255)) * p));
    });
    return '#' + o.map(function (v) { return ('0' + v.toString(16)).slice(-2); }).join('');
  }
  function along(pts, f) {                      // point at fraction f (0..1) along a polyline
    var seg = [], tot = 0;
    for (var i = 1; i < pts.length; i++) { var d = Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]); seg.push(d); tot += d; }
    var want = ((f % 1) + 1) % 1 * tot;
    for (i = 0; i < seg.length; i++) {
      if (want <= seg[i]) { var q = want / seg[i]; return [pts[i][0] + (pts[i + 1][0] - pts[i][0]) * q, pts[i][1] + (pts[i + 1][1] - pts[i][1]) * q]; }
      want -= seg[i];
    }
    return pts[pts.length - 1];
  }
  function poly(pts) { return 'M' + pts.map(function (p) { return p[0] + ' ' + p[1]; }).join('L'); }

  /* ------------------------------------------------------------------ 1. inertia of motion: braking bus */
  S.inertia_bus = {
    title: { ta: 'பேருந்து நிற்கும்போது முன்னே சாய்தல்: நிலைமம்', en: 'Leaning forward when a bus stops: inertia' },
    h: 330,
    params: [{ id: 'v', min: 10, max: 80, step: 5, value: 40, unit: 'km/h', label: { ta: 'பேருந்தின் வேகம்', en: 'Bus speed' } }],
    readouts: [{ id: 'speed', label: { ta: 'இப்போதைய வேகம்', en: 'Speed now' } }],
    steps: [
      { say: { ta: 'பேருந்தும் நீங்களும் ஒரே வேகத்தில் முன்னே செல்கிறீர்கள்.', en: 'You and the bus move forward at the same speed.' }, dur: 3 },
      { say: { ta: 'பிரேக்! பேருந்து நிற்கிறது; உராய்வால் கால்களும் தரையுடன் நிற்கின்றன.', en: 'Brakes! The bus stops, and friction stops your feet with the floor.' }, dur: 2.6 },
      { say: { ta: 'மேல் உடல் பழைய வேகத்திலேயே முன்னே செல்ல முயல்கிறது: இதுவே நிலைமம்.', en: 'Your upper body tries to keep its old speed: this is inertia.' }, dur: 2, hold: 1800 },
      { say: { ta: 'வேகம் அதிகமானால் சாய்வும் அதிகம். வேகத்தை மாற்றி மீண்டும் இயக்குங்கள்.', en: 'Higher speed, bigger lean. Change the speed and play again.' }, dur: 1.5 }
    ],
    build: function (L) {
      var C = L.C, el = L.el;
      sky(L, '#bfe3fb', '#eef8ff');
      el('rect', { x: 0, y: 262, width: L.W, height: 68, fill: C.road }, L.layer);
      var dashes = el('g', { fill: '#fff' }, L.layer);
      for (var i = 0; i < 9; i++) el('rect', { x: i * 90, y: 293, width: 46, height: 7, rx: 3.5 }, dashes);
      var bus = el('g', {}, L.layer);
      el('rect', { x: 150, y: 112, width: 380, height: 138, rx: 26, fill: '#f6b733', stroke: '#b7791f', 'stroke-width': 3 }, bus);
      el('rect', { x: 150, y: 214, width: 380, height: 14, fill: '#e0912a' }, bus);
      [[178, 132], [258, 132], [418, 132]].forEach(function (w) { el('rect', { x: w[0], y: w[1], width: 66, height: 52, rx: 10, fill: '#dff1fb', stroke: '#b7791f', 'stroke-width': 2.5 }, bus); });
      el('rect', { x: 500, y: 150, width: 24, height: 18, rx: 5, fill: '#fff6c9', stroke: '#b7791f', 'stroke-width': 2 }, bus);
      var wheels = [208, 470].map(function (x) {
        var g = el('g', { transform: 'translate(' + x + ' 252)' }, bus);
        el('circle', { r: 27, fill: '#262c2a' }, g); el('circle', { r: 11, fill: '#c9d1ce' }, g);
        var sp = el('g', { stroke: '#c9d1ce', 'stroke-width': 3 }, g);
        for (var k = 0; k < 3; k++) el('line', { x1: 0, y1: -20, x2: 0, y2: 20, transform: 'rotate(' + k * 60 + ')' }, sp);
        return sp;
      });
      // passenger standing in the open area between the windows (x ~ 365), feet on the floor (y 212)
      var man = el('g', {}, bus);
      el('line', { x1: 365, y1: 212, x2: 365, y2: 178, stroke: '#2c3e50', 'stroke-width': 9, 'stroke-linecap': 'round' }, man);
      el('rect', { x: 352, y: 140, width: 26, height: 42, rx: 10, fill: C.shirt }, man);
      el('line', { x1: 372, y1: 150, x2: 388, y2: 170, stroke: C.skin, 'stroke-width': 7, 'stroke-linecap': 'round' }, man);
      el('circle', { cx: 365, cy: 128, r: 13, fill: C.skin }, man);
      var vArrow = L.arrow(L.layer, C.green, 6), inArrow = L.arrow(L.layer, C.orange, 7), fArrow = L.arrow(L.layer, C.red, 5);
      var dist = 0, lastT = 0, lean = 0;
      return function (s) {
        var v0 = s.P.v, v = v0;
        if (s.step === 1) v = v0 * (1 - L.smooth(s.p));
        if (s.step >= 2) v = 0;
        var dt = Math.max(0, s.time - lastT); lastT = s.time;
        dist += v * dt * 2.2;
        dashes.setAttribute('transform', 'translate(' + (-(dist % 90)) + ' 0)');
        wheels.forEach(function (w) { w.setAttribute('transform', 'rotate(' + (dist * 2.1 % 360) + ')'); });
        var maxLean = L.clamp(v0 * 0.42, 6, 32);
        var target = s.step === 2 ? maxLean * L.ease(Math.min(1, s.p * 1.4)) : s.step === 3 ? maxLean * (1 - L.smooth(s.p)) * 0.999 + 0 : 0;
        if (s.step === 3 && s.p >= 1) target = 0;
        lean = target;
        man.setAttribute('transform', 'rotate(' + lean + ' 365 212)');
        vArrow.to(300, 92, 300 + 30 + v * 1.6, 92, v > 0.5 ? 1 : 0);
        if (v > 0.5) L.label(L.fmt(v) + ' km/h', 300 + 30 + v * 1.6, 92, 'right', { color: C.green, gap: 10 });
        var hx = 365 + Math.sin(lean * Math.PI / 180) * 84, hy = 212 - Math.cos(lean * Math.PI / 180) * 84;
        inArrow.to(hx + 16, hy, hx + 90, hy, s.step === 2 ? 1 : 0);
        if (s.step === 2) L.label({ ta: 'நிலைமம்', en: 'Inertia' }, hx + 90, hy, 'right', { color: C.orange, gap: 8 });
        fArrow.to(380, 222, 320, 222, s.step === 1 || s.step === 2 ? 1 : 0);
        if (s.step === 1) L.label({ ta: 'உராய்வு', en: 'Friction' }, 320, 222, 'bottom', { color: C.red, gap: 30 });
        L.out('speed', L.fmt(v) + ' km/h');
      };
    }
  };

  /* ------------------------------------------------------------------ 2. photosynthesis */
  S.photosynthesis = {
    title: { ta: 'ஒளிச்சேர்க்கை', en: 'Photosynthesis' },
    h: 380,
    params: [{ id: 'light', min: 0, max: 100, step: 5, value: 80, unit: '%', label: { ta: 'சூரிய ஒளி', en: 'Sunlight' } }],
    readouts: [{ id: 'o2', label: { ta: 'ஆக்சிஜன் வெளியேற்றம்', en: 'Oxygen given out' } }],
    steps: [
      { say: { ta: 'இலையில் உள்ள பச்சையம் சூரிய ஒளியைப் பிடிக்கிறது.', en: 'Chlorophyll in the leaf catches sunlight.' }, dur: 2.8 },
      { say: { ta: 'வேர்கள் மண்ணிலிருந்து நீரை உறிஞ்சி, தண்டு வழியாக இலைக்கு அனுப்புகின்றன.', en: 'Roots take water from the soil and send it up the stem to the leaf.' }, dur: 3 },
      { say: { ta: 'இலைத்துளை வழியாக காற்றிலிருந்து கார்பன் டைஆக்சைடு உள்ளே வருகிறது.', en: 'Carbon dioxide from the air enters through the stomata.' }, dur: 3 },
      { say: { ta: 'ஒளியின் ஆற்றலால் இலை குளுக்கோஸ் என்ற உணவைத் தயாரிக்கிறது; ஆக்சிஜன் வெளியேறுகிறது.', en: 'With light energy the leaf makes glucose (food) and gives out oxygen.' }, dur: 3.5, hold: 1500 },
      { say: { ta: 'ஒளியைக் குறைத்துப் பாருங்கள்: உணவும் ஆக்சிஜனும் குறைகின்றன.', en: 'Dim the light: less food and less oxygen are made.' }, dur: 1.5 }
    ],
    build: function (L) {
      var C = L.C, el = L.el;
      var bg = sky(L, '#bfe3fb', '#eef8ff');
      el('rect', { x: 0, y: 300, width: L.W, height: 80, fill: '#9a6b3f' }, L.layer);
      el('rect', { x: 0, y: 296, width: L.W, height: 8, fill: C.grass }, L.layer);
      var sun = sunDisk(L, L.layer, 34); sun.g.setAttribute('transform', 'translate(78 70)');
      var rays = el('g', { stroke: '#f5c518', 'stroke-width': 4, 'stroke-dasharray': '10 12', 'stroke-linecap': 'round' }, L.layer);
      var rayLines = [[120, 95, 330, 175], [112, 112, 320, 205], [128, 82, 360, 150]].map(function (r) { return el('line', { x1: r[0], y1: r[1], x2: r[2], y2: r[3] }, rays); });
      // plant: roots, stem, one big leaf
      var roots = el('g', { stroke: '#7a5230', 'stroke-width': 4, fill: 'none', 'stroke-linecap': 'round' }, L.layer);
      ['M400 304 C 395 330 380 345 360 360', 'M400 304 C 405 335 420 348 445 362', 'M400 304 L 402 368'].forEach(function (d) { el('path', { d: d }, roots); });
      el('path', { d: 'M400 304 C 398 260 402 230 408 205', stroke: '#3f8a3a', 'stroke-width': 9, fill: 'none', 'stroke-linecap': 'round' }, L.layer);
      var leaf = el('path', { d: 'M408 205 C 380 150 410 95 520 80 C 540 140 500 200 408 205 Z', fill: '#5fb44f', stroke: '#2f7a36', 'stroke-width': 3 }, L.layer);
      el('path', { d: 'M408 205 C 445 165 480 125 518 84', stroke: '#2f7a36', 'stroke-width': 2.5, fill: 'none' }, L.layer);
      var stomata = el('ellipse', { cx: 492, cy: 160, rx: 8, ry: 4, fill: '#24532a' }, L.layer);
      var flow = el('g', {}, L.layer);
      var waterPath = [[401, 362], [400, 304], [400, 260], [406, 215], [450, 160]];
      var co2Path = [[650, 190], [560, 178], [500, 162], [470, 150]];
      var o2Path = [[470, 120], [440, 80], [380, 40], [300, 10]];
      var drops = [], co2 = [], o2 = [];
      for (var i = 0; i < 7; i++) drops.push(el('circle', { r: 5, fill: C.blue }, flow));
      for (i = 0; i < 5; i++) {
        var g = el('g', {}, flow);
        el('circle', { cx: -9, r: 5, fill: C.red }, g); el('circle', { r: 6, fill: '#3b3b3b' }, g); el('circle', { cx: 9, r: 5, fill: C.red }, g);
        co2.push(g);
      }
      for (i = 0; i < 5; i++) {
        var q = el('g', {}, flow);
        el('circle', { cx: -4, r: 5, fill: '#e8574c', stroke: '#fff', 'stroke-width': 1 }, q); el('circle', { cx: 5, r: 5, fill: '#e8574c', stroke: '#fff', 'stroke-width': 1 }, q);
        o2.push(q);
      }
      var food = el('g', {}, L.layer), sugar = [];
      for (i = 0; i < 6; i++) sugar.push(el('path', { d: 'M0 -8 L7 -4 L7 4 L0 8 L-7 4 L-7 -4 Z', fill: '#fff3b0', stroke: '#c79a12', 'stroke-width': 2 }, food));
      var eq = el('text', { x: 340, y: 352, 'text-anchor': 'middle', 'font-size': 18, 'font-weight': 700, fill: '#fff' }, L.layer);
      eq.textContent = '6CO₂ + 6H₂O  →  C₆H₁₂O₆ + 6O₂';
      return function (s) {
        var light = s.P.light / 100, t = s.time, k = Math.max(0.15, light);
        var show = function (n) { return s.step >= n ? 1 : 0; };
        bg.set(mix('#7d93a6', '#bfe3fb', light), mix('#c9d3da', '#eef8ff', light));
        sun.g.setAttribute('opacity', 0.35 + 0.65 * light);
        rays.setAttribute('opacity', light * (s.step === 0 ? L.smooth(s.p * 2) : 1));
        rayLines.forEach(function (r) { r.setAttribute('stroke-dashoffset', String(-t * 60)); });
        leaf.setAttribute('fill', mix('#4f8f43', '#62c052', light));
        drops.forEach(function (d, i) { var f = (t * 0.25 * k + i / drops.length) % 1, pt = along(waterPath, f); L.set(d, { cx: pt[0], cy: pt[1], opacity: show(1) }); });
        co2.forEach(function (m, i) { var f = (t * 0.2 * k + i / co2.length) % 1, pt = along(co2Path, f); m.setAttribute('transform', 'translate(' + pt[0] + ' ' + pt[1] + ')'); m.setAttribute('opacity', show(2) * (f < .9 ? 1 : (1 - f) * 10)); });
        var made = s.step >= 3 ? light : 0;
        o2.forEach(function (m, i) { var f = (t * 0.22 * k + i / o2.length) % 1, pt = along(o2Path, f); m.setAttribute('transform', 'translate(' + pt[0] + ' ' + pt[1] + ')'); m.setAttribute('opacity', made > 0.02 ? Math.min(1, (1 - f) * 2) : 0); });
        var nSugar = Math.round(made * sugar.length);
        sugar.forEach(function (g, i) { g.setAttribute('transform', 'translate(' + (440 + (i % 3) * 22) + ' ' + (150 + Math.floor(i / 3) * 20) + ')'); g.setAttribute('opacity', i < nSugar ? 1 : 0); });
        eq.setAttribute('opacity', s.step >= 3 ? 1 : 0);
        if (s.step === 0) L.label({ ta: 'சூரிய ஒளி', en: 'Sunlight' }, 230, 140, 'bottom', { color: '#a86a12', gap: 34 });
        if (s.step <= 1) L.label({ ta: 'இலை (பச்சையம்)', en: 'Leaf (chlorophyll)' }, 520, 82, 'right', { color: '#2f7a36', gap: 14 });
        if (s.step === 1) { L.label({ ta: 'நீர்', en: 'Water' }, 402, 330, 'left', { color: C.blue, gap: 40 }); L.label({ ta: 'வேர்', en: 'Root' }, 445, 360, 'right', { color: '#7a5230', gap: 14 }); }
        if (s.step === 2) { L.label({ ta: 'கார்பன் டைஆக்சைடு', en: 'Carbon dioxide' }, 600, 186, 'top', { color: '#3b3b3b', gap: 26 }); L.label({ ta: 'இலைத்துளை', en: 'Stoma' }, 492, 160, 'bottom', { color: '#24532a', gap: 40 }); }
        if (s.step >= 3) { L.label({ ta: 'ஆக்சிஜன்', en: 'Oxygen' }, 380, 40, 'left', { color: C.red, gap: 16 }); L.label({ ta: 'குளுக்கோஸ் (உணவு)', en: 'Glucose (food)' }, 462, 170, 'right', { color: '#a6800f', gap: 70 }); }
        L.out('o2', made > 0.02 ? L.fmt(made * 100) + ' %' : (L.lang === 'ta' ? 'இல்லை' : 'none'));
      };
    }
  };

  /* ------------------------------------------------------------------ 3. why the sky is blue and the sunset red */
  S.sky_colour = {
    title: { ta: 'வானம் நீலம், மாலை சிவப்பு: ஒளிச்சிதறல்', en: 'Blue sky, red sunset: scattering' },
    h: 360,
    params: [{ id: 'sun', min: 3, max: 85, step: 1, value: 70, unit: '°', label: { ta: 'சூரியனின் உயரம்', en: 'Sun height' } }],
    readouts: [{ id: 'path', label: { ta: 'காற்றில் ஒளி செல்லும் தூரம்', en: 'Path of light through air' } },
               { id: 'seen', label: { ta: 'கண்ணுக்கு வரும் ஒளி', en: 'Light reaching your eye' } }],
    steps: [
      { say: { ta: 'சூரிய ஒளியில் பல நிறங்கள் கலந்துள்ளன.', en: 'Sunlight is a mix of many colours.' }, dur: 2.5 },
      { say: { ta: 'காற்றின் மிகச் சிறிய துகள்கள் நீல ஒளியை மற்ற நிறங்களைவிட அதிகமாகச் சிதறடிக்கின்றன.', en: 'Tiny air particles scatter blue light much more than other colours.' }, dur: 3 },
      { say: { ta: 'நண்பகல்: ஒளியின் பாதை குறுகியது; சிதறிய நீலம் வானம் முழுவதும் தெரிகிறது.', en: 'Noon: the path is short; scattered blue fills the whole sky.' }, dur: 3, hold: 1200 },
      { say: { ta: 'மாலை: பாதை மிக நீளம்; நீலம் வழியிலேயே சிதறிவிடுகிறது; சிவப்பு மட்டும் கண்ணுக்கு வருகிறது.', en: 'Sunset: the path is very long; blue is scattered away; mostly red reaches you.' }, dur: 3.5, hold: 1500 },
      { say: { ta: 'சூரியனின் உயரத்தை மாற்றிப் பாருங்கள்.', en: 'Move the sun and watch the colours.' }, dur: 1.5 }
    ],
    build: function (L) {
      var C = L.C, el = L.el;
      var bg = sky(L, '#7fc0f0', '#d4ecfb');
      var R = 1100, cx = 340, cy = 300 + R, atm = 80;                 // the Earth's curve, the air layer (not to scale)
      var air = el('circle', { cx: cx, cy: cy, r: R + atm, fill: '#ffffff', opacity: .18 }, L.layer);
      el('circle', { cx: cx, cy: cy, r: R, fill: '#5f9b4d' }, L.layer);
      var ex = 340, ey = 300;                                          // observer
      var eye = el('g', {}, L.layer);
      el('circle', { cx: ex, cy: ey - 20, r: 8, fill: C.skin }, eye); el('rect', { x: ex - 6, y: ey - 12, width: 12, height: 12, rx: 4, fill: C.shirt }, eye);
      var beam = el('line', { stroke: '#fff', 'stroke-width': 10, opacity: .35, 'stroke-linecap': 'round' }, L.layer);
      var sun = sunDisk(L, L.layer, 22);
      var dots = el('g', {}, L.layer), parts = [];
      var cols = [['#3f6fe0', 5.9], ['#2fb24f', 2.6], ['#f2c12e', 1.6], ['#e8483b', 1.0]];   // relative scattering ~ 1/λ⁴
      for (var i = 0; i < 48; i++) parts.push({ n: el('circle', { r: 4.2 }, dots), c: i % 4, f: i / 48, hit: 2, ox: 0, oy: 0 });
      var TAU = 0.1;                                                  // noon: ~55 % of blue gets through, sunset ~0 % (tuned, not to scale)
      function respawn(q, ratio) {                                    // decide now whether and where this light scatters
        var T = Math.exp(-cols[q.c][1] * TAU * ratio);
        q.hit = Math.random() > T ? 0.1 + Math.random() * 0.85 : 2;
        var a = Math.random() * Math.PI * 2; q.ox = Math.cos(a); q.oy = Math.sin(a);
      }
      var shown = 70;
      function pathLen(a) {                                           // length of the sun ray inside the air layer
        var dx = Math.cos(a), dy = -Math.sin(a), ox = ex - cx, oy = ey - cy, b = ox * dx + oy * dy, c = ox * ox + oy * oy - (R + atm) * (R + atm);
        return -b + Math.sqrt(b * b - c);
      }
      var L0 = pathLen(Math.PI / 2);
      return function (s) {
        if (s.step === 2) L.setP('sun', Math.round(L.lerp(shown, 80, L.smooth(s.p))));
        if (s.step === 3) L.setP('sun', Math.round(L.lerp(80, 4, L.smooth(s.p))));
        if (s.step < 2) shown = s.P.sun;
        var a = s.P.sun * Math.PI / 180, len = pathLen(a), ratio = len / L0;
        var sx = ex + Math.cos(a) * 250, sy = ey - Math.sin(a) * 250;
        sun.g.setAttribute('transform', 'translate(' + sx + ' ' + sy + ')');
        var redness = L.clamp((ratio - 1) / 6, 0, 1);
        sun.disk.setAttribute('fill', mix('#fff4b8', '#ff6a2b', redness));
        bg.set(mix('#5aaef0', '#2b3d6b', redness * .8), mix('#c8e6fb', '#ff9a4a', redness));
        L.set(beam, { x1: sx, y1: sy, x2: ex, y2: ey - 20 });
        var t = s.time, live = s.step >= 1;
        parts.forEach(function (q) {
          q.f += 0.0045;
          if (q.f > 1) { q.f = 0; q.c = (q.c + 1) % 4; if (live) respawn(q, ratio); else q.hit = 2; }
          var at = Math.min(q.f, q.hit), bx = L.lerp(sx, ex, at), by = L.lerp(sy, ey - 20, at);
          if (q.f > q.hit) { var d = (q.f - q.hit) * 380; bx += q.ox * d; by += q.oy * d; }
          L.set(q.n, { cx: bx, cy: by, fill: cols[q.c][0], opacity: q.f > q.hit ? Math.max(0, 1 - (q.f - q.hit) * 1.4) : 1 });
        });
        var blueT = Math.exp(-5.9 * TAU * ratio);
        L.out('path', '×' + L.fmt(ratio, 1) + (L.lang === 'ta' ? ' (நண்பகலை விட)' : ' (vs noon)'));
        L.out('seen', blueT < 0.25 ? (L.lang === 'ta' ? 'பெரும்பாலும் சிவப்பு, ஆரஞ்சு' : 'mostly red, orange') : (L.lang === 'ta' ? 'எல்லா நிறங்களும் (வெண்மை)' : 'all colours (white)'));
        L.label({ ta: 'நீங்கள்', en: 'You' }, ex, ey - 20, 'left', { gap: 30 });
        if (s.step === 1) L.label({ ta: 'நீலம் அதிகம் சிதறுகிறது', en: 'Blue scatters most' }, L.lerp(sx, ex, .45), L.lerp(sy, ey, .45), 'top', { color: '#3f6fe0', gap: 40 });
        if (s.step >= 3 || (s.step === 4)) L.label({ ta: 'நீண்ட பாதை', en: 'Long path' }, L.lerp(sx, ex, .5), L.lerp(sy, ey, .5), 'top', { gap: 30 });
        if (s.step === 0) L.label({ ta: 'சூரிய ஒளி (பல நிறங்கள்)', en: 'Sunlight (many colours)' }, sx, sy, 'left', { gap: 40 });
        void air; void t;
      };
    }
  };

  /* ------------------------------------------------------------------ 4. water cycle */
  S.water_cycle = {
    title: { ta: 'நீர்ச் சுழற்சி', en: 'The water cycle' },
    h: 380,
    params: [{ id: 'heat', min: 10, max: 100, step: 5, value: 70, unit: '%', label: { ta: 'சூரிய வெப்பம்', en: 'Sun heat' } }],
    readouts: [],
    steps: [
      { say: { ta: 'சூரிய வெப்பத்தால் கடல் நீர் நீராவியாக மேலே செல்கிறது: ஆவியாதல்.', en: 'The sun heats the sea; water rises as vapour: evaporation.' }, dur: 3.5 },
      { say: { ta: 'மேலே குளிர்ந்த காற்றில் நீராவி சிறு நீர்த்துளிகளாகி மேகம் ஆகிறது: ஒடுக்குதல்.', en: 'High up, cool air turns vapour into tiny droplets: a cloud forms (condensation).' }, dur: 3.5 },
      { say: { ta: 'காற்று மேகத்தை மலைக்கு நகர்த்துகிறது; துளிகள் கனமானதும் மழை பெய்கிறது.', en: 'Wind moves the cloud to the hills; heavy droplets fall as rain.' }, dur: 3.5 },
      { say: { ta: 'மழைநீர் ஆறாக ஓடி மீண்டும் கடலைச் சேர்கிறது. சுழற்சி தொடர்கிறது.', en: 'Rain water runs as a river back to the sea. The cycle goes on.' }, dur: 3.5, hold: 1500 },
      { say: { ta: 'வெப்பத்தை மாற்றிப் பாருங்கள்: அதிக வெப்பம், அதிக ஆவியாதல்.', en: 'Change the heat: more heat, more evaporation.' }, dur: 1.5 }
    ],
    build: function (L) {
      var C = L.C, el = L.el;
      sky(L, '#a9d8f7', '#e8f5ff');
      var sun = sunDisk(L, L.layer, 30); sun.g.setAttribute('transform', 'translate(90 64)');
      el('path', { d: 'M0 280 L320 280 L320 380 L0 380 Z', fill: C.sea }, L.layer);
      var waves = el('path', { fill: 'none', stroke: '#9fd0f5', 'stroke-width': 3 }, L.layer);
      el('path', { d: 'M300 380 L300 282 C 360 270 400 250 450 200 C 500 150 540 130 580 140 C 620 150 650 190 680 210 L680 380 Z', fill: '#8fbf5a' }, L.layer);
      el('path', { d: 'M450 200 C 500 150 540 130 580 140 C 620 150 650 190 680 210', fill: 'none', stroke: '#5f9b4d', 'stroke-width': 6 }, L.layer);
      var river = el('path', { d: 'M560 150 C 540 200 500 230 440 250 C 400 262 360 276 318 282', fill: 'none', stroke: C.blue, 'stroke-width': 7, 'stroke-linecap': 'round', 'stroke-dasharray': '14 10' }, L.layer);
      var vap = el('g', {}, L.layer), vp = [];
      for (var i = 0; i < 14; i++) vp.push({ n: el('circle', { r: 4, fill: '#ffffff', stroke: '#9fc4e0', 'stroke-width': 1.5 }, vap), x: 30 + (i * 37) % 270, f: i / 14 });
      var cloud = el('g', {}, L.layer);
      [[0, 0, 34], [32, -12, 30], [62, 0, 30], [30, 12, 30]].forEach(function (c) { el('circle', { cx: c[0], cy: c[1], r: c[2], fill: '#ffffff', stroke: '#c4d3de', 'stroke-width': 2 }, cloud); });
      var rain = el('g', { stroke: C.blue, 'stroke-width': 3, 'stroke-linecap': 'round' }, L.layer), drops = [];
      for (i = 0; i < 12; i++) drops.push(el('line', {}, rain));
      return function (s) {
        var t = s.time, heat = s.P.heat / 100;
        L.set(waves, { d: 'M0 284 ' + Array.apply(null, Array(9)).map(function (_, k) { return 'Q' + (k * 36 + 18) + ' ' + (284 + (k % 2 ? 5 : -5) * Math.sin(t * 2)) + ' ' + (k * 36 + 36) + ' 284'; }).join(' ') });
        var cloudGrow = s.step === 0 ? 0 : s.step === 1 ? L.smooth(s.p) : 1;
        var cx = s.step <= 1 ? 170 : s.step === 2 ? L.lerp(170, 520, L.smooth(Math.min(1, s.p * 1.6))) : 520;
        var cy = 86 + (s.step >= 2 ? 10 : 0);
        cloud.setAttribute('transform', 'translate(' + (cx - 31) + ' ' + cy + ') scale(' + (0.3 + 0.7 * cloudGrow) + ')');
        cloud.setAttribute('opacity', 0.25 + 0.75 * cloudGrow);
        Array.prototype.forEach.call(cloud.children, function (c) { c.setAttribute('fill', mix('#ffffff', '#9aa9b5', s.step >= 2 ? 0.6 : cloudGrow * 0.3)); });
        vp.forEach(function (q, i) {
          var f = (t * 0.12 * (0.4 + heat) + q.f) % 1, x = q.x + Math.sin(f * 9 + i) * 8;
          L.set(q.n, { cx: x, cy: 276 - f * 170, opacity: s.step <= 1 || s.step === 4 ? Math.min(1, (1 - f) * 3) * (0.3 + 0.7 * heat) : 0.15 });
        });
        var raining = s.step >= 2 && (s.step > 2 || s.p > 0.6);
        drops.forEach(function (d, i) {
          var f = (t * 1.1 + i / drops.length) % 1, x = cx - 40 + (i * 13) % 90, y = cy + 30 + f * 90;
          L.set(d, { x1: x, y1: y, x2: x - 3, y2: y + 12, opacity: raining ? 1 : 0 });
        });
        river.setAttribute('stroke-dashoffset', String(-t * 40));
        river.setAttribute('opacity', s.step >= 3 ? 1 : 0.25);
        if (s.step === 0) L.label({ ta: 'ஆவியாதல்', en: 'Evaporation' }, 150, 190, 'right', { color: '#2c6fa8', gap: 50 });
        if (s.step === 1) L.label({ ta: 'ஒடுக்குதல் (மேகம்)', en: 'Condensation (cloud)' }, cx + 30, cy, 'right', { gap: 60 });
        if (s.step === 2) L.label({ ta: 'மழைப்பொழிவு', en: 'Rain' }, cx, cy + 90, 'left', { color: C.blue, gap: 60 });
        if (s.step === 3) L.label({ ta: 'ஆறு கடலுக்கு', en: 'River to the sea' }, 440, 250, 'bottom', { color: C.blue, gap: 40 });
        L.label({ ta: 'கடல்', en: 'Sea' }, 120, 330, 'bottom', { gap: 4, color: '#fff' });
      };
    }
  };

  /* ------------------------------------------------------------------ 5. the heart: double circulation */
  S.heart_flow = {
    title: { ta: 'இதயம் இரத்தத்தை அனுப்பும் முறை', en: 'How the heart pumps blood' },
    h: 400,
    params: [{ id: 'bpm', min: 50, max: 140, step: 5, value: 72, unit: { ta: 'முறை/நிமிடம்', en: 'beats/min' }, label: { ta: 'இதயத் துடிப்பு', en: 'Heart rate' } }],
    readouts: [{ id: 'side', label: { ta: 'இப்போது', en: 'Now' } }],
    steps: [
      { say: { ta: 'உடலிலிருந்து ஆக்சிஜன் குறைந்த இரத்தம் வலது ஏட்ரியத்திற்கு வருகிறது.', en: 'Blood low in oxygen comes from the body into the right atrium.' }, dur: 3.5 },
      { say: { ta: 'வலது வென்ட்ரிக்கிள் சுருங்கி அதை நுரையீரலுக்கு அனுப்புகிறது.', en: 'The right ventricle squeezes and sends it to the lungs.' }, dur: 3.5 },
      { say: { ta: 'நுரையீரலில் ஆக்சிஜன் சேர்கிறது; இரத்தம் இடது ஏட்ரியத்திற்குத் திரும்புகிறது.', en: 'In the lungs it picks up oxygen and returns to the left atrium.' }, dur: 3.5 },
      { say: { ta: 'இடது வென்ட்ரிக்கிள் வலிமையாகச் சுருங்கி உடல் முழுவதும் அனுப்புகிறது.', en: 'The strong left ventricle pumps it to the whole body.' }, dur: 3.5, hold: 1200 },
      { say: { ta: 'ஒரு சுற்றில் இரத்தம் இதயத்தின் வழியாக இரண்டு முறை செல்கிறது: இரட்டைச் சுற்றோட்டம்.', en: 'In one round, blood passes through the heart twice: double circulation.' }, dur: 2.5 }
    ],
    build: function (L) {
      var C = L.C, el = L.el;
      el('rect', { x: 0, y: 0, width: L.W, height: L.H, fill: '#fbf7f2' }, L.layer);
      el('rect', { x: 250, y: 14, width: 180, height: 62, rx: 30, fill: '#f3b8c3', stroke: '#d98a9a', 'stroke-width': 3 }, L.layer);
      el('rect', { x: 230, y: 332, width: 220, height: 56, rx: 16, fill: '#e9dfd3', stroke: '#c6b6a3', 'stroke-width': 3 }, L.layer);
      // chambers, front view: the heart's right side is on the viewer's left
      var hg = el('g', {}, L.layer);
      var RA = el('rect', { x: 248, y: 140, width: 88, height: 70, rx: 22, fill: '#9fb0e6', stroke: '#5a6fb8', 'stroke-width': 3 }, hg);
      var RV = el('rect', { x: 248, y: 214, width: 88, height: 92, rx: 26, fill: '#9fb0e6', stroke: '#5a6fb8', 'stroke-width': 3 }, hg);
      var LA = el('rect', { x: 344, y: 140, width: 88, height: 70, rx: 22, fill: '#f0a1a1', stroke: '#c44b4b', 'stroke-width': 3 }, hg);
      var LV = el('rect', { x: 344, y: 214, width: 88, height: 92, rx: 26, fill: '#f0a1a1', stroke: '#c44b4b', 'stroke-width': 3 }, hg);
      el('line', { x1: 340, y1: 140, x2: 340, y2: 306, stroke: '#7d5a5a', 'stroke-width': 4 }, hg);
      var paths = [
        [[200, 360], [200, 175], [248, 175]],                         // body -> RA (vena cava)
        [[292, 175], [292, 260]],                                     // RA -> RV
        [[270, 214], [270, 110], [290, 76]],                          // RV -> lungs (pulmonary artery)
        [[390, 76], [410, 110], [410, 140]],                          // lungs -> LA (pulmonary vein)
        [[388, 175], [388, 260]],                                     // LA -> LV
        [[432, 250], [480, 250], [480, 360], [450, 360]]              // LV -> body (aorta)
      ];
      var vessels = el('g', { fill: 'none', 'stroke-width': 12, 'stroke-linecap': 'round', 'stroke-linejoin': 'round', opacity: .55 }, L.layer);
      var vcol = [C.bloodBlue, C.bloodBlue, C.bloodBlue, C.blood, C.blood, C.blood];
      paths.forEach(function (p, i) { el('path', { d: poly(p), stroke: vcol[i] }, vessels); });
      var cells = el('g', {}, L.layer), dots = [];
      for (var i = 0; i < 6; i++) dots.push(el('circle', { r: 6, stroke: '#fff', 'stroke-width': 1.5 }, cells));
      var segOf = [[0, 1], [2], [3, 4], [5], [0, 1, 2, 3, 4, 5]];
      return function (s) {
        var t = s.time, rate = s.P.bpm / 60, beat = Math.pow(Math.max(0, Math.sin(t * rate * Math.PI * 2)), 6);
        [RV, LV].forEach(function (r) { r.setAttribute('transform', 'translate(0 ' + (-beat * 4) + ')'); });
        hg.setAttribute('transform', 'translate(340 223) scale(' + (1 - beat * 0.03) + ') translate(-340 -223)');
        var segs = segOf[s.step];
        dots.forEach(function (d, i) {
          var f = (t * 0.18 * rate + i / dots.length) % 1, k = segs[Math.floor(f * segs.length)] , ff = (f * segs.length) % 1;
          var pt = along(paths[k], ff);
          L.set(d, { cx: pt[0], cy: pt[1], fill: k <= 2 ? C.bloodBlue : C.blood });
        });
        var who = [{ ta: 'உடல் → வலது ஏட்ரியம்', en: 'Body → right atrium' }, { ta: 'வலது வென்ட்ரிக்கிள் → நுரையீரல்', en: 'Right ventricle → lungs' },
                   { ta: 'நுரையீரல் → இடது ஏட்ரியம்', en: 'Lungs → left atrium' }, { ta: 'இடது வென்ட்ரிக்கிள் → உடல்', en: 'Left ventricle → body' },
                   { ta: 'முழுச் சுற்று', en: 'Full round' }][s.step];
        L.out('side', L.T(who));
        L.label({ ta: 'நுரையீரல்', en: 'Lungs' }, 430, 45, 'right', { gap: 12, color: '#b0566a' });
        L.label({ ta: 'உடல் உறுப்புகள்', en: 'Body' }, 450, 360, 'right', { gap: 60 });
        if (s.step === 0 || s.step === 4) L.label({ ta: 'வலது ஏட்ரியம்', en: 'Right atrium' }, 248, 175, 'left', { gap: 70, color: '#3e55a8' });
        if (s.step === 1 || s.step === 4) L.label({ ta: 'வலது வென்ட்ரிக்கிள்', en: 'Right ventricle' }, 248, 270, 'left', { gap: 70, color: '#3e55a8' });
        if (s.step === 2 || s.step === 4) L.label({ ta: 'இடது ஏட்ரியம்', en: 'Left atrium' }, 432, 175, 'right', { gap: 70, color: '#b23a3a' });
        if (s.step === 3 || s.step === 4) L.label({ ta: 'இடது வென்ட்ரிக்கிள்', en: 'Left ventricle' }, 432, 290, 'right', { gap: 70, color: '#b23a3a' });
      };
    }
  };

  /* ------------------------------------------------------------------ 6. Ohm's law */
  S.ohms_law = {
    title: { ta: 'ஓம் விதி: V = I × R', en: "Ohm's law: V = I × R" },
    h: 330,
    params: [
      { id: 'V', min: 1.5, max: 12, step: 1.5, value: 6, digits: 1, unit: 'V', label: { ta: 'மின்னழுத்த வேறுபாடு', en: 'Voltage' } },
      { id: 'R', min: 2, max: 20, step: 1, value: 4, unit: 'Ω', label: { ta: 'மின்தடை', en: 'Resistance' } }],
    readouts: [{ id: 'I', label: { ta: 'மின்னோட்டம் I = V ÷ R', en: 'Current I = V ÷ R' } }],
    steps: [
      { say: { ta: 'மின்கலம் கம்பியில் உள்ள எலக்ட்ரான்களைத் தள்ளுகிறது. இந்தத் தள்ளும் விசையே மின்னழுத்த வேறுபாடு V.', en: 'The battery pushes the electrons in the wire. That push is the voltage V.' }, dur: 3 },
      { say: { ta: 'மின்தடை R எலக்ட்ரான்களின் ஓட்டத்தைத் தடுக்கிறது.', en: 'The resistor R holds back the flow of electrons.' }, dur: 3 },
      { say: function (L) { var I = L.P.V / L.P.R; return (L.lang === 'ta' ? 'மின்னோட்டம் ' : 'Current ') + 'I = V ÷ R = ' + L.fmt(L.P.V, 1) + ' ÷ ' + L.P.R + ' = ' + L.fmt(I, 2) + ' A'; }, dur: 3, hold: 1500 },
      { say: { ta: 'V-ஐ இரண்டு மடங்காக்கினால் I-யும் இரண்டு மடங்காகும். நீங்களே மாற்றிப் பாருங்கள்.', en: 'Double V and the current doubles too. Try it yourself.' }, dur: 3 }
    ],
    build: function (L) {
      var C = L.C, el = L.el;
      el('rect', { x: 0, y: 0, width: L.W, height: L.H, fill: '#f7faf9' }, L.layer);
      var loop = [[110, 70], [470, 70], [470, 270], [110, 270], [110, 70]];
      el('path', { d: poly(loop), fill: 'none', stroke: '#b9762b', 'stroke-width': 8, 'stroke-linejoin': 'round' }, L.layer);
      // battery on the left side
      var bat = el('g', {}, L.layer);
      el('rect', { x: 84, y: 130, width: 52, height: 84, rx: 8, fill: '#2d3436' }, bat);
      el('rect', { x: 84, y: 130, width: 52, height: 30, rx: 8, fill: '#e74c3c' }, bat);
      el('text', { x: 110, y: 152, 'text-anchor': 'middle', fill: '#fff', 'font-size': 20, 'font-weight': 700 }, bat).textContent = '+';
      el('text', { x: 110, y: 206, 'text-anchor': 'middle', fill: '#fff', 'font-size': 22, 'font-weight': 700 }, bat).textContent = '−';
      // resistor on the top wire
      var res = el('g', {}, L.layer);
      el('rect', { x: 240, y: 52, width: 110, height: 36, rx: 10, fill: '#f4e3c3', stroke: '#8b5a2b', 'stroke-width': 3 }, res);
      var bands = el('g', {}, res);
      // bulb on the right
      var glow = el('circle', { cx: 470, cy: 170, r: 30, fill: '#fff3a0' }, L.layer);
      el('circle', { cx: 470, cy: 170, r: 20, fill: '#fffdf0', stroke: '#8d9a96', 'stroke-width': 3 }, L.layer);
      el('path', { d: 'M462 176 L466 164 L470 176 L474 164 L478 176', fill: 'none', stroke: '#b36b00', 'stroke-width': 2.5 }, L.layer);
      var meter = el('g', {}, L.layer);
      el('circle', { cx: 290, cy: 270, r: 30, fill: '#fff', stroke: '#2d3436', 'stroke-width': 4 }, meter);
      var mtxt = el('text', { x: 290, y: 277, 'text-anchor': 'middle', 'font-size': 17, 'font-weight': 700, fill: C.ink }, meter);
      // V–I graph on the right
      var gx = 540, gy = 250, gw = 120, gh = 170;
      el('line', { x1: gx, y1: gy, x2: gx + gw, y2: gy, stroke: C.ink2, 'stroke-width': 2 }, L.layer);
      el('line', { x1: gx, y1: gy, x2: gx, y2: gy - gh, stroke: C.ink2, 'stroke-width': 2 }, L.layer);
      el('text', { x: gx + gw, y: gy + 18, 'text-anchor': 'end', 'font-size': 13, fill: C.ink2 }, L.layer).textContent = 'V';
      el('text', { x: gx - 6, y: gy - gh + 4, 'text-anchor': 'end', 'font-size': 13, fill: C.ink2 }, L.layer).textContent = 'I';
      var gline = el('line', { stroke: C.blue, 'stroke-width': 3 }, L.layer), gdot = el('circle', { r: 6, fill: C.red }, L.layer);
      var es = el('g', {}, L.layer), elec = [];
      for (var i = 0; i < 22; i++) elec.push(el('circle', { r: 5, fill: '#2f7fd8', stroke: '#fff', 'stroke-width': 1.5 }, es));
      var pos = 0, lastT = 0;
      // electrons leave the − terminal (bottom of the battery) and travel round to + : the reverse of the loop above
      var eloop = loop.slice().reverse();
      return function (s) {
        var V = s.P.V, R = s.P.R, I = V / R, dt = Math.max(0, s.time - lastT); lastT = s.time;
        pos += dt * I * 0.05;
        elec.forEach(function (e, k) { var pt = along(eloop, pos + k / elec.length); L.set(e, { cx: pt[0], cy: pt[1] }); });
        var bright = L.clamp((V * I) / 36, 0, 1);                      // power P = V × I, 36 W = full glow here
        L.set(glow, { r: 22 + 30 * bright, opacity: 0.15 + 0.85 * bright });
        while (bands.firstChild) bands.removeChild(bands.firstChild);
        var nb = Math.min(8, Math.max(1, Math.round(R / 2.5)));
        for (var b = 0; b < nb; b++) el('rect', { x: 252 + b * (86 / nb), y: 54, width: 6, height: 32, fill: '#8b5a2b' }, bands);
        mtxt.textContent = L.fmt(I, 2) + ' A';
        var slope = (gh / 8) / (gw / 12);                              // axes: V 0..12, I 0..8 A (I = V/R)
        L.set(gline, { x1: gx, y1: gy, x2: gx + gw, y2: gy - Math.min(gh, (12 / R) * gh / 8) });
        L.set(gdot, { cx: gx + V / 12 * gw, cy: gy - Math.min(gh, I / 8 * gh) });
        void slope;
        L.out('I', L.fmt(I, 2) + ' A');
        L.label({ ta: 'மின்கலம்', en: 'Battery' }, 84, 172, 'left', { gap: 14 });
        if (s.step >= 1) L.label({ ta: 'மின்தடை R = ', en: 'Resistor R = ' }[L.lang] + R + ' Ω', 295, 52, 'top', { gap: 12, color: '#8b5a2b' });
        L.label({ ta: 'அம்மீட்டர்', en: 'Ammeter' }, 290, 300, 'bottom', { gap: 8 });
        if (s.step === 0) L.label({ ta: 'எலக்ட்ரான்கள்', en: 'Electrons' }, 110, 240, 'right', { gap: 40, color: C.blue });
        L.label('V–I', gx + gw / 2, gy - gh, 'top', { gap: 4, color: C.ink2, size: 13 });
      };
    }
  };

  /* ------------------------------------------------------------------ 6b. electromagnetic induction (Faraday) */
  // 10th Science (TN), magnetic effect of current: a magnet moved in or out of a coil makes a current while the
  // magnetic flux through the coil changes (Faraday); the coil's near face opposes the change (Lenz). The needle
  // follows I ∝ N × dΦ/dt, computed from the step's own motion (not from frame timing), so jumping to a step shows
  // the same picture every time. Layout and behaviour checked against PhET "Faraday's Electromagnetic Lab" (pickup
  // coil screen) as a reference; the code is our own.
  S.faraday_induction = {
    title: { ta: 'மின்காந்தத் தூண்டல்: காந்தமும் கம்பிச்சுருளும்', en: 'Electromagnetic induction: a magnet and a coil' },
    h: 340,
    params: [
      { id: 'speed', min: 1, max: 5, step: 1, value: 3, label: { ta: 'காந்தத்தின் வேகம்', en: 'Magnet speed' } },
      { id: 'turns', min: 50, max: 300, step: 50, value: 150, label: { ta: 'சுற்றுகள்', en: 'Turns' } }],
    readouts: [
      { id: 'flux', label: { ta: 'காந்தப்பாயம்', en: 'Magnetic flux' } },
      { id: 'I', label: { ta: 'தூண்டப்பட்ட மின்னோட்டம்', en: 'Induced current' } }],
    steps: [
      { say: { ta: 'காந்தம் நகரவில்லை: கம்பிச்சுருள் வழியே காந்தப்பாயம் மாறவில்லை, அதனால் கால்வனோமீட்டர் முள் 0-வில் உள்ளது.',
               en: 'The magnet is still: the magnetic flux through the coil does not change, so the galvanometer needle stays at 0.' }, dur: 3 },
      { say: { ta: 'வடமுனையை உள்ளே தள்ளுகிறோம்: காந்தப்பாயம் அதிகரிக்கிறது, முள் வலப்பக்கம் நகர்கிறது. சுருளின் இந்த முனை வடமுனை ஆகி காந்தத்தை எதிர்க்கிறது.',
               en: 'Push the north pole in: the flux increases and the needle moves right. This end of the coil becomes a north pole and pushes back.' }, dur: 3.5 },
      { say: { ta: 'காந்தம் உள்ளே நிற்கிறது: காந்தப்பாயம் மாறவில்லை, முள் மீண்டும் 0.',
               en: 'The magnet stops inside: the flux stops changing and the needle goes back to 0.' }, dur: 2.5 },
      { say: { ta: 'காந்தத்தை வெளியே இழுக்கிறோம்: காந்தப்பாயம் குறைகிறது, முள் இடப்பக்கம் நகர்கிறது. இப்போது அந்த முனை தென்முனை ஆகிறது.',
               en: 'Pull it out: the flux decreases and the needle moves left. Now that end becomes a south pole and pulls back.' }, dur: 3.5 },
      { say: { ta: 'வேகமாகத் தள்ளினால் காந்தப்பாயம் வேகமாக மாறும், முள் அதிகமாக நகரும். வேகத்தையும் சுற்றுகளையும் மாற்றிப் பாருங்கள்.',
               en: 'Push faster and the flux changes faster, so the needle moves more. Change the speed and the turns yourself.' }, dur: 3.5, hold: 1500 }
    ],
    build: function (L) {
      // IN: the N face stops at the coil's centre, where the flux is largest, so a push only increases it
      var C = L.C, el = L.el, CX = 430, CY = 118, LEN = 150, RY = 46, FAR = 165, IN = 355;
      var copper = '#c47a2c';
      // a school lab: a warm wall, a wooden bench; gradients for metal, copper and the meter (the photosynthesis sim's look)
      var defs = el('defs', {}, L.layer);
      function grad(id, stops, x2, y2) {
        var g = el('linearGradient', { id: id, x1: 0, y1: 0, x2: x2 == null ? 0 : x2, y2: y2 == null ? 1 : y2 }, defs);
        stops.forEach(function (s) { el('stop', { offset: s[0], 'stop-color': s[1] }, g); });
      }
      grad('fWall', [[0, '#dff1fb'], [1, '#f6efe1']]);
      grad('fBench', [[0, '#c98b4f'], [1, '#8e5a2b']]);
      grad('fNorth', [[0, '#ff7b6b'], [.45, '#e0402f'], [1, '#a92517']]);
      grad('fSouth', [[0, '#7aa2ff'], [.45, '#3a63d8'], [1, '#22409a']]);
      grad('fCopper', [[0, '#f0b36d'], [.5, '#c47a2c'], [1, '#8a4f17']], 1, 0);
      grad('fMeter', [[0, '#ffffff'], [1, '#e9eef0']]);
      grad('fCase', [[0, '#5d6b72'], [1, '#2f383d']]);
      var glow = el('filter', { id: 'fGlow', x: '-60%', y: '-60%', width: '220%', height: '220%' }, defs);
      el('feGaussianBlur', { stdDeviation: 3, result: 'b' }, glow);
      var fm = el('feMerge', {}, glow); el('feMergeNode', { 'in': 'b' }, fm); el('feMergeNode', { 'in': 'SourceGraphic' }, fm);
      el('rect', { x: 0, y: 0, width: L.W, height: L.H, fill: 'url(#fWall)' }, L.layer);
      el('rect', { x: 0, y: 300, width: L.W, height: 40, fill: 'url(#fBench)' }, L.layer);
      el('rect', { x: 0, y: 300, width: L.W, height: 4, fill: '#e2a86a' }, L.layer);
      // a wooden stand under the coil
      el('rect', { x: CX - LEN / 2 - 12, y: CY + RY + 6, width: LEN + 24, height: 10, rx: 4, fill: '#a86d38' }, L.layer);
      var back = el('g', { fill: 'none', stroke: '#9a5c22', 'stroke-width': 3.5, opacity: .6 }, L.layer);
      // the magnet: S half blue, N half red (the colours used in the textbook figures and in PhET), field lines around it
      var mag = el('g', {}, L.layer);
      var fl = el('g', { fill: 'none', stroke: '#8a63d2', 'stroke-width': 2, 'stroke-dasharray': '6 6', opacity: .75 }, mag);
      [[36, 52], [24, 76]].forEach(function (q) {
        el('path', { d: 'M -70 -' + q[0] / 2 + ' C -100 -' + q[1] + ', 100 -' + q[1] + ', 70 -' + q[0] / 2 }, fl);
        el('path', { d: 'M -70 ' + q[0] / 2 + ' C -100 ' + q[1] + ', 100 ' + q[1] + ', 70 ' + q[0] / 2 }, fl);
      });
      el('rect', { x: -75, y: -23, width: 75, height: 46, rx: 7, fill: 'url(#fSouth)' }, mag);
      el('rect', { x: 0, y: -23, width: 75, height: 46, rx: 7, fill: 'url(#fNorth)' }, mag);
      el('rect', { x: -70, y: -19, width: 140, height: 7, rx: 3.5, fill: '#fff', opacity: .3 }, mag);   // shine
      el('text', { x: -38, y: 9, 'text-anchor': 'middle', fill: '#fff', 'font-size': 26, 'font-weight': 700 }, mag).textContent = 'S';
      el('text', { x: 38, y: 9, 'text-anchor': 'middle', fill: '#fff', 'font-size': 26, 'font-weight': 700 }, mag).textContent = 'N';
      var front = el('g', { fill: 'none', stroke: 'url(#fCopper)', 'stroke-width': 6, 'stroke-linecap': 'round' }, L.layer);
      // wires to the galvanometer, and the galvanometer
      var x0 = CX - LEN / 2, x1 = CX + LEN / 2, GY = 248;
      var wireL = [[x0, CY + RY], [x0, GY], [CX - 46, GY]], wireR = [[CX + 46, GY], [x1, GY], [x1, CY + RY]];
      el('path', { d: poly(wireL), fill: 'none', stroke: copper, 'stroke-width': 5, 'stroke-linejoin': 'round' }, L.layer);
      el('path', { d: poly(wireR), fill: 'none', stroke: copper, 'stroke-width': 5, 'stroke-linejoin': 'round' }, L.layer);
      el('rect', { x: CX - 56, y: GY - 50, width: 112, height: 104, rx: 18, fill: 'url(#fCase)' }, L.layer);
      el('circle', { cx: CX, cy: GY, r: 44, fill: 'url(#fMeter)', stroke: '#1f272b', 'stroke-width': 2 }, L.layer);
      // coloured scale: blue for current one way, red for the other
      el('path', { d: 'M' + (CX - 30) + ' ' + (GY - 12) + ' A 38 38 0 0 1 ' + CX + ' ' + (GY - 24), fill: 'none', stroke: '#3a63d8', 'stroke-width': 5, opacity: .55 }, L.layer);
      el('path', { d: 'M' + CX + ' ' + (GY - 24) + ' A 38 38 0 0 1 ' + (CX + 30) + ' ' + (GY - 12), fill: 'none', stroke: '#e0402f', 'stroke-width': 5, opacity: .55 }, L.layer);
      for (var t = -4; t <= 4; t++) {
        var a = t * 12 * Math.PI / 180, r1 = t === 0 ? 26 : 30;
        el('line', { x1: CX + Math.sin(a) * r1, y1: GY + 14 - Math.cos(a) * r1, x2: CX + Math.sin(a) * 38, y2: GY + 14 - Math.cos(a) * 38,
                     stroke: C.ink2, 'stroke-width': t === 0 ? 2.5 : 1.5 }, L.layer);
      }
      el('text', { x: CX - 30, y: GY + 32, 'font-size': 15, 'font-weight': 700, fill: '#3a63d8', 'text-anchor': 'middle' }, L.layer).textContent = '−';
      el('text', { x: CX + 30, y: GY + 32, 'font-size': 15, 'font-weight': 700, fill: '#e0402f', 'text-anchor': 'middle' }, L.layer).textContent = '+';
      el('text', { x: CX, y: GY + 38, 'font-size': 13, 'font-weight': 700, fill: C.ink2, 'text-anchor': 'middle' }, L.layer).textContent = 'G';
      var needle = el('line', { x1: CX, y1: GY + 14, x2: CX, y2: GY - 26, stroke: '#d62828', 'stroke-width': 3.5, 'stroke-linecap': 'round' }, L.layer);
      el('circle', { cx: CX, cy: GY + 14, r: 5, fill: '#2d3436' }, L.layer);
      var dotsG = el('g', { filter: 'url(#fGlow)' }, L.layer), dots = [];
      for (var i = 0; i < 10; i++) dots.push(el('circle', { r: 5, fill: '#ffd23f', stroke: '#f08a24', 'stroke-width': 1.5 }, dotsG));
      // the coil face's pole sits just above the face, so it never covers the magnet's own N / S
      var FY = CY - RY - 18;
      var face = el('g', {}, L.layer), faceC = el('circle', { cx: x0, cy: FY, r: 14 }, face);
      var faceT = el('text', { x: x0, y: FY + 6, 'text-anchor': 'middle', fill: '#fff', 'font-size': 16, 'font-weight': 700 }, face);
      var drawn = 0, flow = 0, lastT = 0;
      function coil(n) {
        if (n === drawn) return;
        drawn = n;
        [back, front].forEach(function (g) { while (g.firstChild) g.removeChild(g.firstChild); });
        for (var k = 0; k < n; k++) {
          var x = x0 + k * LEN / (n - 1);
          el('path', { d: 'M' + x + ' ' + (CY - RY) + ' A 11 ' + RY + ' 0 0 1 ' + x + ' ' + (CY + RY) }, back);
          el('path', { d: 'M' + x + ' ' + (CY - RY) + ' A 11 ' + RY + ' 0 0 0 ' + x + ' ' + (CY + RY) }, front);
        }
      }
      // flux through the coil as the N face approaches its centre (a smooth bump), and its slope
      function phi(xn) { var u = (xn - CX) / 70; return 1 / (1 + u * u); }
      function dphi(xn) { var u = (xn - CX) / 70; return -2 * u / (70 * Math.pow(1 + u * u, 2)); }
      // where the magnet is (centre x) and how fast it moves (px per second) at this step
      function motion(s) {
        var sp = s.P.speed, dur = [3, 3.5, 2.5, 3.5, 3.5][s.step], m = 3 / (sp + 2);   // faster: the move takes less of the step
        var f = L.clamp(s.p / m, 0, 1), sm = f * f * (3 - 2 * f), dsm = s.p < m ? 6 * f * (1 - f) / (m * dur) : 0;
        if (s.step === 0) return [FAR, 0];
        if (s.step === 1 || s.step === 4) return [L.lerp(FAR, IN, sm), (IN - FAR) * dsm];
        if (s.step === 2) return [IN, 0];
        return [L.lerp(IN, FAR, sm), (FAR - IN) * dsm];
      }
      return function (s) {
        var n = Math.round(s.P.turns / 25);
        coil(n);
        var mv = motion(s), mx = mv[0], v = mv[1], xn = mx + 75;
        L.set(mag, { transform: 'translate(' + mx.toFixed(1) + ' ' + CY + ')' });
        fl.setAttribute('stroke-dashoffset', (-s.time * 14 % 12).toFixed(1));   // the field lines flow, N round to S
        var rate = dphi(xn) * v;                                   // dΦ/dt (relative units)
        var I = (s.P.turns / 150) * rate * 1.6;                      // I ∝ N × dΦ/dt; 150 turns at speed 3 peaks near 2.5
        var ang = L.clamp(I * 14, -48, 48);
        L.set(needle, { transform: 'rotate(' + ang.toFixed(1) + ' ' + CX + ' ' + (GY + 14) + ')' });
        var dt = Math.max(0, Math.min(0.1, s.time - lastT)); lastT = s.time;
        flow += dt * I * 0.35;
        var loop = wireL.concat(wireR);                              // coil end -> G -> other coil end
        dots.forEach(function (d, k) {
          var pt = along(loop, ((flow + k / dots.length) % 1 + 1) % 1);
          var on = Math.abs(I) > 0.05 && Math.abs(pt[0] - CX) > 48;     // hidden while passing through the meter
          L.set(d, { cx: pt[0], cy: pt[1], opacity: on ? 1 : 0 });
        });
        var pole = Math.abs(I) < 0.05 ? '' : (rate > 0 ? 'N' : 'S');   // the near face opposes the change (Lenz)
        face.style.display = pole ? '' : 'none';
        if (pole) { L.set(faceC, { fill: pole === 'N' ? '#d9402f' : '#3a63b8' }); faceT.textContent = pole; }
        var tr = Math.abs(rate) < 0.002 ? 0 : rate > 0 ? 1 : -1;
        L.out('flux', tr > 0 ? (L.lang === 'ta' ? 'அதிகரிக்கிறது ↑' : 'increasing ↑') : tr < 0 ? (L.lang === 'ta' ? 'குறைகிறது ↓' : 'decreasing ↓')
          : (L.lang === 'ta' ? 'மாறவில்லை' : 'not changing'));
        L.out('I', Math.abs(I) < 0.05 ? '0' : (I > 0 ? '→ ' : '← ') + L.fmt(Math.abs(I), 1));
        if (s.step === 0) L.label({ ta: 'சட்டக்காந்தம்', en: 'Bar magnet' }, mx, CY + 23, 'bottom', { gap: 22 });
        L.label({ ta: 'கம்பிச்சுருள்', en: 'Coil' }, CX + 30, CY - RY, 'top', { gap: 14, color: '#8b5a2b' });
        L.label({ ta: 'கால்வனோமீட்டர்', en: 'Galvanometer' }, CX + 46, GY, 'right', { gap: 40 });
        if (pole) L.label(pole === 'N' ? { ta: 'வடமுனை ஆகிறது', en: 'becomes N' } : { ta: 'தென்முனை ஆகிறது', en: 'becomes S' },
          x0 - 14, FY, 'left', { gap: 12, color: pole === 'N' ? '#c0392b' : '#2f5aa8' });
        if (Math.abs(I) > 0.05) L.label({ ta: 'தூண்டப்பட்ட மின்னோட்டம்', en: 'Induced current' }, x1, 200, 'right', { gap: 24, color: C.blue });
      };
    }
  };

  /* ------------------------------------------------------------------ 7. phases of the moon */
  S.moon_phases = {
    title: { ta: 'நிலவின் வடிவம் ஏன் மாறுகிறது', en: 'Why the Moon changes shape' },
    h: 360,
    params: [{ id: 'day', min: 0, max: 29.5, step: 0.5, value: 0, digits: 1, unit: { ta: 'நாள்', en: 'day' }, label: { ta: 'அமாவாசையிலிருந்து', en: 'Days after new moon' } }],
    readouts: [{ id: 'phase', label: { ta: 'பூமியிலிருந்து பார்க்கும்போது', en: 'Seen from Earth' } }, { id: 'lit', label: { ta: 'ஒளிரும் பகுதி', en: 'Part lit' } }],
    steps: [
      { say: { ta: 'சூரிய ஒளி எப்போதும் நிலவின் பாதியை ஒளிரச் செய்கிறது.', en: 'Sunlight always lights half of the Moon.' }, dur: 3 },
      { say: { ta: 'நிலவு பூமியைச் சுற்றும்போது, அந்த ஒளிரும் பாதியில் நமக்குத் தெரியும் பகுதி மாறுகிறது.', en: 'As the Moon goes round the Earth, we see a different part of that lit half.' }, dur: 6, hold: 600 },
      { say: { ta: 'சுமார் 15 ஆம் நாள்: நிலவு சூரியனுக்கு எதிர்ப்பக்கம்; முழுப் பாதியும் தெரிகிறது: பௌர்ணமி.', en: 'Around day 15 the Moon is opposite the Sun; we see the whole lit half: full moon.' }, dur: 3, hold: 1500 },
      { say: { ta: 'சுமார் 29.5 நாளில் மீண்டும் அமாவாசை. நாளை மாற்றிப் பாருங்கள்.', en: 'After about 29.5 days it is new moon again. Change the day.' }, dur: 5 }
    ],
    build: function (L) {
      var C = L.C, el = L.el;
      el('rect', { x: 0, y: 0, width: L.W, height: L.H, fill: '#141d33' }, L.layer);
      for (var i = 0; i < 40; i++) el('circle', { cx: (i * 157) % 680, cy: (i * 83) % 360, r: i % 5 ? 1 : 1.8, fill: '#ffffff', opacity: .5 }, L.layer);
      var rays = el('g', { stroke: '#ffe58a', 'stroke-width': 3, opacity: .55 }, L.layer);
      for (i = 0; i < 6; i++) { var y = 50 + i * 52; L.arrow(rays, '#ffe58a', 3).to(10, y, 70, y); }
      el('text', { x: 14, y: 30, fill: '#ffe58a', 'font-size': 14, 'font-weight': 700 }, L.layer).textContent = L.lang === 'ta' ? '← சூரிய ஒளி' : '← Sunlight';
      var ex = 230, ey = 185, R = 120;
      el('circle', { cx: ex, cy: ey, r: R, fill: 'none', stroke: '#5b6b8f', 'stroke-width': 2, 'stroke-dasharray': '6 8' }, L.layer);
      el('circle', { cx: ex, cy: ey, r: 30, fill: '#2f7fd8' }, L.layer);
      el('path', { d: 'M' + (ex - 18) + ' ' + (ey - 10) + ' q 10 -12 22 -4 q 8 10 -4 18 q -14 2 -18 -14 Z', fill: '#4caf50' }, L.layer);
      el('path', { d: 'M' + ex + ' ' + (ey - 30) + ' A 30 30 0 0 1 ' + ex + ' ' + (ey + 30) + ' Z', fill: '#000', opacity: .45 }, L.layer);
      var moon = el('g', {}, L.layer);
      el('circle', { r: 17, fill: '#3a3f4b' }, moon);
      el('path', { d: 'M0 -17 A 17 17 0 0 0 0 17 Z', fill: '#f4f1e1' }, moon);        // lit half faces the Sun (left)
      var sight = el('line', { stroke: '#9fd0ff', 'stroke-width': 2, 'stroke-dasharray': '4 5' }, L.layer);
      // the view from Earth
      var vx = 540, vy = 175, vr = 78;
      el('circle', { cx: vx, cy: vy, r: vr + 14, fill: '#0c1222', stroke: '#33405f', 'stroke-width': 2 }, L.layer);
      el('circle', { cx: vx, cy: vy, r: vr, fill: '#3a3f4b' }, L.layer);
      var litPath = el('path', { fill: '#f4f1e1' }, L.layer);
      var day = 0;
      return function (s) {
        if (s.step === 1) L.setP('day', Math.round(L.lerp(0, 14.5, L.smooth(s.p)) * 2) / 2);
        if (s.step === 2) L.setP('day', 15);
        if (s.step === 3 && s.p < 1) L.setP('day', Math.round(L.lerp(15, 29.5, L.smooth(s.p)) * 2) / 2);
        day = s.P.day;
        var th = day / 29.53 * Math.PI * 2;                       // 0 = new moon: the Moon between the Sun (left) and Earth
        var mx = ex - Math.cos(th) * R, my = ey + Math.sin(th) * R;  // anticlockwise seen from above the north pole
        moon.setAttribute('transform', 'translate(' + mx + ' ' + my + ')');
        L.set(sight, { x1: ex, y1: ey, x2: mx, y2: my });
        var lit = (1 - Math.cos(th)) / 2, waxing = th < Math.PI;
        // the lit shape: a half-disc on the lit side plus a half-ellipse (terminator) of width |cos| * r
        var k = Math.cos(th) * vr, side = waxing ? 1 : -1;
        var d = 'M' + vx + ' ' + (vy - vr) + ' A ' + vr + ' ' + vr + ' 0 0 ' + (side > 0 ? 1 : 0) + ' ' + vx + ' ' + (vy + vr) +
          ' A ' + Math.abs(k) + ' ' + vr + ' 0 0 ' + ((k > 0) === (side > 0) ? 0 : 1) + ' ' + vx + ' ' + (vy - vr) + ' Z';
        litPath.setAttribute('d', lit < 0.01 ? 'M0 0' : d);
        var ta = L.lang === 'ta', name = lit < 0.04 ? (ta ? 'அமாவாசை' : 'New moon') : lit > 0.96 ? (ta ? 'பௌர்ணமி' : 'Full moon') :
          waxing ? (ta ? 'வளர்பிறை' : 'Waxing') : (ta ? 'தேய்பிறை' : 'Waning');
        L.out('phase', name);
        L.out('lit', L.fmt(lit * 100) + ' %');
        L.label({ ta: 'பூமி', en: 'Earth' }, ex, ey + 30, 'bottom', { gap: 8 });
        L.label({ ta: 'நிலவு', en: 'Moon' }, mx, my - 17, 'top', { gap: 10 });
        L.label({ ta: 'பூமியிலிருந்து தெரிவது', en: 'What we see from Earth' }, vx, vy + vr + 14, 'bottom', { gap: 6 });
      };
    }
  };

  /* ------------------------------------------------------------------ 8. sea breeze and land breeze */
  S.sea_breeze = {
    title: { ta: 'கடற்காற்று, நிலக்காற்று', en: 'Sea breeze and land breeze' },
    h: 360,
    params: [{ id: 'hour', min: 0, max: 23, step: 1, value: 13, unit: { ta: 'மணி', en: 'h' }, label: { ta: 'நேரம்', en: 'Time of day' } }],
    readouts: [{ id: 'land', label: { ta: 'நிலம் (உதாரணம்)', en: 'Land (example)' } }, { id: 'sea', label: { ta: 'கடல் (உதாரணம்)', en: 'Sea (example)' } },
               { id: 'wind', label: { ta: 'காற்று', en: 'Wind' } }],
    steps: [
      { say: { ta: 'பகலில் சூரியன் நிலத்தையும் கடலையும் சூடாக்குகிறது.', en: 'By day the sun heats both the land and the sea.' }, dur: 3 },
      { say: { ta: 'நிலம் கடலைவிட வேகமாகச் சூடாகிறது.', en: 'The land heats up faster than the sea.' }, dur: 3 },
      { say: { ta: 'நிலத்தின் மேல் சூடான காற்று விரிவடைந்து மேலே எழுகிறது; அங்கு அழுத்தம் குறைகிறது.', en: 'Warm air over the land expands and rises; the pressure there drops.' }, dur: 3.5 },
      { say: { ta: 'கடலிலிருந்து குளிர்ந்த காற்று நிலத்தை நோக்கி வீசுகிறது: இதுவே கடற்காற்று.', en: 'Cool air from the sea blows towards the land: the sea breeze.' }, dur: 3.5, hold: 1500 },
      { say: { ta: 'இரவில் நிலம் வேகமாகக் குளிர்கிறது; காற்று எதிர்த் திசையில் வீசுகிறது: நிலக்காற்று. நேரத்தை மாற்றிப் பாருங்கள்.', en: 'At night the land cools faster; the wind turns round: the land breeze. Change the time.' }, dur: 4 }
    ],
    build: function (L) {
      var C = L.C, el = L.el;
      var bg = sky(L, '#a9d8f7', '#e8f5ff');
      var sun = sunDisk(L, L.layer, 28), moonG = el('g', {}, L.layer);
      el('circle', { r: 22, fill: '#f4f1e1' }, moonG); el('circle', { cx: 9, cy: -6, r: 20, fill: '#1f2a44' }, moonG);
      el('path', { d: 'M0 270 L330 270 L330 360 L0 360 Z', fill: C.sea }, L.layer);
      el('path', { d: 'M330 360 L330 262 L680 262 L680 360 Z', fill: C.land }, L.layer);
      el('rect', { x: 330, y: 258, width: 350, height: 8, fill: C.grass }, L.layer);
      var heatL = el('g', { stroke: '#ff7043', 'stroke-width': 3, fill: 'none', 'stroke-linecap': 'round' }, L.layer), wig = [];
      for (var i = 0; i < 5; i++) wig.push(el('path', {}, heatL));
      var loopDay = [[160, 236], [520, 236], [520, 100], [160, 100], [160, 236]];   // surface: sea -> land, rise, back aloft, sink
      var flow = el('path', { fill: 'none', 'stroke-width': 4, 'stroke-dasharray': '2 14', 'stroke-linecap': 'round' }, L.layer);
      var big = L.arrow(L.layer, C.blue, 8), up = L.arrow(L.layer, C.orange, 6), down = L.arrow(L.layer, C.blue, 6);
      return function (s) {
        if (s.step <= 3) L.setP('hour', 13);
        if (s.step === 4 && s.p < 1) L.setP('hour', Math.round(L.lerp(13, 23, L.smooth(s.p))));
        var hr = s.P.hour, day = hr >= 7 && hr <= 18, t = s.time;
        var sunAmt = day ? Math.sin(Math.PI * (hr - 6) / 12) : 0;
        var landT = 24 + 10 * Math.max(0, Math.sin(Math.PI * (hr - 8) / 14)) - (day ? 0 : 3), seaT = 26.5 + 1.2 * Math.sin(Math.PI * (hr - 9) / 14);
        if (s.step === 0) landT = seaT;                                 // before the difference is shown
        var seaBreeze = landT > seaT + 0.5, landBreeze = landT < seaT - 0.5;
        bg.set(day ? '#a9d8f7' : '#1f2a44', day ? '#e8f5ff' : '#3b4a6b');
        sun.g.setAttribute('transform', 'translate(' + (120 + (hr - 6) * 36) + ' ' + (110 - sunAmt * 60) + ')');
        sun.g.setAttribute('opacity', day ? 1 : 0); moonG.setAttribute('transform', 'translate(560 60)'); moonG.setAttribute('opacity', day ? 0 : 1);
        var hot = L.clamp((landT - seaT) / 6, 0, 1) * (s.step >= 1 ? 1 : 0);
        wig.forEach(function (w, k) { var x = 380 + k * 60, y0 = 250 - ((t * 30 + k * 13) % 40); w.setAttribute('d', 'M' + x + ' ' + y0 + ' q 6 -8 0 -16 q -6 -8 0 -16'); w.setAttribute('opacity', hot); });
        var dir = seaBreeze ? 1 : landBreeze ? -1 : 0, pts = dir >= 0 ? loopDay : loopDay.slice().reverse();
        var on = s.step >= 3 || (s.step === 2 && dir !== 0);
        L.set(flow, { d: poly(pts), stroke: dir >= 0 ? '#2f7fd8' : '#7d5bc4', 'stroke-dashoffset': String(-t * 50 * (dir || 0)), opacity: on && dir ? .9 : 0 });
        big.to(dir > 0 ? 190 : 490, 236, dir > 0 ? 470 : 210, 236, s.step >= 3 && dir ? 1 : 0);
        up.to(dir > 0 ? 520 : 160, 220, dir > 0 ? 520 : 160, 130, s.step >= 2 && dir ? 1 : 0);
        down.to(dir > 0 ? 160 : 520, 120, dir > 0 ? 160 : 520, 210, s.step >= 3 && dir ? 1 : 0);
        L.out('land', L.fmt(landT, 1) + ' °C'); L.out('sea', L.fmt(seaT, 1) + ' °C');
        var ta = L.lang === 'ta';
        L.out('wind', seaBreeze ? (ta ? 'கடற்காற்று (கடல் → நிலம்)' : 'Sea breeze (sea → land)') : landBreeze ? (ta ? 'நிலக்காற்று (நிலம் → கடல்)' : 'Land breeze (land → sea)') : (ta ? 'அமைதி' : 'Calm'));
        L.label({ ta: 'கடல்', en: 'Sea' }, 120, 320, 'bottom', { gap: 4 });
        L.label({ ta: 'நிலம்', en: 'Land' }, 560, 320, 'bottom', { gap: 4 });
        if (s.step >= 2 && dir) L.label(dir > 0 ? { ta: 'சூடான காற்று மேலே', en: 'Warm air rises' } : { ta: 'சூடான காற்று மேலே', en: 'Warm air rises' }, dir > 0 ? 520 : 160, 130, dir > 0 ? 'right' : 'left', { gap: 14, color: C.orange });
        if (s.step >= 3 && dir) L.label(dir > 0 ? { ta: 'கடற்காற்று', en: 'Sea breeze' } : { ta: 'நிலக்காற்று', en: 'Land breeze' }, 330, 236, 'top', { gap: 14, color: dir > 0 ? C.blue : C.purple });
      };
    }
  };

  /* ------------------------------------------------------------------ 9. area of a circle */
  S.circle_area = {
    title: { ta: 'வட்டத்தின் பரப்பு = πr²', en: 'Area of a circle = πr²' },
    h: 360,
    params: [{ id: 'n', min: 4, max: 32, step: 2, value: 12, label: { ta: 'துண்டுகள்', en: 'Pieces' } }],
    readouts: [{ id: 'area', label: { ta: 'பரப்பு (r = 1 எனில்)', en: 'Area (if r = 1)' } }],
    steps: [
      { say: { ta: 'வட்டத்தை சம அளவுள்ள துண்டுகளாக வெட்டுவோம்.', en: 'Cut the circle into equal slices.' }, dur: 2.5 },
      { say: { ta: 'துண்டுகளை ஒன்று மேலே, ஒன்று கீழே என மாறி மாறி அடுக்குவோம்.', en: 'Lay the slices in a row, one pointing up, the next pointing down.' }, dur: 4, hold: 800 },
      { say: { ta: 'இது ஏறக்குறைய ஒரு செவ்வகம்: நீளம் = சுற்றளவில் பாதி = πr, உயரம் = r.', en: 'It is almost a rectangle: length = half the circumference = πr, height = r.' }, dur: 3, hold: 1500 },
      { say: { ta: 'பரப்பு = நீளம் × உயரம் = πr × r = πr². துண்டுகளை அதிகமாக்கினால் சரியான செவ்வகம் ஆகும்.', en: 'Area = length × height = πr × r = πr². More slices make a perfect rectangle.' }, dur: 2.5 }
    ],
    build: function (L) {
      var C = L.C, el = L.el;
      el('rect', { x: 0, y: 0, width: L.W, height: L.H, fill: '#fbfaf6' }, L.layer);
      var g = el('g', {}, L.layer), rr = 80, cx = 120, cy = 170, slices = [];
      var guide = el('g', {}, L.layer);
      var lenL = L.arrow(guide, C.purple, 3), lenR = L.arrow(guide, C.purple, 3), hArr = L.arrow(guide, C.green, 3), hArr2 = L.arrow(guide, C.green, 3);
      function rebuild(n) {
        while (g.firstChild) g.removeChild(g.firstChild); slices = [];
        var a = Math.PI * 2 / n;
        for (var i = 0; i < n; i++) {
          var d = 'M0 0 L' + (rr * Math.cos(-a / 2)) + ' ' + (rr * Math.sin(-a / 2)) + ' A ' + rr + ' ' + rr + ' 0 0 1 ' + (rr * Math.cos(a / 2)) + ' ' + (rr * Math.sin(a / 2)) + ' Z';
          slices.push(el('path', { d: d, fill: i % 2 ? '#f2a93b' : '#3c8dd6', stroke: '#fff', 'stroke-width': 1.5 }, g));
        }
      }
      var curN = 0;
      return function (s) {
        var n = s.P.n; if (n !== curN) { rebuild(n); curN = n; }
        var a = Math.PI * 2 / n, chord = rr * a, x0 = 270, base = 250;
        var q = s.step === 0 ? 0 : s.step === 1 ? L.smooth(s.p) : 1;
        slices.forEach(function (sl, i) {
          var th = i * a, up = i % 2 === 0;                            // start: centre direction th, apex at the centre
          var fx = x0 + Math.floor(i / 2) * chord + (up ? 0 : chord / 2), fy = up ? base : base - rr;
          var fth = up ? -Math.PI / 2 : Math.PI / 2;
          var sep = s.step === 0 ? L.smooth(s.p) * 6 : 0;
          var x = L.lerp(cx + Math.cos(th) * sep, fx, q), y = L.lerp(cy + Math.sin(th) * sep, fy, q);
          var dth = fth - th; while (dth > Math.PI) dth -= 2 * Math.PI; while (dth < -Math.PI) dth += 2 * Math.PI;
          sl.setAttribute('transform', 'translate(' + x.toFixed(1) + ' ' + y.toFixed(1) + ') rotate(' + ((th + dth * q) * 180 / Math.PI).toFixed(1) + ')');
        });
        var Lx = x0 - chord / 2, Rx = x0 + (n / 2) * chord - chord / 2 + chord / 2, show = s.step >= 2 ? 1 : 0;
        lenL.to((Lx + Rx) / 2, base + 26, Lx, base + 26, show); lenR.to((Lx + Rx) / 2, base + 26, Rx, base + 26, show);
        hArr.to(Rx + 22, base - rr / 2, Rx + 22, base - rr, show); hArr2.to(Rx + 22, base - rr / 2, Rx + 22, base, show);
        if (show) { L.label({ ta: 'நீளம் = πr', en: 'length = πr' }, (Lx + Rx) / 2, base + 26, 'bottom', { gap: 8, color: C.purple });
                    L.label({ ta: 'உயரம் = r', en: 'height = r' }, Rx + 22, base - rr / 2, 'right', { gap: 10, color: C.green }); }
        if (s.step === 0) L.label({ ta: 'ஆரம் r', en: 'radius r' }, cx + rr / 2, cy, 'top', { gap: 30 });
        L.out('area', 'π × 1 × 1 ≈ ' + L.fmt(Math.PI, 2));
      };
    }
  };

  /* ------------------------------------------------------------------ 10. demand, supply and price */
  S.demand_price = {
    title: { ta: 'தேவை அதிகமானால் விலை ஏன் உயர்கிறது', en: 'Why prices rise when demand rises' },
    h: 340,
    params: [
      { id: 'buyers', min: 1, max: 20, step: 1, value: 4, label: { ta: 'வாங்குபவர்கள்', en: 'Buyers' } },
      { id: 'stock', min: 2, max: 20, step: 1, value: 10, label: { ta: 'பொருள் இருப்பு', en: 'Mangoes in stock' } }],
    readouts: [{ id: 'price', label: { ta: 'ஒரு பழத்தின் விலை (உதாரணம்)', en: 'Price of one mango (example)' } }],
    steps: [
      { say: { ta: 'கடையில் 10 மாம்பழங்கள்; வாங்க 4 பேர் மட்டும்: விலை குறைவு.', en: '10 mangoes in the shop and only 4 buyers: the price is low.' }, dur: 3 },
      { say: { ta: 'வாங்குபவர்கள் அதிகமாகிறார்கள், ஆனால் பழங்கள் அதே அளவு: விலை உயர்கிறது.', en: 'More buyers come, but the mangoes stay the same: the price goes up.' }, dur: 4, hold: 1200 },
      { say: { ta: 'அதிக பழங்கள் சந்தைக்கு வந்தால் விலை மீண்டும் குறைகிறது.', en: 'When more mangoes reach the market, the price falls again.' }, dur: 4, hold: 1200 },
      { say: { ta: 'விலை தேவையையும் இருப்பையும் பொறுத்தது. இரண்டையும் மாற்றிப் பாருங்கள்.', en: 'Price depends on demand and supply. Change both and see.' }, dur: 2 }
    ],
    build: function (L) {
      var C = L.C, el = L.el;
      sky(L, '#fdf1d8', '#fffaf0');
      el('rect', { x: 0, y: 290, width: L.W, height: 50, fill: '#d8c3a0' }, L.layer);
      el('path', { d: 'M420 90 L660 90 L640 60 L440 60 Z', fill: '#e24a3b' }, L.layer);
      el('rect', { x: 440, y: 90, width: 200, height: 12, fill: '#f5d3a1' }, L.layer);
      el('rect', { x: 430, y: 200, width: 220, height: 90, rx: 6, fill: '#a86b3c' }, L.layer);
      var crate = el('g', {}, L.layer), mangoes = [];
      for (var i = 0; i < 20; i++) mangoes.push(el('ellipse', { rx: 11, ry: 9, fill: '#f7b32b', stroke: '#c7781a', 'stroke-width': 2 }, crate));
      var tag = el('g', {}, L.layer);
      el('rect', { x: -48, y: -22, width: 96, height: 44, rx: 10, fill: '#fff', stroke: C.ink, 'stroke-width': 2.5 }, tag);
      var tagT = el('text', { y: 8, 'text-anchor': 'middle', 'font-size': 22, 'font-weight': 800, fill: C.red }, tag);
      var crowd = el('g', {}, L.layer), people = [];
      for (i = 0; i < 20; i++) {
        var p = el('g', {}, crowd);
        el('circle', { cy: -46, r: 9, fill: C.skin }, p); el('rect', { x: -9, y: -36, width: 18, height: 30, rx: 7, fill: ['#3c78c8', '#2e9a5b', '#7d5bc4', '#e0483c'][i % 4] }, p);
        el('line', { x1: -4, y1: -6, x2: -4, y2: 10, stroke: '#2c3e50', 'stroke-width': 5 }, p); el('line', { x1: 4, y1: -6, x2: 4, y2: 10, stroke: '#2c3e50', 'stroke-width': 5 }, p);
        people.push(p);
      }
      var price = 10;
      return function (s) {
        if (s.step === 0) { L.setP('buyers', 4); L.setP('stock', 10); }
        if (s.step === 1) { L.setP('buyers', Math.round(L.lerp(4, 16, L.smooth(s.p)))); L.setP('stock', 10); }
        if (s.step === 2) { L.setP('buyers', 16); L.setP('stock', Math.round(L.lerp(10, 20, L.smooth(s.p)))); }
        var b = s.P.buyers, st = s.P.stock;
        var target = 10 * Math.pow(b / st, 0.7) + 4;                   // an example rule: more buyers per mango, higher price
        price = L.lerp(price, target, 0.12);
        mangoes.forEach(function (m, i) { var r = Math.floor(i / 7), c = i % 7; L.set(m, { cx: 455 + c * 27, cy: 190 - r * 16, opacity: i < st ? 1 : 0 }); });
        people.forEach(function (p, i) {
          var row = Math.floor(i / 10), col = i % 10, x = 390 - col * 36 - row * 14, y = 292 + row * 0;
          p.setAttribute('transform', 'translate(' + x + ' ' + (y - row * 6) + ')'); p.setAttribute('opacity', i < b ? 1 : 0);
        });
        tag.setAttribute('transform', 'translate(540 145)');
        tagT.textContent = '₹' + L.fmt(price);
        L.out('price', '₹' + L.fmt(price) + (L.lang === 'ta' ? ' (' + b + ' பேர், ' + st + ' பழம்)' : ' (' + b + ' buyers, ' + st + ' mangoes)'));
        L.label({ ta: 'வாங்குபவர்கள் (தேவை)', en: 'Buyers (demand)' }, 300, 240, 'top', { gap: 30, color: C.blue });
        L.label({ ta: 'மாம்பழம் (இருப்பு)', en: 'Mangoes (supply)' }, 540, 236, 'bottom', { gap: 4, color: '#a86a12' });
      };
    }
  };

  window.ARCNAVE_SIMS = S;
})();
// Tamil words below were checked by hand (2026-11-05; faraday_induction words 2026-11-07, inflections of textbook words): standard forms or inflections of textbook words that the
// science-only corpus does not contain (scripts/check_lab_tamil.py lists anything new).
// tamil-reviewed: ஏட்ரியத்திற்குத் அடுக்குவோம் அதிகமாகச் அதிகமாகிறார்கள் அதிகமாக்கினால் அனுப்புகின்றன அமாவாசை அமாவாசையிலிருந்து ஆக்சிஜனும் ஆறாக இப்போதைய இயக்குங்கள் இருப்பு இருப்பையும் உராய்வால் எதிர்ப்பக்கம் எலக்ட்ரான்களைத் ஒளிரச் ஓட்டத்தைத் கடற்காற்று கடலிலிருந்து கடலைச் கடலையும் கடலைவிட கனமானதும் கலந்துள்ளன குறைகின்றன குறைத்துப் குளிர்கிறது சந்தைக்கு சாய்தல் சாய்வும் சிதறடிக்கின்றன சிதறிய சிதறிவிடுகிறது சிதறுகிறது சுற்றளவில் சுற்றும்போது சூடாக்குகிறது சூரியனுக்கு செவ்வகம் தெரிவது தேய்பிறை தேவையையும் நகர்த்துகிறது நண்பகலை நண்பகல் நாளை நிறங்களைவிட நிற்கின்றன நிலக்காற்று நிலத்தையும் நிலவின் நிலவு நீங்களும் நீங்களே நீர்த்துளிகளாகி நுரையீரலில் பழத்தின் பாதியில் பாதியும் பாதியை பிடிக்கிறது பிரேக் பெய்கிறது பேருந்தும் பேர் பௌர்ணமி மடங்காக்கினால் மலைக்கு மழைப்பொழிவு மாம்பழங்கள் மாம்பழம் முயல்கிறது முழுப் மேகத்தை வட்டத்தை வந்தால் வலிமையாகச் வளர்பிறை வழியிலேயே வாங்க வாங்குபவர்கள் வீசுகிறது வெட்டுவோம் வென்ட்ரிக்கிள் வேகத்திலேயே ஆகி இழுக்கிறோம் காந்தமும் சட்டக்காந்தம் சுற்றுகளையும் தள்ளினால் தள்ளுகிறோம் நகரவில்லை மாறவில்லை வேகத்தையும்
