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
  slot: number | null;
  position: Point;
  start: number;
  firing: boolean;
  clearance: number;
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

export function playerJet(
  frame: Float32Array,
  floor: Fighter["floor"],
): Fighter {
  return {
    slot: null,
    position: [0, 0, 0],
    heading: frame[7],
    pitch: frame[8],
    bank: frame[9],
    start: 0,
    firing: false,
    clearance: Math.min(3, -floor(0, 0)),
    floor,
  };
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

export function orbit(
  camera: Camera,
  dx: number,
  dy: number,
  look = false,
  subject?: Point,
) {
  const anchor = subject && project(camera, subject);
  const forward = basis(camera).forward;
  camera.heading += dx * 150;
  camera.pitch = clamp(camera.pitch - dy * 150, -89.9, 89.9);
  if (look) return;
  let pivot: Point;
  if (subject && anchor && anchor.depth > 0) {
    camera.distance = anchor.depth;
    pivot = shift(camera, subject, anchor.depth, -anchor.x, -anchor.y);
  } else {
    pivot = offset(camera.eye, forward, camera.distance);
  }
  camera.eye = offset(pivot, basis(camera).forward, -camera.distance);
}

export const defaultSpeed = 12;

export function adjustSpeed(speed: number, wheelPixels: number) {
  return clamp(speed * 2 ** (-wheelPixels / 200), 0.5, 2000);
}

export function fly(
  camera: Camera,
  keys: ReadonlySet<string>,
  dt: number,
  speed = defaultSpeed,
) {
  const axis = (a: string, b: string) => +keys.has(a) - +keys.has(b);
  const x = axis("KeyD", "KeyA");
  const y = axis("KeyE", "KeyQ");
  const z = axis("KeyW", "KeyS");
  if (!x && !y && !z) return false;
  const fast = keys.has("ShiftLeft") || keys.has("ShiftRight");
  const { forward, right } = basis(camera);
  const direction = offset(offset(offset(origin, right, x), up, y), forward, z);
  const length = Math.hypot(...direction);
  if (length < 1e-6) return false;
  const step = dt * speed * (fast ? 2 : 1);
  camera.eye = offset(camera.eye, direction, step / length);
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

export function pickJet(
  camera: Camera,
  jets: Fighter[],
  time: number,
  x: number,
  y: number,
  padding: number,
) {
  let nearest = Infinity;
  let index = -1;
  const span = 2 * Math.tan((camera.fov * rad) / 2);
  for (const [i, jet] of jets.entries()) {
    const at = position(jet, time);
    const { depth } = project(camera, at);
    if (depth <= 0 || depth >= nearest) continue;
    const { forward, right, vertical } = basis(jet);
    const near = (from: Point, to: Point, radius: number) => {
      const a = project(camera, from);
      const b = project(camera, to);
      if (a.depth <= 0 || b.depth <= 0) return false;
      const dx = b.x - a.x,
        dy = b.y - a.y;
      const t = clamp(
        ((x - a.x) * dx + (y - a.y) * dy) / Math.max(1e-9, dx * dx + dy * dy),
        0,
        1,
      );
      return (
        Math.hypot(x - a.x - t * dx, y - a.y - t * dy) <=
        padding + radius / (depth * span)
      );
    };
    const cockpit = offset(at, forward, 5);
    const wing = offset(at, forward, -2.3);
    const tail = offset(at, forward, -6.5);
    const fin = offset(offset(at, forward, -5.3), vertical, 3.2);
    if (
      near(offset(at, forward, 9.5), cockpit, 1) ||
      near(cockpit, tail, 1.6) ||
      near(offset(wing, right, -6.6), offset(wing, right, 6.6), 1.4) ||
      near(offset(tail, right, -4), offset(tail, right, 4), 1) ||
      [-1, 1].some((side) =>
        near(
          offset(wing, right, side * 1.5),
          offset(fin, right, side * 2.6),
          1,
        ),
      )
    ) {
      index = i;
      nearest = depth;
    }
  }
  return index;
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
    clearance: 3,
  };
}

function turn(jet: Fighter, time: number) {
  const seconds = jet.slot === null ? 0 : (time - jet.start) / 1000;
  const lateral = 9.81 * Math.tan(clamp(jet.bank, -80, 80) * rad);
  return { seconds, angle: (lateral * seconds) / 65 };
}

export function position(jet: Fighter, time: number) {
  const { seconds, angle } = turn(jet, time);
  const halfway = { ...jet, heading: jet.heading + angle / (2 * rad) };
  const chord = angle === 0 ? 1 : (2 * Math.sin(angle / 2)) / angle;
  const forward = basis(halfway).forward;
  forward[0] *= chord;
  forward[2] *= chord;
  const point = offset(jet.position, forward, seconds * 65);
  point[1] = Math.max(point[1], jet.floor(point[0], point[2]) + jet.clearance);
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

function rotation(jet: Fighter, time: number) {
  return [
    jet.heading * rad + turn(jet, time).angle,
    jet.pitch * rad,
    jet.bank * rad,
  ];
}

export function photoActors(
  jets: Fighter[],
  time: number,
  firing: boolean,
  anchor = origin,
) {
  return Float32Array.of(
    time / 1000,
    +firing,
    ...jets.flatMap((jet) => [
      ...offset(position(jet, time), anchor, -1),
      ...rotation(jet, time),
      +jet.firing,
    ]),
  );
}

export function photoScene([player, ...fighters]: Fighter[], time: number) {
  const anchor = position(player, time);
  return Float32Array.of(
    ...anchor,
    ...rotation(player, time),
    ...photoActors(fighters, time, player.firing, anchor),
  );
}
