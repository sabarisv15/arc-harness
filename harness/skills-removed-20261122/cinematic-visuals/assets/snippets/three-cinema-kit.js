// ===================== CINEMA KIT (three.js r155+, ES modules) =====================
// Technical backbone only. The LOOK comes from your brief: you choose look, palette, shots, particles.
// Paste this whole block right after `import * as THREE from 'three';` (importmap must map "three/addons/").
//   (1) const cinema = createCinema(renderer, scene, camera, { look: 'teal-orange', ...overrides });
//       loop: cinema.render(t)   ← replaces renderer.render(scene, camera)
//   (2) const director = createDirector(camera, subject, SHOTS, { controls });   loop: director.update(t)
//   (3) const fx = addParticles(scene, 'embers', {...});                        loop: fx.update(t, dt)
//   (4) addStudioEnv(renderer, scene, 0.5)  if anything is metal/glass/glossy
import { EffectComposer } from 'three/addons/postprocessing/EffectComposer.js';
import { RenderPass } from 'three/addons/postprocessing/RenderPass.js';
import { UnrealBloomPass } from 'three/addons/postprocessing/UnrealBloomPass.js';
import { ShaderPass } from 'three/addons/postprocessing/ShaderPass.js';
import { OutputPass } from 'three/addons/postprocessing/OutputPass.js';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';

// ---------- Grade looks: pick the one that matches the FEELING in your brief ----------
// shadows/highlights = color tint added to dark/bright areas; lift raises blacks (film/pastel feel)
const LOOKS = {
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

const FilmGradeShader = {
  uniforms: {
    tDiffuse: { value: null }, uTime: { value: 0 },
    uContrast: { value: 1 }, uSaturation: { value: 1 }, uLift: { value: 0 },
    uShadows: { value: new THREE.Vector3() }, uHighlights: { value: new THREE.Vector3() },
    uVignette: { value: 0.3 }, uGrain: { value: 0.03 }, uAberration: { value: 0 },
  },
  vertexShader: 'varying vec2 vUv; void main(){ vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position,1.0); }',
  fragmentShader: `
    uniform sampler2D tDiffuse; uniform float uTime, uContrast, uSaturation, uLift, uVignette, uGrain, uAberration;
    uniform vec3 uShadows, uHighlights; varying vec2 vUv;
    float hash(vec2 p){ return fract(sin(dot(p, vec2(12.9898,78.233))) * 43758.5453); }
    void main(){
      vec2 d = vUv - 0.5;
      float ca = uAberration * dot(d, d) * 4.0;
      vec3 c = vec3(texture2D(tDiffuse, vUv + d * ca).r, texture2D(tDiffuse, vUv).g, texture2D(tDiffuse, vUv - d * ca).b);
      float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
      c = mix(vec3(l), c, uSaturation);
      c = (c - 0.5) * uContrast + 0.5;
      c += uShadows * (1.0 - smoothstep(0.0, 0.5, l)) + uHighlights * smoothstep(0.5, 1.0, l);
      c = uLift + c * (1.0 - uLift);
      c *= 1.0 - uVignette * smoothstep(0.25, 0.85, length(d) * 1.4);
      c += (hash(vUv * 1000.0 + fract(uTime) * 100.0) - 0.5) * uGrain;
      gl_FragColor = vec4(clamp(c, 0.0, 1.0), 1.0);
    }`,
};

function createCinema(renderer, scene, camera, opts = {}) {
  const base = LOOKS[opts.look] || LOOKS['warm-film'];
  const o = Object.assign({ exposure: 1.0, bloomRadius: 0.4, bloomThreshold: 1.0 }, base, opts);
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = o.exposure;
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));

  const composer = new EffectComposer(renderer);
  composer.addPass(new RenderPass(scene, camera));
  // threshold 1.0 = only pixels brighter than white glow (things you deliberately boosted)
  const bloom = new UnrealBloomPass(new THREE.Vector2(innerWidth, innerHeight), o.bloom, o.bloomRadius, o.bloomThreshold);
  composer.addPass(bloom);
  composer.addPass(new OutputPass());
  const grade = new ShaderPass(FilmGradeShader);
  const u = grade.uniforms;
  u.uContrast.value = o.contrast; u.uSaturation.value = o.saturation; u.uLift.value = o.lift;
  u.uShadows.value.set(...o.shadows); u.uHighlights.value.set(...o.highlights);
  u.uVignette.value = o.vignette; u.uGrain.value = o.grain; u.uAberration.value = o.aberration;
  if (o.warmth) { u.uHighlights.value.x += o.warmth; u.uShadows.value.z += o.warmth; }   // legacy option
  composer.addPass(grade);

  function setSize() {
    camera.aspect = innerWidth / innerHeight; camera.updateProjectionMatrix();
    renderer.setSize(innerWidth, innerHeight); composer.setSize(innerWidth, innerHeight);
  }
  addEventListener('resize', setSize);
  setSize();
  return { composer, bloom, grade, setSize, render(t = 0) { u.uTime.value = t; composer.render(); } };
}

// ---------- Camera director: AUTO-FRAMES the subject ----------
// subject: Object3D | array of Object3D | { center:[x,y,z], radius:r }
// SHOT = { az, el, zoom, push, orbit, fov, aim, roll, shake, cut }
//   az    horizontal angle ° around subject (0 = front/+Z, 90 = +X side, 180 = back)
//   el    height angle ° (0 eye level, 8-15 classic, 40+ top-down, negative = low hero angle)
//   zoom  1 fits the subject; 0.4 close-up; 2-3 wide establishing
//   push  dolly-in during the shot (negative = pull out / reveal)    orbit  ° of drift during the shot
//   aim   look offset in subject radii, e.g. [0.3, 0.5, 0] for a head
//   roll  dutch angle ° (5-12 = unease/tension)    shake  handheld amount (0.02 subtle … 0.1 chaos)
//   cut   true = hard cut into this shot (action/thriller); otherwise a smooth blend
function createDirector(camera, subject, shots, { hold = 7, blend = 2.5, controls = null, idleResume = 8 } = {}) {
  const box = new THREE.Box3(), sph = new THREE.Sphere(), center = new THREE.Vector3();
  const measure = () => {
    if (subject.radius !== undefined && !subject.isObject3D) { sph.center.set(...subject.center); sph.radius = subject.radius; }
    else { box.makeEmpty(); [].concat(subject).forEach(o => box.expandByObject(o)); box.getBoundingSphere(sph); }
    center.copy(sph.center);
  };
  measure();
  const ease = x => x * x * (3 - 2 * x);
  const pos = new THREE.Vector3(), look = new THREE.Vector3(), p2 = new THREE.Vector3(), l2 = new THREE.Vector3();
  let userUntil = -1, active = true, last = 0;
  if (controls) {
    controls.enabled = true; controls.autoRotate = false;
    controls.addEventListener('start', () => { active = false; });
    controls.addEventListener('end', () => { userUntil = last + idleResume; });
  }
  const get = i => Object.assign({ az: 0, el: 10, zoom: 1, push: 0.12, orbit: 6, fov: 32, aim: [0, 0, 0], roll: 0, shake: 0, cut: false }, shots[i % shots.length]);
  function sample(s, k, outP, outL) {
    const e = ease(k), r = sph.radius;
    const dist = (r / Math.sin(THREE.MathUtils.degToRad(s.fov) / 2)) * s.zoom * (1 - s.push * e);
    const az = THREE.MathUtils.degToRad(s.az + s.orbit * (e - 0.5)), el = THREE.MathUtils.degToRad(s.el);
    outL.set(center.x + s.aim[0] * r, center.y + s.aim[1] * r, center.z + s.aim[2] * r);
    outP.set(outL.x + Math.sin(az) * Math.cos(el) * dist, outL.y + Math.sin(el) * dist, outL.z + Math.cos(az) * Math.cos(el) * dist);
  }
  return {
    remeasure: measure,
    update(t) {
      last = t;
      if (!active) { if (userUntil > 0 && t > userUntil) { active = true; userUntil = -1; } else return; }
      const i = Math.floor(t / hold), k = (t % hold) / hold, s = get(i), n = get(i + 1);
      sample(s, k, pos, look);
      let fov = s.fov, roll = s.roll, shake = s.shake;
      const into = (t % hold) - (hold - blend);
      if (into > 0 && shots.length > 1 && !n.cut) {
        const b = ease(into / blend);
        sample(n, 0, p2, l2);
        pos.lerp(p2, b); look.lerp(l2, b);
        fov += (n.fov - fov) * b; roll += (n.roll - roll) * b; shake += (n.shake - shake) * b;
      }
      if (shake) {
        const r = sph.radius * shake;
        pos.x += (Math.sin(t * 1.7) + Math.sin(t * 3.1) * 0.5) * r; pos.y += (Math.sin(t * 2.3) + Math.sin(t * 4.7) * 0.4) * r * 0.7;
        look.x += Math.sin(t * 1.3) * r * 0.3;
      }
      camera.position.copy(pos); camera.fov = fov; camera.updateProjectionMatrix(); camera.lookAt(look);
      if (roll) camera.rotateZ(THREE.MathUtils.degToRad(roll));
      if (controls) controls.target.copy(look);
    },
  };
}

// ---------- Atmosphere particles ----------
function softDot(size = 64) {
  const c = document.createElement('canvas'); c.width = c.height = size;
  const g = c.getContext('2d'), r = size / 2;
  const grd = g.createRadialGradient(r, r, 0, r, r, r);
  grd.addColorStop(0, 'rgba(255,255,255,1)'); grd.addColorStop(0.3, 'rgba(255,255,255,0.5)'); grd.addColorStop(1, 'rgba(255,255,255,0)');
  g.fillStyle = grd; g.fillRect(0, 0, size, size);
  const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; return t;
}
// type: 'dust' (floating motes) | 'embers' (rise, flicker) | 'snow' (fall, sway) | 'rain' (fast streaks)
//       'fireflies' (wander, blink) | 'bokeh' (big soft out-of-focus dots near camera)
function addParticles(scene, type = 'dust', { count, area = [40, 12, 40], center = [0, 4, 0], color, size, opacity } = {}) {
  const D = {
    dust:      { count: 700,  color: 0xffe8c8, size: 0.06, opacity: 0.55, vel: [0, 0.02, 0] },
    embers:    { count: 400,  color: 0xff8a3c, size: 0.09, opacity: 0.9,  vel: [0.1, 0.9, 0] },
    snow:      { count: 1500, color: 0xffffff, size: 0.09, opacity: 0.85, vel: [0.05, -0.8, 0] },
    rain:      { count: 1800, color: 0xaac4dd, size: 0.05, opacity: 0.5,  vel: [-1.5, -18, 0] },
    fireflies: { count: 120,  color: 0xc8ff7a, size: 0.16, opacity: 1.0,  vel: [0, 0, 0] },
    bokeh:     { count: 40,   color: 0xffd9a0, size: 0.9,  opacity: 0.18, vel: [0.02, 0.01, 0] },
  }[type] || {};
  const N = count ?? D.count, col = new THREE.Color(color ?? D.color);
  if (type === 'fireflies' || type === 'embers') col.multiplyScalar(2.5);   // these should glow
  const pos = new Float32Array(N * 3), seed = new Float32Array(N);
  const rnd = a => center[a] + (Math.random() - 0.5) * area[a];
  for (let i = 0; i < N; i++) { pos[i * 3] = rnd(0); pos[i * 3 + 1] = rnd(1); pos[i * 3 + 2] = rnd(2); seed[i] = Math.random() * 100; }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(pos, 3));
  let obj;
  if (type === 'rain') {
    const seg = new Float32Array(N * 6); g.setAttribute('position', new THREE.BufferAttribute(seg, 3));
    obj = new THREE.LineSegments(g, new THREE.LineBasicMaterial({ color: col, transparent: true, opacity: opacity ?? D.opacity, depthWrite: false }));
  } else {
    obj = new THREE.Points(g, new THREE.PointsMaterial({ size: size ?? D.size, map: softDot(), color: col, transparent: true,
      opacity: opacity ?? D.opacity, depthWrite: false, blending: THREE.AdditiveBlending }));
  }
  scene.add(obj);
  const lo = [0, 1, 2].map(a => center[a] - area[a] / 2), hi = [0, 1, 2].map(a => center[a] + area[a] / 2);
  const wrap = (v, a) => (v < lo[a] ? hi[a] : v > hi[a] ? lo[a] : v);
  const out = obj.geometry.attributes.position;
  obj.update = (t, dt = 1 / 60) => {
    for (let i = 0; i < N; i++) {
      const s = seed[i];
      let x = pos[i * 3] + (D.vel[0] + (type === 'snow' ? Math.sin(t + s) * 0.3 : 0)) * dt;
      let y = pos[i * 3 + 1] + D.vel[1] * dt * (type === 'embers' ? 0.5 + (s % 1) : 1);
      let z = pos[i * 3 + 2] + D.vel[2] * dt;
      if (type === 'fireflies' || type === 'dust') { x += Math.sin(t * 0.3 + s) * 0.004; y += Math.cos(t * 0.4 + s * 1.3) * 0.004; z += Math.sin(t * 0.25 + s * 0.7) * 0.004; }
      pos[i * 3] = wrap(x, 0); pos[i * 3 + 1] = wrap(y, 1); pos[i * 3 + 2] = wrap(z, 2);
      if (type === 'rain') {
        out.array.set([pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2], pos[i * 3] - D.vel[0] * 0.03, pos[i * 3 + 1] - D.vel[1] * 0.03, pos[i * 3 + 2]], i * 6);
      }
    }
    if (type === 'fireflies' || type === 'embers') obj.material.opacity = (opacity ?? D.opacity) * (0.7 + 0.3 * Math.sin(t * 3));
    out.needsUpdate = true;
  };
  return obj;
}
function addDust(scene, opts = {}) { const p = addParticles(scene, 'dust', opts); p.userData.update = t => p.update(t); return p; } // legacy

function addStudioEnv(renderer, scene, intensity = 0.5) {
  const pmrem = new THREE.PMREMGenerator(renderer);
  scene.environment = pmrem.fromScene(new RoomEnvironment(), 0.04).texture;
  scene.environmentIntensity = intensity;
  return scene.environment;
}
// =================================== END CINEMA KIT ===================================
