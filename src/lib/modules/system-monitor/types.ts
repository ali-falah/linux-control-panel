export type MonitorTab = 'resources' | 'network' | 'processes';
export type ConsumerMetric = 'cpu' | 'mem';
export type ProcessFilter = 'all' | 'mine' | 'system' | 'high-cpu';
export type ProcessSortKey = 'pid' | 'name' | 'user' | 'cpu' | 'mem' | 'rss';
export type ConnectionFilter = 'all' | 'listen' | 'estab' | 'external';
export type ConnectionSortKey = 'protocol' | 'local' | 'remote' | 'state' | 'pid' | 'process';

export interface MonitorStats {
  cpu_percent: number;
  cpu_per_core?: number[];
  cpu_cores: number;
  ram_used_mb: number;
  ram_total_mb: number;
  ram_percent: number;
  swap_used_mb: number;
  swap_total_mb: number;
  swap_percent: number;
  uptime_seconds: number;
  load_1: number;
  load_5: number;
  load_15: number;
}

export interface ProcessInfo {
  pid: number;
  ppid: number;
  name: string;
  cmdline: string;
  cpu_percent: number;
  mem_percent: number;
  mem_rss_mb: number;
  state: string;
  user: string;
  uid: number;
  owned?: boolean;
  threads: number;
}

export interface ProcessTreeRow {
  process: ProcessInfo;
  depth: number;
  hasChildren: boolean;
  childrenCount: number;
  isExpanded: boolean;
}

export interface DiskIoInfo {
  device: string;
  read_bytes: number;
  write_bytes: number;
}

export interface DiskSpeed {
  readSpeed: number;
  writeSpeed: number;
}

export interface NetworkTrafficInfo {
  interface: string;
  rx_bytes: number;
  tx_bytes: number;
}

export interface NetworkSpeed {
  rxSpeed: number;
  txSpeed: number;
}

export interface NetworkInterfaceInfo {
  name: string;
  ip4: string | null;
  ip6: string | null;
  is_up: boolean;
  iface_type: string;
  mac: string | null;
}

export interface ActiveConnectionInfo {
  protocol: string;
  local_address: string;
  remote_address: string;
  state: string;
  process_name: string;
  pid: number | null;
  local_host: string;
  local_port: number | null;
  remote_host: string;
  remote_port: number | null;
  remote_is_loopback: boolean;
  remote_is_external: boolean;
}
