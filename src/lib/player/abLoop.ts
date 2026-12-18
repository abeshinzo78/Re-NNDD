export type AbLoop = { in: number | null; out: number | null; enabled: boolean };

export function hasAbRange(ab: AbLoop): boolean {
  return ab.in != null && ab.out != null && ab.out > ab.in;
}

export function withAbPoint(ab: AbLoop, point: 'in' | 'out', time: number): AbLoop {
  const next: AbLoop = point === 'in' ? { ...ab, in: time } : { ...ab, out: time };
  return hasAbRange(next) ? next : { ...next, enabled: false };
}
