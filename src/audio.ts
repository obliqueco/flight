import type { Flight } from "./flight";
import type { WeaponState } from "./weapons";
import {
  aboveStorm,
  rainAt,
  windAt,
  type Sky,
  type Strike,
} from "./weather.ts";

const unit = (value: number) => Math.min(1, Math.max(0, value));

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
  const still = 1 - unit(flight.groundSpeed / 85);

  return {
    deck: flight.deck,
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
          air * (camera === 5 ? 0.012 : (nose ? 0.23 : 0.15) + 0.08 * buffet),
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
      airfield: { gain: (nose ? 0.026 : 0.08) * still, rate: 1 },
      deck: { gain: (nose ? 0.036 : 0.115) * (0.24 + 0.76 * still), rate: 1 },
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
    "chirp" | "strut" | "lightoff" | "latch" | "joint" | "catapult" | "wire";
  gain: number;
  rate: number;
  front?: boolean;
};

export function flightCues(previous: Mix, mix: Mix) {
  const cues: Cue[] = [];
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
const points = surface + 1 + 2 * 5;
const pointSize = 10;

function spatialScene(context: AudioContext, output: GainNode) {
  const lowpass = () =>
    new BiquadFilterNode(context, {
      type: "lowpass",
      frequency: 18000,
      Q: -3,
    });
  const engine = lowpass();
  const gear = lowpass();
  const airflow = new StereoPannerNode(context);
  const cabin = new GainNode(context);
  engine.connect(output);
  gear.connect(output);
  airflow.connect(output);
  cabin.connect(output);

  const mono = () =>
    new GainNode(context, {
      channelCount: 1,
      channelCountMode: "explicit",
    });
  const scatter = mono();
  const levels: AudioParam[] = [];
  let camera = -1;
  let resetAt = -Infinity;

  function path(input: AudioNode, bus: AudioNode, options: PannerOptions) {
    const node = new PannerNode(context, {
      panningModel: "HRTF",
      distanceModel: "inverse",
      rolloffFactor: 0.65,
      ...options,
    });
    const delay = new DelayNode(context, { maxDelayTime: 2.5 });
    const filter = lowpass();
    const level = new GainNode(context, { gain: 0 });
    levels.push(level.gain);
    input
      .connect(delay)
      .connect(filter)
      .connect(node)
      .connect(level)
      .connect(bus);
    let lastDelay = -1;

    return (
      frame: Float32Array,
      index: number,
      speed: number,
      now: number,
      cut: boolean,
      point?: number,
      leadTime = 0,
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
      const distance = Math.hypot(x, y, z);
      const traced = reflected || point !== undefined;
      const shadow = traced ? 0 : frame[shadows + source];
      const gain = traced ? frame[offset + 3] : 1 - 0.9 * shadow;
      if (!gain || distance >= node.maxDistance) {
        if (lastDelay >= 0) level.gain.setTargetAtTime(0, now, 0.025);
        lastDelay = -1;
        return;
      }
      const seconds = Math.min(
        delay.delayTime.maxValue,
        Math.max(0, distance / speed - leadTime),
      );
      const jump = cut || Math.abs(seconds - lastDelay) > 0.055;
      const at = jump && lastDelay >= 0 ? now + 0.012 : now;
      if (at > now) level.gain.setTargetAtTime(0, now, 0.002);
      const move = (param: AudioParam, value: number, tau = 0.025) => {
        if (jump) param.setValueAtTime(value, at);
        else param.setTargetAtTime(value, at, tau);
      };
      move(node.positionX, x);
      move(node.positionY, y);
      move(node.positionZ, z);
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
        move(node.orientationX, u);
        move(node.orientationY, v);
        move(node.orientationZ, w);
      }
      move(delay.delayTime, seconds, 0.065);
      const air = 19000 / (1 + distance * 0.005);
      const cutoff = traced ? frame[offset + 4] : 19000 * 0.065 ** shadow;
      move(
        filter.frequency,
        Math.min(air, cutoff, context.sampleRate * 0.48),
        0.05,
      );
      level.gain.setTargetAtTime(
        at < resetAt + seconds ? 0 : gain,
        at,
        jump ? 0.009 : 0.04,
      );
      lastDelay = seconds;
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
    if (direct.length <= mounted) {
      echoes.push(path(input, bus, properties));
      input.connect(scatter);
    }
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
  const apron = emitter(output, 130, {
    distanceModel: "linear",
    maxDistance: 570,
    rolloffFactor: 1,
  });
  const deck = emitter(output, 48, {
    distanceModel: "linear",
    maxDistance: 360,
    rolloffFactor: 1,
  });
  const walls = new GainNode(context);
  walls.connect(output);
  for (let i = 0; i < 4; i++)
    echoes.push(path(scatter, walls, { refDistance: 29 }));
  const paths = [...direct, ...echoes];

  function movingSource(refDistance: number, rolloffFactor: number) {
    const input = mono();
    const options = { refDistance, rolloffFactor };
    let dry: ReturnType<typeof path> | undefined;
    let wet: ReturnType<typeof path> | undefined;
    function update(
      frame: Float32Array,
      at: number,
      speed: number,
      cut: boolean,
      leadTime = 0,
    ) {
      if (!frame[at + 3]) return;
      const now = context.currentTime;
      dry ??= path(input, output, options);
      dry(frame, 0, speed, now, cut, at, leadTime);
      if (frame[at + 8]) wet ??= path(input, output, options);
      wet?.(frame, 0, speed, now, cut, at + 5, leadTime);
    }
    return { input, update };
  }

  const motor = movingSource(120, 0);
  const fire = movingSource(180, 0);
  const hostile = movingSource(600, 0);
  const flyby = movingSource(85, 0.45);
  let impact: Float32Array | undefined;
  let propagationSpeed = 340;

  function position(frame: Float32Array, view: number, kelvin: number) {
    const now = context.currentTime;
    const speed = Math.sqrt(1.4 * 287.05 * Math.max(200, kelvin));
    const cut = camera !== view;
    if (cut) walls.gain.setTargetAtTime(view === 1 ? 0.16 : 0.85, now, 0.03);
    for (let i = 0; i < paths.length; i++) paths[i](frame, i, speed, now, cut);
    motor.update(frame, points, speed, cut);
    fire.update(frame, points + pointSize, speed, cut);
    hostile.update(frame, points + 3 * pointSize, speed, cut);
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
    apron,
    deck,
    motor: motor.input,
    fire: fire.input,
    hostile: hostile.input,
    flyby,
    get impact() {
      return { paths: impact, speed: propagationSpeed };
    },
    position,
    reset() {
      camera = -1;
      impact = undefined;
      resetAt = context.currentTime;
      for (const level of levels) {
        level.cancelScheduledValues(resetAt);
        level.setTargetAtTime(0, resetAt, 0.003);
      }
    },
    exhaust: stereo(leftJet, rightJet),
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

function sampleLoop(
  context: AudioContext,
  buffer: AudioBuffer,
  seconds: number,
  bus: AudioNode,
) {
  const start = Math.round(0.15 * buffer.sampleRate);
  const end = start + Math.round(seconds * buffer.sampleRate);
  if (end >= buffer.length) throw new Error("Missing audio loop wrap");
  for (let channel = 0; channel < buffer.numberOfChannels; channel++) {
    blendWrap(buffer.getChannelData(channel), start, end);
  }
  const source = new AudioBufferSourceNode(context, {
    buffer,
    loop: true,
    loopStart: start / buffer.sampleRate,
    loopEnd: end / buffer.sampleRate,
  });
  const level = new GainNode(context, { gain: 0 });
  source.connect(level).connect(bus);
  source.start(0, source.loopStart + Math.random() * seconds);
  return { source, level };
}

async function loadMixer(
  context: AudioContext,
  scene: ReturnType<typeof spatialScene>,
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
      loadClip(context, name),
      variation && loadClip(context, variation[0]),
    ]);
    const main = sampleLoop(context, buffer, seconds, bus);
    const alternate =
      variation && other && sampleLoop(context, other, variation[1], bus);
    const motion = loopMotion();
    const drift = name === "turbine" || name === "compressor" ? 0.004 : 0.026;
    return (now: number, mix?: Mix) => {
      const layer = mix?.layers[name];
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

  const [loops, chirp, strut, lightoff, latch, joint, catapult, wire] =
    await Promise.all([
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
        loop("airfield", 19, apron),
        loop("deck", 15, deck, ["swell", 21.7, 0.97]),
        loop("taxi", 5, front),
        loop("runway", 7, mains),
        loop("scrub", 5, mains),
        loop("hydraulics", 3, body),
      ]),
      loadClip(context, "chirp"),
      loadClip(context, "strut"),
      loadClip(context, "lightoff"),
      loadClip(context, "latch"),
      loadClip(context, "joint"),
      loadClip(context, "catapult"),
      loadClip(context, "wire"),
    ]);
  const sounds = { chirp, strut, lightoff, latch, joint, catapult, wire };
  const buses = {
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
  return (mix?: Mix) => {
    const now = context.currentTime;
    if (mix) {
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
    for (const setLoop of loops) setLoop(now, mix);
  };
}

function cannonLoop(ctx: AudioContext, output: AudioNode) {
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
  return sampleLoop(ctx, buffer, 1, output);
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
    tone.connect(envelope).connect(output);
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
  const flameMotion = loopMotion();

  function blast(gain: number, rate: number) {
    const { paths, speed } = scene.impact;
    if (!paths) return;
    for (const at of [0, 5]) {
      if (!paths[at + 3]) continue;
      const [positionX, positionY, positionZ] = paths.subarray(at, at + 3);
      const distance = Math.hypot(positionX, positionY, positionZ);
      const source = new AudioBufferSourceNode(ctx, {
        buffer: impact,
        playbackRate: rate,
      });
      source
        .connect(
          new BiquadFilterNode(ctx, {
            type: "lowpass",
            frequency: Math.min(paths[at + 4], 15500 / (1 + distance / 550)),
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
        .connect(new GainNode(ctx, { gain: gain * paths[at + 3] }))
        .connect(output);
      active.add(source);
      source.onended = () => active.delete(source);
      source.start(ctx.currentTime + distance / speed);
    }
  }

  function play(
    buffer: AudioBuffer,
    gain: number,
    pan: number,
    rate = 1,
    distance = 0,
  ) {
    const source = new AudioBufferSourceNode(ctx, {
      buffer,
      playbackRate:
        buffer === lock ? rate : rate * (0.96 + 0.08 * Math.random()),
    });
    const filter = new BiquadFilterNode(ctx, {
      type: "lowpass",
      frequency: Math.min(ctx.sampleRate * 0.45, 15500 / (1 + distance / 550)),
      Q: -3,
    });
    source
      .connect(filter)
      .connect(new GainNode(ctx, { gain }))
      .connect(new StereoPannerNode(ctx, { pan }))
      .connect(buffer === launch || buffer === latch ? scene.body : output);
    active.add(source);
    source.onended = () => active.delete(source);
    source.start(ctx.currentTime + Math.min(0.52, distance / 1450));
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
        play(impact, 0.31, 0, 1.32, 440);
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
        const gain = 0.56 / Math.sqrt(1 + state.distance / 770);
        blast(gain, 0.94 + 0.12 * Math.random());
      }
    },
    reset() {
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
  const { base, falloff, crack, above } = thunderLevel;
  const distance = Math.hypot(across, Math.max(0, altitude - 1000));
  const cover = 1 - (1 - above) * aboveStorm(altitude);
  return {
    delay: distance / speedOfSound,
    gain: (cover * base) / (1 + distance / falloff),
    crack: cover * crack * Math.exp(-distance / 1300),
    cutoff: 280 + 4500 * Math.exp(-distance / 2600),
  };
}

async function weatherSounds(ctx: AudioContext, output: GainNode) {
  const [steady, patter, windClip, ...rolls] = await Promise.all(
    ["rain", "rain-glass", "wind", "thunder-1", "thunder-2", "thunder-3"].map(
      (name) => loadClip(ctx, name),
    ),
  );
  let roll = Math.floor(Math.random() * rolls.length);
  const muffle = new BiquadFilterNode(ctx, { type: "lowpass", Q: -3 });
  muffle.connect(output);
  const rain = sampleLoop(ctx, steady, 15, muffle);
  const glass = sampleLoop(ctx, patter, 11, muffle);
  const gale = sampleLoop(ctx, windClip, 17, muffle);
  const drops = loopMotion();
  const gusts = loopMotion();
  const active = new Set<AudioBufferSourceNode>();

  return {
    update(sky: Sky, altitude: number, speed: number, inside: boolean) {
      const now = ctx.currentTime;
      const falling = Math.sqrt(rainAt(sky.rain, altitude));
      const rush = unit(speed / 300);
      const rainMix = drops(now);
      const windMix = gusts(now);
      muffle.frequency.setTargetAtTime(inside ? 2400 : 5400, now, 0.15);
      rain.level.gain.setTargetAtTime(
        falling * rainMix.gain * (inside ? 0.072 : 0.22) * (1 - 0.28 * rush),
        now,
        0.4,
      );
      glass.level.gain.setTargetAtTime(
        falling * (inside ? 0.215 : 0.1) * (0.7 + 0.3 * rush),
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
      const air = windAt(sky, altitude);
      const wind = Math.hypot(air.north, air.east);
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
    thunder({ distance }: Strike, altitude: number, path: Float32Array) {
      const {
        delay,
        gain,
        crack: sharp,
        cutoff,
      } = thunderMix(distance, altitude);
      if (gain < 0.006 || !path[3]) return;
      const [positionX, positionY, positionZ, transmission, bandwidth] = path;
      const pan = new PannerNode(ctx, {
        panningModel: "HRTF",
        positionX,
        positionY,
        positionZ,
        rolloffFactor: 0,
      });
      const source = new AudioBufferSourceNode(ctx, {
        buffer: rolls[roll],
        playbackRate: 0.92 + 0.12 * Math.random(),
      });
      roll =
        (roll + 1 + Math.floor(Math.random() * (rolls.length - 1))) %
        rolls.length;
      const start = ctx.currentTime + delay;
      const level = new GainNode(ctx, { gain });
      level.gain.setValueAtTime(transmission * (gain + sharp), start);
      level.gain.setTargetAtTime(transmission * gain, start + 0.25, 0.45);
      source
        .connect(
          new BiquadFilterNode(ctx, {
            type: "lowpass",
            frequency: Math.min(cutoff, bandwidth),
            Q: -3,
          }),
        )
        .connect(level)
        .connect(pan)
        .connect(muffle);
      active.add(source);
      source.onended = () => active.delete(source);
      source.start(start);
    },
    silence() {
      const now = ctx.currentTime;
      rain.level.gain.setTargetAtTime(0, now, 0.012);
      glass.level.gain.setTargetAtTime(0, now, 0.012);
      gale.level.gain.setTargetAtTime(0, now, 0.012);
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
  private applyMix?: (mix?: Mix) => void;
  private impacts?: {
    water: Promise<AudioBuffer>;
    terrain: Promise<AudioBuffer>;
  };
  private impactSound?: AudioBufferSourceNode;
  private weatherMix?: Awaited<ReturnType<typeof weatherSounds>>;
  private flybySound?: AudioBuffer;
  private flybySource?: AudioBufferSourceNode;
  private heardPass = -1;
  private weaponsMix?: Awaited<ReturnType<typeof weaponSounds>>;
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
      this.applyMix?.();
      this.stopFlyby();
      this.proximity?.reset();
      this.weaponsMix?.reset();
      this.weatherMix?.silence();
      this.scene?.reset();
      this.suspendTimer = window.setTimeout(() => void ctx.suspend(), 70);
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
      this.impacts = {
        water: loadClip(ctx, "water-impact"),
        terrain: loadClip(ctx, "terrain-impact"),
      };
      const [apply, weapons, weather, terrain, pullUp, flyby] =
        await Promise.all([
          loadMixer(ctx, this.scene),
          weaponSounds(ctx, this.output, this.scene),
          weatherSounds(ctx, this.output),
          loadClip(ctx, "terrain-warning"),
          loadClip(ctx, "pull-up"),
          loadClip(ctx, "fighter-flyby"),
          this.impacts.water,
          this.impacts.terrain,
          this.resume(),
        ]);
      if (this.context === ctx) {
        this.flybySound = flyby;
        this.applyMix = apply;
        this.weaponsMix = weapons;
        this.weatherMix = weather;
        this.proximity = proximitySounds(ctx, this.output, terrain, pullUp);
      }
    } catch (error) {
      if (this.context !== ctx) return;
      this.close();
      throw error;
    }
  }

  update(flight: Flight, camera: number, alert = 0, trafficPan?: number) {
    if (!this.active) return;
    this.applyMix?.(flightMix(flight, camera, this.onDeck));
    this.proximity?.update(alert, trafficPan);
  }

  flyby(frame: Float32Array) {
    const ctx = this.context;
    const buffer = this.flybySound;
    if (
      !this.active ||
      !ctx ||
      !buffer ||
      !this.scene ||
      frame.length !== 4 + pointSize
    )
      return;
    const [pass, until, distance, speed, x, y, z] = frame;
    this.scene.flyby.update(
      frame,
      4,
      speedOfSound,
      pass !== this.heardPass,
      Math.hypot(x, y, z) / speedOfSound,
    );
    if (pass === this.heardPass) return;
    if (until > 2 || until < -0.5 || distance > 360) return;
    this.stopFlyby();
    this.heardPass = pass;
    const now = ctx.currentTime;
    const rate = 0.85 + 0.06 * Math.random() + unit(speed / 260) * 0.3;
    const peak = now + Math.max(0, until + distance / speedOfSound);
    const start = peak - 2.25 / rate;
    const source = new AudioBufferSourceNode(ctx, {
      buffer,
      playbackRate: rate,
    });
    const level = new GainNode(ctx, { gain: 0 });
    level.gain.linearRampToValueAtTime(1.1 / (1 + distance / 240), peak + 0.04);
    level.gain.setTargetAtTime(0, peak + 0.4, 0.68);
    source.connect(level).connect(this.scene.flyby.input);
    source.start(Math.max(now, start), Math.max(0, now - start) * rate);
    source.stop(peak + 3.4);
    this.flybySource = source;
  }

  private stopFlyby() {
    this.flybySource?.stop();
    this.flybySource = undefined;
    this.heardPass = -1;
  }

  weather(sky: Sky, flight: Flight, camera: number) {
    if (this.active)
      this.weatherMix?.update(sky, flight.altitude, flight.knots, camera === 1);
  }

  thunder(strike: Strike, altitude: number, path: Float32Array) {
    if (this.active) this.weatherMix?.thunder(strike, altitude, path);
  }

  resetWeather() {
    this.weatherMix?.reset();
  }

  get active() {
    return this.enabled && this.context?.state === "running";
  }

  position(frame: Float32Array, camera: number, kelvin: number) {
    if (!this.active || frame.length !== points + 4 * pointSize) return;
    this.onDeck = frame[surface] === 1;
    this.scene?.position(frame, camera, kelvin);
  }

  weapons(state: WeaponState, before?: WeaponState) {
    if (this.active && before) this.weaponsMix?.update(state, before);
  }

  reset() {
    this.stopFlyby();
    this.proximity?.reset();
    this.scene?.reset();
    this.weaponsMix?.reset();
    this.weatherMix?.reset();
    this.applyMix?.();
    this.stopImpact();
  }

  async impact(water: boolean, enabled: boolean) {
    this.proximity?.reset();
    this.applyMix?.();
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
    this.flybySound = undefined;
    this.impacts = undefined;
    this.applyMix = undefined;
  }
}
