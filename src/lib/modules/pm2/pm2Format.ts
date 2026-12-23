export function stripAnsi(value: string): string {
  return value
    .replace(/\u001b\[[0-?]*[ -/]*[@-~]/g, '')
    .replace(/\u001b\][^\u0007]*(?:\u0007|\u001b\\)/g, '')
    // Some log files have had the ESC byte removed but keep the SGR codes.
    .replace(/\[\d{1,3}(?:;\d{1,3})*m/g, '');
}

export function formatBytes(bytes: number): string {
  if (!bytes || bytes === 0) return '0 B';
  const k = 1024;
  const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return parseFloat((bytes / Math.pow(k, i)).toFixed(1)) + ' ' + sizes[i];
}

export function formatUptime(uptimeMs?: number): string {
  if (!uptimeMs) return '–';
  const now = Date.now();
  const diff = Math.max(0, Math.floor((now - uptimeMs) / 1000));
  if (diff < 60) return `${diff}s`;
  if (diff < 3600) return `${Math.floor(diff / 60)}m ${diff % 60}s`;
  const hours = Math.floor(diff / 3600);
  const mins = Math.floor((diff % 3600) / 60);
  if (hours < 24) return `${hours}h ${mins}m`;
  const days = Math.floor(hours / 24);
  return `${days}d ${hours % 24}h`;
}

export function formatRelativeTime(unixSeconds?: number | null): string {
  if (!unixSeconds) return 'never';
  const seconds = Math.max(0, Math.floor(Date.now() / 1000) - unixSeconds);
  if (seconds < 10) return 'just now';
  if (seconds < 60) return `${seconds}s ago`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  return `${Math.floor(hours / 24)}d ago`;
}

export function sparklinePoints(
  values: number[],
  width: number,
  height: number,
  maximum?: number
): string {
  if (values.length < 2) return '';
  const ceiling = maximum && maximum > 0 ? maximum : Math.max(...values, 1);
  return values
    .map((value, index) => {
      const x = (index / (values.length - 1)) * width;
      const y = height - Math.min(1, Math.max(0, value / ceiling)) * height;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(' ');
}

export function parseMemoryLimit(value?: string | null): number | null {
  if (!value) return null;
  const match = value.trim().match(/^(\d+(?:\.\d+)?)\s*([KMG])?$/i);
  if (!match) return null;
  const unit = (match[2] || 'M').toUpperCase();
  const factor = unit === 'G' ? 1024 ** 3 : unit === 'M' ? 1024 ** 2 : unit === 'K' ? 1024 : 1;
  return Math.round(parseFloat(match[1]) * factor);
}

export function memoryLimitLabel(value?: string | null): string {
  const bytes = parseMemoryLimit(value);
  return bytes ? formatBytes(bytes) : '';
}

export function envIsSensitive(key: string): boolean {
  return /(SECRET|TOKEN|PASSWORD|PASSWD|PRIVATE|CREDENTIAL|AUTH|API[_-]?KEY|ACCESS[_-]?KEY|(^|_)KEY($|_))/i.test(
    key
  );
}

export function formatActivityTime(time: number): string {
  return new Date(time).toLocaleTimeString([], {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  });
}

const PORT_ENV_KEYS = ['PORT', 'port', 'APP_PORT', 'SERVER_PORT', 'HTTP_PORT'] as const;

function isValidPort(raw: string | undefined): string | null {
  if (!raw) return null;
  const trimmed = raw.trim();
  if (!/^\d+$/.test(trimmed)) return null;
  const num = Number(trimmed);
  if (num < 1 || num > 65535) return null;
  return String(num);
}

/**
 * Best-effort local port extraction from a PM2 process's env vars or CLI args.
 * Single source of truth shared by PM2 Manager and Nginx Manager.
 */
export function extractPm2Port(proc: {
  env_vars?: Record<string, string>;
  args?: string[];
}): string | null {
  if (proc.env_vars) {
    for (const key of PORT_ENV_KEYS) {
      const port = isValidPort(proc.env_vars[key]);
      if (port) return port;
    }
  }
  if (proc.args && proc.args.length > 0) {
    for (let i = 0; i < proc.args.length; i++) {
      const arg = proc.args[i];
      const eqMatch = arg.match(/^(?:--port|-p)=(\d+)$/);
      if (eqMatch) {
        const port = isValidPort(eqMatch[1]);
        if (port) return port;
      }
      if ((arg === '--port' || arg === '-p') && i + 1 < proc.args.length) {
        const port = isValidPort(proc.args[i + 1]);
        if (port) return port;
      }
    }
  }
  return null;
}

/**
 * Extracts the port from a loopback proxy_pass target (127.0.0.1, localhost, [::1]).
 */
export function extractLocalProxyPort(target: string): string | null {
  const match = target.match(/(?:https?:\/\/)?(?:127\.0\.0\.1|localhost|\[::1\]):(\d+)/i);
  return match ? isValidPort(match[1]) : null;
}
