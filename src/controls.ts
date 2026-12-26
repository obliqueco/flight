export const bindings = {
  morePower: ["ShiftLeft", "ShiftRight"],
  lessPower: ["ControlLeft", "ControlRight"],
  pitchForward: ["KeyW", "ArrowUp"],
  pitchBack: ["KeyS", "ArrowDown"],
  steerLeft: ["KeyA"],
  steerRight: ["KeyD"],
  rollLeft: ["KeyQ", "ArrowLeft"],
  rollRight: ["KeyE", "ArrowRight"],
  fine: ["KeyZ"],
  brakes: ["KeyX"],
  gear: ["KeyL"],
  flaps: ["KeyF"],
  airBrake: ["KeyB"],
  cannon: ["Digit5"],
  lock: ["KeyN"],
  nextSection: ["KeyY"],
  fire: ["Enter"],
  missileCamera: ["KeyI"],
  camera: ["KeyC"],
  telemetry: ["KeyV"],
  interface: ["KeyU"],
  sound: ["KeyM"],
  settings: ["KeyG"],
  pause: ["Space", "KeyP", "Escape"],
  help: ["KeyH"],
  carrier: ["Digit1"],
  southFinal: ["Digit2"],
  northFinal: ["Digit3"],
  dogfight: ["Digit4"],
  runway: ["KeyR"],
  final: ["KeyT"],
  coast: ["KeyO"],
  low: ["KeyJ"],
  cruise: ["KeyK"],
} as const;

export type Action = keyof typeof bindings;
export type Start = Extract<
  Action,
  | "carrier"
  | "southFinal"
  | "northFinal"
  | "dogfight"
  | "runway"
  | "final"
  | "coast"
  | "low"
  | "cruise"
>;

const actions = new Map<string, Action>();
for (const action of Object.keys(bindings) as Action[]) {
  for (const code of bindings[action]) actions.set(code, action);
}

export function label(action: Action) {
  const code = bindings[action][0];
  if (code === "ShiftLeft") return "Shift";
  if (code === "ControlLeft") return "Ctrl";
  return code.replace(/^(Key|Digit)/, "");
}

const flightKeys = new Set<Action>([
  "morePower",
  "lessPower",
  "pitchForward",
  "pitchBack",
  "steerLeft",
  "steerRight",
  "rollLeft",
  "rollRight",
  "fine",
  "brakes",
  "gear",
  "flaps",
  "airBrake",
  "cannon",
  "lock",
  "nextSection",
  "fire",
  "missileCamera",
]);

export function actionFor(event: KeyboardEvent) {
  if (event.isComposing || event.metaKey || event.altKey) return;
  const action = actions.get(event.code);
  if (action && (!event.ctrlKey || flightKeys.has(action))) return action;
}

export function pressed(keys: ReadonlySet<string>, action: Action) {
  for (const code of bindings[action]) {
    if (keys.has(code)) return true;
  }
  return false;
}

export function readAxes(
  keys: ReadonlySet<string>,
  invertPitch: boolean,
  precisionScale: number,
  axes: Float32Array,
) {
  const scale = pressed(keys, "fine") ? precisionScale : 1;
  const axis = (positive: Action, negative: Action) =>
    Number(pressed(keys, positive)) - Number(pressed(keys, negative));
  axes[0] = axis("pitchBack", "pitchForward") * (invertPitch ? -scale : scale);
  axes[1] = axis("rollRight", "rollLeft") * scale;
  axes[2] = axis("steerRight", "steerLeft") * scale;
  axes[3] = axis("morePower", "lessPower");
  axes[4] = Number(pressed(keys, "brakes"));
}
