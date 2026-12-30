import { spatialPath } from "@strata/engine";
import type { Flight } from "./flight";
import { listeningSpace } from "./listening-space.ts";
import type { WeaponState } from "./weapons";
import { aboveStorm, rainAt, windAt, type Sky } from "./weather.ts";

const unit = (value: number) => Math.min(1, Math.max(0, value));

function ambience(speed: number, nose: boolean) {
  const still = 1 - unit(speed / 85);
  return {
    airfield: { gain: (nose ? 0.026 : 0.08) * still, rate: 1 },
    deck: { gain: (nose ? 0.036 : 0.115) * (0.24 + 0.76 * still), rate: 1 },
  };
}

export function blendWrap(samples: Float32Array, start: number, end: number) {
  const fade = Math.min(
    Math.floor(start / 2),
    samples.length - end,
    end - start,
  );
  for (let i = 0; i < fade; i++) {
    const t = 0.5 - 0.5 * Math.cos((Math.PI * i) / fade);
    samples[start + i] = (1 - t) * samples[end + i] + t * samples[start + i];
  }
}

export function flightMix(
  flight: Flight,
  camera: number,
  onDeck = !!flight.deck,
) {
  const nose = camera === 1;
  const jet = nose ? 0.54 : 1.12;
  const intake = nose ? 0.55 : 1.14;
  const gear = nose ? 0.82 : camera === 4 ? 1.24 : 1.12;
  const rpm = unit(flight.coreRpm / 100);
  const spool = unit((flight.coreRpm - 53) / 47);
  const compressor = unit((spool - 0.24) / 0.65);
  const power = flight.enginePower;
  const burn = flight.pose[11] * Math.sqrt(power);
  const density = flight.pose[6] / (287.05 * flight.pose[5]);
  const air =
    Math.min(1.7, Math.sqrt(Math.max(0, flight.pressure) / 26000)) *
    Math.sqrt(unit(density / 1.225));
  const brake = Math.sin(flight.surfaces[4]);
  const flap = Math.sin(flight.surfaces[0]);
  const buffet = unit(
    0.85 * brake +
      0.36 * flight.gearPosition +
      0.6 * flap +
      unit((Math.abs(flight.alpha) - 0.16) / 0.22) +
      0.1 * Math.max(0, Math.abs(flight.load - 1) - 1) +
      2 * Math.abs(flight.beta),
  );

  const front = flight.pose[14];
  const mains = flight.pose[15] + flight.pose[16];
  const speed = flight.onGround ? flight.groundSpeed : 0;
  const moving = unit((speed - 0.35) / 4);
  const fast = unit(speed / 170);
  const roll = moving * Math.sqrt(unit((mains + 0.5 * front) / 0.2));
  const rollingGain = gear * roll * (flight.deck === "arrest" ? 0.7 : 1);
  const transition = unit((speed - 8) / 50);
  const lateral = Math.abs(
    flight.east * Math.cos(flight.heading) -
      flight.north * Math.sin(flight.heading),
  );
  const scrub = unit(
    lateral / 2 +
      Math.abs(flight.pose[17]) * unit(front / 0.08) +
      flight.brakePressure * (0.52 + 0.22 * fast),
  );
  const travel = flight.gearPosition > 0 && flight.gearPosition < 1;

  return {
    deck: flight.deck,
    health: flight.health,
    damage: flight.engineDamage / 3,
    leftEngine: flight.leftEngine,
    rightEngine: flight.rightEngine,
    wing: Math.max(flight.leftWing, flight.rightWing) / 4,
    air,
    rpm,
    cutoff: nose ? 1350 + 950 * power : 3700 + 7100 * spool + 4100 * burn,
    pan: Math.max(-0.45, Math.min(0.45, 3 * flight.beta)),
    gearCutoff: nose ? 1650 : camera === 4 ? 14000 : 7200,
    gear,
    jet,
    contact: {
      mains: flight.onGround && mains > 0,
      front: flight.onGround && front > 0,
      sink: unit(-flight.climb / 5),
      speed,
      roll,
      onDeck,
    },
    travel,
    burning: burn > 0.07,
    layers: {
      turbine: {
        gain: intake * rpm * (0.33 - 0.16 * compressor - 0.06 * burn),
        rate: 0.62 + 0.46 * spool,
      },
      compressor: {
        gain: intake * compressor * (0.23 + 0.11 * power),
        rate: 0.57 + 0.45 * spool,
      },
      intake: {
        gain: intake * rpm * (0.13 + 0.21 * spool),
        rate: 0.74 + 0.62 * spool,
      },
      exhaust: {
        gain: jet * (0.07 * rpm + 0.57 * Math.sqrt(power) - 0.15 * burn ** 2),
        rate: 0.65 + 0.31 * spool + 0.13 * power,
      },
      afterburner: { gain: jet * 0.59 * burn, rate: 0.7 + 0.22 * burn },
      crackle: {
        gain: jet * 0.38 * burn ** 2,
        rate: 0.76 + 0.38 * burn,
      },
      wind: {
        gain:
          air * (camera === 5 ? 0.012 : (nose ? 0.28 : 0.19) + 0.1 * buffet),
        rate: 0.78 + 0.36 * air,
      },
      canopy: {
        gain: nose
          ? 0.12 * rpm +
            0.2 * Math.sqrt(power) +
            0.11 * air * buffet +
            0.09 * roll
          : 0,
        rate: 0.75 + 0.27 * spool + 0.06 * roll,
      },
      buffet: {
        gain: air * buffet * (nose ? 0.4 : 0.32),
        rate: 0.68 + 0.23 * air,
      },
      ...ambience(flight.groundSpeed, nose),
      taxi: {
        gain:
          rollingGain * (0.15 + 0.09 * transition) * Math.sqrt(1 - transition),
        rate: 0.56 + 0.87 * unit(speed / 50),
      },
      runway: {
        gain: rollingGain * Math.sqrt(transition) * (0.23 + 0.28 * fast),
        rate: (0.58 + 0.93 * fast) * (onDeck ? 1.14 : 1),
      },
      scrub: {
        gain: rollingGain * scrub * (0.26 + 0.12 * fast),
        rate: 0.64 + 0.31 * fast + 0.15 * scrub,
      },
      hydraulics: {
        gain: travel ? gear * 0.18 : 0,
        rate: flight.gearDown ? 0.94 : 1.1,
      },
    },
  };
}

type Mix = ReturnType<typeof flightMix>;

type Cue = {
  name:
    | "chirp"
    | "strut"
    | "lightoff"
    | "latch"
    | "joint"
    | "catapult"
    | "wire"
    | "strike";
  gain: number;
  rate: number;
  front?: boolean;
};

export function flightCues(previous: Mix, mix: Mix) {
  const cues: Cue[] = [];
  if (
    mix.health < previous.health ||
    mix.leftEngine > previous.leftEngine ||
    mix.rightEngine > previous.rightEngine ||
    mix.wing > previous.wing
  ) {
    cues.push({
      name: "strike",
      gain: 0.33 + 0.25 * unit((previous.health - mix.health) / 20),
      rate: 1.06 - 0.28 * mix.damage,
    });
  }
  const { contact, gear } = mix;
  const spin = unit(contact.speed / 140);
  const touchdown = contact.onDeck ? 0.5 * gear : gear;
  if (contact.mains && !previous.contact.mains && contact.speed > 2) {
    const sink = Math.max(previous.contact.sink, contact.sink);
    cues.push(
      {
        name: "strut",
        gain: touchdown * (0.16 + 0.45 * sink),
        rate: 1.08 - 0.22 * sink,
      },
      { name: "chirp", gain: touchdown * 0.4 * spin, rate: 0.8 + 0.23 * spin },
    );
  } else if (contact.front && !previous.contact.front && contact.speed > 2) {
    cues.push({
      name: "strut",
      gain: touchdown * 0.32 * spin,
      rate: 1.38,
      front: true,
    });
  }
  if (mix.burning && !previous.burning) {
    cues.push({ name: "lightoff", gain: mix.jet * 0.55, rate: 1 });
  }
  if (mix.deck === "launch" && previous.deck === "ready") {
    cues.push({ name: "catapult", gain: gear * 0.78, rate: 1 });
  }
  if (mix.deck === "arrest" && previous.deck !== "arrest") {
    cues.push({
      name: "wire",
      gain: gear * (0.28 + 0.42 * spin),
      rate: 1,
    });
  }
  if (mix.travel !== previous.travel) {
    cues.push({
      name: "latch",
      gain: gear * (mix.travel ? 0.26 : 0.42),
      rate: mix.travel ? 1.16 : 0.93,
    });
  }
  return cues;
}

async function loadClip(context: AudioContext, name: string) {
  const response = await fetch(`./audio/${name}.mp3`);
  if (!response.ok) throw new Error(`Unable to load ${name} audio`);
  return context.decodeAudioData(await response.arrayBuffer());
}

const firstSource = 8;
const mounted = 7;
const sourceCount = mounted + 2;
const shadows = firstSource + sourceCount * 3;
const returns = shadows + sourceCount;
const surface = returns + (mounted + 2) * 5;
const environment = surface + 1 + 2 * 5;
const pointSize = 4 * 5;
const points = environment + 4 * pointSize;
const jets = points + 3 * pointSize;
const jetSize = pointSize + 7;
const arrivals = 2;
const jetCount = 4;
const listener = jets + jetSize * arrivals * jetCount;
const hostileGun = listener + 5;

function spatialScene(context: AudioContext, output: GainNode) {
  const lowpass = () =>
    new BiquadFilterNode(context, {
      type: "lowpass",
      frequency: 18000,
      Q: -3,
    });
  const engine = lowpass();
  const gear = lowpass();
  const weather = lowpass();
  weather.connect(output);
  const speakers = listeningSpace(context, output, "cockpit");
  const airflow = new StereoPannerNode(context);
  const cabin = new GainNode(context);
  const local = new GainNode(context);
  engine.connect(local);
  gear.connect(local);
  const interior = new GainNode(context);
  airflow.connect(interior);
  cabin.connect(interior);
  interior.connect(speakers);
  local.connect(output);

  const mono = () =>
    new GainNode(context, {
      channelCount: 1,
      channelCountMode: "explicit",
    });
  const scatter = mono();
  const mountedScatter = mono();
  mountedScatter.connect(scatter);
  const paths: ReturnType<typeof spatialPath>[] = [];
  let camera = -1;

  function path(input: AudioNode, bus: AudioNode, options: PannerOptions) {
    const route = spatialPath(context, input, bus, options);
    paths.push(route);

    return (
      frame: Float32Array,
      index: number,
      speed: number,
      now: number,
      cut: boolean,
      point?: number,
      leadTime = 0,
      buffered = 0,
    ) => {
      const reflected = index >= sourceCount;
      const source = reflected ? index - sourceCount : index;
      const offset =
        point ??
        (source >= mounted + 2
          ? surface + 1 + 5 * (source - mounted - 2)
          : reflected
            ? returns + 5 * source
            : firstSource + 3 * source);
      const x = frame[offset],
        y = frame[offset + 1],
        z = frame[offset + 2];
      const traced = reflected || point !== undefined;
      const shadow = traced ? 0 : frame[shadows + source];
      let direction: [number, number, number] | undefined;
      if (options.coneInnerAngle) {
        const sign = source === 1 ? -1 : 1;
        let u = sign * frame[5],
          v = sign * frame[6],
          w = sign * frame[7];
        if (reflected) {
          const p = firstSource + 3 * source;
          const a = frame[p] - x,
            b = frame[p + 1] - y,
            c = frame[p + 2] - z;
          const dot =
            (2 * (u * a + v * b + w * c)) /
            Math.max(0.0001, a * a + b * b + c * c);
          u -= dot * a;
          v -= dot * b;
          w -= dot * c;
        }
        direction = [u, v, w];
      }
      route.update(now, {
        position: [x, y, z],
        direction,
        gain: traced ? frame[offset + 3] : 1 - 0.9 * shadow,
        cutoff: traced ? frame[offset + 4] : 19000 * 0.065 ** shadow,
        speed,
        cut,
        leadTime,
        buffered,
      });
    };
  }

  const direct: ReturnType<typeof path>[] = [];
  const echoes: ReturnType<typeof path>[] = [];
  function emitter(
    bus: AudioNode,
    refDistance: number,
    options: PannerOptions = {},
  ) {
    const input = mono();
    const properties = { refDistance, ...options };
    direct.push(path(input, bus, properties));
    echoes.push(path(input, bus, properties));
    input.connect(direct.length === 1 ? scatter : mountedScatter);
    return input;
  }

  function stereo(left: AudioNode, right: AudioNode) {
    const input = new GainNode(context, {
      gain: 0.6,
      channelCount: 2,
      channelCountMode: "explicit",
    });
    const split = new ChannelSplitterNode(context, { numberOfOutputs: 2 });
    input.connect(split);
    split.connect(left, 0);
    split.connect(right, 1);
    return input;
  }

  const cone = { coneInnerAngle: 72, coneOuterAngle: 265, coneOuterGain: 0.43 };
  const body = emitter(output, 27, { rolloffFactor: 0.4 });
  const intake = emitter(engine, 27, { ...cone, coneOuterGain: 0.56 });
  const leftJet = emitter(engine, 24, cone);
  const rightJet = emitter(engine, 24, cone);
  const leftMain = emitter(gear, 18);
  const rightMain = emitter(gear, 18);
  const front = emitter(gear, 18);
  const walls = new GainNode(context);
  walls.connect(output);
  for (let i = 0; i < 4; i++)
    echoes.push(path(scatter, walls, { refDistance: 29 }));
  function movingSource(
    options: PannerOptions,
    bus: AudioNode = output,
    distant = false,
  ) {
    const input = mono();
    const travel = distant
      ? new DelayNode(context, { maxDelayTime: 36 })
      : undefined;
    if (travel) input.connect(travel);
    const paths: ReturnType<typeof path>[] = [];
    function update(
      frame: Float32Array,
      at: number,
      speed: number,
      cut: boolean,
      leadTime = 0,
      showcase = false,
    ) {
      const now = context.currentTime;
      let buffered = 0;
      if (travel) {
        if (!frame[at + 3]) return;
        const distance = Math.hypot(frame[at], frame[at + 1], frame[at + 2]);
        leadTime = Math.min(travel.delayTime.maxValue, distance / speed);
        buffered = showcase ? showDelay(leadTime) : leadTime;
        if (cut || !paths.length)
          travel.delayTime.setValueAtTime(buffered, now);
        else travel.delayTime.setTargetAtTime(buffered, now, 0.05);
      }
      for (let i = 0; i < pointSize / 5; i++) {
        const offset = at + 5 * i;
        if (frame[offset + 3]) paths[i] ??= path(travel ?? input, bus, options);
        paths[i]?.(frame, 0, speed, now, cut, offset, leadTime, buffered);
      }
    }
    return { input, update };
  }

  const apron = movingSource({
    refDistance: 130,
    maxDistance: 1400,
    rolloffFactor: 0.8,
  });
  const deck = movingSource({
    refDistance: 48,
    maxDistance: 1050,
    rolloffFactor: 0.55,
  });
  const rain = movingSource({ refDistance: 5 }, weather);
  const wind = movingSource({ refDistance: 8 }, weather);
  const ambience = [apron, deck, rain, wind];
  const motor = movingSource({ rolloffFactor: 0 }, output, true);
  const fire = movingSource({ rolloffFactor: 0 }, output, true);
  const hostile = movingSource({ rolloffFactor: 0 }, output, true);
  let impact: Float32Array | undefined;
  let propagationSpeed = 340;

  function position(
    frame: Float32Array,
    view: number,
    speed: number,
    near: number,
  ) {
    const now = context.currentTime;
    const cut = camera !== view;
    local.gain.setTargetAtTime(near, now, cut ? 0.004 : 0.035);
    interior.gain.setTargetAtTime(near, now, cut ? 0.004 : 0.035);
    mountedScatter.gain.setTargetAtTime(near, now, cut ? 0.004 : 0.035);
    if (cut) walls.gain.setTargetAtTime(view === 1 ? 0.16 : 0.85, now, 0.03);
    for (let i = 0; i < direct.length; i++)
      direct[i](frame, i, speed, now, cut);
    for (let i = 0; i < echoes.length; i++)
      echoes[i](frame, sourceCount + i, speed, now, cut);
    for (let i = 0; i < ambience.length; i++)
      ambience[i].update(frame, environment + pointSize * i, speed, cut);
    motor.update(frame, points, speed, cut, 0, view === 8);
    fire.update(frame, points + pointSize, speed, cut);
    hostile.update(frame, hostileGun, speed, cut);
    impact = frame.subarray(points + 2 * pointSize, points + 3 * pointSize);
    propagationSpeed = speed;
    camera = view;
  }

  return {
    engine,
    gear,
    airflow,
    cabin,
    body,
    intake,
    front,
    apron: apron.input,
    deck: deck.input,
    speakers,
    rain: rain.input,
    wind: wind.input,
    weather,
    motor: motor.input,
    fire: fire.input,
    hostile: hostile.input,
    aircraft: () => movingSource({ rolloffFactor: 0 }),
    get impact() {
      return impact;
    },
    get speed() {
      return propagationSpeed;
    },
    position,
    reset() {
      camera = -1;
      impact = undefined;
      const now = context.currentTime;
      for (const route of paths) route.reset(now);
    },
    exhaust: stereo(leftJet, rightJet),
    jets: [leftJet, rightJet],
    mains: stereo(leftMain, rightMain),
  };
}

export function loopMotion(random = Math.random) {
  let next = 0;
  let last = 0;
  let tone = 0,
    level = 0,
    blend = 0.45;
  let targetTone = 0,
    targetLevel = 0,
    targetBlend = 0.45;
  return (now: number) => {
    if (now >= next) {
      next = now + 1.2 + 3.8 * random();
      targetTone = random() * 2 - 1;
      targetLevel = random() * 2 - 1;
      targetBlend = 0.2 + 0.64 * random();
    }
    const ease = 1 - Math.exp(-Math.max(0, now - last) / 1.1);
    last = now;
    tone += (targetTone - tone) * ease;
    level += (targetLevel - level) * ease;
    blend += (targetBlend - blend) * ease;
    return {
      tone,
      gain: 1 + 0.09 * level,
      main: Math.cos(blend),
      alternate: Math.sin(blend),
    };
  };
}

function loopRegion(buffer: AudioBuffer, seconds: number) {
  const start = Math.round(0.15 * buffer.sampleRate);
  const end = start + Math.round(seconds * buffer.sampleRate);
  if (end >= buffer.length) throw new Error("Missing audio loop wrap");
  for (let channel = 0; channel < buffer.numberOfChannels; channel++) {
    blendWrap(buffer.getChannelData(channel), start, end);
  }
  return {
    buffer,
    loop: true,
    loopStart: start / buffer.sampleRate,
    loopEnd: end / buffer.sampleRate,
  };
}

function startLoop(
  context: AudioContext,
  region: ReturnType<typeof loopRegion>,
  bus: AudioNode,
) {
  const source = new AudioBufferSourceNode(context, region);
  const level = new GainNode(context, { gain: 0 });
  source.connect(level).connect(bus);
  source.start(
    0,
    region.loopStart + Math.random() * (region.loopEnd - region.loopStart),
  );
  return { source, level };
}

function sampleLoop(
  context: AudioContext,
  buffer: AudioBuffer,
  seconds: number,
  bus: AudioNode,
) {
  return startLoop(context, loopRegion(buffer, seconds), bus);
}

function loopLibrary(context: AudioContext) {
  const clips = new Map<string, Promise<ReturnType<typeof loopRegion>>>();
  return (name: string, seconds: number) => {
    let clip = clips.get(name);
    if (!clip) {
      clip = loadClip(context, name).then((buffer) =>
        loopRegion(buffer, seconds),
      );
      clips.set(name, clip);
    }
    return clip;
  };
}

export function jetMix(distance: number, power: number, aspect: number) {
  const rear = unit(0.5 + 0.5 * aspect);
  const near = 1 / (1 + (distance / 480) ** 2);
  const edge = unit((8000 - distance) / 2000);
  const range = (1 + (distance / 84) ** 2) ** -0.41;
  const gain = range * edge * edge * (3 - 2 * edge) * Math.sqrt(power);
  return {
    roll: gain * (0.93 - 0.43 * near + 0.3 * rear),
    inlet: gain * (1 - rear) * (0.12 + 0.35 * near),
    plume: gain * (0.21 + 0.86 * rear) * (0.5 + 0.5 * near),
    rip: gain * near * (0.22 + 0.85 * rear) * power,
  };
}

export function shockPressure(
  rate: number,
  speed: number,
  mach: number,
  distance: number,
) {
  if (mach <= 1) return new Float32Array();
  const spread = 1 + distance / 100;
  const duration = (15 / (mach * speed)) * spread ** 0.25;
  const peak = 0.82 * Math.sqrt(unit((mach - 1) / 0.16)) * spread ** -0.65;
  const rise = rate * Math.min(0.003, 0.00035 * Math.sqrt(spread));
  const samples = new Float32Array(Math.ceil(rate * duration));
  const last = samples.length - 1;
  for (let i = 0; i <= last; i++) {
    const edge = unit(Math.min(i, last - i) / rise);
    samples[i] = peak * (1 - (2 * i) / last) * edge * edge * (3 - 2 * edge);
  }
  return samples;
}

async function aircraftSounds(
  ctx: AudioContext,
  scene: ReturnType<typeof spatialScene>,
  region: ReturnType<typeof loopLibrary>,
) {
  const [roll, inlet, plume, rip, fan, wash, crackle, burner, rough] =
    await Promise.all([
      region("jet-roll", 6.35),
      region("fan", 7.3),
      region("jet-plume", 4.25),
      region("jet-rip", 5.55),
      region("intake", 6),
      region("jet-wash", 3.67),
      region("crackle", 5),
      region("afterburner", 9),
      region("engine-distress", 9.5),
    ]);
  const paths: ReturnType<typeof scene.aircraft>[] = [];
  const spray = await region("swell", 21.7);

  const profiles = [
    [roll, inlet, plume, rip],
    [roll, fan, plume, crackle],
    [roll, inlet, wash, burner],
    [roll, fan, wash, rip],
  ];
  const shocks = new Set<AudioBufferSourceNode>();
  function timbre() {
    return {
      profile: profiles[Math.floor(Math.random() * profiles.length)],
      tone: 0.94 + Math.random() * 0.12,
      color: 0.68 + Math.random() * 0.64,
    };
  }
  const timbres: ReturnType<typeof timbre>[] = [];
  function voice(
    slot: number,
    { profile, tone, color }: ReturnType<typeof timbre>,
  ) {
    const path = (paths[slot] ??= scene.aircraft());
    const layers = [...profile, rough, spray].map((buffer) =>
      startLoop(ctx, buffer, path.input),
    );
    const motion = loopMotion();
    const rates = [0.84, 1.08, 1.14, 1.04, 1.12, 1.62];
    return {
      update(
        frame: Float32Array,
        at: number,
        speed: number,
        gain: number,
        cut: boolean,
      ) {
        const now = ctx.currentTime;
        const distance = Math.hypot(frame[at], frame[at + 1], frame[at + 2]);
        const doppler = frame[at + pointSize];
        const power = frame[at + pointSize + 1];
        const damage = frame[at + pointSize + 5];
        const water = frame[at + pointSize + 6];
        const range = 1 / Math.hypot(1, distance / 240);
        const mix = jetMix(distance, power, frame[at + pointSize + 2]);
        const drift = motion(now);
        const pitch =
          doppler *
          (0.71 + 0.29 * power) *
          tone *
          (1 + 0.009 * drift.tone - damage * 0.11);
        const volumes = [
          mix.roll,
          mix.inlet * color,
          mix.plume * (2 - color),
          mix.rip * color,
          range * damage * 0.36,
          range * water * 0.68,
        ];
        path.update(frame, at, speed, cut, distance / speed);
        const mach = frame[at + pointSize + 3];
        if (mach > 1) {
          const wave = shockPressure(ctx.sampleRate, speed, mach, distance);
          const buffer = ctx.createBuffer(1, wave.length, ctx.sampleRate);
          buffer.getChannelData(0).set(wave);
          const boom = new AudioBufferSourceNode(ctx, { buffer });
          boom.connect(new GainNode(ctx, { gain })).connect(path.input);
          shocks.add(boom);
          boom.onended = () => shocks.delete(boom);
          boom.start(now + 0.015);
        }
        for (let i = 0; i < layers.length; i++) {
          const { source, level } = layers[i];
          const rate = (i === 5 ? doppler : pitch) * rates[i];
          if (cut) source.playbackRate.setValueAtTime(rate, now);
          else source.playbackRate.setTargetAtTime(rate, now, 0.026);
          level.gain.setTargetAtTime(
            gain * drift.gain * volumes[i],
            now,
            0.035,
          );
        }
      },
      release(fade: number) {
        for (const { source, level } of layers) {
          level.gain.setTargetAtTime(0, ctx.currentTime, fade);
          source.stop(ctx.currentTime + 6 * fade);
        }
      },
    };
  }

  const voices: (ReturnType<typeof voice> | undefined)[] = [];
  let camera = -1;
  return {
    update(frame: Float32Array, view: number, speed: number, near: number) {
      for (let i = 0; i < jetCount * arrivals; i++) {
        const at = jets + i * jetSize;
        const actor = Math.floor(i / arrivals);
        const cut = !!frame[at + pointSize + 4];
        const gain =
          (view === 1 ? 0.38 : 0.86) *
          (actor === 0 ? 1 - near : 1) *
          (i % arrivals ? 0.58 : 1);
        const active = gain > 0 && frame[at + 3] > 0;
        if (voices[i] && (!active || cut)) {
          voices[i]?.release(cut || view !== camera ? 0.009 : 0.05);
          voices[i] = undefined;
        }
        if (!active) continue;
        const fresh = !voices[i];
        if (cut && i % arrivals === 0) timbres[actor] = timbre();
        const jet = (voices[i] ??= voice(i, (timbres[actor] ??= timbre())));
        jet.update(frame, at, speed, gain, cut || fresh || view !== camera);
      }
      camera = view;
    },
    reset() {
      for (const boom of shocks) boom.stop();
      shocks.clear();
      for (const jet of voices) jet?.release(0.008);
      voices.length = 0;
      timbres.length = 0;
      camera = -1;
    },
  };
}

async function loadMixer(
  context: AudioContext,
  scene: ReturnType<typeof spatialScene>,
  region: ReturnType<typeof loopLibrary>,
) {
  const {
    engine,
    gear,
    airflow,
    cabin,
    body,
    intake,
    exhaust,
    front,
    mains,
    apron,
    deck,
  } = scene;

  async function loop(
    name: keyof Mix["layers"],
    seconds: number,
    bus: AudioNode,
    variation?: [string, number, number],
  ) {
    const [buffer, other] = await Promise.all([
      region(name, seconds),
      variation && region(variation[0], variation[1]),
    ]);
    const main = startLoop(context, buffer, bus);
    const alternate = other && startLoop(context, other, bus);
    const motion = loopMotion();
    const drift = name === "turbine" || name === "compressor" ? 0.004 : 0.026;
    return (now: number, layers?: Partial<Mix["layers"]>) => {
      const layer = layers?.[name];
      const { gain, tone, main: dry, alternate: wet } = motion(now);
      const volume = (layer?.gain ?? 0) * gain;
      const fade = layer ? 0.06 : 0.012;
      main.level.gain.setTargetAtTime(
        volume * (alternate ? dry : 1),
        now,
        fade,
      );
      if (layer)
        main.source.playbackRate.setTargetAtTime(
          layer.rate * (1 + drift * tone),
          now,
          0.08,
        );
      if (alternate && variation) {
        alternate.level.gain.setTargetAtTime(volume * wet, now, fade);
        if (layer)
          alternate.source.playbackRate.setTargetAtTime(
            layer.rate * variation[2] * (1 - drift * tone),
            now,
            0.1,
          );
      }
    };
  }

  const [
    loops,
    ambient,
    chirp,
    strut,
    lightoff,
    latch,
    joint,
    catapult,
    wire,
    rough,
    strike,
    sputter,
  ] = await Promise.all([
    Promise.all([
      loop("turbine", 11, intake, ["idle-core", 12.7, 1.09]),
      loop("compressor", 9, intake),
      loop("intake", 6, intake, ["fan", 7.3, 0.92]),
      loop("exhaust", 7, exhaust, ["jet-wash", 3.67, 0.96]),
      loop("afterburner", 9, exhaust),
      loop("crackle", 5, exhaust),
      loop("wind", 17, airflow, ["gust", 18.3, 1.04]),
      loop("canopy", 13, cabin),
      loop("buffet", 13, body),
      loop("taxi", 5, front),
      loop("runway", 7, mains),
      loop("scrub", 5, mains),
      loop("hydraulics", 3, body),
    ]),
    Promise.all([
      loop("airfield", 19, apron),
      loop("deck", 15, deck, ["swell", 21.7, 0.97]),
    ]),
    loadClip(context, "chirp"),
    loadClip(context, "strut"),
    loadClip(context, "lightoff"),
    loadClip(context, "latch"),
    loadClip(context, "joint"),
    loadClip(context, "catapult"),
    loadClip(context, "wire"),
    region("engine-distress", 9.5),
    loadClip(context, "damage-thud"),
    loadClip(context, "sputter"),
  ]);
  const motorFault = startLoop(context, rough, intake);
  const sputters = scene.jets.map((jet, i) => {
    const side = i === 0 ? "leftEngine" : "rightEngine";
    let next = 0;
    let last: GainNode | undefined;
    return (now: number, mix?: Mix) => {
      const stage = mix?.[side] ?? 0;
      if (!stage || previous?.[side] !== stage) {
        last?.gain.cancelAndHoldAtTime(now);
        last?.gain.setTargetAtTime(0, now, 0.018);
        last = undefined;
        next = now;
      }
      if (!stage || !mix || now < next) return;
      const failed = stage === 3;
      if (failed ? !previous || previous[side] === 3 : mix.rpm < 0.1) return;
      const duration = failed ? 1.15 : 0.18 + Math.random() * 0.34;
      const offset = failed ? 4.23 : 0.97 + Math.random() * 3.3;
      const peak = failed
        ? 0.68
        : (stage === 2 ? 0.82 : 0.46) * Math.sqrt(mix.rpm);
      const source = new AudioBufferSourceNode(context, {
        buffer: sputter,
        playbackRate: 0.94 + 0.08 * Math.random(),
      });
      const level = new GainNode(context, { gain: 0 });
      level.gain.setValueAtTime(0, now);
      level.gain.linearRampToValueAtTime(peak, now + 0.022);
      level.gain.setValueAtTime(peak, now + duration * 0.52);
      level.gain.linearRampToValueAtTime(0, now + duration);
      source.connect(level).connect(jet);
      source.start(now, offset);
      source.stop(now + duration + 0.01);
      source.onended = () => {
        level.disconnect();
        if (last === level) last = undefined;
      };
      last = level;
      next =
        now +
        duration +
        (stage === 2 ? 0.05 + Math.random() * 0.3 : 0.6 + Math.random() * 1.1);
    };
  });
  const flutter = startLoop(context, await region("buffet", 13), body);
  const sounds = {
    chirp,
    strut,
    lightoff,
    latch,
    joint,
    catapult,
    wire,
    strike,
  };
  const buses = {
    strike: body,
    chirp: mains,
    strut: mains,
    lightoff: exhaust,
    latch: body,
    joint: mains,
    catapult: front,
    wire: mains,
  };
  const active = new Map<AudioBufferSourceNode, GainNode>();
  function play({ name, gain, rate, front: nose }: Cue, when: number) {
    const source = new AudioBufferSourceNode(context, {
      buffer: sounds[name],
      playbackRate: rate * (0.963 + 0.074 * Math.random()),
    });
    const level = new GainNode(context, {
      gain: gain * (0.94 + 0.12 * Math.random()),
    });
    source.connect(level).connect(nose ? front : buses[name]);
    active.set(source, level);
    source.onended = () => active.delete(source);
    source.start(when);
  }

  let previous: Mix | undefined;
  let lastTime = 0;
  let distance = 0;
  function apply(mix?: Mix) {
    const now = context.currentTime;
    const fault = mix
      ? ((mix.leftEngine === 3 ? 0 : mix.leftEngine) +
          (mix.rightEngine === 3 ? 0 : mix.rightEngine)) /
        6
      : 0;
    const rpm = mix?.rpm ?? 0;
    for (const update of sputters) update(now, mix);
    motorFault.level.gain.setTargetAtTime(fault * rpm * 0.9, now, 0.03);
    motorFault.source.playbackRate.setTargetAtTime(
      0.82 + 0.18 * rpm,
      now,
      0.04,
    );
    flutter.level.gain.setTargetAtTime(
      mix ? mix.wing * mix.air * 0.32 : 0,
      now,
      0.035,
    );
    flutter.source.playbackRate.setTargetAtTime(
      1.22 + 0.32 * (mix?.air ?? 0),
      now,
      0.1,
    );
    if (mix) {
      if (fault) {
        for (const layer of [
          mix.layers.turbine,
          mix.layers.compressor,
          mix.layers.exhaust,
        ]) {
          layer.gain *= 1 - 0.31 * fault;
          layer.rate *= 1 - 0.075 * fault;
        }
      }
      engine.frequency.setTargetAtTime(mix.cutoff, now, 0.09);
      airflow.pan.setTargetAtTime(mix.pan, now, 0.08);
      gear.frequency.setTargetAtTime(mix.gearCutoff, now, 0.06);
      if (previous) {
        for (const cue of flightCues(previous, mix)) play(cue, now);
        const { speed, roll, onDeck } = mix.contact;
        if (
          previous.deck === "arrest" &&
          (mix.deck !== "arrest" || speed < 24)
        ) {
          for (const [source, level] of active) {
            if (source.buffer === wire)
              level.gain.setTargetAtTime(0, now, 0.08);
          }
        }
        const metresPerSecond = speed * (1852 / 3600);
        const dt = Math.min(0.1, now - lastTime);
        distance = roll && !onDeck ? distance + metresPerSecond * dt : 0;
        while (distance >= 6) {
          distance -= 6;
          play(
            {
              name: "joint",
              gain: mix.gear * roll * (0.08 + 0.075 * Math.random()),
              rate: 0.86 + 0.4 * unit(speed / 160) + 0.1 * Math.random(),
            },
            now + dt - distance / metresPerSecond,
          );
        }
      }
    } else {
      distance = 0;
      for (const [source, level] of active) {
        level.gain.setTargetAtTime(0, now, 0.005);
        source.stop(now + 0.03);
      }
      active.clear();
    }
    previous = mix;
    lastTime = now;
    for (const setLoop of loops) setLoop(now, mix?.layers);
    if (!mix) for (const setLoop of ambient) setLoop(now);
  }
  return {
    apply,
    environment(speed: number, nose: boolean) {
      const layers = ambience(speed, nose);
      for (const setLoop of ambient) setLoop(context.currentTime, layers);
    },
  };
}

function cannonBuffer(ctx: AudioContext) {
  const buffer = ctx.createBuffer(
    1,
    Math.ceil(ctx.sampleRate * 1.3),
    ctx.sampleRate,
  );
  const samples = buffer.getChannelData(0);
  let rumble = 0;
  for (let i = 0; i < samples.length; i++) {
    const t = i / ctx.sampleRate;
    const beat = (t * 100) % 1;
    const noise = 2 * Math.random() - 1;
    rumble += (noise - rumble) * 0.075;
    const pulse = Math.exp(-3.2 * beat);
    const thump = Math.sin(beat * Math.PI * (3.6 - 1.8 * beat));
    samples[i] = Math.tanh(
      rumble * 2.2 +
        pulse * (noise * 1.55 + thump) +
        Math.sin(t * 100 * Math.PI) * 0.24,
    );
  }
  return buffer;
}

function cannonLoop(ctx: AudioContext, output: AudioNode) {
  return sampleLoop(ctx, cannonBuffer(ctx), 1, output);
}

function weaponDistance(paths: Float32Array) {
  return Math.hypot(paths[0], paths[1], paths[2]);
}

function weaponGain(distance: number) {
  return 1 / Math.hypot(1, distance / 165);
}

function showDelay(seconds: number) {
  return seconds / (1 + seconds / 0.18);
}

function showReport(ctx: AudioContext, kind: "cannon" | "launch" | "impact") {
  const cannon = kind === "cannon";
  const blast = kind === "impact";
  const length = cannon ? 0.32 : blast ? 1.6 : 0.65;
  const buffer = ctx.createBuffer(
    1,
    Math.ceil(length * ctx.sampleRate),
    ctx.sampleRate,
  );
  const samples = buffer.getChannelData(0);
  const rate = ctx.sampleRate;
  const cadence = 0.0094 + Math.random() * 0.0014;
  const resonance = 0.87 + Math.random() * 0.26;
  const decay =
    (cannon ? 36 : blast ? 4.5 : 11) * (0.83 + Math.random() * 0.34);
  for (let shot = 0; shot < (cannon ? 8 : 1); shot++) {
    const start = Math.round(shot * rate * cadence);
    const strength = 0.78 + Math.random() * 0.22;
    const pitch = (blast ? 38 : cannon ? 105 : 77) * strength * resonance;
    let bass = 0,
      mid = 0;
    for (let i = start; i < samples.length; i++) {
      const t = (i - start) / rate;
      const noise = Math.random() * 2 - 1;
      bass += (noise - bass) * (850 / rate);
      mid += (noise - mid) * (7900 / rate);
      const snap = (noise - mid) * Math.exp(-t * (cannon ? 550 : 110));
      const body = Math.sin(
        2 * Math.PI * (pitch * t + 1.8 * (1 - Math.exp(-75 * t))),
      );
      const wash = blast ? bass * 4.5 + mid * 0.4 : mid * 1.6 + bass * 1.8;
      samples[i] +=
        strength *
        (snap +
          (0.68 * body + wash) * Math.exp(-decay * t) +
          bass * 1.8 * Math.exp(-decay * t * 0.6));
    }
  }
  for (let i = 0; i < samples.length; i++)
    samples[i] = Math.tanh(samples[i] * (cannon ? 0.65 : 1.2));
  return buffer;
}

function spatialReport(
  ctx: AudioContext,
  output: AudioNode,
  active: Set<AudioBufferSourceNode>,
  paths: Float32Array,
  speed: number,
  buffer: AudioBuffer,
  playbackRate: number,
  gain: number,
  cutoff: number,
  crack = 0,
  showAge?: number,
) {
  const now = ctx.currentTime;
  const direct = weaponDistance(paths) / speed;
  const advance =
    showAge === undefined ? 0 : direct - showDelay(direct) + showAge;
  for (let at = 0; at < pointSize; at += 5) {
    const transmission = paths[at + 3];
    if (!transmission) continue;
    const [positionX, positionY, positionZ] = paths.subarray(at, at + 3);
    const distance = Math.hypot(positionX, positionY, positionZ);
    const latency = (ctx.baseLatency || 0) + (ctx.outputLatency || 0);
    const start = now + Math.max(0, distance / speed - advance - latency);
    const level = new GainNode(ctx, { gain: transmission * (gain + crack) });
    if (crack)
      level.gain.setTargetAtTime(transmission * gain, start + 0.25, 0.45);
    const source = new AudioBufferSourceNode(ctx, { buffer, playbackRate });
    source
      .connect(
        new BiquadFilterNode(ctx, {
          type: "lowpass",
          frequency: Math.min(
            paths[at + 4],
            cutoff,
            15500 / (1 + distance / 550),
          ),
          Q: -3,
        }),
      )
      .connect(
        new PannerNode(ctx, {
          panningModel: "HRTF",
          positionX,
          positionY,
          positionZ,
          rolloffFactor: 0,
        }),
      )
      .connect(level)
      .connect(output);
    active.add(source);
    source.onended = () => active.delete(source);
    source.start(start);
  }
}

async function weaponSounds(
  ctx: AudioContext,
  output: GainNode,
  scene: ReturnType<typeof spatialScene>,
) {
  const [lock, launch, impact, burn, flames, latch] = await Promise.all(
    [
      "seeker",
      "rail-launch",
      "deck-blast",
      "rocket-burn",
      "deck-fire",
      "latch",
    ].map((name) => loadClip(ctx, name)),
  );
  const active = new Set<AudioBufferSourceNode>();
  let nextWarning = 0;
  function warn(phase: number, metres: number, now: number) {
    const urgent = phase === 3;
    const tone = new OscillatorNode(ctx, {
      frequency: urgent ? 1160 : phase === 2 ? 920 : 720,
    });
    const envelope = new GainNode(ctx, { gain: 0 });
    const end = now + (phase === 2 ? 0.22 : 0.09);
    envelope.gain.linearRampToValueAtTime(urgent ? 0.09 : 0.055, now + 0.008);
    envelope.gain.linearRampToValueAtTime(0, end);
    tone.connect(envelope).connect(scene.speakers);
    tone.start(now);
    tone.stop(end);
    nextWarning =
      now +
      (urgent ? 0.15 + 0.19 * unit(metres / 1500) : phase === 2 ? 0.36 : 0.65);
  }
  const motor = sampleLoop(ctx, burn, 4, scene.motor);
  const fire = sampleLoop(ctx, flames, 8, scene.fire);
  const gun = cannonLoop(ctx, scene.body);
  const hostile = cannonLoop(ctx, scene.hostile);
  let lastLaunch = 0;
  let lastImpact = -1;
  const flameMotion = loopMotion();

  function blast(gain: number, rate: number) {
    const paths = scene.impact;
    if (!paths) return;
    const distance = Math.hypot(paths[0], paths[1], paths[2]);
    spatialReport(
      ctx,
      output,
      active,
      paths,
      scene.speed,
      impact,
      rate,
      gain / Math.sqrt(1 + distance / 770),
      15500,
    );
  }

  function play(buffer: AudioBuffer, gain: number, pan: number, rate = 1) {
    const source = new AudioBufferSourceNode(ctx, {
      buffer,
      playbackRate:
        buffer === lock ? rate : rate * (0.96 + 0.08 * Math.random()),
    });
    source
      .connect(new GainNode(ctx, { gain }))
      .connect(new StereoPannerNode(ctx, { pan }))
      .connect(buffer === lock ? scene.speakers : scene.body);
    active.add(source);
    source.onended = () => active.delete(source);
    source.start();
  }

  return {
    update(state: WeaponState, before: WeaponState) {
      const now = ctx.currentTime;
      if (
        state.threat &&
        (state.threat.phase !== before.threat?.phase || now >= nextWarning)
      )
        warn(state.threat.phase, state.threat.metres, now);
      gun.level.gain.setTargetAtTime(state.spool * 0.38, now, 0.022);
      gun.source.playbackRate.setTargetAtTime(
        0.42 + state.spool * 0.58,
        now,
        0.032,
      );
      hostile.level.gain.setTargetAtTime(state.enemyGun * 0.24, now, 0.045);
      if (state.health < before.health && before.hurt < 0.32) {
        play(launch, 0.52, state.enemyPan, 1.78);
      }
      if (state.kills > before.kills && state.impacts === before.impacts) {
        blast(0.31, 1.32);
      }
      motor.level.gain.setTargetAtTime(state.motor * 0.4, now, 0.06);
      motor.source.playbackRate.setTargetAtTime(
        0.78 + 0.28 * unit(state.speed / 690),
        now,
        0.1,
      );
      const flicker = flameMotion(now);
      fire.level.gain.setTargetAtTime(
        state.fire * 0.55 * flicker.gain,
        now,
        0.13,
      );
      fire.source.playbackRate.setTargetAtTime(
        1 + flicker.tone * 0.05,
        now,
        0.25,
      );
      if (state.locked && !before.locked) play(lock, 0.22, 0);
      if (state.fired > before.fired) {
        play(
          launch,
          0.71,
          state.fired % 2 ? -0.44 : 0.44,
          1.04 - 0.019 * (state.fired % 4),
        );
      }
      if (state.flares < before.flares) play(launch, 0.34, 0, 2.3);
      if (state.chaff < before.chaff) play(launch, 0.2, 0, 3.2);
      if (state.decoyed > before.decoyed) play(lock, 0.2, 0, 1.4);
      if (state.serviced > before.serviced) play(latch, 0.4, 0);
      if (state.impacts > before.impacts) {
        blast(0.56, 0.94 + 0.12 * Math.random());
      }
    },
    showcaseMissile(
      paths: Float32Array,
      rail: Float32Array,
      power: number,
      time: number,
      launchTime: number,
      impactAge: number,
    ) {
      const launchAge = time - launchTime;
      const impactTime = impactAge >= 0 ? time - impactAge : -1;
      const gain = weaponGain(weaponDistance(paths));
      if (launchTime > 0 && launchTime !== lastLaunch && rail[3]) {
        const ignition = showReport(ctx, "launch");
        motor.source.playbackRate.setTargetAtTime(
          0.89 + Math.random() * 0.24,
          ctx.currentTime,
          0.05,
        );
        const level = weaponGain(weaponDistance(rail));
        spatialReport(
          ctx,
          output,
          active,
          rail,
          scene.speed,
          ignition,
          1,
          level * 0.72,
          11500,
          0,
          launchAge,
        );
        spatialReport(
          ctx,
          output,
          active,
          rail,
          scene.speed,
          launch,
          1.04 + Math.random() * 0.26,
          level * 0.48,
          8800,
          0,
          launchAge,
        );
      }
      if (
        impactTime >= 0 &&
        Math.abs(impactTime - lastImpact) > 0.004 &&
        scene.impact
      ) {
        const detonation = showReport(ctx, "impact");
        const level = weaponGain(weaponDistance(scene.impact));
        spatialReport(
          ctx,
          output,
          active,
          scene.impact,
          scene.speed,
          detonation,
          1,
          level * 0.95,
          10500,
          0,
          impactAge,
        );
        spatialReport(
          ctx,
          output,
          active,
          scene.impact,
          scene.speed,
          impact,
          0.8 + Math.random() * 0.26,
          level * 0.63,
          6400,
          0,
          impactAge,
        );
      }
      lastLaunch = launchTime;
      lastImpact = impactTime;
      motor.level.gain.setTargetAtTime(
        gain * power * 0.46,
        ctx.currentTime,
        0.04,
      );
    },
    reset() {
      lastLaunch = 0;
      lastImpact = -1;
      motor.level.gain.setTargetAtTime(0, ctx.currentTime, 0.012);
      fire.level.gain.setTargetAtTime(0, ctx.currentTime, 0.012);
      gun.level.gain.setTargetAtTime(0, ctx.currentTime, 0.012);
      hostile.level.gain.setTargetAtTime(0, ctx.currentTime, 0.012);
      for (const source of active) source.stop();
      active.clear();
    },
  };
}

const speedOfSound = 340;

// Thunder rolls in under the engines, and hardly carries above the clouds.
const thunderLevel = { base: 0.31, falloff: 4300, crack: 0.24, above: 0.12 };

/** Thunder lags the flash and loses its sharp crack with distance. */
export function thunderMix(across: number, altitude = 0) {
  return thunderAt(Math.hypot(across, Math.max(0, altitude - 1000)), altitude);
}

function thunderAt(distance: number, altitude: number) {
  const { base, falloff, crack, above } = thunderLevel;
  const cover = 1 - (1 - above) * aboveStorm(altitude);
  return {
    delay: distance / speedOfSound,
    gain: (cover * base) / (1 + distance / falloff),
    crack: cover * crack * Math.exp(-distance / 1300),
    cutoff: 280 + 4500 * Math.exp(-distance / 2600),
  };
}

export function weatherLevels(
  wind: number,
  rain: number,
  altitude: number,
  speed: number,
  inside: boolean,
  water: boolean,
) {
  const rush = unit(speed / 300);
  const breeze = unit(wind / 23);
  const falling = Math.sqrt(rainAt(rain, altitude));
  const sea = water ? 1 / (1 + (Math.max(0, altitude) / 52) ** 2) : 0;
  const exposure = inside ? 0.28 : 1;
  return {
    rain: falling * (inside ? 0.104 : 0.31) * (1 - 0.28 * rush),
    gust: exposure * (0.026 + 0.14 * breeze) * breeze * (1 - 0.55 * rush),
    swell: exposure * sea * (0.13 + 0.23 * breeze) * (1 - 0.65 * rush),
    spray:
      exposure * sea * (0.28 * rush + 0.115 * falling + 0.09 * breeze ** 2),
  };
}

function rainDrops(ctx: AudioContext) {
  const buffer = ctx.createBuffer(
    2,
    Math.ceil(ctx.sampleRate * 6.6),
    ctx.sampleRate,
  );
  const left = buffer.getChannelData(0);
  const right = buffer.getChannelData(1);
  for (let i = 0; i < 360; i++) {
    const start = Math.floor(Math.random() * buffer.length);
    const side = Math.random();
    const pitch = 550 + Math.random() * 2600;
    const size = 0.08 + Math.random() ** 4 * 0.39;
    for (let j = 0; j < ctx.sampleRate * 0.055; j++) {
      const t = j / ctx.sampleRate;
      const tap =
        size *
        Math.exp(-t * 145) *
        (Math.sin(2 * Math.PI * pitch * t * (1 + 6 * t)) * 0.4 +
          Math.random() -
          0.5);
      const index = (start + j) % buffer.length;
      left[index] += tap * Math.sqrt(side);
      right[index] += tap * Math.sqrt(1 - side);
    }
  }
  return loopRegion(buffer, 6.2);
}

async function weatherSounds(
  ctx: AudioContext,
  scene: ReturnType<typeof spatialScene>,
  region: ReturnType<typeof loopLibrary>,
) {
  const [steady, patter, windClip, gustClip, surf, ...rolls] =
    await Promise.all([
      region("rain", 15),
      region("rain-glass", 11),
      region("wind", 17),
      region("gust", 18.3),
      region("swell", 21.7),
      ...["thunder-1", "thunder-2", "thunder-3"].map((name) =>
        loadClip(ctx, name),
      ),
    ]);
  let roll = Math.floor(Math.random() * rolls.length);
  const rain = startLoop(ctx, steady, scene.rain);
  const glass = startLoop(ctx, patter, scene.cabin);
  const gale = startLoop(ctx, windClip, scene.wind);
  const gust = startLoop(ctx, gustClip, scene.wind);
  const swell = startLoop(ctx, surf, scene.weather);
  const foam = startLoop(ctx, surf, scene.weather);
  const taps = startLoop(ctx, rainDrops(ctx), scene.weather);
  const waveMotion = loopMotion();
  const drops = loopMotion();
  const gusts = loopMotion();
  const active = new Set<AudioBufferSourceNode>();

  return {
    update(
      sky: Sky,
      altitude: number,
      speed: number,
      inside: boolean,
      water: boolean,
    ) {
      const now = ctx.currentTime;
      const falling = Math.sqrt(rainAt(sky.rain, altitude));
      const rush = unit(speed / 300);
      const rainMix = drops(now);
      const windMix = gusts(now);
      const waves = waveMotion(now);
      const air = windAt(sky, altitude);
      const wind = Math.hypot(air.north, air.east);
      const levels = weatherLevels(
        wind,
        sky.rain,
        altitude,
        speed,
        inside,
        water,
      );
      const crest =
        0.5 +
        0.32 * Math.sin(1.47 * now + waves.tone) +
        0.18 * Math.sin(2.21 * now);
      swell.level.gain.setTargetAtTime(
        levels.swell * waves.gain * (0.68 + 0.55 * crest),
        now,
        0.34,
      );
      swell.source.playbackRate.setTargetAtTime(
        0.73 + 0.09 * waves.tone,
        now,
        0.4,
      );
      foam.level.gain.setTargetAtTime(levels.spray * (0.4 + crest), now, 0.13);
      foam.source.playbackRate.setTargetAtTime(
        1.29 + 0.4 * rush + 0.1 * crest,
        now,
        0.2,
      );
      gust.level.gain.setTargetAtTime(
        levels.gust * windMix.gain * (0.8 + 0.42 * windMix.tone),
        now,
        0.2,
      );
      gust.source.playbackRate.setTargetAtTime(
        0.78 + 0.45 * unit(wind / 25) + 0.1 * windMix.tone,
        now,
        0.25,
      );
      scene.weather.frequency.setTargetAtTime(inside ? 2400 : 5400, now, 0.15);
      rain.level.gain.setTargetAtTime(levels.rain * rainMix.gain, now, 0.4);
      taps.level.gain.setTargetAtTime(
        falling * rainMix.gain * (inside ? 0.34 : 0.17),
        now,
        0.19,
      );
      taps.source.playbackRate.setTargetAtTime(
        0.84 + 0.27 * rush + 0.12 * rainMix.tone,
        now,
        0.3,
      );
      glass.level.gain.setTargetAtTime(
        falling * (inside ? 0.29 : 0.1) * (0.7 + 0.3 * rush),
        now,
        0.24,
      );
      rain.source.playbackRate.setTargetAtTime(
        1 - 0.05 * rainMix.tone,
        now,
        0.5,
      );
      glass.source.playbackRate.setTargetAtTime(
        0.92 + 0.21 * rush + 0.04 * rainMix.tone,
        now,
        0.4,
      );
      gale.level.gain.setTargetAtTime(
        windMix.gain *
          (inside ? 0.024 : 0.063) *
          unit((wind - 6) / 16) *
          (1 - 0.7 * rush),
        now,
        0.6,
      );
      gale.source.playbackRate.setTargetAtTime(
        0.6 + wind / 60 + 0.04 * windMix.tone,
        now,
        0.6,
      );
    },
    thunder(altitude: number, path: Float32Array) {
      if (!path[3]) return;
      const distance = Math.hypot(path[0], path[1], path[2]);
      const { gain, crack: sharp, cutoff } = thunderAt(distance, altitude);
      if (gain < 0.006) return;
      spatialReport(
        ctx,
        scene.weather,
        active,
        path,
        scene.speed,
        rolls[roll],
        0.92 + 0.12 * Math.random(),
        gain,
        cutoff,
        sharp,
      );
      roll =
        (roll + 1 + Math.floor(Math.random() * (rolls.length - 1))) %
        rolls.length;
    },
    silence() {
      const now = ctx.currentTime;
      rain.level.gain.setTargetAtTime(0, now, 0.012);
      glass.level.gain.setTargetAtTime(0, now, 0.012);
      gale.level.gain.setTargetAtTime(0, now, 0.012);
      for (const loop of [swell, foam, gust, taps])
        loop.level.gain.setTargetAtTime(0, now, 0.012);
    },
    reset() {
      this.silence();
      for (const source of active) source.stop();
      active.clear();
    },
  };
}

export function proximitySounds(
  ctx: AudioContext,
  output: GainNode,
  terrain: AudioBuffer,
  pullUp: AudioBuffer,
) {
  let current: AudioBufferSourceNode | undefined;
  let level = 0;
  let nextCall = 0;
  let nextTraffic = 0;
  let clearSince: number | undefined;

  function stop() {
    current?.stop();
    current = undefined;
  }

  return {
    update(alert: number, trafficPan?: number) {
      const now = ctx.currentTime;
      if (!alert) {
        clearSince ??= now;
        if (now - clearSince > 0.6) {
          level = 0;
          nextCall = 0;
        }
      } else {
        clearSince = undefined;
        const urgent = alert === 2;
        if (
          now >= nextCall ||
          (urgent && level !== 2 && current?.buffer !== pullUp)
        ) {
          stop();
          const buffer = urgent ? pullUp : terrain;
          const source = new AudioBufferSourceNode(ctx, { buffer });
          source
            .connect(new GainNode(ctx, { gain: urgent ? 1.25 : 0.68 }))
            .connect(output);
          source.start();
          current = source;
          source.onended = () => {
            if (current === source) current = undefined;
          };
          nextCall = now + (urgent ? buffer.duration + 0.16 : 6);
        }
        level = alert;
      }
      if (trafficPan !== undefined && now >= nextTraffic && !alert) {
        const pan = new StereoPannerNode(ctx, { pan: trafficPan });
        pan.connect(output);
        for (const delay of [0, 0.14]) {
          const start = now + delay;
          const tone = new OscillatorNode(ctx, {
            frequency: 520,
            type: "triangle",
          });
          const envelope = new GainNode(ctx, { gain: 0 });
          envelope.gain.setValueAtTime(0, start);
          envelope.gain.linearRampToValueAtTime(0.13, start + 0.008);
          envelope.gain.linearRampToValueAtTime(0, start + 0.105);
          tone.connect(envelope).connect(pan);
          tone.start(start);
          tone.stop(start + 0.11);
        }
        nextTraffic = now + 1.2;
      }
    },
    reset() {
      stop();
      level = nextCall = nextTraffic = 0;
      clearSince = undefined;
    },
  };
}

export class EngineAudio {
  private proximity?: ReturnType<typeof proximitySounds>;
  private context?: AudioContext;
  private output?: GainNode;
  private scene?: ReturnType<typeof spatialScene>;
  private mixer?: Awaited<ReturnType<typeof loadMixer>>;
  private earAltitude = 0;
  private near = 1;
  private impacts?: {
    water: Promise<AudioBuffer>;
    terrain: Promise<AudioBuffer>;
  };
  private impactSound?: AudioBufferSourceNode;
  private weatherMix?: Awaited<ReturnType<typeof weatherSounds>>;
  private aircraft?: Awaited<ReturnType<typeof aircraftSounds>>;
  private weaponsMix?: Awaited<ReturnType<typeof weaponSounds>>;
  private lastGunTime = 0;
  private showReports = new Set<AudioBufferSourceNode>();
  private suspendTimer?: number;
  private enabled = false;
  private onDeck = false;

  async resume() {
    const ctx = this.context;
    if (!ctx || ctx.state === "running") return;
    try {
      await ctx.resume();
    } catch (error) {
      if (this.context !== ctx) return;
      if (error instanceof DOMException && error.name === "NotAllowedError")
        return;
      throw error;
    }
  }

  async setVolume(volume: number, immediate = false) {
    clearTimeout(this.suspendTimer);
    this.enabled = volume > 0;
    const master = volume * 0.8;
    if (this.context && this.output) {
      const ctx = this.context;
      const gain = this.output.gain;
      if (immediate) {
        gain.cancelScheduledValues(ctx.currentTime);
        gain.setValueAtTime(master, ctx.currentTime);
      } else gain.setTargetAtTime(master, ctx.currentTime, 0.01);
      if (volume) return this.resume();
      this.mixer?.apply();
      this.aircraft?.reset();
      this.proximity?.reset();
      this.weaponsMix?.reset();
      this.weatherMix?.reset();
      this.scene?.reset();
      const tail = immediate ? this.impactSound?.buffer?.duration : 0;
      this.suspendTimer = window.setTimeout(
        () => void ctx.suspend(),
        70 + (tail ?? 0) * 1000,
      );
      return;
    }
    if (!volume) return;

    const ctx = new AudioContext();
    this.context = ctx;
    this.output = ctx.createGain();
    this.output.gain.value = master;
    this.output
      .connect(
        new DynamicsCompressorNode(ctx, {
          threshold: -6,
          knee: 5,
          ratio: 10,
          attack: 0.003,
          release: 0.18,
        }),
      )
      .connect(ctx.destination);
    try {
      this.scene = spatialScene(ctx, this.output);
      const region = loopLibrary(ctx);
      this.impacts = {
        water: loadClip(ctx, "water-impact"),
        terrain: loadClip(ctx, "terrain-impact"),
      };
      const [mixer, weapons, weather, terrain, pullUp, aircraft] =
        await Promise.all([
          loadMixer(ctx, this.scene, region),
          weaponSounds(ctx, this.output, this.scene),
          weatherSounds(ctx, this.scene, region),
          loadClip(ctx, "terrain-warning"),
          loadClip(ctx, "pull-up"),
          aircraftSounds(ctx, this.scene, region),
          this.impacts.water,
          this.impacts.terrain,
          this.resume(),
        ]);
      if (this.context === ctx) {
        this.aircraft = aircraft;
        this.mixer = mixer;
        this.weaponsMix = weapons;
        this.weatherMix = weather;
        this.proximity = proximitySounds(
          ctx,
          this.scene.speakers,
          terrain,
          pullUp,
        );
      }
    } catch (error) {
      if (this.context !== ctx) return;
      this.close();
      throw error;
    }
  }

  update(flight: Flight, camera: number, alert = 0, trafficPan?: number) {
    if (!this.active) return;
    const mix = flightMix(flight, camera, this.onDeck);
    mix.layers.buffet.gain *= this.near;
    mix.layers.hydraulics.gain *= this.near;
    this.mixer?.apply(mix);
    this.proximity?.update(alert, trafficPan);
  }

  thunder(path: Float32Array) {
    if (this.active) this.weatherMix?.thunder(this.earAltitude, path);
  }

  resetWeather() {
    this.weatherMix?.reset();
  }

  get active() {
    return this.enabled && this.context?.state === "running";
  }

  position(frame: Float32Array, camera: number, sky: Sky) {
    if (!this.active || frame.length !== hostileGun + pointSize) return;
    this.onDeck = frame[surface] === 1;
    const speed = frame[listener];
    const knots = frame[listener + 1] * (3600 / 1852);
    this.earAltitude = frame[listener + 2];
    this.near = frame[listener + 3];
    this.scene?.position(frame, camera, speed, this.near);
    this.aircraft?.update(frame, camera, speed, this.near);
    this.mixer?.environment(knots, camera === 1);
    this.weatherMix?.update(
      sky,
      this.earAltitude,
      knots,
      camera === 1,
      !!frame[listener + 4],
    );
  }

  showcase(frame: Float32Array) {
    const ctx = this.context;
    if (!this.active || !ctx || !this.output) return;
    const [gunTime, time, power, launchTime, impactAge] = frame.subarray(-5);
    const paths = frame.subarray(hostileGun, hostileGun + pointSize);
    if (gunTime !== this.lastGunTime && paths[3]) {
      spatialReport(
        ctx,
        this.output,
        this.showReports,
        paths,
        frame[listener],
        showReport(ctx, "cannon"),
        0.97 + Math.random() * 0.06,
        0.86 * weaponGain(weaponDistance(paths)),
        13000,
        0,
        time - gunTime,
      );
    }
    this.lastGunTime = gunTime;
    this.weaponsMix?.showcaseMissile(
      frame.subarray(points, points + pointSize),
      frame.subarray(points + pointSize, points + 2 * pointSize),
      power,
      time,
      launchTime,
      impactAge,
    );
  }

  weapons(state: WeaponState, before?: WeaponState) {
    if (this.active && before) this.weaponsMix?.update(state, before);
  }

  reset() {
    this.lastGunTime = 0;
    for (const source of this.showReports) source.stop();
    this.showReports.clear();
    this.aircraft?.reset();
    this.proximity?.reset();
    this.scene?.reset();
    this.weaponsMix?.reset();
    this.weatherMix?.reset();
    this.mixer?.apply();
    this.stopImpact();
  }

  fatalImpact(volume: number) {
    const ctx = this.context;
    if (!ctx || !this.active || !volume) return;
    const buffer = ctx.createBuffer(
      1,
      Math.ceil(ctx.sampleRate * 2.6),
      ctx.sampleRate,
    );
    const samples = buffer.getChannelData(0);
    for (let i = 0; i < samples.length; i++) {
      const t = i / ctx.sampleRate;
      const phase = 2 * Math.PI * (45 * t + 4 * (1 - Math.exp(-16 * t)));
      const thud =
        (Math.sin(phase) + 0.22 * Math.sin(2 * phase)) *
        (1 - Math.exp(-230 * t)) *
        Math.exp(-6 * t);
      const ring =
        Math.sin(2 * Math.PI * 3240 * t) *
        (1 - Math.exp(-9 * t)) *
        Math.exp(-1.9 * t);
      samples[i] = volume * (0.25 * thud + 0.009 * ring);
    }
    const source = new AudioBufferSourceNode(ctx, { buffer });
    this.impactSound = source;
    source.connect(ctx.destination);
    source.start();
  }

  async impact(water: boolean, enabled: boolean) {
    this.proximity?.reset();
    this.mixer?.apply();
    if (!enabled || !this.context || !this.scene || !this.impacts) return;
    const source = this.context.createBufferSource();
    this.impactSound = source;
    const clip = water ? this.impacts.water : this.impacts.terrain;
    const buffer = await clip.catch(() => undefined);
    if (!buffer || this.impactSound !== source) return;
    source.buffer = buffer;
    source.playbackRate.value = 0.94 + 0.12 * Math.random();
    source.connect(this.scene.body);
    source.start();
  }

  stopImpact() {
    if (this.impactSound?.buffer) this.impactSound.stop();
    this.impactSound = undefined;
  }

  close() {
    clearTimeout(this.suspendTimer);
    this.stopImpact();
    void this.context?.close();
    this.context = undefined;
    this.output = undefined;
    this.scene = undefined;
    this.proximity = undefined;
    this.weaponsMix = undefined;
    this.weatherMix = undefined;
    this.aircraft = undefined;
    this.impacts = undefined;
    this.mixer = undefined;
  }
}
