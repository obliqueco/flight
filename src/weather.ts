// The sky over the whole map. Speeds are m/s and times are seconds.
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
  // Most lightning lands ahead, where it can be seen. From above the clouds it
  // has to be farther away to stay in view, so its distance grows with height.
  strikes: {
    gap: 2.5,
    near: 1800,
    far: 7500,
    ahead: 0.85,
    spread: 0.55,
    above: 2000,
    reach: 1.1,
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
}

export class Sky implements Wind {
  cover = 0;
  rain = 0;
  wet = 0;
  north = 0;
  east = 0;
  gust = 0;
  name: SkyName = "clear";
  private lightning = 0;
  private mode: WeatherMode = "Changing";
  private stage = 0;
  private elapsed = weatherConfig.blend;
  private clock = 0;
  private quiet = 0;
  private random: () => number;

  constructor(random: () => number = Math.random) {
    this.random = random;
    this.blend();
  }

  /** Switch at once. "Changing" begins with clear skies. */
  choose(mode: WeatherMode) {
    this.mode = mode;
    this.stage = 0;
    this.elapsed = weatherConfig.blend;
    this.blend();
    this.wet = Math.min(1, this.rain * 2);
  }

  /** Advance the weather and report any lightning. */
  step(seconds: number, altitude = 0): Strike | undefined {
    const c = weatherConfig;
    this.clock += seconds;
    this.elapsed += seconds;
    if (this.mode === "Changing" && this.elapsed >= c.cycle[this.stage][1]) {
      this.elapsed -= c.cycle[this.stage][1];
      this.stage = (this.stage + 1) % c.cycle.length;
    }
    this.blend();
    const change = this.rain > 0.02 ? (this.rain * 2) / c.soak : -1 / c.dry;
    this.wet = Math.max(0, Math.min(1, this.wet + change * seconds));
    this.quiet += seconds;
    if (
      this.quiet < c.strikes.gap ||
      this.random() >= (this.lightning * seconds) / 60
    )
      return;
    this.quiet = 0;
    const { near, far, ahead, spread, above, reach: rise, limit } = c.strikes;
    const lift = rise * Math.max(0, altitude - above);
    const reach = this.random() < ahead ? spread : Math.PI;
    return {
      offset: (2 * this.random() - 1) * reach,
      distance: Math.min(limit, near + (far - near) * this.random() + lift),
    };
  }

  private blend() {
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
    const x = Math.min(1, this.elapsed / c.blend);
    const t = x * x * (3 - 2 * x);
    const [from, to] = [c.skies[before], c.skies[name]];
    const mix = (key: keyof typeof to) => from[key] + (to[key] - from[key]) * t;
    this.name = t < 0.5 ? before : name;
    this.cover = mix("cover");
    this.rain = mix("rain");
    this.gust = mix("gust");
    this.lightning = mix("lightning");
    const bearing =
      c.windFrom +
      c.wander * Math.sin((2 * Math.PI * this.clock) / c.wanderPeriod);
    this.north = -mix("wind") * Math.cos(bearing);
    this.east = -mix("wind") * Math.sin(bearing);
  }
}

/** Rainfall at this altitude. Above the clouds the air is dry. */
export function rainAt(rain: number, altitude: number) {
  const { rainBase, rainTop } = weatherConfig;
  const dry = (altitude - rainBase) / (rainTop - rainBase);
  return rain * (1 - Math.max(0, Math.min(1, dry)));
}

/** How far above the storm this altitude is, from 0 in it to 1 clear of it. */
export function aboveStorm(altitude: number) {
  const { windBase, windTop } = weatherConfig;
  const x = (altitude - windBase) / (windTop - windBase);
  return Math.max(0, Math.min(1, x));
}

/** Wind at this altitude. Above the clouds it is as calm as on a clear day. */
export function windAt({ north, east, gust }: Wind, altitude: number): Wind {
  const { skies } = weatherConfig;
  const above = aboveStorm(altitude);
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
