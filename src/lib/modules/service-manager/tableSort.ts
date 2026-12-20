export function sortIndicator(key: string, active: string, asc: boolean): string {
  return key === active ? (asc ? '↑' : '↓') : '↕';
}

export function ariaSort(key: string, active: string, asc: boolean): 'ascending' | 'descending' | 'none' {
  if (key !== active) return 'none';
  return asc ? 'ascending' : 'descending';
}
