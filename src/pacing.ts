const floor = 0.6;
const window = 45;
const fastest = 1000 / 240;

/**
 * Lowers the render scale when the GPU makes frames miss the display refresh.
 * GPU time alone cannot decide this: an underused GPU lowers its clock until
 * light work nearly fills the frame.
 */
export class Pacing {
  scale = 1;
  private refresh = 1000 / 60;
  private faster = 0;
  private duration = 0;
  private frames = 0;
  private missed = 0;
  private work = 0;
  private timed = 0;
  private overBudget = 0;
  private clean = 0;
  private patience = 4;
  private raised = false;

  get highRefresh() {
    return this.refresh < 1000 / 120;
  }

  /** Frame intervals from an idle page reveal the display's refresh period. */
  calibrate(intervals: number[]) {
    if (intervals.length < 8) return;
    const sorted = [...intervals].sort((a, b) => a - b);
    const typical = sorted[Math.floor(sorted.length * 0.25)];
    this.refresh = Math.min(1000 / 60, Math.max(fastest, typical));
    this.restart();
  }

  restart() {
    this.faster = this.duration = 0;
    this.frames = this.missed = this.work = this.timed = this.overBudget = 0;
  }

  /** Takes a frame interval and GPU milliseconds, or zero if unmeasured. */
  update(interval: number, gpu: number) {
    if (interval <= 0) return this.scale;
    if (interval >= 250) {
      this.restart();
      return this.scale;
    }
    if (interval < this.refresh * 0.92 && this.refresh > fastest) {
      this.duration += interval;
      if (++this.faster === 8) {
        this.refresh = Math.max(fastest, this.duration / this.faster);
        this.restart();
      }
    } else {
      this.faster = this.duration = 0;
    }
    this.frames++;
    if (interval > this.refresh * 1.4) this.missed++;
    if (gpu > 0) {
      this.work += gpu;
      this.timed++;
      const load = gpu / this.refresh;
      this.overBudget = Math.max(
        0,
        this.overBudget + (load > 1.3 ? 2 : load > 1.02 ? 1 : -1),
      );
    }
    // A slow frame with an idle GPU is script work, which fewer pixels won't fix.
    const heavy = !this.timed || this.work / this.timed > this.refresh * 0.6;
    const late = this.missed >= 2;
    if (this.frames >= 5 && heavy && (late || this.overBudget >= 5)) {
      if (this.raised) this.patience = Math.min(64, this.patience * 2);
      this.scale = Math.max(floor, this.scale * 0.87);
      this.clean = 0;
      this.raised = false;
    } else if (this.frames < window) {
      return this.scale;
    } else if (this.missed || (heavy && this.overBudget > 1)) {
      this.clean = 0;
    } else if (++this.clean >= this.patience && this.scale < 1) {
      this.scale = Math.min(1, this.scale + 0.06);
      this.clean = 0;
      this.raised = true;
    }
    this.restart();
    return this.scale;
  }
}
