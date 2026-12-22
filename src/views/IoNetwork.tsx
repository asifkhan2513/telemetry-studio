import { TimeChart } from "../components/TimeChart";
import { Legend, Meter, Panel, Readout, Sheet } from "../components/ui";
import { bytes, niceByteMax, percent, rate, ratio } from "../lib/format";
import type { ViewProps } from "./types";

const READ_WRITE: [string, string][] = [
  ["Read", "var(--color-read)"],
  ["Write", "var(--color-write)"],
];
const RX_TX: [string, string][] = [
  ["Received", "var(--color-read)"],
  ["Sent", "var(--color-write)"],
];

export function IoNetwork({ snapshot, history, windowMs }: ViewProps) {
  const { disks, network } = snapshot;
  const diskMax = niceByteMax(Math.max(...history.map((p) => Math.max(p.diskReadBps, p.diskWriteBps)), 0));
  const netMax = niceByteMax(Math.max(...history.map((p) => Math.max(p.netRxBps, p.netTxBps)), 0));

  return (
    <Sheet>
      <Panel title="Disk throughput" aside={<Legend items={READ_WRITE} />}>
        <div className="mb-3 flex gap-8">
          <Readout value={rate(disks.readBps)} label="Read" />
          <Readout value={rate(disks.writeBps)} label="Write" />
        </div>
        <TimeChart
          label="Disk read and write"
          history={history}
          windowMs={windowMs}
          max={diskMax}
          format={rate}
          series={[
            { name: "Read", color: "var(--color-read)", value: (p) => p.diskReadBps },
            { name: "Write", color: "var(--color-write)", value: (p) => p.diskWriteBps },
          ]}
        />
      </Panel>

      <Panel title="Storage devices">
        {disks.devices.length === 0 ? (
          <p className="text-muted">No storage devices are visible to this app.</p>
        ) : (
          <div className="selectable overflow-x-auto">
            <table>
              <thead>
                <tr>
                  <th>Device</th>
                  <th>Mounted at</th>
                  <th>Type</th>
                  <th className="w-44">Space used</th>
                  <th className="num">Read</th>
                  <th className="num">Write</th>
                  <th className="num">Total read</th>
                  <th className="num">Total written</th>
                </tr>
              </thead>
              <tbody>
                {disks.devices.map((d) => {
                  const used = ratio(d.totalBytes - d.availableBytes, d.totalBytes);
                  return (
                    <tr key={`${d.name}:${d.mountPoint}`}>
                      <td className="max-w-40 truncate" title={d.name}>{d.name}</td>
                      <td className="max-w-48 truncate" title={d.mountPoint}>{d.mountPoint}</td>
                      <td>
                        {[d.kind === "Unknown" ? "" : d.kind, d.fileSystem, d.removable ? "removable" : "", d.readOnly ? "read-only" : ""]
                          .filter(Boolean)
                          .join(", ")}
                      </td>
                      <td>
                        <Meter value={used} label={`${d.name} space used`} />
                        <div className="text-muted text-[11px]">
                          {percent(used)} of {bytes(d.totalBytes)}
                        </div>
                      </td>
                      <td className="num">{rate(d.readBps)}</td>
                      <td className="num">{rate(d.writeBps)}</td>
                      <td className="num">{bytes(d.totalReadBytes)}</td>
                      <td className="num">{bytes(d.totalWrittenBytes)}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </Panel>

      <Panel title="Network throughput" aside={<Legend items={RX_TX} />}>
        <div className="mb-3 flex flex-wrap gap-x-8 gap-y-3">
          <Readout value={rate(network.rxBps)} label="Received" />
          <Readout value={rate(network.txBps)} label="Sent" />
          <Readout value={bytes(network.totalRxBytes)} label="Total received" />
          <Readout value={bytes(network.totalTxBytes)} label="Total sent" />
        </div>
        <TimeChart
          label="Network received and sent"
          history={history}
          windowMs={windowMs}
          max={netMax}
          format={rate}
          series={[
            { name: "Received", color: "var(--color-read)", value: (p) => p.netRxBps },
            { name: "Sent", color: "var(--color-write)", value: (p) => p.netTxBps },
          ]}
        />
      </Panel>

      <Panel title="Interfaces" aside="Totals above count physical interfaces only">
        <div className="selectable overflow-x-auto">
          <table>
            <thead>
              <tr>
                <th>Interface</th>
                <th>Kind</th>
                <th>Address</th>
                <th className="num">Received</th>
                <th className="num">Sent</th>
                <th className="num">Total received</th>
                <th className="num">Total sent</th>
                <th className="num">Errors</th>
              </tr>
            </thead>
            <tbody>
              {network.interfaces.map((n) => (
                <tr key={n.name}>
                  <td title={n.macAddress}>{n.name}</td>
                  <td>{n.kind}</td>
                  <td className="max-w-56 truncate" title={n.addresses.join("\n")}>{n.addresses[0] ?? "None"}</td>
                  <td className="num">{rate(n.rxBps)}</td>
                  <td className="num">{rate(n.txBps)}</td>
                  <td className="num">{bytes(n.totalRxBytes)}</td>
                  <td className="num">{bytes(n.totalTxBytes)}</td>
                  <td className="num">{n.errors}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Panel>
    </Sheet>
  );
}
