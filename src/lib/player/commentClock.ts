export const MAX_EXTRAPOLATION_SEC = 0.5;
export const BACKSTEP_TOLERANCE_SEC = 0.25;

export class CommentClock {
  private anchorMedia = NaN;
  private anchorPerf = 0;
  private lastRaw = NaN;
  private lastOut = NaN;

  reset(): void {
    this.anchorMedia = NaN;
    this.anchorPerf = 0;
    this.lastRaw = NaN;
    this.lastOut = NaN;
  }

  sample(raw: number, now: number, playing: boolean, rate: number): number {
    if (!Number.isFinite(raw)) return raw;
    if (!playing || !Number.isFinite(rate) || rate <= 0) {
      this.reset();
      this.lastOut = raw;
      return raw;
    }
    if (raw !== this.lastRaw || !Number.isFinite(this.anchorMedia)) {
      this.lastRaw = raw;
      this.anchorMedia = raw;
      this.anchorPerf = now;
    }
    let t = this.anchorMedia + ((now - this.anchorPerf) / 1000) * rate;
    t = Math.min(t, this.lastRaw + MAX_EXTRAPOLATION_SEC * rate);
    if (
      Number.isFinite(this.lastOut) &&
      t < this.lastOut &&
      this.lastOut - t < BACKSTEP_TOLERANCE_SEC
    ) {
      t = this.lastOut;
    }
    this.lastOut = t;
    return t;
  }
}
