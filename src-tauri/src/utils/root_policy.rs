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

#[path = "root_policy/repo.rs"]
mod repo;
pub use repo::*;

#[path = "root_policy/programs.rs"]
mod programs;
pub use programs::*;
pub(crate) use programs::{check_nmcli_connection_save, is_uuid, operand_not_allowed};
#[cfg(test)]
pub(crate) use programs::nmcli_import_allowed_dirs;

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

#[path = "root_policy/firewall.rs"]
mod firewall;
pub use firewall::*;

#[cfg(test)]
include!("root_policy_tests.rs");
