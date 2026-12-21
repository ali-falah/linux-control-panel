<script lang="ts">
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import FilterChips from '../../components/ui/FilterChips.svelte';
  import Select from '../../components/ui/Select.svelte';
  import TabGroup from '../../components/ui/TabGroup.svelte';
  import { untrack } from 'svelte';
  import { tableFeatures } from '../../actions/tableFeatures';
  import Button from '../../components/ui/Button.svelte';
  import Input from '../../components/ui/Input.svelte';
  import Card from '../../components/ui/Card.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import Table from '../../components/ui/Table.svelte';
  import Toggle from '../../components/ui/Toggle.svelte';
  import DatePicker from '../../components/ui/DatePicker.svelte';
  import ContextMenu from '../../components/ui/ContextMenu.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import { 
    Server, Activity, Globe, FileCode, FolderOpen, FileText, Shield, 
    Play, Square, RotateCcw, RefreshCw, CheckCircle, XCircle, AlertTriangle, ShieldAlert,
    Plus, Trash2, Eye, EyeOff, Upload, FolderPlus, Edit3, Download, Copy, ListFilter, 
    ChevronRight, ChevronDown, Lock, Clock, ArchiveRestore, Save, BarChart2, 
    TerminalSquare, Filter, Search, Sparkles, Bot, Zap, TrendingUp, Radio, HardDrive, Compass, Layers, PieChart, ArrowUpRight, WrapText
  } from '@lucide/svelte';
  import type { LucideIcon } from '@lucide/svelte';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { statusStore } from '../../stores/status.svelte.ts';
  import { aiStore } from '../../stores/aiStore.svelte.ts';
  import PageHeader from '../../components/PageHeader.svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import KebabMenu from '../../components/KebabMenu.svelte';
  import ConfigDiffModal from '../../components/ConfigDiffModal.svelte';
  import { portal } from '../../actions/portal.ts';

  

  let { hasCertbot, loadSslCerts, renewCert, renewingCert, sslCerts, sslError, sslLoading }: any = $props();
</script>

        <div class="tab-section">
          {#if !hasCertbot}
            <div class="card" style="display:flex; flex-direction:column; gap:14px; padding:32px 24px; align-items:center; text-align:center; max-width:620px; margin:32px auto;">
              <div style="width:52px; height:52px; border-radius:14px; background:rgba(0,218,243,0.1); border:1px solid rgba(0,218,243,0.25); display:flex; align-items:center; justify-content:center; color:var(--color-accent);">
                <Lock size={26} />
              </div>
              <div>
                <h3 style="margin:0 0 6px; font-size:16px; font-weight:600; color:var(--color-text-primary);">Certbot Not Installed</h3>
                <p style="margin:0; font-size:13px; color:var(--color-text-secondary); line-height:1.5;">
                  Certbot automates obtaining and renewing Let's Encrypt SSL/TLS certificates and configuring Nginx HTTPS.
                </p>
              </div>
              <div style="display:flex; align-items:center; gap:10px; background:var(--color-bg-base); border:1px solid var(--color-border); border-radius:8px; padding:10px 16px; width:100%; justify-content:space-between;">
                <code style="font-family:var(--font-mono); font-size:12.5px; color:var(--color-accent);">sudo dnf install certbot python3-certbot-nginx</code>
                <button 
                  type="button" 
                  class="inspect-copy-icon-btn" 
                  onclick={() => { navigator.clipboard.writeText('sudo dnf install certbot python3-certbot-nginx'); uiStore.addToast('Copied installation command', 'info'); }}
                  title="Copy installation command"
                >
                  <Copy size={14} />
                </button>
              </div>
              <p style="margin:0; font-size:11.5px; color:var(--color-text-muted);">
                For Debian / Ubuntu systems, use <code>sudo apt install certbot python3-certbot-nginx</code>
              </p>
            </div>
          {:else}
            <div class="ssl-notice">
              <AlertTriangle size={14} />
              To issue a <strong>new</strong> certificate, click the <strong>Get SSL</strong> button in the Sites tab or run:
              <code>sudo certbot --nginx -d yourdomain.com</code>
            </div>
            {#if sslLoading}
              <div class="center-state"><div class="spinner"></div></div>
            {:else if sslError}
              <EmptyState
                icon={Lock}
                title="Certificates are not readable here"
                description={sslError}
                actionLabel="Retry"
                onAction={loadSslCerts}
              />
            {:else if sslCerts.length === 0}
              <EmptyState
                icon={Lock}
                title="No certificates found"
                description="certbot has not issued a certificate on this host yet."
              />
            {:else}
            <div class="ssl-grid">
              {#each sslCerts as cert}
                <div class="card ssl-card">
                  <div class="ssl-card-header">
                    <span class="ssl-domain"><Lock size={14} />{cert.domain}</span>
                    <span class="badge {cert.status === 'valid' ? 'badge-success' : cert.status === 'expiring' ? 'badge-warning' : 'badge-error'}">
                      {cert.status === 'valid' ? '✓ Valid' : cert.status === 'expiring' ? '⚠ Expiring' : '✗ Expired'}
                    </span>
                  </div>
                  <div class="ssl-meta">
                    <div>Expires: <strong>{cert.expiry}</strong></div>
                    <div class="ssl-days {cert.status}">
                      {cert.days_until_expiry >= 0 ? `${cert.days_until_expiry} days left` : `Expired ${Math.abs(cert.days_until_expiry)} days ago`}
                    </div>
                    <div class="ssl-expiry-bar">
                      <div class="ssl-expiry-fill {cert.status}" style="width: {Math.min(100, Math.max(0, (cert.days_until_expiry / 90) * 100))}%"></div>
                    </div>
                  </div>
                  <div class="ssl-actions">
                    <Button
                      variant="outline" class=" btn-sm"
                      onclick={() => renewCert(cert.domain)}
                      disabled={renewingCert === cert.domain}
                      id={`nginx-renew-${cert.domain}`}
                    >
                      {#if renewingCert === cert.domain}<div class="spinner-sm"></div>{:else}<RefreshCw size={12} />{/if}
                      Renew
                    </Button>
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        {/if}
        </div>

<style>
.tab-section { padding: 0; display: flex; flex-direction: column; gap: 16px; }
.spinner {
    width: 24px; height: 24px;
    border: 2px solid var(--color-border);
    border-top-color: var(--color-accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
.spinner-sm {
    width: 14px; height: 14px;
    border: 2px solid var(--color-border);
    border-top-color: var(--color-accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
    flex-shrink: 0;
  }
.center-state {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 48px;
    color: var(--color-text-muted);
  }
.inspect-copy-icon-btn {
    background: transparent;
    border: none;
    color: var(--color-text-muted);
    cursor: pointer;
    display: flex;
    align-items: center;
    padding: 2px;
    border-radius: 4px;
    transition: color 0.15s;
  }
.inspect-copy-icon-btn:hover {
    color: var(--color-accent);
  }
.ssl-notice {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 16px;
    background: var(--color-info-muted);
    color: var(--color-info);
    border: 1px solid rgba(14,165,233,0.2);
    border-radius: 10px;
    font-size: 13px;
    flex-wrap: wrap;
  }
.ssl-notice code { font-family: var(--font-mono); font-size: 12px; }
.ssl-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 16px; }
.ssl-card { display: flex; flex-direction: column; gap: 12px; }
.ssl-card-header { display: flex; align-items: center; justify-content: space-between; }
.ssl-domain { display: flex; align-items: center; gap: 6px; font-weight: 600; font-size: 14px; }
.ssl-meta { display: flex; flex-direction: column; gap: 6px; font-size: 13px; color: var(--color-text-secondary); }
.ssl-days { font-weight: 600; }
.ssl-days.valid { color: var(--color-success); }
.ssl-days.expiring { color: var(--color-warning); }
.ssl-days:global(.expired) { color: var(--color-error); }
.ssl-expiry-bar {
    height: 4px;
    background: rgba(255,255,255,0.08);
    border-radius: 2px;
    overflow: hidden;
  }
.ssl-expiry-fill { height: 100%; border-radius: 2px; transition: width 0.5s ease; }
.ssl-expiry-fill.valid { background: var(--color-success); }
.ssl-expiry-fill.expiring { background: var(--color-warning); }
.ssl-expiry-fill:global(.expired) { background: var(--color-error); }
.ssl-actions { display: flex; justify-content: flex-end; }
@keyframes pulse {0%, 100% { opacity: 1; transform: scale(1); }50% { opacity: 0.5; transform: scale(0.9); }
}
</style>
