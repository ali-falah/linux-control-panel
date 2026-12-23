import type { LucideIcon } from '@lucide/svelte';

export type NginxTab =
  | 'overview'
  | 'sites'
  | 'editor'
  | 'www'
  | 'logs'
  | 'analytics'
  | 'ssl';

export type NginxServiceAction = 'start' | 'stop' | 'restart' | 'reload';

export type NginxSiteSortKey = 'name' | 'ports' | 'status';

export interface NginxServiceActionItem {
  action: NginxServiceAction;
  label: string;
  danger: boolean;
  icon: LucideIcon;
}

export interface NginxInstallInfo {
  installed: boolean;
  version: string;
}

export interface NginxServiceStatus {
  active: boolean;
  status: string;
  since: string;
  sub_state: string;
}

export interface NginxTestResult {
  passed: boolean;
  output: string;
  timestamp: string;
  needs_admin: boolean;
}

export interface NginxSite {
  name: string;
  path: string;
  enabled: boolean;
  source: string;
  domains?: string[];
  ports?: string[];
  proxies?: string[];
  has_ssl?: boolean;
  access_log?: string | null;
  error_log?: string | null;
}

export interface NginxStats {
  sites_available: number;
  sites_enabled: number;
  sites_disabled: number;
}

export interface NginxConfigFile {
  name: string;
  path: string;
  source: string;
}

export interface NginxBackup {
  original_path: string;
  backup_path: string;
  timestamp: string;
  filename: string;
}

export interface WwwEntry {
  name: string;
  path: string;
  is_dir: boolean;
  size: number;
  modified: string;
  children: WwwEntry[];
}

export interface SslCert {
  domain: string;
  cert_path: string;
  expiry: string;
  days_until_expiry: number;
  status: string;
}

export interface NewSiteConfig {
  server_name: string;
  root_dir: string;
  port: number;
  is_proxy: boolean;
  proxy_url: string;
  index_file: string;
  enable_404: boolean;
  enable_50x: boolean;
}

export interface NginxLogAnalytics {
  total_requests: number;
  unique_ips: number;
  total_bytes_sent: number;
  status_2xx: number;
  status_3xx: number;
  status_4xx: number;
  status_5xx: number;
  success_rate: number;
  error_rate: number;
  top_ips: [string, number][];
  top_paths: [string, number][];
  top_referrers: [string, number][];
  top_user_agents: [string, number][];
  top_methods: [string, number][];
  hourly_traffic: [string, number][];
  sample_lines: number;
  first_entry: string;
  last_entry: string;
}

export interface Pm2ProxyItem {
  pm_id: number;
  name: string;
  status: string;
  pid?: number;
  script_path?: string;
  args?: string[];
  env_vars?: Record<string, string>;
}

export interface ParsedLogEntry {
  raw: string;
  type: 'access' | 'error' | 'generic';
  ip?: string;
  timestamp?: string;
  formattedTime?: string;
  date?: Date | null;
  method?: string;
  path?: string;
  httpVersion?: string;
  status?: number;
  statusCategory?: '2xx' | '3xx' | '4xx' | '5xx' | 'other';
  statusText?: string;
  bytes?: number;
  formattedSize?: string;
  referer?: string;
  userAgent?: string;
  clientBrowser?: string;
  logLevel?: 'error' | 'warn' | 'crit' | 'notice' | 'info' | 'alert' | 'emerg';
  errorMessage?: string;
  pid?: string;
}

export interface NginxDiffLine {
  type: 'add' | 'remove' | 'same';
  text: string;
}

export interface NginxLogStats {
  total: number;
  filteredTotal: number;
  count2xx: number;
  count3xx: number;
  count4xx: number;
  count5xx: number;
}
