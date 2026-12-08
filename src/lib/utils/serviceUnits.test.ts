import { describe, expect, it } from 'vitest';
import { bootEnableState, bulkActionConfirmation, selectableUnitNames } from './serviceUnits';

describe('bootEnableState', () => {
  it('treats persistent and runtime enablement as enabled', () => {
    expect(bootEnableState('enabled')).toBe('enabled');
    expect(bootEnableState('enabled-runtime')).toBe('enabled-runtime');
  });

  it('marks states systemd cannot enable as unavailable', () => {
    for (const state of [
      'static',
      'indirect',
      'generated',
      'alias',
      'transient',
      'masked',
      'masked-runtime',
      'bad',
    ]) {
      expect(bootEnableState(state)).toBe('unavailable');
    }
  });

  it('falls back to disabled for disabled and unknown states', () => {
    expect(bootEnableState('disabled')).toBe('disabled');
    expect(bootEnableState('')).toBe('disabled');
    expect(bootEnableState(null)).toBe('disabled');
    expect(bootEnableState(undefined)).toBe('disabled');
    expect(bootEnableState('some-future-state')).toBe('disabled');
  });
});

describe('selectableUnitNames', () => {
  it('excludes protected units from bulk selection', () => {
    const units = [
      { name: 'ssh.service', is_protected: false },
      { name: 'systemd-logind.service', is_protected: true },
      { name: 'nginx.service' },
    ];
    expect(selectableUnitNames(units)).toEqual(['ssh.service', 'nginx.service']);
  });
});

describe('bulkActionConfirmation', () => {
  const names = ['alpha.service', 'beta.service'];

  it('lists the exact units, action and count for a non-destructive action', () => {
    const result = bulkActionConfirmation('start', names, false);
    expect(result.danger).toBe(false);
    expect(result.title).toContain('Start');
    expect(result.message).toContain('start 2 selected services on the current page');
    for (const name of names) expect(result.message).toContain(name);
  });

  it('marks stop, mask and system-scope restart as dangerous with a consequence', () => {
    for (const [action, userScope] of [['stop', false], ['mask', false], ['restart', false]] as const) {
      const result = bulkActionConfirmation(action, names, userScope);
      expect(result.danger).toBe(true);
      expect(result.message).toContain('WARNING:');
      for (const name of names) expect(result.message).toContain(name);
    }
  });

  it('does not flag user-scope restart as dangerous', () => {
    expect(bulkActionConfirmation('restart', names, true).danger).toBe(false);
  });
});
