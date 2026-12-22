import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { Panel, Sheet } from "../components/ui";
import type { Field, HardwareInfo } from "../types/telemetry";

function Value({ field, secret }: { field: Field; secret?: boolean }) {
  const [shown, setShown] = useState(false);
  if (field.status === "unavailable") return <span className="text-muted">Unavailable</span>;
  if (field.status === "permission_denied") {
    return <span className="text-warn">Needs elevated privileges</span>;
  }
  if (!secret) return <span className="selectable break-all">{field.value}</span>;
  return (
    <button type="button" onClick={() => setShown(!shown)} className="underline-offset-2 hover:underline">
      {shown ? <span className="selectable">{field.value}</span> : "Show"}
    </button>
  );
}

function Rows({ title, rows }: { title: string; rows: [string, Field, boolean?][] }) {
  return (
    <Panel title={title} className="col-span-12 lg:col-span-6">
      <dl>
        {rows.map(([label, field, secret]) => (
          <div key={label} className="grid grid-cols-[9rem_1fr] gap-3 border-b border-line py-2">
            <dt className="text-muted">{label}</dt>
            <dd>
              <Value field={field} secret={secret} />
            </dd>
          </div>
        ))}
      </dl>
    </Panel>
  );
}

export function Hardware() {
  const [info, setInfo] = useState<HardwareInfo | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    setError(null);
    invoke<HardwareInfo>("get_hardware_info")
      .then(setInfo)
      .catch((e: { message?: string }) => setError(e.message ?? String(e)));
  }, []);
  useEffect(load, [load]);

  if (error) {
    return (
      <div className="p-5">
        <p className="text-crit mb-3">Could not read hardware information: {error}</p>
        <button type="button" onClick={load} className="rounded-md border border-line px-3 py-1.5">
          Try again
        </button>
      </div>
    );
  }
  if (!info) return <p className="text-muted p-5">Reading firmware information…</p>;
  const { firmware, board, machine, os } = info;

  return (
    <Sheet>
      <Rows
        title="BIOS and UEFI"
        rows={[
          ["Vendor", firmware.vendor],
          ["Version", firmware.version],
          ["Release date", firmware.release_date],
          ["Boot mode", firmware.boot_mode],
          ["Secure boot", firmware.secure_boot],
        ]}
      />
      <Rows
        title="Motherboard"
        rows={[
          ["Manufacturer", board.manufacturer],
          ["Model", board.product],
          ["Revision", board.version],
          ["Serial number", board.serial, true],
        ]}
      />
      <Rows
        title="Computer"
        rows={[
          ["Manufacturer", machine.manufacturer],
          ["Model", machine.product],
          ["Serial number", machine.serial, true],
        ]}
      />
      <Rows
        title="Operating system"
        rows={[
          ["Name", os.name],
          ["Kernel", os.kernel],
          ["Host name", os.host_name],
          ["Architecture", os.arch],
        ]}
      />
      <Panel title="Source" aside={info.source}>
        <ul className="text-muted space-y-1">
          {info.notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      </Panel>
    </Sheet>
  );
}
