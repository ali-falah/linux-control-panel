use super::*;

/// Escape a string for safe use in a sed basic regular expression.
/// Escapes sed metacharacters (`\ . [ ] * ^ $ / &`) so a repo id validated
/// by `ensure_safe_operand` can be interpolated into a sed script without
/// changing its meaning.
pub(crate) fn sed_basic_re_escape(s: &str) -> String {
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
pub(crate) fn repo_toggle_enable_action(file_path: &str, repo_id: &str) -> Result<(), String> {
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
pub(crate) fn repo_toggle_disable_action(file_path: &str, repo_id: &str) -> Result<(), String> {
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
pub(crate) enum RepoProgramFailure {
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
pub(crate) fn exit_text_is_unsupported(detail: &str) -> bool {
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
pub(crate) fn run_repo_program(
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
pub(crate) enum RepoAddShape {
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
pub(crate) fn classify_repo_add_url(url: &str) -> RepoAddShape {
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
pub(crate) fn repo_add_action_with(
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
pub(crate) fn repo_add_action(url: &str) -> Result<(), String> {
    repo_add_action_with(run_repo_program, url)
}

/// The `repo_delete <file_path>` action: deletes a repository file with root
/// rights. Used when a repo file has at most one section; multi-section files
/// are handled by rewriting (write_file_as_root) from the app side.
pub(crate) fn repo_delete_action(file_path: &str) -> Result<(), String> {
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
pub(crate) fn repo_makecache_action() -> Result<(), String> {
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
pub(crate) fn repo_clean_cache_action(repo_id: &str) -> Result<(), String> {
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
pub(crate) fn repo_config_manager_set_action(repo_id: &str, value: &str) -> Result<(), String> {
    repo_config_manager_set_action_with(run_repo_program, repo_id, value)
}

/// Testable core of the set action: validation happens before `run` is
/// called, and `run` receives the exact argv the helper would execute.
pub(crate) fn repo_config_manager_set_action_with(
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
pub(crate) fn repo_config_manager_unset_action(repo_id: &str, option: &str) -> Result<(), String> {
    repo_config_manager_unset_action_with(run_repo_program, repo_id, option)
}

/// Testable core of the unset action — see `repo_config_manager_set_action_with`.
pub(crate) fn repo_config_manager_unset_action_with(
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
