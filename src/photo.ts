type Point = [number, number, number];

interface Angles {
  heading: number;
  pitch: number;
  bank: number;
}

export interface Camera extends Angles {
  eye: Point;
  distance: number;
  fov: number;
}

export interface Fighter extends Angles {
  slot: number;
  position: Point;
  start: number;
  firing: boolean;
  floor: (x: number, z: number) => number;
}

export const looks = {
  Original: [0, 100, 100, 0, 100, 13, 0],
  Cinema: [-0.2, 118, 85, 8, 135, 36, 10],
  Arctic: [0.1, 108, 75, -35, 115, 25, 0],
  Amber: [0.2, 110, 122, 42, 155, 30, 5],
  Mono: [0.1, 125, 0, 0, 80, 40, 20],
};

export const adjustments = [
  ["Exposure", -3, 3, 0.1, " EV"],
  ["Contrast", 50, 160, 1, "%"],
  ["Saturation", 0, 200, 1, "%"],
  ["Warmth", -100, 100, 1, ""],
  ["Bloom", 0, 300, 1, "%"],
  ["Vignette", 0, 100, 1, "%"],
  ["Grain", 0, 100, 1, "%"],
] as const;

export function photoSize(width: number, height: number) {
  const scale = Math.min(
    4096 / Math.max(width, height),
    Math.sqrt((3840 * 2160) / (width * height)),
  );
  return {
    width: Math.max(1, Math.round(width * scale)),
    height: Math.max(1, Math.round(height * scale)),
  };
}

const rad = Math.PI / 180;
const origin: Point = [0, 0, 0];
const up: Point = [0, 1, 0];
export const clamp = (x: number, min: number, max: number) =>
  Math.max(min, Math.min(max, x));

function offset(a: Point, b: Point, scale: number): Point {
  return [a[0] + b[0] * scale, a[1] + b[1] * scale, a[2] + b[2] * scale];
}

function dot(a: Point, b: Point) {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

function basis({ heading, pitch, bank }: Angles) {
  const s = Math.sin(heading * rad),
    c = Math.cos(heading * rad);
  const y = Math.sin(pitch * rad),
    z = Math.cos(pitch * rad);
  const roll = Math.sin(bank * rad),
    level = Math.cos(bank * rad);
  const forward: Point = [s * z, y, -c * z];
  const right: Point = [
    c * level + s * y * roll,
    -z * roll,
    s * level - c * y * roll,
  ];
  const vertical: Point = [
    c * roll - s * y * level,
    z * level,
    s * roll + c * y * level,
  ];
  return { forward, right, vertical };
}

export function flightCamera(frame: Float32Array): Camera {
  const [x, y, z, heading, pitch, bank, fov] = frame;
  const eye: Point = [x, y, z];
  const distance = -dot(eye, basis({ heading, pitch, bank }).forward);
  return { eye, heading, pitch, bank, fov, distance: clamp(distance, 10, 350) };
}

export function frameSubject(
  subject: Point,
  course: number,
  aspect: number,
): Camera {
  const angles = { heading: course + 128, pitch: -6, bank: 0 };
  const distance = 36 * Math.max(1, 1.45 / aspect);
  return {
    ...angles,
    eye: offset(subject, basis(angles).forward, -distance),
    distance,
    fov: 34,
  };
}

export function orbit(camera: Camera, dx: number, dy: number, look = false) {
  const radius = look ? 0 : camera.distance;
  const pivot = offset(camera.eye, basis(camera).forward, radius);
  camera.heading += dx * 150;
  camera.pitch = clamp(camera.pitch - dy * 150, -89.9, 89.9);
  camera.eye = offset(pivot, basis(camera).forward, -radius);
}

export function fly(camera: Camera, keys: ReadonlySet<string>, dt: number) {
  const axis = (a: string, b: string) => +keys.has(a) - +keys.has(b);
  const x = axis("KeyD", "KeyA");
  const y = axis("KeyE", "KeyQ");
  const z = axis("KeyW", "KeyS");
  if (!x && !y && !z) return false;
  const fast = keys.has("ShiftLeft") || keys.has("ShiftRight");
  const step = (dt * (fast ? 80 : 12)) / Math.hypot(x, y, z);
  const { forward, right } = basis(camera);
  camera.eye = offset(
    offset(offset(camera.eye, right, x * step), up, y * step),
    forward,
    z * step,
  );
  return true;
}

export function shift(
  camera: Camera,
  point: Point,
  depth: number,
  dx: number,
  dy: number,
) {
  const { right, vertical } = basis(camera);
  const span = 2 * depth * Math.tan((camera.fov * rad) / 2);
  return offset(offset(point, right, dx * span), vertical, -dy * span);
}

export function project(camera: Camera, point: Point) {
  const { forward, right, vertical } = basis(camera);
  const ray = offset(point, camera.eye, -1);
  const depth = dot(ray, forward);
  const span = 2 * depth * Math.tan((camera.fov * rad) / 2);
  return { x: dot(ray, right) / span, y: -dot(ray, vertical) / span, depth };
}

const formation = [
  [0.22, -0.235, 56, -25],
  [-0.135, -0.28, 76, 28],
  [0.235, 0.21, 64, 42],
  [-0.12, 0.25, 68, -34],
];
export const maxFighters = formation.length;

export function spawn(
  camera: Camera,
  jets: Fighter[],
  aspect: number,
  course: number,
  time: number,
  floor: Fighter["floor"],
): Fighter {
  const slot = formation.findIndex(
    (_, i) => !jets.some((jet) => jet.slot === i),
  );
  const [x, y, range, bank] = formation[slot];
  const depth =
    (range * Math.max(1, 1.45 / aspect) * Math.tan(17 * rad)) /
    Math.tan((camera.fov * rad) / 2);
  const center = offset(camera.eye, basis(camera).forward, depth);
  return {
    slot,
    floor,
    position: shift(camera, center, depth, x * aspect, y),
    heading: Math.round(course),
    pitch: 0,
    bank,
    start: time,
    firing: false,
  };
}

export function position(jet: Fighter | undefined, time: number) {
  if (!jet) return origin;
  const point = offset(
    jet.position,
    basis(jet).forward,
    (time - jet.start) * 0.065,
  );
  point[1] = Math.max(point[1], jet.floor(point[0], point[2]) + 3);
  return point;
}

export function place(jet: Fighter, point: Point, time: number) {
  jet.position = point;
  jet.start = time;
}

export function setDepth(
  camera: Camera,
  jet: Fighter,
  time: number,
  depth: number,
) {
  const point = position(jet, time);
  const scale = depth / Math.max(0.1, project(camera, point).depth);
  place(jet, offset(camera.eye, offset(point, camera.eye, -1), scale), time);
}

export function photoLens(camera: Camera) {
  const { forward, right, vertical } = basis(camera);
  return Float32Array.of(
    ...camera.eye,
    ...forward,
    ...right,
    ...vertical,
    Math.tan((camera.fov * rad) / 2),
  );
}

export function photoActors(jets: Fighter[], time: number, firing: boolean) {
  return Float32Array.of(
    time / 1000,
    +firing,
    ...jets.flatMap((jet) => [
      ...position(jet, time),
      jet.heading * rad,
      jet.pitch * rad,
      jet.bank * rad,
      +jet.firing,
    ]),
  );
}
