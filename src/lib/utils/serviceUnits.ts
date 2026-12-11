import type { ServiceAction, ServiceUnit } from '../modules/service-manager/types';

/**
 * systemd's `UnitFileState` covers more than "enabled" / "disabled".
 * Several states cannot be toggled with `systemctl enable|disable` at all,
 * so the UI has to present them differently instead of offering an action
 * that systemd would reject.
 */
export type UnitBootState = 'enabled' | 'enabled-runtime' | 'disabled' | 'unavailable';

export function bootEnableState(unitFileState: string | null | undefined): UnitBootState {
  switch (unitFileState) {
    case 'enabled':
      return 'enabled';
    case 'enabled-runtime':
      return 'enabled-runtime';
    case 'static':
    case 'indirect':
    case 'generated':
    case 'alias':
    case 'transient':
    case 'masked':
    case 'masked-runtime':
    case 'bad':
      return 'unavailable';
    default:
      return 'disabled';
  }
}

export const SERVICE_ACTION_LABELS: Record<ServiceAction, string> = {
  start: 'Start',
  stop: 'Stop',
  restart: 'Restart',
  enable: 'Enable',
  disable: 'Disable',
  mask: 'Mask',
  unmask: 'Unmask',
  reload: 'Reload',
};

/** Protected units are never offered for bulk selection, even by "select all". */
export function selectableUnitNames(units: readonly Pick<ServiceUnit, 'name' | 'is_protected'>[]): string[] {
  return units.filter(unit => !unit.is_protected).map(unit => unit.name);
}

const HIGH_IMPACT_CONSEQUENCES: Partial<Record<ServiceAction, string>> = {
  stop: 'A stop interrupts running processes and dependent services until they are started again.',
  restart: 'A system-scope restart briefly interrupts dependent services and active connections.',
  mask: 'A masked unit cannot start, including automatically at the next boot, until it is unmasked.',
};

/** Every bulk action is confirmed; high-impact ones are flagged as dangerous. */
export function bulkActionConfirmation(
  action: ServiceAction,
  names: readonly string[],
  userScope: boolean,
): { title: string; message: string; danger: boolean } {
  const count = names.length;
  const noun = `service${count === 1 ? '' : 's'}`;
  const danger = action === 'stop' || action === 'mask' || (action === 'restart' && !userScope);
  const consequence = danger ? `\n\nWARNING: ${HIGH_IMPACT_CONSEQUENCES[action]}` : '';
  return {
    title: `Confirm Bulk ${SERVICE_ACTION_LABELS[action]} (${count})`,
    message:
      `Are you sure you want to ${action} ${count} selected ${noun} on the current page?\n\n` +
      `${names.map(name => `• ${name}`).join('\n')}${consequence}`,
    danger,
  };
}
