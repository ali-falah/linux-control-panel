// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, waitFor, within } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import RepoManager from './RepoManager.svelte';
import { uiStore } from '../stores/ui.svelte.ts';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const invokeMock = vi.mocked(invoke);

interface RepoFixture {
  id: string;
  name: string;
  baseurl: string;
  enabled: boolean;
  file_path: string;
  metalink: string | null;
  mirrorlist: string | null;
  gpgcheck: boolean;
  priority: number | null;
  system_owned: boolean;
  origin: 'distribution' | 'third-party' | 'user';
  deletable: boolean;
  delete_block_reason: string | null;
  package_owner: string | null;
}

interface DiagnosticFixture {
  repo_id: string;
  name: string;
  file_path: string;
  enabled: boolean;
  status: 'healthy' | 'slow' | 'unreachable' | 'corrupted' | 'empty' | 'disabled';
  latency_ms: number | null;
  http_status: number | null;
  repomd_valid: boolean;
  error_message: string | null;
  tested_url: string | null;
  is_empty_file: boolean;
  is_corrupted_syntax: boolean;
}

function repo(overrides: Partial<RepoFixture> = {}): RepoFixture {
  return {
    id: 'fedora',
    name: 'Fedora',
    baseurl: 'https://mirror.example.com/fedora',
    enabled: true,
    file_path: '/etc/yum.repos.d/fedora.repo',
    metalink: null,
    mirrorlist: null,
    gpgcheck: true,
    priority: null,
    system_owned: false,
    origin: 'user',
    deletable: true,
    delete_block_reason: null,
    package_owner: null,
    ...overrides,
  };
}

function diagnostic(overrides: Partial<DiagnosticFixture> = {}): DiagnosticFixture {
  return {
    repo_id: 'fedora',
    name: 'Fedora',
    file_path: '/etc/yum.repos.d/fedora.repo',
    enabled: true,
    status: 'healthy',
    latency_ms: 42,
    http_status: null,
    repomd_valid: true,
    error_message: null,
    tested_url: null,
    is_empty_file: false,
    is_corrupted_syntax: false,
    ...overrides,
  };
}

function mockBackend(repos: RepoFixture[], diagnostics: DiagnosticFixture[] = []) {
  invokeMock.mockImplementation(async (command) => {
    if (command === 'list_repos') return repos;
    if (command === 'validate_all_repos') return diagnostics;
    if (command === 'bulk_disable_repos') return { disabled: 0, failures: [] };
    return '';
  });
}

beforeEach(() => {
  uiStore.targetSubTab = null;
  uiStore.toasts = [];
  uiStore.closeConfirm();
});

afterEach(() => {
  cleanup();
  uiStore.toasts = [];
  uiStore.closeConfirm();
  invokeMock.mockReset();
  vi.restoreAllMocks();
});

describe('Repo Manager origin tags', () => {
  it('tags distribution, third-party and user repos with explained badges', async () => {
    mockBackend([
      repo({ id: 'fedora', origin: 'distribution', system_owned: true, deletable: false, delete_block_reason: 'Distribution-owned repository' }),
      repo({ id: 'google-chrome', name: 'Google Chrome', origin: 'third-party', baseurl: 'https://dl.google.com/linux/chrome/rpm/stable/x86_64', deletable: false, delete_block_reason: 'Installed by a package' }),
      repo({ id: 'my-repo', name: 'My Repo', origin: 'user', file_path: '/etc/yum.repos.d/my-repo.repo' }),
    ]);

    const { findByText, getByText } = render(RepoManager);
    await findByText('Google Chrome');

    const system = getByText('System').closest('.badge')!;
    expect(system.className).toContain('badge-outline');
    expect(system.getAttribute('title')).toContain('distribution');

    const thirdParty = getByText('Third-party').closest('.badge')!;
    expect(thirdParty.className).toContain('badge-warning');
    expect(thirdParty.getAttribute('title')).toContain('third-party package');

    const user = getByText('User').closest('.badge')!;
    expect(user.className).toContain('badge-info');
    expect(user.getAttribute('title')).toContain('user');
  });
});

describe('Repo Manager delete gating', () => {
  it('disables the kebab and drawer delete controls with the block reason', async () => {
    const reason = 'Installed by the google-chrome package; remove that package instead';
    mockBackend([
      repo({ id: 'google-chrome', name: 'Google Chrome', origin: 'third-party', deletable: false, delete_block_reason: reason }),
    ]);

    const { findByText, getByTitle } = render(RepoManager);
    const row = (await findByText('Google Chrome')).closest('tr')!;

    await fireEvent.click(within(row).getByTitle('Actions'));
    const dropdown = document.querySelector<HTMLElement>('.menu-dropdown')!;
    const kebabDelete = within(dropdown).getByText('Delete Repository').closest('button')!;
    expect(kebabDelete.disabled).toBe(true);
    expect(kebabDelete.getAttribute('title')).toBe(reason);

    await fireEvent.click(within(row).getByTitle('Configure repository'));
    const drawer = document.querySelector<HTMLElement>('.drawer')!;
    const drawerDelete = within(drawer).getByRole('button', { name: 'Delete' }) as HTMLButtonElement;
    expect(drawerDelete.disabled).toBe(true);
    expect(drawerDelete.getAttribute('title')).toBe(reason);
  });

  it('keeps the preview/confirm flow for deletable repos', async () => {
    mockBackend([repo()]);
    const confirm = vi.spyOn(uiStore, 'confirm');

    const { findByText, getByTitle } = render(RepoManager);
    const row = (await findByText('Fedora')).closest('tr')!;
    await fireEvent.click(within(row).getByTitle('Actions'));

    const dropdown = document.querySelector<HTMLElement>('.menu-dropdown')!;
    const kebabDelete = within(dropdown).getByText('Delete Repository').closest('button')!;
    expect(kebabDelete.disabled).toBe(false);
    await fireEvent.click(kebabDelete);

    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith('delete_repo', {
      repoId: 'fedora', filePath: '/etc/yum.repos.d/fedora.repo', confirmed: false,
    }));
    expect(confirm).toHaveBeenCalledWith(
      'Delete Repository "Fedora"?',
      expect.stringContaining('cannot be undone'),
      expect.any(Function),
      true
    );
  });
});

describe('Repo Manager owning-package removal', () => {
  const ownedRepo = repo({
    id: 'google-chrome',
    name: 'Google Chrome',
    origin: 'third-party',
    file_path: '/etc/yum.repos.d/google-chrome.repo',
    deletable: false,
    delete_block_reason: 'Installed by the google-chrome package; remove that package instead',
    package_owner: 'google-chrome',
  });

  it('offers the action in the kebab, drawer and context menu while Delete stays disabled', async () => {
    mockBackend([ownedRepo]);

    const { findByText, getByTitle } = render(RepoManager);
    const row = (await findByText('Google Chrome')).closest('tr')!;

    await fireEvent.click(within(row).getByTitle('Actions'));
    const dropdown = document.querySelector<HTMLElement>('.menu-dropdown')!;
    const kebabDelete = within(dropdown).getByText('Delete Repository').closest('button')!;
    expect(kebabDelete.disabled).toBe(true);
    expect(kebabDelete.getAttribute('title')).toBe(ownedRepo.delete_block_reason);
    const kebabRemove = within(dropdown).getByText('Remove owning package…').closest('button')!;
    expect(kebabRemove.disabled).toBe(false);
    expect(kebabRemove.getAttribute('title')).toContain('google-chrome');

    await fireEvent.contextMenu(row);
    const contextMenu = document.querySelector<HTMLElement>('.custom-context-menu')!;
    expect(within(contextMenu).getByText('Remove owning package…')).toBeTruthy();

    await fireEvent.click(within(row).getByTitle('Configure repository'));
    const drawer = document.querySelector<HTMLElement>('.drawer')!;
    const drawerDelete = within(drawer).getByRole('button', { name: 'Delete' }) as HTMLButtonElement;
    expect(drawerDelete.disabled).toBe(true);
    expect(drawerDelete.getAttribute('title')).toBe(ownedRepo.delete_block_reason);
    expect(within(drawer).getByRole('button', { name: /Remove owning package/ })).toBeTruthy();
  });

  it('does not offer the action without a package owner or when Delete is allowed', async () => {
    mockBackend([
      repo(),
      repo({ ...ownedRepo, id: 'no-owner', name: 'No Owner', package_owner: null }),
    ]);

    const { findByText, getByTitle } = render(RepoManager);
    for (const name of ['Fedora', 'No Owner']) {
      const row = (await findByText(name)).closest('tr')!;
      await fireEvent.click(within(row).getByTitle('Actions'));
      const dropdown = document.querySelector<HTMLElement>('.menu-dropdown')!;
      expect(within(dropdown).queryByText('Remove owning package…')).toBeNull();
      await fireEvent.click(within(row).getByTitle('Configure repository'));
      const drawer = document.querySelector<HTMLElement>('.drawer')!;
      expect(within(drawer).queryByRole('button', { name: /Remove owning package/ })).toBeNull();
    }
  });

  it('shows the full preview and requires confirmation before removing the package', async () => {
    const preview = 'Removing:\n  google-chrome\n  google-chrome-stable\nTransaction summary:\n  2 packages to remove';
    invokeMock.mockImplementation(async (command) => {
      if (command === 'list_repos') return [ownedRepo];
      if (command === 'repo_owner_package_removal_preview') return preview;
      if (command === 'validate_all_repos') return [];
      return '';
    });
    const confirm = vi.spyOn(uiStore, 'confirm');
    const toast = vi.spyOn(uiStore, 'addToast');

    const { findByText, getByTitle } = render(RepoManager);
    const row = (await findByText('Google Chrome')).closest('tr')!;
    await fireEvent.click(within(row).getByTitle('Actions'));
    const dropdown = document.querySelector<HTMLElement>('.menu-dropdown')!;
    await fireEvent.click(within(dropdown).getByText('Remove owning package…'));

    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith('repo_owner_package_removal_preview', {
      packageName: 'google-chrome',
    }));
    expect(invokeMock).not.toHaveBeenCalledWith('repo_remove_owner_package', expect.anything());
    expect(confirm).toHaveBeenCalledWith(
      expect.stringContaining('google-chrome'),
      expect.stringContaining(preview),
      expect.any(Function),
      true
    );
    const message = confirm.mock.calls[0][1];
    expect(message).toContain('removes the repository');
    expect(message).toContain('may remove other packages');

    uiStore.closeConfirm();
    expect(invokeMock).not.toHaveBeenCalledWith('repo_remove_owner_package', expect.anything());

    // Only the confirmed callback may change the system, with the exact
    // preview text the user approved.
    await confirm.mock.calls[0][2]();
    expect(invokeMock).toHaveBeenCalledWith('repo_remove_owner_package', {
      packageName: 'google-chrome',
      repoId: 'google-chrome',
      filePath: '/etc/yum.repos.d/google-chrome.repo',
      expectedPreview: preview,
    });
    expect(toast.mock.calls.map(call => String(call[0]))).toContainEqual(
      expect.stringContaining('removed successfully')
    );
  });
});

describe('Repo Manager validation counts', () => {
  it('counts only enabled unreachable repos in the banner', async () => {
    mockBackend(
      [repo(), repo({ id: 'chrome', name: 'Chrome', file_path: '/etc/yum.repos.d/chrome.repo' })],
      [
        diagnostic({ repo_id: 'fedora', status: 'unreachable', http_status: 404 }),
        diagnostic({ repo_id: 'chrome', file_path: '/etc/yum.repos.d/chrome.repo', status: 'unreachable', enabled: false }),
        diagnostic({ repo_id: 'slow-one', file_path: '/etc/yum.repos.d/slow-one.repo', name: 'Slow', status: 'slow' }),
        diagnostic({ repo_id: 'corrupt-one', file_path: '/etc/yum.repos.d/corrupt-one.repo', name: 'Corrupt', status: 'corrupted', enabled: false }),
      ]
    );

    const { findByRole, getByRole, queryByText } = render(RepoManager);
    await findByRole('table');
    await fireEvent.click(getByRole('button', { name: 'Validate' }));

    const banner = await findByRole('alert');
    expect(banner.textContent).toContain('2 repositories need attention');
    expect(banner.textContent).toContain('1 unreachable');
    expect(banner.textContent).toContain('1 slow');
    expect(banner.textContent).not.toContain('2 unreachable');
    expect(within(banner).getByRole('button', { name: 'Disable 1 dead' })).toBeTruthy();
    expect(queryByText('3 repositories need attention')).toBeNull();
  });

  it('updates diagnostics when a repo is toggled so the banner does not go stale', async () => {
    mockBackend(
      [repo()],
      [diagnostic({ status: 'unreachable', http_status: 404 })]
    );
    invokeMock.mockImplementation(async (command) => {
      if (command === 'list_repos') return [repo({ enabled: true })];
      if (command === 'validate_all_repos') return [diagnostic({ status: 'unreachable', http_status: 404 })];
      if (command === 'toggle_repo') return '';
      return '';
    });

    const { findByRole, findByTitle, queryByRole } = render(RepoManager);
    await findByRole('table');
    await fireEvent.click(await findByRole('button', { name: 'Validate' }));
    const banner = await findByRole('alert');
    expect(banner.textContent).toContain('1 repositories need attention');
    expect(within(banner).getByRole('button', { name: 'Disable 1 dead' })).toBeTruthy();

    await fireEvent.click(await findByTitle('Disable fedora'));
    await waitFor(() => expect(queryByRole('alert')).toBeNull());
    expect(invokeMock).toHaveBeenCalledWith('toggle_repo', {
      repoId: 'fedora', enabled: false, filePath: '/etc/yum.repos.d/fedora.repo', confirmed: false,
    });
  });

  it('matches diagnostics strictly by repo_id and file path', async () => {
    mockBackend(
      [repo({ id: 'google-chrome', name: 'Google Chrome', file_path: '/etc/yum.repos.d/google-chrome.repo' })],
      [
        diagnostic({ repo_id: 'google-chrome', file_path: '/etc/yum.repos.d/other.repo', name: 'Other', status: 'unreachable', http_status: 404 }),
      ]
    );

    const { findByRole, findByText, queryByText } = render(RepoManager);
    const row = (await findByText('Google Chrome')).closest('tr')!;
    await fireEvent.click(await findByRole('button', { name: 'Validate' }));

    expect(within(row).getByTitle('Run Validate to probe this mirror')).toBeTruthy();
    expect(queryByText('HTTP 404')).toBeNull();
  });

  it('surfaces partial failures returned by bulk_disable_repos', async () => {
    const confirm = vi.spyOn(uiStore, 'confirm');
    const toast = vi.spyOn(uiStore, 'addToast');
    mockBackend(
      [],
      [
        diagnostic({ repo_id: 'fedora', status: 'unreachable', http_status: 404 }),
        diagnostic({ repo_id: 'chrome', file_path: '/etc/yum.repos.d/chrome.repo', name: 'Chrome', status: 'corrupted' }),
      ]
    );
    invokeMock.mockImplementation(async (command) => {
      if (command === 'list_repos') return [];
      if (command === 'validate_all_repos') return [
        diagnostic({ status: 'unreachable', http_status: 404 }),
        diagnostic({ repo_id: 'chrome', file_path: '/etc/yum.repos.d/chrome.repo', name: 'Chrome', status: 'corrupted' }),
      ];
      if (command === 'bulk_disable_repos') return { disabled: 1, failures: ['chrome: permission denied'] };
      return '';
    });

    const { findByRole, findByText } = render(RepoManager);
    await findByText('No repositories reported');
    await fireEvent.click(await findByRole('button', { name: 'Validate' }));
    const banner = await findByRole('alert');
    await fireEvent.click(within(banner).getByRole('button', { name: 'Disable 2 dead' }));

    const onConfirm = confirm.mock.calls[0][2];
    await onConfirm();
    expect(invokeMock).toHaveBeenCalledWith('bulk_disable_repos', {
      repoTargets: [
        ['fedora', '/etc/yum.repos.d/fedora.repo'],
        ['chrome', '/etc/yum.repos.d/chrome.repo'],
      ],
    });
    const messages = toast.mock.calls.map(call => String(call[0]));
    expect(messages.some(message => message.includes('Disabled 1') && message.includes('chrome: permission denied'))).toBe(true);
    expect(messages.some(message => message.includes('Successfully disabled 2'))).toBe(false);
  });

  it('reports unsupported validation instead of claiming all repos are healthy', async () => {
    const toast = vi.spyOn(uiStore, 'addToast');
    mockBackend([repo()], []);

    const { findByRole, findByText } = render(RepoManager);
    await findByText('Fedora');
    await fireEvent.click(await findByRole('button', { name: 'Validate' }));

    await waitFor(() => expect(toast.mock.calls.map(call => String(call[0]))).toContain('Validation is not supported on this host'));
    expect(toast.mock.calls.map(call => String(call[0]))).not.toContain('All active repositories tested healthy and responsive!');
  });
});
