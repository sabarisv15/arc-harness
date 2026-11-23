# Adapter: React Three Fiber (React / Next.js / Vite) (tested: fiber 8, postprocessing 6, three r170)

Kit: `assets/snippets/cinema-r3f.jsx`. It contains makePalette + `<Cinema>`, `<Director>`, `<Particles>`.
Copy it into the project (e.g. `src/cinema/cinema-r3f.jsx`). Install:
`npm i three @react-three/fiber @react-three/postprocessing postprocessing`.
React 19 / Next 15 → fiber 9 + @react-three/postprocessing 3. React 18 → fiber 8 + postprocessing 2.

```jsx
import { makePalette, Cinema, Director, Particles } from './cinema/cinema-r3f.jsx';
const P = makePalette({ hue: 215, scheme: 'complementary', light: 'dusk', vivid: 0.55 });   // from the brief
const SHOTS = [ /* camera language from the playbook §6 */ ];

function Scene() {
  const hero = useRef();
  return (<>
    <color attach="background" args={[P.bg.hex]} />
    <fog attach="fog" args={[P.bg.hex, 6, 30]} />            {/* same color as background */}
    <hemisphereLight args={[P.fill.hex, P.ground.hex, 0.4]} />
    <directionalLight position={[-5, 6, -4]} intensity={1.2} color={P.rim.hex} />
    <group ref={hero}>{/* the subject */}</group>
    <Director subject={hero} shots={SHOTS} hold={6} />
    <Particles type="snow" area={[16, 8, 16]} center={[0, 4, 0]} />
    <Cinema look="storybook" />                                 {/* last child */}
  </>);
}
// <Canvas gl={{ antialias: false }}><Scene /></Canvas>   (the composer does the anti-aliasing)
```

Notes:
- Focal glows: `<meshBasicMaterial color={new THREE.Color(0xff6a1a).multiplyScalar(2.5)} toneMapped={false} />`.
  Only colors above 1.0 bloom.
- Next.js App Router: the canvas component needs `'use client'` and `dynamic(() => import(...), { ssr: false })`.
- Animate the signature beat in `useFrame(({ clock }) => …smoothstep(clock.elapsedTime, 4, 6)…)`.
- Title/letterbox: use the HTML overlay classes (cinema-overlay.html style block) as normal DOM above the Canvas.
- Put the BRIEF as a `/* BRIEF … */` comment at the top of the scene component file.
