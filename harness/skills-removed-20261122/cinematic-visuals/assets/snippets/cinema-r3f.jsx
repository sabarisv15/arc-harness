// palette (same as palette.js) — exported for ES modules
// ===================== PALETTE GENERATOR (plain JS, works in any output) =====================
// Pick numbers from your BRIEF, get a harmonious palette. Do not hand-type hex colors.
//   const P = makePalette({ hue: 205, scheme: 'complementary', light: 'night', vivid: 0.7 });
//   three.js: new THREE.Color(P.bg)      CSS: applyPaletteCSS(P) → var(--bg), var(--key) …
//
// hue    0-360, chosen from what the SUBJECT means (see references/art-direction.md, "Hue from meaning")
// scheme 'complementary' | 'analogous' | 'split' | 'triad' | 'mono'
// light  'night' | 'dusk' | 'golden' | 'day' | 'overcast' | 'studio-dark' | 'studio-light' | 'dream'
// vivid  0 (grey, gritty) … 1 (saturated, pop). Default 0.6
// temp   'warm-key' (warm key, cool rim — default) | 'cool-key' (cool key, warm rim)
// accentHue  optional: force the accent hue when a genre needs a specific pair (synthwave: hue 310 + accentHue 185 cyan)
export function makePalette({ hue = 210, scheme = 'complementary', light = 'dusk', vivid = 0.6, temp = 'warm-key', accentHue: forceAccent } = {}) {
  const wrap = h => ((h % 360) + 360) % 360;
  const off = { complementary: [180, 180], analogous: [30, -30], split: [150, 210], triad: [120, 240], mono: [0, 0] }[scheme] || [180, 180];
  const accentHue = forceAccent !== undefined ? wrap(forceAccent) : wrap(hue + off[0]);
  const secondHue = forceAccent !== undefined ? wrap(hue + 25) : wrap(hue + off[1]);
  // [bg lightness, bg saturation scale, key lightness, ground darkening]
  const L = {
    'night':        [0.05, 0.55, 0.70, 0.5],
    'dusk':         [0.16, 0.60, 0.68, 0.45],
    'golden':       [0.58, 0.75, 0.72, 0.35],
    'day':          [0.74, 0.50, 0.92, 0.55],
    'overcast':     [0.58, 0.12, 0.85, 0.5],
    'studio-dark':  [0.035, 0.25, 0.92, 0.6],
    'studio-light': [0.90, 0.10, 0.97, 0.85],
    'dream':        [0.82, 0.45, 0.93, 0.8],
  }[light] || [0.16, 0.6, 0.68, 0.45];
  const s = Math.max(0, Math.min(1, vivid));
  const warm = 35, cool = 210;
  const keyHue = temp === 'cool-key' ? cool : (light === 'golden' ? 30 : warm);
  const rimHue = temp === 'cool-key' ? (scheme === 'mono' ? hue : accentHue) : (scheme === 'mono' ? hue : accentHue);
  // Yellow-greens (55-100°) look cheap when saturated: tame them. Dreamy/light moods get pastel accents.
  const tame = h => (h > 55 && h < 100 ? 0.55 : 1);
  const accL = { dream: 0.76, 'studio-light': 0.5, day: 0.5, overcast: 0.55 }[light] || 0.6;
  const accS = (h, base) => Math.min(1, (base + 0.45 * s) * tame(h) * (light === 'dream' ? 0.6 : 1));
  const P = {
    bg:     hsl(hue, s * L[1], L[0]),
    ground: hsl(hue, s * L[1] * 0.7, L[0] * L[3] + 0.02),
    key:    hsl(keyHue, 0.25 + 0.5 * s, L[2]),
    rim:    hsl(rimHue, accS(rimHue, 0.4), Math.max(0.55, accL)),
    fill:   hsl(hue, 0.3 * s + 0.1, Math.min(0.75, L[0] + 0.25)),
    accent: hsl(accentHue, accS(accentHue, 0.4), accL),
    second: hsl(secondHue, accS(secondHue, 0.3), accL - 0.04),
    text:   L[0] > 0.5 ? hsl(hue, 0.3, 0.12) : hsl(hue, 0.15, 0.94),
    isLight: L[0] > 0.5,
  };
  return P;
}
function hsl(h, s, l) {   // → { hex: 0xRRGGBB, css: '#rrggbb' }
  s = Math.max(0, Math.min(1, s)); l = Math.max(0, Math.min(1, l));
  const k = n => (n + h / 30) % 12, a = s * Math.min(l, 1 - l);
  const f = n => Math.round(255 * (l - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1)))));
  const hex = (f(0) << 16) | (f(8) << 8) | f(4);
  return { hex, css: '#' + hex.toString(16).padStart(6, '0') };
}
export function applyPaletteCSS(P, el = document.documentElement) {
  for (const k of ['bg', 'ground', 'key', 'rim', 'fill', 'accent', 'second', 'text']) el.style.setProperty('--' + k, P[k].css);
}
// ================================= END PALETTE GENERATOR =================================

// ===================== CINEMA KIT FOR REACT THREE FIBER =====================
// deps: npm i three @react-three/fiber @react-three/postprocessing postprocessing
// Usage inside <Canvas> (camera fov is set by the Director):
//   const P = makePalette({ hue: 210, scheme: 'mono', light: 'night', vivid: 0.2 });
//   <color attach="background" args={[P.bg.hex]} /> <fog attach="fog" args={[P.bg.hex, 8, 40]} />
//   <group ref={hero}>…</group>
//   <Director subject={hero} shots={SHOTS} />
//   <Particles type="rain" area={[20, 12, 20]} center={[0, 5, 0]} />
//   <Cinema look="noir" />
import * as THREE from 'three';
import { useMemo, useRef, useEffect } from 'react';
import { useFrame, useThree } from '@react-three/fiber';
import { EffectComposer, Bloom, ToneMapping } from '@react-three/postprocessing';
import { Effect, ToneMappingMode } from 'postprocessing';

export const LOOKS = {
  'clean':        { contrast: 1.05, saturation: 1.0,  lift: 0.0,  shadows: [0, 0, 0],          highlights: [0, 0, 0],          vignette: 0.25, grain: 0.02, aberration: 0.0,   bloom: 0.5 },
  'warm-film':    { contrast: 1.08, saturation: 1.05, lift: 0.03, shadows: [-0.02, 0.01, 0.03], highlights: [0.05, 0.02, -0.03], vignette: 0.4,  grain: 0.05, aberration: 0.001, bloom: 0.6 },
  'teal-orange':  { contrast: 1.12, saturation: 1.1,  lift: 0.0,  shadows: [-0.05, 0.02, 0.05], highlights: [0.07, 0.02, -0.05], vignette: 0.45, grain: 0.04, aberration: 0.0015, bloom: 0.6 },
  'noir':         { contrast: 1.35, saturation: 0.0,  lift: 0.0,  shadows: [0, 0, 0.01],        highlights: [0.01, 0.01, 0],     vignette: 0.65, grain: 0.08, aberration: 0.0,   bloom: 0.5 },
  'bleach':       { contrast: 1.25, saturation: 0.55, lift: 0.0,  shadows: [0, 0.01, 0.02],     highlights: [0.02, 0.02, 0.01],  vignette: 0.5,  grain: 0.06, aberration: 0.001, bloom: 0.4 },
  'cold-thriller':{ contrast: 1.15, saturation: 0.8,  lift: 0.01, shadows: [-0.03, 0.03, 0.05], highlights: [0, 0.02, 0.02],     vignette: 0.55, grain: 0.05, aberration: 0.001, bloom: 0.5 },
  'pastel':       { contrast: 0.9,  saturation: 0.85, lift: 0.08, shadows: [0.03, 0.0, 0.05],   highlights: [0.04, 0.02, 0.03],  vignette: 0.2,  grain: 0.03, aberration: 0.0,   bloom: 0.7 },
  'storybook':    { contrast: 1.0,  saturation: 1.15, lift: 0.05, shadows: [0.02, 0.0, 0.04],   highlights: [0.05, 0.03, -0.01], vignette: 0.35, grain: 0.04, aberration: 0.0,   bloom: 0.6 },
  'neon':         { contrast: 1.15, saturation: 1.3,  lift: 0.0,  shadows: [0.02, -0.02, 0.06], highlights: [0.03, 0.0, 0.04],   vignette: 0.55, grain: 0.04, aberration: 0.004, bloom: 0.95 },
  'vintage':      { contrast: 0.95, saturation: 0.65, lift: 0.07, shadows: [0.03, 0.01, -0.02], highlights: [0.06, 0.04, 0.0],   vignette: 0.55, grain: 0.09, aberration: 0.002, bloom: 0.45 },
};

const gradeFrag = /* glsl */`
  uniform float uTime, uContrast, uSaturation, uLift, uVignette, uGrain, uAberration;
  uniform vec3 uShadows, uHighlights;
  float h2(vec2 p){ return fract(sin(dot(p, vec2(12.9898,78.233))) * 43758.5453); }
  vec3 toS(vec3 c){ return pow(max(c, 0.0), vec3(1.0/2.2)); }
  vec3 toL(vec3 c){ return pow(max(c, 0.0), vec3(2.2)); }
  void mainImage(const in vec4 inputColor, const in vec2 uv, out vec4 outputColor) {
    vec2 d = uv - 0.5; float ca = uAberration * dot(d, d) * 4.0;
    vec3 c = toS(vec3(texture2D(inputBuffer, uv + d * ca).r, inputColor.g, texture2D(inputBuffer, uv - d * ca).b));
    float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
    c = mix(vec3(l), c, uSaturation);
    c = (c - 0.5) * uContrast + 0.5;
    c += uShadows * (1.0 - smoothstep(0.0, 0.5, l)) + uHighlights * smoothstep(0.5, 1.0, l);
    c = uLift + c * (1.0 - uLift);
    c *= 1.0 - uVignette * smoothstep(0.25, 0.85, length(d) * 1.4);
    c += (h2(uv * 1000.0 + fract(uTime) * 100.0) - 0.5) * uGrain;
    outputColor = vec4(toL(clamp(c, 0.0, 1.0)), inputColor.a);
  }`;

class FilmGradeEffect extends Effect {
  constructor(o) {
    super('FilmGrade', gradeFrag, { uniforms: new Map([
      ['uTime', new THREE.Uniform(0)], ['uContrast', new THREE.Uniform(o.contrast)], ['uSaturation', new THREE.Uniform(o.saturation)],
      ['uLift', new THREE.Uniform(o.lift)], ['uShadows', new THREE.Uniform(new THREE.Vector3(...o.shadows))],
      ['uHighlights', new THREE.Uniform(new THREE.Vector3(...o.highlights))], ['uVignette', new THREE.Uniform(o.vignette)],
      ['uGrain', new THREE.Uniform(o.grain)], ['uAberration', new THREE.Uniform(o.aberration)],
    ]) });
  }
  update(renderer, inputBuffer, dt) { this.uniforms.get('uTime').value += dt; }
}

/** Grade + bloom + ACES. Put it LAST inside <Canvas>. Only colors above 1.0 bloom (boost focal lights only). */
export function Cinema({ look = 'warm-film', ...over }) {
  const o = { ...(LOOKS[look] || LOOKS['warm-film']), ...over };
  const grade = useMemo(() => new FilmGradeEffect(o), [look, JSON.stringify(over)]);
  return (
    <EffectComposer multisampling={4}>
      <Bloom mipmapBlur luminanceThreshold={1} luminanceSmoothing={0.2} intensity={o.bloom * 1.6} radius={0.6} />
      <ToneMapping mode={ToneMappingMode.ACES_FILMIC} />
      <primitive object={grade} />
    </EffectComposer>
  );
}

/** Auto-framing camera. subject = ref to the hero group. Same SHOT schema as the HTML kit:
 *  { az, el, zoom, push, orbit, fov, aim, roll, shake, cut } */
export function Director({ subject, shots, hold = 7, blend = 2.5 }) {
  const sph = useRef(new THREE.Sphere()); const tmp = useMemo(() => ({ box: new THREE.Box3(), p: new THREE.Vector3(), l: new THREE.Vector3(), p2: new THREE.Vector3(), l2: new THREE.Vector3() }), []);
  const ease = x => x * x * (3 - 2 * x);
  const get = i => ({ az: 0, el: 10, zoom: 1, push: 0.12, orbit: 6, fov: 32, aim: [0, 0, 0], roll: 0, shake: 0, cut: false, ...shots[i % shots.length] });
  const sample = (s, k, P, L) => {
    const e = ease(k), r = sph.current.radius, c = sph.current.center;
    const dist = (r / Math.sin(THREE.MathUtils.degToRad(s.fov) / 2)) * s.zoom * (1 - s.push * e);
    const az = THREE.MathUtils.degToRad(s.az + s.orbit * (e - 0.5)), el = THREE.MathUtils.degToRad(s.el);
    L.set(c.x + s.aim[0] * r, c.y + s.aim[1] * r, c.z + s.aim[2] * r);
    P.set(L.x + Math.sin(az) * Math.cos(el) * dist, L.y + Math.sin(el) * dist, L.z + Math.cos(az) * Math.cos(el) * dist);
  };
  useFrame(({ camera, clock }) => {
    if (!subject.current) return;
    if (sph.current.radius <= 0) { tmp.box.setFromObject(subject.current); tmp.box.getBoundingSphere(sph.current); }
    const t = clock.elapsedTime, i = Math.floor(t / hold), k = (t % hold) / hold, s = get(i), n = get(i + 1);
    sample(s, k, tmp.p, tmp.l);
    let fov = s.fov, roll = s.roll, shake = s.shake;
    const into = (t % hold) - (hold - blend);
    if (into > 0 && shots.length > 1 && !n.cut) {
      const b = ease(into / blend); sample(n, 0, tmp.p2, tmp.l2);
      tmp.p.lerp(tmp.p2, b); tmp.l.lerp(tmp.l2, b); fov += (n.fov - fov) * b; roll += (n.roll - roll) * b; shake += (n.shake - shake) * b;
    }
    if (shake) { const r = sph.current.radius * shake; tmp.p.x += (Math.sin(t * 1.7) + Math.sin(t * 3.1) * 0.5) * r; tmp.p.y += (Math.sin(t * 2.3) + Math.sin(t * 4.7) * 0.4) * r * 0.7; }
    camera.position.copy(tmp.p); camera.fov = fov; camera.updateProjectionMatrix(); camera.lookAt(tmp.l);
    if (roll) camera.rotateZ(THREE.MathUtils.degToRad(roll));
  });
  return null;
}

function useSoftDot() {
  return useMemo(() => {
    const c = document.createElement('canvas'); c.width = c.height = 64; const g = c.getContext('2d');
    const grd = g.createRadialGradient(32, 32, 0, 32, 32, 32);
    grd.addColorStop(0, 'rgba(255,255,255,1)'); grd.addColorStop(0.3, 'rgba(255,255,255,0.5)'); grd.addColorStop(1, 'rgba(255,255,255,0)');
    g.fillStyle = grd; g.fillRect(0, 0, 64, 64); const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; return t;
  }, []);
}

/** type: dust | embers | snow | fireflies | bokeh  (rain: use the HTML kit's LineSegments version or thin stretched points) */
export function Particles({ type = 'dust', count, area = [40, 12, 40], center = [0, 4, 0], color, size, opacity }) {
  const D = { dust: [700, 0xffe8c8, 0.06, 0.55, [0, 0.02, 0]], embers: [400, 0xff8a3c, 0.09, 0.9, [0.1, 0.9, 0]],
    snow: [1500, 0xffffff, 0.09, 0.85, [0.05, -0.8, 0]], fireflies: [120, 0xc8ff7a, 0.16, 1, [0, 0, 0]],
    bokeh: [40, 0xffd9a0, 0.9, 0.18, [0.02, 0.01, 0]] }[type] || [700, 0xffffff, 0.06, 0.5, [0, 0, 0]];
  const N = count ?? D[0], map = useSoftDot(), ref = useRef();
  const [pos, seed] = useMemo(() => {
    const p = new Float32Array(N * 3), s = new Float32Array(N);
    for (let i = 0; i < N; i++) { for (let a = 0; a < 3; a++) p[i * 3 + a] = center[a] + (Math.random() - 0.5) * area[a]; s[i] = Math.random() * 100; }
    return [p, s];
  }, [N]);
  const col = useMemo(() => { const c = new THREE.Color(color ?? D[1]); if (type === 'embers' || type === 'fireflies') c.multiplyScalar(2.5); return c; }, [color, type]);
  useFrame(({ clock }, dt) => {
    const t = clock.elapsedTime, v = D[4], lo = center.map((c, a) => c - area[a] / 2), hi = center.map((c, a) => c + area[a] / 2);
    for (let i = 0; i < N; i++) {
      for (let a = 0; a < 3; a++) {
        let x = pos[i * 3 + a] + v[a] * dt * (type === 'embers' && a === 1 ? 0.5 + (seed[i] % 1) : 1);
        if (type === 'snow' && a === 0) x += Math.sin(t + seed[i]) * 0.3 * dt;
        if (type === 'dust' || type === 'fireflies') x += Math.sin(t * 0.3 + seed[i] * (a + 1)) * 0.004;
        pos[i * 3 + a] = x < lo[a] ? hi[a] : x > hi[a] ? lo[a] : x;
      }
    }
    if (ref.current) ref.current.geometry.attributes.position.needsUpdate = true;
  });
  return (
    <points ref={ref}>
      <bufferGeometry><bufferAttribute attach="attributes-position" count={N} array={pos} itemSize={3} /></bufferGeometry>
      <pointsMaterial map={map} color={col} size={size ?? D[2]} opacity={opacity ?? D[3]} transparent depthWrite={false} blending={THREE.AdditiveBlending} />
    </points>
  );
}
// ================================= END CINEMA KIT FOR REACT THREE FIBER =================================
