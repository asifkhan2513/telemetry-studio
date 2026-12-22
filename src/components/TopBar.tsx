import type { Telemetry } from "../lib/useTelemetry";
import { clock, duration } from "../lib/format";

const INTERVALS = [
  { ms: 500, label: "500 ms" },
  { ms: 1000, label: "1 s" },
  { ms: 2000, label: "2 s" },
];

interface Props {
  telemetry: Telemetry;
  stalled: boolean;
  onInterval: (ms: number) => void;
  onPause: (paused: boolean) => void;
}

export function TopBar({ telemetry, stalled, onInterval, onPause }: Props) {
  const { snapshot, settings, error } = telemetry;
  const [status, tone] = error
    ? ["Error", "bg-crit"]
    : settings.paused
      ? ["Paused", "bg-warn"]
      : stalled
        ? ["Stalled", "bg-crit"]
        : snapshot
          ? ["Live", "bg-good"]
          : ["Starting", "bg-muted"];

  return (
    <header className="flex flex-wrap items-center gap-x-6 gap-y-2 border-b border-line bg-surface px-5 py-2.5">
      <div className="flex w-24 items-center gap-2" role="status">
        <span className={`h-2 w-2 rounded-full ${tone}`} />
        <span className="font-semibold">{status}</span>
      </div>
      <div className="text-muted">
        Updated <span className="text-ink">{snapshot ? clock(snapshot.timestampMs) : "never"}</span>
      </div>
      {snapshot?.uptimeSecs != null && (
        <div className="text-muted">
          Uptime <span className="text-ink">{duration(snapshot.uptimeSecs)}</span>
        </div>
      )}
      <div className="ml-auto flex items-center gap-3">
        <div role="group" aria-label="Sampling interval" className="flex rounded-md border border-line p-0.5">
          {INTERVALS.map(({ ms, label }) => (
            <button
              key={ms}
              type="button"
              aria-pressed={settings.intervalMs === ms}
              onClick={() => onInterval(ms)}
              className={`rounded px-2.5 py-1 ${settings.intervalMs === ms ? "bg-raised text-ink" : "text-muted hover:text-ink"}`}
            >
              {label}
            </button>
          ))}
        </div>
        <button
          type="button"
          onClick={() => onPause(!settings.paused)}
          className="w-22 rounded-md border border-line py-1.5 font-medium hover:bg-raised"
        >
          {settings.paused ? "Resume" : "Pause"}
        </button>
      </div>
    </header>
  );
}
