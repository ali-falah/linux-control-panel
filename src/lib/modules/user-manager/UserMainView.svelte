<script lang="ts">
  import { tableFeatures } from '../../actions/tableFeatures';
  import Button from '../../components/ui/Button.svelte';
  import Input from '../../components/ui/Input.svelte';
  import Card from '../../components/ui/Card.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import Table from '../../components/ui/Table.svelte';
  import Toggle from '../../components/ui/Toggle.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { Users, UserPlus, Key, Shield, ShieldOff, Trash2, RefreshCw, Layers, Lock, Unlock } from '@lucide/svelte';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { statusStore } from '../../stores/status.svelte.ts';
  import PageHeader from '../../components/PageHeader.svelte';
  import KebabMenu from '../../components/KebabMenu.svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import KpiCard from '../../components/ui/KpiCard.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import { portal } from '../../actions/portal.ts';

  let { addGroup, addUser, confirmDelete, confirmDeleteGroup, confirmKillSession, confirmToggleLock, confirmToggleSudo, groupsList, loadData, loading, newFullname = $bindable(), newGroupname = $bindable(), newUsername = $bindable(), openSshKeys, promptChangePassword, selectedUser = $bindable(), sessions, showAddGroup = $bindable(), showAddUser = $bindable(), showGroupModal = $bindable(), users, view = $bindable() }: any = $props();
</script>


  <PageHeader title="Users & Groups" subtitle="Manage local accounts, passwords, privileges, and groups">
    <div style="display:flex; background:var(--color-bg-raised); padding:4px; border-radius:8px; gap:4px; margin-right: 8px;">
      <Button variant={view === 'users' ? 'primary' : 'ghost'} size="sm" onclick={() => view = 'users'}>Users</Button>
      <Button variant={view === 'groups' ? 'primary' : 'ghost'} size="sm" onclick={() => view = 'groups'}>Groups</Button>
      <Button variant={view === 'sessions' ? 'primary' : 'ghost'} size="sm" onclick={() => view = 'sessions'}>Sessions</Button>
    </div>
    <button class="header-refresh-btn" onclick={loadData} disabled={loading}>
      <RefreshCw size={14} class={loading ? 'animate-spin-slow' : ''} /> Reload
    </button>
    {#if view === 'users'}
      <Button size="sm" variant="primary" onclick={() => showAddUser = !showAddUser}>
        <UserPlus size={14} /> Add User
      </Button>
    {:else}
      <Button size="sm" variant="primary" onclick={() => showAddGroup = !showAddGroup}>
        <Layers size={14} /> Add Group
      </Button>
    {/if}
  </PageHeader>

  <div class="user-kpi-grid">
    <KpiCard
      icon={Users}
      value={users.length}
      label="Total Accounts"
      subtext="Configured local users"
      active={view === 'users'}
      onclick={() => view = 'users'}
    />
    <KpiCard
      icon={Shield}
      value={users.filter((u: any) => u.is_sudo).length}
      label="Sudoers / Admins"
      subtext="Wheel / administrative"
      statusText="Admin"
      statusType="info"
      iconBg="rgba(0, 218, 243, 0.12)"
      iconColor="var(--color-accent)"
    />
    <KpiCard
      icon={Layers}
      value={groupsList.length}
      label="System Groups"
      subtext="Permission groups"
      active={view === 'groups'}
      onclick={() => view = 'groups'}
      iconBg="rgba(168, 85, 247, 0.12)"
      iconColor="#A855F7"
    />
    <KpiCard
      icon={Key}
      value={sessions.length}
      label="Active Sessions"
      subtext="Logged in sessions"
      statusText={sessions.length > 0 ? `${sessions.length} Online` : '0'}
      statusType={sessions.length > 0 ? 'success' : 'muted'}
      active={view === 'sessions'}
      onclick={() => view = 'sessions'}
    />
  </div>

  {#if view === 'users' && showAddUser}
    <div class="card" style="margin-bottom: 16px; border: 1px solid var(--color-border-focus)">
      <h3 style="margin-top:0; color:var(--color-text-primary)">Create New User</h3>
      <div style="display:flex; gap:12px; align-items:flex-end">
        <div style="flex:1">
          <label for="new-username" style="display:block; font-size:12px; margin-bottom:4px; color:var(--color-text-secondary)">Username</label>
          <input id="new-username" class="input" bind:value={newUsername} placeholder="e.g. john" />
        </div>
        <div style="flex:1">
          <label for="new-fullname" style="display:block; font-size:12px; margin-bottom:4px; color:var(--color-text-secondary)">Full Name (Optional)</label>
          <input id="new-fullname" class="input" bind:value={newFullname} placeholder="e.g. John Doe" onkeydown={(e) => e.key === 'Enter' && addUser()} />
        </div>
        <Button variant="primary" onclick={addUser} disabled={!newUsername.trim()}>Create Account</Button>
        <Button variant="outline" onclick={() => showAddUser = false}>Cancel</Button>
      </div>
    </div>
  {/if}

  {#if view === 'groups' && showAddGroup}
    <div class="card" style="margin-bottom: 16px; border: 1px solid var(--color-border-focus)">
      <h3 style="margin-top:0; color:var(--color-text-primary)">Create New Group</h3>
      <div style="display:flex; gap:12px; align-items:flex-end">
        <div style="flex:1">
          <label for="group-name" style="display:block; font-size:12px; margin-bottom:4px; color:var(--color-text-secondary)">Group Name</label>
          <input id="group-name" class="input" bind:value={newGroupname} placeholder="e.g. developers" onkeydown={(e) => e.key === 'Enter' && addGroup()} />
        </div>
        <Button variant="primary" onclick={addGroup} disabled={!newGroupname.trim()}>Create Group</Button>
        <Button variant="outline" onclick={() => showAddGroup = false}>Cancel</Button>
      </div>
    </div>
  {/if}

  <div class="card module-content-scroll" style="padding:0">
    {#if view === 'users'}
      <Table tableAction={tableFeatures} actionParams={{ sortable: false }} style="border:none; border-radius:0;">
          <thead>
            <tr>
              <th>Username</th>
              <th>Full Name</th>
              <th style="width: 80px">UID</th>
              <th>Type</th>
              <th style="text-align:right">Actions</th>
            </tr>
          </thead>
          <tbody>
            {#each users as user}
              <tr>
                <td>
                  <div style="display:flex; align-items:center; gap:8px">
                    <div style="width:32px; height:32px; border-radius:50%; background:var(--color-bg-raised); display:flex; align-items:center; justify-content:center; font-weight:600; color:var(--color-text-primary)">
                      {user.username.charAt(0).toUpperCase()}
                    </div>
                    <div>
                      <div style="font-weight:600; color:var(--color-text-primary)">{user.username}</div>
                      <div style="font-size:11px; color:var(--color-text-secondary); font-family:var(--font-mono)">{user.home_dir}</div>
                    </div>
                  </div>
                </td>
                <td>{user.fullname || '—'}</td>
                <td><code style="font-size:12px">{user.uid}</code></td>
                <td>
                  <div style="display:flex; align-items:center; gap:6px; flex-wrap:wrap;">
                    {#if user.is_sudo}
                      <span class="badge" style="background: rgba(234, 179, 8, 0.15); color: #eab308; border: 1px solid rgba(234, 179, 8, 0.3); font-weight:600;"><Shield size={11} style="margin-right:4px"/> Administrator (wheel)</span>
                    {:else}
                      <span class="badge badge-muted">👤 Standard User</span>
                    {/if}
                    {#if user.is_locked}
                      <span class="badge" style="background: rgba(239, 68, 68, 0.15); color: #ef4444; border: 1px solid rgba(239, 68, 68, 0.3); font-weight:600;"><Lock size={10} style="margin-right:3px"/> Locked</span>
                    {/if}
                  </div>
                </td>
                <td style="text-align:right">
                  <KebabMenu>
                    <button class="menu-item" onclick={() => {selectedUser = user; showGroupModal = true;}}>
                      <Layers size={14} /> Manage Groups
                    </button>
                    <button class="menu-item" onclick={() => openSshKeys(user)}>
                      <Key size={14} /> Edit SSH Keys
                    </button>
                    <button class="menu-item" onclick={() => confirmToggleLock(user)}>
                      {#if user.is_locked}
                        <Unlock size={14} /> Unlock Account
                      {:else}
                        <Lock size={14} /> Lock Account
                      {/if}
                    </button>
                    <button class="menu-item" onclick={() => confirmToggleSudo(user)}>
                      {#if user.is_sudo}
                        <ShieldOff size={14} /> Revoke Sudo
                      {:else}
                        <Shield size={14} /> Grant Sudo
                      {/if}
                    </button>
                    <button class="menu-item" onclick={() => promptChangePassword(user)}>
                      <Key size={14} /> Change Password
                    </button>
                    <button class="menu-item danger" onclick={() => confirmDelete(user)}>
                      <Trash2 size={14} /> Delete User
                    </button>
                  </KebabMenu>
                </td>
              </tr>
            {/each}
          </tbody>
      </Table>
    {:else if view === 'groups'}
      <Table tableAction={tableFeatures} actionParams={{ sortable: false }} style="border:none; border-radius:0;">
          <thead>
            <tr>
              <th>Group Name</th>
              <th>GID</th>
              <th>Members</th>
              <th style="text-align:right">Actions</th>
            </tr>
          </thead>
          <tbody>
            {#each groupsList as group}
              <tr>
                <td><div style="font-weight:600; color:var(--color-text-primary)">{group.groupname}</div></td>
                <td><code style="font-size:12px">{group.gid}</code></td>
                <td>
                  <div style="display:flex; flex-wrap:wrap; gap:4px">
                    {#if group.members.length === 0}
                      <span style="font-size:12px; color:var(--color-text-muted)">—</span>
                    {:else}
                      {#each group.members as member}
                        <span class="badge badge-outline">{member}</span>
                      {/each}
                    {/if}
                  </div>
                </td>
                <td style="text-align:right">
                  <KebabMenu>
                    <button class="menu-item danger" onclick={() => confirmDeleteGroup(group)}>
                      <Trash2 size={14} /> Delete Group
                    </button>
                  </KebabMenu>
                </td>
              </tr>
            {/each}
          </tbody>
      </Table>
    {:else if view === 'sessions'}
      <Table tableAction={tableFeatures} actionParams={{ sortable: false }} style="border:none; border-radius:0;">
          <thead>
            <tr>
              <th>Session ID</th>
              <th>User</th>
              <th>Seat</th>
              <th>TTY</th>
              <th>State</th>
              <th>Idle</th>
              <th style="text-align:right">Actions</th>
            </tr>
          </thead>
          <tbody>
            {#each sessions as session}
              <tr>
                <td>
                  <div style="display:flex; align-items:center; gap:8px;">
                    <code style="font-size:12px">{session.session_id}</code>
                    {#if session.is_current}
                      <span class="badge badge-info" style="font-size:10px; padding:2px 6px;">Current</span>
                    {/if}
                  </div>
                </td>
                <td>
                  <div style="font-weight:600; color:var(--color-text-primary)">{session.user}</div>
                  <div style="font-size:11px; color:var(--color-text-secondary)">UID: {session.uid}</div>
                </td>
                <td>{session.seat || '—'}</td>
                <td>{session.tty || '—'}</td>
                <td>
                  <span class="badge {session.state === 'active' ? 'badge-success' : 'badge-outline'}">{session.state || 'unknown'}</span>
                </td>
                <td>{session.idle_since_hint || '—'}</td>
                <td style="text-align:right">
                  <KebabMenu>
                    <button class="menu-item danger" onclick={() => confirmKillSession(session)} disabled={session.is_current} style={session.is_current ? 'opacity: 0.5; cursor: not-allowed;' : ''} title={session.is_current ? 'Cannot terminate current session' : ''}>
                      <Trash2 size={14} /> Kill Session
                    </button>
                  </KebabMenu>
                </td>
              </tr>
            {/each}
            {#if sessions.length === 0}
              <tr><td colspan="7" style="text-align:center; padding:24px; color:var(--color-text-muted)">No active sessions found</td></tr>
            {/if}
          </tbody>
      </Table>
    {/if}
  </div>

<style>

.user-kpi-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 12px;
    margin-bottom: 16px;
  }
</style>
