import type { HistoryPoint, Snapshot } from "../types/telemetry";

export interface ViewProps {
  snapshot: Snapshot;
  history: HistoryPoint[];
  capacity: number;
  windowMs: number;
}
