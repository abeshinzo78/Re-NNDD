function storageKey(videoId: string): string {
  return `resume:${videoId}`;
}

export function readResumePosition(videoId: string): number {
  try {
    return Number(localStorage.getItem(storageKey(videoId))) || 0;
  } catch {
    return 0;
  }
}

export function writeResumePosition(videoId: string, seconds: number): void {
  try {
    localStorage.setItem(storageKey(videoId), String(Math.floor(seconds)));
  } catch {
    /* ignore */
  }
}
