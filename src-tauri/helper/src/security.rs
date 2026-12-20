use super::*;

/// `security_service_toggle <auditd|usbguard|chronyd|systemd-timesyncd>
/// <enable|disable>`: the closed allow-list behind the Security Auditor's
/// service fixes. No arbitrary unit or systemctl verb is reachable.
pub(crate) fn security_service_toggle_action(unit: &str, verb: &str) -> Result<(), String> {
    root_policy::security_service_unit_valid(unit)?;
    root_policy::security_service_verb_valid(verb)?;
    if !std::path::Path::new(SYSTEMCTL_BIN).is_file() {
        return Err("lcp-admin: systemctl is not available".to_string());
    }
    run_firewall_program(SYSTEMCTL_BIN, &[verb, "--now", unit], "systemctl")
}

/// `security_ctrl_alt_del <mask|unmask>`: only the fixed reboot target.
pub(crate) fn security_ctrl_alt_del_action(verb: &str) -> Result<(), String> {
    root_policy::ctrl_alt_del_verb_valid(verb)?;
    if !std::path::Path::new(SYSTEMCTL_BIN).is_file() {
        return Err("lcp-admin: systemctl is not available".to_string());
    }
    run_firewall_program(SYSTEMCTL_BIN, &[verb, "ctrl-alt-del.target"], "systemctl")
}

/// `security_ssh_param <param> <value>`: edit the one SSH hardening parameter
/// with a backup, validate the resulting sshd config, then reload.
pub(crate) fn security_ssh_param_action(param: &str, value: &str) -> Result<(), String> {
    root_policy::security_ssh_param_valid(param, value)?;
    let rel = "ssh/sshd_config";
    let original = security_read_file(rel)?;
    rewrite_settings(rel, &[param], &[(param, value)])?;
    let Some(sshd) = sshd_bin() else {
        security_restore_file(rel, &original)?;
        return Err("lcp-admin: sshd is not available".to_string());
    };
    let cfg = security_path(rel);
    if !command_succeeds(sshd, &["-t", "-f", &cfg]) {
        security_restore_file(rel, &original)?;
        return Err("lcp-admin: the edited SSH configuration did not pass sshd -t; it was restored".to_string());
    }
    // Verify the effective value, like the previous flow: another included
    // config can override the edited line, and success must not be claimed.
    let effective = match trusted_program(sshd)
        .and_then(|sshd| {
            std::process::Command::new(sshd)
                .args(["-T", "-f", &cfg])
                .output()
                .map_err(|e| format!("lcp-admin: sshd -T could not be started ({e})"))
        })
    {
        Ok(output) => output,
        Err(e) => {
            security_restore_file(rel, &original)?;
            return Err(format!("lcp-admin: {e}; the edit was restored"));
        }
    };
    let text = String::from_utf8_lossy(&effective.stdout);
    let matched = text.lines().any(|line| {
        let mut parts = line.split_whitespace();
        let Some(name) = parts.next() else { return false };
        if !name.eq_ignore_ascii_case(param) {
            return false;
        }
        let actual = parts.next().unwrap_or("");
        let equivalent_grace = param == "LoginGraceTime"
            && ((value == "60" && (actual == "1m" || actual == "60"))
                || (value == "120" && (actual == "2m" || actual == "120")));
        actual == value || equivalent_grace
    });
    if !effective.status.success() || !matched {
        security_restore_file(rel, &original)?;
        return Err(
            "lcp-admin: the requested SSH setting is overridden by another configuration file; no change was kept".to_string(),
        );
    }
    reload_ssh(false)
}

/// `security_kernel_param <key> <value>`: persist one allow-listed sysctl key
/// and apply it live; the file is written before the live change, like the
/// previous flow.
pub(crate) fn security_kernel_param_action(key: &str, value: &str) -> Result<(), String> {
    root_policy::security_kernel_param_valid(key, value)?;
    let Some(sysctl) = sysctl_bin() else {
        return Err("lcp-admin: sysctl is not available".to_string());
    };
    let assignment = format!("{key}={value}");
    // Apply the runtime value FIRST: if the kernel rejects it, no persistent
    // file is left behind claiming a setting that was never accepted.
    run_firewall_program(sysctl, &["-w", &assignment], "sysctl")?;
    let rel = "sysctl.d/99-hardening.conf";
    let persisted_value = format!("= {value}");
    if let Err(error) = rewrite_settings(rel, &[key], &[(key, persisted_value.as_str())]) {
        return Err(format!(
            "{error}; the runtime value was applied but the persistent configuration was not updated"
        ));
    }
    let file = security_path(rel);
    run_firewall_program(sysctl, &["-p", &file], "sysctl")
}

/// `security_lock_account [username]`: lock the named account, or every account
/// whose shadow password field is empty.
pub(crate) fn security_lock_account_action(username: Option<&str>) -> Result<(), String> {
    if let Some(user) = username {
        root_policy::user_account_name_valid(user)?;
        if root_policy::is_protected_system_user(user) {
            return Err(format!(
                "lcp-admin: '{user}' is a vital system or administrative account and cannot be locked"
            ));
        }
    }
    let passwd = require_user_tool(4, "passwd")?;
    let users: Vec<String> = match username {
        Some(user) => vec![user.to_string()],
        None => {
            let shadow = security_read_file("shadow")?;
            shadow
                .lines()
                .filter_map(|line| {
                    let mut parts = line.split(':');
                    let name = parts.next().unwrap_or("");
                    let password = parts.next().unwrap_or("");
                    (password.is_empty()
                        && !name.is_empty()
                        && root_policy::user_account_name_valid(name).is_ok()
                        && !root_policy::is_protected_system_user(name))
                        .then(|| name.to_string())
                })
                .collect()
        }
    };
    if users.is_empty() {
        return Err("lcp-admin: no accounts with empty passwords were found".to_string());
    }
    for user in &users {
        run_user_program(passwd, &["-l", "--", user], "passwd")?;
    }
    Ok(())
}

/// `security_apply <operation>`: the closed set of file/service hardening
/// operations from the Security Auditor. No path, unit or content is supplied
/// by the caller.
pub(crate) fn security_apply_action(op: &str) -> Result<(), String> {
    root_policy::security_apply_op_valid(op)?;
    match op {
        "password_policy" => {
            rewrite_settings(
                "login.defs",
                &["PASS_MAX_DAYS", "PASS_MIN_LEN"],
                &[("PASS_MAX_DAYS", "90"), ("PASS_MIN_LEN", "12")],
            )
        }
        "tmp_sticky_on" | "tmp_sticky_off" => {
            let enable = op == "tmp_sticky_on";
            let mode = if enable { 0o1777 } else { 0o777 };
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                SECURITY_TMP_DIR,
                std::fs::Permissions::from_mode(mode),
            )
            .map_err(|e| format!("lcp-admin: could not change {SECURITY_TMP_DIR} permissions ({e})"))?;
            if enable {
                security_write_file("tmpfiles.d/tmp-sticky.conf", "D /tmp 1777 root root -\n")
            } else {
                security_remove_file("tmpfiles.d/tmp-sticky.conf")
            }
        }
        "passwd_perms" => {
            let path = security_path("passwd");
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))
                .map_err(|e| format!("lcp-admin: could not chmod {path} ({e})"))?;
            security_ensure_root_owner(&path)
        }
        "shadow_perms" => {
            let path = security_path("shadow");
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000))
                .map_err(|e| format!("lcp-admin: could not chmod {path} ({e})"))?;
            security_ensure_root_owner(&path)
        }
        "pam_faillock_on" => {
            security_write_file(
                "security/faillock.conf.d/50-hardening.conf",
                "deny = 5\nunlock_time = 900\nfail_interval = 900\n",
            )?;
            if let Some(authselect) = authselect_bin() {
                let authselect = trusted_program(authselect)?;
                let status = std::process::Command::new(authselect)
                    .args(["enable-feature", "with-faillock"])
                    .status()
                    .map_err(|e| format!("lcp-admin: authselect could not be started ({e})"))?;
                if !status.success() {
                    return Err(
                        "lcp-admin: the faillock policy file was written but authselect could not enable the feature"
                            .to_string(),
                    );
                }
            }
            Ok(())
        }
        "pam_faillock_off" => {
            security_remove_file("security/faillock.conf.d/50-hardening.conf")?;
            if let Some(authselect) = authselect_bin() {
                let authselect = trusted_program(authselect)?;
                let status = std::process::Command::new(authselect)
                    .args(["disable-feature", "with-faillock"])
                    .status()
                    .map_err(|e| format!("lcp-admin: authselect could not be started ({e})"))?;
                if !status.success() {
                    return Err(
                        "lcp-admin: the faillock policy file was removed but authselect could not disable the feature"
                            .to_string(),
                    );
                }
            }
            Ok(())
        }
        "umask_on" | "umask_off" => {
            let value = if op == "umask_on" { "027" } else { "022" };
            rewrite_settings("login.defs", &["UMASK"], &[("UMASK", value)])
        }
        "ssh_idle_on" => {
            security_write_file(
                "ssh/sshd_config.d/50-idle-timeout.conf",
                "ClientAliveInterval 300\nClientAliveCountMax 3\n",
            )?;
            let _ = reload_ssh(false);
            Ok(())
        }
        "ssh_idle_off" => {
            security_remove_file("ssh/sshd_config.d/50-idle-timeout.conf")?;
            let _ = reload_ssh(false);
            Ok(())
        }
        "blacklist_fs_on" => security_write_file(
            "modprobe.d/disable-unused-fs.conf",
            "install cramfs /bin/true\ninstall freevxfs /bin/true\ninstall hfs /bin/true\ninstall hfsplus /bin/true\ninstall jffs2 /bin/true\ninstall udf /bin/true\n",
        ),
        "blacklist_fs_off" => security_remove_file("modprobe.d/disable-unused-fs.conf"),
        "legal_banner_on" => {
            let banner = "Authorized uses only. All activity may be monitored and reported.\n";
            security_write_file("issue", banner)?;
            security_write_file("issue.net", banner)?;
            security_write_file("ssh/sshd_config.d/50-banner.conf", "Banner /etc/issue.net\n")?;
            let _ = reload_ssh(false);
            Ok(())
        }
        "legal_banner_off" => {
            security_remove_file("ssh/sshd_config.d/50-banner.conf")?;
            let _ = reload_ssh(false);
            Ok(())
        }
        other => Err(format!("lcp-admin: unsupported security operation: {other}")),
    }
}

/// `audit_setup`: install and load the fixed auditd rule set. No operands.
pub(crate) fn audit_setup_action() -> Result<(), String> {
    if resolve_root_program("auditctl").is_none() {
        if let Some(dnf) = resolve_root_program("dnf") {
            run_firewall_program(&dnf, &["install", "-y", "audit"], "dnf")?;
        } else if let Some(apt) = resolve_root_program("apt-get") {
            run_firewall_program(&apt, &["update"], "apt-get")?;
            run_firewall_program(&apt, &["install", "-y", "auditd"], "apt-get")?;
        } else {
            return Err(
                "lcp-admin: auditctl is not installed and no supported package manager was found"
                    .to_string(),
            );
        }
        if resolve_root_program("auditctl").is_none() {
            return Err("lcp-admin: the audit package did not provide auditctl".to_string());
        }
    }

    let rules_dir = std::path::Path::new("/etc/audit/rules.d");
    if std::fs::symlink_metadata(rules_dir)
        .is_ok_and(|metadata| metadata.file_type().is_symlink())
    {
        return Err("lcp-admin: refusing a symlinked audit rules directory".to_string());
    }
    std::fs::create_dir_all(rules_dir)
        .map_err(|e| format!("lcp-admin: could not create the audit rules directory ({e})"))?;
    let rules_path = rules_dir.join("99-control-panel.rules");
    if std::fs::symlink_metadata(&rules_path)
        .is_ok_and(|metadata| metadata.file_type().is_symlink())
    {
        return Err("lcp-admin: refusing to replace a symlinked audit rules file".to_string());
    }
    let tmp = rules_dir.join(format!("99-control-panel.rules.tmp.{}", std::process::id()));
    let content = "-a always,exit -F arch=b64 -S execve -k cmd_audit\n\
-w /etc/passwd -p wa -k identity\n\
-w /etc/sudoers -p wa -k sudoers_change\n\
-w /etc/sysctl.d/ -p wa -k sysctl_tamper\n";
    std::fs::write(&tmp, content)
        .map_err(|e| format!("lcp-admin: could not write the audit rules ({e})"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o640));
    }
    if let Err(e) = std::fs::rename(&tmp, &rules_path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("lcp-admin: could not install the audit rules ({e})"));
    }

    let augenrules = resolve_root_program("augenrules")
        .ok_or_else(|| "lcp-admin: augenrules is not available; install the audit package".to_string())?;
    run_firewall_program(&augenrules, &["--load"], "augenrules")?;

    if !std::path::Path::new(SYSTEMCTL_BIN).is_file() {
        return Err("lcp-admin: systemctl is not available".to_string());
    }
    if run_firewall_program(SYSTEMCTL_BIN, &["enable", "--now", "auditd"], "systemctl").is_err() {
        run_firewall_program(SYSTEMCTL_BIN, &["restart", "auditd"], "systemctl")?;
    }
    Ok(())
}
