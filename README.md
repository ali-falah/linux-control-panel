<div align="center">

# 🖥️ Linux Control Panel

**A modern, enterprise-grade system management desktop application for Fedora, RHEL, and Linux distributions.**

[![Tauri](https://img.shields.io/badge/Tauri-v2.x-24C8D8?style=for-the-badge&logo=tauri&logoColor=white)](https://tauri.app)
[![Svelte](https://img.shields.io/badge/Svelte-v5.x-FF3E00?style=for-the-badge&logo=svelte&logoColor=white)](https://svelte.dev)
[![Rust](https://img.shields.io/badge/Rust-1.77+-CE422B?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Fedora](https://img.shields.io/badge/Fedora-40%2B-294172?style=for-the-badge&logo=fedora&logoColor=white)](https://fedoraproject.org)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg?style=for-the-badge)](LICENSE)

> A blazing-fast, native desktop application engineered to manage system telemetry, security hardening, systemd services, packages, firewall, network connections, Nginx server blocks, and system configurations — all from a stunning modern UI.

</div>

---

## 🌟 Highlights & Architecture

- ⚡ **Tauri v2 & Svelte 5**: Native Rust performance with ultra-fast Svelte 5 fine-grained reactivity (`$state`, `$derived`, `$effect`).
- 🚀 **Selective Dynamic Loading**: Heavy modules (`NginxManager`, `SecurityAuditor`, `ShellEnv`) are lazy-loaded on demand, keeping initial bundle size (~900KB) and RAM footprint minimal.
- 🕒 **Split Back Button & History Dropdown (`< Back ▾ 🕒`)**: Native browser-like navigation with a unified split Back button and floating dropdown menu for recently visited pages, eliminating sidebar layout shifting.
- 📈 **Persistent Telemetry History**: Thread-safe 60-second rolling history buffer in Rust memory (`TELEMETRY_HISTORY`) ensuring CPU, RAM, and network telemetry graphs hydrate instantly across navigation.
- 🔐 **PolicyKit Privilege Escalation**: Seamless graphical authentication via `pkexec` with structured PolicyKit error handling — **no `sudo` required**.
- 🛠️ **Modular Rust Backend**: Tauri commands organized by feature area, with string-based IPC errors surfaced through the UI's centralized error handler.

---

## 🧰 20 Comprehensive Functional Modules

### 📊 Overview & Telemetry
| Module | Description & Capabilities |
| :--- | :--- |
| 📊 **System Dashboard** | Real-time Hardware & OS specifications (kernel, CPU, GPU, host), active network interfaces summary with type badges, interactive **BTRFS Storage Distribution & Subvolume Trees** (`├─`, `└─`), security audit quick rescan, and event button tooltips. |
| 📈 **System Monitor** | Live CPU utilization sparklines with **Expandable Per-Core Grid (`C0`..`C7`)**, RAM/Swap utilization progress bars, persistent 60s telemetry buffer, **Top Resource Consumers Mini-Panel** (Top 3 CPU & Top 3 RAM processes), **Active Connections Inspector** (filter by `All`, `Listen`, `Estab`, `External` with live search & inline process termination), and process tree manager. |

### 🛡️ Security & Logs
| Module | Description & Capabilities |
| :--- | :--- |
| 🛡️ **Security Auditor** | Automated system hardening audit based on CIS/Fedora benchmarks. Calculates compliance score (% score), categorizes findings (Kernel, Network, User Privileges, System Integrity, Firewall), provides interactive fix guides and 1-click remediation. Exports audit reports in **PDF**, **Styled HTML**, and **JSON** with **Open Downloads Folder** integration. |
| 📜 **Journal Logs & Threats** | Real-time `journalctl` log stream with log level priority filtering (`Error`, `Warning`, `Info`, `Debug`), **Auth Events Tab** (SSH logins, sudo escalations, failed password attempts), **Command Audit Tab** (terminal command auditing), **Threat Detection Tab** (brute-force & unauthorized access analysis), and custom Date/Time range picker. |

### 🌐 Server & Web
| Module | Description & Capabilities |
| :--- | :--- |
| 🔐 **SSH & SSL Vault** | SSH key generation (Ed25519/RSA/ECDSA, optional passphrase via pty), `~/.ssh/config` host profiles with safe block editing, known_hosts inspection, authorized key management, live `sshd -T` hardening audit, local TLS certificate inventory with expiry tracking, remote TLS inspector, and fail2ban jail/ban controls. |
| 🌐 **Nginx Manager** | Nginx virtual host scanner & server block inspector (domains, ports, SSL, document roots), integrated CodeMirror configuration editor, syntax testing (`nginx -t`), live reload (`nginx -s reload`), `access.log` & `error.log` live tail viewers, and Certbot SSL helper. |
| 🌐 **Advanced Network** | NetworkManager adapter and profile inspector with IPv4/IPv6 addressing, MAC/MTU details, subnet calculator and gateway checks, DNS validation and presets, Ethernet/Wi-Fi/bridge profile creation with autoconnect and root-only keyfile secrets, VPN import/create for OpenVPN and WireGuard, and a Cloudflare-backed latency/speed test. |
| 🔥 **Firewall Manager** | Firewalld zone manager across all detected zones, service and TCP/UDP port rules, Rich Rules builder, interface-to-zone bindings with move-to-default, UFW basic-rule mode, listener checks, SSH lockout confirmations, and **Panic Mode Emergency Toggle**. |

### 📦 Package & Application Management
| Module | Description & Capabilities |
| :--- | :--- |
| 📦 **App Manager** | Unified package management across **RPM**, **DNF**, **Flatpak**, and **AppImage**. Category filtering, package search, update checks, package dependency tree inspector, duplicate package detector (Flatpak vs RPM instances), and local AppImage scanner & desktop registration. |
| 🗄️ **Repo Manager** | DNF Repository configuration inspector (`/etc/yum.repos.d/*.repo`), 1-click enable/disable toggles, add custom DNF repositories (`baseurl`, `gpgkey`), GPG key verification, and repository cache refreshing (`dnf makecache`). |
| 📜 **DNF History** | Complete DNF package manager transaction history log (`dnf history`), detailed package modification inspector (packages installed, upgraded, or removed), and 1-Click Transaction Rollback (`dnf history undo`). |
| 🔍 **Copr Browser** | Search community COPR repositories on Fedora COPR, view package listings & author information, and enable/disable COPR repositories (`dnf copr enable`). |

### ⚙️ System & Administration
| Module | Description & Capabilities |
| :--- | :--- |
| ⚙️ **Service Manager** | Systemd Unit Browser (Services, Timers, Sockets, Mounts, Targets), status filtering (`Active`, `Failed`, `Enabled`, `Disabled`), lifecycle controls (Start, Stop, Restart, Enable, Disable, Mask, Unmask), new-unit wizard, editable drop-in override plus read-only effective unit view, boot analyzer, and inline `journalctl -u` log stream. |
| 🔌 **Device Manager** | Searchable hardware inventory (`lshw`) with class filters and an administrator detailed scan for serials/capabilities, a per-device details drawer with **PCI driver reset** and guarded module unload, **SMART health, key indicators, type-aware self-test progress & logs** (`smartctl`), and PCI/USB bus topology (`lspci`, `lsusb`). |
| 👥 **User Manager** | System Users & Groups manager (`/etc/passwd`, `/etc/group`), user creation & deletion, password management, UID/GID config, default shell selector (`bash`, `zsh`, `fish`), **Sudoers Privilege Rule Builder** (`/etc/sudoers.d/`), and SSH Authorized Keys manager (`~/.ssh/authorized_keys`). |
| 💻 **Shell Environment** | Graphical editor for shell environment files (`.bashrc`, `.zshrc`, `.bash_profile`), **Shell Aliases Manager** (create, edit, toggle, delete command aliases), **PATH Variable Visual Manager** (add, reorder, or remove directory paths), and shell config backup helper. |
| 🌐 **Hosts Manager** | Graphical `/etc/hosts` editor with search, status and category filters, an add/edit drawer with IP/hostname/category validation, enable/disable and deletion, right-click row actions (edit, toggle, copy, Nginx VHost), duplicate-mapping warnings, and an exact diff preview before a polkit-authenticated save. |
| ⏱️ **Cron Manager** | User Crontab & System Cron jobs inspector (`/etc/crontab`, `/etc/cron.*`), Visual Cron Expression Builder (Minute, Hour, Day, Month, Day of Week), syntax helper, job enable/disable toggle, and execution log stream. |
| ⚙️ **Env Manager** | Global system environment variables manager (`/etc/environment`), PAM environment inspector (`~/.pam_environment`), create, edit, and remove system-wide environment variables. |

---

## 🛠️ Tech Stack

| Layer | Technology |
|:---|:---|
| **Backend** | Rust, Tauri v2, Tokio Async Process Management |
| **Frontend** | Svelte 5 (Runes `$state`/`$derived`), Vanilla CSS Design System |
| **Editor** | CodeMirror 6 |
| **Icons** | Lucide Svelte |
| **Privilege Escalation** | PolicyKit (`pkexec`) |
| **Packaging** | RPM, AppImage |

---

## 📋 Prerequisites

### System Dependencies (Fedora 40+ / RHEL 9+)

```bash
# Rust Toolchain
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source $HOME/.cargo/env

# Tauri & WebKit System Dependencies
sudo dnf install -y \
  webkit2gtk4.1-devel \
  openssl-devel \
  curl \
  wget \
  file \
  libappindicator-gtk3-devel \
  librsvg2-devel

# Hardware inspection tools used by Device Manager
sudo dnf install -y lshw smartmontools pciutils usbutils

# Node.js (v20+)
sudo dnf install -y nodejs npm
```

---

## 🚀 Installation & Build

```bash
# Clone the repository
git clone https://github.com/ali-falah/linux-control-panel
cd linux-control-panel

# Install frontend dependencies
npm install

# Run in Development Mode (Hot Reload)
npm run tauri:dev

# Production Build (native package for the host: RPM on Fedora, DEB on Debian/Ubuntu)
npm run tauri:build

# Build the AppImage as well
npm run tauri:build:appimage
```

Build outputs will be generated in `src-tauri/target/release/bundle/` (the product name is `Control Panel`, so filenames contain a space):
- `rpm/Control Panel-*.x86_64.rpm`
- `appimage/Control Panel_*.AppImage`

### Install RPM Package

```bash
sudo dnf install ./src-tauri/target/release/bundle/rpm/Control\ Panel-*.x86_64.rpm
```

### Install AppImage

Download the release assets (`Control Panel_*.AppImage`, `lcp-admin`, `com.controlpanel.pkexec.policy`, `50-linux-control-panel.rules`) into the same directory and make the AppImage executable:

```bash
chmod +x "Control Panel_0.3.0_amd64.AppImage"
```

The AppImage is **not a complete package**: it does not install the root helper `lcp-admin` or the PolicyKit policy/rules, and the app only uses `/usr/local/libexec/lcp-admin` or `/usr/bin/lcp-admin` (`src-tauri/src/commands/admin.rs:21-24`). Without these files, privileged actions do not work. Install them once from the release assets:

```bash
sudo install -m 0755 -o root -g root lcp-admin /usr/local/libexec/lcp-admin
sudo install -m 644 com.controlpanel.pkexec.policy /usr/share/polkit-1/actions/
sudo install -m 644 50-linux-control-panel.rules /etc/polkit-1/rules.d/
```

See [PolicyKit Configuration](#-policykit-configuration) for details. The AppImage requires FUSE 2 at runtime; without it, run it with `--appimage-extract-and-run`:

```bash
"./Control Panel_0.3.0_amd64.AppImage" --appimage-extract-and-run
```

---

## 🔐 PolicyKit Configuration

The application uses PolicyKit for graphical privilege escalation — **no `sudo` required**.

All privileged operations go through the small root-owned helper `lcp-admin`.
The only polkit policy the panel installs (or ships) is
`src-tauri/polkit/com.controlpanel.pkexec.policy`, which annotates exactly two
executable paths — `/usr/local/libexec/lcp-admin` (hand install) and
`/usr/bin/lcp-admin` (RPM/DEB) — and nothing else. Generic root programs
(`tee`, `sed`, `cp`, `rm`, `chmod`, shells, …) are **never** annotated, so
`pkexec` on them keeps polkit's built-in `org.freedesktop.policykit.exec`
defaults (a full password prompt, no caching).

For privileged operations (modifying system files, managing services, package
management), install the policy in a root terminal:

```bash
sudo install -m 644 \
  src-tauri/polkit/com.controlpanel.pkexec.policy \
  /usr/share/polkit-1/actions/
```

⚠️ Replace any older copy you may have installed from a previous panel
version. Older releases shipped a policy that annotated generic utilities
with `auth_admin_keep`, which let one password open a five-minute window on
`pkexec`, `tee` or even a shell. Verify your installed copy matches:

```bash
grep -o 'policykit.exec.path">[^<]*' \
  /usr/share/polkit-1/actions/com.controlpanel.pkexec.policy
# every path must end in lcp-admin — any tee/sed/other path means the
# old broken copy is still installed
```

The five-minute authorisation keep (`AUTH_ADMIN_KEEP`) is granted exclusively
by the rules.d rule shipped by the RPM/DEB package at
`/etc/polkit-1/rules.d/50-linux-control-panel.rules` — it matches the helper's
two paths and nothing else. The helper's `install_polkit_rule` action can
repair or reinstall that rule. AppImage builds do not install host system
policy; when using an AppImage, install the helper, policy and rule manually
as shown in [Install AppImage](#install-appimage).

When the rule is missing, the status bar's admin-mode toggle reports it and
offers a **Repair** button: one PolicyKit prompt runs the helper's
`install_polkit_rule` action, which writes only the fixed rule above, and the
installed file is read back and verified. No password is spent on a toggle
that PolicyKit would not keep.

---

## 🧑‍💻 Development & Quality Assurance

```bash
# Check Rust backend compilation
cd src-tauri && cargo check

# Run Rust unit tests
cd src-tauri && cargo test

# Check Svelte/TypeScript diagnostics
npm run check

# Run frontend unit tests
npm test

# Build frontend production bundle
npm run build
```

---

## 📄 License

MIT License — see [LICENSE](LICENSE) for details.

---

<div align="center">


</div>
