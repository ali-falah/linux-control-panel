use super::*;

/// `unit_action <verb> <unit>`: the system-scope unit actions. The shared
/// policy enforces unit-name grammar and the protected-unit rules; --user
/// actions stay unprivileged in the app.
pub(crate) fn unit_action_action(verb: &str, unit: &str) -> Result<(), String> {
    root_policy::unit_action_valid(verb, unit)?;
    if !std::path::Path::new(SYSTEMCTL_BIN).is_file() {
        return Err("lcp-admin: systemctl is not available".to_string());
    }
    run_firewall_program(SYSTEMCTL_BIN, &[verb, unit], "systemctl")
}

/// Write an already-validated systemd override path atomically with a fixed
/// 0644 root-owned file. Used both for the new content and for rollback (so a
/// rollback never touches the preserved backup).
pub(crate) fn write_systemd_override(path: &str, content: &str) -> Result<(), String> {
    let tmp = format!("{path}.tmp.{}", std::process::id());
    std::fs::write(&tmp, content)
        .map_err(|e| format!("lcp-admin: could not write {tmp} ({e})"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o644));
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("lcp-admin: could not replace {path} ({e})"));
    }
    Ok(())
}

/// `unit_create <unit>`: create `/etc/systemd/system/<unit>` with content
/// from stdin. A new unit is never allowed to overwrite an existing unit or a
/// symlink; failure to reload rolls the new file back.
pub(crate) fn unit_create_action(unit: &str) -> Result<(), String> {
    root_policy::service_unit_name_valid(unit)?;
    let content = read_stdin_content(64 * 1024, "unit file")?;
    if content.trim().is_empty() {
        return Err("lcp-admin: a new unit file must not be empty".to_string());
    }
    if content.contains('\0') {
        return Err("lcp-admin: the unit file must not contain NUL bytes".to_string());
    }
    let root = std::path::Path::new(SYSTEMD_UNIT_ROOT);
    if root
        .symlink_metadata()
        .is_ok_and(|metadata| metadata.file_type().is_symlink())
    {
        return Err("lcp-admin: refusing a symlinked systemd unit root".to_string());
    }
    let path = format!("{SYSTEMD_UNIT_ROOT}/{unit}");
    if let Ok(metadata) = std::path::Path::new(&path).symlink_metadata() {
        if metadata.file_type().is_symlink() {
            return Err(format!("lcp-admin: refusing to replace a symlinked unit: {path}"));
        }
        return Err(format!(
            "lcp-admin: the unit {path} already exists; use the override editor instead"
        ));
    }
    // Write a temporary file and hard-link it into place: link(2) fails if the
    // target already exists, which closes the check-then-rename race.
    let tmp = format!("{path}.tmp.{}", std::process::id());
    std::fs::write(&tmp, &content)
        .map_err(|e| format!("lcp-admin: could not write {tmp} ({e})"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o644));
    }
    if let Err(error) = std::fs::hard_link(&tmp, &path) {
        let _ = std::fs::remove_file(&tmp);
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            return Err(format!(
                "lcp-admin: the unit {path} already exists; use the override editor instead"
            ));
        }
        return Err(format!("lcp-admin: could not create {path} ({error})"));
    }
    let _ = std::fs::remove_file(&tmp);
    if !std::path::Path::new(SYSTEMCTL_BIN).is_file() {
        let _ = std::fs::remove_file(&path);
        return Err("lcp-admin: the unit was not created because systemctl is not available".to_string());
    }
    if let Err(reload_error) = run_firewall_program(SYSTEMCTL_BIN, &["daemon-reload"], "systemctl") {
        let removed = std::fs::remove_file(&path);
        let retry = if removed.is_ok() {
            run_firewall_program(SYSTEMCTL_BIN, &["daemon-reload"], "systemctl")
        } else {
            Err("lcp-admin: retry reload skipped because the new unit could not be removed".to_string())
        };
        let prefix = if retry.is_err() {
            "RECOVERY_REQUIRED: "
        } else {
            "lcp-admin: "
        };
        let removal_note = if removed.is_ok() {
            "the new unit was removed from disk and daemon-reload was retried"
        } else {
            "the new unit could NOT be removed from disk"
        };
        return Err(format!("{prefix}{reload_error}; {removal_note}"));
    }
    Ok(())
}

/// `unit_dropin_write <unit>`: write the fixed `<unit>.d/override.conf`
/// drop-in with content from stdin, then daemon-reload. The unit name is
/// validated, the drop-in tree is symlink-checked, and the content is bounded.
pub(crate) fn unit_dropin_write_action(unit: &str) -> Result<(), String> {
    root_policy::service_unit_name_valid(unit)?;
    let content = read_stdin_content(64 * 1024, "unit override")?;
    if content.contains('\0') {
        return Err("lcp-admin: the unit override must not contain NUL bytes".to_string());
    }
    if root_policy::service_protection_level(unit)
        .is_some_and(|level| level == "critical")
        && content.trim().is_empty()
    {
        return Err(format!(
            "lcp-admin: writing an empty override to critical system unit '{unit}' is blocked"
        ));
    }

    // systemd drop-ins live in `<unit>.d` — keep the full unit name.
    let dir = format!("{SYSTEMD_UNIT_ROOT}/{unit}.d");
    let path = format!("{dir}/override.conf");
    let root = std::path::Path::new(SYSTEMD_UNIT_ROOT);
    if root
        .symlink_metadata()
        .is_ok_and(|metadata| metadata.file_type().is_symlink())
    {
        return Err("lcp-admin: refusing a symlinked systemd unit root".to_string());
    }
    let mut current = root.to_path_buf();
    for component in format!("{unit}.d").split('/') {
        current.push(component);
        if let Ok(metadata) = current.symlink_metadata() {
            if metadata.file_type().is_symlink() {
                return Err(format!(
                    "lcp-admin: refusing a drop-in path containing a symbolic link: {}",
                    current.display()
                ));
            }
        }
    }
    if std::path::Path::new(&path)
        .symlink_metadata()
        .is_ok_and(|metadata| metadata.file_type().is_symlink())
    {
        return Err(format!("lcp-admin: refusing to write a symlinked override: {path}"));
    }
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("lcp-admin: could not create {dir} ({e})"))?;
    let previous = std::fs::read_to_string(&path).ok();
    if let Some(old) = &previous {
        let backup = format!("{path}.control-panel.bak");
        if std::path::Path::new(&backup)
            .symlink_metadata()
            .is_ok_and(|metadata| metadata.file_type().is_symlink())
        {
            return Err(format!("lcp-admin: refusing a symlinked override backup: {backup}"));
        }
        let backup_tmp = format!("{backup}.tmp.{}", std::process::id());
        std::fs::write(&backup_tmp, old)
            .map_err(|e| format!("lcp-admin: could not write {backup_tmp} ({e})"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&backup_tmp, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&backup_tmp, &backup)
            .map_err(|e| format!("lcp-admin: could not replace {backup} ({e})"))?;
    }
    write_systemd_override(&path, &content)?;
    if !std::path::Path::new(SYSTEMCTL_BIN).is_file() {
        return Err("lcp-admin: the override was written but systemctl is not available for daemon-reload".to_string());
    }
    if let Err(reload_error) = run_firewall_program(SYSTEMCTL_BIN, &["daemon-reload"], "systemctl") {
        let rollback = match &previous {
            Some(old) => write_systemd_override(&path, old),
            None => std::fs::remove_file(&path)
                .map_err(|e| format!("lcp-admin: the override could not be removed ({e})")),
        };
        let retry = if rollback.is_ok() {
            run_firewall_program(SYSTEMCTL_BIN, &["daemon-reload"], "systemctl")
        } else {
            Err("lcp-admin: retry reload skipped because the rollback failed".to_string())
        };
        let disk_state = match (&rollback, &previous) {
            (Ok(()), Some(_)) => {
                "the previous override was restored on disk".to_string()
            }
            (Ok(()), None) => {
                "the newly written override was removed from disk".to_string()
            }
            (Err(e), _) => format!("the on-disk state could not be restored: {e}"),
        };
        let reload_state = match &retry {
            Ok(()) => "a follow-up daemon-reload succeeded".to_string(),
            Err(e) => format!(
                "systemd was NOT reloaded by the retry ({e}); run the unit_daemon_reload recovery action to retry without rewriting configuration"
            ),
        };
        let prefix = if retry.is_err() {
            "RECOVERY_REQUIRED: "
        } else {
            "lcp-admin: "
        };
        return Err(format!("{prefix}{reload_error}; {disk_state}; {reload_state}"));
    }
    Ok(())
}

/// `unit_daemon_reload`: retry the fixed systemd daemon-reload without
/// rewriting any configuration. Used as the recovery path after a failed
/// rollback retry.
pub(crate) fn unit_daemon_reload_action() -> Result<(), String> {
    if !std::path::Path::new(SYSTEMCTL_BIN).is_file() {
        return Err("lcp-admin: systemctl is not available".to_string());
    }
    run_firewall_program(SYSTEMCTL_BIN, &["daemon-reload"], "systemctl")
}
