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

/// Look a local account up in `/etc/passwd` — by exact name match, never by
/// path arithmetic. Returns `(uid, gid, home)`.
///
/// The panel targets Fedora with the local files NSS backend, so this keeps
/// the helper dependency-free instead of linking against libc's getpwnam.
fn passwd_entry(username: &str) -> Option<(u32, u32, String)> {
    let passwd = std::fs::read_to_string(PASSWD_FILE).ok()?;
    for line in passwd.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() == 7 && fields[0] == username {
            let uid: u32 = fields[2].parse().ok()?;
            let gid: u32 = fields[3].parse().ok()?;
            if fields[5].is_empty() || !fields[5].starts_with('/') {
                return None;
            }
            return Some((uid, gid, fields[5].to_string()));
        }
    }
    None
}

// ─── descriptor-pinned filesystem core ───────────────────────────────────────
//
// Everything that touches a *user-owned* directory runs through descriptors
// relative to one verified directory inode:
//
// * the directory is opened `O_NOFOLLOW` and pinned — every later `openat`,
//   `renameat`, `unlinkat`, `statat` call resolves its name against the
//   *inode behind the descriptor*, so a rename or a symlink the account
//   plants inside the directory can never redirect a later step,
// * all ownership and permission changes are applied with `fchown`/`fchmod`
//   *to a descriptor we created ourselves* — there is no check-then-use gap,
//   and there are no path-based `chmod`/`chown` calls at all after the
//   rename, which is exactly the window the old code raced on,
// * the rename(2) is the only step that publishes the file; it replaces
//   whatever sits at the destination name (symlink or not) instead of
//   following it.

/// File-type bits inside `st_mode` (std does not re-export the constants and
/// the helper links no libc).
const S_IFMT: u32 = 0o170000;
const S_IFDIR: u32 = 0o040000;
const S_IFREG: u32 = 0o100000;
const S_IFLNK: u32 = 0o120000;

fn open_dir_nofollow(dir: impl AsFd, name: &str, what: &str) -> Result<OwnedFd, String> {
    rustix::fs::openat(
        dir.as_fd(),
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| format!("lcp-admin: '{what}' is not a real directory (or is a symlink); refusing."))
}

fn stat_fd(fd: impl AsFd, what: &str) -> Result<Stat, String> {
    rustix::fs::fstat(fd).map_err(|_| format!("lcp-admin: could not stat {what}."))
}

/// `~/.ssh` of one account, pinned by descriptor and verified: a real
/// directory (opened no-follow), owned by the account, not group/world
/// writable. `create` enables creating it with the fixed shape when missing.
#[derive(Debug)]
struct SshDir {
    dir: OwnedFd,
    uid: u32,
    gid: u32,
}

fn verify_ssh_dir(dir: &OwnedFd, uid: u32, username: &str) -> Result<(), String> {
    let stat = stat_fd(dir, "~/.ssh")?;
    let what = format!("{username}/.ssh");
    if (stat.st_mode & S_IFMT) != S_IFDIR {
        return Err(format!("lcp-admin: '{what}' is not a directory; refusing."));
    }
    // created/owned by the account itself — a home directory the account can
    // not own is also a directory it may not prepare its keys in
    if stat.st_uid != uid {
        return Err(format!("lcp-admin: '{what}' is not owned by '{username}'; refusing."));
    }
    if stat.st_mode & 0o022 != 0 {
        return Err(format!(
            "lcp-admin: '{what}' is group- or world-writable; refusing."
        ));
    }
    Ok(())
}

/// Resolve `~/.ssh` for an account: open it pinned and verified, or (only for
/// the write path) create it with the fixed shape. A symlink planted where
/// the directory belongs fails the no-follow open — it is never followed.
fn ssh_dir_open_or_create(home_fd: &OwnedFd, uid: u32, gid: u32, create: bool) -> Result<SshDir, String> {
    // two passes at most: open → create-on-miss → open again
    for _attempt in 0..3 {
        match rustix::fs::openat(
            home_fd,
            ".ssh",
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        ) {
            Ok(dir) => {
                verify_ssh_dir(&dir, uid, "~/.ssh")?;
                return Ok(SshDir { dir, uid, gid });
            }
            Err(err) if err == rustix::io::Errno::NOENT && create => {
                // mkdirat with the fixed mode: either we win the create or
                // something is already sitting at that name — a planted
                // symlink or file then dies on the next no-follow open pass
                // instead of ever being followed (the old code swallowed
                // EEXIST and then ran path-based chmod/chown straight
                // through it).
                if rustix::fs::mkdirat(home_fd, ".ssh", Mode::from_raw_mode(0o700)).is_ok() {
                    // root created it — hand it to the account via
                    // descriptors (open it no-follow first: another pass in
                    // between must not be able to swap it)
                    if let Ok(dir) = rustix::fs::openat(
                        home_fd,
                        ".ssh",
                        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                        Mode::empty(),
                    ) {
                        if rustix::fs::fchown(
                            &dir,
                            Some(Uid::from_raw(uid)),
                            Some(Gid::from_raw(gid)),
                        )
                        .is_ok()
                            && rustix::fs::fchmod(&dir, Mode::from_raw_mode(0o700)).is_ok()
                            && verify_ssh_dir(&dir, uid, "the created .ssh").is_ok()
                        {
                            return Ok(SshDir { dir, uid, gid });
                        }
                        // failed ownership/mode transfer: fail closed
                        return Err("lcp-admin: could not set the owner and mode of .ssh; refusing.".to_string());
                    }
                }
                continue; // EEXIST or a race — re-check by opening
            }
            Err(err) if err == rustix::io::Errno::NOENT => {
                return Err(format!("lcp-admin: no .ssh directory exists for this account."));
            }
            Err(_) => {
                return Err(format!("lcp-admin: '.ssh' could not be opened as its real directory; refusing."));
            }
        }
    }
    Err("lcp-admin: '.ssh' could not be settled after repeated attempts; refusing.".to_string())
}

/// Unique temp-file suffix helper: pid plus a nanosecond stamp — every temp
/// file is created `O_EXCL`, so name collisions only cost a retry, never
/// correctness.
fn unique_suffix() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    format!("{}.{}", std::process::id(), nanos)
}


/// The `.ssh` directory of an account, resolved from `/etc/passwd`: the home
/// directory is opened (its path is an administrator-controlled value from
/// passwd, not user input) and the `.ssh` entry inside it is opened
/// `O_NOFOLLOW`, pinned and verified.
fn ssh_dir_of(username: &str, create: bool) -> Result<SshDir, String> {
    let Some((uid, gid, home)) = passwd_entry(username) else {
        return Err(format!(
            "lcp-admin: no local account '{username}' with a valid home directory."
        ));
    };
    let home_fd = open_dir_nofollow(&CWD, &home, "the home directory")
        .or_else(|_| {
            // a symlinked home directory (an administrator setup, not user
            // input) is still acceptable: the directory is opened and the
            // `.ssh` entry inside it is verified by inode
            rustix::fs::openat(
                CWD,
                &home,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(|_| "lcp-admin: the account's home directory could not be opened.".to_string())
        })?;
    ssh_dir_open_or_create(&home_fd, uid, gid, create)
}

/// Core of the write: install `content` as `authorized_keys` inside the
/// pinned `~/.ssh`. Testable without an account (see the tests module).
fn install_keys(ssh: &SshDir, content: &str) -> Result<(), String> {
    use std::io::Write;

    const MAX_KEYS_BYTES: u64 = 1024 * 1024;
    if content.len() as u64 > MAX_KEYS_BYTES {
        return Err("lcp-admin: the key content is too large.".to_string());
    }

    let temp_name = format!("authorized_keys.tmp.{}", unique_suffix());

    // 1. create our own inode with O_CREAT|O_EXCL|O_NOFOLLOW — no matter what
    //    sits at the temp path, this open never follows it
    let fd = rustix::fs::openat(
        &ssh.dir,
        &temp_name,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::from_raw_mode(0o600),
    )
    .map_err(|_| "lcp-admin: could not create the temporary key file in ~/.ssh".to_string())?;

    // 2. everything else happens on this descriptor: the inode is ours, so
    //    there is no path left for a concurrent rename/symlink to influence
    let cleanup = |name: &str| -> Result<(), String> {
        rustix::fs::unlinkat(&ssh.dir, name, AtFlags::empty())
            .map_err(|_| "lcp-admin: could not remove the aborted temporary file".to_string())
    };

    let result = (|| -> Result<(), String> {
        let mut file = std::fs::File::from(fd);
        rustix::fs::fchmod(&file, Mode::from_raw_mode(0o600))
            .map_err(|_| "lcp-admin: could not set the key file mode".to_string())?;
        file.write_all(content.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|e| format!("lcp-admin: could not write the key content: {e}"))?;
        // The account must own its keys — done via the still-held descriptor,
        // before the rename. (When not running as root, e.g. in the tests,
        // fchowning an already-owned file is a no-op; under a different
        // owner it is refused, failing the install closed.)
        if rustix::fs::fchown(&file, Some(Uid::from_raw(ssh.uid)), Some(Gid::from_raw(ssh.gid))).is_err() {
            return Err("lcp-admin: could not set the key file owner".to_string());
        }
        // 3. publish with renameat — atomic; replaces whatever the
        //    destination name points to instead of following it. After this
        //    there are deliberately *no further mode/owner calls*: the file
        //    already has them, and a path-based call here would be the
        //    symlink race the old code had.
        rustix::fs::renameat(
            ssh.dir.as_fd(),
            temp_name.as_str(),
            ssh.dir.as_fd(),
            "authorized_keys",
        )
        .map_err(|_| "lcp-admin: could not publish the authorized_keys file".to_string())
    })();
    // the owned descriptor lives inside the closure's File and is closed
    // when the result is computed — nothing leaks past the install
    match result {
        Ok(()) => Ok(()),
        Err(message) => {
            let _ = cleanup(&temp_name);
            Err(message)
        }
    }
}

/// Core of the read: the account's authorized_keys, via a no-follow open and
/// an owner/type check on the descriptor. `None` when there is no file.
fn read_keys(ssh: &SshDir) -> Result<Option<String>, String> {
    let fd = match rustix::fs::openat(
        &ssh.dir,
        "authorized_keys",
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(err) if err == rustix::io::Errno::NOENT => return Ok(None),
        Err(_) => {
            return Err(
                "lcp-admin: could not open the authorized_keys file; refusing.".to_string()
            )
        }
    };
    // stale nofollow guarantee + inode check: the fd is the file that the
    // name referred to during the open
    let stat = stat_fd(&fd, "authorized_keys")?;
    if (stat.st_mode & S_IFMT) != S_IFREG || stat.st_uid != ssh.uid {
        return Err(format!(
            "lcp-admin: the authorized_keys is not a regular file owned by the account; refusing to read it."
        ));
    }
    let mut buffer = Vec::new();
    use std::io::Read;
    std::fs::File::from(fd)
        .read_to_end(&mut buffer)
        .map_err(|_| "lcp-admin: could not read the authorized_keys file".to_string())?;
    Ok(Some(String::from_utf8_lossy(&buffer).into_owned()))
}

/// The `read_user_ssh_keys <account>` action: print the account's
/// authorized_keys to stdout (empty output when there is none).
///
/// The key file itself must be a regular file owned by the account — a
/// symlink planted on the victim's authorized_keys could otherwise make the
/// root helper copy `/etc/shadow` into the panel's UI.
fn read_user_ssh_keys_action(username: &str) -> Result<(), String> {
    let ssh = match ssh_dir_of(username, false) {
        Ok(ssh) => ssh,
        // a missing .ssh means there is nothing to read — an empty list,
        // not an error
        Err(message) if message.contains("no .ssh directory") => return Ok(()),
        Err(message) => return Err(message),
    };
    let Some(content) = read_keys(&ssh)? else {
        return Ok(());
    };
    print!("{content}");
    Ok(())
}

/// Open one fixed root-owned log through no-follow descriptors for every
/// component, so a symlink anywhere in the path cannot redirect the read to
/// `/etc/shadow`. `None` means the file is absent or unreadable — the panel's
/// fallback condition, not an error. A redirected or unsafe file is refused.
fn open_fixed_log(path: &str) -> Result<Option<OwnedFd>, String> {
    use std::path::Component;

    let target = std::path::Path::new(path);
    let name = target
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("lcp-admin: invalid fixed log path: {path}"))?;
    let parent = target
        .parent()
        .ok_or_else(|| format!("lcp-admin: invalid fixed log path: {path}"))?;

    let parts: Vec<&str> = parent
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect();

    let mut dir = open_dir_nofollow(CWD, "/", path)?;
    for (position, part) in parts.iter().enumerate() {
        // every component is opened no-follow through the previous descriptor,
        // so no symlink in the path can redirect the read
        dir = open_dir_nofollow(&dir, part, path)?;
        let stat = stat_fd(&dir, path)?;
        if (stat.st_mode & S_IFMT) != S_IFDIR {
            return Err(format!(
                "lcp-admin: '{path}' has a parent that is not a directory; refusing to read it."
            ));
        }
        // the directory that actually holds the log must be privileged-owned
        // and not group/world-writable; higher-level directories such as /tmp
        // in fixture builds are only traversed, never trusted with the file
        if position + 1 == parts.len()
            && (stat.st_uid != privileged_uid() || stat.st_mode & 0o022 != 0)
        {
            return Err(format!(
                "lcp-admin: '{path}' has an unsafe parent directory; refusing to read it."
            ));
        }
    }

    match rustix::fs::openat(
        &dir,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(fd) => {
            let stat = stat_fd(&fd, path)?;
            if (stat.st_mode & S_IFMT) != S_IFREG || stat.st_uid != privileged_uid() {
                return Err(format!(
                    "lcp-admin: '{path}' is not a regular file owned by the privileged identity; \
                     refusing to read it."
                ));
            }
            Ok(Some(fd))
        }
        Err(err) if err == rustix::io::Errno::LOOP => Err(format!(
            "lcp-admin: refusing to read a symbolic link at '{path}'."
        )),
        Err(err)
            if err == rustix::io::Errno::NOENT
                || err == rustix::io::Errno::ACCESS
                || err == rustix::io::Errno::PERM =>
        {
            Ok(None)
        }
        Err(_) => Err(format!("lcp-admin: could not open '{path}'; refusing to read it.")),
    }
}

/// Keep only the newest `AUDIT_LOG_LINE_LIMIT` lines of one log. Returns
/// `false` when the file could not be read, so the auth fallback can try its
/// next candidate.
fn read_log_tail(path: &str, lines: &mut std::collections::VecDeque<String>) -> Result<bool, String> {
    use std::io::BufRead;

    let Some(fd) = open_fixed_log(path)? else {
        return Ok(false);
    };
    let mut reader = std::io::BufReader::new(std::fs::File::from(fd));
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        let read = reader
            .read_until(b'\n', &mut bytes)
            .map_err(|_| format!("lcp-admin: could not read '{path}'."))?;
        if read == 0 {
            break;
        }
        let line = String::from_utf8_lossy(&bytes);
        if lines.len() == AUDIT_LOG_LINE_LIMIT {
            lines.pop_front();
        }
        lines.push_back(line.trim_end_matches(['\n', '\r']).to_string());
    }
    Ok(true)
}

/// The `read_audit_log <auth|audit>` action: prints the newest lines of the
/// panel's two fixed, root-owned log families. The auth selector keeps the
/// panel's precedence (`secure`, then `auth.log`) and prints the shared
/// fallback sentinel when neither exists; the audit selector prints nothing
/// when its file is missing. No path, count or command comes from argv.
fn read_audit_log_action(selector: &str) -> Result<(), String> {
    let (paths, auth_fallback): (Vec<&str>, bool) = match selector {
        AUDIT_LOG_AUTH_SELECTOR => (AUTH_LOG_PATHS.to_vec(), true),
        AUDIT_LOG_AUDIT_SELECTOR => (vec![AUDIT_LOG_PATH], false),
        other => return Err(format!("lcp-admin: unknown log selector '{other}'.")),
    };

    let mut lines = std::collections::VecDeque::with_capacity(AUDIT_LOG_LINE_LIMIT);
    for path in paths {
        // the first readable auth candidate wins; an unreadable one falls
        // through to the next, exactly as the old shell script did
        if read_log_tail(path, &mut lines)? {
            break;
        }
    }

    if lines.is_empty() && auth_fallback {
        println!("{AUTH_FALLBACK_SENTINEL}");
    }
    for line in lines {
        println!("{line}");
    }
    Ok(())
}

/// The `write_user_ssh_keys <account>` action: takes the key content on
/// stdin and installs it as the account's authorized_keys.
///
/// * the content travels on stdin — nothing user-supplied reaches an argv,
/// * all filesystem steps run via descriptors pinned to the verified `.ssh`
///   inode (see the core section header),
/// * ownership and modes are fixed by the helper on its own descriptor:
///   `.ssh` 0700 account-owned, `authorized_keys` 0600 account-owned —
///   enforced by `fchown`/`fchmod` *before* the rename, never through paths.
fn write_user_ssh_keys_action(username: &str) -> Result<(), String> {
    let content = read_stdin_content(1024 * 1024, "key content")?;
    let ssh = ssh_dir_of(username, true)?;
    install_keys(&ssh, &content)
}

/// The `write_profile_sh <path>` action: writes the shell-environment
/// feature's one allowed root-owned file kind — a `.sh` file directly inside
/// `/etc/profile.d`.
///
/// Both halves of the policy are enforced *here*, independently of anything
/// the app validated: the path is re-checked by `validate_profile_sh_path`
/// and the stdin content by `validate_profile_sh_content`, so a compromised
/// app can at most write valid `export NAME="value"` line sets. Replaces an
/// existing `.sh` atomically and preserves its owner and mode; creates new
/// files as `0644 root:root`. Symlinks are never followed — an existing
/// symlinked destination is refused, not written through.
/// The `write_environment_file` action: publishes `/etc/environment` from
/// stdin. The destination is a constant — no argv names a path — and the
/// content must satisfy the same shared policy the app checks before the
/// privileged call. The write core keeps a revision backup and publishes
/// atomically.
fn write_environment_file_action() -> Result<(), String> {
    let content = read_stdin_content(ENVIRONMENT_CONTENT_MAX as u64, "environment file")?;
    validate_environment_content(&content)?;
    if let Some(backup) = install_root_owned_file(ENVIRONMENT_PATH, &content, "environment file")? {
        println!("{backup}");
    }
    Ok(())
}

fn write_profile_sh_action(path: &str) -> Result<(), String> {
    // both halves of the policy hold independently — the helper must not
    // depend on the app having validated anything
    validate_profile_sh_path(path)?;
    let content = read_stdin_content(256 * 1024, "profile content")?;
    validate_profile_sh_content(&content)?;
    // The backup path (None for a brand-new file) is the action's only stdout
    // output, so the app can show the user exactly which revision was kept.
    if let Some(backup) = install_root_owned_file(path, &content, "profile file")? {
        println!("{backup}");
    }
    Ok(())
}

/// The `restore_profile_sh <path> <backup>` action: replaces the profile file
/// at `path` with the content of one exact revision sibling the write core
/// itself created.
///
/// The backup's bytes never travel through the app: the helper opens it
/// through the confined directory descriptor (`O_NOFOLLOW` — a symlinked
/// backup is refused, not followed), refuses anything that is not a
/// privileged-owned regular file, and re-validates the historical content
/// with the same `validate_profile_sh_content` policy the write path uses.
/// A backup that fails that policy is refused with a message telling the
/// user to restore it manually — the destination is left untouched.
/// Publishing goes through `install_root_owned_file`, which keeps the
/// current content as a fresh revision backup before the rename; a restore
/// is therefore itself reversible and needs no separate pre-restore backup.
fn restore_profile_sh_action(path: &str, backup_path: &str) -> Result<(), String> {
    use std::io::Read;

    // both halves of the policy hold independently — the helper must not
    // depend on the app having validated anything
    validate_profile_sh_path(path)?;
    restore_profile_sh_backup_shape(path, backup_path)?;

    let backup_name = std::path::Path::new(backup_path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let dir = open_dir_nofollow(CWD, PROFILE_D_DIR, PROFILE_D_DIR)?;
    // inspect the backup without ever following a symlink, then open it the
    // same descriptor-pinned way
    let stat = rustix::fs::statat(&dir, backup_name.as_str(), AtFlags::SYMLINK_NOFOLLOW).map_err(
        |_| {
            format!(
                "lcp-admin: the backup '{backup_path}' could not be inspected; refusing to restore."
            )
        },
    )?;
    if (stat.st_mode & S_IFMT) != S_IFREG {
        return Err(format!(
            "lcp-admin: the backup '{backup_path}' is not a regular file; refusing to restore."
        ));
    }
    if stat.st_uid != privileged_uid() {
        return Err(format!(
            "lcp-admin: the backup '{backup_path}' is not owned by the required account; refusing to restore."
        ));
    }
    let fd = rustix::fs::openat(
        &dir,
        backup_name.as_str(),
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| {
        format!("lcp-admin: the backup '{backup_path}' could not be opened; refusing to restore.")
    })?;
    let file = std::fs::File::from(fd);
    let mut bytes = Vec::new();
    file.take((PROFILE_CONTENT_MAX + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| {
            format!("lcp-admin: the backup '{backup_path}' could not be read; refusing to restore.")
        })?;
    if bytes.len() > PROFILE_CONTENT_MAX {
        return Err("lcp-admin: the backup is too large to be a profile file.".to_string());
    }
    let content = match String::from_utf8(bytes) {
        Ok(content) => content,
        Err(_) => {
            return Err(format!(
                "lcp-admin: this backup predates the current content policy (it is not plain UTF-8 import lines); restore it manually."
            ))
        }
    };
    validate_profile_sh_content(&content).map_err(|reason| {
        format!(
            "lcp-admin: this backup predates the current content policy ({reason}); restore it manually."
        )
    })?;

    if let Some(backup) = install_root_owned_file(path, &content, "profile file")? {
        println!("{backup}");
    }
    Ok(())
}

mod nginx;
use nginx::*;

/// NetworkManager's system connection keyfiles.
#[cfg(feature = "test-fixture")]
const NM_KEYFILE_DIR: &str = "/tmp/lcp-admin-test-fixture/etc/NetworkManager/system-connections";
#[cfg(not(feature = "test-fixture"))]
const NM_KEYFILE_DIR: &str = "/etc/NetworkManager/system-connections";

fn keyfile_connection_id(content: &str) -> Option<String> {
    let mut in_connection = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_connection = trimmed.eq_ignore_ascii_case("[connection]");
            continue;
        }
        if !in_connection {
            continue;
        }
        if let Some((key, value)) = trimmed.split_once('=') {
            if key.trim() == "id" {
                return Some(value.trim().to_string());
            }
        }
    }
    None
}

fn section_bounds(lines: &[String], section: &str) -> Option<(usize, usize)> {
    let header = format!("[{section}]");
    let start = lines
        .iter()
        .position(|line| line.trim().eq_ignore_ascii_case(&header))?;
    let end = lines
        .iter()
        .enumerate()
        .skip(start + 1)
        .find(|(_, line)| line.trim().starts_with('['))
        .map(|(index, _)| index)
        .unwrap_or(lines.len());
    Some((start, end))
}

fn set_keyfile_value(
    lines: &mut Vec<String>,
    section: &str,
    key: &str,
    value: &str,
    create_section: bool,
) -> Result<(), String> {
    let Some((start, mut end)) = section_bounds(lines, section) else {
        if !create_section {
            return Err(format!(
                "lcp-admin: the NetworkManager keyfile has no [{section}] section"
            ));
        }
        lines.push(format!("[{section}]"));
        lines.push(format!("{key}={value}"));
        return Ok(());
    };

    let prefix = format!("{key}=");
    for line in lines.iter_mut().take(end).skip(start + 1) {
        if line.trim_start().starts_with(&prefix) {
            *line = format!("{key}={value}");
            return Ok(());
        }
    }

    // Insert before the next section; avoid leaving a trailing blank before it.
    if end > start + 1 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    lines.insert(end, format!("{key}={value}"));
    Ok(())
}

fn escaped_keyfile_secret(secret: &str) -> Result<String, String> {
    if secret.is_empty() {
        return Err("lcp-admin: the secret must not be empty".to_string());
    }
    if secret.contains('\n') || secret.contains('\r') || secret.contains('\0') {
        return Err("lcp-admin: the secret must be a single line".to_string());
    }
    Ok(secret.replace('\\', "\\\\"))
}

fn update_keyfile_secret(content: &str, kind: &str, secret: &str) -> Result<String, String> {
    let escaped = escaped_keyfile_secret(secret)?;
    let mut lines: Vec<String> = content.lines().map(str::to_string).collect();

    match kind {
        "vpn-password" => {
            set_keyfile_value(&mut lines, "vpn", "password-flags", "0", false)?;
            set_keyfile_value(&mut lines, "vpn-secrets", "password", &escaped, true)?;
        }
        "wifi-psk" => {
            set_keyfile_value(&mut lines, "wifi-security", "psk-flags", "0", false)?;
            set_keyfile_value(&mut lines, "wifi-security", "psk", &escaped, false)?;
        }
        _ => return Err("lcp-admin: unsupported keyfile secret kind".to_string()),
    }

    let mut content = lines.join("\n");
    content.push('\n');
    Ok(content)
}

fn find_keyfile(connection: &str) -> Result<std::path::PathBuf, String> {
    let entries = std::fs::read_dir(NM_KEYFILE_DIR)
        .map_err(|e| format!("lcp-admin: could not read {NM_KEYFILE_DIR}: {e}"))?;
    let mut matches = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("nmconnection") {
            continue;
        }
        let metadata = match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => metadata,
            _ => continue,
        };
        if !metadata.is_file() {
            continue;
        }
        let content = match std::fs::read_to_string(&path) {
            Ok(content) => content,
            Err(_) => continue,
        };
        if keyfile_connection_id(&content).as_deref() == Some(connection) {
            matches.push(path);
        }
    }
    match matches.len() {
        0 => Err(format!(
            "lcp-admin: no NetworkManager keyfile belongs to connection '{connection}'"
        )),
        1 => Ok(matches.remove(0)),
        _ => Err(format!(
            "lcp-admin: more than one NetworkManager keyfile belongs to connection '{connection}'"
        )),
    }
}

/// Copy the `security.selinux` xattr from the existing keyfile onto the
/// temporary replacement. The rename below keeps the temporary inode, so the
/// original label has to travel with it; otherwise NetworkManager may be
/// denied access on an enforcing system.
///
/// Returns Ok when the platform has no SELinux label to copy.
fn copy_security_label(from: &std::path::Path, to: &std::path::Path) -> Result<(), String> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    // The fixture build runs unprivileged in /tmp, where test files have no
    // production label; there is nothing to preserve.
    if cfg!(feature = "test-fixture") {
        return Ok(());
    }

    let from_c = CString::new(from.as_os_str().as_bytes())
        .map_err(|_| "lcp-admin: the keyfile path contains a NUL byte".to_string())?;
    let to_c = CString::new(to.as_os_str().as_bytes())
        .map_err(|_| "lcp-admin: the temporary keyfile path contains a NUL byte".to_string())?;
    // The literal includes the terminating NUL required by getxattr(2).
    let name = b"security.selinux\0";

    let size = unsafe {
        libc::getxattr(
            from_c.as_ptr(),
            name.as_ptr().cast(),
            std::ptr::null_mut(),
            0,
        )
    };
    if size <= 0 {
        // ENODATA (no label) and ENOTSUP (no SELinux) are the normal cases.
        return Ok(());
    }

    let mut buffer = vec![0u8; size as usize];
    let copied = unsafe {
        libc::getxattr(
            from_c.as_ptr(),
            name.as_ptr().cast(),
            buffer.as_mut_ptr().cast(),
            buffer.len(),
        )
    };
    if copied <= 0 {
        return Ok(());
    }

    let applied = unsafe {
        libc::setxattr(
            to_c.as_ptr(),
            name.as_ptr().cast(),
            buffer.as_ptr().cast(),
            copied as usize,
            0,
        )
    };
    if applied != 0 {
        return Err(format!(
            "lcp-admin: could not copy the SELinux label to the keyfile: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn write_private_keyfile(path: &std::path::Path, content: &str) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    let parent = path
        .parent()
        .ok_or_else(|| "lcp-admin: the NetworkManager keyfile has no parent directory".to_string())?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("connection.nmconnection");
    let tmp = parent.join(format!(".{file_name}.lcp-{}.tmp", std::process::id()));

    let result = (|| -> Result<(), String> {
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|e| format!("lcp-admin: could not create a keyfile: {e}"))?;
        file.write_all(content.as_bytes())
            .map_err(|e| format!("lcp-admin: could not write the keyfile: {e}"))?;
        file.sync_all()
            .map_err(|e| format!("lcp-admin: could not sync the keyfile: {e}"))?;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("lcp-admin: could not secure the keyfile: {e}"))?;
        copy_security_label(path, &tmp)?;
        std::fs::rename(&tmp, path)
            .map_err(|e| format!("lcp-admin: could not replace the keyfile: {e}"))?;
        Ok(())
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// `nm_store_keyfile_secret <connection> <vpn-password|wifi-psk>` with the
/// secret supplied on stdin. NetworkManager reads secrets from its root-only
/// keyfile, so the secret never appears in a process argument list.
fn nm_store_keyfile_secret_action(connection: &str, kind: &str) -> Result<(), String> {
    // A trailing newline is a transport artifact, never part of a PSK or
    // password. Interior newlines stay refused by `escaped_keyfile_secret`.
    let secret = read_stdin_content(4096, "secret")?;
    let secret = secret.trim_end_matches(['\r', '\n']);
    let path = find_keyfile(connection)?;
    let metadata = std::fs::symlink_metadata(&path)
        .map_err(|e| format!("lcp-admin: could not inspect the keyfile: {e}"))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err("lcp-admin: the NetworkManager keyfile is not a regular file".to_string());
    }
    let content = std::fs::read_to_string(&path)
        .map_err(|e| format!("lcp-admin: could not read the keyfile: {e}"))?;
    let updated = update_keyfile_secret(&content, kind, &secret)?;
    write_private_keyfile(&path, &updated)?;

    let nmcli = resolve_trusted_program("nmcli")?;
    let output = std::process::Command::new(nmcli)
        .args(["connection", "reload"])
        .output()
        .map_err(|e| format!("lcp-admin: nmcli could not be started: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "lcp-admin: the secret was stored but NetworkManager reload failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    println!("lcp-admin: stored the {kind} secret for '{connection}'.");
    Ok(())
}

/// The `nmcli_connection_save` action (add/modify + property pairs):
/// Creates or modifies a connection profile. All operands are validated by
/// `check_nmcli_connection_save` before this point runs.
fn nmcli_connection_save_action(args: &[String]) -> Result<(), String> {
    // args[0] is the action name; args[1..] = [verb, connection, prop, value, ...]
    let verb = args.get(1).ok_or_else(|| {
        "lcp-admin: nmcli_connection_save requires a verb (add/modify).".to_string()
    })?;
    let connection = args.get(2).ok_or_else(|| {
        "lcp-admin: nmcli_connection_save requires a connection name.".to_string()
    })?;
    let nmcli = resolve_trusted_program("nmcli")?;
    let mut cmd = std::process::Command::new(nmcli);
    cmd.arg("connection").arg(verb.as_str());

    // The app speaks one dialect for both verbs: `setting.property value`
    // pairs. `nmcli connection add` additionally requires `type` and takes
    // `con-name`/`ifname`/`master`/`slave-type` as options before those pairs;
    // a bare connection name is not an argument to `add`.
    let pairs: Vec<(&str, &str)> = args[3..]
        .chunks(2)
        .map(|pair| (pair[0].as_str(), pair[1].as_str()))
        .collect();

    if verb == "add" {
        let type_value = pairs
            .iter()
            .find(|(key, _)| *key == "connection.type")
            .map(|(_, value)| *value)
            .ok_or_else(|| {
                "lcp-admin: a new connection requires connection.type (for example connection.type ethernet)."
                    .to_string()
            })?;
        cmd.arg("type").arg(type_value);

        let id = pairs
            .iter()
            .find(|(key, _)| *key == "connection.id")
            .map(|(_, value)| *value)
            .unwrap_or(connection);
        cmd.arg("con-name").arg(id);

        for option in ["connection.interface-name", "connection.master", "connection.slave-type"] {
            if let Some((_, value)) = pairs.iter().find(|(key, _)| *key == option) {
                let flag = match option {
                    "connection.interface-name" => "ifname",
                    "connection.master" => "master",
                    _ => "slave-type",
                };
                cmd.arg(flag).arg(*value);
            }
        }

        for (key, value) in &pairs {
            if matches!(
                *key,
                "connection.type"
                    | "connection.id"
                    | "connection.interface-name"
                    | "connection.master"
                    | "connection.slave-type"
            ) {
                continue;
            }
            cmd.arg(*key).arg(*value);
        }
    } else {
        cmd.arg(connection.as_str());
        for (key, value) in &pairs {
            // The app cannot place an empty string in privileged argv; this
            // sentinel is the documented clear instruction for nmcli.
            let value = if *value == root_policy::HELPER_CLEAR_VALUE {
                ""
            } else {
                *value
            };
            cmd.arg(*key).arg(value);
        }
    }

    let output = cmd.output().map_err(|e| {
        format!("lcp-admin: failed to spawn nmcli: {e}")
    })?;
    if !output.status.success() {
        return Err(format!(
            "lcp-admin: nmcli connection {verb} {connection} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

/// The `nmcli_connection_delete <uuid>` action: deletes exactly one
/// connection profile by UUID.
fn nmcli_connection_delete_action(uuid: &str) -> Result<(), String> {
    let nmcli = resolve_trusted_program("nmcli")?;
    let output = std::process::Command::new(nmcli)
        .args(["connection", "delete", uuid])
        .output()
        .map_err(|e| format!("lcp-admin: failed to spawn nmcli: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "lcp-admin: nmcli connection delete {uuid} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

/// The `nmcli_connection_up <uuid>` action: activates exactly one
/// connection profile by UUID.
fn nmcli_connection_up_action(uuid: &str) -> Result<(), String> {
    let nmcli = resolve_trusted_program("nmcli")?;
    let output = std::process::Command::new(nmcli)
        .args(["connection", "up", uuid])
        .output()
        .map_err(|e| format!("lcp-admin: failed to spawn nmcli: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "lcp-admin: nmcli connection up {uuid} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

/// The `nmcli_connection_down <uuid>` action: deactivates exactly one
/// connection profile by UUID.
fn nmcli_connection_down_action(uuid: &str) -> Result<(), String> {
    let nmcli = resolve_trusted_program("nmcli")?;
    let output = std::process::Command::new(nmcli)
        .args(["connection", "down", uuid])
        .output()
        .map_err(|e| format!("lcp-admin: failed to spawn nmcli: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "lcp-admin: nmcli connection down {uuid} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

/// The `nmcli_connection_import <openvpn|wireguard> <file_path>` action:
/// imports a VPN profile from a user-readable file. The helper reads the
/// file itself (never trusting app-passed content), so the path confinement
/// in `check_nmcli_import` is the only gate on which file may be read.
fn nmcli_connection_import_action(import_type: &str, file_path: &str) -> Result<(), String> {
    // Both halves of the policy hold independently — re-validate here even
    // though the app already validated.
    use root_policy::{
        check_nmcli_import, ensure_safe_operand, nmcli_import_path_valid,
    };
    ensure_safe_operand(file_path, "import file path")?;
    nmcli_import_path_valid(file_path)?;
    check_nmcli_import(&[
        import_type.to_string(),
        file_path.to_string(),
    ])?;

    let nmcli = resolve_trusted_program("nmcli")?;
    let output = std::process::Command::new(nmcli)
        .args([
            "connection",
            "import",
            "type",
            import_type,
            "file",
            file_path,
        ])
        .output()
        .map_err(|e| format!("lcp-admin: failed to spawn nmcli: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "lcp-admin: nmcli connection import type {import_type} file {file_path} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

/// Escape a string for safe use in a sed basic regular expression.
/// Escapes sed metacharacters (`\ . [ ] * ^ $ / &`) so a repo id validated
/// by `ensure_safe_operand` can be interpolated into a sed script without
/// changing its meaning.
fn sed_basic_re_escape(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            '\\' | '.' | '[' | ']' | '*' | '^' | '$' | '/' | '&' => {
                format!("\\{c}").into_bytes()
            }
            _ => vec![c as u8],
        })
        .map(|b| b as char)
        .collect()
}

/// The `repo_toggle_enable <file_path> <repo_id>` action: enables one repo
/// section in a repository file. Handles .sources, .list, and .repo file types.
fn repo_toggle_enable_action(file_path: &str, repo_id: &str) -> Result<(), String> {
    // Both halves of the policy hold independently — re-validate here even
    // though the app already validated.
    use root_policy::{ensure_repo_file_path, ensure_safe_operand};
    ensure_repo_file_path(file_path)?;
    ensure_safe_operand(repo_id, "repo id")?;
    let sed = resolve_trusted_program("sed")?;

    if file_path.ends_with(".sources") {
        let output = std::process::Command::new(&sed)
            .args(["-i", "s/^Enabled:\\s*.*/Enabled: yes/I", file_path])
            .output()
            .map_err(|e| format!("lcp-admin: failed to spawn sed: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "lcp-admin: sed enable .sources repo in {file_path} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        return Ok(());
    }

    if file_path.ends_with(".list") || file_path.ends_with("sources.list") {
        let output = std::process::Command::new(&sed)
            .args(["-i", "s/^#\\s*\\(deb\\s.*\\)/\\1/", file_path])
            .output()
            .map_err(|e| format!("lcp-admin: failed to spawn sed: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "lcp-admin: sed enable .list repo in {file_path} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        return Ok(());
    }

    // .repo files: escape repo_id for sed basic regex
    let escaped = sed_basic_re_escape(repo_id);
    let script = format!(
        "/^\\[{}\\]/,/^\\[/ s/^enabled\\s*=.*/enabled=1;/",
        escaped
    );
    let output = std::process::Command::new(&sed)
        .args(["-i", &script, file_path])
        .output()
        .map_err(|e| format!("lcp-admin: failed to spawn sed: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "lcp-admin: sed enable repo {repo_id} in {file_path} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

/// The `repo_toggle_disable <file_path> <repo_id>` action: disables one repo
/// section in a repository file. Handles .sources, .list, and .repo file types.
fn repo_toggle_disable_action(file_path: &str, repo_id: &str) -> Result<(), String> {
    // Both halves of the policy hold independently — re-validate here even
    // though the app already validated.
    use root_policy::{ensure_repo_file_path, ensure_safe_operand};
    ensure_repo_file_path(file_path)?;
    ensure_safe_operand(repo_id, "repo id")?;
    let sed = resolve_trusted_program("sed")?;

    if file_path.ends_with(".sources") {
        let output = std::process::Command::new(&sed)
            .args(["-i", "s/^Enabled:\\s*.*/Enabled: no/I", file_path])
            .output()
            .map_err(|e| format!("lcp-admin: failed to spawn sed: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "lcp-admin: sed disable .sources repo in {file_path} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        return Ok(());
    }

    if file_path.ends_with(".list") || file_path.ends_with("sources.list") {
        let output = std::process::Command::new(&sed)
            .args(["-i", "s/^\\(deb\\s.*\\)/# \\1/", file_path])
            .output()
            .map_err(|e| format!("lcp-admin: failed to spawn sed: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "lcp-admin: sed disable .list repo in {file_path} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        return Ok(());
    }

    // .repo files: escape repo_id for sed basic regex
    let escaped = sed_basic_re_escape(repo_id);
    let script = format!(
        "/^\\[{}\\]/,/^\\[/ s/^enabled\\s*=.*/enabled=0;/",
        escaped
    );
    let output = std::process::Command::new(&sed)
        .args(["-i", &script, file_path])
        .output()
        .map_err(|e| format!("lcp-admin: failed to spawn sed: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "lcp-admin: sed disable repo {repo_id} in {file_path} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

/// Why a package-manager program failed. The kind decides whether any
/// fallback may run at all:
///
/// * `NotAvailable` — the program could not be started; nothing was executed
///   and no configuration was touched. Falling back is safe and correct.
/// * `Unsupported` — the program ran but refused the command/option surface
///   *at parsing time* (e.g. dnf5's "Unknown argument --add-repo"), so it
///   demonstrably could not have acted. Falling back is justified because
///   the interface, not the operation, failed.
/// * `Failed` — the program started and failed mid-operation. The
///   repository configuration may already have partially changed; a network
///   error or invalid configuration is equally a problem for the next
///   package manager. **No fallback may run for this kind** — stop and
///   surface the reason.
#[derive(Debug, PartialEq)]
enum RepoProgramFailure {
    NotAvailable(String),
    Unsupported(String),
    Failed(String),
}

impl RepoProgramFailure {
    /// The human-readable reason only.
    fn reason(&self) -> &str {
        match self {
            RepoProgramFailure::NotAvailable(reason)
            | RepoProgramFailure::Unsupported(reason)
            | RepoProgramFailure::Failed(reason) => reason,
        }
    }
}

/// Exit-text markers that mean the program rejected the *command shape*
/// before doing anything — recorded from real observations (dnf5's
/// "Unknown argument --add-repo", dnf's "Missing value for named argument")
/// plus the usual upstream shapes. Anything not matched is `Failed`.
fn exit_text_is_unsupported(detail: &str) -> bool {
    detail.contains("Unknown argument")
        || detail.contains("Unknown command")
        || detail.contains("unknown command")
        || detail.contains("Unrecognized option")
        || detail.contains("unknown option")
        || detail.contains("Missing value for")
        || detail.contains("No such command")
}

/// Runs one package-manager program for a repo action and normalises its
/// failure into a *kind* (`RepoProgramFailure`) — stderr when present,
/// stdout otherwise, the spawn error when the program could not be started.
/// Returns `Ok(())` only for exit 0. Tests inject a replacement for this
/// function — real package managers are never spawned from unit tests.
fn run_repo_program(
    program: &str,
    args: &[&str],
    label: &str,
) -> Result<(), RepoProgramFailure> {
    let program = resolve_trusted_program(program).map_err(|e| {
        RepoProgramFailure::NotAvailable(format!("{label} could not be started ({e})"))
    })?;
    let output = std::process::Command::new(&program)
        .args(args)
        .output()
        .map_err(|e| RepoProgramFailure::NotAvailable(format!(
            "{label} could not be started ({e})"
        )))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let detail = if stderr.is_empty() { stdout } else { stderr };
    if detail.is_empty() {
        Err(RepoProgramFailure::Failed(format!(
            "{label} failed with exit status {}",
            output.status
        )))
    } else if exit_text_is_unsupported(&detail) {
        Err(RepoProgramFailure::Unsupported(format!(
            "{label} refused the command: {detail}"
        )))
    } else {
        Err(RepoProgramFailure::Failed(format!("{label} failed: {detail}")))
    }
}

/// How dnf's `config-manager addrepo` must be invoked for a URL. dnf5 has
/// two shapes: the URL points at a downloadable repository configuration
/// file, or it is the repository's base URL and the repo is defined from
/// options (`--set=baseurl=…`).
#[derive(Debug, PartialEq)]
enum RepoAddShape {
    RepofileUrl,
    BaseUrl,
}

/// Chooses dnf5's `config-manager addrepo` shape for `url`.
///
/// Chosen behaviour: the classification looks only at the *path* component —
/// everything after `://`, with any query string (`?…`) or fragment (`#…`)
/// stripped — and classifies `.repo`-suffixed paths as `--from-repofile`
/// download URLs, everything else as base URLs. The scheme is deliberately
/// not considered here: https-only is enforced independently by
/// `repo_url_https_only`, and classification of an https URL must not depend
/// on the validator. A URL nobody would call well-formed (e.g. `https://`)
/// still classifies instead of panicking, and dnf delivers the final verdict
/// on whether it is usable.
fn classify_repo_add_url(url: &str) -> RepoAddShape {
    let rest = match url.split_once("://") {
        Some((_, rest)) => rest,
        None => url,
    };
    let path_end = rest.find(['?', '#']).unwrap_or(rest.len());
    let path = &rest[..path_end];
    if path.ends_with(".repo") {
        RepoAddShape::RepofileUrl
    } else {
        RepoAddShape::BaseUrl
    }
}

/// The `repo_add <url>` action: adds a new repository source via dnf or apt.
///
/// The URL has already been https-only validated by the app and by
/// `check_helper_action`; the two validators below re-establish that policy
/// internally — this is the last gate before any program runs.
///
/// The command shape choice lives in `classify_repo_add_url`. `run` is the
/// command runner, injected so tests can record arguments and simulate
/// outcomes without spawning real package managers; production always calls
/// `repo_add_action`, which injects `run_repo_program`.
///
/// Fallback policy (conservative):
///   1. the dnf5 shape chosen for the URL — success short-circuits
///      everything;
///   2. on `Failed` (dnf started, failed mid-operation): STOP. The config
///      may have partially changed; another package manager cannot judge
///      that. The reason is returned alone.
///   3. on `Unsupported` (dnf refused the command at parsing time, e.g. the
///      dnf5 flag surface): only then the dnf4 legacy flag may run — same
///      conservative rules for it.
///   4. apt never runs while dnf has *executed something*. apt runs only
///      when dnf was demonstrably unavailable (spawn failure, i.e. not a
///      dnf system) — or, at the very end, when dnf exists but refused both
///      command shapes (interface incompatible, no operation was possible).
/// A wrong-shape attempt fails at argument parsing with no side effects,
/// and every kept reason is reported in order so the primary package
/// manager's reason is never masked.
fn repo_add_action_with(
    run: impl Fn(&str, &[&str], &str) -> Result<(), RepoProgramFailure>,
    url: &str,
) -> Result<(), String> {
    use root_policy::{ensure_safe_operand, repo_url_https_only};
    ensure_safe_operand(url, "repository URL")?;
    repo_url_https_only(url)?;

    // Duplicate-handling policy, pinned in tests: the helper never passes
    // --overwrite or --add-or-replace, so an existing repository file is
    // only ever modified if the package manager refuses or reports anyway.
    // Reliable cross-manager duplicate detection is not implemented: dnf5
    // derives the repository id itself, dnf4 and apt use their own rules,
    // and probing for it would need more privileged introspection than this
    // design allows. If the package manager reports a duplicate, that
    // message passes through unchanged (fail-safe: refuse, never overwrite).
    let mut reasons: Vec<String> = Vec::new();
    let from_repofile = format!("--from-repofile={url}");
    let set_baseurl = format!("--set=baseurl={url}");
    match classify_repo_add_url(url) {
        RepoAddShape::RepofileUrl => {
            match run(
                "dnf",
                &["config-manager", "addrepo", &from_repofile],
                "dnf config-manager addrepo --from-repofile",
            ) {
                Ok(()) => return Ok(()),
                Err(RepoProgramFailure::Failed(reason)) => {
                    return Err(format!("lcp-admin: {reason}"))
                }
                Err(RepoProgramFailure::NotAvailable(reason)) => {
                    // dnf does not exist on this box: respawning it for the
                    // dnf4 shape is pointless. The only other supported
                    // manager is apt — try it, report the chain on failure.
                    reasons.push(reason);
                    match run("add-apt-repository", &["-y", url], "add-apt-repository") {
                        Ok(()) => return Ok(()),
                        Err(other) => reasons.push(other.reason().to_string()),
                    }
                    return Err(format!("lcp-admin: {}", reasons.join("; ")));
                }
                Err(RepoProgramFailure::Unsupported(reason)) => reasons.push(reason),
            }
        }
        RepoAddShape::BaseUrl => {
            match run(
                "dnf",
                &["config-manager", "addrepo", &set_baseurl],
                "dnf config-manager addrepo --set=baseurl",
            ) {
                Ok(()) => return Ok(()),
                Err(RepoProgramFailure::Failed(reason)) => {
                    return Err(format!("lcp-admin: {reason}"))
                }
                Err(RepoProgramFailure::NotAvailable(reason)) => {
                    reasons.push(reason);
                    match run("add-apt-repository", &["-y", url], "add-apt-repository") {
                        Ok(()) => return Ok(()),
                        Err(other) => reasons.push(other.reason().to_string()),
                    }
                    return Err(format!("lcp-admin: {}", reasons.join("; ")));
                }
                Err(RepoProgramFailure::Unsupported(reason)) => reasons.push(reason),
            }
        }
    }
    // Reaching here means the dnf5 shape was refused at parsing time
    // (`Unsupported`) — dnf demonstrably ran and could not have acted. Only
    // now may the dnf4 legacy flag be attempted; its own mid-flight failure
    // stops the chain like any other execution attempt.
    match run(
        "dnf",
        &["config-manager", "--add-repo", url],
        "dnf config-manager --add-repo (dnf4)",
    ) {
        Ok(()) => return Ok(()),
        Err(RepoProgramFailure::Failed(reason)) => return Err(format!("lcp-admin: {reason}")),
        Err(other) => reasons.push(other.reason().to_string()),
    }
    // Both dnf shapes were refused at parsing time — no repository operation
    // was possible through dnf, so apt gets its one chance.
    match run("add-apt-repository", &["-y", url], "add-apt-repository") {
        Ok(()) => return Ok(()),
        Err(other) => reasons.push(other.reason().to_string()),
    }
    // Every attempt ended without an operation being possible: report the
    // chain so the primary package manager's reason is never masked.
    Err(format!("lcp-admin: {}", reasons.join("; ")))
}

/// Production entry point — see `repo_add_action_with`.
fn repo_add_action(url: &str) -> Result<(), String> {
    repo_add_action_with(run_repo_program, url)
}

/// The `repo_delete <file_path>` action: deletes a repository file with root
/// rights. Used when a repo file has at most one section; multi-section files
/// are handled by rewriting (write_file_as_root) from the app side.
fn repo_delete_action(file_path: &str) -> Result<(), String> {
    // Both halves of the policy hold independently — re-validate here even
    // though the app already validated.
    use root_policy::ensure_repo_file_path;
    ensure_repo_file_path(file_path)?;

    let rm = resolve_trusted_program("rm")?;
    let output = std::process::Command::new(rm)
        .args(["-f", file_path])
        .output()
        .map_err(|e| format!("lcp-admin: failed to spawn rm: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "lcp-admin: rm -f {file_path} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

/// The `repo_makecache` action: refreshes package metadata via dnf or apt.
/// Takes no further arguments.
///
/// Fallback policy matches `repo_add_action_with`: apt runs only when dnf
/// was demonstrably unavailable (could not be started). A `Failed` (dnf ran
/// and failed — network, configured-repo or permission trouble) stops
/// immediately: apt would hit the same world and its output would only
/// mask dnf's reason. `Unsupported` cannot occur for a bare `makecache`
/// (no flags); it is treated conservatively — also stop, return the reason.
fn repo_makecache_action() -> Result<(), String> {
    match run_repo_program("dnf", &["makecache"], "dnf") {
        Ok(()) => return Ok(()),
        Err(RepoProgramFailure::NotAvailable(reason)) => {
            match run_repo_program("apt-get", &["update"], "apt-get") {
                Ok(()) => return Ok(()),
                Err(other) => Err(format!(
                    "lcp-admin: {reason}; fallback: {}",
                    other.reason()
                )),
            }
        }
        Err(failure) => Err(format!("lcp-admin: {}", failure.reason())),
    }
}

/// The `repo_clean_cache <repo_id>` action: clears package metadata cache for
/// one repo via dnf or apt.
///
/// Fallback policy matches `repo_add_action_with`: apt runs only when dnf
/// was demonstrably unavailable. A mid-operation failure (repo id unknown,
/// permission trouble) stops immediately — `dnf clean --repo X` and
/// `apt-get clean` do not even address the same cache, so an apt fallback
/// would silently change the meaning of the operation.
fn repo_clean_cache_action(repo_id: &str) -> Result<(), String> {
    // Both halves of the policy hold independently — re-validate here even
    // though the app already validated.
    use root_policy::ensure_safe_operand;
    ensure_safe_operand(repo_id, "repository id")?;

    match run_repo_program(
        "dnf",
        &["clean", "expire-cache", "--repo", repo_id],
        "dnf",
    ) {
        Ok(()) => return Ok(()),
        Err(RepoProgramFailure::NotAvailable(reason)) => {
            match run_repo_program("apt-get", &["clean"], "apt-get") {
                Ok(()) => return Ok(()),
                Err(other) => Err(format!(
                    "lcp-admin: {reason}; fallback: {}",
                    other.reason()
                )),
            }
        }
        Err(failure) => Err(format!("lcp-admin: {}", failure.reason())),
    }
}

/// The `repo_config_manager_set <repo_id> <0|1>` action: writes dnf5's own
/// `<repo_id>.enabled` override with `config-manager setopt`.
///
/// This is the only channel the panel uses to enable or disable a dnf repo.
/// It never edits the repository file, so a repo whose configuration lives
/// under the package-owned `/usr/share/dnf5/repos.d` toggles correctly while
/// that file stays read-only.
///
/// No fallback: the app only calls this on a host where dnf5 is the package
/// manager, and `dnf4`/`apt` do not implement the same override file. A
/// failure is surfaced as-is.
fn repo_config_manager_set_action(repo_id: &str, value: &str) -> Result<(), String> {
    repo_config_manager_set_action_with(run_repo_program, repo_id, value)
}

/// Testable core of the set action: validation happens before `run` is
/// called, and `run` receives the exact argv the helper would execute.
fn repo_config_manager_set_action_with(
    run: impl Fn(&str, &[&str], &str) -> Result<(), RepoProgramFailure>,
    repo_id: &str,
    value: &str,
) -> Result<(), String> {
    // Both halves of the policy hold independently — re-validate here even
    // though the app already validated.
    use root_policy::{ensure_safe_operand, repo_override_id_valid};
    ensure_safe_operand(repo_id, "repository id")?;
    if !repo_override_id_valid(repo_id) {
        return Err(format!(
            "lcp-admin: the repository id contains characters config-manager cannot read: {repo_id}"
        ));
    }
    if value != "0" && value != "1" {
        return Err(format!(
            "lcp-admin: the enabled value must be 0 or 1, got: {value}"
        ));
    }

    let option = format!("{repo_id}.enabled={value}");
    run(
        "dnf5",
        &[
            "config-manager",
            "setopt",
            &option,
            "--create-missing-dir",
        ],
        "dnf5 config-manager setopt",
    )
    .map_err(|failure| format!("lcp-admin: {}", failure.reason()))
}

/// The `repo_config_manager_unset <repo_id> <option>` action: removes one
/// option from dnf5's override section for `<repo_id>` with
/// `config-manager unsetopt`. Used by delete cleanup so an override cannot
/// outlive the repository file.
///
/// No fallback for the same reason as `repo_config_manager_set_action`.
fn repo_config_manager_unset_action(repo_id: &str, option: &str) -> Result<(), String> {
    repo_config_manager_unset_action_with(run_repo_program, repo_id, option)
}

/// Testable core of the unset action — see `repo_config_manager_set_action_with`.
fn repo_config_manager_unset_action_with(
    run: impl Fn(&str, &[&str], &str) -> Result<(), RepoProgramFailure>,
    repo_id: &str,
    option: &str,
) -> Result<(), String> {
    use root_policy::{ensure_safe_operand, repo_override_id_valid, repo_override_option_valid};
    ensure_safe_operand(repo_id, "repository id")?;
    if !repo_override_id_valid(repo_id) {
        return Err(format!(
            "lcp-admin: the repository id contains characters config-manager cannot read: {repo_id}"
        ));
    }
    if !repo_override_option_valid(option) {
        return Err(format!(
            "lcp-admin: the option name must be lowercase letters, digits and underscores, got: {option}"
        ));
    }

    let operand = format!("{repo_id}.{option}");
    run(
        "dnf5",
        &["config-manager", "unsetopt", &operand],
        "dnf5 config-manager unsetopt",
    )
    .map_err(|failure| format!("lcp-admin: {}", failure.reason()))
}
/// The `write_repo_file <path>` action: writes the repository-manager's one
/// allowed root-owned file kind — a `.repo`/`.list`/`.sources` file in one of
/// the package manager's own repository directories.
///
/// Every half of the policy holds independently (the helper does not depend
/// on the app having validated anything):
///
/// * `ensure_repo_file_path` — absolute, no relative parts, no symlink in
///   any path element, only the repository directories of dnf/yum/apt,
///   repository file extensions only,
/// * the content arrives on stdin and is given to
///   `ensure_repo_file_content` — the same allowlist-only validator the app
///   uses: only directives the panel writes, `%releasever`-style URL
///   variables only, internet-only schemes, and *signature verification can
///   never be switched off* (an apt `signed-by`/`Signed-By` keyring must sit
///   in an approved root-owned keyring directory),
/// * the write itself runs through the descriptor-pinned core below.
fn write_repo_file_action(path: &str) -> Result<(), String> {
    ensure_repo_file_path(path)?;
    let content = read_stdin_content(REPO_CONTENT_MAX as u64, "repository content")?;
    ensure_repo_file_content(path, &content)?;
    install_root_owned_file(path, &content, "repository file").map(|_| ())
}

/// The `write_hosts_file` action: publishes `/etc/hosts` from stdin. The
/// destination is a constant — no argv names a path — and the content must
/// satisfy the same shared document policy the app checks before the
/// privileged call. The descriptor-pinned core keeps a revision backup and
/// publishes atomically, so the old shell-script channel is not needed.
fn write_hosts_file_action() -> Result<(), String> {
    let content = read_stdin_content(HOSTS_CONTENT_MAX as u64, "hosts file")?;
    validate_hosts_content(&content)?;
    install_root_owned_file(HOSTS_FILE, &content, "hosts file").map(|_| ())
}

/// The descriptor-pinned write core behind the root-owned config-file
/// actions (`write_profile_sh`, `write_hosts_file` and `write_repo_file`):
/// replaces a *validated* file at `path` with `content`.
///
/// * `/etc`-level parent directory is pinned: opened `O_NOFOLLOW`, and it
///   must be the privileged-owned, non group/world-writable directory the
///   policy confined `path` to before this core ever sees a name,
/// * an existing destination is stat'ed *without* following symlinks — a
///   symlinked destination is refused, never written through,
/// * an existing destination is copied to a timestamped `<name>.<ts>.bak`
///   sibling (fsynced) **before** the rename; if the backup cannot be made
///   the write is abandoned and the original is left untouched. A new file
///   has no backup,
/// * the content lands in a uniquely named `O_CREAT|O_EXCL|O_NOFOLLOW` temp
///   sibling, then one `renameat` publishes it (replacing whatever sits at
///   the destination name instead of following it),
/// * owner/mode transfer happens on the temp descriptor *before* the
///   rename, so there is no path-based `chmod`/`chown` race window,
/// * an existing file keeps its owner but the mode is **forced to 0644**; a
///   new file is 0644 `privileged:privileged`.
///
/// Returns the absolute path of the backup, or `None` for a new file.
fn install_root_owned_file(
    path: &str,
    content: &str,
    what: &str,
) -> Result<Option<String>, String> {
    use std::io::Write;

    let parent = std::path::Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let name = std::path::Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();

    // pin the parent: privileged-owned, never group/world-writable, never a
    // symlink
    let dir = open_dir_nofollow(CWD, &parent, &parent)?;
    let dir_stat = stat_fd(&dir, &parent)?;
    if dir_stat.st_uid != privileged_uid()
        || dir_stat.st_gid != privileged_gid()
        || dir_stat.st_mode & 0o022 != 0
    {
        return Err(format!(
            "lcp-admin: '{parent}' is not a safe privileged-owned directory; refusing."
        ));
    }

    // existing destination? stat *without* following and refuse symlinks;
    // otherwise the new file becomes privileged:privileged 0644
    let existing = match rustix::fs::statat(&dir, name.as_str(), AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) => {
            if (stat.st_mode & S_IFMT) != S_IFREG {
                return Err(format!(
                    "lcp-admin: '{path}' exists but is not a regular file; refusing to replace it."
                ));
            }
            Some((stat.st_uid, stat.st_gid))
        }
        Err(err) if err == rustix::io::Errno::NOENT => None,
        Err(_) => {
            return Err(format!(
                "lcp-admin: '{path}' could not be inspected; refusing to replace it."
            ))
        }
    };

    let temp_name = format!(".{name}.tmp.{}", unique_suffix());
    let fd = rustix::fs::openat(
        &dir,
        &temp_name,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::from_raw_mode(0o644),
    )
    .map_err(|_| format!("lcp-admin: could not create the temporary {what}"))?;

    let result = (|| -> Result<Option<String>, String> {
        let mut file = std::fs::File::from(fd);
        let (target_uid, target_gid) = existing.unwrap_or((dir_stat.st_uid, dir_stat.st_gid));
        // the destination is always 0644 — an existing file must not keep a
        // group/world-writable mode it may have had before
        rustix::fs::fchmod(&file, Mode::from_raw_mode(0o644))
            .map_err(|_| format!("lcp-admin: could not set the {what} mode"))?;
        // the helper runs as root, so a *new* file is already
        // privileged:privileged; an existing file keeps its owner — set it
        // via the descriptor when the owners differ (a no-op failure in the
        // fixture tests, where files are self-owned)
        if rustix::fs::fchown(
            &file,
            Some(Uid::from_raw(target_uid)),
            Some(Gid::from_raw(target_gid)),
        )
        .is_err()
        {
            let owned = stat_fd(&file, &format!("the temporary {what}"))?;
            if owned.st_uid != target_uid || owned.st_gid != target_gid {
                return Err(format!("lcp-admin: could not keep the {what} owner"));
            }
        }
        file.write_all(content.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|e| format!("lcp-admin: could not write the {what} content: {e}"))?;
        // keep the previous revision, flushed, before the rename can replace
        // it — a failed backup aborts the whole write
        let backup = if existing.is_some() {
            Some(create_backup_sibling(&dir, name.as_str(), &parent, what)?)
        } else {
            None
        };
        rustix::fs::renameat(
            dir.as_fd(),
            temp_name.as_str(),
            dir.as_fd(),
            name.as_str(),
        )
        .map_err(|_| format!("lcp-admin: could not publish the {what}"))?;
        Ok(backup)
    })();

    match result {
        Ok(backup) => Ok(backup),
        Err(message) => {
            let _ = rustix::fs::unlinkat(&dir, temp_name.as_str(), AtFlags::empty());
            Err(message)
        }
    }
}

/// Copy the current destination to a timestamped sibling through the pinned
/// directory descriptor, before the rename publishes the new content.
/// Refuses a symlinked destination (the caller already checked) and unlinking
/// its own partial file if anything fails.
fn create_backup_sibling(
    dir: &rustix::fd::OwnedFd,
    name: &str,
    parent: &str,
    what: &str,
) -> Result<String, String> {
    use std::io::{Read, Write};

    let src_fd = rustix::fs::openat(
        dir,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| {
        format!("lcp-admin: could not open the existing {what} for its backup; refusing.")
    })?;
    let mut src = std::fs::File::from(src_fd);
    let mut bytes = Vec::new();
    src.read_to_end(&mut bytes).map_err(|_| {
        format!("lcp-admin: could not read the existing {what} for its backup; refusing.")
    })?;

    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|age| age.as_secs())
        .unwrap_or(0);
    let backup_name = format!("{name}.{secs}_{}.bak", unique_suffix());
    let backup_fd = rustix::fs::openat(
        dir,
        backup_name.as_str(),
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::from_raw_mode(0o644),
    )
    .map_err(|_| format!("lcp-admin: could not create the {what} backup; refusing."))?;
    let mut backup = std::fs::File::from(backup_fd);

    let write_result = (|| -> Result<(), String> {
        backup
            .write_all(&bytes)
            .map_err(|_| format!("lcp-admin: could not write the {what} backup; refusing."))?;
        rustix::fs::fchmod(&backup, Mode::from_raw_mode(0o644))
            .map_err(|_| format!("lcp-admin: could not set the {what} backup mode; refusing."))?;
        backup
            .sync_all()
            .map_err(|_| format!("lcp-admin: could not flush the {what} backup; refusing."))
    })();
    if let Err(message) = write_result {
        let _ = rustix::fs::unlinkat(dir, backup_name.as_str(), AtFlags::empty());
        return Err(message);
    }
    Ok(format!("{parent}/{backup_name}"))
}

#[cfg(test)]
include!("main_tests.rs");
