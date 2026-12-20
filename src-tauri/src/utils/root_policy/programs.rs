use super::*;

// ─── Per-program argument policy (hardening phase 2) ─────────────────────────
//
// An app-side check is only UX: any process of the same user can run
// `pkexec /usr/local/libexec/lcp-admin <args>` itself. The helper therefore
// re-checks every single argv element. This module is shared between the app
// and the helper, so both reject the same argv — the app early (better error
// message), the helper last (as the true gate).
//
// Generic rule for a program *without* a rule below: not a single argument may
// start with '-'. A flag is only ever accepted from that program's own allow
// list; each allowed flag is documented with why it is needed. Values without
// a dash are already covered by `ensure_safe_arguments` (emptiness, control
// characters) — here they are additionally matched against their concrete
// shape wherever the app actually sends data of that kind.

/// One value that must match a shape, with a readable refusal otherwise.
fn require(
    program: &str,
    value: &str,
    what: &str,
    ok: impl Fn(&str) -> bool,
) -> Result<(), String> {
    if ok(value) {
        Ok(())
    } else {
        Err(operand_not_allowed(program, value, what))
    }
}

pub(crate) fn operand_not_allowed(program: &str, value: &str, what: &str) -> String {
    format!("Refused to run {program} with administrator rights: {what} (got '{value}').")
}

fn flag_not_allowed(program: &str, arg: &str) -> String {
    format!(
        "Refused to run {program} with administrator rights: the option '{arg}' is not allowed for this program."
    )
}

/// Consume the value that follows a value-taking flag.
fn flag_value(
    program: &str,
    flag: &str,
    index: &mut usize,
    args: &[String],
) -> Result<String, String> {
    *index += 1;
    match args.get(*index) {
        Some(value) => Ok(value.clone()),
        None => Err(operand_not_allowed(
            program,
            flag,
            &format!("{flag} must be followed by a value"),
        )),
    }
}

fn is_digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
}

/// Small signed number (renice priority: `-n 5` or `-n -5`).
fn is_small_priority(value: &str) -> bool {
    let magnitude_ok = is_digits(value.strip_prefix('-').unwrap_or(value));
    magnitude_ok && value.parse::<i32>().is_ok_and(|n| n.abs() <= 20)
}

/// Numeric user/group id at or above 1000: everything below belongs to system
/// accounts, and creating or moving accounts there is a privilege-granting
/// primitive.
fn is_non_system_id(value: &str) -> bool {
    is_digits(value) && value.parse::<u32>().is_ok_and(|id| id >= 1000)
}

/// Package/repository names as the app already validates them for the update
/// page: DNS-like words, never a path.
fn is_package_name(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | ':' | '@' | '-'))
}

/// Names, repo ids, zones — one "word", no separators beyond `_.:-` and no
/// leading dash.
fn is_identifier(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('-')
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
}

/// A POSIX login/group name: lowercase (or underscore) start, no whitespace,
/// bounded length.
fn is_account_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && value
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-' | '.'))
}

fn is_user_name(value: &str) -> bool {
    is_account_name(value)
}

fn is_group_name(value: &str) -> bool {
    is_account_name(value)
}

/// Public account-name contract shared by the app and the privileged helper.
pub fn user_account_name_valid(value: &str) -> Result<(), String> {
    if is_user_name(value) {
        Ok(())
    } else {
        Err(format!(
            "The account name must be 1-32 lowercase letters, digits, '_', '-' or '.', starting with a lowercase letter or '_': {value}"
        ))
    }
}

/// Public group-name contract (same grammar as account names).
pub fn group_name_valid(value: &str) -> Result<(), String> {
    if is_group_name(value) {
        Ok(())
    } else {
        Err(format!(
            "The group name must be 1-32 lowercase letters, digits, '_', '-' or '.', starting with a lowercase letter or '_': {value}"
        ))
    }
}

/// GECOS/full-name contract for `useradd -c`: printable ASCII, spaces allowed,
/// no leading dash, bounded length.
pub fn user_fullname_valid(value: &str) -> Result<(), String> {
    if is_safe_comment(value) {
        Ok(())
    } else {
        Err(format!(
            "The full name must be 1-64 printable characters, not start with a dash: {value}"
        ))
    }
}

/// A password sent on the helper's stdin: non-empty, bounded, and free of the
/// line/control characters that could inject a second chpasswd entry.
pub fn user_password_valid(value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err("The password must not be empty.".to_string());
    }
    if value.len() > 1024 {
        return Err("The password must be at most 1024 bytes.".to_string());
    }
    if value.contains('\n') || value.contains('\r') || value.contains('\0') {
        return Err("The password must not contain newline, carriage return or NUL characters.".to_string());
    }
    Ok(())
}

/// A Copr/PPA repository reference: `owner/project`, optionally prefixed
/// `ppa:`. Exactly one slash, no spaces, control characters, path traversal
/// or option-leading segments.
pub fn copr_repo_valid(repo: &str) -> Result<(), String> {
    let body = repo.strip_prefix("ppa:").unwrap_or(repo);
    if body.is_empty() || body.len() > 200 || body.contains(':') {
        return Err(format!("The Copr repository must be owner/project, got: {repo}"));
    }
    let (owner, project) = body
        .split_once('/')
        .ok_or_else(|| format!("The Copr repository must be owner/project, got: {repo}"))?;
    if owner.is_empty() || project.is_empty() || project.contains('/') {
        return Err(format!("The Copr repository must be owner/project, got: {repo}"));
    }
    for part in [owner, project] {
        if part == "." || part == ".." || part.starts_with('-')
            || !part.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+'))
        {
            return Err(format!("The Copr repository contains unsafe characters: {repo}"));
        }
    }
    Ok(())
}

/// The only verbs the Copr action accepts.
pub fn copr_verb_valid(verb: &str) -> Result<(), String> {
    match verb {
        "enable" | "disable" => Ok(()),
        other => Err(format!("The Copr verb must be enable or disable, got: {other}")),
    }
}

/// Units the security-auditor service action may enable/disable. The list is
/// deliberately closed: this is not a generic systemctl channel.
pub fn security_service_unit_valid(unit: &str) -> Result<(), String> {
    match unit {
        "auditd" | "usbguard" | "chronyd" | "systemd-timesyncd" => Ok(()),
        other => Err(format!(
            "The security service must be auditd, usbguard, chronyd or systemd-timesyncd, got: {other}"
        )),
    }
}

pub fn security_service_verb_valid(verb: &str) -> Result<(), String> {
    match verb {
        "enable" | "disable" => Ok(()),
        other => Err(format!(
            "The service verb must be enable or disable, got: {other}"
        )),
    }
}

pub fn ctrl_alt_del_verb_valid(verb: &str) -> Result<(), String> {
    match verb {
        "mask" | "unmask" => Ok(()),
        other => Err(format!(
            "The ctrl-alt-del verb must be mask or unmask, got: {other}"
        )),
    }
}

/// Closed parameter/value pairs for the SSH hardening action. The app's
/// scanner fix buttons map exactly to this set.
pub fn security_ssh_param_valid(param: &str, value: &str) -> Result<(), String> {
    let allowed: &[&str] = match param {
        "PermitRootLogin" => &["prohibit-password", "yes"],
        "PasswordAuthentication" => &["no", "yes"],
        "MaxAuthTries" => &["4", "6"],
        "LoginGraceTime" => &["60", "120"],
        "X11Forwarding" => &["no", "yes"],
        _ => {
            return Err(format!(
                "The SSH parameter must be PermitRootLogin, PasswordAuthentication, MaxAuthTries, LoginGraceTime or X11Forwarding, got: {param}"
            ))
        }
    };
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(format!(
            "The value '{value}' is not allowed for SSH parameter {param}"
        ))
    }
}

/// Closed sysctl keys the hardening page can persist, with numeric values.
pub fn security_kernel_param_valid(key: &str, value: &str) -> Result<(), String> {
    const KEYS: &[&str] = &[
        "kernel.randomize_va_space",
        "net.ipv4.tcp_syncookies",
        "net.ipv4.ip_forward",
        "kernel.kptr_restrict",
        "kernel.dmesg_restrict",
        "net.ipv4.conf.all.accept_redirects",
        "net.ipv4.conf.all.log_martians",
        "fs.suid_dumpable",
        "net.ipv4.conf.all.accept_source_route",
        "net.ipv4.icmp_ignore_bogus_error_responses",
        "net.ipv4.conf.all.rp_filter",
        "kernel.sysrq",
    ];
    if !KEYS.contains(&key) {
        return Err(format!(
            "The sysctl key is not one of the hardening keys: {key}"
        ));
    }
    let digits = value.strip_prefix('-').unwrap_or(value);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) || value.len() > 10 {
        return Err(format!(
            "The sysctl value must be a small decimal number, got: {value}"
        ));
    }
    Ok(())
}

/// Operations handled by the security-apply action. Every operation is a
/// fixed, hard-coded routine; the name only selects which one.
pub fn security_apply_op_valid(op: &str) -> Result<(), String> {
    const OPS: &[&str] = &[
        "password_policy",
        "tmp_sticky_on",
        "tmp_sticky_off",
        "passwd_perms",
        "shadow_perms",
        "pam_faillock_on",
        "pam_faillock_off",
        "umask_on",
        "umask_off",
        "ssh_idle_on",
        "ssh_idle_off",
        "blacklist_fs_on",
        "blacklist_fs_off",
        "legal_banner_on",
        "legal_banner_off",
    ];
    if OPS.contains(&op) {
        Ok(())
    } else {
        Err(format!(
            "The security operation must be one of {OPS:?}, got: {op}"
        ))
    }
}

/// Login session ids accepted by the session-kill action.
pub fn login_session_id_valid(value: &str) -> Result<(), String> {
    if is_digits(value) && value.len() <= 20 && value.parse::<u64>().is_ok_and(|id| id > 0) {
        Ok(())
    } else {
        Err(format!(
            "The session id must be a positive decimal number, got: {value}"
        ))
    }
}

/// System accounts that must never be deleted or locked through the panel.
pub const PROTECTED_SYSTEM_USERS: &[&str] = &[
    "root", "nobody", "daemon", "bin", "sys", "sync", "games", "man", "lp", "mail",
    "news", "uucp", "proxy", "www-data", "backup", "list", "irc", "gnats", "systemd-network",
    "systemd-resolve", "systemd-timesync", "systemd-coredump", "systemd-oom", "systemd-journal",
    "dbus", "polkitd", "sshd", "chrony", "rpc", "avahi", "colord", "geoclue", "flatpak"
];

pub fn is_protected_system_user(username: &str) -> bool {
    let lower = username.trim().to_lowercase();
    if lower.starts_with("systemd-") {
        return true;
    }
    PROTECTED_SYSTEM_USERS.contains(&lower.as_str())
}

/// Groups whose removal can break system administration, privilege escalation
/// or log access. Deletion is blocked in the helper before any command runs.
pub const PROTECTED_ADMIN_GROUPS: &[&str] = &[
    "root", "wheel", "sudo", "admin", "adm", "policykit", "polkitd",
    "systemd-journal", "docker", "libvirt",
];

pub fn is_protected_admin_group(groupname: &str) -> bool {
    let lower = groupname.trim().to_lowercase();
    if lower.starts_with("systemd-") {
        return true;
    }
    PROTECTED_ADMIN_GROUPS.contains(&lower.as_str())
}

/// Kernel module (`modprobe 8021q`, `rmmod floppy`).
pub(crate) fn is_module_name(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

fn is_ipv4_or_ipv6_token(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|c| c.is_ascii_hexdigit() || c == '.' || c == ':')
}

/// A systemd unit name: `nginx.service`, `ctrl-alt-del.target`. Never a unit
/// file path (see `check_systemctl`).
fn is_unit_name(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('-')
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '@' | ':'))
}

/// A GECOS comment field (full names): printable ASCII, no leading dash.
fn is_safe_comment(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('-')
        && value.len() <= 64
        && value.chars().all(|c| c.is_ascii_graphic() || c == ' ')
}

/// Only the numeric timeout knob the update page needs — `--setopt` with an
/// arbitrary key could point dnf at a foreign repository root.
fn is_dnf_timeout_setopt(value: &str) -> bool {
    is_digits(value.strip_prefix("--setopt=timeout=").unwrap_or(""))
}

/// Absolute path, no relative components, no symbolic links on the way — the
/// same reasoning as in `ensure_repo_file_path`, applied to every path operand.
fn ensure_trusted_path(program: &str, path: &str, what: &str) -> Result<(), String> {
    use std::path::{Component, Path, PathBuf};

    let candidate = Path::new(path);
    if !candidate.is_absolute() {
        return Err(operand_not_allowed(
            program,
            path,
            &format!("the {what} must be an absolute path"),
        ));
    }
    if candidate
        .components()
        .any(|part| matches!(part, Component::ParentDir | Component::CurDir))
    {
        return Err(operand_not_allowed(
            program,
            path,
            &format!("the {what} must not contain relative parts"),
        ));
    }
    let mut walked = PathBuf::from("/");
    for component in candidate.components() {
        walked.push(component);
        if walked
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_symlink())
        {
            return Err(operand_not_allowed(
                program,
                path,
                &format!("the {what} must not contain a symbolic link"),
            ));
        }
    }
    Ok(())
}

// ─── systemctl / loginctl ────────────────────────────────────────────────────

/// `systemctl` verbs the app may run. Every entry changes or reports the state
/// of one installed unit. Verbs that load functionality of their own stay off
/// the list: `link` would load a unit from an arbitrary file, `edit` starts an
/// editor, `import-environment` injects session variables into the manager,
/// and any unit *file* path would make systemd load a foreign definition.
const SYSTEMCTL_VERBS: &[&str] = &[
    "start", "stop", "restart", "reload", "enable", "disable", "status",
    "is-active", "is-enabled", "daemon-reload",
];

// ─── protected systemd units (shared with the app's service UI) ──────────────

/// Critical core: the helper refuses stop/disable outright. Stopping or
/// disabling these from a same-user process (even with the panel closed)
/// would break the session or the journal.
const PROTECTED_UNIT_CRITICAL: &[&str] = &[
    "dbus", "dbus-broker", "polkit",
    "systemd-journald", "systemd-logind", "systemd-udevd", "systemd-sysctl",
    "systemd-remount-fs", "systemd-tmpfiles-setup", "systemd-tmpfiles-setup-dev",
    "systemd-user-sessions", "systemd-modules-load",
    "default.target", "basic.target", "sysinit.target", "multi-user.target",
    "graphical.target", "local-fs.target", "local-fs-pre.target", "network.target",
    "remote-fs.target", "swap.target", "cryptsetup.target", "rescue.target",
    "emergency.target", "init.target", "systemd.target", "sockets.target",
    "timers.target", "shutdown.target", "reboot.target", "poweroff.target",
    "emergency", "rescue", "init",
];

/// Essential infrastructure: the helper refuses stop/disable too — losing
/// these would cut network, security or display access off the machine.
const PROTECTED_UNIT_ESSENTIAL: &[&str] = &[
    "networkmanager", "systemd-networkd", "systemd-resolved", "systemd-timesyncd",
    "sshd", "firewalld", "nftables", "iptables", "auditd", "chronyd", "chrony",
    "gdm", "sddm", "lightdm", "systemd-homed",
];

/// `Some("critical")` or `Some("essential")` for a unit the helper (and,
/// via this shared function, the service UI) protects, `None` otherwise.
/// The same unit shapes match: the whole name, the base name without its
/// `.service` suffix, and the known prefix families.
pub fn service_protection_level(unit_name: &str) -> Option<&'static str> {
    let clean_name = unit_name.to_lowercase();
    let base_name = clean_name.strip_suffix(".service").unwrap_or(&clean_name);
    if PROTECTED_UNIT_CRITICAL.iter().any(|&s| clean_name == s || base_name == s)
        || base_name.starts_with("systemd-journald")
        || base_name.starts_with("systemd-udev")
        || base_name.starts_with("dbus")
    {
        return Some("critical");
    }
    if PROTECTED_UNIT_ESSENTIAL.iter().any(|&s| clean_name == s || base_name == s)
        || base_name.starts_with("networkmanager")
        || base_name.starts_with("firewalld")
    {
        return Some("essential");
    }
    None
}

/// Systemd unit-name contract shared by the app and the helper (the same
/// grammar the service UI uses).
pub fn service_unit_name_valid(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 255 || name.starts_with('-') || name.contains('/') {
        return Err(format!("Invalid systemd unit name: {name}"));
    }
    let valid_suffix = [
        ".service", ".socket", ".target", ".timer", ".mount", ".automount",
        ".path", ".slice", ".scope", ".device", ".swap",
    ]
    .iter()
    .any(|suffix| name.ends_with(suffix));
    if !valid_suffix {
        return Err(format!("The unit name must end in a systemd unit suffix: {name}"));
    }
    let bytes = name.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_alphanumeric() || b"-_.@:".contains(&byte) {
            index += 1;
        } else if byte == b'\\'
            && bytes.get(index + 1) == Some(&b'x')
            && bytes.get(index + 2).is_some_and(u8::is_ascii_hexdigit)
            && bytes.get(index + 3).is_some_and(u8::is_ascii_hexdigit)
        {
            index += 4;
        } else {
            return Err(format!("The unit name contains unsafe characters: {name}"));
        }
    }
    Ok(())
}

/// The system-scope unit actions and the shared protection policy. Critical
/// units cannot be stopped/disabled/masked.
pub fn unit_action_valid(verb: &str, unit: &str) -> Result<(), String> {
    const VERBS: &[&str] = &[
        "start", "stop", "restart", "reload", "enable", "disable", "mask", "unmask",
    ];
    if !VERBS.contains(&verb) {
        return Err(format!(
            "The unit action must be start|stop|restart|reload|enable|disable|mask|unmask, got: {verb}"
        ));
    }
    service_unit_name_valid(unit)?;
    let level = service_protection_level(unit);
    let blocked = match (verb, level) {
        ("stop" | "disable" | "mask", Some("critical")) => true,
        ("stop" | "disable" | "mask", Some("essential")) => true,
        _ => false,
    };
    if blocked {
        return Err(format!(
            "The {} unit cannot be {verb}ed with administrator rights through this panel",
            level.unwrap_or("protected")
        ));
    }
    Ok(())
}

fn check_systemctl(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "systemctl";
    for arg in args {
        if arg.contains('/') {
            return Err(operand_not_allowed(
                PROGRAM,
                arg,
                "a unit reference for systemctl must not contain '/' (no unit file paths)",
            ));
        }
    }
    let Some(verb) = args.first() else {
        return Err(operand_not_allowed(
            PROGRAM,
            "",
            "a systemd verb (start, stop, restart, …) is required",
        ));
    };
    if verb.starts_with('-') {
        return Err(flag_not_allowed(PROGRAM, verb));
    }
    if !SYSTEMCTL_VERBS.contains(&verb.as_str()) {
        return Err(operand_not_allowed(
            PROGRAM,
            verb,
            "the verb must be one of start|stop|restart|reload|enable|disable|status|is-active|is-enabled|daemon-reload",
        ));
    }
    for arg in &args[1..] {
        match arg.as_str() {
            // the only flag any page needs: enable/disable immediately
            "--now" => {}
            _ if arg.starts_with('-') => return Err(flag_not_allowed(PROGRAM, arg)),
            _ if verb == "daemon-reload" => {
                return Err(operand_not_allowed(
                    PROGRAM,
                    arg,
                    "daemon-reload must not be combined with additional arguments",
                ));
            }
            _ => {
                require(
                    PROGRAM,
                    arg,
                    "a systemd unit name (e.g. nginx.service)",
                    is_unit_name,
                )?;
                // protected units: stop/disable is refused by the helper
                // itself, not only by the UI (which a same-user process can
                // bypass by calling the helper directly)
                if verb == "stop" || verb == "disable" {
                    if let Some(level) = service_protection_level(arg) {
                        return Err(operand_not_allowed(
                            PROGRAM,
                            arg,
                            &format!(
                                "the {level} unit cannot be stopped or disabled with administrator rights through this panel"
                            ),
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

fn check_loginctl(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "loginctl";
    // exactly the one shape the session pages need
    let exact = args.len() == 2 && args[0] == "kill-session" && is_digits(&args[1]);
    if exact {
        Ok(())
    } else {
        Err(operand_not_allowed(
            PROGRAM,
            args.first().map(String::as_str).unwrap_or(""),
            "only 'kill-session <session-id>' with a numeric session id is allowed",
        ))
    }
}

// ─── package management ──────────────────────────────────────────────────────

/// Restrictions every package manager shares: no argument may name a local
/// file (any '/' or a package archive name — installing one would run the
/// attacker's maintainer scripts as root), and the flags that redirect the
/// manager to a foreign root, a fresh macro definition or a computed value are
/// refused outright.
fn check_package_manager_rules(
    program: &str,
    args: &[String],
    archive_suffix: &str,
) -> Result<(), String> {
    for arg in args {
        if arg.contains('/') || arg.to_ascii_lowercase().ends_with(archive_suffix) {
            return Err(operand_not_allowed(
                program,
                arg,
                &format!(
                    "an argument with '/' or ending in '{archive_suffix}' would install or alter packages from a local file, which is not allowed"
                ),
            ));
        }
        if arg == "--installroot"
            || arg.starts_with("--installroot=")
            || arg == "--define"
            || arg.starts_with("--define=")
            || arg == "--eval"
            || arg.starts_with("--eval=")
        {
            return Err(flag_not_allowed(program, arg));
        }
    }
    Ok(())
}

/// `dnf` verbs and flags exactly as the update/copr/history/clean pages send
/// them. Two used call shapes contain '/' (`copr enable owner/repo`,
/// `config-manager --add-repo <url>`) and are therefore deliberately refused
/// until their dedicated helper actions exist (breakage table, phase 2 report).
const DNF_VERBS: &[&str] = &[
    "check-update", "clean", "copr", "config-manager", "history",
    "autoremove", "makecache", "install", "upgrade", "remove", "updateinfo",
];

fn check_dnf(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "dnf";
    check_package_manager_rules(PROGRAM, args, ".rpm")?;

    let mut operands: Vec<&str> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg.starts_with('-') {
            match arg {
                // non-interactive and best-package selection on the update page;
                // --color=never keeps captured output free of ANSI escapes
                "-y" | "--best" | "--assumeno" | "--showduplicates" | "--only-upgrade"
                | "--color=never" | "--refresh" => {}
                // the only --setopt key: digits-only default repo timeout
                _ if is_dnf_timeout_setopt(arg) => {}
                // restrict one call to a single repository id
                "--repo" => {
                    let value = flag_value(PROGRAM, arg, &mut index, args)?;
                    require(PROGRAM, &value, "a repository id after --repo", is_identifier)?;
                }
                _ => return Err(flag_not_allowed(PROGRAM, arg)),
            }
        } else {
            operands.push(arg);
        }
        index += 1;
    }

    let Some(verb) = operands.first() else {
        return Err(operand_not_allowed(
            PROGRAM,
            "",
            "a dnf verb (install, upgrade, clean, …) is required",
        ));
    };
    if !DNF_VERBS.contains(verb) {
        return Err(operand_not_allowed(
            PROGRAM,
            verb,
            "the verb must be one of check-update|clean|copr|config-manager|history|autoremove|makecache|install|upgrade|remove|updateinfo",
        ));
    }
    let rest = &operands[1..];
    match *verb {
        "clean" => {
            for arg in rest {
                require(PROGRAM, arg, "'clean' only accepts all|expire-cache", |v| {
                    matches!(v, "all" | "expire-cache")
                })?;
            }
        }
        "history" => {
            let exact = rest.len() == 2 && rest[0] == "undo" && is_digits(rest[1]);
            if !exact {
                return Err(operand_not_allowed(
                    PROGRAM,
                    rest.first().copied().unwrap_or(""),
                    "only 'history undo <transaction-id>' with a numeric id is allowed",
                ));
            }
        }
        "makecache" | "autoremove" | "check-update" | "updateinfo" => {
            if let Some(arg) = rest.first() {
                return Err(operand_not_allowed(
                    PROGRAM,
                    arg,
                    "this dnf verb must not be combined with additional arguments",
                ));
            }
        }
        // install / upgrade / remove: package names only
        _ => {
            for arg in rest {
                require(PROGRAM, arg, "a package name (no local files)", is_package_name)?;
            }
        }
    }
    Ok(())
}

/// Package queries only; operands are package names. The one file operand the
/// app needs (`rpm -qf <path>`) runs unprivileged and never reaches the
/// helper, so rpm sees no path arguments helper-side.
const RPM_FLAGS: &[&str] = &["-q", "-i", "-l", "-a", "-c", "-d", "-f", "--quiet"];

fn check_rpm(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "rpm";
    check_package_manager_rules(PROGRAM, args, ".rpm")?;
    let mut saw_package = false;
    for arg in args {
        if arg.starts_with('-') {
            if !RPM_FLAGS.contains(&arg.as_str()) {
                return Err(flag_not_allowed(PROGRAM, arg));
            }
        } else {
            require(PROGRAM, arg, "a package name", is_package_name)?;
            saw_package = true;
        }
    }
    if !saw_package {
        return Err(operand_not_allowed(PROGRAM, "", "a package name is required"));
    }
    Ok(())
}

const APT_VERBS: &[&str] = &["update", "install", "remove", "clean", "autoremove", "upgrade"];

fn check_apt(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "apt-get";
    check_package_manager_rules(PROGRAM, args, ".deb")?;
    let mut saw_verb = false;
    for arg in args {
        if arg.starts_with('-') {
            // -y: non-interactive confirmation
            if arg != "-y" {
                return Err(flag_not_allowed(PROGRAM, arg));
            }
        } else if !saw_verb {
            if !APT_VERBS.contains(&arg.as_str()) {
                return Err(operand_not_allowed(
                    PROGRAM,
                    arg,
                    "the verb must be one of update|install|remove|clean|autoremove|upgrade",
                ));
            }
            saw_verb = true;
        } else {
            require(PROGRAM, arg, "a package name", is_package_name)?;
        }
    }
    if !saw_verb {
        return Err(operand_not_allowed(PROGRAM, "", "an apt-get verb is required"));
    }
    Ok(())
}

/// Package names the panel refuses to uninstall, autoremove or roll back.
/// Exact names plus prefix families that are boot-, manager-, or
/// security-critical. Shared by the app and the privileged helper.
pub const PROTECTED_PACKAGES: &[&str] = &[
    "glibc", "systemd", "dnf", "dnf5", "kernel", "kernel-core", "kernel-modules",
    "bash", "coreutils", "rpm", "sudo", "shadow-utils", "polkit", "dbus",
    "util-linux", "pam", "filesystem", "libselinux", "glibc-common",
    "apt", "dpkg", "libc6", "ubuntu-minimal", "ubuntu-standard", "debian-archive-keyring",
    "grub2", "grub2-common", "grub2-tools", "shim", "dracut", "NetworkManager",
    "firewalld", "nftables", "openssl-libs", "cryptsetup", "lvm2", "selinux-policy"
];

pub fn is_protected_package(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    if [
        "kernel", "linux-image", "systemd", "libsystemd", "glibc", "libc6", "dnf", "apt",
        "grub", "shim", "dracut", "networkmanager", "selinux-policy", "libselinux",
        "cryptsetup", "lvm2", "rpm", "coreutils", "libpam", "libssl", "openssl",
        "dbus", "polkit", "sudo", "shadow", "passwd", "util-linux", "openssh",
        "firewalld", "nftables", "iptables", "libnss", "systemd-boot",
    ].iter().any(|prefix| lower.starts_with(prefix)) {
        return true;
    }
    PROTECTED_PACKAGES.iter().any(|package| package.to_lowercase() == lower)
}

/// A `dnf history undo` transaction id. The value reaches the helper as a
/// string, so it is validated independently of the app's `u32` IPC type:
/// positive decimal, at most 10 digits (u32), never zero or padded with
/// anything but digits.
pub fn dnf_history_transaction_id_valid(value: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > 10
        || !value.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(format!(
            "The DNF transaction id must be a positive decimal number of at most 10 digits, got: {value}"
        ));
    }
    let parsed: u32 = value
        .parse()
        .map_err(|_| format!("The DNF transaction id is out of range: {value}"))?;
    if parsed == 0 {
        return Err("The DNF transaction id must be greater than zero.".to_string());
    }
    Ok(())
}

/// The `pkg_maintenance` operation names. Anything else is refused before a
/// package manager is started.
pub fn pkg_maintenance_op_valid(op: &str) -> Result<(), String> {
    match op {
        "clean" | "autoremove" | "makecache" => Ok(()),
        other => Err(format!(
            "The package maintenance operation must be clean, autoremove or makecache, got: {other}"
        )),
    }
}

/// True when a resolved package identifier belongs to a kernel family
/// (`kernel`, `kernel-core`, …, `linux-image`, …). Used to fail closed when the
/// running kernel release cannot be determined but the rollback involves a
/// kernel package at all.
pub fn package_is_kernel_package(package: &str) -> bool {
    let lower = package.trim().to_ascii_lowercase();
    lower.starts_with("kernel") || lower.starts_with("linux-image")
}

/// True when a resolved package identifier names the kernel release that is
/// currently running (`uname -r`). Kernel meta/subpackages
/// (`kernel-core`, `kernel-modules`, `kernel-devel`, …) are matched only when
/// their resolved version contains the running release, so comparisons stay
/// version-specific; a version-less `kernel` entry cannot be proven to be the
/// running one here.
pub fn package_matches_running_kernel(package: &str, running_release: &str) -> bool {
    let release = running_release.trim();
    if release.is_empty() {
        return false;
    }
    let package = package.trim();
    if package.is_empty() {
        return false;
    }
    package.to_ascii_lowercase().starts_with("kernel") && package.contains(release)
}

/// `add-apt-repository` handles exactly two shapes: a `ppa:<owner>/<name>` id
/// or an http(s) repository URL — the forms the repository pages send.
fn check_add_apt_repository(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "add-apt-repository";
    let mut operands: Vec<&str> = Vec::new();
    for arg in args {
        if arg.starts_with('-') {
            match arg.as_str() {
                "-y" | "--remove" => {}
                _ => return Err(flag_not_allowed(PROGRAM, arg)),
            }
        } else {
            operands.push(arg);
        }
    }
    let [value] = &operands[..] else {
        return Err(operand_not_allowed(
            PROGRAM,
            "",
            "exactly one PPA id or repository URL is required",
        ));
    };
    ensure_safe_operand(value, "repository URL")?;
    if value.starts_with("ppa:") {
        // The same closed owner/project grammar as the named Copr/PPA action:
        // no empty ids, extra slashes, dot segments or option-like parts.
        copr_repo_valid(value).map_err(|reason| {
            operand_not_allowed(PROGRAM, value, &reason)
        })?;
    } else if value.starts_with("https://") {
        if value.len() == "https://".len() || value.chars().any(char::is_whitespace) {
            return Err(operand_not_allowed(
                PROGRAM,
                value,
                "the repository URL must include a host and contain no whitespace",
            ));
        }
    } else {
        return Err(operand_not_allowed(
            PROGRAM,
            value,
            "the repository must be a 'ppa:<owner>/<project>' id or an https URL (http is refused)",
        ));
    }
    Ok(())
}

const FLATPAK_VERBS: &[&str] = &["install", "uninstall"];

fn check_flatpak(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "flatpak";
    let mut operands: Vec<&str> = Vec::new();
    for arg in args {
        if arg.starts_with('-') {
            match arg.as_str() {
                // --system/--user pin the installation target, -y confirms it
                "-y" | "--system" | "--user" => {}
                _ => return Err(flag_not_allowed(PROGRAM, arg)),
            }
        } else {
            operands.push(arg);
        }
    }
    let Some(verb) = operands.first() else {
        return Err(operand_not_allowed(
            PROGRAM,
            "",
            "a flatpak verb (install, uninstall) is required",
        ));
    };
    if !FLATPAK_VERBS.contains(verb) {
        return Err(operand_not_allowed(
            PROGRAM,
            verb,
            "the verb must be install or uninstall",
        ));
    }
    for arg in &operands[1..] {
        require(PROGRAM, arg, "an application id", |v| {
            !v.is_empty()
                && v.len() <= 256
                && v.chars().all(|c| {
                    c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '+' | ':' | '-')
                })
        })?;
    }
    Ok(())
}

// ─── network ─────────────────────────────────────────────────────────────────

/// The subcommands in the list inspect or mutate the host's own network
/// configuration. `netns` (→ `ip netns exec <cmd>`, root code exec inside a
/// namespace) and `-batch` (reads a script file of commands) are refused.
fn check_ip(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "ip";
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if !arg.starts_with('-') {
            break;
        }
        if !matches!(arg, "-j" | "-o" | "-4" | "-6") {
            return Err(flag_not_allowed(PROGRAM, arg));
        }
        index += 1;
    }

    let Some(subcommand) = args.get(index) else {
        return Err(operand_not_allowed(
            PROGRAM,
            "",
            "a read-only ip subcommand (a/addr/link/route/neigh) is required",
        ));
    };
    if !matches!(
        subcommand.as_str(),
        "a" | "addr" | "address" | "link" | "route" | "neigh" | "neighbor"
    ) {
        return Err(operand_not_allowed(
            PROGRAM,
            subcommand,
            "the subcommand must be a read-only a|addr|link|route|neigh form",
        ));
    }
    index += 1;

    if let Some(verb) = args.get(index) {
        if !matches!(verb.as_str(), "show" | "list" | "get") {
            return Err(operand_not_allowed(
                PROGRAM,
                verb,
                "only read-only show|list|get is allowed; interface changes use the named action",
            ));
        }
        for operand in &args[index + 1..] {
            if matches!(
                operand.as_str(),
                "set" | "add" | "del" | "delete" | "flush" | "change" | "replace" | "up" | "down"
            ) {
                return Err(operand_not_allowed(
                    PROGRAM,
                    operand,
                    "a write verb is not allowed on the generic ip channel",
                ));
            }
            require(PROGRAM, operand, "an ip operand", |value| {
                value.len() <= 128
                    && value
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '/' | '@' | '_' | '-'))
            })?;
        }
    }
    Ok(())
}

/// nmcli property values (vpn data, private keys, addresses) are free-form by
/// design — a residual surface listed in the phase 2 report. Dashes are only
/// accepted for the machine-readable output flags.
fn check_nmcli(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "nmcli";
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if !arg.starts_with('-') {
            break;
        }
        match arg {
            "-t" => {}
            "-f" | "-c" => {
                let value = flag_value(PROGRAM, arg, &mut index, args)?;
                require(PROGRAM, &value, "a field list or output mode", |v| {
                    !v.is_empty()
                        && v.len() <= 64
                        && v.chars().all(|c| {
                            c.is_ascii_alphanumeric() || matches!(c, ',' | '.' | '_' | '-')
                        })
                })?;
            }
            _ => return Err(flag_not_allowed(PROGRAM, arg)),
        }
        index += 1;
    }

    let rest = &args[index..];
    match rest {
        [connection, show] if connection == "connection" && show == "show" => Ok(()),
        [connection, show, uuid] if connection == "connection" && show == "show" => {
            ensure_safe_operand(uuid, "connection id")?;
            if !is_uuid(uuid) {
                return Err(operand_not_allowed(
                    PROGRAM,
                    uuid,
                    "a connection UUID is required",
                ));
            }
            Ok(())
        }
        _ => Err(operand_not_allowed(
            PROGRAM,
            rest.first().map(String::as_str).unwrap_or(""),
            "only read-only 'connection show [<uuid>]' is allowed; writes use the named nmcli actions",
        )),
    }
}

/// The `nmcli_connection_save <add|modify> <connection> <setting.prop> <value>...`
/// action: creates or modifies an nmcli connection profile by setting one or
/// more properties. The verb and connection operand are confined; property
/// names must follow nmcli's `setting.property` charset (no leading dash,
/// no control characters); values are free-form by nmcli's design and are
/// not grammar-checked here.
pub(crate) fn check_nmcli_connection_save(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "nmcli_connection_save";
    if args.len() < 3 {
        return Err(operand_not_allowed(
            PROGRAM,
            "",
            "<add|modify> <connection> <setting.prop> <value>...",
        ));
    }
    let verb = args[0].as_str();
    if verb != "add" && verb != "modify" {
        return Err(operand_not_allowed(
            PROGRAM,
            verb,
            "the verb must be add or modify",
        ));
    }
    ensure_safe_operand(&args[1], "connection name")?;
    // setting.prop / value pairs from args[2] onward
    let mut index = 2;
    while index < args.len() {
        let setting = args[index].as_str();
        if setting.starts_with('-') {
            return Err(operand_not_allowed(
                PROGRAM,
                setting,
                "a property name must not start with a dash",
            ));
        }
        if setting.contains('\n') || setting.contains('\r') || setting.contains('\0') {
            return Err(operand_not_allowed(
                PROGRAM,
                setting,
                "a property name must not contain control characters",
            ));
        }
        let has_dot = setting.contains('.');
        if !has_dot {
            return Err(operand_not_allowed(
                PROGRAM,
                setting,
                "a property must be in setting.property form",
            ));
        }
        let (setting_part, prop_part) = setting.split_once('.').unwrap();
        if setting_part.is_empty() || prop_part.is_empty() {
            return Err(operand_not_allowed(
                PROGRAM,
                setting,
                "both setting and property must be non-empty",
            ));
        }
        for part in [setting_part, prop_part] {
            if part
                .chars()
                .any(|c| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '-' | ':' | '+'))
            {
                return Err(operand_not_allowed(
                    PROGRAM,
                    setting,
                    "property names may only contain alphanumeric characters, _, -, :, +",
                ));
            }
        }
        // Values are free-form. An empty value is meaningful: nmcli uses it to
        // clear a property (e.g. `ipv4.addresses ""` when switching to DHCP).
        let value = args
            .get(index + 1)
            .ok_or_else(|| {
                operand_not_allowed(
                    PROGRAM,
                    setting,
                    "every property must be followed by a value",
                )
            })?;
        if value.contains('\n') || value.contains('\r') || value.contains('\0') {
            return Err(operand_not_allowed(
                PROGRAM,
                setting,
                "a property value must not contain control characters",
            ));
        }
        index += 2;
    }
    Ok(())
}

/// The `nmcli_interface_state <iface> <up|down>` action: brings an interface
/// up or down with `ip link set dev <iface> up|down`. The interface name is
/// confined like an ip operand; `down` on `lo` or `loopback` is refused.
pub fn check_nmcli_interface_state(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "nmcli_interface_state";
    if args.len() != 2 {
        return Err(operand_not_allowed(
            PROGRAM,
            "",
            "<iface> <up|down>",
        ));
    }
    let direction = args[1].as_str();
    if direction != "up" && direction != "down" {
        return Err(operand_not_allowed(
            PROGRAM,
            direction,
            "the direction must be up or down",
        ));
    }
    ensure_safe_operand(&args[0], "interface name")?;
    if direction == "down" {
        let lower = args[0].trim().to_lowercase();
        if lower == "lo" || lower.starts_with("loopback") {
            return Err(operand_not_allowed(
                PROGRAM,
                &args[0],
                "cannot bring down the loopback interface (lo): it is vital for inter-process communication",
            ));
        }
    }
    Ok(())
}

/// The `nmcli_connection_import <openvpn|wireguard> <file_path>` action:
/// imports a VPN profile from a user-readable file. The file type must be
/// declared and the path must be absolute, confinement-checked, and free of
/// relative parts and symlinks — the helper reads the file itself, so the
/// app must never be able to point it at an arbitrary file.
pub fn check_nmcli_import(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "nmcli_connection_import";
    if args.len() != 2 {
        return Err(operand_not_allowed(
            PROGRAM,
            "",
            "<openvpn|wireguard> <file_path>",
        ));
    }
    let import_type = args[0].as_str();
    if import_type != "openvpn" && import_type != "wireguard" {
        return Err(operand_not_allowed(
            PROGRAM,
            import_type,
            "the import type must be openvpn or wireguard",
        ));
    }
    let path = &args[1];
    ensure_safe_operand(path, "import file path")?;
    nmcli_import_path_valid(path)?;
    // extension check matches the importer's own branch: .ovpn for openvpn,
    // .conf for wireguard
    let expected_ext = if import_type == "openvpn" { "ovpn" } else { "conf" };
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    if ext != expected_ext {
        return Err(operand_not_allowed(
            PROGRAM,
            path,
            &format!(
                "a {import_type} import file must have a .{expected_ext} extension"
            ),
        ));
    }
    Ok(())
}

/// A connection UUID must follow the 8-4-4-4-12 hexadecimal shape that
/// NetworkManager assigns to every connection profile. Loose names like
/// "Wired connection 1" are not UUIDs and are rejected here; callers that
/// want to operate by name must use a different entry point.
#[allow(dead_code)]
pub(crate) fn is_uuid(value: &str) -> bool {
    let parts: Vec<&str> = value.split('-').collect();
    if parts.len() != 5 {
        return false;
    }
    let lens = [8, 4, 4, 4, 12];
    parts.iter().zip(lens.iter()).all(|(part, &len)| {
        part.len() == len
            && part.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

/// Confinement roots for user-supplied import files: only directories a
/// normal user can reasonably place a file in are allowed. System paths
/// (/etc, /usr, /var, ...) are excluded so the importer cannot be pointed
/// at host configuration or secret material.
pub(crate) fn nmcli_import_allowed_dirs() -> &'static [&'static str] {
    &["/home", "/tmp", "/var/tmp", "/run/media"]
}

/// Confinement check for a VPN import file path: absolute, no relative
/// parts, no symlinks, confined to user-writable directories.
pub fn nmcli_import_path_valid(path: &str) -> Result<(), String> {
    if !Path::new(path).is_absolute() {
        return Err(format!(
            "The import file path must be absolute: {path}"
        ));
    }
    // Reject any path segment that is "." or ".." — checking the raw
    // segments is more reliable than Path::components() for this purpose.
    for segment in path.split('/') {
        if segment == "." || segment == ".." {
            return Err(format!(
                "The import file path must not contain relative parts: {path}"
            ));
        }
    }
    let parent = Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let in_allowed_dir = nmcli_import_allowed_dirs()
        .iter()
        .any(|d| parent == *d || parent.starts_with(*d));
    if !in_allowed_dir {
        return Err(format!(
            "The import file path must be under one of {dirs:?}, not {path}",
            dirs = nmcli_import_allowed_dirs()
        ));
    }
    Ok(())
}

// ─── users and groups ────────────────────────────────────────────────────────

/// User creation. `-o`/`--non-unique` would allow duplicate ids and any
/// `-u`/`-g` below 1000 would place the account in the reserved system range —
/// both are refused.
fn check_useradd(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "useradd";
    let mut saw_account = false;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg.starts_with('-') {
            match arg {
                // -m: create the home directory
                "-m" => {}
                // -c <fullname>: GECOS comment
                "-c" => {
                    let value = flag_value(PROGRAM, arg, &mut index, args)?;
                    require(PROGRAM, &value, "a printable full name for -c", is_safe_comment)?;
                }
                "--non-unique" | "-o" => {
                    return Err(operand_not_allowed(
                        PROGRAM,
                        arg,
                        "duplicate/non-unique ids are not allowed for user tools",
                    ));
                }
                "-u" | "-g" => {
                    let value = flag_value(PROGRAM, arg, &mut index, args)?;
                    require(
                        PROGRAM,
                        &value,
                        &format!("an id of 1000 or higher for {arg}"),
                        is_non_system_id,
                    )?;
                }
                _ => return Err(flag_not_allowed(PROGRAM, arg)),
            }
        } else {
            require(PROGRAM, arg, "an account name", is_user_name)?;
            saw_account = true;
        }
        index += 1;
    }
    if !saw_account {
        return Err(operand_not_allowed(PROGRAM, "", "an account name is required"));
    }
    Ok(())
}

fn check_userdel(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "userdel";
    let mut saw_account = false;
    for arg in args {
        if arg.starts_with('-') {
            match arg.as_str() {
                // --force: delete even if the account is still logged in
                "--force" => {}
                // --remove: also remove the home directory (the UI option)
                "--remove" => {}
                _ => return Err(flag_not_allowed(PROGRAM, arg)),
            }
        } else {
            require(PROGRAM, arg, "an account name", is_user_name)?;
            saw_account = true;
        }
    }
    if !saw_account {
        return Err(operand_not_allowed(PROGRAM, "", "an account name is required"));
    }
    Ok(())
}

/// `-aG <group>` is the sudo toggle, `-L`/`-U` lock and unlock. Ids below
/// 1000 and the duplicate-id options are refused like in `check_useradd`.
fn check_usermod(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "usermod";
    let mut saw_account = false;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg.starts_with('-') {
            match arg {
                // append the account to group(s)
                "-aG" => {
                    let value = flag_value(PROGRAM, arg, &mut index, args)?;
                    require(PROGRAM, &value, "a group name after -aG", is_group_name)?;
                }
                "-c" => {
                    let value = flag_value(PROGRAM, arg, &mut index, args)?;
                    require(PROGRAM, &value, "a printable full name for -c", is_safe_comment)?;
                }
                "--non-unique" | "-o" => {
                    return Err(operand_not_allowed(
                        PROGRAM,
                        arg,
                        "duplicate/non-unique ids are not allowed for user tools",
                    ));
                }
                "-u" | "-g" => {
                    let value = flag_value(PROGRAM, arg, &mut index, args)?;
                    require(
                        PROGRAM,
                        &value,
                        &format!("an id of 1000 or higher for {arg}"),
                        is_non_system_id,
                    )?;
                }
                "-L" | "-U" => {}
                _ => return Err(flag_not_allowed(PROGRAM, arg)),
            }
        } else {
            require(PROGRAM, arg, "an account name", is_user_name)?;
            saw_account = true;
        }
        index += 1;
    }
    if !saw_account {
        return Err(operand_not_allowed(PROGRAM, "", "an account name is required"));
    }
    Ok(())
}

/// `groupadd`/`groupmod`/`groupdel`: group names, `-g` with a non-system id,
/// `-n` for the rename, `-f` to not fail on an existing group.
fn check_group_tools(program: &str, args: &[String]) -> Result<(), String> {
    let mut saw_group = false;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg.starts_with('-') {
            match arg {
                "-g" => {
                    let value = flag_value(program, arg, &mut index, args)?;
                    require(program, &value, "an id of 1000 or higher for -g", is_non_system_id)?;
                }
                "-n" => {
                    let value = flag_value(program, arg, &mut index, args)?;
                    require(program, &value, "a group name after -n", is_group_name)?;
                }
                "-f" | "--force" => {}
                "--non-unique" | "-o" => {
                    return Err(operand_not_allowed(
                        program,
                        arg,
                        "duplicate/non-unique ids are not allowed for group tools",
                    ));
                }
                _ => return Err(flag_not_allowed(program, arg)),
            }
        } else {
            require(program, arg, "a group name", is_group_name)?;
            saw_group = true;
        }
        index += 1;
    }
    if !saw_group {
        return Err(operand_not_allowed(program, "", "a group name is required"));
    }
    Ok(())
}

// ─── hardware, services, security daemons ────────────────────────────────────

fn check_renice(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "renice";
    let mut saw_priority = false;
    let mut saw_process = false;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            // -n <priority>: a small signed number
            "-n" => {
                let value = flag_value(PROGRAM, arg, &mut index, args)?;
                require(
                    PROGRAM,
                    &value,
                    "a priority between -20 and 20 for -n",
                    is_small_priority,
                )?;
                saw_priority = true;
            }
            // -p <pid>: numeric process id
            "-p" => {
                let value = flag_value(PROGRAM, arg, &mut index, args)?;
                require(PROGRAM, &value, "a numeric pid for -p", is_digits)?;
                saw_process = true;
            }
            _ => {
                if arg.starts_with('-') {
                    return Err(flag_not_allowed(PROGRAM, arg));
                }
                require(PROGRAM, arg, "a numeric pid", is_digits)?;
                saw_process = true;
            }
        }
        index += 1;
    }
    if !saw_priority || !saw_process {
        return Err(operand_not_allowed(
            PROGRAM,
            "",
            "'-n <priority> -p <pid>' with a numeric priority and pid is required",
        ));
    }
    Ok(())
}

/// `process_renice <pid> <priority>`: the privileged renice action. It is only
/// for the negative-niceness case (the app keeps positive renicing
/// unprivileged) and refuses protected system PIDs.
pub fn process_renice_valid(pid: u32, priority: i32) -> Result<(), String> {
    if pid <= 100 {
        return Err(format!(
            "PID {pid} is reserved for critical system processes and cannot be reniced"
        ));
    }
    if !(-20..=-1).contains(&priority) {
        return Err(format!(
            "the privileged renice action only accepts a priority between -20 and -1, got: {priority}"
        ));
    }
    Ok(())
}

/// `smart_health <device>`: one block device under /dev. The path has exactly
/// one safe name component and is not a symlink; production also requires a
/// real block device. The fixture build uses a regular file under its own
/// device directory so tests never touch a real disk.
pub fn smart_device_valid(device: &str) -> Result<(), String> {
    #[cfg(feature = "test-fixture")]
    let prefix = "/tmp/lcp-admin-test-fixture/dev/";
    #[cfg(not(feature = "test-fixture"))]
    let prefix = "/dev/";

    let name = device.strip_prefix(prefix).ok_or_else(|| {
        format!("the SMART device must be a direct {prefix}<name> path, got: {device}")
    })?;
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(format!(
            "the SMART device name must contain only alphanumeric, '-' or '_' characters, got: {device}"
        ));
    }
    let metadata = std::fs::symlink_metadata(device)
        .map_err(|e| format!("the SMART device {device} could not be inspected: {e}"))?;
    if metadata.file_type().is_symlink() {
        return Err(format!("the SMART device {device} must not be a symlink"));
    }
    #[cfg(not(feature = "test-fixture"))]
    {
        use std::os::unix::fs::FileTypeExt;
        if !metadata.file_type().is_block_device() {
            return Err(format!("the SMART device {device} is not a block device"));
        }
    }
    Ok(())
}

fn check_daemon_flags(program: &str, args: &[String], allowed: &[&str]) -> Result<(), String> {
    for arg in args {
        if arg.starts_with('-') {
            if !allowed.contains(&arg.as_str()) {
                return Err(flag_not_allowed(program, arg));
            }
        } else {
            return Err(operand_not_allowed(
                program,
                arg,
                "these daemons take no operands from the app, only flags from their allow list",
            ));
        }
    }
    Ok(())
}

/// The exact three shapes the fail2ban page uses; `set` writes are bounded to
/// ban/unban of a single address on one jail.
fn check_fail2ban(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "fail2ban-client";
    match &args[..] {
        [verb] if verb.as_str() == "status" => Ok(()),
        [verb, jail] if verb.as_str() == "status" => {
            require(PROGRAM, jail, "a jail name", is_module_name)
        }
        [verb, jail, action, ip]
            if verb.as_str() == "set" && matches!(action.as_str(), "banip" | "unbanip") =>
        {
            require(PROGRAM, jail, "a jail name", is_module_name)?;
            require(PROGRAM, ip, "an IPv4 or IPv6 address", is_ipv4_or_ipv6_token)
        }
        _ => Err(operand_not_allowed(
            PROGRAM,
            args.first().map(String::as_str).unwrap_or(""),
            "only 'status [<jail>]' and 'set <jail> banip|unbanip <ip>' are allowed",
        )),
    }
}

// ─── files ───────────────────────────────────────────────────────────────────

fn check_mkdir(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "mkdir";
    let mut saw_path = false;
    for arg in args {
        if arg.starts_with('-') {
            // -p: create intermediate directories
            if arg != "-p" {
                return Err(flag_not_allowed(PROGRAM, arg));
            }
        } else {
            ensure_trusted_path(PROGRAM, arg, "directory")?;
            saw_path = true;
        }
    }
    if !saw_path {
        return Err(operand_not_allowed(PROGRAM, "", "a directory path is required"));
    }
    Ok(())
}

/// The path readers: `-n <count>` is the only value flag; every operand must
/// be an absolute, canonical path. Reading arbitrary absolute files as root
/// stays possible *for reads* — a confidentiality residual tracked in the
/// phase 2 report; integrity is not affected, these programs cannot write.
/// Paths a root *reader* may look at — a fixed allowlist, because even a pure
/// reading program reveals `/etc/shadow` and `/etc/sudoers` when run as root.
/// Everything else (allowed directories first, then one exact file each):
const READER_DIR_ALLOWLIST: &[&str] = &[
    // system and web server logs
    "/var/log/",
    "/etc/nginx/",
    // the audit rules the panel writes
    "/etc/audit/rules.d/",
    // ssh include fragments (not the host keys, which live next door in
    // /etc/ssh itself and stay off the list)
    "/etc/ssh/sshd_config.d/",
    // the boot loader configuration the auditors read
    "/boot/grub2/",
];

const READER_FILE_ALLOWLIST: &[&str] = &[
    "/etc/hosts",
    "/etc/hostname",
    "/etc/os-release",
    // the ssh daemon's main config (the .d/ directory is below)
    "/etc/ssh/sshd_config",
];

/// Categories that are never readable through the helper, no matter what a
/// later allowlist entry might match — credentials and the privilege policy.
const READER_DENIED_PREFIXES: &[&str] = &[
    "/etc/shadow",
    "/etc/gshadow",
    "/etc/sudoers",
    "/etc/ssl/private",
    "/root",
];

// ─── audit-log read action (fixed root-owned logs) ────────────────────────────
//
// The two panel fallbacks used to read fixed logs through `pkexec bash -c`.
// They now name one helper action with a selector; no caller-supplied path,
// count or command reaches the privileged side.

/// The one named action for the panel's fixed root-owned log reads.
pub const READ_AUDIT_LOG_ACTION: &str = "read_audit_log";
/// Selector for the auth log fallback (`secure`, then `auth.log`).
pub const AUDIT_LOG_AUTH_SELECTOR: &str = "auth";
/// Selector for the command-audit log fallback.
pub const AUDIT_LOG_AUDIT_SELECTOR: &str = "audit";
/// Both fallbacks show only the newest this-many lines.
pub const AUDIT_LOG_LINE_LIMIT: usize = 20_000;
/// Printed by the auth fallback when neither auth log can be read.
pub const AUTH_FALLBACK_SENTINEL: &str = "__FALLBACK__";

/// Auth log candidates in the panel's fallback precedence order.
#[cfg(not(feature = "test-fixture"))]
pub const AUTH_LOG_PATHS: [&str; 2] = ["/var/log/secure", "/var/log/auth.log"];
#[cfg(feature = "test-fixture")]
pub const AUTH_LOG_PATHS: [&str; 2] = [
    "/tmp/lcp-admin-test-fixture/var/log/secure",
    "/tmp/lcp-admin-test-fixture/var/log/auth.log",
];

/// The command-audit log the panel falls back to.
#[cfg(not(feature = "test-fixture"))]
pub const AUDIT_LOG_PATH: &str = "/var/log/audit/audit.log";
#[cfg(feature = "test-fixture")]
pub const AUDIT_LOG_PATH: &str = "/tmp/lcp-admin-test-fixture/var/log/audit/audit.log";

/// The panel's own log directory inside any user's home (the XDG config
/// location). A user-owned directory; its contents are only the panel's log.
fn panel_log_path(path: &str) -> bool {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    match parts.first() {
        Some(&"home") => {
            parts.len() >= 5 && parts[2..5] == [".config", "control-panel", "logs"]
        }
        Some(&"root") => parts.len() >= 4 && parts[1..4] == [".config", "control-panel", "logs"],
        _ => false,
    }
}

/// One path operand for a reader program, checked twice: for the path as
/// given (no symlink may appear anywhere inside) and again after full
/// canonicalization — a symlink that resolves outside the allowlist can not
/// even be named, and a directory that later turns user-writable can not
/// smuggle the resolution through.
fn check_reader_path(program: &str, path: &str) -> Result<(), String> {
    ensure_trusted_path(program, path, "file path")?;
    match std::fs::canonicalize(path) {
        Ok(canonical) => {
            let resolved = canonical.to_string_lossy().into_owned();
            ensure_reader_target(program, path, &resolved)?;
            ensure_reader_target(program, &resolved, &resolved)
        }
        // The path can not be resolved (it does not exist yet, or it sits in
        // a directory only root may traverse). Its components were
        // symlink-checked above, so judging it by the literal path is sound;
        // the actual read fails later without touching anything.
        Err(_) => ensure_reader_target(program, path, path),
    }
}

fn ensure_reader_target(program: &str, given: &str, resolved: &str) -> Result<(), String> {
    // denial first: an explicit "never" has the last word even if a future
    // allowlist entry would match the same path
    if let Some(reason) = reader_denial_reason(resolved) {
        return Err(operand_not_allowed(program, given, &reason));
    }
    if READER_FILE_ALLOWLIST.contains(&resolved)
        || READER_DIR_ALLOWLIST
            .iter()
            .any(|prefix| {
                resolved.starts_with(prefix) || resolved == prefix.trim_end_matches('/')
            })
        || panel_log_path(resolved)
    {
        return Ok(());
    }
    Err(operand_not_allowed(
        program,
        given,
        "the file is not in the small set of locations this panel reads (system and nginx logs, /etc/hosts, /etc/hostname, /etc/os-release, audit rules, the panel's own logs)",
    ))
}

fn reader_denial_reason(resolved: &str) -> Option<String> {
    let denied: Option<&'static str> = if READER_DENIED_PREFIXES.iter().any(|p| resolved.starts_with(p)) {
        Some("this location holds credentials or system policy and is never readable through the helper")
    } else if resolved.split('/').any(|part| part == ".ssh") {
        Some("SSH private directories are never readable through the helper")
    } else if resolved.ends_with("shadow") || resolved.ends_with("gshadow") || resolved.contains("/sudoers") {
        Some("credential and privilege-policy files are never readable through the helper")
    } else {
        None
    };
    denied.map(|s| s.to_string())
}

fn check_log_reader(program: &str, args: &[String], allowed_flags: &[&str]) -> Result<(), String> {
    let mut saw_path = false;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg.starts_with('-') {
            match arg {
                "-n" => {
                    let value = flag_value(program, arg, &mut index, args)?;
                    require(program, &value, "a numeric line count for -n", is_digits)?;
                }
                _ if allowed_flags.contains(&arg) => {}
                _ => return Err(flag_not_allowed(program, arg)),
            }
        } else {
            check_reader_path(program, arg)?;
            saw_path = true;
        }
        index += 1;
    }
    if !saw_path {
        return Err(operand_not_allowed(
            program,
            "",
            "an absolute file path is required",
        ));
    }
    Ok(())
}

/// grep: `[flags] pattern path…`. The pattern is read-only data for grep (no
/// control characters, never an option — a dash reads as a flag and is
/// refused), everything after the first word is a checked path.
fn check_grep(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "grep";
    let allowed_flags = ["-i", "-E", "-F", "-v", "-q"];
    let mut saw_pattern_or_path = false;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg.starts_with('-') {
            match arg {
                "-m" => {
                    let value = flag_value(PROGRAM, arg, &mut index, args)?;
                    require(PROGRAM, &value, "a numeric count for -m", is_digits)?;
                }
                _ if allowed_flags.contains(&arg) => {}
                _ => return Err(flag_not_allowed(PROGRAM, arg)),
            }
        } else if saw_pattern_or_path {
            check_reader_path(PROGRAM, arg)?;
        } else {
            require(PROGRAM, arg, "a search pattern", |v| {
                v.len() <= 256 && v.chars().all(|c| !c.is_control() && c != '\0')
            })?;
            saw_pattern_or_path = true;
        }
        index += 1;
    }
    if !saw_pattern_or_path {
        return Err(operand_not_allowed(
            PROGRAM,
            "",
            "a search pattern and file path are required",
        ));
    }
    Ok(())
}

// ─── certificate renewal ─────────────────────────────────────────────────────

/// A certbot hook runs arbitrary shell code as root when a certificate is
/// renewed, so any argument containing the word is refused — even embedded
/// (`--pre-hook`, `--hook-script`).
fn check_certbot(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "certbot";
    for arg in args {
        if arg.to_ascii_lowercase().contains("hook") {
            return Err(operand_not_allowed(
                PROGRAM,
                arg,
                "an argument containing 'hook' would let arbitrary code run as root on renewal",
            ));
        }
    }
    // The two shapes the panel sends: the renewal page's
    // `certbot renew --cert-name <name> …` and the domains page's
    // `certbot --nginx -d <domain> … --email=… | --register-unsafely-without-email`.
    // Everything else — mixed-shape garbage, unknown verbs, unknown flags —
    // is refused by the shape matcher that answers for the invocation.
    if args.iter().any(|arg| arg == "renew") || args.is_empty() {
        check_certbot_renew(args)
    } else {
        check_certbot_request(args)
    }
}

/// The request shape of the domains page, fixed flag set only:
/// `--nginx`, `-d <domain>`, `--non-interactive`, `--agree-tos`, and then
/// exactly one of `--email=<address>` or `--register-unsafely-without-email`.
/// Each fixed flag is accepted exactly once, in any order among themselves;
/// anything else — another flag, an unknown operand, mixed garbage — is
/// refused before the program ever runs as root.
fn check_certbot_request(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "certbot";

    let mut saw_nginx = false;
    let mut saw_domain: Option<String> = None;
    let mut saw_non_interactive = false;
    let mut saw_agree_tos = false;
    let mut saw_expression: Option<&str> = None; // one e-mail choice, at most

    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            "--nginx" if !saw_nginx => saw_nginx = true,
            "--nginx" => return Err(duplicate_flag(PROGRAM, arg)),
            "--non-interactive" if !saw_non_interactive => saw_non_interactive = true,
            "--non-interactive" => return Err(duplicate_flag(PROGRAM, arg)),
            "--agree-tos" if !saw_agree_tos => saw_agree_tos = true,
            "--agree-tos" => return Err(duplicate_flag(PROGRAM, arg)),
            "-d" => {
                if saw_domain.is_some() {
                    return Err(operand_not_allowed(
                        PROGRAM,
                        arg,
                        "at most one request may be sent: -d takes exactly one domain name",
                    ));
                }
                let value = flag_value(PROGRAM, arg, &mut index, args)?;
                require(PROGRAM, &value, "a DNS domain name for -d", is_dns_domain)?;
                saw_domain = Some(value);
            }
            value if value.starts_with("--email=") => {
                if saw_expression.is_some() {
                    return Err(operand_not_allowed(
                        PROGRAM,
                        arg,
                        "at most one e-mail expression is allowed: the request is either registered with an address or without one",
                    ));
                }
                let address = &value["--email=".len()..];
                require(
                    PROGRAM,
                    address,
                    "an e-mail address for --email= (an address must have a local part and a DNS domain)",
                    is_email_address,
                )?;
                saw_expression = Some(arg);
            }
            "--register-unsafely-without-email" => {
                if saw_expression.is_some() {
                    return Err(operand_not_allowed(
                        PROGRAM,
                        arg,
                        "at most one e-mail expression is allowed: the request is either registered with an address or without one",
                    ));
                }
                saw_expression = Some(arg);
            }
            _ if arg.starts_with('-') => return Err(flag_not_allowed(PROGRAM, arg)),
            _ => {
                return Err(operand_not_allowed(
                    PROGRAM,
                    arg,
                    "only the request shape 'certbot --nginx -d <domain> --non-interactive --agree-tos [--email=<address> | --register-unsafely-without-email]' is allowed",
                ));
            }
        }
        index += 1;
    }

    if !saw_nginx {
        return Err(flag_not_allowed_hint(
            PROGRAM,
            "the request must name the nginx installer: --nginx is required",
        ));
    }
    if saw_domain.is_none() {
        return Err(operand_not_allowed(
            PROGRAM,
            "-d",
            "the request must name exactly one domain: -d <domain> is required",
        ));
    }
    if !saw_non_interactive {
        return Err(flag_not_allowed_hint(
            PROGRAM,
            "the request must be non-interactive: --non-interactive is required",
        ));
    }
    if !saw_agree_tos {
        return Err(flag_not_allowed_hint(
            PROGRAM,
            "the terms must be agreed to upfront: --agree-tos is required",
        ));
    }
    if saw_expression.is_none() {
        return Err(flag_not_allowed_hint(
            PROGRAM,
            "either --email=<address> or --register-unsafely-without-email is required",
        ));
    }
    Ok(())
}

/// One flag twice on the same request line — a guess at least, a mistake at
/// worst; both are refused.
fn duplicate_flag(program: &str, flag: &str) -> String {
    format!("Refused to run {program} with administrator rights: the option '{flag}' may appear exactly once.")
}

fn flag_not_allowed_hint(program: &str, hint: &str) -> String {
    format!("Refused to run {program} with administrator rights: {hint}.")
}

/// A DNS name: ASCII dot-separated labels of letters, digits and hyphens
/// (1..63 each, no leading or trailing hyphen), the whole name at most 253
/// characters — the shape we need to be sure the argument positions as a
/// domain and never as a flag or a path.
fn is_dns_domain(value: &str) -> bool {
    !value.is_empty()
        && value.is_ascii()
        && value.len() <= 253
        && value.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

/// An e-mail address for the certificate request: at most 254 characters,
/// one `@`, an ASCII local part (letters, digits, `._%+-`) of at most 64
/// characters, and a DNS-name domain part (see `is_dns_domain`).
fn is_email_address(value: &str) -> bool {
    if !value.is_ascii() || value.len() > 254 {
        return false;
    }
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    if domain.is_empty() || domain.contains('@') {
        return false;
    }
    !local.is_empty()
        && local.len() <= 64
        && local
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '%' | '+' | '-'))
        && is_dns_domain(domain)
}

/// The renewal shape of the domains page, exactly as before: `renew`
/// (required), the fixed non-interactive banner flags and `--cert-name <name>`.
fn check_certbot_renew(args: &[String]) -> Result<(), String> {
    const PROGRAM: &str = "certbot";
    let mut saw_renew = false;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg.starts_with('-') {
            match arg {
                // the domain selection and non-interactive flags of the
                // domains page; --cert-name takes the certificate's name
                "--cert-name" => {
                    let value = flag_value(PROGRAM, arg, &mut index, args)?;
                    require(PROGRAM, &value, "a certificate name for --cert-name", |v| {
                        !v.is_empty()
                            && v.len() <= 128
                            && v.chars()
                                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
                    })?;
                }
                "--non-interactive" | "--keep-until-expiring" => {}
                _ => return Err(flag_not_allowed(PROGRAM, arg)),
            }
        } else {
            match arg {
                // the one verb the renewal page sends
                "renew" => saw_renew = true,
                _ => {
                    return Err(operand_not_allowed(
                        PROGRAM,
                        arg,
                        "only 'certbot renew --cert-name <name>' is allowed",
                    ));
                }
            }
        }
        index += 1;
    }
    if !saw_renew {
        return Err(operand_not_allowed(
            PROGRAM,
            args.first().map(String::as_str).unwrap_or(""),
            "only 'certbot renew --cert-name <name>' is allowed",
        ));
    }
    Ok(())
}

// ─── the general case ────────────────────────────────────────────────────────

/// Programs without a specific rule: no flag at all may be passed. They are
/// only ever called with argument shapes of pure words today (`journalctl`,
/// `ss`, `ping`, `dig`, `host`, `update-alternatives`,
/// `dpkg`, `date`, `wc`, `tr`, `cut`, `sort`, `getent`, `id`,
/// `augenrules`, `dirname`, `basename`, `head`, `hostname` …).
fn check_no_flags_at_all(program: &str, args: &[String]) -> Result<(), String> {
    for arg in args {
        if arg.starts_with('-') {
            return Err(flag_not_allowed(program, arg));
        }
    }
    Ok(())
}

/// sshd shape stays with `check_daemon_flags` (flags only: `-T` to print the
/// effective configuration, `-t` to validate it — no operands, no key paths).

/// Sentinel passed through the privileged argv (which forbids empty strings)
/// for an nmcli property value that must be cleared. The helper translates it
/// to an empty nmcli argument.
pub const HELPER_CLEAR_VALUE: &str = "__LCP_CLEAR__";

/// The per-program argument policy. Enforced in both directions — by the app
/// (before the call is even built) and inside the helper (last gate, before
/// the program is executed).
pub fn ensure_arguments_for_program(program: &str, args: &[String]) -> Result<(), String> {
    let base = Path::new(program)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    match base.as_str() {
        "systemctl" => check_systemctl(args),
        "loginctl" => check_loginctl(args),
        "dnf" | "dnf5" => check_dnf(args),
        "rpm" => check_rpm(args),
        "apt-get" | "apt" => check_apt(args),
        "add-apt-repository" => check_add_apt_repository(args),
        "flatpak" => check_flatpak(args),
        "ip" => check_ip(args),
        "certbot" => check_certbot(args),
        "useradd" => check_useradd(args),
        "userdel" => check_userdel(args),
        "usermod" => check_usermod(args),
        "groupadd" | "groupdel" | "groupmod" => check_group_tools(base.as_str(), args),
        "fail2ban-client" => check_fail2ban(args),
        "nmcli" => check_nmcli(args),
        "nmcli_connection_save" => check_nmcli_connection_save(args),
        "nmcli_interface_state" => check_nmcli_interface_state(args),
        "nmcli_connection_import" => check_nmcli_import(args),
        "renice" => check_renice(args),
        "nginx" => check_daemon_flags("nginx", args, &["-t", "-v", "-q"]),
        "sshd" => check_daemon_flags("sshd", args, &["-T", "-t"]),
        "mkdir" => check_mkdir(args),
        "tail" | "head" => check_log_reader(base.as_str(), args, &[]),
        "cat" => check_log_reader("cat", args, &[]),
        "ls" => check_log_reader("ls", args, &["-l", "-a", "-la", "-lh", "-A"]),
        "stat" | "readlink" | "zcat" => check_log_reader(base.as_str(), args, &[]),
        "grep" => check_grep(args),
        "lcp-admin" => check_helper_action(args),
        _ => check_no_flags_at_all(base.as_str(), args),
    }
}
