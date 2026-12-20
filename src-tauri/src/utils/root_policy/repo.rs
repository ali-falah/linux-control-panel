use super::*;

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
pub const REPO_ALLOWED_DIRS: [&str; 4] = [
    "/etc/yum.repos.d",
    "/etc/dnf",
    "/etc/dnf/repos.d",
    "/etc/apt/sources.list.d",
];
#[cfg(feature = "test-fixture")]
pub const REPO_ALLOWED_DIRS: [&str; 4] = [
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
