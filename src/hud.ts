import type { Flight } from "./flight";

const degrees = 180 / Math.PI;
const feetPerMetre = 1 / 0.3048;
const wrap = (angle: number) => ((angle % 360) + 360) % 360;

export const cardinals = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
export const ballRadius = 74;

function carrierGuide(flight: Flight, fix?: Float32Array) {
  if (!fix?.length || flight.onGround || flight.deck || flight.altitude > 450)
    return;
  const [north, right, ahead, height] = fix;
  const bearing = Math.atan2(-right, ahead);
  if (Math.cos(flight.heading - bearing) < 0.8) return;
  const range = Math.hypot(ahead, right);
  const final = ahead < 1600 && Math.abs(right) < 80;
  const deviation = height - 2.6 - (ahead + 8) * 0.047;
  let cue = `${String(Math.round(wrap(bearing * degrees)) % 360).padStart(3, "0")}°`;
  if (final) {
    if (flight.faults & 8) cue = "Nose gear inoperative";
    else if (!flight.gearDown) cue = "Lower gear";
    else if (Math.abs(right) > 6) cue = right > 0 ? "Fly left" : "Fly right";
    else if (Math.abs(deviation) < 2.5) cue = "On glide";
    else cue = deviation > 0 ? "High" : "Low";
  }
  return {
    site: north ? "North" : "South",
    range:
      range < 926
        ? `${Math.round(range)} m`
        : `${(range / 1852).toFixed(1)} NM`,
    cue,
    final,
  };
}

export function readHud(
  flight: Flight,
  groundMetres: number,
  fix?: Float32Array,
) {
  const groundSpeed = flight.groundSpeed;
  const moving = groundSpeed > 5;
  const heading = wrap(flight.heading * degrees);
  return {
    onGround: flight.onGround,
    deck: flight.deck,
    ignition: flight.ignition,
    leftWing: flight.leftWing,
    rightWing: flight.rightWing,
    engineDamage: flight.engineDamage,
    faults: flight.faults,
    fuelKg: Math.round(flight.fuelKg),
    leftEngine: flight.leftEngine,
    rightEngine: flight.rightEngine,
    coreRpm: flight.coreRpm,
    wire: flight.wire,
    carrier: carrierGuide(flight, fix),
    speed: flight.onGround ? groundSpeed : flight.knots,
    groundSpeed,
    airspeed: flight.knots,
    trend: flight.speedTrend,
    altitude: flight.altitude * feetPerMetre,
    clearance: Math.max(0, flight.altitude - groundMetres) * feetPerMetre,
    climb: flight.climb * 60 * feetPerMetre,
    heading,
    track: moving
      ? wrap(Math.atan2(flight.east, flight.north) * degrees)
      : heading,
    moving,
    pitch: flight.pitch * degrees,
    bank: flight.bank * degrees,
    alpha: flight.alpha * degrees,
    beta: flight.beta * degrees,
    load: flight.load,
    throttle: flight.throttle * 100,
    thrust: flight.thrustKN,
    windFrom: wrap(Math.atan2(-flight.windEast, -flight.windNorth) * degrees),
    windKnots: Math.hypot(flight.windNorth, flight.windEast) * 1.94384,
    flap: flight.surfaces[0] * degrees,
    flapCommand: flight.flapCommand,
    airBrake: flight.surfaces[4] * degrees,
    airBrakeOut: flight.brake,
    gear: flight.gearPosition,
    gearDown: flight.gearDown,
    wheelBrake: flight.onGround && flight.wheelBrake,
  };
}

export type HudState = ReturnType<typeof readHud>;

// Projects a compass bearing and elevation onto the attitude ball. The result
// is in screen units before bank, with the nose direction at the centre.
export function project(
  bearing: number,
  elevation: number,
  heading: number,
  pitch: number,
) {
  const a = (bearing - heading) / degrees;
  const e = elevation / degrees;
  const p = pitch / degrees;
  const ahead = Math.cos(e) * Math.cos(a);
  return {
    x: ballRadius * Math.cos(e) * Math.sin(a),
    y: -ballRadius * (Math.sin(e) * Math.cos(p) - ahead * Math.sin(p)),
    depth: ahead * Math.cos(p) + Math.sin(e) * Math.sin(p),
  };
}

export function ballLine(
  points: readonly (readonly [number, number])[],
  heading: number,
  pitch: number,
) {
  let path = "";
  let drawing = false;
  for (const [bearing, elevation] of points) {
    const { x, y, depth } = project(bearing, elevation, heading, pitch);
    if (depth > 0)
      path += (drawing ? "L" : "M") + x.toFixed(1) + " " + y.toFixed(1);
    drawing = depth > 0;
  }
  return path;
}

export function groundPath(pitch: number) {
  const r = ballRadius;
  const height = Math.abs(r * Math.sin(pitch / degrees)).toFixed(2);
  return `M${-r} 0A${r} ${height} 0 0 ${pitch < 0 ? 1 : 0} ${r} 0A${r} ${r} 0 0 1 ${-r} 0Z`;
}

// Tick values that fall within `span` either side of a tape's current value.
export function ticks(value: number, span: number, step: number) {
  const first = Math.ceil((value - span) / step);
  const last = Math.floor((value + span) / step);
  return Array.from({ length: last - first + 1 }, (_, i) => (first + i) * step);
}
