import { TimeChart } from "../components/TimeChart";
import { Legend, Meter, Panel, Readout, Sheet } from "../components/ui";
import { bytes, percent, ratio } from "../lib/format";
import type { PressureLevel } from "../types/telemetry";
import type { ViewProps } from "./types";

const LEVEL: Record<PressureLevel, { name: string; dot: string }> = {
  normal: { name: "Normal", dot: "bg-good" },
  elevated: { name: "Elevated", dot: "bg-warn" },
  critical: { name: "Critical", dot: "bg-crit" },
};

export function Memory({ snapshot, history, windowMs }: ViewProps) {
  const { memory, cpu } = snapshot;
  const used = ratio(memory.usedBytes, memory.totalBytes);
  const swap = ratio(memory.swapUsedBytes, memory.swapTotalBytes);

  return (
    <Sheet>
      <Panel
        title="Memory and swap history"
        aside={<Legend items={[["RAM", "var(--color-read)"], ["Swap", "var(--color-write)"]]} />}
      >
        <div className="mb-4 flex flex-wrap gap-x-10 gap-y-3">
          <Readout size="text-5xl" value={bytes(memory.usedBytes)} label={`Used of ${bytes(memory.totalBytes)}`} />
          <Readout value={bytes(memory.availableBytes)} label="Available to new programs" />
          <Readout value={bytes(memory.freeBytes)} label="Completely free" />
        </div>
        <TimeChart
          label="RAM and swap in use"
          history={history}
          windowMs={windowMs}
          max={100}
          height={180}
          format={percent}
          series={[
            { name: "RAM", color: "var(--color-read)", value: (p) => p.memoryPercent },
            { name: "Swap", color: "var(--color-write)", value: (p) => p.swapPercent },
          ]}
        />
      </Panel>

      <Panel title="Allocation" className="col-span-12 xl:col-span-6">
        <div className="space-y-4">
          <div>
            <div className="mb-1.5 flex justify-between">
              <span>RAM</span>
              <span>{percent(used)}</span>
            </div>
            <Meter value={used} label="RAM in use" />
          </div>
          <div>
            <div className="mb-1.5 flex justify-between">
              <span>Swap</span>
              <span>
                {memory.swapTotalBytes
                  ? `${bytes(memory.swapUsedBytes)} of ${bytes(memory.swapTotalBytes)}`
                  : "None configured"}
              </span>
            </div>
            <Meter value={swap} tone="bg-write" label="Swap in use" />
          </div>
          {memory.cgroup && (
            <p className="text-muted">
              A control group limits this process to {bytes(memory.cgroup.limitBytes)}, with{" "}
              {bytes(memory.cgroup.freeBytes)} free.
            </p>
          )}
        </div>
      </Panel>

      <Panel title="Pressure" className="col-span-12 xl:col-span-6">
        {memory.pressure ? (
          <>
            <div className="mb-2 flex items-center gap-2.5">
              <span className={`h-3 w-3 rounded-full ${LEVEL[memory.pressure.level].dot}`} />
              <span className="readout text-3xl">{LEVEL[memory.pressure.level].name}</span>
            </div>
            <p>{memory.pressure.reading}</p>
            <p className="text-muted mt-1">{memory.pressure.source}</p>
          </>
        ) : (
          <p className="text-muted">Unavailable. The operating system exposes no pressure signal here.</p>
        )}
      </Panel>

      <Panel title="Reported by the operating system" className="col-span-12 xl:col-span-7">
        {memory.details.length ? (
          <table>
            <tbody>
              {memory.details.map((d) => (
                <tr key={d.label}>
                  <td>{d.label}</td>
                  <td className="num">{bytes(d.bytes)}</td>
                  <td className="text-muted !whitespace-normal pl-3">{d.hint}</td>
                </tr>
              ))}
            </tbody>
          </table>
        ) : (
          <p className="text-muted">No additional counters are collected on this platform.</p>
        )}
      </Panel>

      <Panel title="This app's address space" className="col-span-12 xl:col-span-5">
        <div className="flex gap-8">
          <Readout
            value={cpu.processes.ownResidentBytes == null ? "Unavailable" : bytes(cpu.processes.ownResidentBytes)}
            label="Resident in RAM"
          />
          <Readout
            value={cpu.processes.ownVirtualBytes == null ? "Unavailable" : bytes(cpu.processes.ownVirtualBytes)}
            label="Virtual, reserved"
          />
        </div>
        <p className="text-muted mt-3">
          Covers the backend process only. The webview may run in separate processes.
        </p>
      </Panel>
    </Sheet>
  );
}
