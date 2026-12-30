import { Gusts, windAt, type Wind } from "./weather.ts";
import { applySetup, configureModel, restore } from "./jetSetup.ts";
import {
  Dynamics,
  FixedStep,
  loadModule,
  type ModelFS,
} from "@strata/engine";

// JSBSim owns the equations of motion. These settings describe the keyboard
// and simulation clock. The F-16 XML maps 50% lever to full dry thrust.
export const flightConfig = {
  leakKgPerSecond: 8,
  // Velocity toward north/east in m/s. Wind at 20 ft sets low-level
  // Dryden intensity. JSBSim severity 3 selects light turbulence aloft.
  weather: { north: -4, east: 9, wind20: 8, severity: 3 },
  // Live weather reaches the jet gradually after a start. Wind is weaker near
  // the surface, and gusts last longer the slower the jet crosses them.
  // These gusts replace JSBSim's own turbulence, which is fixed at the start.
  air: { easeSeconds: 4, surface: 0.5, depth: 300, gustMetres: 120, lift: 1.2 },
  wingLoss: [0, 0.08, 0.22, 0.47, 1],
  enginePower: [1, 0.78, 0.42, 0],
  hz: 120,
  pauseAfterSeconds: 2,
  stickTravelSeconds: 0.1,
  stickReleaseSeconds: 0.075,
  centerSensitivity: 0.55,
  mouseSensitivity: 0.4,
  keyLead: { turn: 0.245, pitch: 0.2 },
  bankGain: {
    gentle: 3,
    full: 19,
    start: 0.085,
    end: 0.26,
    release: 1.15,
    engage: 0.14,
  },
  // Large pitch errors ask for a pull of base + slope * error, in stick units.
  // Asking for more overruns the tail actuator, and the nose then swings.
  pitchDemand: { gain: 8, base: 0.4, slope: 1.5 },
  // Air pressure in Pa above which steering eases off. The faster the air, the
  // harder the surfaces bite, and full demands would tumble the jet.
  firmAir: { roll: 40000, yaw: 100000 },
  // Thrust eases toward this lever setting over this range of air pressure. It
  // holds the jet below about 800 kt near sea level, where control runs out.
  overspeed: { from: 80000, to: 90000, throttle: 0.4 },
  precisionScale: 0.32,
  pitch: 1,
  roll: 0.65,
  rudder: 0.65,
  throttlePerSecond: 0.4,
  ratedThrustLbf: 29000,
  speedLimitKts: 0,
};

interface Module {
  HEAPF64: Float64Array;
  _telemetry(): number;
  _reset(
    dt: number,
    wind20: number,
    severity: number,
    north: number,
    east: number,
    altitudeFt: number,
    speedKts: number,
    headingDeg: number,
    fieldMetres: number,
    gearDown: number,
    pathDeg: number,
  ): number;
  _step(
    pitch: number,
    roll: number,
    yaw: number,
    throttle: number,
    flap: number,
    brake: number,
    gear: number,
    north: number,
    east: number,
    up: number,
    ground: number,
    wheelBrake: number,
    deckG: number,
    holdback: number,
    turnLift: number,
    leftLoss: number,
    rightLoss: number,
    leftPower: number,
    rightPower: number,
    faults: number,
    leakedKg: number,
  ): number;
}

interface World {
  ridgeWind?(east: number, north: number): number;
  groundHeight?(): number;
  caughtWire?(): number;
  damage?(): number;
  integrity?(): number;
  setAim?(heading: number, pitch: number): void;
  track(
    dt: number,
    east: number,
    north: number,
    altitude: number,
    pose: Float32Array,
  ): boolean;
}

const dt = 1 / flightConfig.hz;
const kNPerLbf = 0.004448221615;
const knotsPerMps = 3600 / 1852;
const wheelRadii = [0.306, 0.418, 0.418];
const calm = { north: 0, east: 0, wind20: 0, severity: 0 };

const clamp = (x: number, min: number, max: number) =>
  Math.max(min, Math.min(max, x));
const wrap = (angle: number) => Math.atan2(Math.sin(angle), Math.cos(angle));
// Approximate a spring-centred stick. Taps pass through the gentler part
// of the force curve, while a held key can still reach full deflection.
function pilotInput(value: number, target: number) {
  const c = flightConfig;
  const returning = value * target <= 0 || Math.abs(value) > Math.abs(target);
  const step = dt / (returning ? c.stickReleaseSeconds : c.stickTravelSeconds);
  return value + clamp(target - value, -step, step);
}

function response(x: number) {
  const gain = flightConfig.centerSensitivity;
  return x * (gain + (1 - gain) * x * x);
}

function nudge(axis: number, offset: number, limit: number, rate: number) {
  return axis * dt * rate * clamp(1 - (Math.sign(axis) * offset) / limit, 0, 1);
}

export class Flight {
  private dynamics: Dynamics<Module>;
  private clock = new FixedStep(flightConfig.hz);
  private stick = [0, 0, 0];
  private rollRate = 0;
  private pitchRate = 0;
  private headingRate = 0;
  private steering?: {
    heading: number;
    pitch: number;
    course: number;
    authority: number;
    yawTrim: number;
    turnLift: number;
  };
  aim?: Float32Array;
  health = 100;
  leftWing = 0;
  rightWing = 0;
  leftEngine = 0;
  faults = 0;
  fuelKg = 0;
  rightEngine = 0;
  leftThrust = 0;
  rightThrust = 0;
  get engineDamage() {
    return Math.max(this.leftEngine, this.rightEngine);
  }
  set engineDamage(stage: number) {
    this.leftEngine = this.rightEngine = stage;
  }
  east = 0;
  north = 0;
  altitude = 0;
  heading = 0;
  pitch = 0;
  bank = 0;
  knots = 0;
  peakSpeed = 0;
  speedTrend = 0;
  throttle = 0;
  thrust = 0;
  alpha = 0;
  beta = 0;
  load = 0;
  crashed = false;

  climb = 0;
  windNorth = 0;
  windEast = 0;
  windUp = 0;
  lift = 0;
  drag = 0;
  pose = new Float32Array(22);
  // Radians, in the same order as the bridge and shader uniforms.
  surfaces = new Float32Array(6);
  flapCommand = -1;
  brake = false;
  gearDown = false;
  onGround = false;
  wheelBrake = false;
  brakePressure = 0;
  deck?: "ready" | "launch" | "arrest" | "secured";
  wire = 0;
  private launchTime = 0;
  private runout = 0;
  private field: number | undefined;
  pressure = 0;
  coreRpm = 0;
  ignition: "normal" | "flameout" | "relighting" = "normal";
  private weather: typeof flightConfig.weather;
  /** Live weather. Without it, the wind stays as it was at the start. */
  sky?: Wind;
  private wind = { north: 0, east: 0, gust: 0 };
  private gusts = new Gusts();

  constructor(module: Module, weather = flightConfig.weather) {
    this.weather = weather;
    this.dynamics = new Dynamics(module, 43);
    this.reset();
  }

  get fraction() {
    return this.crashed ? 1 : this.clock.fraction;
  }

  get gearPosition() {
    return this.pose[13];
  }

  get groundSpeed() {
    return Math.hypot(this.east, this.north) * knotsPerMps;
  }

  get worldSpeed() {
    return Math.hypot(this.east, this.north, this.climb) * knotsPerMps;
  }

  get enginePower() {
    return clamp(this.thrust / flightConfig.ratedThrustLbf, 0, 1);
  }

  get thrustKN() {
    return this.thrust * kNPerLbf;
  }

  telemetry() {
    const data = this.dynamics.telemetry(23);
    const triple = (offset: number, scale: number) =>
      Array.from(data.subarray(offset, offset + 3), (v) => v * scale);
    const degrees = 180 / Math.PI;
    const [flap, left, tail, rudder, brake, leading] = this.surfaces;
    return {
      knots: this.knots,
      mach: data[0],
      load: this.load,
      alpha: this.alpha * degrees,
      beta: this.beta * degrees,
      commandPct: triple(2, 100),
      rateDegS: triple(5, degrees),
      momentKNm: triple(8, kNPerLbf * 0.3048),
      cgMetres: triple(11, 0.0254),
      forces: [this.lift, this.drag, this.thrust].map((lbf, i) => ({
        kN: lbf * kNPerLbf,
        body: triple(14 + i * 3, kNPerLbf),
      })),
      surfaces: {
        left: left * degrees,
        right: data[1] * degrees,
        tail: tail * degrees,
        rudder: rudder * degrees,
        leading: leading * degrees,
        flap: flap * degrees,
        brake: brake * degrees,
      },
    };
  }

  private read(data: Float64Array) {
    [
      this.east,
      this.north,
      this.altitude,
      this.heading,
      this.pitch,
      this.bank,
      this.knots,
      this.throttle,
      this.thrust,
      this.alpha,
      this.beta,
      this.load,
      this.climb,
      this.windNorth,
      this.windEast,
      this.windUp,
      this.lift,
      this.drag,
    ] = data;
    this.peakSpeed = Math.max(this.peakSpeed, this.worldSpeed);
    this.pose.set(data.subarray(3, 6));
    this.pose[3] = this.climb;
    this.pose[4] = (this.knots * 1852) / 3600;
    this.surfaces.set(data.subarray(18, 24));
    this.pressure = data[24];
    this.coreRpm = data[25];
    this.leftThrust = data[40];
    this.rightThrust = data[41];
    this.fuelKg = data[42];
    this.pose.set(data.subarray(26, 29), 5);
    this.pose[8] = this.thrust * kNPerLbf * 1000;
    this.pose[9] = this.lift * kNPerLbf * 1000;
    this.pose[10] = this.coreRpm / 100;
    const combustion = clamp(
      this.thrust / (flightConfig.ratedThrustLbf * 0.3),
      0,
      1,
    );
    this.pose[11] = data[29] * clamp(2 * this.throttle - 1, 0, 1) * combustion;
    this.pose[12] = this.windUp;
    this.pose[13] = data[30];
    this.pose.set(data.subarray(31, 34), 14);
    this.pose[17] = data[37];
    this.onGround = data[38] !== 0;
    this.ignition =
      data[39] === 1 ? "flameout" : data[39] === 2 ? "relighting" : "normal";
    for (let j = 0; j < 3; j++) {
      const roll = (data[34 + j] * dt) / wheelRadii[j];
      this.pose[18 + j] = (this.pose[18 + j] - roll) % (2 * Math.PI);
    }
  }

  reset(cruise = false) {
    this.startAt(cruise ? 36000 : 800, cruise ? 520 : 408);
  }

  startRunway(elevation: number, approach = false) {
    this.startAt(
      (elevation + (approach ? 55 : 2.6)) / 0.3048,
      approach ? 175 : 0,
      0,
      elevation,
    );
  }

  startCarrier(elevation: number, approach = false) {
    this.startRunway(elevation, approach);
    if (!approach) this.deck = "ready";
  }

  startAt(
    altitudeFt: number,
    speedKts: number,
    headingDeg = 0,
    field?: number,
  ) {
    this.field = field;
    this.deck = undefined;
    this.launchTime = this.wire = 0;
    const sky = this.sky && windAt(this.sky, altitudeFt * 0.3048);
    const weather =
      field !== undefined
        ? calm
        : sky
          ? { ...calm, north: sky.north, east: sky.east }
          : this.weather;
    this.wind = { north: weather.north, east: weather.east, gust: 0 };
    this.gusts.reset();
    this.clock.reset();
    this.stick.fill(0);
    this.rollRate = this.pitchRate = this.headingRate = 0;
    this.steering = undefined;
    this.aim = undefined;
    this.health = 100;
    this.leftWing = this.rightWing = this.engineDamage = 0;
    this.faults = 0;
    this.crashed = false;
    this.peakSpeed = 0;
    this.speedTrend = 0;
    this.flapCommand = -1;
    this.brake = false;
    this.gearDown = field !== undefined;
    this.wheelBrake = speedKts === 0;
    this.brakePressure = Number(this.wheelBrake);
    this.pose.fill(0, 18);
    this.read(
      this.dynamics.reset(
        dt,
        weather.wind20,
        weather.severity,
        weather.north,
        weather.east,
        altitudeFt,
        speedKts,
        headingDeg,
        field ?? 0,
        Number(this.gearDown),
        this.gearDown && speedKts > 0 ? -2.5 : 0,
      ),
    );
  }

  private breathe(ground: number) {
    const { easeSeconds, surface, depth, gustMetres, lift } = flightConfig.air;
    const { wind } = this;
    if (!this.sky) return [wind.north, wind.east, 0];
    const sky = windAt(this.sky, this.altitude);
    const height = clamp((this.altitude - ground) / depth, 0, 1);
    const strength = surface + (1 - surface) * height;
    const ease = dt / easeSeconds;
    wind.north += (sky.north * strength - wind.north) * ease;
    wind.east += (sky.east * strength - wind.east) * ease;
    wind.gust += (sky.gust * strength - wind.gust) * ease;
    const speed = Math.max(40, this.knots / knotsPerMps);
    const [u, v, w] = this.gusts.step(dt, gustMetres / speed);
    return [
      wind.north + u * wind.gust,
      wind.east + v * wind.gust,
      w * wind.gust * lift * height,
    ];
  }

  private steer(axes: Float32Array, world: World) {
    if (!this.aim || this.onGround || this.deck) {
      this.steering = undefined;
      return axes;
    }
    const aim = this.aim;
    if (axes[0] || axes[2]) {
      // Give the pilot immediate authority over each requested axis, even
      // when the mouse sight is far away on the opposite side of the jet.
      const lead = flightConfig.keyLead;
      let offset = wrap(aim[0] - this.heading);
      if (axes[2] && (offset * axes[2] < 0 || Math.abs(offset) > lead.turn)) {
        offset = offset * axes[2] < 0 ? 0 : Math.sign(axes[2]) * lead.turn;
        aim[0] = wrap(this.heading + offset);
        if (this.steering)
          this.steering.heading = this.steering.course = this.heading;
      }
      const elevation = aim[1] - this.pitch;
      if (
        axes[0] &&
        (elevation * axes[0] < 0 || Math.abs(elevation) > lead.pitch)
      ) {
        aim[1] =
          this.pitch +
          (elevation * axes[0] < 0 ? 0 : Math.sign(axes[0]) * lead.pitch);
        if (this.steering) this.steering.pitch = this.pitch;
      }
      const rate = Math.min(1.15, 0.4 + Math.abs(offset) * 15);
      aim[0] = wrap(aim[0] + nudge(axes[2], offset, lead.turn, rate));
      aim[1] = clamp(
        aim[1] + nudge(axes[0], aim[1] - this.pitch, lead.pitch, 0.4),
        -1.5,
        1.5,
      );
      world.setAim?.(aim[0], aim[1]);
    }
    const target = (this.steering ??= {
      heading: this.heading,
      pitch: this.pitch,
      course: this.heading,
      authority: 0,
      yawTrim: 0,
      turnLift: 0,
    });
    const sweep = wrap(aim[0] - target.course);
    const urgency = clamp((Math.abs(sweep) - 0.02) / 0.1, 0, 1);
    target.heading +=
      wrap(aim[0] - target.heading) * (dt / (0.09 - 0.05 * urgency));
    target.pitch += (aim[1] - target.pitch) * (dt / 0.09);
    target.course += sweep * (dt / (0.21 - 0.155 * urgency));
    const level = Math.cos(this.pitch);
    const horizontal = clamp(
      wrap(target.heading - this.heading) * level,
      -0.32,
      0.32,
    );
    const vertical = target.pitch - this.pitch;
    const wind = this.wind;
    const course = Math.atan2(this.east - wind.east, this.north - wind.north);
    const turn = clamp(
      wrap(target.course - this.heading - 0.8 * wrap(course - this.heading)) *
        level,
      -0.4,
      0.4,
    );
    const { gentle, full, start, end } = flightConfig.bankGain;
    const demand = Math.max(
      Math.abs(axes[2]) * Math.min(1, Math.abs(turn) / start),
      clamp((Math.abs(turn) - start) / (end - start), 0, 1),
    );
    const { engage, release } = flightConfig.bankGain;
    target.authority +=
      ((demand - target.authority) * dt) /
      (demand > target.authority ? engage : release);
    const authority = target.authority;
    const bankGain = gentle + (full - gentle) * authority;
    const desiredBank = clamp(
      Math.atan2(
        bankGain * turn,
        Math.max(1 - 0.7 * authority, 1 + 13 * vertical),
      ),
      -1.47,
      1.47,
    );
    const up = Math.cos(this.bank);
    const right = Math.sin(this.bank);
    const pull = vertical * up + horizontal * right;
    const slip = horizontal * up - vertical * right;
    const pitchRate = this.pitchRate * up + this.headingRate * right;
    const yawRate = this.headingRate * up - this.pitchRate * right;
    const rudder = clamp(slip * 8 - yawRate * 0.65, -0.35, 0.35);
    const fast = clamp((this.pressure - 50000) / 20000, 0, 1);
    const { firmAir } = flightConfig;
    const rollEase = Math.min(1, firmAir.roll / this.pressure);
    const yawEase = Math.min(1, firmAir.yaw / this.pressure);
    const damper = yawEase * (4.5 * yawRate - 18 * this.beta);
    target.yawTrim += (damper - target.yawTrim) * (dt / 0.4);
    const fastRudder = clamp(slip * 8, -0.09, 0.09) + damper - target.yawTrim;
    const hardTurn = clamp((Math.abs(turn) - 0.025) / 0.15, 0, 1);
    const lift = this.gearDown
      ? 0
      : 0.735 *
        clamp((horizontal * right - 0.023) / 0.095, 0, 1) *
        Math.abs(right) ** 3 *
        clamp((this.knots - 180) / 120, 0, 1) *
        Math.min(1, 24200 / this.pressure) ** 1.5 *
        (1 -
          Math.max(
            flightConfig.wingLoss[this.leftWing],
            flightConfig.wingLoss[this.rightWing],
          ));
    target.turnLift += (lift - target.turnLift) * (dt / 0.095);
    const { gain, base, slope } = flightConfig.pitchDemand;
    const error = Math.abs(pull);
    // Banked turns settle on their own and need the full pull.
    const eased = Math.min(gain * error, base + slope * error);
    const effort =
      Math.sign(pull) * (eased + (gain * error - eased) * Math.abs(right));
    return [
      clamp(effort - pitchRate * 0.35 + (1 - up) * 0.19, -0.93, 1),
      axes[1] ||
        clamp(
          rollEase *
            (wrap(desiredBank - this.bank) * (1.9 + hardTurn * 0.6) -
              this.rollRate * (0.23 + hardTurn * 0.1)),
          -rollEase,
          rollEase,
        ),
      clamp(rudder + (fastRudder - rudder) * fast, -0.35, 0.35),
    ];
  }

  advance(seconds: number, axes: Float32Array, world: World) {
    const c = flightConfig;
    if (this.crashed) return 0;
    const steps = this.clock.advance(seconds);
    let completed = 0;
    while (completed < steps && !this.crashed) {
      completed++;
      this.health = world.integrity?.() ?? 100;
      const damage = world.damage?.() ?? 0;
      this.leftWing = damage & 255;
      this.rightWing = (damage >> 8) & 255;
      this.faults = damage >>> 24;
      const engines = (damage >>> 16) & 255;
      this.leftEngine = engines < 4 ? engines : (engines >> 2) & 3;
      this.rightEngine = engines < 4 ? engines : (engines >> 4) & 3;
      const commands = this.steer(axes, world);
      for (let i = 0; i < 3; i++)
        this.stick[i] = pilotInput(this.stick[i], commands[i]);
      const [p, r, y] = this.stick;
      const roll =
        this.steering && !axes[1] && !this.gearDown
          ? c.roll + 0.17 * Math.abs(r) ** 3
          : c.roll;
      const { knots, windEast, windNorth, windUp, groundSpeed } = this;
      const ground = world.groundHeight?.() ?? this.field ?? 0;
      const [north, east, up] = this.breathe(ground);
      let throttle = clamp(
        this.throttle + dt * axes[3] * c.throttlePerSecond,
        0,
        1,
      );
      let pitch = response(p) * c.pitch;
      let deckG = 0;
      const { from, to } = c.overspeed;
      const overspeed = c.speedLimitKts
        ? clamp((this.knots / c.speedLimitKts - 0.95) * 20, 0, 1)
        : clamp((this.pressure - from) / (to - from), 0, 1);
      if (this.deck && !ground && this.deck !== "launch") this.deck = undefined;
      if (this.deck === "ready" && throttle >= 0.95 && !axes[4])
        this.deck = "launch";
      if (this.deck === "launch") {
        this.launchTime += dt;
        if (this.onGround && this.launchTime < 2.1 && this.groundSpeed < 185)
          deckG = 3.6;
        if (!p && this.groundSpeed > 125)
          pitch = clamp(6 * (0.17 - this.pitch), 0, 1);
        if (this.launchTime > 3.6) this.deck = undefined;
      } else if (this.deck === "arrest") {
        throttle = 0;
        this.runout += this.north * dt;
        const lead = this.runout / Math.hypot(11.12, this.runout);
        deckG = -Math.min(3.5 * lead, this.groundSpeed * 0.22);
        if (this.groundSpeed < 0.5) this.deck = "secured";
      } else if (this.deck === "secured" && throttle > 0) {
        this.deck = undefined;
      }
      if (this.onGround) this.gearDown = true;
      this.wheelBrake =
        this.deck === "ready" ||
        this.deck === "arrest" ||
        !!axes[4] ||
        (this.onGround && throttle === 0 && this.groundSpeed < 0.5);
      const pressure = this.wheelBrake && this.pose[14] > 0 ? 1 : 0;
      this.brakePressure += clamp(
        pressure - this.brakePressure,
        -8 * dt,
        2 * dt,
      );
      const oldBank = this.bank;
      const oldPitch = this.pitch;
      const oldHeading = this.heading;
      this.read(
        this.dynamics.step(
          pitch,
          response(r) * roll,
          this.deck === "ready" || this.deck === "launch"
            ? 0
            : response(y) * c.rudder,
          Math.min(
            throttle,
            1 - (c.speedLimitKts ? 1 : 1 - c.overspeed.throttle) * overspeed,
          ),
          this.flapCommand,
          Number(this.brake),
          Number(this.gearDown),
          north,
          east,
          up + (world.ridgeWind?.(east, north) ?? 0),
          ground,
          this.brakePressure,
          deckG,
          Number(this.deck === "ready"),
          this.steering?.turnLift ?? 0,
          c.wingLoss[this.leftWing],
          c.wingLoss[this.rightWing],
          c.enginePower[this.leftEngine],
          c.enginePower[this.rightEngine],
          this.faults,
          this.faults & 4 ? dt * c.leakKgPerSecond : 0,
        ),
      );
      this.rollRate = wrap(this.bank - oldBank) / dt;
      this.pitchRate = (this.pitch - oldPitch) / dt;
      this.headingRate =
        (wrap(this.heading - oldHeading) * Math.cos(this.pitch)) / dt;
      const knotsAtPreviousWind =
        Math.hypot(
          this.east - windEast,
          this.north - windNorth,
          this.climb - windUp,
        ) * knotsPerMps;
      const acceleration =
        (this.onGround
          ? this.groundSpeed - groundSpeed
          : knotsAtPreviousWind - knots) / dt;
      this.speedTrend += (acceleration - this.speedTrend) * (dt / 0.25);
      this.pose[21] =
        this.deck === "arrest" || this.deck === "secured"
          ? this.wire
          : this.deck === "launch"
            ? 5
            : 0;
      this.crashed = world.track(
        dt,
        this.east,
        this.north,
        this.altitude,
        this.pose,
      );
      if (!this.crashed && this.onGround && !this.deck) {
        this.wire = world.caughtWire?.() ?? 0;
        if (this.wire) {
          this.runout = 0;
          this.deck = "arrest";
        }
      }
    }
    return completed;
  }
}

export async function loadFlight(values?: Record<string, number>) {
  const module = await loadModule<Module & ModelFS>("./jsbsim/fdm.mjs");
  const setup = values ?? restore();
  if (setup) await configureModel(module, setup);
  const flight = new Flight(module);
  if (setup) applySetup(setup, flightConfig);
  return flight;
}
