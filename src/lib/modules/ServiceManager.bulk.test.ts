// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, waitFor, within } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import ServiceManager from './ServiceManager.svelte';
import { uiStore } from '../stores/ui.svelte.ts';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const invokeMock = vi.mocked(invoke);
const actionName = (args: unknown): string | undefined => (args as { name?: string } | null)?.name;

const units = [
  {
    name: 'alpha.service', load_state: 'loaded', active_state: 'active', sub_state: 'running',
    description: 'Alpha', unit_file_state: 'enabled',
  },
  {
    name: 'beta.service', load_state: 'loaded', active_state: 'active', sub_state: 'running',
    description: 'Beta', unit_file_state: 'enabled',
  },
  {
    name: 'systemd-core.service', load_state: 'loaded', active_state: 'active', sub_state: 'running',
    description: 'Core', unit_file_state: 'enabled', is_protected: true, protection_level: 'critical',
  },
];

afterEach(() => {
  cleanup();
  uiStore.closeConfirm();
  invokeMock.mockReset();
  vi.restoreAllMocks();
});

describe('Service Manager bulk selection', () => {
  it('disables protected units and confirms the exact selectable units before acting', async () => {
    invokeMock.mockResolvedValue(units);
    const confirm = vi.spyOn(uiStore, 'confirm');

    const { findByLabelText, findByRole } = render(ServiceManager);
    await findByLabelText('Select all selectable services on this page');

    const protectedCheckbox = await findByLabelText('Select systemd-core.service');
    expect((protectedCheckbox as HTMLInputElement).disabled).toBe(true);

    const checkbox = await findByLabelText('Select alpha.service');
    await fireEvent.click(checkbox);
    const toolbar = await findByRole('toolbar', { name: 'Bulk actions toolbar' });
    expect(toolbar.textContent).toContain('Current page only');

    const start = within(toolbar).getByRole('button', { name: 'Start' });
    await fireEvent.click(start);
    expect(confirm).toHaveBeenCalledTimes(1);

    const [title, message, onConfirm, danger] = confirm.mock.calls[0];
    expect(title).toContain('Start');
    expect(message).toContain('1 selected service on the current page');
    expect(message).toContain('alpha.service');
    expect(message).not.toContain('systemd-core.service');
    expect(danger).toBe(false);

    await onConfirm();
    expect(invokeMock).toHaveBeenCalledWith('unit_action', {
      name: 'alpha.service', action: 'start', userMode: false,
    });
  });

  it('flags stop as dangerous and keeps failed units selected for retry', async () => {
    invokeMock.mockImplementation(async (command, args) => {
      if (command === 'list_all_units') return units;
      if (command === 'unit_action' && actionName(args) === 'beta.service') throw new Error('unit failed');
      return 'ok';
    });
    const confirm = vi.spyOn(uiStore, 'confirm');

    const { findByLabelText, findByRole } = render(ServiceManager);
    await fireEvent.click(await findByLabelText('Select all selectable services on this page'));
    const toolbar = await findByRole('toolbar', { name: 'Bulk actions toolbar' });
    expect(toolbar.textContent).toContain('2 services selected');
    expect((await findByLabelText('Select systemd-core.service') as HTMLInputElement).disabled).toBe(true);

    await fireEvent.click(within(toolbar).getByRole('button', { name: 'Stop' }));
    const [, message, onConfirm, danger] = confirm.mock.calls[0];
    expect(danger).toBe(true);
    expect(message).toContain('alpha.service');
    expect(message).toContain('beta.service');
    expect(message).toContain('WARNING:');

    await onConfirm();
    const summary = await findByRole('status');
    expect(summary.textContent).toContain('Stop: 1 succeeded');
    expect(summary.textContent).toContain('1 failed');
    expect(summary.textContent).toContain('beta.service');
    expect((await findByLabelText('Select alpha.service') as HTMLInputElement).checked).toBe(false);
    expect((await findByLabelText('Select beta.service') as HTMLInputElement).checked).toBe(true);
  });

  it('stops scheduling further units when cancelled mid-run', async () => {
    let releaseFirst!: () => void;
    const firstAction = new Promise<string>(resolve => { releaseFirst = () => resolve('ok'); });
    invokeMock.mockImplementation(async (command, args) => {
      if (command === 'list_all_units') return units;
      if (command === 'unit_action' && actionName(args) === 'alpha.service') return firstAction;
      return 'ok';
    });
    vi.spyOn(uiStore, 'confirm');

    const { findByLabelText, findByRole } = render(ServiceManager);
    await fireEvent.click(await findByLabelText('Select all selectable services on this page'));
    const toolbar = await findByRole('toolbar', { name: 'Bulk actions toolbar' });
    await fireEvent.click(within(toolbar).getByRole('button', { name: 'Stop' }));
    const onConfirm = vi.mocked(uiStore.confirm).mock.calls[0][2];
    const run = onConfirm();

    await waitFor(() => expect(toolbar.textContent).toContain('stop: 0/2'));
    await fireEvent.click(within(toolbar).getByRole('button', { name: 'Cancel' }));
    releaseFirst();
    await run;

    const summary = await findByRole('status');
    expect(summary.textContent).toContain('1 not attempted');
    expect((await findByLabelText('Select beta.service') as HTMLInputElement).checked).toBe(true);
    expect(invokeMock).not.toHaveBeenCalledWith('unit_action', expect.objectContaining({ name: 'beta.service' }));
  });
});
