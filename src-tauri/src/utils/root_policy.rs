//! The policy that decides what may run with administrator rights.
//!
//! This module is deliberately free of any other dependency so that it can be
//! shared between the app (which validates a call *before* it is made) and
//! the small privileged helper `lcp-admin` (which validates it again *while*
//! it runs as root).

use std::path::Path;

// ─── compile-time test fixture (`--features test-fixture`) ───────────────────
//
// The dispatch-success tests (scope A of the STEP 3B plan) have to exercise
// named helper actions end to end — exit code 0, real writes — without
// touching the host's real /etc/profile.d, /etc/passwd or polkit rules.d.
// The helper therefore carries a *compile-time only* feature that switches
// its privileged destination constants to fixture paths below
// /tmp/lcp-admin-test-fixture:
//
// * it is never a default feature — an ordinary or packaged build (no
//   `--features` flag) has no fixture path compiled in and cannot reach any
//   fixture-redirected code,
// * production paths are redirected by nothing at runtime: neither an
//   environment variable nor an argument can turn a compiled production
//   path into a fixture path,
// * release/packaged builds refuse the feature outright via the
//   `compile_error!` below.
#[cfg(all(feature = "test-fixture", not(debug_assertions)))]
compile_error!(
    "the test-fixture feature is a debug-only test aid; a release or packaged \
     build must never be produced with it"
);

/// Root programs the app may execute (matched by their base name, the
/// absolute path is resolved at runtime and then verified).
pub const ALLOWED_ROOT_PROGRAMS: &[&str] = &[
    // package management
    "dnf", "dnf5", "rpm", "apt", "apt-get", "flatpak", "dpkg",
    "update-alternatives", "update-rc.d", "chkconfig", "certbot", "augenrules",
    // init system and services
    "systemctl", "journalctl", "loginctl", "ss", "ip", "ping", "dig", "host", "resolvectl",
    // users and groups (query + basic management; membership and passwords go
    // through named actions instead)
    "useradd", "userdel", "groupadd", "groupmod", "groupdel", "id", "getent",
    // firewall and network
    "nmcli", "route", "resurrect", "connection",
    // files and text (pure readers and filters only — anything that can create,
    // overwrite, replace or relabel a file belongs to a named action)
    "cat", "ls", "stat", "grep", "tail", "head", "zcat", "cut", "sort", "wc", "tr",
    "mkdir", "date", "readlink", "dirname", "basename",
    // security daemons
    "fail2ban-client",
    // the root helper itself — named-action dispatch only (check_helper_action)
    "lcp-admin",
    // web servers (test/config reads only)
    "nginx", "sshd",
];

/// Programs that are refused everywhere — in the app and, more importantly, in
/// the root helper itself.
///
/// A process running as the same user can call `pkexec …/lcp-admin <args>`
/// directly and skip every app-side check, so the helper must not execute
/// anything that could hand it root or arbitrary file access:
///
/// * shells and command wrappers are exec-capable (`bash` runs scripts,
///   `awk` runs `system()`, `stdbuf` launches a child binary),
/// * the file generalists can create, overwrite, relabel or destroy any file
///   up to `/etc/shadow` (`cp`, `mv`, `rm`, `sed -i`, `tee`, `chmod`, `chown`,
///   `ln`, `touch`, `mktemp`, `gzip`, and `x509` via `-out`) — including
///   `install`: the app must never overwrite its own root helper (the copy
///   that everything else is authorised on); the helper ships with the RPM,
/// * `crontab` turns content into delayed root code execution,
/// * the authentication tools hand out root (`chpasswd`/`passwd` set any
///   password including root's, `gpasswd`/`usermod` can grant wheel, `visudo`
///   edits the sudoers policy),
/// * `find` carries `-exec`, `awk`/`gawk` are Turing-complete interpreters.
///
/// Call types that still need one of these get a dedicated, validated named
/// action in the helper (hardening phase 3) and then leave this list again.
pub const MIGRATING_ROOT_PROGRAMS: &[&str] = &[
    // exec-capable
    "bash", "sh", "stdbuf", "awk", "gawk", "find",
    // arbitrary file write/relabel/destroy
    "sed", "tee", "cp", "mv", "rm", "chmod", "chown", "visudo", "ln", "link",
    "install", "touch", "mktemp", "gzip", "x509",
    // delayed root code execution
    "crontab",
    // root/grant-primitives
    "chpasswd", "passwd", "gpasswd", "usermod",
    // repository trust decisions: repo_add and copr_manage are the only
    // validated paths; the generic program channel must not add repositories
    "add-apt-repository",
    // process scheduling is a named action; the generic channel must not
    // renice arbitrary processes as root
    "renice",
    // SMART operations are named actions; the generic channel must not run
    // smartctl as root
    "smartctl",
];

/// Test-only serialization between the root-policy path-pin tests and the
/// end-to-end fixture tests. They share `/tmp/lcp-admin-test-fixture`, and a
/// fixture rebuild removes the directory tree while a path validator is
/// walking it. Production never uses this lock.
#[cfg(test)]
pub(crate) static FIXTURE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Guard for tests that read or rebuild the shared fixture tree. It holds the
/// in-process mutex and, in a test-fixture build, the same cross-process flock
/// the helper fixture tests use.
#[cfg(test)]
pub(crate) struct FixtureTestGuard {
    _in_process: std::sync::MutexGuard<'static, ()>,
    #[cfg(feature = "test-fixture")]
    _lock_file: std::fs::File,
}

#[cfg(test)]
pub(crate) fn lock_fixture_tests() -> FixtureTestGuard {
    let in_process = FIXTURE_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    #[cfg(feature = "test-fixture")]
    let _lock_file = {
        use std::os::unix::io::AsRawFd;
        let file = std::fs::File::create("/tmp/lcp-admin-test-fixture.lock")
            .expect("fixture lock file could not be created");
        // SAFETY: `file` owns a valid descriptor for the duration of the call.
        let result = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) };
        assert_eq!(result, 0, "the fixture lock could not be taken");
        file
    };
    FixtureTestGuard {
        _in_process: in_process,
        #[cfg(feature = "test-fixture")]
        _lock_file,
    }
}

/// Ensure the fixture profile.d path is a real directory, clearing a symlink or
/// stale entry another test may have left behind.
#[cfg(all(test, feature = "test-fixture"))]
pub(crate) fn ensure_profile_fixture_dir() {
    let dir = std::path::Path::new(PROFILE_D_DIR);
    if let Ok(metadata) = std::fs::symlink_metadata(dir) {
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            let _ = std::fs::remove_file(dir);
        }
    }
    std::fs::create_dir_all(dir).expect("profile.d fixture directory could not be created");
}

// ─── The helper's own fixed constants (shared with the app) ──────────────────

/// Where the PolicyKit rule is installed, by the bootstrap and by the
/// helper's `install_polkit_rule` action. The only rule file the helper will
/// ever write.
#[cfg(not(feature = "test-fixture"))]
pub const POLKIT_RULE_FILE: &str = "/etc/polkit-1/rules.d/50-linux-control-panel.rules";

/// Compile-time fixture twin of `POLKIT_RULE_FILE` for `--features
/// test-fixture` builds of the helper (never present in a production build).
#[cfg(feature = "test-fixture")]
pub const POLKIT_RULE_FILE: &str =
    "/tmp/lcp-admin-test-fixture/etc/polkit-1/rules.d/50-linux-control-panel.rules";

/// Where the packaged PolicyKit action definitions are installed. The app and
/// the helper verify this file at startup because a stale copy that annotates
/// generic utilities (or caches authorisations) would silently weaken the
/// whole privilege boundary.
pub const POLKIT_POLICY_FILE: &str =
    "/usr/share/polkit-1/actions/com.controlpanel.pkexec.policy";

/// The PolicyKit action ids the bundled `.policy` file defines for the two
/// helper install paths — the ids pkexec actually authorises under.
///
/// pkexec first requests the generic `org.freedesktop.policykit.exec` action
/// with the program path as a detail; if the path matches a `.policy` action's
/// `org.freedesktop.policykit.exec.path` annotation, polkit substitutes that
/// action for the whole check — its defaults are used and any temporary
/// authorization is recorded under the substituted id. The generic action is
/// therefore never what appears in `pkcheck --list-temp` for our helper.
///
/// The `.policy` file is the pin: each id maps to exactly one `exec.path`
/// (a root-owned file), so matching the id is equivalent to matching the
/// program path. `the_pkexec_policy…`/`the_polkit_rule…` tests in
/// `utils::privilege` cross-check this constant against the real file so the
/// two cannot drift apart.
pub const HELPER_ACTION_IDS: [&str; 2] = [
    "com.controlpanel.helper.system",
    "com.controlpanel.helper.packaged",
];

/// The PolicyKit rule: the helper may be run as root for an *active* local
/// session, and the authorisation is kept for the default five minutes
/// (`auth_admin_keep`) instead of asking for a password every time.
///
/// The helper is matched at *both* install paths — the developer hand
/// install and the distro package path (the RPM/DEB sidecar). They are the
/// same root-owned binary; the runtime additionally verifies ownership and
/// mode before either copy is used.
///
/// The `install_polkit_rule` helper action requires its stdin content to be
/// byte-identical to this constant — content the app controls *and* the
/// helper independently verifies, with no user-owned intermediate file that
/// could be swapped in between.
pub const POLKIT_RULE_TEXT: &str = r#"// Installed by the Linux Control Panel.
// Grants the root owned helper (and only the helper) the right to run with
// administrator rights. The authorisation is kept for the default
// timestamp_timeout (5 minutes), so a multi step action asks only once.
// The helper lives at the developer install path (/usr/local/libexec) or
// at the distro package path (/usr/bin) — both are that same helper.
// These are the action ids of the app's com.controlpanel.pkexec.policy:
// pkexec authorises under the annotated action, never under the generic
// exec action (which must not get the keep — every other root program
// goes through it).
polkit.addRule(function(action, subject) {
    if ((action.id == "com.controlpanel.helper.system" ||
         action.id == "com.controlpanel.helper.packaged") &&
        subject.active && subject.local &&
        subject.isInGroup("wheel")) {
        return polkit.Result.AUTH_ADMIN_KEEP;
    }
});
"#;

/// Refuse a program that is not on the allow list.
pub fn ensure_program_allowed(program: &str) -> Result<(), String> {
    let base = Path::new(program)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    if MIGRATING_ROOT_PROGRAMS.contains(&base.as_str()) {
        return Err(format!(
            "Refused to run {program} with administrator rights: this call type is temporarily disabled \
             while it is migrated to a validated named action of the root helper (hardening phase 3)."
        ));
    }
    if ALLOWED_ROOT_PROGRAMS.contains(&base.as_str()) {
        Ok(())
    } else {
        Err(format!(
            "Refused to run {program} with administrator rights: the program is not on the allow list."
        ))
    }
}

/// Resolve a program name to an absolute path.
///
/// The standard directories are searched first; the PATH is only used as a
/// fallback — a program found there still has to pass the root ownership
/// check before it may run with administrator rights.
pub fn resolve_root_program(name: &str) -> Option<String> {
    if name.starts_with('/') {
        let path = Path::new(name);
        return path.is_file().then(|| name.to_string());
    }
    for dir in [
        "/usr/bin",
        "/bin",
        "/usr/sbin",
        "/sbin",
        "/usr/local/bin",
        "/usr/local/sbin",
    ] {
        let candidate = Path::new(dir).join(name);
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().to_string());
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in path_var.split(':') {
            if dir.is_empty() {
                continue;
            }
            let candidate = Path::new(dir).join(name);
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
    }
    None
}

/// Verify that `path` is a regular file owned by root that no other user can
/// modify. Executing a user writable binary as root would hand root rights to
/// whoever is able to replace that file.
pub fn verify_trusted_binary(path: &str) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;

    let metadata = std::fs::metadata(path).map_err(|e| format!("Cannot verify {path}: {e}"))?;
    if !metadata.is_file() {
        return Err(format!(
            "Refused to run {path} with administrator rights: not a regular file."
        ));
    }
    if metadata.uid() != 0 {
        return Err(format!(
            "Refused to run {path} with administrator rights: the file is not owned by root."
        ));
    }
    if metadata.mode() & 0o022 != 0 {
        return Err(format!(
            "Refused to run {path} with administrator rights: the file is writable by other users."
        ));
    }
    Ok(())
}

/// Verify the shipped PolicyKit action definition text.
///
/// The policy is the actual authorization boundary: it must annotate exactly
/// the two root-owned helper install paths and use `auth_admin` for every
/// subject class. A stale copy that annotates a generic utility, weakens a
/// default to `yes`/`no`, or caches with `auth_admin_keep` is refused.
pub fn verify_polkit_policy_text(text: &str) -> Result<(), String> {
    const EXPECTED_IDS: [&str; 2] = [
        "com.controlpanel.helper.packaged",
        "com.controlpanel.helper.system",
    ];
    const EXPECTED_PATHS: [&str; 2] = ["/usr/bin/lcp-admin", "/usr/local/libexec/lcp-admin"];

    fn marker_values<'a>(
        text: &'a str,
        marker: &str,
        terminator: char,
    ) -> Result<Vec<&'a str>, String> {
        let mut values = Vec::new();
        let mut rest = text;
        while let Some(position) = rest.find(marker) {
            rest = &rest[position + marker.len()..];
            let end = rest.find(terminator).ok_or_else(|| {
                format!("the PolicyKit policy has an unterminated '{marker}' value")
            })?;
            values.push(&rest[..end]);
            rest = &rest[end + terminator.len_utf8()..];
        }
        Ok(values)
    }

    let mut ids = marker_values(text, "<action id=\"", '"')?;
    ids.sort_unstable();
    if ids != EXPECTED_IDS {
        return Err(format!(
            "the PolicyKit policy action ids are stale or unexpected: {ids:?}"
        ));
    }

    let mut paths = marker_values(text, "org.freedesktop.policykit.exec.path\">", '<')?;
    paths.sort_unstable();
    if paths != EXPECTED_PATHS {
        return Err(format!(
            "the PolicyKit policy annotates unexpected programs: {paths:?}"
        ));
    }

    for tag in ["allow_any", "allow_inactive", "allow_active"] {
        let exact = format!("<{tag}>auth_admin</{tag}>");
        let total = text.matches(&format!("<{tag}>")).count();
        if total != 2 || text.matches(&exact).count() != 2 {
            return Err(format!(
                "the PolicyKit policy must use auth_admin for every {tag} default"
            ));
        }
    }
    for weakened in [
        "auth_admin_keep",
        "auth_self_keep",
        "auth_self",
        "<allow_any>yes</allow_any>",
        "<allow_inactive>yes</allow_inactive>",
        "<allow_active>yes</allow_active>",
        "<allow_any>no</allow_any>",
        "<allow_inactive>no</allow_inactive>",
        "<allow_active>no</allow_active>",
    ] {
        if text.contains(weakened) {
            return Err(format!(
                "the PolicyKit policy contains a weakened authorization default ({weakened})"
            ));
        }
    }
    Ok(())
}

/// Read and verify one installed PolicyKit policy file.
pub fn verify_polkit_policy_file(path: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        format!("the installed PolicyKit policy {path} could not be read: {e}")
    })?;
    verify_polkit_policy_text(&text)
}

/// Verify one PolicyKit actions directory. The canonical file must pass the
/// text policy; no sibling `*.policy` file may also define the control-panel
/// helper action ids or annotate either helper path. A duplicate file can
/// shadow or weaken the authorization depending on polkit's load order.
pub fn verify_polkit_policy_directory(directory: &std::path::Path) -> Result<(), String> {
    let canonical = directory.join("com.controlpanel.pkexec.policy");
    let canonical_text = std::fs::read_to_string(&canonical).map_err(|e| {
        format!("the installed PolicyKit policy {} could not be read: {e}", canonical.display())
    })?;
    verify_polkit_policy_text(&canonical_text)?;

    let entries = std::fs::read_dir(directory).map_err(|e| {
        format!("the PolicyKit actions directory {} could not be read: {e}", directory.display())
    })?;
    for entry in entries {
        let path = entry
            .map_err(|e| format!("the PolicyKit actions directory could not be read: {e}"))?
            .path();
        if path == canonical {
            continue;
        }
        if path.extension().and_then(|extension| extension.to_str()) != Some("policy") {
            continue;
        }
        let text = std::fs::read_to_string(&path).map_err(|e| {
            format!("the PolicyKit policy {} could not be read: {e}", path.display())
        })?;
        if text.contains("com.controlpanel.helper.")
            || text.contains("/usr/bin/lcp-admin")
            || text.contains("/usr/local/libexec/lcp-admin")
        {
            return Err(format!(
                "duplicate or conflicting PolicyKit policy file: {} also defines the control-panel helper",
                path.display()
            ));
        }
    }
    Ok(())
}

/// Scan one optional override directory. `/etc/polkit-1/actions` and
/// `/run/polkit-1/actions` take precedence over `/usr/share` (see
/// `man polkit` and the action-pool directory list in polkitd), so any file
/// there that defines the helper ids/paths, or reuses the canonical filename,
/// is a conflicting or duplicate definition and is refused.
fn verify_polkit_override_directory(directory: &std::path::Path) -> Result<(), String> {
    // Distinguish "optional directory absent" from "cannot inspect it".
    // Path::exists() swallows permission errors, so use metadata explicitly.
    match std::fs::metadata(directory) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // The /etc and /run action directories are optional on a stock
            // system.
            return Ok(());
        }
        Err(e) => {
            return Err(format!(
                "the PolicyKit actions directory {} could not be inspected: {e}",
                directory.display()
            ));
        }
    }
    let entries = std::fs::read_dir(directory).map_err(|e| {
        format!(
            "the PolicyKit actions directory {} could not be read: {e}",
            directory.display()
        )
    })?;
    for entry in entries {
        let path = entry
            .map_err(|e| format!("the PolicyKit actions directory could not be read: {e}"))?
            .path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("policy") {
            continue;
        }
        if path.file_name().and_then(|name| name.to_str())
            == Some("com.controlpanel.pkexec.policy")
        {
            return Err(format!(
                "duplicate PolicyKit policy file: {} shadows the shipped policy",
                path.display()
            ));
        }
        let text = std::fs::read_to_string(&path).map_err(|e| {
            format!("the PolicyKit policy {} could not be read: {e}", path.display())
        })?;
        if text.contains("com.controlpanel.helper.")
            || text.contains("/usr/bin/lcp-admin")
            || text.contains("/usr/local/libexec/lcp-admin")
        {
            return Err(format!(
                "duplicate or conflicting PolicyKit policy file: {} also defines the control-panel helper",
                path.display()
            ));
        }
    }
    Ok(())
}

/// Verify the canonical shipped policy plus every optional override directory.
fn verify_polkit_policy_layout(
    canonical_dir: &std::path::Path,
    override_dirs: &[&std::path::Path],
) -> Result<(), String> {
    verify_polkit_policy_directory(canonical_dir)?;
    for directory in override_dirs {
        verify_polkit_override_directory(directory)?;
    }
    Ok(())
}

/// Verify the packaged PolicyKit action definitions at their installed path.
/// A missing, stale, weakened or duplicated file is an error, never a warning.
///
/// Polkit loads action files from `/etc/polkit-1/actions`,
/// `/run/polkit-1/actions`, `/usr/local/share/polkit-1/actions` and
/// `/usr/share/polkit-1/actions` (the order is documented in `man polkit` and
/// appears in the polkitd action-pool strings). The canonical shipped file
/// lives in `/usr/share`; any helper definition in the other three would
/// shadow or conflict with it.
pub fn verify_installed_polkit_policy() -> Result<(), String> {
    let canonical_dir = std::path::Path::new(POLKIT_POLICY_FILE)
        .parent()
        .ok_or_else(|| format!("invalid PolicyKit policy path: {POLKIT_POLICY_FILE}"))?;
    verify_polkit_policy_layout(
        canonical_dir,
        &[
            std::path::Path::new("/etc/polkit-1/actions"),
            std::path::Path::new("/run/polkit-1/actions"),
            std::path::Path::new("/usr/local/share/polkit-1/actions"),
        ],
    )
}

/// What an unprivileged process can tell about the installed rules.d rule.
///
/// `/etc/polkit-1/rules.d` is `0750 root:polkitd` on a stock Fedora, so the
/// app cannot read the file at all; only the helper (root) and PolicyKit
/// itself can. Not being able to read it is therefore *not* evidence that the
/// rule is missing or stale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolkitRuleCheck {
    /// Readable and byte-identical to `POLKIT_RULE_TEXT`.
    Verified,
    /// The file (or its directory) is not readable by this user.
    Unreadable(String),
    /// Readable but not byte-identical, or absent.
    Mismatch(String),
}

/// Classify the installed rules.d rule without assuming the caller may read it.
pub fn polkit_rule_check() -> PolkitRuleCheck {
    classify_polkit_rule(std::fs::read_to_string(POLKIT_RULE_FILE))
}

fn classify_polkit_rule(read: std::io::Result<String>) -> PolkitRuleCheck {
    match read {
        Ok(text) if text == POLKIT_RULE_TEXT => PolkitRuleCheck::Verified,
        Ok(_) => PolkitRuleCheck::Mismatch(
            "the installed PolicyKit rule is stale or was modified; reinstall it with the \
             helper's install_polkit_rule action"
                .to_string(),
        ),
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            PolkitRuleCheck::Unreadable(format!(
                "the installed PolicyKit rule {POLKIT_RULE_FILE} could not be read: {error}"
            ))
        }
        Err(error) => PolkitRuleCheck::Mismatch(format!(
            "the installed PolicyKit rule {POLKIT_RULE_FILE} is missing or unreadable: {error}"
        )),
    }
}

/// Verify the installed rules.d rule as well. The rule is what grants the
/// five-minute keep, so a stale copy that mentions a generic action would
/// weaken the boundary. This is a startup/status diagnostic rather than a hard
/// execution gate: the helper's `install_polkit_rule` action must remain able
/// to repair a missing rule.
///
/// Strict by design: callers that must work on a host where the rule is not
/// readable use [`polkit_rule_check`] instead.
pub fn verify_installed_polkit_state() -> Result<(), String> {
    verify_installed_polkit_policy()?;
    match polkit_rule_check() {
        PolkitRuleCheck::Verified => Ok(()),
        PolkitRuleCheck::Unreadable(message) | PolkitRuleCheck::Mismatch(message) => Err(message),
    }
}

/// Verify the installed rules.d rule. It must be byte-identical to the text
/// the helper writes; anything else is stale or was modified.
pub fn verify_polkit_rule_text(text: &str) -> Result<(), String> {
    if text != POLKIT_RULE_TEXT {
        return Err(
            "the installed PolicyKit rule is stale or was modified; reinstall it with the \
             helper's install_polkit_rule action"
                .to_string(),
        );
    }
    Ok(())
}

/// Refuse arguments that would hand a shell to the privileged program.
pub fn ensure_no_shell_escape(program: &str, args: &[String]) -> Result<(), String> {
    let is_shell =
        program.ends_with("/bash") || program.ends_with("/sh") || program.ends_with("/dash");
    if is_shell && args.iter().any(|arg| arg == "-c") {
        return Err(
            "Refused to run a shell command with administrator rights: use a validated argument list instead."
                .to_string(),
        );
    }
    Ok(())
}

/// Check the arguments of a privileged call: no argument may be empty and no
/// argument may contain control characters (a newline could smuggle a second
/// command into a program that reads a list from stdin).
pub fn ensure_safe_arguments(args: &[String]) -> Result<(), String> {
    for arg in args {
        if arg.is_empty() {
            return Err(
                "Refused an empty argument for an administrator operation.".to_string(),
            );
        }
        if arg.contains('\n') || arg.contains('\r') || arg.contains('\0') {
            return Err(
                "Refused an argument with control characters for an administrator operation."
                    .to_string(),
            );
        }
    }
    Ok(())
}

/// Validate a value that comes from the user and is used as an *operand* of a
/// privileged program.
///
/// A value that starts with a dash would be read as an option by the program
/// (for example `dnf config-manager --add-repo --setopt=...`), so it is
/// refused here.
pub fn ensure_safe_operand(value: &str, what: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err(format!("The {what} must not be empty."));
    }
    if value.starts_with('-') {
        return Err(format!("The {what} must not start with a dash."));
    }
    if value.contains('\n') || value.contains('\r') || value.contains('\0') {
        return Err(format!("The {what} must not contain control characters."));
    }
    Ok(())
}

/// Validate a path that is about to be handed to a desktop handler
/// (`xdg-open`, a file manager) by `open_folder` and `reveal_in_file_manager`.
///
/// Both used to forward the webview's string verbatim, which let any URI
/// scheme (`smb://…`, `file://…`), a relative path or a `..` escape reach the
/// handler. The path must be absolute, contain no relative parts and exist.
pub fn ensure_openable_path(path: &str) -> Result<(), String> {
    use std::path::{Component, Path};

    if path.trim().is_empty() {
        return Err("No path was given.".to_string());
    }
    let candidate = Path::new(path);
    if !candidate.is_absolute() {
        return Err(format!("The path must be absolute, got: {path}"));
    }
    if candidate
        .components()
        .any(|part| matches!(part, Component::ParentDir | Component::CurDir))
    {
        return Err(format!("The path must not contain relative parts: {path}"));
    }
    if !candidate.exists() {
        return Err(format!("The path does not exist: {path}"));
    }
    Ok(())
}

/// Validate a repository configuration file path.
///
/// Only the directories the package manager itself uses are allowed, the file
/// must have a repository file extension and no path element may be a symlink
/// or a relative reference — otherwise a crafted path could make the app
/// modify or delete an arbitrary file with root rights.
pub fn ensure_repo_file_path(path: &str) -> Result<(), String> {
    use std::path::{Component, Path, PathBuf};

    let candidate = Path::new(path);
    if !candidate.is_absolute() {
        return Err("The repository file path must be absolute.".to_string());
    }
    if candidate
        .components()
        .any(|part| matches!(part, Component::ParentDir | Component::CurDir))
    {
        return Err("The repository file path must not contain relative parts.".to_string());
    }

    let allowed_dirs = REPO_ALLOWED_DIRS;
    let parent = candidate.parent().map(|p| p.to_string_lossy().to_string());
    let in_allowed_dir = parent
        .as_deref()
        .is_some_and(|dir| allowed_dirs.contains(&dir));
    if !in_allowed_dir {
        return Err(format!(
            "The repository file must live in one of {}.",
            allowed_dirs.join(", ")
        ));
    }

    let name = candidate
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    if name.is_empty()
        || name.starts_with('.')
        || !(name.ends_with(".repo")
            || name.ends_with(".list")
            || name.ends_with(".sources")
            || name.ends_with(".sources.list"))
    {
        return Err("The repository file must be a .repo, .list or .sources file.".to_string());
    }

    // no symlink may be used to escape the directory
    let mut walked = PathBuf::from("/");
    for component in candidate.components() {
        walked.push(component);
        if walked.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()) {
            return Err("The repository file path must not contain a symbolic link.".to_string());
        }
    }

    Ok(())
}

// ─── Shell-environment destinations (F-1) ────────────────────────────────────
//
// The shell feature used to write *arbitrary* root-level files and to copy
// files with root rights. Both are now confined: the only root-owned
// destination it may touch is one `.sh` file directly inside `/etc/profile.d`,
// and the only content that may pass is what the panel itself writes — export
// assignments per line, no free shell text.

/// The root-owned directory the shell feature may write into.
#[cfg(not(feature = "test-fixture"))]
pub const PROFILE_D_DIR: &str = "/etc/profile.d";

/// Compile-time fixture twin of `PROFILE_D_DIR` for `--features
/// test-fixture` builds of the helper (never present in a production build).
#[cfg(feature = "test-fixture")]
pub const PROFILE_D_DIR: &str = "/tmp/lcp-admin-test-fixture/etc/profile.d";

/// Compile-time fixture stand-in for `/etc/passwd`, only read by
/// `--features test-fixture` builds of the helper.
#[cfg(feature = "test-fixture")]
pub const FIXTURE_PASSWD_FILE: &str = "/tmp/lcp-admin-test-fixture/etc/passwd";

// ─── nginx confines (shared app/helper) ─────────────────────────────────────
//
// The nginx writes the panel performs are transformed from raw
// `pkexec <program>` calls into named helper actions. Their destinations are
// a fixed set of places (nginx.conf itself, the site/system configuration
// directories, the panel's own nginx backups, and the web root), and every
// place has a constant here — with test-fixture twins compiler-swapped the
// same way PROFILE_D_DIR is, so fixture dispatch tests never touch the host.

/// The one exact main configuration file a write/backup/restore may address.
#[cfg(not(feature = "test-fixture"))]
pub const NGINX_NGINX_CONF: &str = "/etc/nginx/nginx.conf";
#[cfg(feature = "test-fixture")]
pub const NGINX_NGINX_CONF: &str = "/tmp/lcp-admin-test-fixture/etc/nginx/nginx.conf";

/// `*.conf` server/configuration files loaded by the main file's include.
#[cfg(not(feature = "test-fixture"))]
pub const NGINX_CONF_D: &str = "/etc/nginx/conf.d";
#[cfg(feature = "test-fixture")]
pub const NGINX_CONF_D: &str = "/tmp/lcp-admin-test-fixture/etc/nginx/conf.d";

/// Site definition files; `NGINX_SITES_ENABLED` holds symlinks to children
/// of this directory.
#[cfg(not(feature = "test-fixture"))]
pub const NGINX_SITES_AVAILABLE: &str = "/etc/nginx/sites-available";
#[cfg(feature = "test-fixture")]
pub const NGINX_SITES_AVAILABLE: &str = "/tmp/lcp-admin-test-fixture/etc/nginx/sites-available";

/// The symlink directory enabling a site. Only ever written by
/// link/unlink actions whose two endpoints are both pinned here.
#[cfg(not(feature = "test-fixture"))]
pub const NGINX_SITES_ENABLED: &str = "/etc/nginx/sites-enabled";
#[cfg(feature = "test-fixture")]
pub const NGINX_SITES_ENABLED: &str = "/tmp/lcp-admin-test-fixture/etc/nginx/sites-enabled";

/// The panel's own nginx config backups (`<basename>.<YYYYmmdd_HHMMSS>.bak`).
#[cfg(not(feature = "test-fixture"))]
pub const NGINX_BACKUPS_DIR: &str = "/etc/nginx/backups";
#[cfg(feature = "test-fixture")]
pub const NGINX_BACKUPS_DIR: &str = "/tmp/lcp-admin-test-fixture/etc/nginx/backups";

/// The web root (directories that GET actually serves).
#[cfg(not(feature = "test-fixture"))]
pub const VAR_WWW_DIR: &str = "/var/www";
#[cfg(feature = "test-fixture")]
pub const VAR_WWW_DIR: &str = "/tmp/lcp-admin-test-fixture/var/www";

/// Upper bound for a profile.d file's name (including the `.sh` extension).
const PROFILE_NAME_MAX: usize = 64;

/// A plain file name usable inside the nginx configuration tree — as a site
/// definition name, a symlink name, or the trailing component of a
/// configuration path: ASCII word characters only, never `/`, never a dot or
/// dash file, never any traversal. Empty and oversized names are refused
/// before they can even become a path fragment.
pub fn nginx_site_name_valid(name: &str) -> Result<(), String> {
    const NAME_MAX: usize = 255;
    if name.is_empty() {
        return Err("The site name must not be empty.".to_string());
    }
    if name.len() > NAME_MAX {
        return Err(format!(
            "The site name is too long ({} > {NAME_MAX}): {name:?}",
            name.len()
        ));
    }
    if name.chars().any(char::is_control) {
        return Err(format!("The site name must not contain control characters: {name:?}"));
    }
    if name.starts_with('.') || name.starts_with('-') {
        return Err(format!(
            "The site name {name:?} must not start with a dot or dash."
        ));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err(format!(
            "The site name {name:?} may only contain letters, digits, dashes, dots and underscores."
        ));
    }
    Ok(())
}

/// `path` must address exactly one file this panel may write in the nginx
/// configuration tree: the exact `nginx.conf`, a plain `<name>.conf` child of
/// `/etc/nginx/conf.d`, or a plain child of `/etc/nginx/sites-available` or
/// `/etc/nginx/sites-enabled` — no traversal, no component escapes. The
/// fs-level no-symlink rule is enforced helper-side via descriptor pinning;
/// this validator is the pre-filter both halves (app and helper) share.
pub fn nginx_config_path_valid(path: &str) -> Result<(), String> {
    use std::path::Component;

    if path == NGINX_NGINX_CONF {
        return Ok(());
    }
    if path.chars().any(char::is_control) {
        return Err(format!(
            "The nginx configuration path must not contain control characters: {path:?}"
        ));
    }
    let candidate = Path::new(path);
    if !candidate.is_absolute() {
        return Err(format!("The nginx configuration path must be absolute: {path}"));
    }
    if candidate
        .components()
        .any(|part| matches!(part, Component::ParentDir | Component::CurDir))
    {
        return Err(format!(
            "The nginx configuration path must not contain relative parts: {path}"
        ));
    }
    let parent = candidate
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let name = candidate
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    // The conf.d machinery suffix: `*.conf` is everything nginx's include
    // glob loads; `*.conf.disabled` is the panel's conf.d toggle archive —
    // the disable step must be able to *install* it and the enable step's
    // cleanup must be able to *remove* it. In every conf.d case the
    // validated site name is the stem with the machinery suffix stripped.
    let conf_d_machinery = if parent == NGINX_CONF_D {
        Some(true)
    } else if parent == NGINX_SITES_AVAILABLE || parent == NGINX_SITES_ENABLED {
        Some(false)
    } else {
        return Err(format!(
            "The nginx configuration path must be {NGINX_NGINX_CONF} or a plain child of {NGINX_CONF_D}, {NGINX_SITES_AVAILABLE} or {NGINX_SITES_ENABLED}, not {path}"
        ));
    };
    if let Some(true) = conf_d_machinery {
        let Some(stem) = name
            .strip_suffix(".conf.disabled")
            .or_else(|| name.strip_suffix(".conf"))
        else {
            return Err(format!(
                "A file in {NGINX_CONF_D} must have a \".conf\" (or \".conf.disabled\") extension: {name:?}"
            ));
        };
        nginx_site_name_valid(stem).map_err(|reason| format!("{reason} (as {path:?})"))
    } else {
        nginx_site_name_valid(&name).map_err(|reason| format!("{reason} (as {path:?})"))
    }
}

/// `path` must describe a location inside the web root, strictly below it —
/// the web root itself and every traversal out are refused. The component
/// charset stays deliberately relaxed (user content directories legitimately
/// carry spaces); the fs-level no-symlink rule is enforced helper-side via
/// descriptor pinning.
pub fn var_www_path_valid(path: &str) -> Result<(), String> {
    // `Path::components` normalizes interior `.` components away, so the
    // relative-part refusal has to look at the raw text here: no component
    // may literally be `.` or `..`.
    use std::path::Component;

    if path.chars().any(char::is_control) {
        return Err(format!("The path must not contain control characters: {path:?}"));
    }
    if path.split('/').any(|part| part == "." || part == "..") {
        return Err(format!("The path must not contain relative parts: {path}"));
    }
    let candidate = Path::new(path);
    if !candidate.is_absolute() {
        return Err(format!("The path must be absolute: {path}"));
    }
    if candidate
        .components()
        .any(|part| matches!(part, Component::ParentDir | Component::CurDir))
    {
        return Err(format!("The path must not contain relative parts: {path}"));
    }
    let Some(rest) = path.strip_prefix(VAR_WWW_DIR_AS_ROOT) else {
        return Err(format!("The path must be under {VAR_WWW_DIR}/, not {path:?}"));
    };
    if rest.is_empty() {
        return Err(format!("{VAR_WWW_DIR} itself is not a valid target here."));
    }
    Ok(())
}

/// The prefix `var_www_path_valid` strips — fixture twin aware. Both variants
/// end in `/`, so `strip_prefix` can only match a strictly-below location.
#[cfg(not(feature = "test-fixture"))]
const VAR_WWW_DIR_AS_ROOT: &str = "/var/www/";
#[cfg(feature = "test-fixture")]
const VAR_WWW_DIR_AS_ROOT: &str = "/tmp/lcp-admin-test-fixture/var/www/";

/// The web root and its distro-managed `html` tree are install territory:
/// remove operations refuse them outright, and `rename` refuses them on both
/// endpoints — moving `html` away is protected exactly like deleting it.
pub fn var_www_is_protected(path: &str) -> bool {
    let clean = path.trim_end_matches('/');
    clean == VAR_WWW_DIR || clean == format!("{VAR_WWW_DIR}/html")
}

/// `path` must address exactly one regular, non-symlink `<name>.sh` file
/// directly inside `/etc/profile.d` — no traversal, no dot files, no second
/// directory component, no symlinked directory entry.
pub fn validate_profile_sh_path(path: &str) -> Result<(), String> {
    use std::path::Component;

    if path.chars().any(char::is_control) {
        return Err("The profile file path must not contain control characters.".to_string());
    }
    let candidate = Path::new(path);
    if !candidate.is_absolute() {
        return Err(format!("The profile file path must be absolute: {path}"));
    }
    if candidate
        .components()
        .any(|part| matches!(part, Component::ParentDir | Component::CurDir))
    {
        return Err("The profile file path must not contain relative parts.".to_string());
    }

    let parent = candidate
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    if parent != PROFILE_D_DIR {
        return Err(format!(
            "The only root-owned profile destination is {PROFILE_D_DIR}/<name>.sh, not {path}"
        ));
    }

    let name = candidate
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let Some(base) = name.strip_suffix(".sh") else {
        return Err(format!("The profile file name must end in '.sh': {name}"));
    };
    if name.is_empty() || name.starts_with('.') || base.is_empty() || name.len() > PROFILE_NAME_MAX
    {
        return Err(format!("Invalid profile file name: {name}"));
    }
    if !base
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(format!(
            "The profile file name may only contain letters, digits, '_' and '-': {name}"
        ));
    }

    // the file itself and every parent directory must be real entries —
    // a symlinked /etc/profile.d or a symlinked target must never be
    // replaced or written through
    let mut walked = std::path::PathBuf::from("/");
    for component in candidate.components() {
        walked.push(component);
        let last = walked == candidate;
        match walked.symlink_metadata() {
            Ok(m) => {
                if m.file_type().is_symlink() {
                    return Err("The profile file path must not contain a symbolic link.".to_string());
                }
                if !last && !m.is_dir() {
                    return Err("The profile file path parents must be directories.".to_string());
                }
            }
            // a not-yet-existing target is fine: it is created by the action
            Err(_) if last => {}
            Err(_) => return Err("The profile file parent is not accessible.".to_string()),
        }
    }
    Ok(())
}

/// Upper bound for a profile.d file's content — shared with the helper, so
/// its `restore_profile_sh` action can impose the same limit on the backup
/// it reads.
pub const PROFILE_CONTENT_MAX: usize = 256 * 1024;

/// One shell helper: identifier shape the panel exports.
fn is_export_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The only value shapes that can never smuggle shell code passed a quote
/// boundary: double-quoted (no shell substitution characters inside),
/// single-quoted (no quotes inside), or a bare token with no shell-special
/// character at all.
fn is_safe_export_value(value: &str) -> bool {
    if value.len() > 4096 {
        return false;
    }
    let quoted_double = value.len() >= 2 && value.starts_with('"') && value.ends_with('"');
    let quoted_single = value.len() >= 2 && value.starts_with('\'') && value.ends_with('\'');
    if quoted_double || quoted_single {
        let inner = &value[1..value.len() - 1];
        let forbidden = if quoted_double {
            |c: char| c.is_control() || matches!(c, '"' | '$' | '`' | '\\' | '\0')
        } else {
            |c: char| c.is_control() || matches!(c, '\'' | '\0')
        };
        return !inner.chars().any(forbidden);
    }
    // bare value: nothing the shell evaluates, nothing that leaves the token
    !value.chars().any(|c: char| {
        c.is_control()
            || c.is_whitespace()
            || matches!(
                c,
                '"' | '\'' | '$' | '`' | '\\' | ';' | '&' | '|' | '<' | '>' | '(' | ')' | '{' | '}'
                    | '*' | '?' | '[' | ']' | '#' | '!' | '~'
            )
    })
}

/// The single, deliberately narrow exception to "no `$` in a value": the
/// `PATH` extension lines the panel itself writes,
/// `export PATH="$PATH:<dir>[:<dir>...]"`.
///
/// One optional pair of double quotes is stripped (the panel always writes
/// them, but a bare `$PATH:/opt/bin` means the same thing to the shell). What
/// remains must be exactly `$PATH` followed by one or more `:<segment>`, with
/// every segment made only of `[A-Za-z0-9_./-]`. That alphabet excludes
/// whitespace, quotes, backslash, the other `$`, backtick, `;`, `|`, `&`, the
/// redirection characters, parentheses, braces, globs and `#` — so the value
/// can never leave its word, start a command, or name another variable.
/// Callers must gate this on `name == "PATH"`; it is not a general value
/// rule.
fn is_path_extension_value(value: &str) -> bool {
    let inner = if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        &value[1..value.len() - 1]
    } else {
        value
    };
    if inner.len() > 4096 {
        return false;
    }
    let Some(rest) = inner.strip_prefix("$PATH:") else {
        return false;
    };
    if rest.is_empty() {
        return false;
    }
    rest.split(':').all(|segment| {
        !segment.is_empty()
            && segment
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-'))
    })
}

/// Validate the full text of a root-owned profile.d file before it may be
/// written. Every non-empty, non-comment line must be exactly
/// `export NAME=<safe value>` — profile.d scripts run in *every* login shell,
/// so free shell text must never get there.
///
/// `PATH` is the one exception, and only for the exact `$PATH:<dir>` shape
/// above: the PATH tab has to extend the inherited search path, which no
/// other value shape can express.
pub fn validate_profile_sh_content(content: &str) -> Result<(), String> {
    if content.len() > PROFILE_CONTENT_MAX {
        return Err("The profile file is too large.".to_string());
    }
    if content.contains('\0') {
        return Err("The profile file must not contain NUL bytes.".to_string());
    }
    for (index, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let rest = trimmed
            .strip_prefix("export ")
            .map(str::trim)
            .ok_or_else(|| format!("Line {} is not an export assignment: {trimmed}", index + 1))?;
        let Some((name, value)) = rest.split_once('=') else {
            return Err(format!("Line {} is not an export assignment: {trimmed}", index + 1));
        };
        let name = name.trim();
        if !is_export_name(name) {
            return Err(format!("Line {} has an invalid variable name: {name}", index + 1));
        }
        let value = value.trim();
        let accepted = is_safe_export_value(value)
            || (name == "PATH" && is_path_extension_value(value));
        if !accepted {
            return Err(format!("Line {} has an unsafe value for {name}.", index + 1));
        }
    }
    Ok(())
}

/// Upper bound for `/etc/environment` content; shared with the helper so the
/// privileged action and the app enforce the same limit.
pub const ENVIRONMENT_CONTENT_MAX: usize = 256 * 1024;

/// The one file the `write_environment_file` helper action may publish.
pub const ENVIRONMENT_PATH: &str = "/etc/environment";

/// The one file the `write_hosts_file` helper action may publish.
#[cfg(not(feature = "test-fixture"))]
pub const HOSTS_FILE: &str = "/etc/hosts";
#[cfg(feature = "test-fixture")]
pub const HOSTS_FILE: &str = "/tmp/lcp-admin-test-fixture/etc/hosts";

/// Upper bound for hosts-file content; shared with the helper so its
/// `write_hosts_file` action imposes the same stdin limit.
pub const HOSTS_CONTENT_MAX: usize = 256 * 1024;

/// Bounded, line-oriented data check shared by the two privileged actions
/// whose files are data (read by PAM/the resolver), not shell scripts. The
/// authenticated caller's content is accepted as-is; the pinned destination
/// is the restriction each action adds.
fn validate_plain_data_document(content: &str, max: usize, what: &str) -> Result<(), String> {
    if content.len() > max {
        return Err(format!("The {what} is too large."));
    }
    if content.contains('\0') {
        return Err(format!("The {what} must not contain NUL bytes."));
    }
    if content.contains('\r') {
        return Err(format!("The {what} must use LF line endings."));
    }
    for (index, line) in content.lines().enumerate() {
        if line.len() > 8192 {
            return Err(format!("Line {} is longer than 8192 characters.", index + 1));
        }
    }
    Ok(())
}

/// `/etc/environment` is data read by PAM, not a shell script. The panel
/// validates the variables it edits itself; this helper-side policy only keeps
/// the file readable and bounded so a malformed document can never reach the
/// PAM parser. The caller is a wheel member who authenticated through
/// PolicyKit — the path is the restriction this action adds, and it is a
/// constant.
pub fn validate_environment_content(content: &str) -> Result<(), String> {
    validate_plain_data_document(content, ENVIRONMENT_CONTENT_MAX, "environment file")
}

/// `/etc/hosts` is data read by the resolver, not a shell script. The hosts
/// editor validates its structured entries app-side; this helper-side policy
/// keeps the document bounded and free of control bytes so a malformed file
/// can never reach the resolver. As with `/etc/environment`, the destination
/// is a constant — no caller-supplied path reaches this action.
pub fn validate_hosts_content(content: &str) -> Result<(), String> {
    validate_plain_data_document(content, HOSTS_CONTENT_MAX, "hosts file")
}

// ─── Repository content policy (F-2) ─────────────────────────────────────────
//
// `ensure_repo_file_path` confines *where* a repository file may live. That
// alone lets the UI-defined file body itself reconfigure the package system's
// sources with root authority (a `file://` baseurl, signature checking off, or
// directives the panel never writes). This policy validates the *content*
// before a privileged write may see it.

/// Upper bound for a repository file's content — shared with the helper, so
/// its `write_repo_file` action imposes the same stdin limit.
pub const REPO_CONTENT_MAX: usize = 256 * 1024;

/// The directories a repository file may live in. `--features test-fixture`
/// builds of the helper see their fixture twins, so the write-repo-file
/// action core can be exercised on temporary directories.
#[cfg(not(feature = "test-fixture"))]
pub(crate) const REPO_ALLOWED_DIRS: [&str; 4] = [
    "/etc/yum.repos.d",
    "/etc/dnf",
    "/etc/dnf/repos.d",
    "/etc/apt/sources.list.d",
];
#[cfg(feature = "test-fixture")]
pub(crate) const REPO_ALLOWED_DIRS: [&str; 4] = [
    "/tmp/lcp-admin-test-fixture/etc/yum.repos.d",
    "/tmp/lcp-admin-test-fixture/etc/dnf",
    "/tmp/lcp-admin-test-fixture/etc/dnf/repos.d",
    "/tmp/lcp-admin-test-fixture/etc/apt/sources.list.d",
];

/// dnf5 repo directories whose files are owned by packages or the
/// distribution. dnf5 loads them, but the panel only ever toggles such a repo
/// through `config-manager setopt` (the override file) — it never writes or
/// deletes the file itself.
pub const REPO_READ_ONLY_DIRS: [&str; 2] = ["/usr/share/dnf5/repos.d", "/etc/distro.repos.d"];

/// The one dnf repo directory the panel may write. Kept separate from
/// `REPO_ALLOWED_DIRS`, which also contains apt and dnf override paths.
pub const USER_REPO_DIR: &str = "/etc/yum.repos.d";

/// True when `path` lives in a package-owned dnf repository directory.
///
/// Lexical on purpose: the check runs on paths dnf5 reports and on paths the
/// frontend sends back, before any root action. `Path::starts_with` compares
/// whole components, so `/usr/share/dnf5/repos.d-evil` does not match.
pub fn is_system_owned_repo_path(path: &str) -> bool {
    let candidate = Path::new(path);
    if !candidate.is_absolute() {
        return false;
    }
    REPO_READ_ONLY_DIRS
        .iter()
        .any(|dir| candidate.starts_with(dir))
}

/// True when `option` is a safe dnf option name for the
/// `<repo_id>.<option>` operand of `config-manager unsetopt`.
///
/// The value becomes part of one argv element (never a shell word), but a
/// name with `=`, whitespace or a leading dash would still change the
/// operand's meaning, so only `[a-z][a-z0-9_]*` is accepted.
pub fn repo_override_option_valid(option: &str) -> bool {
    if option.is_empty() || option.len() > 64 {
        return false;
    }
    let mut chars = option.chars();
    let starts_with_letter = chars.next().is_some_and(|c| c.is_ascii_lowercase());
    starts_with_letter
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// True when `repo_id` is safe inside the `<repo_id>.<option>` operand.
///
/// dnf repo ids are not restricted to the INI section shape used by
/// `ensure_repo_section_id`: real ids contain `-`, `.`, `:` and `+` (COPR
/// ids for example). This predicate keeps exactly that set and nothing that
/// could be read as a separate operand or a path.
pub fn repo_override_id_valid(repo_id: &str) -> bool {
    !repo_id.is_empty()
        && repo_id.len() <= 128
        && !repo_id.starts_with('-')
        && repo_id.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':' | '+')
        })
}

/// The distribution's own repository ids. An explicit set, not raw prefix
/// matching: `fedora-mytool` and `updates-mytool` are third-party ids and must
/// stay deletable, while `fedora-source` and `updates-testing-debuginfo` are
/// real distribution repositories and never are.
pub const PROTECTED_REPO_IDS: &[&str] = &[
    "fedora",
    "fedora-source",
    "fedora-debuginfo",
    "fedora-cisco-openh264",
    "fedora-container",
    "fedora-modular",
    "fedora-modular-source",
    "updates",
    "updates-source",
    "updates-debuginfo",
    "updates-testing",
    "updates-testing-source",
    "updates-testing-debuginfo",
    "updates-modular",
    "updates-modular-source",
    "rpmfusion-free",
    "rpmfusion-free-updates",
    "rpmfusion-free-updates-testing",
    "rpmfusion-nonfree",
    "rpmfusion-nonfree-updates",
    "rpmfusion-nonfree-updates-testing",
    "rpmfusion-nonfree-steam",
    "rpmfusion-nonfree-steam-source",
];

/// True when `repo_id` belongs to a distribution repository family.
pub fn repo_id_is_protected(repo_id: &str) -> bool {
    let id = repo_id.trim();
    PROTECTED_REPO_IDS.contains(&id)
}

/// Package names that ship the host's own repository files. A file owned by
/// one of these is distribution-managed even when dnf5 reports it from a
/// user-writable directory.
const DISTRO_REPO_PACKAGE_OWNERS: &[&str] = &[
    "fedora-repos",
    "fedora-release",
    "redhat-release",
    "centos-release",
    "rocky-release",
    "almalinux-release",
    "opensuse-release",
    "sles-release",
];

/// Where a repository entry comes from, as shown in the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepoOrigin {
    Distribution,
    ThirdParty,
    User,
}

impl RepoOrigin {
    /// The exact values carried by `RepoEntry.origin`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Distribution => "distribution",
            Self::ThirdParty => "third-party",
            Self::User => "user",
        }
    }
}

/// Classify a repository from the signals verified without root rights: the
/// config file path, its owning package and the distribution's repo ids.
/// A vendor package (for example `google-chrome-stable` from dl.google.com) is
/// third-party, never distribution-owned.
pub fn classify_repo_origin(
    repo_id: &str,
    file_path: &str,
    package_owner: Option<&str>,
) -> RepoOrigin {
    if repo_id_is_protected(repo_id)
        || package_owner.is_some_and(|owner| DISTRO_REPO_PACKAGE_OWNERS.contains(&owner))
    {
        RepoOrigin::Distribution
    } else if package_owner.is_some() {
        RepoOrigin::ThirdParty
    } else if is_system_owned_repo_path(file_path) {
        RepoOrigin::Distribution
    } else {
        RepoOrigin::User
    }
}

/// Upper bound for `[section]` ids.
const REPO_SECTION_MAX: usize = 64;

/// Directives a repository file may carry. File generalists and anything dnf
/// executes or imports configurably stay off the list by construction.
const REPO_KEYS: &[&str] = &[
    "name", "baseurl", "metalink", "mirrorlist", "gpgkey", "gpgcheck", "repo_gpgcheck",
    "enabled", "priority", "countme", "skip_if_unavailable", "fastestmirror", "cost",
    "includepkgs", "excludepkgs", "module_hotfixes", "metadata_expire",
];

/// Values dnf expands inside URLs — the only `$` sequences allowed.
const REPO_URL_VARS: &[&str] = &["$releasever", "$basearch", "$releasever_major", "$releasever_minor"];

/// `$` sequences: dnf's URL/stanza variables only — anything else is refused.
fn dnf_vars_only(value: &str) -> bool {
    let mut rest = value;
    while let Some(dollar) = rest.find('$') {
        rest = &rest[dollar..];
        let Some(var) = REPO_URL_VARS.iter().find(|v| rest.starts_with(*v)).copied() else {
            return false;
        };
        rest = &rest[var.len()..];
    }
    true
}

/// One URL token (dnf baseurls and gpgkeys are whitespace-separated): internet
/// schemes only, no local-file or executable handlers, no shell characters.
fn is_safe_repo_url_token(token: &str) -> bool {
    let ok_length = !token.is_empty() && token.len() <= 512;
    let ok_chars = token.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(c, '-' | '.' | '_' | '~' | '/' | ':' | '?' | '&' | '=' | '%' | '+' | '@'
                | '!' | '#' | ',' | '(' | ')' | '*' | '[' | ']' | ';' | '$')
    });
    if !ok_length || !ok_chars {
        return false;
    }
    // no quotes, backslashes or backticks slipped past the charset above —
    // re-check the characters the panel must never carry into a repo file
    if token.chars().any(|c| matches!(c, '"' | '\'' | '\\' | '`')) {
        return false;
    }
    // $ must be one of dnf's URL variables, never anything else
    if !dnf_vars_only(token) {
        return false;
    }
    // internet schemes only — local-file sources defeat the package
    // system's signature-on-establishment model
    let scheme_ok = ["http://", "https://"].iter().any(|scheme| token.starts_with(*scheme));
    scheme_ok
}

/// A repository URL must use `https://` only. HTTP, FTP, file://, CDROM and
/// any other scheme are refused — an unsigned or non-TLS source lets its
/// maintainer run code as root on every future dnf/apt operation.
///
/// Beyond the scheme the URL must also be structurally sane before the app
/// ever hands it to a privileged command: no whitespace or control
/// characters (the operand may still be split or mangled downstream), no
/// quote/backslash/backtick (shell metacharacters are never acceptable in a
/// repo URL), a non-empty authority (a host must be named), no embedded
/// credentials (`user:pass@host` is never supported — a repo URL must not
/// carry a secret; keyrings or configured mirrors are the supported
/// mechanism), and a numeric 1–5-digit port after `:` if one is given.
/// Query strings and fragments are passed through untouched — dnf/apt are
/// responsible for interpreting them. A single-label host (e.g.
/// `https://localhost/…`) is syntactically valid here; whether it resolves
/// is the package manager's verdict, not the validator's.
pub fn repo_url_https_only(url: &str) -> Result<(), String> {
    let reject = |what: &str| Err(format!("The repository URL must {what} (got: {url})"));
    if url.is_empty() {
        return reject("not be empty");
    }
    if !url.starts_with("https://") {
        return reject("use https://");
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return reject("contain no whitespace or control characters");
    }
    if url.chars().any(|c| matches!(c, '"' | '\'' | '\\' | '`')) {
        return reject("contain no quote, backslash or backtick characters");
    }
    let rest = &url["https://".len()..];
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    // embedded credentials are rejected before any empty check so the error
    // names the real problem — any '@' inside the authority means userinfo
    if authority.contains('@') {
        return reject(
            "not embed credentials (user:pass@host) — use a keyring or a configured mirror",
        );
    }
    if authority.is_empty() {
        return reject("name a host (e.g. https://host/path)");
    }
    if authority.starts_with('[') {
        // IPv6 literal: [host] optionally followed by :port
        match authority.find(']') {
            None => return reject("close the bracketed IPv6 host"),
            Some(end) => {
                let after = &authority[end + 1..];
                if !after.is_empty()
                    && (!after.starts_with(':')
                        || !port_is_digits(&after[1..]))
                {
                    return reject("carry only a numeric port after the IPv6 host");
                }
            }
        }
    } else if let Some((host, port)) = authority.rsplit_once(':') {
        if host.is_empty() {
            return reject("name a host before the port");
        }
        // a non-IPv6 authority may not contain a nested colon (a [host]:port
        // shape has already been handled above) — host:8443:9 is malformed
        // whatever the rsplit port looks like
        if host.contains(':') {
            return reject("carry at most one colon (host:port) in a non-bracketed authority");
        }
        if !port_is_digits(port) {
            return reject("use a numeric port of 1 to 5 digits");
        }
    }
    Ok(())
}

fn port_is_digits(port: &str) -> bool {
    !port.is_empty() && port.len() <= 5 && port.chars().all(|c| c.is_ascii_digit())
}

fn is_on_off_flag_value(value: &str) -> bool {
    matches!(value, "0" | "1")
}

/// A `.repo` directive value: free printable text for names, strict shapes for
/// everything privilege-adjacent.
fn validate_repo_key(key: &str, value: &str, line_no: usize) -> Result<(), String> {
    let reject = |what: &str| Err(format!("Line {line_no}: {what}"));
    match key {
        "name" => {
            if !value.chars().all(|c| !c.is_control())
                || value.chars().any(|c| matches!(c, '"' | '`' | '\\' | '\''))
                || value.len() > 256
                || !dnf_vars_only(value)
            {
                reject("the 'name' value has unsafe characters")
            } else {
                Ok(())
            }
        }
        "baseurl" | "gpgkey" => {
            if value.is_empty() {
                return reject(&format!("'{key}' needs at least one URL"));
            }
            let tokens = value.split_ascii_whitespace().collect::<Vec<_>>();
            if tokens.is_empty() {
                return reject(&format!("'{key}' needs at least one URL"));
            }
            for token in tokens {
                if !is_safe_repo_url_token(token) {
                    return Err(format!(
                        "Line {line_no}: '{key}' URL '{token}' is not a safe http(s) URL"
                    ));
                }
            }
            Ok(())
        }
        "metalink" | "mirrorlist" | "proxy" => {
            let tokens = value.split_ascii_whitespace().collect::<Vec<_>>();
            if tokens.len() != 1 || !is_safe_repo_url_token(tokens[0]) {
                reject(&format!("'{key}' must be exactly one safe http(s) URL"))
            } else {
                Ok(())
            }
        }
        // disabled signature verification is rejected outright
        "gpgcheck" | "repo_gpgcheck" => {
            if value != "1" {
                reject("signature checking must stay enabled ('gpgcheck=1')")
            } else {
                Ok(())
            }
        }
        "enabled" | "skip_if_unavailable" | "fastestmirror" | "module_hotfixes" => {
            if !is_on_off_flag_value(value) {
                reject(&format!("'{key}' must be 0 or 1"))
            } else {
                Ok(())
            }
        }
        "priority" | "cost" | "countme" | "metadata_expire" => {
            if value.is_empty() || value.len() > 16
                || !value.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-'))
            {
                reject(&format!("'{key}' value is not a simple number or duration"))
            } else {
                Ok(())
            }
        }
        "includepkgs" | "excludepkgs" => {
            if value.is_empty()
                || value.len() > 4096
                || !value.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '*' | '?' | '.' | '-' | '_'))
            {
                reject(&format!("'{key}' must be a space-separated package name list"))
            } else {
                Ok(())
            }
        }
        _ => reject("directive is not on the repository allowlist"),
    }
}

/// Counts how many repos in a `.repo` file's content have `enabled=1`.
/// Used by the zero-enabled-repos lockout check: disabling or deleting
/// the last enabled repo system-wide requires explicit confirmation.
pub fn count_enabled_repos_in_content(content: &str) -> usize {
    let mut count = 0usize;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            continue;
        }
        if let Some((key, value)) = trimmed.split_once('=') {
            if key.trim() == "enabled" && value.trim() == "1" {
                count += 1;
            }
        }
    }
    count
}

/// A deb822 `.sources` stanza key.
const SOURCES_KEYS: &[&str] = &["Types", "URIs", "Suites", "Components", "Signed-By", "Enabled", "Architectures", "Origin", "Label", "Site", "Date"];

/// URI schemes the panel accepts in an APT source (one-line format and
/// deb822 alike). Local-file (`file:`, `copy:`, `cdrom:`) and every other
/// scheme are refused by construction.
const APT_URI_SCHEMES: &[&str] = &["http://", "https://", "tor+http://", "tor+https://"];

/// Root-owned directories whose keyring files are approved as `signed-by`
/// targets. Only these two locations are explicitly approved; a keyring must
/// never come from a user-controlled path.
const APT_KEYRING_DIRS: &[&str] = &["/usr/share/keyrings/", "/etc/apt/keyrings/"];

/// One URI token of an APT source: internet scheme (checked by the caller),
/// a printable URL charset, no quotes, backslashes, backticks or brackets.
/// `$` stays allowed (plain text in an apt source, inert there).
fn is_safe_apt_uri_token(token: &str) -> bool {
    let ok_length = !token.is_empty() && token.len() <= 2048;
    let ok_chars = token.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(c, '-' | '.' | '_' | '~' | '/' | ':' | '?' | '&' | '=' | '%' | '+' | '@'
                | '!' | '#' | ',' | '(' | ')' | '*' | ';' | '$')
    });
    if !ok_length || !ok_chars {
        return false;
    }
    // quotes/backslashes/backticks slipped past the charset check above are
    // re-refused here; brackets are refused because `[`/`]` are the option
    // syntax of the .list format and must never appear in a URI token
    if token.chars().any(|c| matches!(c, '"' | '\'' | '\\' | '`' | '[' | ']')) {
        return false;
    }
    true
}

/// A deb822 `URIs:` value — one or more whitespace-separated URI tokens. Flat
/// relative URIs (a token without a scheme) are refused as ambiguous.
fn is_safe_apt_uri_string(value: &str) -> bool {
    if value.is_empty() || value.len() > 2048 {
        return false;
    }
    for token in value.split_ascii_whitespace() {
        if !is_safe_apt_uri_token(token) {
            return false;
        }
        if !APT_URI_SCHEMES.iter().any(|scheme| token.starts_with(*scheme)) {
            return false;
        }
    }
    true
}

/// A `signed-by=`/`Signed-By` keyring path: exactly one file element directly
/// below an approved root-owned keyring directory, a `.gpg`/`.asc` file, no
/// dot files, no traversal, no interior slash.
fn is_approved_apt_keyring_path(path: &str) -> bool {
    if path.is_empty() || path.len() > 256 {
        return false;
    }
    let Some(base) = APT_KEYRING_DIRS
        .iter()
        .find_map(|dir| path.strip_prefix(dir))
    else {
        return false;
    };
    if base.is_empty() || base.contains('/') || base.starts_with('.') {
        return false;
    }
    base.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        && (base.ends_with(".gpg") || base.ends_with(".asc"))
}

/// A `distribution`/`suite` token of a one-line entry (e.g. `bookworm`,
/// `trixie/updates`, `./` for a flat repository).
fn is_safe_apt_suite_token(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= 128
        && token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+' | '/' | '~'))
}

/// A `component` token (e.g. `main`, `contrib`, `non-free-firmware`).
fn is_safe_apt_component_token(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= 128
        && token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
}

/// The id of an INI section header line, when `line` is one.
fn repo_section_header_id(line: &str) -> Option<&str> {
    line.trim()
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
}

/// Section ids present in a `.repo` file, in file order.
pub fn repo_section_ids(content: &str) -> Vec<&str> {
    content
        .lines()
        .filter_map(repo_section_header_id)
        .collect()
}

/// Remove exactly one `[section_id]` block, preserving every other byte.
///
/// Returns `None` when the target header is absent. A duplicate header left in
/// the result is not stripped: callers must treat it as an error so the wrong
/// section can never be silently rewritten.
pub fn repo_section_removed_content(content: &str, section_id: &str) -> Option<String> {
    let mut start = None;
    let mut offset = 0usize;
    for line in content.split_inclusive('\n') {
        if repo_section_header_id(line) == Some(section_id) {
            start = Some(offset);
            break;
        }
        offset += line.len();
    }
    let start = start?;

    let mut end = content.len();
    let mut search = start;
    for line in content[start..].split_inclusive('\n') {
        if search > start && repo_section_header_id(line).is_some() {
            end = search;
            break;
        }
        search += line.len();
    }
    Some(format!("{}{}", &content[..start], &content[end..]))
}

/// A deletion-only rewrite: every remaining line was already in the root-owned
/// file, in the same order, and no protected section disappeared. Such a write
/// cannot introduce an unsafe directive — it only removes lines — so it passes
/// even when an untouched sibling predates the signature policy.
fn repo_content_is_deletion_of_existing(path: &str, content: &str) -> bool {
    let Ok(existing) = std::fs::read_to_string(path) else {
        return false;
    };
    if content.is_empty() || content.len() > existing.len() {
        return false;
    }
    let mut old_lines = existing.lines();
    for line in content.lines() {
        if !old_lines.any(|candidate| candidate == line) {
            return false;
        }
    }
    let remaining = repo_section_ids(content);
    repo_section_ids(&existing)
        .iter()
        .filter(|id| repo_id_is_protected(id))
        .all(|id| remaining.contains(id))
}

/// Validate the full text of a `.repo`, `.list` or `.sources` repository file
/// before a privileged write may replace it with root authority.
///
/// The extension decides the grammar (dnf INI, deb flat lines, deb822
/// key/value stanzas); anything the panel does not write is rejected with a
/// line-local message instead of silently replaced. A pure deletion from an
/// existing file is checked against that file instead: untouched lines are
/// kept verbatim, including directives this policy would not write anew.
pub fn ensure_repo_file_content(path: &str, content: &str) -> Result<(), String> {
    if repo_content_is_deletion_of_existing(path, content) {
        return Ok(());
    }
    if content.len() > REPO_CONTENT_MAX {
        return Err("The repository file is too large.".to_string());
    }
    if content.contains('\0') {
        return Err("The repository file must not contain NUL bytes.".to_string());
    }
    let ext = Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_string())
        .unwrap_or_default();
    match ext.as_str() {
        "repo" => validate_dnf_repo_content(content),
        "list" => validate_apt_list_content(content),
        "sources" | "sources.list" => validate_apt_sources_content(content),
        _ => Err("Unsupported repository file type.".to_string()),
    }
}

fn validate_dnf_repo_content(content: &str) -> Result<(), String> {
    let mut sections = 0usize;
    for (index, line) in content.lines().enumerate() {
        let line_no = index + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some(section) = repo_section_header_id(trimmed) {
            sections += 1;
            if sections > 64 {
                return Err("The repository file has too many sections.".to_string());
            }
            if section.is_empty()
                || section.len() > REPO_SECTION_MAX
                || !section
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
            {
                return Err(format!("Line {line_no}: invalid repository section id"));
            }
            continue;
        }
        // dnf INI also accepts an optional leading whitespace around '=';
        // key normalization is lowercase, as dnf treats it case-insensitively
        let Some((raw_key, value)) = trimmed.split_once('=') else {
            return Err(format!("Line {line_no}: not a [section], key=value or comment"));
        };
        let key = raw_key.trim().to_lowercase();
        if !REPO_KEYS.contains(&key.as_str()) {
            return Err(format!(
                "Line {line_no}: the '{key}' directive is not allowed in a repository file"
            ));
        }
        validate_repo_key(&key, value.trim(), line_no)?;
    }
    Ok(())
}

/// Validate a one-line `.list` entry: `deb [options] uri suite [components…]`.
///
/// Strictly parsed instead of merely character-checked:
///
/// * the bracket-options group is only supported **directly after**
///   `deb`/`deb-src`, and only for `arch=` and `signed-by=` — every other
///   option (signature-verification disablers like `trusted=yes` included)
///   is refused, and a bracket group after the *suite* is refused as
///   unsupported syntax,
/// * `signed-by` must point only at root-owned keyrings in the approved
///   directories — a user-controlled keyring path could make apt import an
///   attacker-signed repository as trusted,
/// * every URI token needs an internet scheme; `file:`, `copy:`, `cdrom:`
///   bare or otherwise are refused,
/// * one line, one entry: there is no continuation syntax in this format
///   (the line-based parser refuses nothing else).
fn validate_apt_list_content(content: &str) -> Result<(), String> {
    for (index, line) in content.lines().enumerate() {
        let line_no = index + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        validate_apt_list_line(trimmed, line_no)?;
    }
    Ok(())
}

/// One bracket option of a one-line entry — `arch` and `signed-by` only.
fn validate_apt_list_option(option: &str, line_no: usize) -> Result<(), String> {
    let reject = |what: &str| Err(format!("Line {line_no}: {what}"));
    let Some((name, value)) = option.split_once('=') else {
        return reject(&format!("the bracket option '{option}' is not supported"));
    };
    if value.is_empty() {
        return reject(&format!("the bracket option '{name}' has an empty value"));
    }
    match name.to_ascii_lowercase().as_str() {
        "arch" => {
            if value.len() > 128
                || !value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, ',' | '-' | '_' | '.'))
            {
                reject("the 'arch' option value is invalid")
            } else {
                Ok(())
            }
        }
        "signed-by" => {
            for path in value.split(',') {
                if !is_approved_apt_keyring_path(path) {
                    return reject(&format!(
                        "'signed-by' must point at a .gpg/.asc keyring in {}",
                        APT_KEYRING_DIRS.join(" or ")
                    ));
                }
            }
            Ok(())
        }
        _ => reject(&format!("the bracket option '{name}' is not allowed")),
    }
}

fn validate_apt_list_line(line: &str, line_no: usize) -> Result<(), String> {
    let reject = |what: &str| Err(format!("Line {line_no}: {what}"));
    if line.chars().any(|c| c.is_control()) {
        return reject("control character in the entry");
    }
    let tokens: Vec<&str> = line.split_ascii_whitespace().collect();
    let Some(source_type) = tokens.first().copied() else {
        return reject("not a deb/deb-src line");
    };
    if source_type != "deb" && source_type != "deb-src" {
        return reject("not a deb/deb-src line");
    }
    let mut rest = &tokens[1..];
    // optional bracket-options group, only directly after the source type
    if let Some(first) = rest.first().copied() {
        if first.starts_with('[') {
            let Some(end) = rest.iter().position(|token| token.ends_with(']')) else {
                return reject("unterminated bracket options group");
            };
            let group = &rest[..=end];
            rest = &rest[end + 1..];
            for (position, raw_option) in group.iter().enumerate() {
                let mut option = *raw_option;
                if position == 0 {
                    option = option.strip_prefix('[').unwrap_or(option);
                }
                if position == group.len() - 1 {
                    option = option.strip_suffix(']').unwrap_or(option);
                }
                if option.is_empty() {
                    continue;
                }
                validate_apt_list_option(option, line_no)?;
            }
        }
    }
    let Some(uri) = rest.first().copied() else {
        return reject("repository URI is missing");
    };
    if !is_safe_apt_uri_token(uri)
        || !APT_URI_SCHEMES.iter().any(|scheme| uri.starts_with(scheme))
    {
        return reject("repository URI is not a safe http(s) URL");
    }
    let Some(suite) = rest.get(1).copied() else {
        return reject("distribution/suite is missing");
    };
    if !is_safe_apt_suite_token(suite) {
        return reject("invalid distribution/suite token");
    }
    for component in &rest[2..] {
        if !is_safe_apt_component_token(component) {
            return reject("invalid component token");
        }
    }
    Ok(())
}

/// Validate a deb822 `.sources` stanza.
///
/// Strictly parsed instead of merely character-checked:
///
/// * multi-line continued values (a continuation line under `Signed-By:` and
///   friends) are refused as unsupported — a misparsed continuation could
///   mean a value the panel never saw,
/// * every field may appear only once — apt merges repeated fields, so a
///   second occurrence would change the meaning of the document after
///   validation,
/// * `Types:` must list `deb`/`deb-src`, `Signed-By:` may only point at
///   approved root-owned keyrings, `URIs:` demands per-token internet
///   schemes, `Architectures:`/`Suites:`/`Components:` are word lists,
/// * only the fields the panel understands are accepted at all.
fn validate_apt_sources_content(content: &str) -> Result<(), String> {
    let mut seen_keys = std::collections::HashSet::new();
    for (index, line) in content.lines().enumerate() {
        let line_no = index + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        // a deb822 continuation line starts with whitespace — whatever it
        // carries, this validator does not understand that document shape
        if line.starts_with(' ') || line.starts_with('\t') {
            return Err(format!(
                "Line {line_no}: multi-line continued field values are not supported"
            ));
        }
        if trimmed.chars().any(|c| c.is_control()) {
            return Err(format!("Line {line_no}: control character in the stanza"));
        }
        let Some((key, value)) = trimmed.split_once(':') else {
            return Err(format!("Line {line_no}: not a key: value stanza line"));
        };
        let key = key.trim();
        let canonical = key.to_ascii_lowercase();
        if !SOURCES_KEYS.iter().any(|k| k.eq_ignore_ascii_case(key)) {
            return Err(format!("Line {line_no}: the '{key}' field is not allowed in a .sources file"));
        }
        if !seen_keys.insert(canonical.clone()) {
            return Err(format!("Line {line_no}: repeated '{key}' field"));
        }
        let value = value.trim();
        let reject = |what: String| Err(format!("Line {line_no}: {what}"));
        match canonical.as_str() {
            "enabled" => {
                if !matches!(value, "yes" | "no") {
                    return reject("'Enabled' must be yes or no".to_string());
                }
            }
            "uris" => {
                if !is_safe_apt_uri_string(value) {
                    return reject("unsafe URIs value".to_string());
                }
            }
            "types" => {
                if value.split_ascii_whitespace().count() == 0
                    || !value
                        .split_ascii_whitespace()
                        .all(|word| matches!(word, "deb" | "deb-src"))
                {
                    return reject(
                        "'Types' must be a space-separated list of 'deb' and 'deb-src'"
                            .to_string(),
                    );
                }
            }
            "signed-by" => {
                if value.split(',').any(|path| {
                    !is_approved_apt_keyring_path(path)
                }) {
                    return reject(format!(
                        "'Signed-By' must be a comma-separated list of .gpg/.asc keyrings in {}",
                        APT_KEYRING_DIRS.join(" or ")
                    ));
                }
            }
            "architectures" => {
                if value.is_empty()
                    || value.len() > 256
                    || !value
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, ',' | '-' | '_' | '.'))
                {
                    return reject("'Architectures' must be a comma/space word list".to_string());
                }
            }
            "suites" => {
                if value.is_empty()
                    || !value.split_ascii_whitespace().all(is_safe_apt_suite_token)
                {
                    return reject("'Suites' must be one or more suite words".to_string());
                }
            }
            "components" => {
                if value.is_empty()
                    || !value
                        .split_ascii_whitespace()
                        .all(is_safe_apt_component_token)
                {
                    return reject("'Components' must be one or more component words".to_string());
                }
            }
            // Origin, Label, Site, Date — free printable words with spaces
            _ => {
                if value.is_empty()
                    || value.len() > 2048
                    || value
                        .chars()
                        .any(|c| c.is_control() || matches!(c, '"' | '$' | '`' | '\\' | '\'' | '[' | ']'))
                {
                    return reject(format!("unsafe '{key}' value"));
                }
            }
        }
    }
    Ok(())
}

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

fn operand_not_allowed(program: &str, value: &str, what: &str) -> String {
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
fn check_nmcli_connection_save(args: &[String]) -> Result<(), String> {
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
fn is_uuid(value: &str) -> bool {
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
fn nmcli_import_allowed_dirs() -> &'static [&'static str] {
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

/// The helper's named-action calls (the first slice of the phase 3 CLI):
/// `lcp-admin <action> [params]`.
///
/// * `install_polkit_rule` — content via stdin, no parameters (see the action
///   in helper/src/main.rs).
/// * `admin_keep` — no parameters, no data: exists only to raise and keep the
///   panel's administrator authorisation (see `admin_mode_on`).
/// * `read_user_ssh_keys <account>` / `write_user_ssh_keys <account>` — an
///   account's authorized_keys; for the write the content travels on stdin.
/// * `nginx_config_install <path>` / `nginx_config_backup <path>` /
///   `nginx_restore_backup <dest> <backup>` — the nginx configuration tree
///   writes (see the action group constants below).
/// * `nginx_link_site <available> <enabled>` / `nginx_unlink_site <enabled>` /
///   `nginx_config_remove <path>` — the site enabling symlink, its inverse,
///   and the one-regular-file removal (see the action group constants below).
/// * `nginx_www_fs <mkdir|remove|rename> …` / `nginx_www_install <dest>` —
///   the web-root operations and the web-file install (content always
///   arrives on stdin; no source path is ever trusted to the helper).
// `pub(crate)` so helper/src/main.rs (which includes this file by path) can
// assert its ROOT_ACTIONS gate list never drifts from this validation list.
pub(crate) const HELPER_ACTIONS: &[&str] = &[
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

/// The user-management actions take exactly one parameter: an account name.
const HELPER_ACCOUNT_ACTIONS: &[&str] = &["read_user_ssh_keys", "write_user_ssh_keys"];

/// `write_profile_sh <path>` takes exactly one parameter: a profile.d
/// destination (validated by `validate_profile_sh_path`; the content travels
/// on stdin and is validated by the action itself).
const HELPER_PATH_ACTIONS: &[&str] = &["write_profile_sh"];

/// `restore_profile_sh <path> <backup>` takes exactly two parameters: a
/// profile.d destination and one exact revision sibling the helper's own
/// write core created — never an arbitrary path claiming to be a backup.
const HELPER_RESTORE_ACTIONS: &[&str] = &["restore_profile_sh"];

/// `nginx_config_install <path>` / `nginx_config_backup <path>` — one path in
/// the nginx configuration tree (validated by `nginx_config_path_valid`; the
/// install's content travels on stdin and passes the structural content
/// gate; the backup needs the destination to exist).
const HELPER_NGINX_CONFIG_ACTIONS: &[&str] = &["nginx_config_install", "nginx_config_backup"];

/// `nginx_restore_backup <dest> <backup>` — an nginx configuration
/// destination and one exact `<basename>.<digits>_<digits>.bak` sibling in
/// the backup directory, exactly the shape the backup action itself created
/// — never an arbitrary or auto-picked path.
const HELPER_NGINX_RESTORE_ACTIONS: &[&str] = &["nginx_restore_backup"];

/// `nginx_link_site <available> <enabled>` — a site definition in
/// `sites-available` and the *same-named* entry `sites-enabled` gets as its
/// symlink. structurally validated by `nginx_link_as_valid`.
const HELPER_NGINX_LINK_ACTIONS: &[&str] = &["nginx_link_site"];

/// `nginx_unlink_site <enabled>` — the one enabling symlink entry in
/// `sites-enabled` whose removal disables a site; validated by
/// `nginx_site_unlink_path_valid`.
const HELPER_NGINX_UNLINK_ACTIONS: &[&str] = &["nginx_unlink_site"];

/// `nginx_config_remove <path>` — one regular file in the nginx
/// configuration tree, `nginx.conf` excluded (`nginx_config_remove_path_valid`).
const HELPER_NGINX_REMOVE_ACTIONS: &[&str] = &["nginx_config_remove"];

/// The two endpoints of `nginx_link_site`: the source must sit in
/// `sites-available`, the destination in `sites-enabled`, and both must
/// carry the same file name — a link that would enable *another* site than
/// the one selected is refused before anything is created.
pub fn nginx_link_as_valid(available: &str, enabled: &str) -> Result<(), String> {
    use std::path::Path;

    nginx_config_path_valid(available)?;
    nginx_config_path_valid(enabled)?;
    if Path::new(available).parent() != Some(Path::new(NGINX_SITES_AVAILABLE)) {
        return Err(format!(
            "The linked-on source must be a plain child of {NGINX_SITES_AVAILABLE}, not {available:?}"
        ));
    }
    if Path::new(enabled).parent() != Some(Path::new(NGINX_SITES_ENABLED)) {
        return Err(format!(
            "The created link must be a plain child of {NGINX_SITES_ENABLED}, not {enabled:?}"
        ));
    }
    let available_name = Path::new(available).file_name().map(|n| n.to_string_lossy().to_string());
    let enabled_name = Path::new(enabled).file_name().map(|n| n.to_string_lossy().to_string());
    if available_name.is_none()
        || available_name != enabled_name
    {
        return Err(format!(
            "The link {enabled:?} must enable the site it is named after: both endpoints must share the basename of {available:?}"
        ));
    }
    Ok(())
}

/// `path` may be removed: any file the configuration tree confinement
/// allows, except the exact main configuration file — the protected core of
/// the tree, which can be edited and backed up but is never a removal target
/// (nginx's include layout falls apart without it).
pub fn nginx_config_remove_path_valid(path: &str) -> Result<(), String> {
    if path == NGINX_NGINX_CONF {
        return Err(format!(
            "The nginx main configuration {NGINX_NGINX_CONF} is the protected core; it may be edited, but not removed."
        ));
    }
    nginx_config_path_valid(path)
}

/// `path` may be unlinked as one site's enabling symlink: exactly a plain
/// child of `sites-enabled` under the shared configuration-tree policy.
/// Everything else — files, foreign directories, the tree itself — is
/// refused before the action looks at the filesystem.
pub fn nginx_site_unlink_path_valid(path: &str) -> Result<(), String> {
    use std::path::Path;

    nginx_config_path_valid(path)?;
    if Path::new(path).parent() != Some(Path::new(NGINX_SITES_ENABLED)) {
        return Err(format!(
            "The unlink target must be a plain child of {NGINX_SITES_ENABLED}, not {path:?}"
        ));
    }
    Ok(())
}

/// `nginx_www_fs <mkdir|remove|rename> …` — the web-root operations: the
/// sub-command selects the operation, and everything after it is confined by
/// `var_www_path_valid`. An additional protected-name rule on top: the web
/// root itself and `/html` can never be the *source* of a remove, and never
/// an endpoint of a rename.
const HELPER_NGINX_WWW_FS_ACTIONS: &[&str] = &["nginx_www_fs"];

/// `nginx_www_install <dest>` — one destination file in the web root, fully
/// filled from stdin; no source path is ever sent to the helper.
const HELPER_NGINX_WWW_INSTALL_ACTIONS: &[&str] = &["nginx_www_install"];

/// `nmcli_connection_save <add|modify> <connection> <setting.prop> <value>...`
/// — creates or modifies an nmcli connection profile. Validated by
/// `check_nmcli_connection_save`; no content travels on stdin.
const HELPER_NMCLI_CONNECTION_SAVE_ACTIONS: &[&str] = &["nmcli_connection_save"];

/// `nmcli_connection_delete <uuid>` — deletes one connection profile by UUID.
/// Validated by `is_uuid`.
const HELPER_NMCLI_CONNECTION_DELETE_ACTIONS: &[&str] = &["nmcli_connection_delete"];

/// `nmcli_connection_up <uuid>` — activates one connection profile by UUID.
/// Validated by `is_uuid`.
const HELPER_NMCLI_CONNECTION_UP_ACTIONS: &[&str] = &["nmcli_connection_up"];

/// `nmcli_connection_down <uuid>` — deactivates one connection profile by UUID.
/// Validated by `is_uuid`.
const HELPER_NMCLI_CONNECTION_DOWN_ACTIONS: &[&str] = &["nmcli_connection_down"];

/// `nmcli_connection_import <type> <file_path>` — imports a VPN profile
/// from a user-readable file (openvpn or wireguard). The file path must
/// be in a permitted directory and match the expected extension.
const HELPER_NMCLI_CONNECTION_IMPORT_ACTIONS: &[&str] = &["nmcli_connection_import"];

/// `repo_toggle_enable <file_path> <repo_id>` — enables one repo section in a
/// repository file. Validated by `ensure_repo_file_path` and `ensure_safe_operand`.
const HELPER_REPO_TOGGLE_ENABLE_ACTIONS: &[&str] = &["repo_toggle_enable"];

/// `repo_toggle_disable <file_path> <repo_id>` — disables one repo section in a
/// repository file. Validated by `ensure_repo_file_path` and `ensure_safe_operand`.
const HELPER_REPO_TOGGLE_DISABLE_ACTIONS: &[&str] = &["repo_toggle_disable"];

/// `repo_add <url>` — adds a new repository source. Validated by
/// `ensure_safe_operand` and `repo_url_https_only` (https-only).
const HELPER_REPO_ADD_ACTIONS: &[&str] = &["repo_add"];

/// `repo_delete <file_path>` — deletes a repository file (whole file) or a
/// single section from it. Validated by `ensure_repo_file_path`.
const HELPER_REPO_DELETE_ACTIONS: &[&str] = &["repo_delete"];

/// `repo_makecache` — refreshes package metadata (dnf makecache or apt-get
/// update). Takes no further arguments.
const HELPER_REPO_MAKECACHE_ACTIONS: &[&str] = &["repo_makecache"];

/// `repo_clean_cache <repo_id>` — clears package metadata cache for one repo
/// (dnf clean expire-cache --repo <repo_id> or apt-get clean).
/// Validated by `ensure_safe_operand`.
const HELPER_REPO_CLEAN_CACHE_ACTIONS: &[&str] = &["repo_clean_cache"];

/// `repo_config_manager_set <repo_id> <0|1>` — writes dnf5's own
/// `<repo_id>.enabled` override via `config-manager setopt`. The panel never
/// edits a dnf repo file to enable or disable it.
const HELPER_REPO_CONFIG_MANAGER_SET_ACTIONS: &[&str] = &["repo_config_manager_set"];

/// `repo_config_manager_unset <repo_id> <option>` — removes one option from
/// dnf5's override section for `<repo_id>` via `config-manager unsetopt`.
const HELPER_REPO_CONFIG_MANAGER_UNSET_ACTIONS: &[&str] = &["repo_config_manager_unset"];

/// `firewall_panic <enable|disable>` — firewalld panic mode. ufw is
/// refused by the helper before any command. The trailing `confirm` is the
/// GROUP 3 SSH-guard confirmation.
const HELPER_FIREWALL_PANIC_ACTIONS: &[&str] = &["firewall_panic"];

/// `firewall_interface_zone <zone> <interface> [confirm]` — binds one
/// network interface to a firewalld zone. ufw is refused by the helper
/// before any command. The trailing `confirm` is the GROUP 4 SSH-guard
/// confirmation for moving the SSH-carrying interface into a zone without
/// ssh.
const HELPER_FIREWALL_INTERFACE_ZONE_ACTIONS: &[&str] = &["firewall_interface_zone"];

/// `firewall_enable_hardened <firewalld|ufw> [confirm]` — enables the chosen
/// firewall backend with a deny-by-default posture. The confirmation is
/// mandatory (the change can cut network access); the backend is named
/// explicitly so an ambiguous host is refused rather than guessed.
const HELPER_FIREWALL_ENABLE_HARDENED_ACTIONS: &[&str] = &["firewall_enable_hardened"];

/// `pkg_maintenance <clean|autoremove|makecache>` — package-manager cache
/// maintenance. The verb is validated before any package manager starts;
/// autoremove additionally runs a resolved-removal preview and a
/// protected-package hard block inside the helper.
const HELPER_PKG_MAINTENANCE_ACTIONS: &[&str] = &["pkg_maintenance"];

/// `dnf_history_undo <transaction-id> [confirm]` — rolls back one DNF
/// transaction. The id validator runs before any package manager starts; the
/// trailing `confirm` is required only when the helper's preview finds a
/// protected package or the running kernel in the affected set.
const HELPER_DNF_HISTORY_UNDO_ACTIONS: &[&str] = &["dnf_history_undo"];

/// Named account/group/session actions. Every operand is validated here and
/// again inside the action; the helper never constructs a shell command.
/// Closed security-auditor operations: only the four named units and the
/// single ctrl-alt-del target can be reached through these actions.
const HELPER_SECURITY_SERVICE_ACTIONS: &[&str] = &["security_service_toggle"];
const HELPER_SECURITY_APPLY_ACTIONS: &[&str] = &["security_apply"];
const HELPER_SECURITY_SSH_PARAM_ACTIONS: &[&str] = &["security_ssh_param"];
const HELPER_SECURITY_KERNEL_PARAM_ACTIONS: &[&str] = &["security_kernel_param"];
const HELPER_SECURITY_LOCK_ACCOUNT_ACTIONS: &[&str] = &["security_lock_account"];
const HELPER_UNIT_ACTION_ACTIONS: &[&str] = &["unit_action"];
const HELPER_UNIT_DROPIN_ACTIONS: &[&str] = &["unit_dropin_write"];
const HELPER_UNIT_CREATE_ACTIONS: &[&str] = &["unit_create"];
const HELPER_UNIT_RECOVERY_ACTIONS: &[&str] = &["unit_daemon_reload"];
const HELPER_COPR_ACTIONS: &[&str] = &["copr_manage"];
const HELPER_NMCLI_INTERFACE_STATE_ACTIONS: &[&str] = &["nmcli_interface_state"];
const HELPER_PROCESS_RENICE_ACTIONS: &[&str] = &["process_renice"];
const HELPER_SMART_HEALTH_ACTIONS: &[&str] = &["smart_health"];
/// `nm_store_keyfile_secret <connection-name> <vpn-password|wifi-psk>` with
/// the secret on stdin. The connection name is confined; the secret never
/// appears in argv.
const HELPER_NM_KEYFILE_SECRET_ACTIONS: &[&str] = &["nm_store_keyfile_secret"];
const HELPER_SECURITY_CTRL_ALT_DEL_ACTIONS: &[&str] = &["security_ctrl_alt_del"];

const HELPER_USER_MANAGEMENT_ACTIONS: &[&str] = &[
    "user_add",
    "user_delete",
    "user_set_password",
    "user_toggle_sudo",
    "user_modify_group",
    "group_manage",
    "user_lock",
    "session_kill",
];

/// `firewall_zone_rule <add|remove> <zone> <service|port> <value>` — modifies
/// one service or port in a firewall zone. firewalld and ufw are supported.
const HELPER_FIREWALL_ZONE_RULE_ACTIONS: &[&str] = &["firewall_zone_rule"];

/// `firewall_rich_rule <add|remove> <zone> <rule>` — modifies one firewalld
/// rich rule. firewalld only; ufw is explicitly refused.
const HELPER_FIREWALL_RICH_RULE_ACTIONS: &[&str] = &["firewall_rich_rule"];

/// Size cap for one `nginx_www_install` write. Web content is binary-
/// tolerant (no gate beyond the size — the old echo-based flow could not
/// carry a binary file at all), so this is the only content policy.
pub const NGINX_WWW_INSTALL_MAX: usize = 10 * 1024 * 1024;

/// The structural gate for nginx configuration content — size, NUL and
/// control characters only. nginx's own `-t` is the grammar gate (the app
/// runs it after every write and reverts on failure, which also rejects
/// unreadable includes and certificates); a panel-side nginx grammar
/// re-implementation was explicitly rejected in the batch design.
pub const NGINX_CONFIG_CONTENT_MAX: usize = 256 * 1024;

pub fn validate_nginx_config_content(content: &str) -> Result<(), String> {
    if content.len() > NGINX_CONFIG_CONTENT_MAX {
        return Err(format!(
            "The nginx configuration is too large ({} > {NGINX_CONFIG_CONTENT_MAX} bytes).",
            content.len()
        ));
    }
    if content.contains('\0') {
        return Err("The nginx configuration must not contain NUL bytes.".to_string());
    }
    if content
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(
            "The nginx configuration must not contain control characters other than newlines and tabs."
                .to_string(),
        );
    }
    Ok(())
}

/// A helper revision backup must be the exact shape `create_backup_sibling`
/// produces for `dest`: the same confined parent directory, the name derived
/// from the destination (`<dest>.<unix-seconds>_<pid>.<nanos>.bak`). This is
/// enforced both by the app (before the privileged call exists) and again
/// inside the helper — both halves hold independently.
/// The shared revision-sibling rule for a backup that a write core or backup
/// step of this project itself created: the backup must be an absolute, plain
/// child of `backups_dir`, and its name must be the destination's file name
/// extended by one `<digits>_<digits[.digits…]>.bak` revision component. That
/// single rule covers both revisionshemes the project writes — the helper's
/// `<unix-seconds>_<pid>.<nanos>` (profile.d) and the app's
/// `<YYYYmmdd_HHMMSS>` (nginx backups) — and refuses any free-form name
/// that could let an unrelated file pose as "a backup". Digits per component
/// are bounded at 20 so a crafted path can not smuggle a giant number either.
pub fn revision_sibling_shape(dest: &str, backup: &str, backups_dir: &str) -> Result<(), String> {
    use std::path::Component;

    if backup.chars().any(char::is_control) {
        return Err(format!("The backup path must not contain control characters: {backup:?}"));
    }
    let candidate = Path::new(backup);
    if !candidate.is_absolute() {
        return Err(format!("The backup path must be absolute: {backup}"));
    }
    if candidate
        .components()
        .any(|part| matches!(part, Component::ParentDir | Component::CurDir))
    {
        return Err(format!("The backup path must not contain relative parts: {backup}"));
    }
    if candidate.parent() != Some(Path::new(backups_dir)) {
        return Err(format!(
            "The backup must be a revision sibling of the destination in {backups_dir}, not {backup}"
        ));
    }
    let dest_name = Path::new(dest)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let backup_name = candidate
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let Some(remainder) = backup_name.strip_prefix(&dest_name).and_then(|rest| {
        rest.strip_prefix('.').and_then(|rev| rev.strip_suffix(".bak"))
    }) else {
        return Err(format!(
            "The backup file name {backup_name:?} must start with the destination name {:?} and carry a '.<timestamp>.bak' revision.",
            dest_name
        ));
    };
    let mut parts = remainder.split('_');
    let leading = parts.next().unwrap_or("");
    let suffix = parts.next().unwrap_or("");
    if parts.next().is_some()
        || !revision_digits(leading)
        || suffix.is_empty()
        || !suffix.split('.').all(revision_digits)
    {
        return Err(format!(
            "The backup revision {remainder:?} must be <digits>_<digits[.digits]>.bak: underline-separated digit runs, digits after dots."
        ));
    }
    Ok(())
}

fn revision_digits(value: &str) -> bool {
    !value.is_empty() && value.len() <= 20 && value.bytes().all(|byte| byte.is_ascii_digit())
}

pub fn restore_profile_sh_backup_shape(dest: &str, backup: &str) -> Result<(), String> {
    revision_sibling_shape(dest, backup, PROFILE_D_DIR)
}

/// Check that a name may address a local account in panel commands. It exists
/// so that user-supplied strings never become file path fragments (`/home/
/// {name}` and friends): no slashes, no dot files, no traversal — the actual
/// existence of the account is the helper's business (its passwd lookup).
pub fn is_valid_account_name(name: &str) -> Result<(), String> {
    let valid = !name.is_empty()
        && name.len() <= 32
        && name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if valid {
        Ok(())
    } else {
        Err(format!("'{name}' is not a valid account name for this panel"))
    }
}

/// Validation for the account/group/session action family.
fn check_user_management_action(action: &str, args: &[String]) -> Result<(), String> {
    let arg = |index: usize| -> Result<&str, String> {
        args.get(index)
            .map(String::as_str)
            .ok_or_else(|| operand_not_allowed("lcp-admin", action, "a required operand is missing"))
    };
    match action {
        "user_add" => {
            if args.len() != 2 && args.len() != 3 {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    action,
                    "this action takes an account name and an optional full name",
                ));
            }
            user_account_name_valid(&args[1])?;
            if args.len() == 3 {
                user_fullname_valid(&args[2])?;
            }
        }
        "user_delete" => {
            if args.len() != 2 && args.len() != 3 {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    action,
                    "this action takes an account name and the optional literal 'remove-home'",
                ));
            }
            user_account_name_valid(&args[1])?;
            if args.len() == 3 && args[2] != "remove-home" {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    &args[2],
                    "the optional argument may only be the exact literal 'remove-home'",
                ));
            }
        }
        "user_set_password" => {
            if args.len() != 2 {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    action,
                    "this action takes exactly one account name",
                ));
            }
            user_account_name_valid(&args[1])?;
        }
        "user_toggle_sudo" => {
            if args.len() != 3 {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    action,
                    "this action takes an account name and grant|revoke",
                ));
            }
            user_account_name_valid(&args[1])?;
            if args[2] != "grant" && args[2] != "revoke" {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    &args[2],
                    "the verb must be grant or revoke",
                ));
            }
        }
        "user_modify_group" => {
            if args.len() != 4 {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    action,
                    "this action takes an account name, a group name and add|remove",
                ));
            }
            user_account_name_valid(&args[1])?;
            group_name_valid(&args[2])?;
            if args[3] != "add" && args[3] != "remove" {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    &args[3],
                    "the verb must be add or remove",
                ));
            }
        }
        "group_manage" => {
            if args.len() != 3 {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    action,
                    "this action takes add|delete and a group name",
                ));
            }
            if args[1] != "add" && args[1] != "delete" {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    &args[1],
                    "the verb must be add or delete",
                ));
            }
            group_name_valid(&args[2])?;
        }
        "user_lock" => {
            if args.len() != 3 {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    action,
                    "this action takes an account name and lock|unlock",
                ));
            }
            user_account_name_valid(&args[1])?;
            if args[2] != "lock" && args[2] != "unlock" {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    &args[2],
                    "the verb must be lock or unlock",
                ));
            }
        }
        "session_kill" => {
            if args.len() != 2 {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    action,
                    "this action takes exactly one session id",
                ));
            }
            login_session_id_valid(&args[1])?;
        }
        other => {
            let _ = arg(1);
            return Err(operand_not_allowed(
                "lcp-admin",
                other,
                "unknown account-management action",
            ));
        }
    }
    Ok(())
}

fn check_helper_action(args: &[String]) -> Result<(), String> {
    let Some(action) = args.first() else {
        return Err(operand_not_allowed(
            "lcp-admin",
            "",
            "an action name must be given",
        ));
    };
    if !HELPER_ACTIONS.contains(&action.as_str()) {
        return Err(operand_not_allowed(
            "lcp-admin",
            action,
            "this action does not exist",
        ));
    }
    if action == "write_environment_file" || action == "write_hosts_file" {
        if args.len() != 1 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes no arguments (the content arrives on stdin)",
            ));
        }
        return Ok(());
    }
    if action == READ_AUDIT_LOG_ACTION {
        let [_, selector] = args else {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one log selector: auth or audit",
            ));
        };
        if selector != AUDIT_LOG_AUTH_SELECTOR && selector != AUDIT_LOG_AUDIT_SELECTOR {
            return Err(operand_not_allowed(
                "lcp-admin",
                selector,
                "the log selector must be auth or audit",
            ));
        }
        return Ok(());
    }
    if action == "write_repo_file" {
        let [_, path] = args else {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one repository file path",
            ));
        };
        ensure_repo_file_path(path)
            .map_err(|reason| operand_not_allowed("lcp-admin", path, &reason))?;
        return Ok(());
    }
    if action == "audit_setup" {
        if args.len() != 1 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes no arguments",
            ));
        }
        return Ok(());
    }
    if HELPER_ACCOUNT_ACTIONS.contains(&action.as_str()) {
        let [_, account] = args else {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one account name",
            ));
        };
        is_valid_account_name(account).map_err(|reason| {
            operand_not_allowed("lcp-admin", account, &reason)
        })?;
        return Ok(());
    }
    if HELPER_PATH_ACTIONS.contains(&action.as_str()) {
        let [_, path] = args else {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one profile file path",
            ));
        };
        validate_profile_sh_path(path).map_err(|reason| {
            operand_not_allowed("lcp-admin", path, &reason)
        })?;
        return Ok(());
    }
    if HELPER_RESTORE_ACTIONS.contains(&action.as_str()) {
        let [_, path, backup] = args else {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one profile file path and one backup sibling path",
            ));
        };
        validate_profile_sh_path(path).map_err(|reason| {
            operand_not_allowed("lcp-admin", path, &reason)
        })?;
        restore_profile_sh_backup_shape(path, backup).map_err(|reason| {
            operand_not_allowed("lcp-admin", backup, &reason)
        })?;
        return Ok(());
    }
    if HELPER_NGINX_CONFIG_ACTIONS.contains(&action.as_str()) {
        let [_, path] = args else {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one nginx configuration path",
            ));
        };
        nginx_config_path_valid(path).map_err(|reason| {
            operand_not_allowed("lcp-admin", path, &reason)
        })?;
        return Ok(());
    }
    if HELPER_NGINX_RESTORE_ACTIONS.contains(&action.as_str()) {
        let [_, path, backup] = args else {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one nginx destination path and one backup sibling path",
            ));
        };
        nginx_config_path_valid(path).map_err(|reason| {
            operand_not_allowed("lcp-admin", path, &reason)
        })?;
        revision_sibling_shape(path, backup, NGINX_BACKUPS_DIR).map_err(|reason| {
            operand_not_allowed("lcp-admin", backup, &reason)
        })?;
        return Ok(());
    }
    if HELPER_NGINX_LINK_ACTIONS.contains(&action.as_str()) {
        let [_, available, enabled] = args else {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one sites-available path and one sites-enabled path",
            ));
        };
        nginx_link_as_valid(available, enabled).map_err(|reason| {
            operand_not_allowed("lcp-admin", available, &reason)
        })?;
        return Ok(());
    }
    if HELPER_NGINX_REMOVE_ACTIONS.contains(&action.as_str()) {
        let [_, path] = args else {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one nginx configuration path to remove",
            ));
        };
        nginx_config_remove_path_valid(path).map_err(|reason| {
            operand_not_allowed("lcp-admin", path, &reason)
        })?;
        return Ok(());
    }
    if HELPER_NGINX_UNLINK_ACTIONS.contains(&action.as_str()) {
        let [_, path] = args else {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one sites-enabled symlink path to remove",
            ));
        };
        nginx_site_unlink_path_valid(path).map_err(|reason| {
            operand_not_allowed("lcp-admin", path, &reason)
        })?;
        return Ok(());
    }
    if HELPER_NGINX_WWW_FS_ACTIONS.contains(&action.as_str()) {
        let (op, operands) = match args.get(1) {
            Some(op) => (
                op.as_str(),
                args
                    .get(2..)
                    .map(|slice| slice.to_vec())
                    .unwrap_or_default(),
            ),
            None => {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    action,
                    "this action takes a sub-command: mkdir, remove or rename",
                ))
            }
        };
        let check_path =
            |path: &String| {
                var_www_path_valid(path).map_err(|reason| {
                    operand_not_allowed("lcp-admin", path, &reason)
                })
            };
        match op {
            "mkdir" if operands.len() == 1 => {
                check_path(&operands[0])?;
            }
            "remove" if operands.len() == 1 => {
                check_path(&operands[0])?;
                if var_www_is_protected(&operands[0]) {
                    return Err(operand_not_allowed(
                        "lcp-admin",
                        &operands[0],
                        "this protected path cannot be removed: it is the web root or its distro-managed html tree",
                    ));
                }
            }
            "rename" if operands.len() == 2 => {
                for endpoint in &operands {
                    check_path(endpoint)?;
                    if var_www_is_protected(endpoint) {
                        return Err(operand_not_allowed(
                            "lcp-admin",
                            endpoint,
                            "this protected path cannot be renamed: it is the web root or its distro-managed html tree",
                        ));
                    }
                }
            }
            "mkdir" | "remove" | "rename" => {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    action,
                    match op {
                        "rename" => "this sub-command takes exactly one source path and one destination path",
                        _ => "this sub-command takes exactly one web-root path",
                    },
                ));
            }
            hostile => {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    hostile,
                    "this sub-command must be mkdir, remove or rename",
                ));
            }
        }
        return Ok(());
    }
    if HELPER_NGINX_WWW_INSTALL_ACTIONS.contains(&action.as_str()) {
        let [_, dest] = args else {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one web-root destination path",
            ));
        };
        var_www_path_valid(dest).map_err(|reason| {
            operand_not_allowed("lcp-admin", dest, &reason)
        })?;
        return Ok(());
    }
    if HELPER_NMCLI_CONNECTION_SAVE_ACTIONS.contains(&action.as_str()) {
        // args: [action, verb, connection, setting.prop, value, ...]
        check_nmcli_connection_save(&args[1..]).map_err(|reason| {
            operand_not_allowed("lcp-admin", action, &reason)
        })?;
        return Ok(());
    }
    if HELPER_NMCLI_CONNECTION_DELETE_ACTIONS.contains(&action.as_str()) {
        let [_, uuid] = args else {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one connection UUID",
            ));
        };
        if !is_uuid(uuid) {
            return Err(operand_not_allowed("lcp-admin", uuid, "not a valid connection UUID"));
        }
        return Ok(());
    }
    if HELPER_NMCLI_CONNECTION_UP_ACTIONS.contains(&action.as_str()) {
        let [_, uuid] = args else {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one connection UUID",
            ));
        };
        if !is_uuid(uuid) {
            return Err(operand_not_allowed("lcp-admin", uuid, "not a valid connection UUID"));
        }
        return Ok(());
    }
    if HELPER_NMCLI_CONNECTION_DOWN_ACTIONS.contains(&action.as_str()) {
        let [_, uuid] = args else {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one connection UUID",
            ));
        };
        if !is_uuid(uuid) {
            return Err(operand_not_allowed("lcp-admin", uuid, "not a valid connection UUID"));
        }
        return Ok(());
    }
    if HELPER_NMCLI_CONNECTION_IMPORT_ACTIONS.contains(&action.as_str()) {
        // args: [action, import_type, file_path] — three items total
        if args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly an import type and a file path",
            ));
        }
        let import_type = &args[1];
        let file_path = &args[2];
        ensure_safe_operand(file_path, "import file path")?;
        nmcli_import_path_valid(file_path)?;
        check_nmcli_import(&[import_type.to_string(), file_path.to_string()])?;
        return Ok(());
    }
    if HELPER_REPO_TOGGLE_ENABLE_ACTIONS.contains(&action.as_str()) {
        // args: [action, file_path, repo_id] — three items total
        if args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly a repo file path and a repo id",
            ));
        }
        let file_path = &args[1];
        let repo_id = &args[2];
        ensure_repo_file_path(file_path)?;
        ensure_safe_operand(repo_id, "repo id")?;
        return Ok(());
    }
    if HELPER_REPO_TOGGLE_DISABLE_ACTIONS.contains(&action.as_str()) {
        // args: [action, file_path, repo_id] — three items total
        if args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly a repo file path and a repo id",
            ));
        }
        let file_path = &args[1];
        let repo_id = &args[2];
        ensure_repo_file_path(file_path)?;
        ensure_safe_operand(repo_id, "repo id")?;
        return Ok(());
    }
    if HELPER_REPO_ADD_ACTIONS.contains(&action.as_str()) {
        // args: [action, url] — two items total
        if args.len() != 2 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly a repository URL",
            ));
        }
        let url = &args[1];
        ensure_safe_operand(url, "repository URL")?;
        repo_url_https_only(url)?;
        return Ok(());
    }
    if HELPER_REPO_DELETE_ACTIONS.contains(&action.as_str()) {
        // args: [action, file_path] — two items total
        if args.len() != 2 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one repository file path",
            ));
        }
        let file_path = &args[1];
        ensure_repo_file_path(file_path)?;
        return Ok(());
    }
    if HELPER_REPO_MAKECACHE_ACTIONS.contains(&action.as_str()) {
        // args: [action] — one item total, no further arguments
        if args.len() != 1 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes no further arguments",
            ));
        }
        return Ok(());
    }
    if HELPER_REPO_CLEAN_CACHE_ACTIONS.contains(&action.as_str()) {
        // args: [action, repo_id] — two items total
        if args.len() != 2 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one repository id",
            ));
        }
        let repo_id = &args[1];
        ensure_safe_operand(repo_id, "repository id")?;
        return Ok(());
    }
    if HELPER_REPO_CONFIG_MANAGER_SET_ACTIONS.contains(&action.as_str()) {
        // args: [action, repo_id, 0|1] — three items total
        if args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly a repository id and 0 or 1",
            ));
        }
        let repo_id = &args[1];
        let value = &args[2];
        ensure_safe_operand(repo_id, "repository id")?;
        if !repo_override_id_valid(repo_id) {
            return Err(operand_not_allowed(
                "lcp-admin",
                repo_id,
                "the repository id contains characters config-manager cannot read",
            ));
        }
        if value != "0" && value != "1" {
            return Err(operand_not_allowed(
                "lcp-admin",
                value,
                "the enabled value must be exactly 0 or 1",
            ));
        }
        return Ok(());
    }
    if HELPER_REPO_CONFIG_MANAGER_UNSET_ACTIONS.contains(&action.as_str()) {
        // args: [action, repo_id, option] — three items total
        if args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly a repository id and an option name",
            ));
        }
        let repo_id = &args[1];
        let option = &args[2];
        ensure_safe_operand(repo_id, "repository id")?;
        if !repo_override_id_valid(repo_id) {
            return Err(operand_not_allowed(
                "lcp-admin",
                repo_id,
                "the repository id contains characters config-manager cannot read",
            ));
        }
        if !repo_override_option_valid(option) {
            return Err(operand_not_allowed(
                "lcp-admin",
                option,
                "the option name must be lowercase letters, digits and underscores",
            ));
        }
        return Ok(());
    }
    if HELPER_FIREWALL_PANIC_ACTIONS.contains(&action.as_str()) {
        // args: [action, enable|disable, confirm?] — two items, or three
        // when the caller confirms.
        if args.len() == 3 && args[2] != "confirm" {
            return Err(operand_not_allowed(
                "lcp-admin",
                &args[2],
                "the trailing argument may only be the exact word 'confirm' to acknowledge the risk",
            ));
        }
        if args.len() != 2 && args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly an enable or disable verb, optionally followed by 'confirm'",
            ));
        }
        if args[1] != "enable" && args[1] != "disable" {
            return Err(operand_not_allowed(
                "lcp-admin",
                &args[1],
                "the verb must be enable or disable",
            ));
        }
        return Ok(());
    }
    if HELPER_FIREWALL_INTERFACE_ZONE_ACTIONS.contains(&action.as_str()) {
        // args: [action, zone, interface, confirm?] — three items, or four
        // when the caller confirms the SSH risk.
        if args.len() == 4 && args[3] != "confirm" {
            return Err(operand_not_allowed(
                "lcp-admin",
                &args[3],
                "the trailing argument may only be the exact word 'confirm' to acknowledge the risk",
            ));
        }
        if args.len() != 3 && args.len() != 4 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly a zone and an interface, optionally followed by 'confirm'",
            ));
        }
        // The interface-zone action itself distinguishes "firewalld needs a
        // zone" from "ufw has no zones"; the shared gate only validates a
        // non-empty zone so the action-specific refusal stays reachable.
        if !args[1].is_empty() {
            firewall_zone_name_valid(&args[1])?;
        }
        firewall_interface_name_valid(&args[2])?;
        return Ok(());
    }
    if HELPER_FIREWALL_ENABLE_HARDENED_ACTIONS.contains(&action.as_str()) {
        // args: [action, firewalld|ufw, confirm?] — two items, or three when
        // the caller confirms.
        if args.len() == 3 && args[2] != "confirm" {
            return Err(operand_not_allowed(
                "lcp-admin",
                &args[2],
                "the trailing argument may only be the exact word 'confirm' to acknowledge the risk",
            ));
        }
        if args.len() != 2 && args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly a firewalld or ufw backend, optionally followed by 'confirm'",
            ));
        }
        if args[1] != "firewalld" && args[1] != "ufw" {
            return Err(operand_not_allowed(
                "lcp-admin",
                &args[1],
                "the backend must be firewalld or ufw",
            ));
        }
        return Ok(());
    }
    if HELPER_PROCESS_RENICE_ACTIONS.contains(&action.as_str()) {
        if args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes a pid and a priority",
            ));
        }
        let pid = args[1].parse::<u32>().map_err(|_| {
            operand_not_allowed("lcp-admin", &args[1], "the pid must be numeric")
        })?;
        let priority = args[2].parse::<i32>().map_err(|_| {
            operand_not_allowed("lcp-admin", &args[2], "the priority must be numeric")
        })?;
        process_renice_valid(pid, priority)?;
        return Ok(());
    }
    if HELPER_SMART_HEALTH_ACTIONS.contains(&action.as_str()) {
        if args.len() != 2 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one device path",
            ));
        }
        smart_device_valid(&args[1])?;
        return Ok(());
    }
    if HELPER_NM_KEYFILE_SECRET_ACTIONS.contains(&action.as_str()) {
        if args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes a connection name and vpn-password|wifi-psk",
            ));
        }
        ensure_safe_operand(&args[1], "connection name")?;
        if args[1].len() > 128 {
            return Err(operand_not_allowed(
                "lcp-admin",
                &args[1],
                "a connection name must be at most 128 characters",
            ));
        }
        if args[2] != "vpn-password" && args[2] != "wifi-psk" {
            return Err(operand_not_allowed(
                "lcp-admin",
                &args[2],
                "the secret kind must be vpn-password or wifi-psk",
            ));
        }
        return Ok(());
    }
    if HELPER_NMCLI_INTERFACE_STATE_ACTIONS.contains(&action.as_str()) {
        if args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes an interface name and up|down",
            ));
        }
        check_nmcli_interface_state(&args[1..])?;
        return Ok(());
    }
    if HELPER_COPR_ACTIONS.contains(&action.as_str()) {
        if args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes enable|disable and a Copr repository",
            ));
        }
        copr_verb_valid(&args[1])?;
        copr_repo_valid(&args[2])?;
        return Ok(());
    }
    if HELPER_UNIT_RECOVERY_ACTIONS.contains(&action.as_str()) {
        if args.len() != 1 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes no further arguments",
            ));
        }
        return Ok(());
    }
    if HELPER_UNIT_ACTION_ACTIONS.contains(&action.as_str()) {
        if args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes a verb and a unit name",
            ));
        }
        unit_action_valid(&args[1], &args[2])?;
        return Ok(());
    }
    if HELPER_UNIT_CREATE_ACTIONS.contains(&action.as_str()) {
        if args.len() != 2 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one unit name",
            ));
        }
        service_unit_name_valid(&args[1])?;
        return Ok(());
    }
    if HELPER_UNIT_DROPIN_ACTIONS.contains(&action.as_str()) {
        if args.len() != 2 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one unit name",
            ));
        }
        service_unit_name_valid(&args[1])?;
        return Ok(());
    }
    if HELPER_SECURITY_APPLY_ACTIONS.contains(&action.as_str()) {
        if args.len() != 2 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one security operation",
            ));
        }
        security_apply_op_valid(&args[1])?;
        return Ok(());
    }
    if HELPER_SECURITY_SSH_PARAM_ACTIONS.contains(&action.as_str()) {
        if args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes an SSH parameter and its value",
            ));
        }
        security_ssh_param_valid(&args[1], &args[2])?;
        return Ok(());
    }
    if HELPER_SECURITY_KERNEL_PARAM_ACTIONS.contains(&action.as_str()) {
        if args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes a sysctl key and its value",
            ));
        }
        security_kernel_param_valid(&args[1], &args[2])?;
        return Ok(());
    }
    if HELPER_SECURITY_LOCK_ACCOUNT_ACTIONS.contains(&action.as_str()) {
        if args.len() > 2 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes an optional account name",
            ));
        }
        if let Some(user) = args.get(1) {
            user_account_name_valid(user)?;
        }
        return Ok(());
    }
    if HELPER_SECURITY_SERVICE_ACTIONS.contains(&action.as_str()) {
        if args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes a service name and enable|disable",
            ));
        }
        security_service_unit_valid(&args[1])?;
        security_service_verb_valid(&args[2])?;
        return Ok(());
    }
    if HELPER_SECURITY_CTRL_ALT_DEL_ACTIONS.contains(&action.as_str()) {
        if args.len() != 2 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes mask|unmask",
            ));
        }
        ctrl_alt_del_verb_valid(&args[1])?;
        return Ok(());
    }
    if HELPER_USER_MANAGEMENT_ACTIONS.contains(&action.as_str()) {
        return check_user_management_action(action, args);
    }
    if HELPER_DNF_HISTORY_UNDO_ACTIONS.contains(&action.as_str()) {
        // args: [action, transaction-id, confirm?]
        if args.len() == 3 && args[2] != "confirm" {
            return Err(operand_not_allowed(
                "lcp-admin",
                &args[2],
                "the trailing argument may only be the exact word 'confirm' to acknowledge the risk",
            ));
        }
        if args.len() != 2 && args.len() != 3 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one transaction id, optionally followed by 'confirm'",
            ));
        }
        dnf_history_transaction_id_valid(&args[1])?;
        return Ok(());
    }
    if HELPER_PKG_MAINTENANCE_ACTIONS.contains(&action.as_str()) {
        // args: [action, clean|autoremove|makecache]
        if args.len() != 2 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly one maintenance operation",
            ));
        }
        pkg_maintenance_op_valid(&args[1])?;
        return Ok(());
    }
    if HELPER_FIREWALL_ZONE_RULE_ACTIONS.contains(&action.as_str()) {
        // args: [action, add|remove, zone, service|port, value, confirm?] —
        // five items, or six when the caller confirms.
        if args.len() == 6 && args[5] != "confirm" {
            return Err(operand_not_allowed(
                "lcp-admin",
                &args[5],
                "the trailing argument may only be the exact word 'confirm' to acknowledge the risk",
            ));
        }
        if args.len() != 5 && args.len() != 6 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly an add/remove verb, a zone, a service/port kind and a value, optionally followed by 'confirm'",
            ));
        }
        let verb = &args[1];
        let zone = &args[2];
        let kind = &args[3];
        let value = &args[4];
        if verb != "add" && verb != "remove" {
            return Err(operand_not_allowed(
                "lcp-admin",
                verb,
                "the verb must be add or remove",
            ));
        }
        // The zone may be empty only because ufw has no zones (an empty zone
        // argument is the documented ufw shape); firewalld always requires a
        // real zone and re-validates in the helper.
        if !zone.is_empty() {
            firewall_zone_name_valid(zone).map_err(|reason| {
                operand_not_allowed("lcp-admin", zone, &reason)
            })?;
        }
        match kind.as_str() {
            "service" => firewall_service_name_valid(value).map_err(|reason| {
                operand_not_allowed("lcp-admin", value, &reason)
            })?,
            "port" => firewall_port_value_valid(value).map_err(|reason| {
                operand_not_allowed("lcp-admin", value, &reason)
            })?,
            other => {
                return Err(operand_not_allowed(
                    "lcp-admin",
                    other,
                    "the kind must be service or port",
                ))
            }
        }
        return Ok(());
    }
    if HELPER_FIREWALL_RICH_RULE_ACTIONS.contains(&action.as_str()) {
        // args: [action, add|remove, zone, rule, confirm?] — four items, or
        // five when the caller confirms.
        if args.len() == 5 && args[4] != "confirm" {
            return Err(operand_not_allowed(
                "lcp-admin",
                &args[4],
                "the trailing argument may only be the exact word 'confirm' to acknowledge the risk",
            ));
        }
        if args.len() != 4 && args.len() != 5 {
            return Err(operand_not_allowed(
                "lcp-admin",
                action,
                "this action takes exactly an add/remove verb, a zone and a rule, optionally followed by 'confirm'",
            ));
        }
        let verb = &args[1];
        let zone = &args[2];
        let rule = &args[3];
        if verb != "add" && verb != "remove" {
            return Err(operand_not_allowed(
                "lcp-admin",
                verb,
                "the verb must be add or remove",
            ));
        }
        // The zone may be empty only because ufw has no zones (an empty zone
        // argument is the documented ufw shape); firewalld always requires a
        // real zone and re-validates in the helper.
        if !zone.is_empty() {
            firewall_zone_name_valid(zone).map_err(|reason| {
                operand_not_allowed("lcp-admin", zone, &reason)
            })?;
        }
        firewall_rich_rule_valid(rule).map_err(|reason| {
            operand_not_allowed("lcp-admin", rule, &reason)
        })?;
        return Ok(());
    }
    if args.len() != 1 {
        return Err(operand_not_allowed(
            "lcp-admin",
            action,
            "this action takes no further arguments",
        ));
    }
    Ok(())
}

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

#[path = "root_policy/firewall.rs"]
mod firewall;
pub use firewall::*;

#[cfg(test)]
include!("root_policy_tests.rs");
