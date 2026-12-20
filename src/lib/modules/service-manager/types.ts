export interface ServiceUnit {
  name: string;
  load_state: string;
  active_state: string;
  sub_state: string;
  description: string;
  unit_file_state: string;
  is_protected?: boolean;
  protection_level?: string;
  protection_reason?: string;
}

export type ServiceAction =
  | 'start'
  | 'stop'
  | 'restart'
  | 'enable'
  | 'disable'
  | 'mask'
  | 'unmask'
  | 'reload';

export interface UnitDeps {
  requires: string[];
  wants: string[];
  after: string[];
  before: string[];
}

export interface AutostartEntry {
  name: string;
  exec: string;
  comment: string;
  enabled: boolean;
  file_path: string;
  icon: string | null;
}

export interface BlameEntry {
  time_ms: number;
  time_str: string;
  name: string;
  unit_type: string;
  is_service: boolean;
  is_protected: boolean;
  protection_level: string;
  protection_reason: string | null;
}

export interface BootTimeBreakdown {
  firmware_ms: number;
  firmware_str: string;
  loader_ms: number;
  loader_str: string;
  kernel_ms: number;
  kernel_str: string;
  initrd_ms: number;
  initrd_str: string;
  userspace_ms: number;
  userspace_str: string;
  total_ms: number;
  total_str: string;
  target_reached_str: string;
  raw_summary: string;
}

export interface CriticalChainEntry {
  line: string;
  unit: string;
  active_at: string;
  duration: string;
  depth: number;
}
