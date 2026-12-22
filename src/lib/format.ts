const UNITS = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];

export function bytes(value: number): string {
  let v = Math.max(0, value);
  let i = 0;
  while (v >= 1024 && i < UNITS.length - 1) {
    v /= 1024;
    i += 1;
  }
  return `${v.toFixed(i === 0 || v >= 100 ? 0 : 1)} ${UNITS[i]}`;
}

export const rate = (value: number) => `${bytes(value)}/s`;
export const percent = (value: number) => `${value.toFixed(1)}%`;
export const ratio = (part: number, whole: number) =>
  whole > 0 ? (part / whole) * 100 : 0;

export function duration(seconds: number): string {
  const d = Math.floor(seconds / 86400);
  const h = Math.floor((seconds % 86400) / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  return d > 0 ? `${d}d ${h}h ${m}m` : h > 0 ? `${h}h ${m}m` : `${m}m`;
}

export function clock(timestampMs: number): string {
  return new Date(timestampMs).toLocaleTimeString([], { hour12: false });
}

/** A round axis maximum at or above `value`, in binary units. */
export function niceByteMax(value: number): number {
  let step = 1024;
  while (step < value) step *= 2;
  return step;
}
