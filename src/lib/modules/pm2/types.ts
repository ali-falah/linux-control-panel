export interface Pm2SystemStatus {
  installed: boolean;
  version?: string;
  node_version?: string;
  npm_version?: string;
  pm2_home: string;
  daemon_running: boolean;
  executable_path?: string;
}

export interface Pm2Process {
  pm_id: number;
  name: string;
  pid?: number;
  status: string;
  cpu: number;
  memory: number;
  uptime?: number;
  restarts: number;
  unstable_restarts: number;
  exec_mode: string;
  instances: number;
  watch: boolean;
  script_path: string;
  cwd: string;
  out_log_path: string;
  err_log_path: string;
  node_args: string[];
  args: string[];
  env_vars: Record<string, string>;
  version?: string;
  created_at?: number;
  namespace?: string;
  interpreter?: string;
  node_version?: string;
  max_memory_restart?: string;
  is_module?: boolean;
}

export interface Pm2DumpInfo {
  exists: boolean;
  modified?: number | null;
  size: number;
}

export type Pm2ActivityTone = 'info' | 'success' | 'warning' | 'error';

export interface Pm2Activity {
  id: number;
  time: number;
  title: string;
  detail?: string;
  tone: Pm2ActivityTone;
  pmId?: number;
  kind: string;
}

export interface ProcessSnapshot {
  name: string;
  status: string;
  restarts: number;
  unstable: number;
}

export interface Pm2EcosystemFile {
  path: string;
  name: string;
  size: number;
  modified: string;
  app_names: string[];
}

export interface Pm2StartupStatus {
  is_enabled: boolean;
  unit_exists: boolean;
  unit_file_state: string;
  systemctl_available: boolean;
  service_name?: string;
  user: string;
  startup_command_hint: string;
}

export interface Pm2LogFileInfo {
  name: string;
  size: number;
  modified?: number | null;
}

export interface Pm2LogOverview {
  directory: string;
  total_size: number;
  files: Pm2LogFileInfo[];
  hidden_files?: number;
  logrotate_installed: boolean;
  logrotate_version?: string | null;
}

export interface Pm2SavedDumpApp {
  name: string;
  namespace: string;
  script_path: string;
  cwd: string;
  exec_mode: string;
  instances: number;
  watch: boolean;
  max_memory_restart?: string;
  args: string[];
  env_vars: Record<string, string>;
  saved_status: string;
  is_currently_running: boolean;
  current_pm_id?: number;
  created_at?: number;
}

export interface ParsedLogLine {
  lineNumber: number;
  raw: string;
  level: 'error' | 'warn' | 'info';
  timestamp?: string;
  context?: string;
  message: string;
}

export interface Pm2ActivityEvent {
  id: number;
  time: number;
  title: string;
  detail?: string;
  tone: Pm2ActivityTone;
  pmId?: number;
  kind: string;
}

export interface Pm2StarterPreset {
  name: string;
  label: string;
}
