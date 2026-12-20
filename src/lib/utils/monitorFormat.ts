function pointX(index: number, length: number, width: number): number {
  return length <= 1 ? width : (index / (length - 1)) * width;
}

export function generateDynamicSparkline(data: number[], height: number, width: number): string {
  if (data.length === 0) return '';
  const maxVal = Math.max(...data, 1024);
  const points = data.map((val, i) => {
    const x = pointX(i, data.length, width);
    const y = height - (val / maxVal) * height;
    return `${x},${y}`;
  }).join(' ');
  return `M 0,${height} L ${points} L ${width},${height} Z`;
}

export function generateDynamicSparklineStroke(data: number[], height: number, width: number): string {
  if (data.length === 0) return '';
  const maxVal = Math.max(...data, 1024);
  return data.map((val, i) => {
    const x = pointX(i, data.length, width);
    const y = height - (val / maxVal) * height;
    return `${x},${y}`;
  }).join(' ');
}

export function generateSparkline(data: number[], height: number, width: number): string {
  if (data.length === 0) return '';
  const max = 100;
  const points = data.map((val, i) => {
    const x = pointX(i, data.length, width);
    const y = height - (val / max) * height;
    return `${x},${y}`;
  }).join(' ');
  return `M 0,${height} L ${points} L ${width},${height} Z`;
}

export function generateSparklineStroke(data: number[], height: number, width: number): string {
  if (data.length === 0) return '';
  const max = 100;
  return data.map((val, i) => {
    const x = pointX(i, data.length, width);
    const y = height - (val / max) * height;
    return `${x},${y}`;
  }).join(' ');
}

export function formatMonitorBytes(mb: number): string {
  if (mb < 1024) return `${mb.toFixed(0)} MB`;
  return `${(mb / 1024).toFixed(1)} GB`;
}

export function formatMonitorSpeed(bytesPerSec: number): string {
  if (bytesPerSec < 1024) return Math.round(bytesPerSec) + ' B/s';
  if (bytesPerSec < 1024 * 1024) return (bytesPerSec / 1024).toFixed(1) + ' KB/s';
  if (bytesPerSec < 1024 * 1024 * 1024) return (bytesPerSec / (1024 * 1024)).toFixed(1) + ' MB/s';
  return (bytesPerSec / (1024 * 1024 * 1024)).toFixed(1) + ' GB/s';
}
