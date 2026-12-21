export interface ProcessItem {
  pid: number;
  name: string;
  cpu_percent: number;
  mem_percent?: number;
  memory_percent?: number;
  mem_rss_mb?: number;
  user: string;
  cmdline?: string;
  status?: string;
  owned?: boolean;
}

export interface ServiceDaemon {
  name: string;
  label: string;
  status: 'active' | 'inactive' | 'failed' | 'unknown';
  subState: string;
}

export interface NeedsAttentionItem {
  id: string;
  severity: 'critical' | 'warning';
  label: string;
  value: string;
  checkedAt: string;
  /** Short imperative label for the primary button */
  actionLabel: string;
  /** One sentence telling the user what to do about it */
  guidance: string;
  /** Where the problem is actually fixed (remediation) */
  action: () => void;
  /** The journal entries that prove this problem (diagnosis) */
  logFilter?: { search?: string; unit?: string; priority?: string; boot?: boolean };
}

export interface AttentionSummary {
  list: NeedsAttentionItem[];
  top: NeedsAttentionItem | null;
  count: number;
  severity: 'critical' | 'warning';
}

export interface DashboardLogEntry {
  time: string;
  service: string;
  level: string;
  message: string;
}

/** A Recent Events row: the newest occurrence plus how many repeats it stands for. */
export type GroupedLogEntry = DashboardLogEntry & { count: number };

export interface StorageDetail {
  title: string;
  device: string;
  mount?: string;
  fs_type?: string;
  total_gb: number;
  used_gb: number;
  free_gb: number;
  percent: number;
}

export interface StorageContextItem {
  title: string;
  mount: string;
  device: string;
  fs_type?: string;
  used_gb: number;
  total_gb: number;
}

export interface FootprintContextItem {
  title: string;
  size: string;
  type: 'flatpak' | 'rpm';
}

export interface WatchdogUnit {
  name: string;
  description: string;
  active_state: string;
}

export interface DiskMount {
  mount: string;
  device: string;
  fs_type?: string;
  used_gb: number;
  total_gb: number;
  free_gb: number;
  percent?: number;
}

export interface NetworkInterfaceSummary {
  name: string;
  ip4?: string | null;
  ip6?: string | null;
}
