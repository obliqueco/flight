// The time of day. A phase of 0 is sunrise, 0.25 noon, 0.5 sunset and 0.75
// midnight. Strata's world::daylight turns it into light.
export const daytimeConfig = {
  // Seconds from sunrise to sunset, and from sunset to sunrise.
  day: 480,
  night: 300,
  // Where the cycle begins, and where each fixed time holds.
  start: 0.13,
  // The cabin light is on between these phases.
  lamps: { from: 0.52, to: 0.98 },
  phases: { Dawn: 0.018, Day: 0.153, Sunset: 0.474, Night: 0.68 },
};

export const timeModes = [
  "Changing",
  "Dawn",
  "Day",
  "Sunset",
  "Night",
] as const;
export type TimeMode = (typeof timeModes)[number];

export class Clock {
  phase = daytimeConfig.start;
  private mode: TimeMode = "Changing";

  /** Move to a time at once. "Changing" begins in the morning. */
  choose(mode: TimeMode) {
    const { start, phases } = daytimeConfig;
    this.mode = mode;
    this.phase = mode === "Changing" ? start : phases[mode];
  }

  /** Whether it is dark enough for the lamps in the jet. */
  get dark() {
    const { from, to } = daytimeConfig.lamps;
    return this.phase > from && this.phase < to;
  }

  step(seconds: number) {
    if (this.mode !== "Changing") return;
    const { day, night } = daytimeConfig;
    const half = this.phase < 0.5 ? day : night;
    this.phase = (this.phase + (0.5 * seconds) / half) % 1;
  }
}
