import { useEffect, useState } from "react";
import { TopBar } from "./components/TopBar";
import { percent, rate, ratio } from "./lib/format";
import { useTelemetry } from "./lib/useTelemetry";
import type { Snapshot } from "./types/telemetry";
import { CpuThreads } from "./views/CpuThreads";
import { Hardware } from "./views/Hardware";
import { IoNetwork } from "./views/IoNetwork";
import { Memory } from "./views/Memory";
import { Overview } from "./views/Overview";

const VIEWS = [
  { id: "overview", name: "Overview", live: () => "" },
  { id: "cpu", name: "CPU and threads", live: (s: Snapshot) => percent(s.cpu.usagePercent) },
  { id: "memory", name: "Memory", live: (s: Snapshot) => percent(ratio(s.memory.usedBytes, s.memory.totalBytes)) },
  { id: "hardware", name: "BIOS and hardware", live: () => "" },
  {
    id: "io",
    name: "Disk and network",
    live: (s: Snapshot) => `Network ${rate(s.network.rxBps + s.network.txBps)}`,
  },
] as const;

type ViewId = (typeof VIEWS)[number]["id"];

/** True when a running sampler has been silent for several intervals. */
function useStalled(timestampMs: number | undefined, intervalMs: number, paused: boolean) {
  const [stalled, setStalled] = useState(false);
  useEffect(() => {
    setStalled(false);
    if (paused || timestampMs === undefined) return;
    const timer = window.setTimeout(() => setStalled(true), Math.max(5000, intervalMs * 3));
    return () => window.clearTimeout(timer);
  }, [timestampMs, intervalMs, paused]);
  return stalled;
}

export default function App() {
  const telemetry = useTelemetry();
  const { snapshot, history, settings, error } = telemetry;
  const [view, setView] = useState<ViewId>("overview");
  const stalled = useStalled(snapshot?.timestampMs, settings.intervalMs, settings.paused);

  const props = snapshot && {
    snapshot,
    history,
    capacity: settings.historyCapacity,
    windowMs: settings.historyCapacity * settings.intervalMs,
  };

  return (
    <div className="flex h-full">
      <nav aria-label="Sections" className="flex w-52 shrink-0 flex-col border-r border-line bg-canvas py-3">
        <h1 className="px-4 pb-4 text-base font-semibold [font-stretch:80%]">Telemetry Studio</h1>
        {VIEWS.map((v) => (
          <button
            key={v.id}
            type="button"
            aria-current={view === v.id ? "page" : undefined}
            onClick={() => setView(v.id)}
            className={`border-l-2 px-4 py-2.5 text-left ${view === v.id ? "border-read bg-surface" : "text-muted hover:text-ink border-transparent"}`}
          >
            <span className="block font-medium">{v.name}</span>
            {v.id !== "overview" && (
              <span className="text-muted block text-[11px]">{snapshot ? v.live(snapshot) : ""}</span>
            )}
          </button>
        ))}
        {snapshot && (
          <p className="text-muted mt-auto px-4 text-[11px]">
            History keeps the last {settings.historyCapacity} samples.
          </p>
        )}
      </nav>

      <div className="flex min-w-0 flex-1 flex-col">
        <TopBar telemetry={telemetry} stalled={stalled} onInterval={telemetry.setIntervalMs} onPause={telemetry.setPaused} />
        {error && (
          <div role="alert" className="border-b border-line bg-surface px-5 py-2 text-crit">
            {error.message}
          </div>
        )}
        <main className="min-h-0 flex-1 overflow-y-auto">
          {view === "hardware" ? (
            <Hardware />
          ) : !props ? (
            <p className="text-muted p-5">Taking the first sample…</p>
          ) : view === "overview" ? (
            <Overview {...props} />
          ) : view === "cpu" ? (
            <CpuThreads {...props} />
          ) : view === "memory" ? (
            <Memory {...props} />
          ) : (
            <IoNetwork {...props} />
          )}
        </main>
      </div>
    </div>
  );
}
