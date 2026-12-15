/** 外挿を続ける上限 (秒)。これを超えて currentTime が進まなければ止まっているとみなす。 */
export const MAX_EXTRAPOLATION_SEC = 0.5;
/** 新しいサンプルが外挿値より少しだけ過去なら、後戻りさせずに追いつくのを待つ (秒)。 */
export const BACKSTEP_TOLERANCE_SEC = 0.25;

/**
 * コメント描画用の再生時計。
 *
 * vpos を Math.floor(currentTime * 100) で量子化すると、60Hz の画面では 1 フレームに
 * 1 vpos 進む時と 2 vpos 進む時が交互に来て、流れるコメントがガタついて見える。
 * 小数のまま渡し、currentTime の更新が粗いエンジン (WebKitGTK など) では直近の更新から
 * の経過時間を再生速度ぶん外挿して、毎フレーム滑らかに進む時刻を返す。
 */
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

  /**
   * @param raw video.currentTime (秒)
   * @param now performance.now() (ms)
   * @param playing 再生中で時刻が進んでいるはずか
   * @param rate 再生速度
   * @returns 描画に使う時刻 (秒)
   */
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
