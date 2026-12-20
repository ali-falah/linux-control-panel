//! `lcp-admin` — the small, root owned helper that performs privileged
//! actions for the Control Panel.
//!
//! The app never runs a program with root rights itself. It asks the desktop's
//! PolicyKit agent to authorise *this* helper, and the agent runs it as root.
//! Because the helper is the only thing that is ever authorised, a cached
//! authorisation can not be used to run `dnf`, `systemctl` or a shell as root
//! by some other program of the same user.
//!
//! The helper re-validates everything it is asked to do — the program has to
//! be on the allow list and the arguments have to be free of control
//! characters. A shell is never started with `-c`.
//!
//! Usage: `lcp-admin <program> [args…]`; named actions:
//! `lcp-admin <action> [params]` (see `ROOT_ACTIONS`).

#[path = "../../src/utils/root_policy.rs"]
#[allow(dead_code)]
mod root_policy;

use root_policy::{
    ensure_arguments_for_program, ensure_no_shell_escape, ensure_program_allowed,
    ensure_safe_arguments, ensure_repo_file_content, ensure_repo_file_path, resolve_root_program,
    restore_profile_sh_backup_shape, revision_sibling_shape, verify_trusted_binary,
    is_valid_account_name, nginx_config_remove_path_valid, nginx_config_path_valid,
    nginx_link_as_valid, nginx_site_unlink_path_valid, validate_nginx_config_content,
    validate_profile_sh_content, validate_profile_sh_path, validate_hosts_content,
    var_www_is_protected,
    validate_environment_content, ENVIRONMENT_CONTENT_MAX, ENVIRONMENT_PATH,
    HOSTS_CONTENT_MAX, HOSTS_FILE, READ_AUDIT_LOG_ACTION, AUDIT_LOG_AUTH_SELECTOR,
    AUDIT_LOG_AUDIT_SELECTOR, AUDIT_LOG_LINE_LIMIT, AUDIT_LOG_PATH, AUTH_FALLBACK_SENTINEL,
    AUTH_LOG_PATHS,
    firewall_rich_rule_valid, firewall_port_value_valid, firewall_service_name_valid,
    firewall_zone_name_valid, firewall_interface_name_valid, FirewallRichRule,
    FirewallRichRuleAction, FirewallRichRuleElement, FirewallRichRuleFamily,
    check_nmcli_interface_state, process_renice_valid, smart_device_valid,
    var_www_path_valid, NGINX_BACKUPS_DIR, NGINX_CONFIG_CONTENT_MAX, NGINX_SITES_AVAILABLE,
    NGINX_SITES_ENABLED, NGINX_WWW_INSTALL_MAX, PROFILE_CONTENT_MAX, POLKIT_RULE_FILE,
    POLKIT_RULE_TEXT, PROFILE_D_DIR, REPO_CONTENT_MAX, VAR_WWW_DIR,
};

use rustix::fs::{AtFlags, CWD, Gid, Mode, OFlags, Stat, Uid};
use rustix::fd::OwnedFd;
use rustix::fd::AsFd;

/// Where the helper reads local account records from. A
/// `--features test-fixture` build reads the fixture twin instead — the
/// production build has no fixture path compiled in.
#[cfg(not(feature = "test-fixture"))]
const PASSWD_FILE: &str = "/etc/passwd";
#[cfg(feature = "test-fixture")]
const PASSWD_FILE: &str = root_policy::FIXTURE_PASSWD_FILE;

/// The uid/gid the helper treats as the privileged owner of root-owned
/// destination directories (profile.d, repos.d). In production the helper
/// always runs as root (uid/gid 0). A `--features test-fixture` build runs as
/// the invoking test user — whose uid/gid stand in for root there — so the
/// very same ownership checks stay exerciseable against fixture directories.
#[cfg(not(feature = "test-fixture"))]
fn privileged_uid() -> u32 {
    0
}
#[cfg(not(feature = "test-fixture"))]
fn privileged_gid() -> u32 {
    0
}
#[cfg(feature = "test-fixture")]
fn privileged_uid() -> u32 {
    rustix::process::getuid().as_raw()
}

/// Production helper identity gate. The helper is only ever started through
/// PolicyKit/sudo as root; a direct invocation, a setuid mistake or a
/// world-writable install must not be able to run a named action. The
/// fixture build deliberately runs as the test user and is exempt.
#[allow(dead_code)] // used by the production gate and by unit tests
fn privileged_identity_is_root(euid: u32) -> bool {
    euid == 0
}

/// The helper must not rely on the setuid bit: pkexec/sudo set the real uid
/// to 0 as well, so a non-root real uid is a packaging error.
#[allow(dead_code)] // used by the production gate and by unit tests
fn privileged_identity_is_not_setuid(ruid: u32) -> bool {
    ruid == 0
}

/// Refuse to execute anything unless the production helper was started as
/// root and the installed PolicyKit policy is still the shipped, unweakened
/// definition. Called after argument validation and immediately before
/// dispatch, so invalid input still gets its specific validation error while
/// no privileged operation can run without the identity/policy checks. The
/// fixture build is the explicit exception.
fn enforce_production_identity_and_policy() {
    #[cfg(not(feature = "test-fixture"))]
    {
        let euid = rustix::process::geteuid().as_raw();
        if !privileged_identity_is_root(euid) {
            eprintln!(
                "lcp-admin: must run as root (effective uid {euid}); refusing to continue."
            );
            std::process::exit(2);
        }
        // A setuid-root install would also report euid 0. The helper is only
        // ever started by pkexec/sudo, which set the real uid to 0 as well;
        // a non-root real uid therefore means the binary is mispackaged.
        let ruid = rustix::process::getuid().as_raw();
        if !privileged_identity_is_not_setuid(ruid) {
            eprintln!(
                "lcp-admin: must not be installed setuid-root (real uid {ruid}); \
                 invoke the helper through pkexec or sudo."
            );
            std::process::exit(2);
        }
        if let Err(error) = root_policy::verify_installed_polkit_policy() {
            eprintln!(
                "lcp-admin: the installed PolicyKit policy is missing or unsafe: {error}; \
                 refusing to continue. Reinstall src-tauri/polkit/com.controlpanel.pkexec.policy."
            );
            std::process::exit(2);
        }
    }
}

/// Ownership/mode rule for an executable the root helper is about to run.
/// Production accepts only root-owned files; the fixture build also accepts
/// files owned by the invoking test user (the fixture stubs). A file that is
/// writable by group or others is never trusted.
fn binary_identity_trusted(
    owner_uid: u32,
    mode: u32,
    is_file: bool,
    expected_uid: u32,
) -> bool {
    is_file
        && (owner_uid == 0 || owner_uid == expected_uid)
        && mode & 0o022 == 0
}

/// Resolve a program to an absolute path, follow symlinks once and verify the
/// final file is owned by the privileged identity and not writable by other
/// users. Rejecting a symlink outright would break legitimate layouts such as
/// `/bin` -> `/usr/bin` or `dnf` -> `dnf5`; verifying the canonical target
/// keeps those working while still refusing a link to an untrusted file.
fn trusted_program(path: &str) -> Result<String, String> {
    use std::os::unix::fs::MetadataExt;

    if !std::path::Path::new(path).is_absolute() {
        return Err(format!("lcp-admin: refusing a relative program path: {path}"));
    }
    let canonical = std::fs::canonicalize(path)
        .map_err(|e| format!("lcp-admin: {path} could not be resolved ({e})"))?;
    let metadata = std::fs::metadata(&canonical)
        .map_err(|e| format!("lcp-admin: {path} could not be verified ({e})"))?;
    if !binary_identity_trusted(
        metadata.uid(),
        metadata.mode(),
        metadata.is_file(),
        privileged_uid(),
    ) {
        return Err(format!(
            "lcp-admin: refusing to run {path}: it is not a regular file owned by the \
             privileged identity or it is writable by other users"
        ));
    }
    Ok(canonical.to_string_lossy().to_string())
}

/// Resolve a bare executable name (or an absolute path) for a named action.
/// The fixed, root-owned system directories are searched first; the PATH is
/// only a last resort and every candidate must pass `trusted_program`, so a
/// user-writable PATH entry can never win.
fn resolve_trusted_program(name: &str) -> Result<String, String> {
    if name.contains('/') {
        return trusted_program(name);
    }
    #[cfg(feature = "test-fixture")]
    {
        let fixture = format!("/tmp/lcp-admin-test-fixture/bin/{name}");
        if std::path::Path::new(&fixture).is_file() {
            return trusted_program(&fixture);
        }
    }
    for directory in [
        "/usr/bin",
        "/bin",
        "/usr/sbin",
        "/sbin",
        "/usr/local/bin",
        "/usr/local/sbin",
    ] {
        let candidate = format!("{directory}/{name}");
        if std::path::Path::new(&candidate).is_file() {
            if let Ok(path) = trusted_program(&candidate) {
                return Ok(path);
            }
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for directory in path_var.split(':') {
            if directory.is_empty() || !std::path::Path::new(directory).is_absolute() {
                continue;
            }
            let candidate = format!("{directory}/{name}");
            if std::path::Path::new(&candidate).is_file() {
                if let Ok(path) = trusted_program(&candidate) {
                    return Ok(path);
                }
            }
        }
    }
    Err(format!("lcp-admin: {name} was not found in a trusted location"))
}
#[cfg(feature = "test-fixture")]
fn privileged_gid() -> u32 {
    rustix::process::getgid().as_raw()
}

/// The firewall tooling is addressed by absolute path, never by PATH. The
/// fixture build swaps in a stub recording the argv it receives and exits
/// without touching any real firewall.
#[cfg(not(feature = "test-fixture"))]
const FIREWALL_CMD_BIN: &str = "/usr/bin/firewall-cmd";
#[cfg(feature = "test-fixture")]
const FIREWALL_CMD_BIN: &str = "/tmp/lcp-admin-test-fixture/bin/firewall-cmd";
#[cfg(not(feature = "test-fixture"))]
const UFW_CANDIDATES: [&str; 2] = ["/usr/sbin/ufw", "/usr/bin/ufw"];
#[cfg(feature = "test-fixture")]
const UFW_CANDIDATES: [&str; 1] = ["/tmp/lcp-admin-test-fixture/bin/ufw"];

/// The service manager for enabling the firewalld unit. Addressed by
/// absolute path; the fixture build swaps in a stub so tests never touch the
/// host's init system.
#[cfg(not(feature = "test-fixture"))]
const SYSTEMCTL_BIN: &str = "/usr/bin/systemctl";
#[cfg(feature = "test-fixture")]
const SYSTEMCTL_BIN: &str = "/tmp/lcp-admin-test-fixture/bin/systemctl";

/// `ss` is used for best-effort SSH session detection only. The fixture
/// build swaps in a stub so tests can pin the guard behavior without ever
/// touching the real socket table.
#[cfg(not(feature = "test-fixture"))]
const SS_CANDIDATES: [&str; 2] = ["/usr/bin/ss", "/bin/ss"];
#[cfg(feature = "test-fixture")]
const SS_CANDIDATES: [&str; 1] = ["/tmp/lcp-admin-test-fixture/bin/ss"];

fn ss_bin() -> Option<&'static str> {
    SS_CANDIDATES
        .iter()
        .find(|path| std::path::Path::new(path).is_file())
        .copied()
}

/// Package-manager binaries and lock locations are addressed by absolute
/// candidate paths. The fixture build swaps in stubs so tests never touch the
/// host package databases or run a real transaction.
#[cfg(not(feature = "test-fixture"))]
const DNF_CANDIDATES: [&str; 2] = ["/usr/bin/dnf", "/bin/dnf"];
#[cfg(feature = "test-fixture")]
const DNF_CANDIDATES: [&str; 1] = ["/tmp/lcp-admin-test-fixture/bin/dnf"];
#[cfg(not(feature = "test-fixture"))]
const ADD_APT_REPOSITORY_CANDIDATES: [&str; 2] = ["/usr/bin/add-apt-repository", "/bin/add-apt-repository"];
#[cfg(feature = "test-fixture")]
const ADD_APT_REPOSITORY_CANDIDATES: [&str; 1] = ["/tmp/lcp-admin-test-fixture/bin/add-apt-repository"];
#[cfg(not(feature = "test-fixture"))]
const APT_GET_CANDIDATES: [&str; 2] = ["/usr/bin/apt-get", "/bin/apt-get"];
#[cfg(feature = "test-fixture")]
const APT_GET_CANDIDATES: [&str; 1] = ["/tmp/lcp-admin-test-fixture/bin/apt-get"];

/// `ip` is used by the interface-state action and by read-only probes. The
/// fixture build swaps in a stub so a test never changes a real interface.
#[cfg(not(feature = "test-fixture"))]
const IP_CANDIDATES: [&str; 2] = ["/usr/bin/ip", "/bin/ip"];
#[cfg(feature = "test-fixture")]
const IP_CANDIDATES: [&str; 1] = ["/tmp/lcp-admin-test-fixture/bin/ip"];
#[cfg(not(feature = "test-fixture"))]
const DF_CANDIDATES: [&str; 2] = ["/usr/bin/df", "/bin/df"];
#[cfg(feature = "test-fixture")]
const DF_CANDIDATES: [&str; 1] = ["/tmp/lcp-admin-test-fixture/bin/df"];
#[cfg(not(feature = "test-fixture"))]
const UNAME_CANDIDATES: [&str; 2] = ["/usr/bin/uname", "/bin/uname"];
#[cfg(feature = "test-fixture")]
const UNAME_CANDIDATES: [&str; 1] = ["/tmp/lcp-admin-test-fixture/bin/uname"];

/// Security-auditor files all live under this root; the fixture build swaps it
/// below /tmp so tests never touch /etc or /tmp permissions.
#[cfg(not(feature = "test-fixture"))]
const SYSTEMD_UNIT_ROOT: &str = "/etc/systemd/system";
#[cfg(feature = "test-fixture")]
const SYSTEMD_UNIT_ROOT: &str = "/tmp/lcp-admin-test-fixture/systemd/system";
#[cfg(not(feature = "test-fixture"))]
const SECURITY_ETC_ROOT: &str = "/etc";
#[cfg(feature = "test-fixture")]
const SECURITY_ETC_ROOT: &str = "/tmp/lcp-admin-test-fixture/etc";
#[cfg(not(feature = "test-fixture"))]
const SECURITY_TMP_DIR: &str = "/tmp";
#[cfg(feature = "test-fixture")]
const SECURITY_TMP_DIR: &str = "/tmp/lcp-admin-test-fixture/tmp";
#[cfg(not(feature = "test-fixture"))]
const SSHD_CANDIDATES: [&str; 2] = ["/usr/sbin/sshd", "/usr/bin/sshd"];
#[cfg(feature = "test-fixture")]
const SSHD_CANDIDATES: [&str; 1] = ["/tmp/lcp-admin-test-fixture/bin/sshd"];
#[cfg(not(feature = "test-fixture"))]
const SYSCTL_CANDIDATES: [&str; 2] = ["/usr/sbin/sysctl", "/usr/bin/sysctl", ];
#[cfg(feature = "test-fixture")]
const SYSCTL_CANDIDATES: [&str; 1] = ["/tmp/lcp-admin-test-fixture/bin/sysctl"];
#[cfg(not(feature = "test-fixture"))]
const AUTHSELECT_CANDIDATES: [&str; 2] = ["/usr/bin/authselect", "/bin/authselect"];
#[cfg(feature = "test-fixture")]
const AUTHSELECT_CANDIDATES: [&str; 1] = ["/tmp/lcp-admin-test-fixture/bin/authselect"];

fn security_path(rel: &str) -> String {
    format!("{SECURITY_ETC_ROOT}/{rel}")
}

fn sshd_bin() -> Option<&'static str> {
    SSHD_CANDIDATES.iter().find(|p| std::path::Path::new(p).is_file()).copied()
}
fn sysctl_bin() -> Option<&'static str> {
    SYSCTL_CANDIDATES.iter().find(|p| std::path::Path::new(p).is_file()).copied()
}
fn authselect_bin() -> Option<&'static str> {
    AUTHSELECT_CANDIDATES.iter().find(|p| std::path::Path::new(p).is_file()).copied()
}

/// Write one fixed security file atomically: reject symlinks, back up an
/// existing file, write a sibling temp file and rename it into place.
/// Every file the security actions may read, write or remove. No operation
/// accepts a path from the caller; this list is the second line of defence
/// against an accidental future path construction bug.
const SECURITY_MANAGED_FILES: &[&str] = &[
    "ssh/sshd_config",
    "ssh/sshd_config.d/50-idle-timeout.conf",
    "ssh/sshd_config.d/50-banner.conf",
    "sysctl.d/99-hardening.conf",
    "login.defs",
    "tmpfiles.d/tmp-sticky.conf",
    "security/faillock.conf.d/50-hardening.conf",
    "modprobe.d/disable-unused-fs.conf",
    "issue",
    "issue.net",
    "passwd",
    "shadow",
];

/// Resolve one managed relative file, refusing any path outside the list or
/// whose base/parent components are symbolic links (so /etc/ssh symlinked
/// elsewhere cannot redirect a root write).
fn security_checked_path(rel: &str) -> Result<std::path::PathBuf, String> {
    if !SECURITY_MANAGED_FILES.contains(&rel) {
        return Err(format!("lcp-admin: unmanaged security file: {rel}"));
    }
    let base = std::path::Path::new(SECURITY_ETC_ROOT);
    if base
        .symlink_metadata()
        .is_ok_and(|metadata| metadata.file_type().is_symlink())
    {
        return Err(format!("lcp-admin: refusing a symlinked managed root: {SECURITY_ETC_ROOT}"));
    }
    let mut current = base.to_path_buf();
    for component in rel.split('/') {
        current.push(component);
        if let Ok(metadata) = current.symlink_metadata() {
            if metadata.file_type().is_symlink() {
                return Err(format!(
                    "lcp-admin: refusing a managed path containing a symbolic link: {}",
                    current.display()
                ));
            }
        }
    }
    Ok(current)
}

fn security_write_file_impl(rel: &str, content: &str, backup: bool) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let checked = security_checked_path(rel)?;
    let path = checked.to_string_lossy().to_string();
    let existing_mode = std::fs::metadata(&path)
        .ok()
        .map(|metadata| metadata.permissions().mode());
    if std::path::Path::new(&path).symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(format!("lcp-admin: refusing to write through a symbolic link: {path}"));
    }
    if let Some(parent) = std::path::Path::new(&path).parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("lcp-admin: could not create {} ({e})", parent.display()))?;
    }
    if backup && std::path::Path::new(&path).is_file() {
        let backup = format!("{path}.control-panel.bak");
        let _ = std::fs::copy(&path, &backup);
    }
    let tmp = format!("{path}.tmp.{}", std::process::id());
    std::fs::write(&tmp, content)
        .map_err(|e| format!("lcp-admin: could not write {tmp} ({e})"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = existing_mode.unwrap_or(0o644) & 0o7777;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(mode));
    }
    security_ensure_root_owner(&tmp)?;
    if let Err(e) = std::fs::rename(&tmp, &path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("lcp-admin: could not replace {path} ({e})"));
    }
    Ok(())
}

fn security_write_file(rel: &str, content: &str) -> Result<(), String> {
    security_write_file_impl(rel, content, true)
}

fn security_read_file(rel: &str) -> Result<String, String> {
    let path = security_checked_path(rel)?;
    std::fs::read_to_string(&path)
        .map_err(|e| format!("lcp-admin: could not read {} ({e})", path.display()))
}

fn security_remove_file(rel: &str) -> Result<(), String> {
    let path_buf = security_checked_path(rel)?;
    let path = path_buf.to_string_lossy().to_string();
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("lcp-admin: could not remove {path} ({e})")),
    }
}

/// Restore the pre-edit content without overwriting the preserved backup.
fn security_restore_file(rel: &str, content: &str) -> Result<(), String> {
    security_write_file_impl(rel, content, false)
}

fn security_ensure_root_owner(path: &str) -> Result<(), String> {
    #[cfg(feature = "test-fixture")]
    {
        let _ = path;
        Ok(())
    }
    #[cfg(not(feature = "test-fixture"))]
    {
        std::os::unix::fs::chown(path, Some(0), Some(0))
            .map_err(|e| format!("lcp-admin: could not set root ownership on {path} ({e})"))
    }
}

fn command_succeeds(program: &str, args: &[&str]) -> bool {
    let Ok(program) = resolve_trusted_program(program) else {
        return false;
    };
    std::process::Command::new(program)
        .args(args)
        .status()
        .is_ok_and(|status| status.success())
}

fn reload_ssh(required: bool) -> Result<(), String> {
    if !std::path::Path::new(SYSTEMCTL_BIN).is_file() {
        return if required {
            Err("lcp-admin: systemctl is not available".to_string())
        } else {
            Ok(())
        };
    }
    for unit in ["sshd", "ssh"] {
        if command_succeeds(SYSTEMCTL_BIN, &["is-active", "--quiet", unit]) {
            return run_firewall_program(SYSTEMCTL_BIN, &["reload", unit], "systemctl");
        }
    }
    Ok(())
}

/// Rewrite a line-oriented config: drop lines whose first token (ignoring a
/// leading '#') matches one of `keys`, then append the supplied settings.
fn rewrite_settings(
    rel: &str,
    keys: &[&str],
    append: &[(&str, &str)],
) -> Result<(), String> {
    let checked = security_checked_path(rel)?;
    let original = match std::fs::read_to_string(&checked) {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("lcp-admin: could not read {} ({e})", checked.display())),
    };
    let mut kept: Vec<String> = Vec::new();
    for line in original.lines() {
        let trimmed = line.trim_start();
        let without_comment = trimmed.trim_start_matches('#').trim_start();
        let first = without_comment.split_whitespace().next().unwrap_or("");
        if keys.iter().any(|key| first.eq_ignore_ascii_case(key)) {
            continue;
        }
        kept.push(line.to_string());
    }
    for (key, value) in append {
        kept.push(format!("{key} {value}"));
    }
    let mut content = kept.join("\n");
    content.push('\n');
    security_write_file(rel, &content)
}

/// User/group tools, addressed by absolute candidate paths. The fixture build
/// swaps every one for a logging stub so no account or session is touched.
#[cfg(not(feature = "test-fixture"))]
const USER_TOOL_CANDIDATES: &[&[&str]] = &[
    &["/usr/sbin/useradd", "/usr/bin/useradd"],
    &["/usr/sbin/userdel", "/usr/bin/userdel"],
    &["/usr/sbin/usermod", "/usr/bin/usermod"],
    &["/usr/bin/gpasswd", "/usr/bin/gpasswd"],
    &["/usr/bin/passwd", "/usr/bin/passwd"],
    &["/usr/sbin/chpasswd", "/usr/bin/chpasswd"],
    &["/usr/sbin/groupadd", "/usr/bin/groupadd"],
    &["/usr/sbin/groupdel", "/usr/bin/groupdel"],
    &["/usr/bin/loginctl", "/bin/loginctl"],
];
#[cfg(feature = "test-fixture")]
const USER_TOOL_CANDIDATES: &[&[&str]] = &[
    &["/tmp/lcp-admin-test-fixture/bin/useradd"],
    &["/tmp/lcp-admin-test-fixture/bin/userdel"],
    &["/tmp/lcp-admin-test-fixture/bin/usermod"],
    &["/tmp/lcp-admin-test-fixture/bin/gpasswd"],
    &["/tmp/lcp-admin-test-fixture/bin/passwd"],
    &["/tmp/lcp-admin-test-fixture/bin/chpasswd"],
    &["/tmp/lcp-admin-test-fixture/bin/groupadd"],
    &["/tmp/lcp-admin-test-fixture/bin/groupdel"],
    &["/tmp/lcp-admin-test-fixture/bin/loginctl"],
];

fn user_tool(index: usize) -> Option<&'static str> {
    USER_TOOL_CANDIDATES
        .get(index)?
        .iter()
        .find(|path| std::path::Path::new(path).is_file())
        .copied()
}

fn require_user_tool(index: usize, label: &str) -> Result<&'static str, String> {
    user_tool(index)
        .ok_or_else(|| format!("lcp-admin: {label} is not available on this system"))
}
#[cfg(not(feature = "test-fixture"))]
const PACKAGE_LOCK_PATHS: &[&str] = &[
    "/run/dnf.pid",
    "/run/dnf.lock",
    "/var/cache/dnf/dnf.pid",
    "/var/lib/dpkg/lock-frontend",
    "/var/lib/dpkg/lock",
    "/var/lib/apt/lists/lock",
];
#[cfg(feature = "test-fixture")]
const PACKAGE_LOCK_PATHS: &[&str] = &["/tmp/lcp-admin-test-fixture/ctl/pkg-lock"];
const PACKAGE_MIN_FREE_BYTES: u64 = 512 * 1024 * 1024;

fn dnf_bin() -> Option<&'static str> {
    DNF_CANDIDATES
        .iter()
        .find(|path| std::path::Path::new(path).is_file())
        .copied()
}

fn apt_get_bin() -> Option<&'static str> {
    APT_GET_CANDIDATES
        .iter()
        .find(|path| std::path::Path::new(path).is_file())
        .copied()
}

fn df_bin() -> Option<&'static str> {
    DF_CANDIDATES
        .iter()
        .find(|path| std::path::Path::new(path).is_file())
        .copied()
}

fn uname_bin() -> Option<&'static str> {
    UNAME_CANDIDATES
        .iter()
        .find(|path| std::path::Path::new(path).is_file())
        .copied()
}

mod firewall;
use firewall::*;

mod package;
use package::*;

mod user;
use user::*;

mod security;
use security::*;

mod unit;
use unit::*;

mod nginx;
use nginx::*;

fn add_apt_repository_bin() -> Option<&'static str> {
    ADD_APT_REPOSITORY_CANDIDATES
        .iter()
        .find(|p| std::path::Path::new(p).is_file())
        .copied()
}

fn ip_bin() -> Option<&'static str> {
    IP_CANDIDATES
        .iter()
        .find(|p| std::path::Path::new(p).is_file())
        .copied()
}

/// `nmcli_interface_state <iface> <up|down>`: the one root path that changes an
/// interface's administrative state. The loopback guard is enforced by the
/// shared validator before the fixed `ip link set` argv is built.
fn nmcli_interface_state_action(iface: &str, direction: &str) -> Result<(), String> {
    check_nmcli_interface_state(&[iface.to_string(), direction.to_string()])?;
    let ip = ip_bin().ok_or_else(|| "lcp-admin: ip is not available".to_string())?;
    run_firewall_program(ip, &["link", "set", "dev", iface, direction], "ip")
}

/// `copr_manage <enable|disable> <owner/project>`: the Copr/PPA action. dnf
/// is preferred; add-apt-repository runs only when dnf is not installed and
/// only for `ppa:` repositories (or bare owner/project, which is prefixed).
fn copr_manage_action(verb: &str, repo: &str) -> Result<(), String> {
    root_policy::copr_verb_valid(verb)?;
    root_policy::copr_repo_valid(repo)?;

    if let Some(dnf) = dnf_bin() {
        if repo.starts_with("ppa:") {
            return Err(
                "lcp-admin: ppa: repositories require add-apt-repository; dnf is the active manager"
                    .to_string(),
            );
        }
        return run_firewall_program(dnf, &["copr", verb, repo, "-y"], "dnf");
    }

    if let Some(apt) = add_apt_repository_bin() {
        let repo_arg = if repo.starts_with("ppa:") {
            repo.to_string()
        } else {
            format!("ppa:{repo}")
        };
        if verb == "enable" {
            return run_firewall_program(apt, &["-y", &repo_arg], "add-apt-repository");
        }
        return run_firewall_program(apt, &["--remove", "-y", &repo_arg], "add-apt-repository");
    }

    Err("lcp-admin: neither dnf nor add-apt-repository is available".to_string())
}

/// Parse the real UID from `/proc/<pid>/status` content. The first `Uid:`
/// field is the real UID; a missing or malformed line is refused.
fn process_owner_uid_from_status(text: &str) -> Result<u32, String> {
    let line = text
        .lines()
        .find(|line| line.starts_with("Uid:"))
        .ok_or_else(|| "lcp-admin: the process status has no Uid line".to_string())?;
    let real_uid = line
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| "lcp-admin: the process status has no real UID".to_string())?;
    real_uid
        .parse::<u32>()
        .map_err(|_| "lcp-admin: the process real UID is not numeric".to_string())
}

/// Verify that a process status document belongs to the invoking user.
fn process_owner_is_invoking_user(text: &str, invoking_uid: u32) -> Result<(), String> {
    let owner = process_owner_uid_from_status(text)?;
    if owner != invoking_uid {
        return Err(format!(
            "lcp-admin: the process belongs to another user (owner {owner}, invoking {invoking_uid})"
        ));
    }
    Ok(())
}

/// Read a process status document from `/proc`, for the ownership check the
/// renice action performs before touching another process.
fn process_status_text(pid: u32) -> Result<String, String> {
    std::fs::read_to_string(format!("/proc/{pid}/status"))
        .map_err(|e| format!("lcp-admin: the process {pid} status could not be read ({e})"))
}

/// `process_renice <pid> <priority>`: the privileged negative-niceness action.
fn process_renice_action(pid: &str, priority: &str) -> Result<(), String> {
    let pid: u32 = pid
        .parse()
        .map_err(|_| "lcp-admin: the pid must be numeric".to_string())?;
    let priority: i32 = priority
        .parse()
        .map_err(|_| "lcp-admin: the priority must be numeric".to_string())?;
    process_renice_valid(pid, priority)?;
    if !std::path::Path::new(&format!("/proc/{pid}")).exists() {
        return Err(format!("lcp-admin: process {pid} no longer exists"));
    }
    let invoking_uid = invoking_uid().ok_or_else(|| {
        "lcp-admin: the invoking user could not be determined; refusing to renice".to_string()
    })?;
    let status = process_status_text(pid)?;
    process_owner_is_invoking_user(&status, invoking_uid)?;
    let priority_text = priority.to_string();
    let pid_text = pid.to_string();
    let renice = resolve_trusted_program("renice")?;
    run_firewall_program(
        &renice,
        &["-n", &priority_text, "-p", &pid_text],
        "renice",
    )
}

/// `smart_health <device>`: read-only SMART health/identity output. The app
/// parses stdout, so the action writes the verified smartctl stdout through.
fn smart_health_action(device: &str) -> Result<(), String> {
    smart_device_valid(device)?;
    let smartctl = resolve_trusted_program("smartctl")?;
    let output = std::process::Command::new(smartctl)
        .args(["-H", "-i", device])
        .output()
        .map_err(|e| format!("lcp-admin: smartctl could not be started ({e})"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if stderr.is_empty() { stdout } else { stderr };
        return Err(if detail.is_empty() {
            format!("lcp-admin: smartctl failed with exit status {}", output.status)
        } else {
            format!("lcp-admin: smartctl failed: {detail}")
        });
    }
    use std::io::Write;
    std::io::stdout()
        .write_all(&output.stdout)
        .map_err(|e| format!("lcp-admin: could not write smartctl output ({e})"))?;
    Ok(())
}

/// Named actions the helper performs itself, instead of executing a root
/// program. Their arguments are validated by `check_helper_action` in
/// root_policy.rs, so the helper only ever `exec`s programs for the generic
/// allow-listed calls.
///
/// This gate list must contain exactly the same action names as
/// `HELPER_ACTIONS` in root_policy.rs — a name missing here is never
/// dispatched and falls through to program resolution ("program X was not
/// found"). Unit tests in this file assert the two lists are equal; a
/// compile-time assertion below keeps them identical at build time too.
///
/// `write_repo_file` and `write_hosts_file` reuse the shared root_policy
/// validators and the descriptor-pinned write core below. They replace the
/// app's old shell-script write channel, which stays fail-closed.
const ROOT_ACTIONS: &[&str] = &[
    "admin_keep", "install_polkit_rule", "read_user_ssh_keys", READ_AUDIT_LOG_ACTION,
    "write_user_ssh_keys",
    "write_profile_sh", "write_environment_file", "write_hosts_file", "write_repo_file",
    "restore_profile_sh",
    "nginx_config_install", "nginx_config_backup", "nginx_restore_backup",
    "nginx_link_site", "nginx_unlink_site", "nginx_config_remove",
    "nginx_www_fs", "nginx_www_install",
    "nmcli_connection_save", "nmcli_connection_delete", "nmcli_connection_import",
    "nmcli_connection_up", "nmcli_connection_down",
    "repo_toggle_enable", "repo_toggle_disable",
    "repo_add",
    "repo_delete", "repo_makecache", "repo_clean_cache",
    "repo_config_manager_set", "repo_config_manager_unset",
    "firewall_zone_rule", "firewall_rich_rule",
    "firewall_panic",
    "firewall_interface_zone",
    "firewall_enable_hardened",
    "pkg_maintenance",
    "dnf_history_undo",
    "user_add",
    "user_delete",
    "user_set_password",
    "user_toggle_sudo",
    "user_modify_group",
    "group_manage",
    "user_lock",
    "session_kill",
    "security_service_toggle",
    "security_ctrl_alt_del",
    "security_apply",
    "security_ssh_param",
    "security_kernel_param",
    "security_lock_account",
    "audit_setup",
    "unit_action",
    "unit_dropin_write",
    "unit_create",
    "unit_daemon_reload",
    "copr_manage",
    "nmcli_interface_state",
    "process_renice",
    "smart_health",
    "nm_store_keyfile_secret",
];

const fn const_str_eq(left: &str, right: &str) -> bool {
    let left = left.as_bytes();
    let right = right.as_bytes();
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0;
    while index < left.len() {
        if left[index] != right[index] {
            return false;
        }
        index += 1;
    }
    true
}

// Compile-time gate for the shared action list: the helper may only
// dispatch names present in both lists, so a name added on one side
// cannot silently become unreachable on the other.
const _: () = {
    let dispatch = ROOT_ACTIONS;
    let validated = root_policy::HELPER_ACTIONS;
    assert!(
        dispatch.len() == validated.len(),
        "ROOT_ACTIONS and HELPER_ACTIONS must contain the same actions"
    );
    let mut index = 0;
    while index < dispatch.len() {
        assert!(
            const_str_eq(dispatch[index], validated[index]),
            "ROOT_ACTIONS and HELPER_ACTIONS differ at the same position"
        );
        index += 1;
    }
};

/// Read everything the caller pipes into the helper (up to `limit + 1`
/// bytes); larger input is refused. Every named action's content channel is
/// stdin, so hostile apps can only influence the action's document, never its
/// argv.
fn read_stdin_content(limit: u64, what: &str) -> Result<String, String> {
    use std::io::Read;
    let mut content = String::new();
    match std::io::BufReader::new(std::io::stdin())
        .take(limit + 1)
        .read_to_string(&mut content)
    {
        Ok(_) if content.len() as u64 > limit => {
            Err(format!("lcp-admin: the {what} is too large."))
        }
        Ok(_) => Ok(content),
        Err(_) => Err(format!("lcp-admin: the {what} is not valid UTF-8 (or unreadable).")),
    }
}

/// The byte-exact twin of `read_stdin_content` for the web-file install:
/// binary content is legitimate there (images, archives, fonts), so no
/// UTF-8 or NUL rule can apply — only the size limit.
fn read_stdin_bytes(limit: u64, what: &str) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut content = Vec::new();
    match std::io::BufReader::new(std::io::stdin())
        .take(limit + 1)
        .read_to_end(&mut content)
    {
        Ok(_) if content.len() as u64 > limit => {
            Err(format!("lcp-admin: the {what} is too large."))
        }
        Ok(_) => Ok(content),
        Err(_) => Err(format!("lcp-admin: the {what} could not be read.")),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let Some(requested) = args.first() else {
        eprintln!("lcp-admin: no program given.");
        std::process::exit(2);
    };

    // Named actions are dispatched before any program resolution: their first
    // argument is an action name, not a program. Each action returns its own
    // result — the process only reaches exit 0 for an operation that
    // succeeded, and exit 2 (with the reason on stderr) for everything else.
    if ROOT_ACTIONS.contains(&requested.as_str()) {
        // Re-run the shared named-action gate inside the helper itself. The
        // app already validates before building the call, but a direct helper
        // invocation skips that layer; the action-specific validators remain
        // the last line of defence.
        if let Err(message) = ensure_arguments_for_program("lcp-admin", &args) {
            eprintln!("lcp-admin: {message}");
            std::process::exit(2);
        }
        enforce_production_identity_and_policy();
        let outcome = if requested == "admin_keep" {
            // Exists only to take the panel's one kept authorisation: the
            // polkit rule grants AUTH_ADMIN_KEEP to this helper and the
            // authorisation is stored for the invoking process. No file is
            // opened, no data is read or written, nothing is printed.
            if args.len() == 1 {
                Ok(())
            } else {
                Err(format!("lcp-admin: the action '{requested}' takes no further arguments."))
            }
        } else if requested == "install_polkit_rule" {
            if args.len() == 1 {
                install_polkit_rule_action()
            } else {
                Err(format!("lcp-admin: the action '{requested}' takes no further arguments."))
            }
        } else if requested == READ_AUDIT_LOG_ACTION {
            if args.len() == 2 {
                read_audit_log_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one log selector."
                ))
            }
        } else if requested == "write_profile_sh" {
            if args.len() == 2 {
                write_profile_sh_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one profile file path."
                ))
            }
        } else if requested == "write_environment_file" {
            if args.len() == 1 {
                write_environment_file_action()
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes no arguments; the content arrives on stdin."
                ))
            }
        } else if requested == "write_hosts_file" {
            if args.len() == 1 {
                write_hosts_file_action()
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes no arguments; the content arrives on stdin."
                ))
            }
        } else if requested == "write_repo_file" {
            if args.len() == 2 {
                write_repo_file_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one repository file path."
                ))
            }
        } else if requested == "restore_profile_sh" {
            if args.len() == 3 {
                restore_profile_sh_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one profile file path and one backup sibling path."
                ))
            }
        } else if requested == "nginx_config_install" {
            if args.len() == 2 {
                nginx_config_install_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one nginx configuration path."
                ))
            }
        } else if requested == "nginx_config_backup" {
            if args.len() == 2 {
                nginx_config_backup_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one existing nginx configuration path."
                ))
            }
        } else if requested == "nginx_restore_backup" {
            if args.len() == 3 {
                nginx_restore_backup_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one nginx destination path and one backup sibling path."
                ))
            }
        } else if requested == "nginx_link_site" {
            if args.len() == 3 {
                nginx_link_site_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one sites-available path and one sites-enabled path."
                ))
            }
        } else if requested == "nginx_unlink_site" {
            if args.len() == 2 {
                nginx_unlink_site_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one sites-enabled symlink path to remove."
                ))
            }
        } else if requested == "nginx_config_remove" {
            if args.len() == 2 {
                nginx_config_remove_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one nginx configuration path to remove."
                ))
            }
        } else if requested == "nginx_www_fs" {
            if args.len() >= 2 {
                nginx_www_fs_action(&args[1..])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes a sub-command: mkdir, remove or rename."
                ))
            }
        } else if requested == "nginx_www_install" {
            if args.len() == 2 {
                nginx_www_install_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one web-root destination path."
                ))
            }
        } else if requested == "nmcli_connection_save" {
            nmcli_connection_save_action(&args)
        } else if requested == "nmcli_connection_delete" {
            if args.len() == 2 {
                nmcli_connection_delete_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one connection UUID."
                ))
            }
        } else if requested == "nmcli_connection_up" {
            if args.len() == 2 {
                nmcli_connection_up_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one connection UUID."
                ))
            }
        } else if requested == "nmcli_connection_down" {
            if args.len() == 2 {
                nmcli_connection_down_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one connection UUID."
                ))
            }
        } else if requested == "nmcli_connection_import" {
            if args.len() == 3 {
                nmcli_connection_import_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly an import type and a file path."
                ))
            }
        } else if requested == "nm_store_keyfile_secret" {
            if args.len() == 3 {
                nm_store_keyfile_secret_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes a connection name and vpn-password|wifi-psk."
                ))
            }
        } else if requested == "repo_toggle_enable" {
            if args.len() == 3 {
                repo_toggle_enable_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly a repo file path and a repo id."
                ))
            }
        } else if requested == "repo_toggle_disable" {
            if args.len() == 3 {
                repo_toggle_disable_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly a repo file path and a repo id."
                ))
            }
        } else if requested == "firewall_zone_rule" {
            // Optional trailing confirmation: [verb, zone, kind, value,
            // confirm?]. Only the exact literal authorizes.
            match firewall_confirm_split(&args, 5, 6) {
                Ok((args, confirmed)) => match firewall_action_add(&args[1], requested) {
                    Ok(add) => {
                        firewall_zone_rule_action(add, &args[2], &args[3], &args[4], confirmed)
                    }
                    Err(error) => Err(error),
                },
                Err(error) => Err(error),
            }
        } else if requested == "firewall_rich_rule" {
            // Optional trailing confirmation: [verb, zone, rule, confirm?].
            match firewall_confirm_split(&args, 4, 5) {
                Ok((args, confirmed)) => match firewall_action_add(&args[1], requested) {
                    Ok(add) => firewall_rich_rule_action(add, &args[2], &args[3], confirmed),
                    Err(error) => Err(error),
                },
                Err(error) => Err(error),
            }
        } else if requested == "firewall_interface_zone" {
            // Optional trailing confirmation: [zone, interface, confirm?].
            // There is no add/remove verb: the change op moves the binding.
            match firewall_confirm_split(&args, 3, 4) {
                Ok((args, confirmed)) => {
                    firewall_interface_zone_action(&args[1], &args[2], confirmed)
                }
                Err(error) => Err(error),
            }
        } else if requested == "firewall_enable_hardened" {
            // Optional trailing confirmation: [firewalld|ufw, confirm?].
            match firewall_confirm_split(&args, 2, 3) {
                Ok((args, confirmed)) => {
                    firewall_enable_hardened_action(&args[1], confirmed)
                }
                Err(error) => Err(error),
            }
        } else if requested == "process_renice" {
            if args.len() == 3 {
                process_renice_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes a pid and a priority."
                ))
            }
        } else if requested == "smart_health" {
            if args.len() == 2 {
                smart_health_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one device path."
                ))
            }
        } else if requested == "nmcli_interface_state" {
            if args.len() == 3 {
                nmcli_interface_state_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes an interface name and up|down."
                ))
            }
        } else if requested == "copr_manage" {
            if args.len() == 3 {
                copr_manage_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes enable|disable and a Copr repository."
                ))
            }
        } else if requested == "unit_daemon_reload" {
            if args.len() == 1 {
                unit_daemon_reload_action()
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes no further arguments."
                ))
            }
        } else if requested == "audit_setup" {
            if args.len() == 1 {
                audit_setup_action()
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes no arguments."
                ))
            }
        } else if requested == "unit_action" {
            if args.len() == 3 {
                unit_action_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes a verb and a unit name."
                ))
            }
        } else if requested == "unit_create" {
            if args.len() == 2 {
                unit_create_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one unit name."
                ))
            }
        } else if requested == "unit_dropin_write" {
            if args.len() == 2 {
                unit_dropin_write_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one unit name."
                ))
            }
        } else if requested == "security_apply" {
            if args.len() == 2 {
                security_apply_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one security operation."
                ))
            }
        } else if requested == "security_ssh_param" {
            if args.len() == 3 {
                security_ssh_param_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes an SSH parameter and its value."
                ))
            }
        } else if requested == "security_kernel_param" {
            if args.len() == 3 {
                security_kernel_param_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes a sysctl key and its value."
                ))
            }
        } else if requested == "security_lock_account" {
            if args.len() == 1 {
                security_lock_account_action(None)
            } else if args.len() == 2 {
                security_lock_account_action(Some(&args[1]))
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes an optional account name."
                ))
            }
        } else if requested == "security_service_toggle" {
            if args.len() == 3 {
                security_service_toggle_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes a service name and enable|disable."
                ))
            }
        } else if requested == "security_ctrl_alt_del" {
            if args.len() == 2 {
                security_ctrl_alt_del_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes mask|unmask."
                ))
            }
        } else if requested == "user_add" {
            if args.len() == 2 {
                user_add_action(&args[1], None)
            } else if args.len() == 3 {
                user_add_action(&args[1], Some(&args[2]))
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes an account name and an optional full name."
                ))
            }
        } else if requested == "user_delete" {
            match args.as_slice() {
                [_, username] => user_delete_action(username, false),
                [_, username, flag] if flag == "remove-home" => user_delete_action(username, true),
                _ => Err(format!(
                    "lcp-admin: the action '{requested}' takes an account name and the optional literal 'remove-home'."
                )),
            }
        } else if requested == "user_set_password" {
            if args.len() == 2 {
                user_set_password_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one account name."
                ))
            }
        } else if requested == "user_toggle_sudo" {
            match args.as_slice() {
                [_, username, verb] if verb == "grant" => user_toggle_sudo_action(username, true),
                [_, username, verb] if verb == "revoke" => user_toggle_sudo_action(username, false),
                _ => Err(format!(
                    "lcp-admin: the action '{requested}' takes an account name and grant|revoke."
                )),
            }
        } else if requested == "user_modify_group" {
            match args.as_slice() {
                [_, username, group, verb] if verb == "add" => {
                    user_modify_group_action(username, group, true)
                }
                [_, username, group, verb] if verb == "remove" => {
                    user_modify_group_action(username, group, false)
                }
                _ => Err(format!(
                    "lcp-admin: the action '{requested}' takes an account name, a group name and add|remove."
                )),
            }
        } else if requested == "group_manage" {
            if args.len() == 3 {
                group_manage_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes add|delete and a group name."
                ))
            }
        } else if requested == "user_lock" {
            match args.as_slice() {
                [_, username, verb] if verb == "lock" => user_lock_action(username, true),
                [_, username, verb] if verb == "unlock" => user_lock_action(username, false),
                _ => Err(format!(
                    "lcp-admin: the action '{requested}' takes an account name and lock|unlock."
                )),
            }
        } else if requested == "session_kill" {
            if args.len() == 2 {
                session_kill_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one session id."
                ))
            }
        } else if requested == "dnf_history_undo" {
            // Optional trailing confirmation: [id, confirm?]. Only the exact
            // literal authorizes a rollback whose preview is risky.
            match firewall_confirm_split(&args, 2, 3) {
                Ok((args, confirmed)) => dnf_history_undo_action(&args[1], confirmed),
                Err(error) => Err(error),
            }
        } else if requested == "pkg_maintenance" {
            if args.len() == 2 {
                pkg_maintenance_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one maintenance operation."
                ))
            }
        } else if requested == "firewall_panic" {
        // Optional trailing confirmation: [verb, confirm?]. No zone
        // argument: panic mode applies globally.
        match firewall_confirm_split(&args, 2, 3) {
            Ok((args, confirmed)) => match args[1].as_str() {
                "enable" | "disable" => {
                    firewall_panic_action(args[1] == "enable", confirmed)
                }
                other => Err(format!(
                    "lcp-admin: the firewall_panic verb must be enable or disable, got: {other}"
                )),
            },
            Err(error) => Err(error),
        }
        } else if requested == "repo_add" {
            if args.len() == 2 {
                repo_add_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly a repository URL."
                ))
            }
        } else if requested == "repo_delete" {
            if args.len() == 2 {
                repo_delete_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one repository file path."
                ))
            }
        } else if requested == "repo_makecache" {
            if args.len() == 1 {
                repo_makecache_action()
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes no further arguments."
                ))
            }
        } else if requested == "repo_clean_cache" {
            if args.len() == 2 {
                repo_clean_cache_action(&args[1])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly one repository id."
                ))
            }
        } else if requested == "repo_config_manager_set" {
            if args.len() == 3 {
                repo_config_manager_set_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly a repository id and 0 or 1."
                ))
            }
        } else if requested == "repo_config_manager_unset" {
            if args.len() == 3 {
                repo_config_manager_unset_action(&args[1], &args[2])
            } else {
                Err(format!(
                    "lcp-admin: the action '{requested}' takes exactly a repository id and an option name."
                ))
            }
        } else if args.len() == 2 {
            let account = &args[1];
            is_valid_account_name(account).and_then(|_| {
                if requested == "read_user_ssh_keys" {
                    read_user_ssh_keys_action(account)
                } else {
                    write_user_ssh_keys_action(account)
                }
            })
        } else {
            Err(format!(
                "lcp-admin: the action '{requested}' takes exactly one account name."
            ))
        };
        match outcome {
            Ok(()) => {
                use std::io::Write;
                let _ = std::io::stdout().flush();
                std::process::exit(0);
            }
            Err(message) => {
                // policy errors arrive without the helper's own prefix;
                // CONFIRMATION_REQUIRED must reach the app with its exact
                // prefix intact — the caller retries on that literal.
                let line = if message.starts_with("CONFIRMATION_REQUIRED:")
                    || message.starts_with("RECOVERY_REQUIRED:")
                {
                    message.clone()
                } else if let Some(rest) = message.strip_prefix("lcp-admin: ") {
                    format!("lcp-admin: {rest}")
                } else {
                    format!("lcp-admin: {message}")
                };
                eprintln!("{line}");
                std::process::exit(2);
            }
        }
    }

    // The program has to be resolved to an absolute path before it is checked
    // — otherwise a relative name could pick up a program from the PATH.
    let Some(program) = resolve_root_program(requested) else {
        eprintln!("lcp-admin: the program '{requested}' was not found.");
        std::process::exit(2);
    };
    let rest: Vec<String> = args[1..].to_vec();

    if let Err(message) = ensure_program_allowed(&program)
        .and_then(|_| ensure_no_shell_escape(&program, &rest))
        .and_then(|_| ensure_safe_arguments(&rest))
        .and_then(|_| ensure_arguments_for_program(&program, &rest))
        .and_then(|_| verify_trusted_binary(&program))
    {
        eprintln!("lcp-admin: {message}");
        std::process::exit(2);
    }

    enforce_production_identity_and_policy();

    // `exec` replaces the helper with the program, so the exit status and the
    // output of the program are the ones the app sees.
    use std::os::unix::process::CommandExt;
    let error = std::process::Command::new(&program).args(&rest).exec();
    eprintln!("lcp-admin: could not start {program}: {error}");
    std::process::exit(2);
}

/// The `install_polkit_rule` action: writes the PolicyKit rule to its one,
/// fixed location so the bootstrap does not need a shell, a temp file in a
/// user-writable directory or base64 in a script.
///
/// The rule text arrives on stdin and is written to `POLKIT_RULE_FILE` only
/// when it is byte-identical to the shared `POLKIT_RULE_TEXT` constant the
/// helper carries itself. The app cannot smuggle a different rule through —
/// even if it were compromised, the strongest it can grant is still exactly
/// "the helper may run as root".
fn install_polkit_rule_action() -> Result<(), String> {
    // The rule is small; refuse anything larger before reading it.
    const MAX_RULE_BYTES: u32 = 128 * 1024;

    let content = read_stdin_content(u64::from(MAX_RULE_BYTES), "rule content")?;

    if content != POLKIT_RULE_TEXT {
        return Err(format!(
            "lcp-admin: the rule content does not match the rule this helper installs; refusing to write '{POLKIT_RULE_FILE}'."
        ));
    }

    // Atomic replacement: write the sibling temp file, then rename over the
    // destination. rename(2) keeps the previous rule until the very last
    // moment and never leaves a half-written rules.d entry (an unreadable
    // rules.d entry makes polkit ignore *all* rules). The temp name is fixed
    // but that cannot race into a mixed file: every run that reaches the
    // write carries the same byte-identical content, and rename(2) itself is
    // atomic. The file ends up root:root implicitly — the helper runs as root.
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;
    let temp = std::path::Path::new(POLKIT_RULE_FILE).with_extension("rules.tmp");
    let _ = std::fs::remove_file(&temp);
    if let Err(error) = std::fs::write(&temp, content.as_bytes())
        .and_then(|_| std::fs::set_permissions(&temp, Permissions::from_mode(0o644)))
        .and_then(|_| std::fs::rename(&temp, POLKIT_RULE_FILE))
    {
        let _ = std::fs::remove_file(&temp);
        return Err(format!("lcp-admin: could not install the rule: {error}"));
    }
    Ok(())
}

mod fs_core;
use fs_core::*;

mod nm;
use nm::*;

mod repo;
use repo::*;

