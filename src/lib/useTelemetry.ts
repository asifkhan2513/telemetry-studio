import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import type {
  BackendError,
  Bootstrap,
  HistoryPoint,
  Sample,
  Settings,
  Snapshot,
} from "../types/telemetry";

export interface Telemetry {
  snapshot: Snapshot | null;
  history: HistoryPoint[];
  settings: Settings;
  error: BackendError | null;
}

const INITIAL: Telemetry = {
  snapshot: null,
  history: [],
  settings: { intervalMs: 1000, paused: false, historyCapacity: 180 },
  error: null,
};

function toError(value: unknown): BackendError {
  if (typeof value === "object" && value !== null && "message" in value) {
    return value as BackendError;
  }
  return { code: "ipc", message: String(value) };
}

/** Sequence numbers make this safe when an event and the bootstrap overlap. */
function merge(a: HistoryPoint[], b: HistoryPoint[], cap: number) {
  const bySequence = new Map([...a, ...b].map((p) => [p.sequence, p]));
  return [...bySequence.values()].sort((x, y) => x.sequence - y.sequence).slice(-cap);
}

export function useTelemetry() {
  const [state, setState] = useState<Telemetry>(INITIAL);

  useEffect(() => {
    let alive = true;
    const unlisten: (() => void)[] = [];

    async function connect() {
      // Subscribe before reading the backlog so no sample falls in between.
      unlisten.push(
        await listen<Sample>("telemetry://sample", ({ payload }) => {
          setState((s) => ({
            ...s,
            snapshot: payload.snapshot,
            history: merge(s.history, [payload.point], s.settings.historyCapacity),
            error: null,
          }));
        }),
        await listen<BackendError>("telemetry://error", ({ payload }) => {
          setState((s) => ({ ...s, error: payload }));
        }),
      );
      const boot = await invoke<Bootstrap>("get_bootstrap");
      if (!alive) return;
      setState((s) => ({
        snapshot:
          (s.snapshot?.sequence ?? 0) >= (boot.snapshot?.sequence ?? 0)
            ? s.snapshot
            : boot.snapshot,
        history: merge(boot.history, s.history, boot.settings.historyCapacity),
        settings: boot.settings,
        error: boot.error,
      }));
    }

    connect()
      .catch((e) => alive && setState((s) => ({ ...s, error: toError(e) })))
      .finally(() => {
        if (!alive) unlisten.forEach((off) => off());
      });

    return () => {
      alive = false;
      unlisten.forEach((off) => off());
    };
  }, []);

  const apply = useCallback(async (command: string, args: Record<string, unknown>) => {
    try {
      const settings = await invoke<Settings>(command, args);
      setState((s) => ({ ...s, settings, error: null }));
    } catch (e) {
      setState((s) => ({ ...s, error: toError(e) }));
    }
  }, []);

  return {
    ...state,
    setIntervalMs: (intervalMs: number) => apply("set_sampling_interval", { intervalMs }),
    setPaused: (paused: boolean) => apply("set_paused", { paused }),
  };
}
