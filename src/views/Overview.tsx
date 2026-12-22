import { CoreStrip } from "../components/CoreStrip";
import { TimeChart } from "../components/TimeChart";
import { Legend, Meter, Panel, Readout, Sheet } from "../components/ui";
import { bytes, niceByteMax, percent, rate, ratio } from "../lib/format";
import type { ViewProps } from "./types";

export function Overview({ snapshot, history, capacity, windowMs }: ViewProps) {
  const { cpu, memory, disks, network } = snapshot;
  const used = ratio(memory.usedBytes, memory.totalBytes);
  const diskMax = niceByteMax(Math.max(...history.map((p) => Math.max(p.diskReadBps, p.diskWriteBps)), 0));
  const netMax = niceByteMax(Math.max(...history.map((p) => Math.max(p.netRxBps, p.netTxBps)), 0));

  return (
    <Sheet>
      <Panel title="Cores over time" aside={`${cpu.cores.length} logical cores`}>
        <div className="flex flex-col gap-5 lg:flex-row">
          <div className="flex shrink-0 gap-8 lg:w-44 lg:flex-col lg:gap-5">
            <Readout size="text-6xl" value={percent(cpu.usagePercent)} label="CPU in use" />
            <Readout
              size="text-2xl"
              value={cpu.loadAverage ? cpu.loadAverage.one.toFixed(2) : "Unavailable"}
              label="Load, 1 minute"
            />
          </div>
          <div className="min-w-0 flex-1">
            <CoreStrip history={history} capacity={capacity} />
          </div>
        </div>
      </Panel>

      <Panel title="Memory" aside={`${bytes(memory.totalBytes)} total`} className="col-span-12 xl:col-span-6">
        <Readout value={bytes(memory.usedBytes)} label={`${percent(used)} in use, ${bytes(memory.availableBytes)} available`} />
        <div className="my-3">
          <Meter value={used} label="Memory in use" />
        </div>
        <TimeChart
          label="Memory in use"
          history={history}
          windowMs={windowMs}
          max={100}
          height={110}
          format={percent}
          series={[{ name: "In use", color: "var(--color-read)", value: (p) => p.memoryPercent }]}
        />
      </Panel>

      <Panel title="Processor" aside={cpu.brand} className="col-span-12 xl:col-span-6">
        <div className="mb-3 flex flex-wrap gap-x-8 gap-y-3">
          <Readout value={String(cpu.processes.processCount)} label="Processes" />
          <Readout value={cpu.processes.threadCount?.toString() ?? "Unavailable"} label="Threads" />
        </div>
        <TimeChart
          label="Total CPU utilization"
          history={history}
          windowMs={windowMs}
          max={100}
          height={126}
          format={percent}
          series={[{ name: "CPU", color: "var(--color-read)", value: (p) => p.cpu }]}
        />
      </Panel>

      <Panel
        title="Disk throughput"
        aside={<Legend items={[["Read", "var(--color-read)"], ["Write", "var(--color-write)"]]} />}
        className="col-span-12 xl:col-span-6"
      >
        <div className="mb-3 flex gap-8">
          <Readout size="text-2xl" value={rate(disks.readBps)} label="Read" />
          <Readout size="text-2xl" value={rate(disks.writeBps)} label="Write" />
        </div>
        <TimeChart
          label="Disk read and write"
          history={history}
          windowMs={windowMs}
          max={diskMax}
          height={110}
          format={rate}
          series={[
            { name: "Read", color: "var(--color-read)", value: (p) => p.diskReadBps },
            { name: "Write", color: "var(--color-write)", value: (p) => p.diskWriteBps },
          ]}
        />
      </Panel>

      <Panel
        title="Network throughput"
        aside={<Legend items={[["Received", "var(--color-read)"], ["Sent", "var(--color-write)"]]} />}
        className="col-span-12 xl:col-span-6"
      >
        <div className="mb-3 flex gap-8">
          <Readout size="text-2xl" value={rate(network.rxBps)} label="Received" />
          <Readout size="text-2xl" value={rate(network.txBps)} label="Sent" />
        </div>
        <TimeChart
          label="Network received and sent"
          history={history}
          windowMs={windowMs}
          max={netMax}
          height={110}
          format={rate}
          series={[
            { name: "Received", color: "var(--color-read)", value: (p) => p.netRxBps },
            { name: "Sent", color: "var(--color-write)", value: (p) => p.netTxBps },
          ]}
        />
      </Panel>
    </Sheet>
  );
}
