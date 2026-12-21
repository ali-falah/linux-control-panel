import type { StructuredLogField } from './types';

export function formatTimestamp(us: string) {
  if (!us) return '';
  const date = new Date(parseInt(us) / 1000);
  return date.toLocaleDateString('en-US', { month: 'short', day: 'numeric' }) + ', ' +
    date.toLocaleTimeString('en-US', { hour12: true, hour: 'numeric', minute: '2-digit', second: '2-digit' });
}

export function getPriorityClass(prio: string | number) {
  const p = parseInt(prio as string);
  if (isNaN(p)) return 'log-info';
  if (p <= 3) return 'log-error';
  if (p === 4) return 'log-warn';
  if (p === 5 || p === 6) return 'log-info';
  return 'log-debug';
}

export function getPriorityLabel(prio: string | number): string {
  const p = parseInt(prio as string);
  switch(p) {
    case 0: return 'Emergency';
    case 1: return 'Alert';
    case 2: return 'Critical';
    case 3: return 'Error';
    case 4: return 'Warning';
    case 5: return 'Notice';
    case 6: return 'Info';
    case 7: return 'Debug';
    default: return 'Info';
  }
}

export function getStructuredLogFields(log: any): StructuredLogField[] {
  if (!log) return [];
  const fields = [
    { key: '_PID', label: 'Process ID (PID)', val: log._PID, desc: 'Target process PID' },
    { key: '_COMM', label: 'Command Name', val: log._COMM, desc: 'Executable command name' },
    { key: '_EXE', label: 'Executable Path', val: log._EXE, desc: 'Absolute binary path' },
    { key: '_CMDLINE', label: 'Command Line', val: log._CMDLINE, desc: 'Full arguments string' },
    { key: '_SYSTEMD_UNIT', label: 'Systemd Unit', val: log._SYSTEMD_UNIT, desc: 'Associated systemd service unit' },
    { key: '_SYSTEMD_CGROUP', label: 'CGroup Path', val: log._SYSTEMD_CGROUP, desc: 'Control group hierarchy path' },
    { key: '_TRANSPORT', label: 'Transport', val: log._TRANSPORT, desc: 'Origin transport (journal, stdout, syslog, kernel)' },
    { key: 'SYSLOG_IDENTIFIER', label: 'Syslog Identifier', val: log.SYSLOG_IDENTIFIER, desc: 'Identifier in syslog stream' },
    { key: '_UID', label: 'User ID (UID)', val: log._UID, desc: 'Process user ID' },
    { key: '_GID', label: 'Group ID (GID)', val: log._GID, desc: 'Process group ID' },
    { key: '__REALTIME_TIMESTAMP', label: 'Timestamp (μs)', val: log.__REALTIME_TIMESTAMP, desc: 'Realtime timestamp in microseconds' },
    { key: '_HOSTNAME', label: 'Hostname', val: log._HOSTNAME, desc: 'Origin host machine' },
    { key: '_BOOT_ID', label: 'Boot ID', val: log._BOOT_ID, desc: 'Unique system boot session ID' },
    { key: '_MACHINE_ID', label: 'Machine ID', val: log._MACHINE_ID, desc: 'Unique OS installation machine ID' },
  ];
  return fields.filter(f => f.val !== undefined && f.val !== null && String(f.val).trim() !== '');
}

export function sortIndicator(key: string, active: string, asc: boolean): string {
  return key === active ? (asc ? '▲' : '▼') : '↕';
}

export function ariaSort(key: string, active: string, asc: boolean): 'ascending' | 'descending' | 'none' {
  if (key !== active) return 'none';
  return asc ? 'ascending' : 'descending';
}
