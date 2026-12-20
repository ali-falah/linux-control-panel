use super::*;

/// Look a local account up in `/etc/passwd` — by exact name match, never by
/// path arithmetic. Returns `(uid, gid, home)`.
///
/// The panel targets Fedora with the local files NSS backend, so this keeps
/// the helper dependency-free instead of linking against libc's getpwnam.
pub(crate) fn passwd_entry(username: &str) -> Option<(u32, u32, String)> {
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
pub(crate) const S_IFMT: u32 = 0o170000;
pub(crate) const S_IFDIR: u32 = 0o040000;
pub(crate) const S_IFREG: u32 = 0o100000;
pub(crate) const S_IFLNK: u32 = 0o120000;

pub(crate) fn open_dir_nofollow(dir: impl AsFd, name: &str, what: &str) -> Result<OwnedFd, String> {
    rustix::fs::openat(
        dir.as_fd(),
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| format!("lcp-admin: '{what}' is not a real directory (or is a symlink); refusing."))
}

pub(crate) fn stat_fd(fd: impl AsFd, what: &str) -> Result<Stat, String> {
    rustix::fs::fstat(fd).map_err(|_| format!("lcp-admin: could not stat {what}."))
}

/// `~/.ssh` of one account, pinned by descriptor and verified: a real
/// directory (opened no-follow), owned by the account, not group/world
/// writable. `create` enables creating it with the fixed shape when missing.
#[derive(Debug)]
pub(crate) struct SshDir {
    dir: OwnedFd,
    uid: u32,
    gid: u32,
}

pub(crate) fn verify_ssh_dir(dir: &OwnedFd, uid: u32, username: &str) -> Result<(), String> {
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
pub(crate) fn ssh_dir_open_or_create(home_fd: &OwnedFd, uid: u32, gid: u32, create: bool) -> Result<SshDir, String> {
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
pub(crate) fn unique_suffix() -> String {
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
pub(crate) fn ssh_dir_of(username: &str, create: bool) -> Result<SshDir, String> {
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
pub(crate) fn install_keys(ssh: &SshDir, content: &str) -> Result<(), String> {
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
pub(crate) fn read_keys(ssh: &SshDir) -> Result<Option<String>, String> {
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
pub(crate) fn read_user_ssh_keys_action(username: &str) -> Result<(), String> {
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
pub(crate) fn open_fixed_log(path: &str) -> Result<Option<OwnedFd>, String> {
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
pub(crate) fn read_log_tail(path: &str, lines: &mut std::collections::VecDeque<String>) -> Result<bool, String> {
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
pub(crate) fn read_audit_log_action(selector: &str) -> Result<(), String> {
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
pub(crate) fn write_user_ssh_keys_action(username: &str) -> Result<(), String> {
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
pub(crate) fn write_environment_file_action() -> Result<(), String> {
    let content = read_stdin_content(ENVIRONMENT_CONTENT_MAX as u64, "environment file")?;
    validate_environment_content(&content)?;
    if let Some(backup) = install_root_owned_file(ENVIRONMENT_PATH, &content, "environment file")? {
        println!("{backup}");
    }
    Ok(())
}

pub(crate) fn write_profile_sh_action(path: &str) -> Result<(), String> {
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
pub(crate) fn restore_profile_sh_action(path: &str, backup_path: &str) -> Result<(), String> {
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
pub(crate) fn write_repo_file_action(path: &str) -> Result<(), String> {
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
pub(crate) fn write_hosts_file_action() -> Result<(), String> {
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
pub(crate) fn install_root_owned_file(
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
pub(crate) fn create_backup_sibling(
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
