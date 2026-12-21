<script lang="ts">
  import { tableFeatures } from '../actions/tableFeatures';
  import Button from '../components/ui/Button.svelte';
  import Input from '../components/ui/Input.svelte';
  import Card from '../components/ui/Card.svelte';
  import Badge from '../components/ui/Badge.svelte';
  import Table from '../components/ui/Table.svelte';
  import Toggle from '../components/ui/Toggle.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { Users, UserPlus, Key, Shield, ShieldOff, Trash2, RefreshCw, Layers, Lock, Unlock } from '@lucide/svelte';
  import { uiStore } from '../stores/ui.svelte.ts';
  import { statusStore } from '../stores/status.svelte.ts';
  import PageHeader from '../components/PageHeader.svelte';
  import KebabMenu from '../components/KebabMenu.svelte';
  import SideDrawer from '../components/SideDrawer.svelte';
  import KpiCard from '../components/ui/KpiCard.svelte';
  import EmptyState from '../components/ui/EmptyState.svelte';
  import { portal } from '../actions/portal.ts';
  import UserMainView from './user-manager/UserMainView.svelte';

  interface UserInfo {
    username: string;
    uid: number;
    gid: number;
    fullname: string;
    home_dir: string;
    shell: string;
    groups: string[];
    is_sudo: boolean;
    is_locked: boolean;
  }

  interface GroupInfo {
    groupname: string;
    gid: number;
    members: string[];
  }

  interface ActiveSession {
    session_id: string;
    uid: string;
    user: string;
    seat: string;
    tty: string;
    state: string;
    idle_since_hint: string;
    is_current: boolean;
  }

  let view = $state<'users' | 'groups' | 'sessions'>(
    uiStore.targetSubTab && ['users', 'groups', 'sessions'].includes(uiStore.targetSubTab)
      ? (uiStore.targetSubTab as any)
      : 'users'
  );
  if (uiStore.targetSubTab && ['users', 'groups', 'sessions'].includes(uiStore.targetSubTab)) {
    uiStore.targetSubTab = null;
  }
  let users = $state<UserInfo[]>([]);
  let groupsList = $state<GroupInfo[]>([]);
  let sessions = $state<ActiveSession[]>([]);
  let loading = $state(true);
  
  let showAddUser = $state(false);
  let newUsername = $state('');
  let newFullname = $state('');

  let showAddGroup = $state(false);
  let newGroupname = $state('');

  // Group membership modal
  let showGroupModal = $state(false);
  let selectedUser = $state<UserInfo | null>(null);
  let groupSearch = $state('');

  // SSH keys modal
  let showSshModal = $state(false);
  let sshKeysContent = $state('');
  let sshLoading = $state(false);

  // Change password modal — the password never leaves this component state.
  let showPasswordModal = $state(false);
  let passwordUser = $state<UserInfo | null>(null);
  let newPassword = $state('');
  let confirmPassword = $state('');
  let passwordSubmitting = $state(false);
  let passwordError = $state('');

  const passwordMismatch = $derived(
    confirmPassword.length > 0 && newPassword !== confirmPassword
  );

  async function loadData() {
    loading = true;
    statusStore.setBusy('Loading users, groups, and sessions…');
    try {
      const [u, g, s] = await Promise.all([
        invoke<UserInfo[]>('list_users'),
        invoke<GroupInfo[]>('list_groups'),
        invoke<ActiveSession[]>('user_get_active_sessions')
      ]);
      users = u;
      groupsList = g;
      sessions = s;
      statusStore.setLastCommand('loginctl list-sessions', 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to load data: ${e}`, 'error');
      statusStore.setLastCommand('loginctl list-sessions', 1, false);
    } finally {
      loading = false;
      statusStore.clearBusy();
    }
  }

  // --- USER ACTIONS ---

  /** True for the account this panel is running as (marked current session). */
  function isCurrentAccount(user: UserInfo) {
    return sessions.some((session) => session.is_current && session.user === user.username);
  }

  async function addUser() {
    if (!newUsername.trim()) return;
    statusStore.setBusy(`Adding user ${newUsername}…`);
    try {
      await invoke('add_user', { username: newUsername, fullname: newFullname });
      statusStore.setLastCommand(`useradd -m -s /bin/bash ${newUsername}`, 0, true);
      uiStore.addToast(`User ${newUsername} created successfully`, 'success');
      showAddUser = false;
      newUsername = '';
      newFullname = '';
      await loadData();
    } catch (e) {
      uiStore.handleError(e, 'Failed to add user');
      statusStore.setLastCommand(`useradd -m -s /bin/bash ${newUsername}`, 1, false);
    } finally {
      statusStore.clearBusy();
    }
  }

  function confirmDelete(user: UserInfo) {
    if (user.uid < 1000) {
      uiStore.addToast('Cannot delete system users from the UI.', 'error');
      return;
    }
    if (isCurrentAccount(user)) {
      uiStore.addToast('You cannot delete the account you are signed in as.', 'error');
      return;
    }
    uiStore.confirm(
      'Delete User',
      `Remove the user account '${user.username}'?\n\nThe account is deleted; its home directory is kept. This action cannot be undone.`,
      () => doDeleteUser(user.username, false),
      true
    );
  }

  async function doDeleteUser(username: string, removeHome: boolean) {
    statusStore.setBusy(`Deleting user ${username}…`);
    try {
      await invoke('delete_user', { username, removeHome });
      statusStore.setLastCommand(`userdel ${removeHome ? '-r ' : ''}${username}`, 0, true);
      uiStore.addToast(`User ${username} deleted`, 'success');
      await loadData();
    } catch (e) {
      uiStore.handleError(e, 'Failed to delete user');
      statusStore.setLastCommand(`userdel ${removeHome ? '-r ' : ''}${username}`, 1, false);
    } finally {
      statusStore.clearBusy();
    }
  }

  function promptChangePassword(user: UserInfo) {
    passwordUser = user;
    newPassword = '';
    confirmPassword = '';
    passwordError = '';
    showPasswordModal = true;
  }

  function closePasswordModal() {
    showPasswordModal = false;
    passwordUser = null;
    newPassword = '';
    confirmPassword = '';
    passwordError = '';
  }

  function handlePasswordKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter') {
      e.preventDefault();
      submitChangePassword();
    }
  }

  async function submitChangePassword() {
    if (!passwordUser || passwordSubmitting) return;
    if (newPassword.length === 0) {
      passwordError = 'Enter a new password.';
      return;
    }
    if (newPassword !== confirmPassword) {
      passwordError = 'The passwords do not match.';
      return;
    }
    const username = passwordUser.username;
    passwordSubmitting = true;
    passwordError = '';
    try {
      // Keep the typed values when the change fails so it can be retried.
      if (await doChangePassword(username, newPassword)) closePasswordModal();
    } finally {
      passwordSubmitting = false;
    }
  }

  async function doChangePassword(username: string, password: string): Promise<boolean> {
    statusStore.setBusy(`Changing password for ${username}…`);
    try {
      await invoke('change_password', { username, password });
      statusStore.setLastCommand(`passwd ${username}`, 0, true);
      uiStore.addToast('Password updated successfully', 'success');
      return true;
    } catch (e) {
      uiStore.handleError(e, 'Failed to change password');
      statusStore.setLastCommand(`passwd ${username}`, 1, false);
      return false;
    } finally {
      statusStore.clearBusy();
    }
  }

  function confirmToggleSudo(user: UserInfo) {
    const grant = !user.is_sudo;
    uiStore.confirm(
      grant ? 'Grant Administrator Privileges' : 'Revoke Administrator Privileges',
      `Are you sure you want to ${grant ? 'grant' : 'revoke'} sudo access for '${user.username}'?`,
      () => doToggleSudo(user.username, grant),
      true
    );
  }

  async function doToggleSudo(username: string, grant: boolean) {
    statusStore.setBusy(`Modifying sudo access for ${username}…`);
    try {
      await invoke('toggle_sudo', { username, grant });
      statusStore.setLastCommand(grant ? `usermod -aG wheel ${username}` : `gpasswd -d ${username} wheel`, 0, true);
      uiStore.addToast(`Sudo privileges ${grant ? 'granted' : 'revoked'}`, 'success');
      await loadData();
    } catch (e) {
      uiStore.handleError(e, 'Failed to modify sudo access');
      statusStore.setLastCommand(grant ? `usermod -aG wheel ${username}` : `gpasswd -d ${username} wheel`, 1, false);
    } finally {
      statusStore.clearBusy();
    }
  }

  function confirmToggleLock(user: UserInfo) {
    const lock = !user.is_locked;
    if (lock && isCurrentAccount(user)) {
      uiStore.addToast('You cannot lock the account you are signed in as.', 'error');
      return;
    }
    uiStore.confirm(
      lock ? 'Lock User Account' : 'Unlock User Account',
      `Are you sure you want to ${lock ? 'lock' : 'unlock'} the account for '${user.username}'? ${lock ? 'The user will not be able to log in.' : 'The user will regain login access.'}`,
      () => doToggleLock(user.username, lock),
      lock
    );
  }

  async function doToggleLock(username: string, lock: boolean) {
    statusStore.setBusy(`${lock ? 'Locking' : 'Unlocking'} account ${username}…`);
    try {
      await invoke('toggle_lock_user', { username, lock });
      statusStore.setLastCommand(`passwd ${lock ? '-l' : '-u'} ${username}`, 0, true);
      uiStore.addToast(`User ${username} ${lock ? 'locked' : 'unlocked'} successfully`, 'success');
      await loadData();
    } catch (e) {
      uiStore.addToast(`Failed to ${lock ? 'lock' : 'unlock'} user: ${e}`, 'error');
      statusStore.setLastCommand(`passwd ${lock ? '-l' : '-u'} ${username}`, 1, false);
    } finally {
      statusStore.clearBusy();
    }
  }

  // --- GROUP ACTIONS ---
  async function addGroup() {
    if (!newGroupname.trim()) return;
    statusStore.setBusy(`Adding group ${newGroupname}…`);
    try {
      await invoke('add_group', { groupname: newGroupname });
      statusStore.setLastCommand(`groupadd ${newGroupname}`, 0, true);
      uiStore.addToast(`Group ${newGroupname} created successfully`, 'success');
      showAddGroup = false;
      newGroupname = '';
      await loadData();
    } catch (e) {
      uiStore.addToast(`Failed to add group: ${e}`, 'error');
      statusStore.setLastCommand(`groupadd ${newGroupname}`, 1, false);
    } finally {
      statusStore.clearBusy();
    }
  }

  function confirmDeleteGroup(group: GroupInfo) {
    if (group.gid < 1000 && group.gid !== 0) { // arbitrary protection, could be better
      uiStore.confirm('Delete System Group', `Warning: '${group.groupname}' has a low GID (${group.gid}). Deleting it might break system services.\n\nProceed anyway?`, () => doDeleteGroup(group.groupname), true);
    } else {
      uiStore.confirm('Delete Group', `Are you sure you want to delete the group '${group.groupname}'?`, () => doDeleteGroup(group.groupname), true);
    }
  }

  async function doDeleteGroup(groupname: string) {
    statusStore.setBusy(`Deleting group ${groupname}…`);
    try {
      await invoke('delete_group', { groupname });
      statusStore.setLastCommand(`groupdel ${groupname}`, 0, true);
      uiStore.addToast(`Group ${groupname} deleted`, 'success');
      await loadData();
    } catch (e) {
      uiStore.addToast(`Failed to delete group: ${e}`, 'error');
      statusStore.setLastCommand(`groupdel ${groupname}`, 1, false);
    } finally {
      statusStore.clearBusy();
    }
  }

  async function toggleMembership(groupname: string, isMember: boolean) {
    if (!selectedUser) return;
    statusStore.setBusy(`Updating membership for ${selectedUser.username}…`);
    try {
      await invoke('modify_user_group', { username: selectedUser.username, groupname, add: !isMember });
      statusStore.setLastCommand(!isMember ? `usermod -aG ${groupname} ${selectedUser.username}` : `gpasswd -d ${selectedUser.username} ${groupname}`, 0, true);
      // Update local state temporarily for UI responsiveness
      if (isMember) {
        selectedUser.groups = selectedUser.groups.filter(g => g !== groupname);
      } else {
        selectedUser.groups.push(groupname);
      }
      await loadData(); // refresh full list
    } catch (e) {
      uiStore.addToast(`Failed to modify membership: ${e}`, 'error');
      statusStore.setLastCommand(!isMember ? `usermod -aG ${groupname} ${selectedUser.username}` : `gpasswd -d ${selectedUser.username} ${groupname}`, 1, false);
    } finally {
      statusStore.clearBusy();
    }
  }

  async function openSshKeys(user: UserInfo) {
    selectedUser = user;
    sshLoading = true;
    showSshModal = true;
    try {
      sshKeysContent = await invoke<string>('user_get_ssh_keys', { username: user.username });
      statusStore.setLastCommand(`cat /home/${user.username}/.ssh/authorized_keys`, 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to read SSH keys: ${e}`, 'error');
      sshKeysContent = '';
    } finally {
      sshLoading = false;
    }
  }

  async function saveSshKeys() {
    if (!selectedUser) return;
    sshLoading = true;
    try {
      await invoke('user_save_ssh_keys', { username: selectedUser.username, keys: sshKeysContent });
      uiStore.addToast('SSH keys saved', 'success');
      showSshModal = false;
      statusStore.setLastCommand(`echo ... > /home/${selectedUser.username}/.ssh/authorized_keys`, 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to save SSH keys: ${e}`, 'error');
      statusStore.setLastCommand(`Save SSH keys for ${selectedUser.username}`, 1, false);
    } finally {
      sshLoading = false;
    }
  }

  function confirmKillSession(session: ActiveSession) {
    uiStore.confirm(
      'Terminate Session',
      `Are you sure you want to forcibly terminate session ${session.session_id} for user ${session.user}?\n\nWARNING: Forcible termination may lead to data loss or system instability if critical processes are running in this session.`,
      () => doKillSession(session.session_id),
      true
    );
  }

  async function doKillSession(sessionId: string) {
    statusStore.setBusy(`Terminating session ${sessionId}...`);
    try {
      await invoke('user_kill_session', { sessionId });
      uiStore.addToast(`Session ${sessionId} terminated`, 'success');
      statusStore.setLastCommand(`loginctl kill-session ${sessionId}`, 0, true);
      await loadData();
    } catch (e) {
      uiStore.addToast(`Failed to terminate session: ${e}`, 'error');
      statusStore.setLastCommand(`loginctl kill-session ${sessionId}`, 1, false);
    } finally {
      statusStore.clearBusy();
    }
  }

  $effect(() => { loadData(); });
</script>

<div class="module-page"><UserMainView
{addGroup}
{addUser}
{confirmDelete}
{confirmDeleteGroup}
{confirmKillSession}
{confirmToggleLock}
{confirmToggleSudo}
{groupsList}
{loadData}
{loading}
bind:newFullname
bind:newGroupname
bind:newUsername
{openSshKeys}
{promptChangePassword}
bind:selectedUser
{sessions}
bind:showAddGroup
bind:showAddUser
bind:showGroupModal
{users}
bind:view
/>
</div>

<svelte:window onkeydown={(e) => {
  if (e.key !== 'Escape') return;
  if (showPasswordModal) closePasswordModal();
  else if (showGroupModal) showGroupModal = false;
}} />

{#if showGroupModal && selectedUser}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div use:portal class="modal-backdrop" onclick={() => showGroupModal = false}>
    <div class="modal" onclick={(e) => e.stopPropagation()} style="width: 500px; max-height: 80vh; display:flex; flex-direction:column">
      <h2 style="margin-top:0; color:var(--color-text-primary)">Manage Groups for {selectedUser.username}</h2>
      <p style="font-size:13px; color:var(--color-text-secondary); margin-bottom:12px">Check the groups you want this user to be a member of.</p>
      
      <div style="margin-bottom: 16px;">
        <input type="text" class="input" placeholder="Search groups..." bind:value={groupSearch} />
      </div>

      <div class="module-content-scroll" style="flex:1; border:1px solid var(--color-border); border-radius:8px; padding:8px; display:grid; grid-template-columns: 1fr 1fr; gap:8px">
        {#each groupsList.filter(g => g.groupname.toLowerCase().includes(groupSearch.toLowerCase())) as group (group.groupname)}
          {@const isMember = selectedUser.groups.includes(group.groupname) || group.members.includes(selectedUser.username)}
          <label style="display:flex; align-items:center; gap:8px; padding:8px; border-radius:6px; background:var(--color-bg-raised); cursor:pointer">
            <input 
              type="checkbox" 
              checked={isMember} 
              onchange={() => toggleMembership(group.groupname, isMember)} 
            />
            <span style="font-size:13px; color:var(--color-text-primary)">{group.groupname}</span>
          </label>
        {/each}
      </div>

      <div style="display:flex; justify-content:flex-end; gap:8px; margin-top:16px">
        <Button variant="primary" onclick={() => { showGroupModal = false; groupSearch = ''; }}>Done</Button>
      </div>
    </div>
  </div>
{/if}

{#if showPasswordModal && passwordUser}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div use:portal class="modal-backdrop" onclick={closePasswordModal}>
    <div class="modal" onclick={(e) => e.stopPropagation()} style="width: 420px; max-width: calc(100vw - 32px)">
      <h2 style="margin-top:0; color:var(--color-text-primary)">Change Password</h2>
      <p style="font-size:13px; color:var(--color-text-secondary); margin:0 0 16px 0">
        Set a new password for <strong>{passwordUser.username}</strong>. A PolicyKit prompt will appear when you confirm.
      </p>

      <div style="display:flex; flex-direction:column; gap:12px">
        <Input
          label="New password"
          type="password"
          bind:value={newPassword}
          autocomplete="new-password"
          autocapitalize="off"
          spellcheck="false"
          disabled={passwordSubmitting}
          onkeydown={handlePasswordKeydown}
        />
        <Input
          label="Confirm new password"
          type="password"
          bind:value={confirmPassword}
          autocomplete="new-password"
          autocapitalize="off"
          spellcheck="false"
          disabled={passwordSubmitting}
          onkeydown={handlePasswordKeydown}
        />
      </div>

      {#if passwordError}
        <p style="font-size:12px; color:var(--color-error); margin:8px 0 0 0">{passwordError}</p>
      {:else if passwordMismatch}
        <p style="font-size:12px; color:var(--color-error); margin:8px 0 0 0">The passwords do not match.</p>
      {/if}

      <div style="display:flex; justify-content:flex-end; gap:8px; margin-top:20px">
        <Button variant="outline" onclick={closePasswordModal} disabled={passwordSubmitting}>Cancel</Button>
        <Button
          variant="primary"
          onclick={submitChangePassword}
          disabled={passwordSubmitting || newPassword.length === 0 || confirmPassword.length === 0 || passwordMismatch}
        >
          {passwordSubmitting ? 'Changing…' : 'Change Password'}
        </Button>
      </div>
    </div>
  </div>
{/if}

<SideDrawer bind:isOpen={showSshModal} title="SSH Authorized Keys" width="500px">
  <div style="display:flex; flex-direction:column; gap:16px; padding-top:8px; height: 100%;">
    <div style="font-size:13px; color:var(--color-text-secondary); line-height:1.5;">
      Manage SSH keys for <strong>{selectedUser?.username}</strong>. Paste public keys below (one per line) to allow passwordless SSH login.
    </div>

    {#if sshLoading}
      <div style="display:flex; justify-content:center; padding:24px;">
        <div class="spinner"></div>
      </div>
    {:else}
      <textarea 
        bind:value={sshKeysContent} 
        placeholder="ssh-rsa AAAAB3Nza... user@host"
        style="flex:1; width:100%; min-height:300px; padding:12px; font-family:var(--font-mono); font-size:12px; background:var(--color-bg-base); border:1px solid var(--color-border); border-radius:8px; color:var(--color-text-primary); resize:vertical;"
      ></textarea>
    {/if}

    <div style="display:flex; justify-content:flex-end; gap:12px; margin-top:16px;">
      <Button variant="outline" onclick={() => showSshModal = false}>Cancel</Button>
      <Button variant="primary" disabled={sshLoading} onclick={saveSshKeys}>
        Save Keys
      </Button>
    </div>
  </div>
</SideDrawer>

<style>

</style>
