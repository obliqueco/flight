export const weatherConfig = {
  skies: {
    // Cloud cover, rainfall, mean wind, gust strength, lightning per minute.
    clear: { cover: 0, rain: 0, wind: 5, gust: 0.3, lightning: 0 },
    overcast: { cover: 0.7, rain: 0, wind: 9, gust: 1, lightning: 0 },
    rain: { cover: 0.86, rain: 0.5, wind: 13, gust: 2, lightning: 0 },
    storm: { cover: 1, rain: 1, wind: 21, gust: 5.5, lightning: 9 },
  },
  cycle: [
    ["clear", 100],
    ["overcast", 60],
    ["rain", 75],
    ["storm", 110],
    ["rain", 60],
    ["overcast", 50],
  ] as const,
  blend: 30,
  presetBlend: 20,
  // Ships and the runway face north. Keep the wind near the bow.
  windFrom: -0.3,
  wander: 0.35,
  wanderPeriod: 240,
  // Metres. Rain thins out between the cloud base and the middle of the layer.
  rainBase: 670,
  rainTop: 1675,
  // Storm winds and gusts fade to clear-sky levels between these altitudes.
  windBase: 1700,
  windTop: 2900,
  soak: 10,
  dry: 80,
  strikes: {
    gap: 2.5,
    near: 1800,
    limit: 17000,
  },
};

export const weatherModes = [
  "Changing",
  "Clear",
  "Overcast",
  "Rain",
  "Storm",
] as const;
export type WeatherMode = (typeof weatherModes)[number];
export type SkyName = keyof typeof weatherConfig.skies;

export interface Strike {
  /** Radians clockwise from the direction of flight. */
  offset: number;
  distance: number;
}

export interface Wind {
  north: number;
  east: number;
  gust: number;
  summit?: number;
}

function falloff(inner: number, outer: number, distance: number) {
  const t = Math.max(0, Math.min(1, (distance - inner) / (outer - inner)));
  return 1 - t * t * (3 - 2 * t);
}

const core: Float32Array = Float32Array.of(0, 0, 4600, weatherConfig.windTop);

export class Sky implements Wind {
  cover = 0;
  rain = 0;
  peakRain = 0;
  cellShare = 0;
  storm = 0;
  summit = weatherConfig.windTop;
  wet = 0;
  north = 0;
  east = 0;
  driftEast = 0;
  driftNorth = 0;
  gust = 0;
  name: SkyName = "clear";
  private lightning = 0;
  private mode: WeatherMode = "Changing";
  private stage = 0;
  private elapsed = weatherConfig.blend;
  private transition?: {
    name: SkyName;
    cover: number;
    rain: number;
    wind: number;
    gust: number;
    lightning: number;
    storm: number;
  };
  private meanGust = 0;
  private clock = 0;
  private quiet = 0;
  private random: () => number;

  constructor(random: () => number = Math.random) {
    this.random = random;
    this.sample();
  }

  /** Switch at once. "Changing" begins with clear skies. */
  choose(mode: WeatherMode, cell = core) {
    this.transition = undefined;
    this.mode = mode;
    this.stage = 0;
    this.elapsed = weatherConfig.blend;
    this.quiet = 0;
    this.sample(cell);
    this.wet = Math.min(1, this.peakRain * 2);
  }

  transitionTo(mode: WeatherMode) {
    if (mode === this.mode) return;
    this.transition = {
      name: this.name,
      cover: this.cover,
      rain: this.peakRain,
      wind: Math.hypot(this.driftNorth, this.driftEast),
      gust: this.meanGust,
      lightning: this.lightning,
      storm: this.storm,
    };
    this.mode = mode;
    this.stage = 0;
    this.elapsed = 0;
  }

  /** Advance the weather and report any lightning. */
  step(seconds: number, cell = core, heading = 0): Strike | undefined {
    const c = weatherConfig;
    this.clock += seconds;
    this.elapsed += seconds;
    if (this.transition && this.elapsed >= c.presetBlend) {
      this.elapsed += c.blend - c.presetBlend;
      this.transition = undefined;
    }
    while (this.mode === "Changing" && this.elapsed >= c.cycle[this.stage][1]) {
      this.elapsed -= c.cycle[this.stage][1];
      this.stage = (this.stage + 1) % c.cycle.length;
    }
    this.sample(cell);
    const change =
      this.peakRain > 0.02 ? (this.peakRain * 2) / c.soak : -1 / c.dry;
    this.wet = Math.max(0, Math.min(1, this.wet + change * seconds));
    this.quiet += seconds;
    if (
      this.quiet < c.strikes.gap ||
      this.random() >= (this.lightning * seconds) / 60
    )
      return;
    this.quiet = 0;
    const [east, north, radius] = cell;
    const angle = 2 * Math.PI * this.random();
    const reach = radius * 0.58 * Math.sqrt(this.random());
    const x = east + reach * Math.sin(angle);
    const y = north + reach * Math.cos(angle);
    const distance = Math.hypot(x, y);
    if (distance > c.strikes.limit) return;
    const bearing = Math.atan2(x, y) - heading;
    return {
      offset: Math.atan2(Math.sin(bearing), Math.cos(bearing)),
      distance: Math.max(c.strikes.near, distance),
    };
  }

  sample([east, north, radius, top, deck = 1, coreRain] = core) {
    const c = weatherConfig;
    const stages = c.cycle.length;
    const name =
      this.mode === "Changing"
        ? c.cycle[this.stage][0]
        : (this.mode.toLowerCase() as SkyName);
    const before =
      this.mode === "Changing"
        ? c.cycle[(this.stage + stages - 1) % stages][0]
        : name;
    const x = Math.min(
      1,
      this.elapsed / (this.transition ? c.presetBlend : c.blend),
    );
    const t = x * x * (3 - 2 * x);
    const from = this.transition ?? c.skies[before];
    const to = c.skies[name];
    const mix = (key: keyof typeof to) => from[key] + (to[key] - from[key]) * t;
    this.name = t < 0.5 ? (this.transition?.name ?? before) : name;
    this.cover = mix("cover");
    this.peakRain = mix("rain");
    this.lightning = mix("lightning");
    this.storm =
      (this.transition?.storm ?? Number(before === "storm")) * (1 - t) +
      Number(name === "storm") * t;
    const d = Math.hypot(east, north) / radius;
    const rain = coreRain ?? falloff(0.42, 1, d);
    const gust = falloff(0.48, 1.36, d);
    const shelter = this.storm * (1 - gust);
    const showers =
      Math.max(0, this.peakRain - c.skies.storm.rain * this.storm) /
      c.skies.rain.rain;
    const wet = showers + this.storm;
    this.cellShare = wet > 0 ? this.storm / wet : 0;
    this.rain =
      this.peakRain * (deck * (1 - this.cellShare) + rain * this.cellShare);
    this.summit =
      c.windTop + (top - c.windTop) * this.storm * falloff(0.2, 0.75, d);
    this.meanGust = mix("gust");
    this.gust = this.meanGust * (1 - shelter) + c.skies.clear.gust * shelter;
    const bearing =
      c.windFrom +
      c.wander * Math.sin((2 * Math.PI * this.clock) / c.wanderPeriod);
    const wind = mix("wind");
    const speed = wind + (c.skies.clear.wind - wind) * shelter;
    this.north = -speed * Math.cos(bearing);
    this.east = -speed * Math.sin(bearing);
    this.driftNorth = -wind * Math.cos(bearing);
    this.driftEast = -wind * Math.sin(bearing);
  }
}

/** Rainfall at this altitude. Above the clouds the air is dry. */
export function rainAt(rain: number, altitude: number) {
  const { rainBase, rainTop } = weatherConfig;
  const dry = (altitude - rainBase) / (rainTop - rainBase);
  return rain * (1 - Math.max(0, Math.min(1, dry)));
}

/** How far above the storm this altitude is, from 0 in it to 1 clear of it. */
export function aboveStorm(altitude: number, summit = weatherConfig.windTop) {
  const { windBase, windTop } = weatherConfig;
  const x = 1 + (altitude - summit) / (windTop - windBase);
  return Math.max(0, Math.min(1, x));
}

/** Wind at this altitude. Above the clouds it is as calm as on a clear day. */
export function windAt(
  { north, east, gust, summit }: Wind,
  altitude: number,
): Wind {
  const { skies } = weatherConfig;
  const above = aboveStorm(altitude, summit);
  const speed = Math.hypot(north, east);
  const calm = Math.min(1, skies.clear.wind / Math.max(speed, 0.001));
  const scale = 1 + (calm - 1) * above;
  return {
    north: north * scale,
    east: east * scale,
    gust: gust + (Math.min(gust, skies.clear.gust) - gust) * above,
  };
}

/** Smoothly wandering gusts, in units of the local gust strength. */
export class Gusts {
  readonly value = [0, 0, 0];
  private drive = [0, 0, 0];
  private random: () => number;

  constructor(random: () => number = Math.random) {
    this.random = random;
  }

  step(dt: number, seconds: number) {
    const k = Math.min(1, dt / seconds);
    for (let i = 0; i < 3; i++) {
      // Uniform noise has a variance of 1/3 and the second lag halves the
      // variance that is left, so this settles at a deviation of one.
      const kick = (2 * this.random() - 1) * Math.sqrt(12 * k);
      this.drive[i] += kick - this.drive[i] * k;
      this.value[i] += (this.drive[i] - this.value[i]) * k;
    }
    return this.value;
  }

  reset() {
    this.value.fill(0);
    this.drive.fill(0);
  }
}
