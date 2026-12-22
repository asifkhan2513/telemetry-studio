import { CoreStrip } from "../components/CoreStrip";
import { TimeChart } from "../components/TimeChart";
import { Meter, Panel, Readout, Sheet } from "../components/ui";
import { bytes, percent } from "../lib/format";
import type { ViewProps } from "./types";

export function CpuThreads({ snapshot, history, capacity, windowMs }: ViewProps) {
  const { cpu } = snapshot;
  const { processes, loadAverage } = cpu;
  const coreCount = Math.max(1, cpu.cores.length);
  const loadMax = Math.max(coreCount, ...history.map((p) => p.loadOne ?? 0));

  return (
    <Sheet>
      <Panel title={cpu.brand} aside={`${cpu.physicalCores ?? "Unknown"} physical, ${cpu.cores.length} logical cores`}>
        <div className="mb-3">
          <Readout size="text-5xl" value={percent(cpu.usagePercent)} label="Total utilization" />
        </div>
        <TimeChart
          label="Total CPU utilization"
          history={history}
          windowMs={windowMs}
          max={100}
          format={percent}
          series={[{ name: "CPU", color: "var(--color-read)", value: (p) => p.cpu }]}
        />
      </Panel>

      <Panel title="Per core">
        <ul className="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-x-6 gap-y-3">
          {cpu.cores.map((core, i) => (
            <li key={core.name || i}>
              <div className="mb-1 flex justify-between">
                <span className="text-muted">Core {i}</span>
                <span>{percent(core.usagePercent)}</span>
              </div>
              <Meter value={core.usagePercent} label={`Core ${i}`} />
              <div className="text-muted mt-1 text-[11px]">
                {core.frequencyMhz ? `${(core.frequencyMhz / 1000).toFixed(2)} GHz` : "Clock unavailable"}
              </div>
            </li>
          ))}
        </ul>
      </Panel>

      <Panel title="Core history">
        <CoreStrip history={history} capacity={capacity} />
      </Panel>

      <Panel title="Load average" className="col-span-12 xl:col-span-6" aside={loadAverage && `${coreCount} would fill every core`}>
        {loadAverage ? (
          <>
            <div className="mb-3 flex gap-8">
              <Readout value={loadAverage.one.toFixed(2)} label="1 minute" />
              <Readout value={loadAverage.five.toFixed(2)} label="5 minutes" />
              <Readout value={loadAverage.fifteen.toFixed(2)} label="15 minutes" />
            </div>
            <TimeChart
              label="One minute load average"
              history={history}
              windowMs={windowMs}
              max={loadMax}
              height={110}
              format={(v) => v.toFixed(2)}
              series={[{ name: "Load", color: "var(--color-read)", value: (p) => p.loadOne ?? 0 }]}
            />
          </>
        ) : (
          <p className="text-muted">Unavailable. This operating system does not report a load average.</p>
        )}
      </Panel>

      <Panel title="Threads" className="col-span-12 xl:col-span-6">
        <div className="mb-4 flex flex-wrap gap-x-8 gap-y-3">
          <Readout value={processes.threadCount?.toString() ?? "Unavailable"} label="Threads system-wide" />
          <Readout value={String(processes.processCount)} label="Processes" />
          <Readout value={processes.ownThreads?.toString() ?? "Unavailable"} label="This app's threads" />
        </div>
        {processes.threadCoverage < processes.processCount && (
          <p className="text-muted">
            Thread counts were readable for {processes.threadCoverage} of {processes.processCount} processes.
            The rest need elevated privileges or exited during sampling.
          </p>
        )}
      </Panel>

      <Panel title="Busiest processes" aside="100% is one full core. Refreshes every 2 s or slower.">
        <div className="selectable overflow-x-auto">
          <table>
            <thead>
              <tr>
                <th>Name</th>
                <th className="num">PID</th>
                <th className="num">CPU</th>
                <th className="num">Threads</th>
                <th className="num">Resident</th>
                <th className="num">Virtual</th>
              </tr>
            </thead>
            <tbody>
              {processes.top.map((p) => (
                <tr key={p.pid}>
                  <td className="max-w-64 truncate">{p.name}</td>
                  <td className="num">{p.pid}</td>
                  <td className="num">{percent(p.cpuPercent)}</td>
                  <td className="num">{p.threads ?? "Unavailable"}</td>
                  <td className="num">{bytes(p.residentBytes)}</td>
                  <td className="num">{bytes(p.virtualBytes)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Panel>
    </Sheet>
  );
}
