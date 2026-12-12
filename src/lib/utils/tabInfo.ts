import {
  Activity,
  KeyRound,
  Layers,
  LayoutDashboard,
  LayoutGrid,
  Package,
  Shield,
  ShieldCheck,
  Server,
  Users,
  Clock,
  FileText,
  Wifi,
  Globe,
  Settings2,
  HardDrive,
  Terminal,
  Database
} from '@lucide/svelte';

/**
 * Breadcrumb labels for every module. Shared by PageHeader and the title bar so
 * the current page is named in exactly one place.
 */
export const TAB_INFO: Record<string, { label: string; icon: any }> = {
  'system-dashboard': { label: 'Dashboard', icon: LayoutDashboard },
  'system-monitor': { label: 'Monitoring', icon: Activity },
  'app-manager': { label: 'App Manager', icon: LayoutGrid },
  'repo-manager': { label: 'Repo Manager', icon: Database },
  'dnf-history': { label: 'DNF Manager', icon: Package },
  'copr-browser': { label: 'Copr Browser', icon: Package },
  'journal-logs': { label: 'Journal Logs', icon: FileText },
  'service-manager': { label: 'Service Manager', icon: Settings2 },
  'device-manager': { label: 'Device Manager', icon: HardDrive },
  'network-manager': { label: 'Advanced Network', icon: Wifi },
  'hosts-manager': { label: 'Hosts Manager', icon: Globe },
  'firewall-manager': { label: 'Firewall Manager', icon: Shield },
  'security-auditor': { label: 'Security Auditor', icon: ShieldCheck },
  'nginx-manager': { label: 'Nginx Manager', icon: Server },
  'user-manager': { label: 'Users & Groups', icon: Users },
  'env-manager': { label: 'Environment', icon: FileText },
  'shell-env': { label: 'Shell Environment', icon: Terminal },
  'cron-manager': { label: 'Scheduled Tasks', icon: Clock },
  'pm2-manager': { label: 'PM2 Manager', icon: Layers },
  'ssh-cert-manager': { label: 'SSH & SSL Vault', icon: KeyRound },
};

/**
 * Features hidden from navigation and quick search until Advanced features is
 * enabled. `Sidebar` matches tab ids, `GlobalSearchModal` matches tab ids and
 * standalone search-entry ids — the list lives only here.
 */
export const ADVANCED_ONLY_IDS: readonly string[] = [
  'nginx-manager',
  'pm2-manager',
  'hosts-manager',
  'ssh-cert-manager',
  'security-auditor',
  'cron-manager',
  'env-manager',
  'shell-env',
  'copr-browser', // standalone page only; the Repo Manager subtab stays visible
  'tab-services-boot-analyzer',
];

export function isAdvancedOnly(id: string | undefined | null): boolean {
  return !!id && ADVANCED_ONLY_IDS.includes(id);
}
