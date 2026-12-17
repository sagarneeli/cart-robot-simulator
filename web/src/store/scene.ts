import * as THREE from "three";

export type View = "behind" | "above" | "cart";
export type Theme = "light" | "dark";
export interface Layers {
  scan: boolean;
  tracking: boolean;
  path: boolean;
}
export interface Rect {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}
export interface StoreData {
  width: number;
  depth: number;
  shelves: Rect[];
  checkouts: Rect[];
  /** Where a shopper stands to pick a product, its department color, product id and aisle number. */
  slots: { x: number; y: number; color: string; product: string; aisle: number }[];
  /** Hair, top, trousers, shoes as RGB, then height. */
  shopper: ArrayLike<number>;
}
/** One simulator step, as read from the engine. See Sim.view() for the layout of `view`. */
export interface Frame {
  view: Float32Array;
  people: Float32Array;
  scan: Float32Array;
  path: Float32Array;
}
export interface Scene {
  draw(frame: Frame, alpha: number, dt: number): void;
  look(view: View): void;
  layers(layers: Layers): void;
  theme(theme: Theme): void;
  /** Starts the opening camera move from above the store down behind the shopper. */
  glide(): void;
  skipGlide(): void;
  /** Which way "up" on the keyboard walks, as a floor angle. */
  forward(): number;
  /** Pins at the spots on a shopping list, and the route between them drawn on the floor. */
  shopping(marks: { x: number; y: number }[], route: [number, number][]): void;
  readonly frames: number;
  dispose(): void;
}

// Matches crates/sense/src/types.rs.
const RAYS = 180;
const SCAN_ANGLE = (4 * Math.PI) / 3;
const SCAN_RANGE = 8;
const MOUNT = 0.4;
const CART_LENGTH = 0.9;
const CART_WIDTH = 0.7;
const SHELF_HEIGHT = 1.75;
const LEVELS = [0.14, 0.55, 0.96, 1.37];
const MAX_PEOPLE = 64;

/** Colors kept for what the cart senses and plans. */
const SENSE = { scan: 0x1aa6a3, lock: 0xe2a11b, path: 0x2f5bd3, stop: 0xd0583e };

const LOOK: Record<Theme, { sky: number; ground: number; sun: number; hemi: number; night: number; strip: number; background: number; floor: number; shelf: number; board: number }> = {
  light: { sky: 0xf4f5f6, ground: 0xc9c5bd, sun: 2.6, hemi: 1.15, night: 0, strip: 0, background: 0xe6e2da, floor: 0xddd7cc, shelf: 0xf1eee8, board: 0xc9a77a },
  dark: { sky: 0x6e6860, ground: 0x1f1d1b, sun: 0, hemi: 0.32, night: 1.25, strip: 1, background: 0x12161c, floor: 0x8f8a82, shelf: 0xb9b6b0, board: 0x8a7458 },
};

/** Like a scale-model figure: clothes keep their hue but give up most of their color, so only the cart's senses are saturated. */
const MODEL_GREY = new THREE.Color(0xb9b3a8);
function mute(c: THREE.Color) {
  return c.lerp(MODEL_GREY, 0.62);
}

const easeOutExpo = (t: number) => (t >= 1 ? 1 : 1 - 2 ** (-10 * t));
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
function lerpAngle(a: number, b: number, t: number) {
  const d = Math.atan2(Math.sin(b - a), Math.cos(b - a));
  return a + d * t;
}

/** A small seeded generator so every visit builds the same shelves. */
function random(seed: number) {
  let s = seed >>> 0 || 1;
  return () => {
    s ^= s << 13;
    s ^= s >>> 17;
    s ^= s << 5;
    return (s >>> 0) / 4294967296;
  };
}

export function createScene(canvas: HTMLCanvasElement, store: StoreData, options: { reducedMotion: boolean }): Scene {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, powerPreference: "high-performance" });
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.toneMapping = THREE.NeutralToneMapping;
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  let pixelRatio = Math.min(window.devicePixelRatio, 2);
  renderer.setPixelRatio(pixelRatio);

  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(42, 1, 0.1, 120);
  const W = store.width;
  const D = store.depth;
  // The simulator's floor (x, y) is Three's (x, z), centred on the origin.
  const at = (x: number, y: number, h = 0) => new THREE.Vector3(x - W / 2, h, y - D / 2);

  // ---- Light: a skylight sun by day, cool ceiling strips after closing.
  const hemi = new THREE.HemisphereLight(LOOK.light.sky, LOOK.light.ground, LOOK.light.hemi);
  scene.add(hemi);
  const sun = new THREE.DirectionalLight(0xfffaf1, LOOK.light.sun);
  sun.position.set(-9, 20, 7);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  const reach = Math.max(W, D) * 0.62;
  Object.assign(sun.shadow.camera, { left: -reach, right: reach, top: reach, bottom: -reach, near: 1, far: 60 });
  sun.shadow.bias = -0.0005;
  sun.shadow.normalBias = 0.03;
  sun.shadow.radius = 4;
  scene.add(sun);
  const night = new THREE.DirectionalLight(0xf2ebe0, 0);
  night.position.set(2, 22, -3);
  night.castShadow = true;
  night.shadow.mapSize.set(1024, 1024);
  Object.assign(night.shadow.camera, { left: -reach, right: reach, top: reach, bottom: -reach, near: 1, far: 60 });
  night.shadow.bias = -0.0005;
  scene.add(night);
  scene.background = new THREE.Color(LOOK.light.background);
  scene.fog = new THREE.Fog(LOOK.light.background, 38, 90);

  const disposables: { dispose(): void }[] = [];
  const keep = <T extends { dispose(): void }>(x: T) => (disposables.push(x), x);

  // ---- The model's plinth and floor.
  const floorTexture = keep(new THREE.CanvasTexture(paintFloor(W, D)));
  floorTexture.colorSpace = THREE.SRGBColorSpace;
  floorTexture.anisotropy = 4;
  const floorMaterial = keep(new THREE.MeshStandardMaterial({ map: floorTexture, color: LOOK.light.floor, roughness: 0.92 }));
  const floor = new THREE.Mesh(keep(new THREE.PlaneGeometry(W, D)), floorMaterial);
  floor.rotation.x = -Math.PI / 2;
  floor.receiveShadow = true;
  scene.add(floor);
  const plinthMaterial = keep(new THREE.MeshStandardMaterial({ color: 0x8c8478, roughness: 0.8 }));
  const plinth = new THREE.Mesh(keep(new THREE.BoxGeometry(W + 0.5, 0.6, D + 0.5)), plinthMaterial);
  plinth.position.y = -0.302;
  plinth.receiveShadow = true;
  scene.add(plinth);
  // Low walls, so the store reads as a room without hiding the view from above.
  const wallMaterial = keep(new THREE.MeshStandardMaterial({ color: 0xe9e5dd, roughness: 0.9 }));
  const box = keep(new THREE.BoxGeometry(1, 1, 1));
  for (const [x, y, w, d] of [
    [W / 2, -0.06, W + 0.24, 0.12],
    [-0.06, D / 2, 0.12, D],
    [W + 0.06, D / 2, 0.12, D],
  ]) {
    const wall = new THREE.Mesh(box, wallMaterial);
    wall.scale.set(w, 0.9, d);
    wall.position.copy(at(x, y, 0.45));
    wall.castShadow = wall.receiveShadow = true;
    scene.add(wall);
  }

  // ---- Shelves, boards, products and shelf-edge tags, each one draw call.
  const shelfMaterial = keep(new THREE.MeshStandardMaterial({ color: LOOK.light.shelf, roughness: 0.75 }));
  const boardMaterial = keep(new THREE.MeshStandardMaterial({ color: LOOK.light.board, roughness: 0.7 }));
  const productMaterial = keep(new THREE.MeshStandardMaterial({ roughness: 0.8 }));
  const tagMaterial = keep(new THREE.MeshStandardMaterial({ color: 0xfbfaf6, roughness: 0.5, emissive: 0xffffff, emissiveIntensity: 0 }));
  const counterTopMaterial = keep(new THREE.MeshStandardMaterial({ color: 0x2b3034, roughness: 0.5 }));
  const units = new THREE.InstancedMesh(box, shelfMaterial, store.shelves.length + store.checkouts.length);
  const boards = new THREE.InstancedMesh(box, boardMaterial, store.shelves.length * LEVELS.length);
  const counterTops = new THREE.InstancedMesh(box, counterTopMaterial, Math.max(1, store.checkouts.length));
  const m = new THREE.Matrix4();
  const q = new THREE.Quaternion();
  const s = new THREE.Vector3();
  const place = (mesh: THREE.InstancedMesh, i: number, x: number, y: number, h: number, w: number, tall: number, d: number) => {
    mesh.setMatrixAt(i, m.compose(at(x, y, h), q.identity(), s.set(w, tall, d)));
  };
  store.shelves.forEach((r, i) => {
    const [cx, cy, w, d] = [(r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2, r.x1 - r.x0, r.y1 - r.y0];
    // A thin upright down the middle; boards and products stand out from it.
    place(units, i, cx, cy, SHELF_HEIGHT / 2, w < d ? w * 0.3 : w, SHELF_HEIGHT, w < d ? d : d * 0.3);
    LEVELS.forEach((h, k) => place(boards, i * LEVELS.length + k, cx, cy, h - 0.015, w + 0.02, 0.03, d + 0.02));
  });
  store.checkouts.forEach((r, i) => {
    const [cx, cy, w, d] = [(r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2, r.x1 - r.x0, r.y1 - r.y0];
    place(units, store.shelves.length + i, cx, cy, 0.42, w, 0.84, d);
    place(counterTops, i, cx, cy, 0.855, w * 0.98, 0.03, d * 0.7);
  });
  for (const mesh of [units, boards, counterTops]) {
    mesh.castShadow = mesh.receiveShadow = true;
    scene.add(mesh);
  }

  const goods = fillShelves(store);
  const products = new THREE.InstancedMesh(box, productMaterial, Math.max(1, goods.blocks.length));
  goods.blocks.forEach((b, i) => {
    products.setMatrixAt(i, m.compose(at(b.x, b.y, b.h + b.tall / 2), q.identity(), s.set(b.w, b.tall, b.d)));
    products.setColorAt(i, b.color);
  });
  products.castShadow = products.receiveShadow = true;
  scene.add(products);
  const tags = new THREE.InstancedMesh(box, tagMaterial, Math.max(1, goods.tags.length));
  goods.tags.forEach((t, i) => tags.setMatrixAt(i, m.compose(at(t.x, t.y, t.h), q.identity(), s.set(t.w, 0.035, t.d))));
  scene.add(tags);

  // Ceiling strip lights: dark by day, glowing after closing.
  const stripMaterial = keep(new THREE.MeshBasicMaterial({ color: 0xdfe8ff, transparent: true, opacity: 0 }));
  const strips = new THREE.InstancedMesh(box, stripMaterial, goods.aisles.length);
  goods.aisles.forEach((a, i) => place(strips, i, a.x, a.y, 2.9, a.w, 0.03, a.d));
  scene.add(strips);

  // ---- People: legs, torso, head and hair as instances. Index 0 is the shopper.
  const skin = [0xf1c7a5, 0xd9a07a, 0xae7350, 0x7d4c32, 0x5a3825].map((c) => new THREE.Color(c));
  const personMaterial = keep(new THREE.MeshStandardMaterial({ roughness: 0.85 }));
  const legGeometry = keep(new THREE.CapsuleGeometry(0.075, 0.5, 4, 8));
  const torsoGeometry = keep(new THREE.CapsuleGeometry(0.19, 0.36, 4, 12));
  const headGeometry = keep(new THREE.SphereGeometry(0.115, 16, 12));
  const hairGeometry = keep(new THREE.SphereGeometry(0.122, 16, 8, 0, Math.PI * 2, 0, Math.PI * 0.55));
  const legs = new THREE.InstancedMesh(legGeometry, personMaterial, (MAX_PEOPLE + 1) * 2);
  const torsos = new THREE.InstancedMesh(torsoGeometry, personMaterial, MAX_PEOPLE + 1);
  const heads = new THREE.InstancedMesh(headGeometry, personMaterial, MAX_PEOPLE + 1);
  const hairs = new THREE.InstancedMesh(hairGeometry, personMaterial, MAX_PEOPLE + 1);
  for (const mesh of [legs, torsos, heads, hairs]) {
    mesh.castShadow = true;
    mesh.frustumCulled = false;
    mesh.count = 0;
    scene.add(mesh);
  }
  const stride = new Float32Array(MAX_PEOPLE + 1);
  const color = new THREE.Color();
  const e = new THREE.Euler();
  function drawPerson(i: number, x: number, y: number, heading: number, speed: number, looks: ArrayLike<number>, o: number, dt: number) {
    const height = looks[o + 12] || 1.72;
    const k = height / 1.72;
    stride[i] += speed * dt * 7;
    const swing = Math.sin(stride[i]) * Math.min(1, speed * 1.4) * 0.45;
    const facing = -heading;
    const side = [Math.sin(heading), -Math.cos(heading)];
    for (const [n, sign] of [[0, 1], [1, -1]] as const) {
      const lx = x + side[0] * 0.09 * sign;
      const ly = y + side[1] * 0.09 * sign;
      e.set(0, facing, swing * sign, "YXZ");
      legs.setMatrixAt(i * 2 + n, m.compose(at(lx, ly, 0.4 * k), q.setFromEuler(e), s.set(k, k, k)));
      legs.setColorAt(i * 2 + n, mute(color.setRGB(looks[o + 6], looks[o + 7], looks[o + 8], THREE.SRGBColorSpace)));
    }
    e.set(0, facing, 0, "YXZ");
    q.setFromEuler(e);
    const bob = Math.abs(Math.cos(stride[i])) * 0.02 * Math.min(1, speed);
    torsos.setMatrixAt(i, m.compose(at(x, y, 1.08 * k + bob), q, s.set(k * 0.9, k, k * 1.15)));
    torsos.setColorAt(i, mute(color.setRGB(looks[o + 3], looks[o + 4], looks[o + 5], THREE.SRGBColorSpace)));
    heads.setMatrixAt(i, m.compose(at(x, y, 1.55 * k + bob), q, s.set(k, k, k)));
    heads.setColorAt(i, skin[(Math.floor(looks[o + 12] * 997) + i) % skin.length]);
    hairs.setMatrixAt(i, m.compose(at(x, y, 1.565 * k + bob), q, s.set(k, k, k)));
    hairs.setColorAt(i, mute(color.setRGB(looks[o], looks[o + 1], looks[o + 2], THREE.SRGBColorSpace)));
  }

  // ---- The cart.
  const cart = buildCart(keep);
  scene.add(cart.group);

  // ---- What the cart senses and plans.
  const scanGeometry = keep(new THREE.BufferGeometry());
  const scanPositions = new Float32Array(RAYS * 2 * 3);
  const scanColors = new Float32Array(RAYS * 2 * 4);
  scanGeometry.setAttribute("position", new THREE.BufferAttribute(scanPositions, 3).setUsage(THREE.DynamicDrawUsage));
  scanGeometry.setAttribute("color", new THREE.BufferAttribute(scanColors, 4).setUsage(THREE.DynamicDrawUsage));
  const scanLines = new THREE.LineSegments(scanGeometry, keep(new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, depthWrite: false })));
  scanLines.frustumCulled = false;
  scene.add(scanLines);
  const hitGeometry = keep(new THREE.BufferGeometry());
  const hitPositions = new Float32Array(RAYS * 3);
  hitGeometry.setAttribute("position", new THREE.BufferAttribute(hitPositions, 3).setUsage(THREE.DynamicDrawUsage));
  const hits = new THREE.Points(hitGeometry, keep(new THREE.PointsMaterial({ color: SENSE.scan, size: 5, sizeAttenuation: false, transparent: true, opacity: 0.9 })));
  hits.frustumCulled = false;
  scene.add(hits);

  const lockMaterial = keep(new THREE.LineBasicMaterial({ color: SENSE.lock, transparent: true }));
  const lockBox = new THREE.LineSegments(keep(new THREE.EdgesGeometry(keep(new THREE.BoxGeometry(0.62, 1.9, 0.62)))), lockMaterial);
  scene.add(lockBox);
  const lockRingMaterial = keep(new THREE.MeshBasicMaterial({ color: SENSE.lock, transparent: true, side: THREE.DoubleSide, depthWrite: false }));
  const lockRing = new THREE.Mesh(keep(new THREE.RingGeometry(0.38, 0.46, 48)), lockRingMaterial);
  lockRing.rotation.x = -Math.PI / 2;
  scene.add(lockRing);

  const pathMaterial = keep(new THREE.MeshBasicMaterial({ color: SENSE.path, transparent: true, opacity: 0.92, depthWrite: false, side: THREE.DoubleSide }));
  const pathGeometry = keep(new THREE.BufferGeometry());
  const pathMesh = new THREE.Mesh(pathGeometry, pathMaterial);
  pathMesh.frustumCulled = false;
  scene.add(pathMesh);
  const goalRing = new THREE.Mesh(keep(new THREE.RingGeometry(0.12, 0.17, 32)), pathMaterial);
  goalRing.rotation.x = -Math.PI / 2;
  scene.add(goalRing);
  let pathKey = "";
  let pathReveal = 1;
  let pathVertices = 0;

  // ---- State.
  let prev: Frame | null = null;
  let cur: Frame | null = null;
  let shown: Layers = { scan: true, tracking: true, path: true };
  let view: View = "behind";
  let themeFrom = LOOK.light;
  let themeTo = LOOK.light;
  let themeT = 1;
  let glideT = 1;
  let sweep = 0;
  let frames = 0;
  let shopperYaw = 0;
  let yawReady = false;
  const camPos = new THREE.Vector3(0, 30, D * 0.7);
  const camAim = new THREE.Vector3();
  const wantPos = new THREE.Vector3();
  const wantAim = new THREE.Vector3();
  const glideFromPos = new THREE.Vector3();
  const glideFromAim = new THREE.Vector3();
  const slowFrames: number[] = [];
  let quality = 0;

  const resize = () => {
    const { clientWidth: w, clientHeight: h } = canvas;
    if (!w || !h) return;
    renderer.setSize(w, h, false);
    camera.aspect = w / h;
    camera.fov = w / h < 0.8 ? 58 : 42;
    camera.updateProjectionMatrix();
  };
  const observer = new ResizeObserver(resize);
  observer.observe(canvas);
  resize();

  function overview(pos: THREE.Vector3, aim: THREE.Vector3) {
    const span = Math.max(W, D / camera.aspect);
    pos.set(0, span * 1.05 + 4, D * 0.62);
    aim.set(0, 0, D * 0.04);
  }

  function aimCamera(f: Frame, a: number, dt: number) {
    const p = prev ?? f;
    const sx = lerp(p.view[4], f.view[4], a);
    const sy = lerp(p.view[5], f.view[5], a);
    const cx = lerp(p.view[0], f.view[0], a);
    const cy = lerp(p.view[1], f.view[1], a);
    const ch = lerpAngle(p.view[2], f.view[2], a);
    // Follow the shopper's walking direction slowly, so the view never swings hard.
    const speed = Math.hypot(f.view[4] - p.view[4], f.view[5] - p.view[5]) / 0.02;
    if (!yawReady) {
      shopperYaw = f.view[6];
      yawReady = true;
    }
    if (!options.reducedMotion && speed > 0.25) shopperYaw = lerpAngle(shopperYaw, f.view[6], 1 - Math.exp(-dt * 1.2));
    if (view === "behind") {
      const back = options.reducedMotion ? -Math.PI / 2 : shopperYaw;
      // Frame the shopper and the cart together, looking over the cart.
      const mx = (sx + cx) / 2;
      const my = (sy + cy) / 2;
      const far = camera.aspect < 0.8 ? 8.4 : 6.6;
      wantPos.copy(at(mx - Math.cos(back) * far, my - Math.sin(back) * far, far * 0.78));
      wantAim.copy(at(mx + Math.cos(back) * 1.4, my + Math.sin(back) * 1.4, 0.45));
    } else if (view === "above") {
      overview(wantPos, wantAim);
    } else {
      wantPos.copy(at(cx - Math.cos(ch) * 0.55, cy - Math.sin(ch) * 0.55, 1.25));
      wantAim.copy(at(cx + Math.cos(ch) * 4, cy + Math.sin(ch) * 4, 0.6));
    }
    if (glideT < 1) {
      glideT = Math.min(1, glideT + dt / 2.1);
      const k = easeOutExpo(glideT);
      camPos.lerpVectors(glideFromPos, wantPos, k);
      camAim.lerpVectors(glideFromAim, wantAim, k);
    } else {
      const k = options.reducedMotion ? 1 : 1 - Math.exp(-dt * (view === "cart" ? 10 : 3.2));
      camPos.lerp(wantPos, k);
      camAim.lerp(wantAim, k);
    }
    camera.position.copy(camPos);
    camera.lookAt(camAim);
  }

  function setTheme(t: number) {
    const k = easeOutExpo(t);
    const mix = (key: keyof typeof LOOK.light) => lerp(themeFrom[key] as number, themeTo[key] as number, k);
    const mixColor = (key: keyof typeof LOOK.light, target: THREE.Color) =>
      target.set(themeFrom[key] as number).lerp(new THREE.Color(themeTo[key] as number), k);
    sun.intensity = mix("sun");
    sun.castShadow = sun.intensity > 0.05 && quality < 2;
    hemi.intensity = mix("hemi");
    mixColor("sky", hemi.color);
    mixColor("ground", hemi.groundColor);
    night.intensity = mix("night");
    night.castShadow = night.intensity > 0.05 && quality < 2;
    stripMaterial.opacity = mix("strip");
    tagMaterial.emissiveIntensity = mix("strip") * 0.25;
    mixColor("background", scene.background as THREE.Color);
    (scene.fog as THREE.Fog).color.copy(scene.background as THREE.Color);
    mixColor("floor", floorMaterial.color);
    mixColor("shelf", shelfMaterial.color);
    mixColor("board", boardMaterial.color);
  }

  function drawPath(path: Float32Array) {
    const key = Array.from(path.subarray(0, 8), (v) => v.toFixed(1)).join() + path.length;
    if (key === pathKey) return;
    pathKey = key;
    pathReveal = options.reducedMotion ? 1 : 0;
    const n = path.length / 2;
    const pos: number[] = [];
    for (let i = 0; i + 1 < n; i++) {
      const [x0, y0, x1, y1] = [path[i * 2], path[i * 2 + 1], path[i * 2 + 2], path[i * 2 + 3]];
      const len = Math.hypot(x1 - x0, y1 - y0) || 1;
      const nx = (-(y1 - y0) / len) * 0.045;
      const ny = ((x1 - x0) / len) * 0.045;
      const a0 = at(x0 + nx, y0 + ny, 0.018);
      const b0 = at(x0 - nx, y0 - ny, 0.018);
      const a1 = at(x1 + nx, y1 + ny, 0.018);
      const b1 = at(x1 - nx, y1 - ny, 0.018);
      pos.push(...a0.toArray(), ...b0.toArray(), ...a1.toArray(), ...b0.toArray(), ...b1.toArray(), ...a1.toArray());
    }
    pathGeometry.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    pathVertices = pos.length / 3;
    if (n) goalRing.position.copy(at(path[path.length - 2], path[path.length - 1], 0.02));
    goalRing.visible = n > 0 && shown.path;
  }

  function lowerQuality(dt: number) {
    slowFrames.push(dt);
    if (slowFrames.length < 90) return;
    const mean = slowFrames.reduce((a, b) => a + b, 0) / slowFrames.length;
    slowFrames.length = 0;
    if (mean > 0.021 && quality < 2) {
      quality += 1;
      pixelRatio = quality === 1 ? Math.min(pixelRatio, 1.25) : 1;
      renderer.setPixelRatio(pixelRatio);
      resize();
      setTheme(themeT);
    }
  }

  // ---- The shopping list: a pin with a blank shelf tag at each spot, and a dashed route on the floor.
  const markGroup = new THREE.Group();
  scene.add(markGroup);
  const pinGeometry = keep(new THREE.CylinderGeometry(0.025, 0.025, 1.5, 8));
  const flagGeometry = keep(new THREE.BoxGeometry(0.34, 0.22, 0.03));
  const pinMaterial = keep(new THREE.MeshStandardMaterial({ color: 0x1c2329, roughness: 0.7 }));
  const flagMaterial = keep(new THREE.MeshStandardMaterial({ color: 0xf8f6f1, roughness: 0.85 }));
  const routeMaterial = keep(new THREE.MeshBasicMaterial({ color: 0x5a6168, transparent: true, opacity: 0.85, depthWrite: false, side: THREE.DoubleSide }));
  let routeLine: THREE.Mesh | null = null;
  /** Dashes 8 cm wide laid on the floor along the route. */
  const dashes = (route: [number, number][]) => {
    const pos: number[] = [];
    const [on, off, half] = [0.35, 0.22, 0.04];
    let carry = 0;
    for (let i = 1; i < route.length; i++) {
      const [ax, ay] = route[i - 1];
      const [bx, by] = route[i];
      const len = Math.hypot(bx - ax, by - ay);
      if (len < 1e-6) continue;
      const [ux, uy] = [(bx - ax) / len, (by - ay) / len];
      for (let d = carry; d < len; d += on + off) {
        const e = Math.min(len, d + on);
        const q = [d, e].flatMap((t) => [
          at(ax + ux * t - uy * half, ay + uy * t + ux * half, 0.025),
          at(ax + ux * t + uy * half, ay + uy * t - ux * half, 0.025),
        ]);
        for (const v of [q[0], q[1], q[2], q[1], q[3], q[2]]) pos.push(v.x, v.y, v.z);
        carry = d + on + off - len;
      }
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    return g;
  };

  const sceneApi: Scene = {
    get frames() {
      return frames;
    },
    draw(frame, alpha, dt) {
      if (cur !== frame) {
        if (!cur || cur.view[15] !== frame.view[15]) prev = cur;
        cur = frame;
      }
      const f = cur;
      const p = prev ?? f;
      const a = alpha;
      if (themeT < 1) {
        themeT = Math.min(1, themeT + dt / 0.9);
        setTheme(themeT);
      }
      // People.
      const looks = store.shopper;
      drawPerson(0, lerp(p.view[4], f.view[4], a), lerp(p.view[5], f.view[5], a), lerpAngle(p.view[6], f.view[6], a), Math.hypot(f.view[4] - p.view[4], f.view[5] - p.view[5]) / 0.02, looks, 0, dt);
      const count = Math.min(MAX_PEOPLE, Math.floor(f.people.length / 17));
      const same = p.people.length === f.people.length;
      for (let i = 0; i < count; i++) {
        const o = i * 17;
        const src = same ? p.people : f.people;
        drawPerson(i + 1, lerp(src[o], f.people[o], a), lerp(src[o + 1], f.people[o + 1], a), lerpAngle(src[o + 2], f.people[o + 2], a), f.people[o + 3], f.people, o + 4, dt);
      }
      legs.count = (count + 1) * 2;
      torsos.count = heads.count = hairs.count = count + 1;
      for (const mesh of [legs, torsos, heads, hairs]) {
        mesh.instanceMatrix.needsUpdate = true;
        if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
      }
      // Cart.
      const cx = lerp(p.view[0], f.view[0], a);
      const cy = lerp(p.view[1], f.view[1], a);
      const ch = lerpAngle(p.view[2], f.view[2], a);
      cart.group.position.copy(at(cx, cy));
      cart.group.rotation.y = -ch;
      const status = f.view[7];
      const stopped = f.view[14] > 0.5;
      cart.light.color.setHex(stopped ? SENSE.stop : status === 0 ? SENSE.scan : SENSE.lock);
      for (const w of cart.wheels) w.rotation.z -= (f.view[3] * dt) / 0.075;
      // Scan, from the cart's own estimate of where it is.
      sweep = (sweep + dt * 1.6) % 1;
      scanLines.visible = hits.visible = shown.scan;
      if (shown.scan) {
        const ex = cx + Math.cos(ch) * MOUNT;
        const ey = cy + Math.sin(ch) * MOUNT;
        const o = at(ex, ey, 0.42);
        for (let i = 0; i < RAYS; i++) {
          const ang = ch + ((i + 0.5) / RAYS - 0.5) * SCAN_ANGLE;
          const r = f.scan[i] ?? SCAN_RANGE;
          const end = at(ex + Math.cos(ang) * r, ey + Math.sin(ang) * r, 0.42);
          scanPositions.set([o.x, o.y, o.z, end.x, end.y, end.z], i * 6);
          hitPositions.set(r < SCAN_RANGE - 0.05 ? [end.x, end.y, end.z] : [o.x, -5, o.z], i * 3);
          const d = Math.abs(i / RAYS - (options.reducedMotion ? 0.5 : sweep));
          const glow = options.reducedMotion ? 0.35 : 0.12 + 0.6 * Math.exp(-((Math.min(d, 1 - d) * 9) ** 2));
          const c = new THREE.Color(SENSE.scan);
          scanColors.set([c.r, c.g, c.b, glow * 0.9, c.r, c.g, c.b, glow * 0.25], i * 8);
        }
        scanGeometry.attributes.position.needsUpdate = true;
        scanGeometry.attributes.color.needsUpdate = true;
        hitGeometry.attributes.position.needsUpdate = true;
      }
      // The shopper as the cart believes them to be.
      const conf = Math.max(0, Math.min(1, f.view[10]));
      lockBox.visible = lockRing.visible = shown.tracking && status === 0;
      lockBox.position.copy(at(lerp(p.view[8], f.view[8], a), lerp(p.view[9], f.view[9], a), 0.95));
      lockRing.position.copy(at(lerp(p.view[8], f.view[8], a), lerp(p.view[9], f.view[9], a), 0.02));
      lockMaterial.opacity = 0.35 + conf * 0.65;
      lockRingMaterial.opacity = 0.25 + conf * 0.55;
      // The planned path, drawing itself ahead of the cart.
      pathMesh.visible = shown.path;
      if (shown.path) {
        drawPath(f.path);
        pathReveal = Math.min(1, pathReveal + dt / 0.35);
        pathGeometry.setDrawRange(0, Math.ceil((pathVertices / 6) * easeOutExpo(pathReveal)) * 6);
      }
      aimCamera(f, a, dt);
      if (!options.reducedMotion) lowerQuality(dt);
      renderer.render(scene, camera);
      frames += 1;
    },
    look(v) {
      view = v;
    },
    layers(l) {
      shown = l;
      goalRing.visible = l.path && pathVertices > 0;
    },
    theme(t) {
      themeFrom = { ...themeTo };
      themeTo = LOOK[t];
      themeT = options.reducedMotion || frames === 0 ? 1 : 0;
      if (themeT === 1) {
        themeFrom = themeTo;
        setTheme(1);
      } else {
        // Freeze the current mix as the starting point of the next fade.
        themeFrom = { ...themeFrom };
      }
    },
    glide() {
      if (options.reducedMotion) return;
      overview(glideFromPos, glideFromAim);
      glideFromPos.y += 6;
      camPos.copy(glideFromPos);
      camAim.copy(glideFromAim);
      glideT = 0;
    },
    skipGlide() {
      glideT = 1;
    },
    forward() {
      if (view === "above") return Math.PI / 2 + Math.PI;
      const dx = camAim.x - camPos.x;
      const dz = camAim.z - camPos.z;
      return Math.atan2(dz, dx);
    },
    shopping(marks, route) {
      markGroup.clear();
      for (const m of marks) {
        const pin = new THREE.Mesh(pinGeometry, pinMaterial);
        pin.position.copy(at(m.x, m.y, 0.75));
        const flag = new THREE.Mesh(flagGeometry, flagMaterial);
        flag.position.copy(at(m.x + 0.17, m.y, 1.42));
        markGroup.add(pin, flag);
      }
      if (routeLine) {
        scene.remove(routeLine);
        routeLine.geometry.dispose();
        routeLine = null;
      }
      if (route.length > 1) {
        routeLine = new THREE.Mesh(dashes(route), routeMaterial);
        routeLine.renderOrder = 1;
        scene.add(routeLine);
      }
    },
    dispose() {
      observer.disconnect();
      routeLine?.geometry.dispose();
      for (const d of disposables) d.dispose();
      for (const mesh of [units, boards, counterTops, products, tags, strips, legs, torsos, heads, hairs]) mesh.dispose();
      renderer.dispose();
    },
  };
  return sceneApi;
}

/** Concrete floor with tile joints, aisle lines and an entrance mat, painted once. */
function paintFloor(W: number, D: number) {
  const scale = 48;
  const c = document.createElement("canvas");
  c.width = Math.round(W * scale);
  c.height = Math.round(D * scale);
  const g = c.getContext("2d");
  if (!g) return c;
  g.fillStyle = "#f2efe9";
  g.fillRect(0, 0, c.width, c.height);
  const rand = random(7);
  for (let i = 0; i < 2600; i++) {
    g.fillStyle = `rgba(120, 110, 95, ${rand() * 0.05})`;
    g.fillRect(rand() * c.width, rand() * c.height, 2 + rand() * 10, 2 + rand() * 10);
  }
  g.strokeStyle = "rgba(110, 100, 88, 0.16)";
  g.lineWidth = 1.5;
  for (let x = 0; x <= W; x += 0.6) {
    g.beginPath();
    g.moveTo(x * scale, 0);
    g.lineTo(x * scale, c.height);
    g.stroke();
  }
  for (let y = 0; y <= D; y += 0.6) {
    g.beginPath();
    g.moveTo(0, y * scale);
    g.lineTo(c.width, y * scale);
    g.stroke();
  }
  // The checkout zone, painted like a store's floor marking.
  g.strokeStyle = "rgba(70, 76, 84, 0.35)";
  g.setLineDash([24, 18]);
  g.lineWidth = 4;
  g.strokeRect(0.4 * scale, 0.4 * scale, (W - 0.8) * scale, 4.2 * scale);
  return c;
}

interface Block {
  x: number;
  y: number;
  h: number;
  w: number;
  d: number;
  tall: number;
  color: THREE.Color;
}

/** Fills both long faces of every shelf with products colored by the nearest department. */
function fillShelves(store: StoreData) {
  const rand = random(store.shelves.length * 131 + store.slots.length);
  const blocks: Block[] = [];
  const tags: { x: number; y: number; h: number; w: number; d: number }[] = [];
  const aisles: { x: number; y: number; w: number; d: number }[] = [];
  const nearest = (x: number, y: number) => {
    let best = store.slots[0];
    let bestD = Infinity;
    for (const s of store.slots) {
      const d = (s.x - x) ** 2 + (s.y - y) ** 2;
      if (d < bestD) [best, bestD] = [s, d];
    }
    // Muted, like printed packaging under store light; the cart's senses keep the strong colors.
    return new THREE.Color(best?.color ?? "#999999").offsetHSL(0, -0.36, 0.08);
  };
  for (const r of store.shelves) {
    const along = r.x1 - r.x0 >= r.y1 - r.y0 ? "x" : "y";
    const [a0, a1] = along === "x" ? [r.x0, r.x1] : [r.y0, r.y1];
    const [b0, b1] = along === "x" ? [r.y0, r.y1] : [r.x0, r.x1];
    const depth = Math.min(0.26, (b1 - b0) / 2 - 0.02);
    aisles.push(along === "x" ? { x: (a0 + a1) / 2, y: b1 + 0.9, w: a1 - a0, d: 0.12 } : { x: b1 + 0.9, y: (a0 + a1) / 2, w: 0.12, d: a1 - a0 });
    for (const side of [-1, 1]) {
      const face = side < 0 ? b0 : b1;
      for (const h of LEVELS) {
        let pos = a0 + 0.06;
        const base = nearest(along === "x" ? (a0 + a1) / 2 : face, along === "x" ? face : (a0 + a1) / 2);
        let run: THREE.Color = base;
        let runLeft = 0;
        while (pos < a1 - 0.1) {
          const w = 0.1 + rand() * 0.2;
          if (pos + w > a1 - 0.05) break;
          if (runLeft <= 0) {
            const mid = pos + 0.6;
            run = nearest(along === "x" ? mid : face + side * 0.6, along === "x" ? face + side * 0.6 : mid).clone();
            run.offsetHSL((rand() - 0.5) * 0.05, (rand() - 0.5) * 0.15, (rand() - 0.5) * 0.16);
            runLeft = 0.4 + rand() * 0.9;
          }
          const tall = 0.1 + rand() * 0.24;
          const d = depth * (0.7 + rand() * 0.3);
          const c = face - side * (d / 2 + 0.02);
          const block = along === "x" ? { x: pos + w / 2, y: c, w: w * 0.94, d } : { x: c, y: pos + w / 2, w: d, d: w * 0.94 };
          if (rand() > 0.06) blocks.push({ ...block, h, tall, color: run.clone().offsetHSL(0, 0, (rand() - 0.5) * 0.06) });
          pos += w;
          runLeft -= w;
        }
        // Shelf-edge tags along the board.
        {
          for (let t = a0 + 0.5; t < a1 - 0.3; t += 1.2) {
            tags.push(along === "x" ? { x: t, y: face + side * 0.012, h: h - 0.03, w: 0.11, d: 0.012 } : { x: face + side * 0.012, y: t, h: h - 0.03, w: 0.012, d: 0.11 });
          }
        }
      }
    }
  }
  return { blocks, tags, aisles };
}

/** A shopping cart robot: chassis, wheels, wire basket, handle and a scanner mast at the front. */
function buildCart(keep: <T extends { dispose(): void }>(x: T) => T) {
  const group = new THREE.Group();
  const metal = keep(new THREE.MeshStandardMaterial({ color: 0x2c3238, roughness: 0.45, metalness: 0.3 }));
  const wire = keep(new THREE.LineBasicMaterial({ color: 0x5f6870 }));
  const glass = keep(new THREE.MeshStandardMaterial({ color: 0xb7c0c6, transparent: true, opacity: 0.28, roughness: 0.3, depthWrite: false }));
  const lightMaterial = keep(new THREE.MeshBasicMaterial({ color: SENSE.scan }));
  const chassis = new THREE.Mesh(keep(new THREE.BoxGeometry(CART_LENGTH, 0.1, CART_WIDTH)), metal);
  chassis.position.y = 0.17;
  chassis.castShadow = true;
  group.add(chassis);
  const band = new THREE.Mesh(keep(new THREE.BoxGeometry(CART_LENGTH * 0.92, 0.025, CART_WIDTH + 0.01)), lightMaterial);
  band.position.y = 0.17;
  group.add(band);
  const wheelGeometry = keep(new THREE.CylinderGeometry(0.075, 0.075, 0.05, 16));
  const wheels: THREE.Mesh[] = [];
  for (const [x, z] of [[0.33, 0.28], [0.33, -0.28], [-0.33, 0.28], [-0.33, -0.28]]) {
    const w = new THREE.Mesh(wheelGeometry, metal);
    w.rotation.x = Math.PI / 2;
    w.position.set(x, 0.075, z);
    group.add(w);
    wheels.push(w);
  }
  const basketGeometry = keep(new THREE.BoxGeometry(CART_LENGTH * 0.9, 0.46, CART_WIDTH * 0.86));
  const basket = new THREE.Mesh(basketGeometry, glass);
  basket.position.y = 0.48;
  basket.castShadow = true;
  group.add(basket);
  const mesh = new THREE.LineSegments(keep(basketWires(CART_LENGTH * 0.9, 0.46, CART_WIDTH * 0.86)), wire);
  mesh.position.copy(basket.position);
  group.add(mesh);
  const handle = new THREE.Mesh(keep(new THREE.CylinderGeometry(0.018, 0.018, CART_WIDTH * 0.86, 10)), metal);
  handle.rotation.x = Math.PI / 2;
  handle.position.set(-CART_LENGTH * 0.47, 0.86, 0);
  group.add(handle);
  const mast = new THREE.Mesh(keep(new THREE.CylinderGeometry(0.02, 0.02, 0.24, 8)), metal);
  mast.position.set(MOUNT, 0.3, 0);
  group.add(mast);
  const puck = new THREE.Mesh(keep(new THREE.CylinderGeometry(0.065, 0.065, 0.06, 24)), metal);
  puck.position.set(MOUNT, 0.44, 0);
  group.add(puck);
  const lens = new THREE.Mesh(keep(new THREE.CylinderGeometry(0.067, 0.067, 0.018, 24)), lightMaterial);
  lens.position.set(MOUNT, 0.445, 0);
  group.add(lens);
  return { group, wheels, light: lightMaterial };
}

/** A wire basket: vertical and horizontal wires on the four sides and the floor, every 8 cm. */
function basketWires(l: number, h: number, w: number) {
  const p: number[] = [];
  const line = (a: number[], b: number[]) => p.push(...a, ...b);
  const [x0, x1, y0, y1, z0, z1] = [-l / 2, l / 2, -h / 2, h / 2, -w / 2, w / 2];
  for (let x = x0; x <= x1 + 1e-6; x += l / Math.round(l / 0.08)) {
    line([x, y0, z0], [x, y1, z0]);
    line([x, y0, z1], [x, y1, z1]);
    line([x, y0, z0], [x, y0, z1]);
  }
  for (let z = z0; z <= z1 + 1e-6; z += w / Math.round(w / 0.08)) {
    line([x0, y0, z], [x0, y1, z]);
    line([x1, y0, z], [x1, y1, z]);
  }
  for (let y = y0; y <= y1 + 1e-6; y += h / 4) {
    line([x0, y, z0], [x1, y, z0]);
    line([x0, y, z1], [x1, y, z1]);
    line([x0, y, z0], [x0, y, z1]);
    line([x1, y, z0], [x1, y, z1]);
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(p, 3));
  return g;
}
