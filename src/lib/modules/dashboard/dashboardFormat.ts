export function generateSparklinePath(data: number[], width = 80, height = 20): string {
  if (!data || data.length < 2) return `M 0 ${height / 2} L ${width} ${height / 2}`;
  const min = Math.min(...data);
  const max = Math.max(...data) || 1;
  const range = (max - min) || 1;
  const pts = data.map((val, idx) => {
    const x = (idx / (data.length - 1)) * width;
    const y = height - ((val - min) / range) * (height - 6) - 3;
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  });
  return `M ${pts.join(' L ')}`;
}

export function formatStorageBytes(gb: number): string {
  if (!gb || gb <= 0) return '0 B';
  if (gb < 1.0) {
    const mb = gb * 1024;
    return `${mb.toFixed(0)} MB`;
  }
  return `${gb.toFixed(1)} GB`;
}

export function formatAppSize(bytes: number): string {
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function formatShortDate(raw: string): string {
  if (!raw) return '—';
  try {
    const d = new Date(raw);
    if (!isNaN(d.getTime())) {
      const datePart = d.toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: 'numeric' });
      const timePart = d.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit', hour12: false });
      return `${datePart}, ${timePart}`;
    }
  } catch {}
  const cleaned = raw.replace(/^[A-Za-z]{3}\s+/, '').replace(/(:\d{2})\s*(AM|PM).*/i, '');
  return cleaned || '—';
}

export function formatCheckedAt(date: Date | null): string {
  // Minute precision — the dashboard refreshes every few seconds, so
  // second-level timestamps would churn on every tick.
  return date
    ? `Checked ${date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`
    : 'Check time unavailable';
}

/** Capacity colour ramp — matches the attention thresholds (85% / 92%). */
export function diskSeverityClass(percent: number): string {
  if (percent > 92) return 'is-critical';
  if (percent > 85) return 'is-warning';
  return '';
}
