// Mirrors the serde output of src-tauri/src. Keep the two in step.

export interface CoreSample {
  name: string;
  usagePercent: number;
  frequencyMhz: number | null;
}

export interface LoadAverage {
  one: number;
  five: number;
  fifteen: number;
}

export interface ProcessSample {
  pid: number;
  name: string;
  /** 100 means one logical core fully busy. */
  cpuPercent: number;
  threads: number | null;
  residentBytes: number;
  virtualBytes: number;
}

export interface ProcessSummary {
  processCount: number;
  threadCount: number | null;
  threadCoverage: number;
  ownThreads: number | null;
  ownResidentBytes: number | null;
  ownVirtualBytes: number | null;
  top: ProcessSample[];
}

export interface CpuSnapshot {
  usagePercent: number;
  cores: CoreSample[];
  brand: string;
  physicalCores: number | null;
  loadAverage: LoadAverage | null;
  processes: ProcessSummary;
}

export type PressureLevel = "normal" | "elevated" | "critical";

export interface MemorySnapshot {
  totalBytes: number;
  usedBytes: number;
  freeBytes: number;
  availableBytes: number;
  swapTotalBytes: number;
  swapUsedBytes: number;
  pressure: { source: string; level: PressureLevel; reading: string } | null;
  details: { label: string; bytes: number; hint: string }[];
  cgroup: { limitBytes: number; freeBytes: number } | null;
}

export interface DiskDevice {
  name: string;
  mountPoint: string;
  fileSystem: string;
  kind: "HDD" | "SSD" | "Unknown";
  removable: boolean;
  readOnly: boolean;
  totalBytes: number;
  availableBytes: number;
  readBps: number;
  writeBps: number;
  totalReadBytes: number;
  totalWrittenBytes: number;
}

export interface NetworkInterface {
  name: string;
  kind: "physical" | "virtual" | "loopback";
  macAddress: string;
  addresses: string[];
  rxBps: number;
  txBps: number;
  totalRxBytes: number;
  totalTxBytes: number;
  errors: number;
}

export interface Snapshot {
  sequence: number;
  timestampMs: number;
  elapsedMs: number;
  uptimeSecs: number | null;
  cpu: CpuSnapshot;
  memory: MemorySnapshot;
  disks: { readBps: number; writeBps: number; devices: DiskDevice[] };
  network: {
    rxBps: number;
    txBps: number;
    totalRxBytes: number;
    totalTxBytes: number;
    interfaces: NetworkInterface[];
  };
}

export interface HistoryPoint {
  sequence: number;
  timestampMs: number;
  gap: boolean;
  cpu: number;
  cores: number[];
  loadOne: number | null;
  memoryPercent: number;
  swapPercent: number;
  diskReadBps: number;
  diskWriteBps: number;
  netRxBps: number;
  netTxBps: number;
}

export interface Settings {
  intervalMs: number;
  paused: boolean;
  historyCapacity: number;
}

export interface BackendError {
  code: string;
  message: string;
}

export interface Bootstrap {
  snapshot: Snapshot | null;
  history: HistoryPoint[];
  settings: Settings;
  error: BackendError | null;
}

export interface Sample {
  snapshot: Snapshot;
  point: HistoryPoint;
}

export type Field =
  | { status: "available"; value: string }
  | { status: "unavailable" }
  | { status: "permission_denied" };

export interface HardwareInfo {
  firmware: {
    vendor: Field;
    version: Field;
    release_date: Field;
    boot_mode: Field;
    secure_boot: Field;
  };
  board: { manufacturer: Field; product: Field; version: Field; serial: Field };
  machine: { manufacturer: Field; product: Field; serial: Field };
  os: { name: Field; kernel: Field; host_name: Field; arch: Field };
  source: string;
  notes: string[];
}
