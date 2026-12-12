// スクリーンショット保存のための補助関数。

/** 保存するファイル名: 「タイトル[動画ID]分-秒.png」 (ファイル名に使えない文字は _ に置き換える) */
export function screenshotFileName(title: string, videoId: string, timeSec: number): string {
  const mm = String(Math.floor(timeSec / 60)).padStart(2, '0');
  const ss = String(Math.floor(timeSec % 60)).padStart(2, '0');
  const base = title ? title.replace(/[/\\?%*:|"<>]/g, '_').slice(0, 80) : 'screenshot';
  return `${base}[${videoId || 'no-id'}]${mm}-${ss}.png`;
}

/** frameW×frameH の画像を縦横比を保ったまま w×h に収めるときの描画サイズ */
export function containSize(
  frameW: number,
  frameH: number,
  w: number,
  h: number,
): { dw: number; dh: number } {
  const vr = frameW / frameH;
  const cr = w / h;
  if (vr > cr) return { dw: w, dh: Math.round(w / vr) };
  return { dw: Math.round(h * vr), dh: h };
}

/** 映像を描いたキャンバスが真っ白 (透明) でないか。縮小して不透明な画素があるかで判定する */
export function canvasHasRenderedVideoPixels(canvas: HTMLCanvasElement): boolean {
  const probe = document.createElement('canvas');
  probe.width = 8;
  probe.height = 8;
  const probeCtx = probe.getContext('2d', { willReadFrequently: true });
  if (!probeCtx) return false;
  probeCtx.drawImage(canvas, 0, 0, probe.width, probe.height);
  const { data } = probeCtx.getImageData(0, 0, probe.width, probe.height);
  for (let i = 3; i < data.length; i += 4) {
    if (data[i] !== 0) return true;
  }
  return false;
}
