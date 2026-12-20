use super::*;

/// Run a user/group tool and format a consistent error. All arguments were
/// validated before this point; the exact argv is passed without a shell.
pub(crate) fn run_user_program(program: &str, args: &[&str], label: &str) -> Result<(), String> {
    let program = trusted_program(program)?;
    let output = std::process::Command::new(&program)
        .args(args)
        .output()
        .map_err(|e| format!("lcp-admin: {label} could not be started ({e})"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let detail = if stderr.is_empty() { stdout } else { stderr };
    if detail.is_empty() {
        Err(format!("lcp-admin: {label} failed with exit status {}", output.status))
    } else {
        Err(format!("lcp-admin: {label} failed: {detail}"))
    }
}

/// Validate a constructed argv against the shared per-program policy.
pub(crate) fn ensure_user_argv(program: &str, argv: &[String]) -> Result<(), String> {
    root_policy::ensure_arguments_for_program(program, argv)
}

pub(crate) fn admin_group_name() -> &'static str {
    if let Ok(content) = std::fs::read_to_string("/etc/group") {
        for line in content.lines() {
            if line.starts_with("sudo:") || line.starts_with("wheel:") {
                return if line.starts_with("sudo:") { "sudo" } else { "wheel" };
            }
        }
    }
    "wheel"
}

/// `user_add <username> [fullname]`.
pub(crate) fn user_add_action(username: &str, fullname: Option<&str>) -> Result<(), String> {
    root_policy::user_account_name_valid(username)?;
    let program = require_user_tool(0, "useradd")?;
    let mut argv: Vec<String> = vec!["-m".to_string()];
    if let Some(fullname) = fullname {
        root_policy::user_fullname_valid(fullname)?;
        argv.push("-c".to_string());
        argv.push(fullname.to_string());
    }
    argv.push(username.to_string());
    ensure_user_argv(program, &argv)?;
    let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
    run_user_program(program, &refs, "useradd")
}

/// `user_delete <username> [remove-home]`.
pub(crate) fn user_delete_action(username: &str, remove_home: bool) -> Result<(), String> {
    root_policy::user_account_name_valid(username)?;
    if root_policy::is_protected_system_user(username) {
        return Err(format!(
            "lcp-admin: '{username}' is a vital system account and cannot be deleted"
        ));
    }
    let program = require_user_tool(1, "userdel")?;
    let mut argv: Vec<String> = vec!["--force".to_string()];
    if remove_home {
        argv.push("--remove".to_string());
    }
    argv.push(username.to_string());
    ensure_user_argv(program, &argv)?;
    let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
    run_user_program(program, &refs, "userdel")
}

/// `user_set_password <username>` with the password supplied on stdin.
pub(crate) fn user_set_password_action(username: &str) -> Result<(), String> {
    root_policy::user_account_name_valid(username)?;
    if root_policy::is_protected_system_user(username) {
        return Err(format!(
            "lcp-admin: '{username}' is a vital system account; changing its password is blocked"
        ));
    }
    let password = read_stdin_content(4096, "password")?;
    root_policy::user_password_valid(&password)?;
    let program = trusted_program(require_user_tool(5, "chpasswd")?)?;
    let input = format!("{username}:{password}\n");
    use std::io::Write;
    let mut child = std::process::Command::new(program)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("lcp-admin: chpasswd could not be started ({e})"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(input.as_bytes())
            .map_err(|e| format!("lcp-admin: chpasswd input could not be written ({e})"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("lcp-admin: chpasswd did not complete ({e})"))?;
    if !output.status.success() {
        return Err(format!(
            "lcp-admin: chpasswd failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

/// `user_toggle_sudo <username> <grant|revoke>`.
pub(crate) fn user_toggle_sudo_action(username: &str, grant: bool) -> Result<(), String> {
    root_policy::user_account_name_valid(username)?;
    let group = admin_group_name();
    if grant {
        let program = require_user_tool(2, "usermod")?;
        let argv: Vec<String> = vec![
            "-aG".to_string(),
            group.to_string(),
            username.to_string(),
        ];
        ensure_user_argv(program, &argv)?;
        let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
        run_user_program(program, &refs, "usermod")
    } else {
        let program = require_user_tool(3, "gpasswd")?;
        let argv: Vec<String> = vec![
            "-d".to_string(),
            username.to_string(),
            group.to_string(),
        ];
        run_user_program(program, &argv.iter().map(String::as_str).collect::<Vec<_>>(), "gpasswd")
    }
}

/// `user_modify_group <username> <groupname> <add|remove>`.
pub(crate) fn user_modify_group_action(username: &str, groupname: &str, add: bool) -> Result<(), String> {
    root_policy::user_account_name_valid(username)?;
    root_policy::group_name_valid(groupname)?;
    if add {
        let program = require_user_tool(2, "usermod")?;
        let argv: Vec<String> = vec![
            "-aG".to_string(),
            groupname.to_string(),
            username.to_string(),
        ];
        ensure_user_argv(program, &argv)?;
        let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
        run_user_program(program, &refs, "usermod")
    } else {
        let program = require_user_tool(3, "gpasswd")?;
        let argv: Vec<String> = vec![
            "-d".to_string(),
            username.to_string(),
            groupname.to_string(),
        ];
        run_user_program(program, &argv.iter().map(String::as_str).collect::<Vec<_>>(), "gpasswd")
    }
}

/// `group_manage <add|delete> <groupname>`.
pub(crate) fn group_manage_action(verb: &str, groupname: &str) -> Result<(), String> {
    root_policy::group_name_valid(groupname)?;
    if verb == "delete" && root_policy::is_protected_admin_group(groupname) {
        return Err(format!(
            "lcp-admin: '{groupname}' is an essential system-administration group and cannot be deleted"
        ));
    }
    let (index, program_name) = match verb {
        "add" => (6, "groupadd"),
        "delete" => (7, "groupdel"),
        other => {
            return Err(format!(
                "lcp-admin: the group verb must be add or delete, got: {other}"
            ))
        }
    };
    let program = require_user_tool(index, program_name)?;
    let argv: Vec<String> = vec![groupname.to_string()];
    ensure_user_argv(program, &argv)?;
    run_user_program(program, &[groupname], program_name)
}

/// `user_lock <username> <lock|unlock>`.
pub(crate) fn user_lock_action(username: &str, lock: bool) -> Result<(), String> {
    root_policy::user_account_name_valid(username)?;
    if root_policy::is_protected_system_user(username) {
        return Err(format!(
            "lcp-admin: '{username}' is a vital system account and cannot be locked or unlocked"
        ));
    }
    let program = require_user_tool(4, "passwd")?;
    run_user_program(
        program,
        &[if lock { "-l" } else { "-u" }, username],
        "passwd",
    )
}

/// UID of the process that invoked the helper. `pkexec` sets PKEXEC_UID; a
/// sudo invocation sets SUDO_UID. This value never comes from the action's
/// argv, so a direct helper caller cannot claim to be someone else.
pub(crate) fn invoking_uid() -> Option<u32> {
    for name in ["PKEXEC_UID", "SUDO_UID"] {
        if let Ok(value) = std::env::var(name) {
            if let Ok(uid) = value.trim().parse::<u32>() {
                return Some(uid);
            }
        }
    }
    None
}

/// Owner UID of a login session, resolved by loginctl (authoritative).
pub(crate) fn session_owner_uid(program: &str, session_id: &str) -> Result<u32, String> {
    let program = trusted_program(program)?;
    let output = std::process::Command::new(program)
        .args(["show-session", session_id, "-p", "User", "--value"])
        .output()
        .map_err(|e| format!("lcp-admin: loginctl could not be started ({e})"))?;
    if !output.status.success() {
        return Err(format!(
            "lcp-admin: the owner of session {session_id} could not be determined: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<u32>()
        .map_err(|_| {
            format!(
                "lcp-admin: the owner of session {session_id} could not be determined (unexpected loginctl output)"
            )
        })
}

/// `session_kill <session-id>`. The invoking user's own session is never
/// terminated; the owner is read from loginctl, not from the caller.
pub(crate) fn session_kill_action(session_id: &str) -> Result<(), String> {
    root_policy::login_session_id_valid(session_id)?;
    let program = require_user_tool(8, "loginctl")?;
    let caller = invoking_uid().ok_or_else(|| {
        "lcp-admin: the invoking user could not be determined; refusing to terminate a session"
            .to_string()
    })?;
    let owner = session_owner_uid(program, session_id)?;
    if owner == caller {
        return Err(format!(
            "lcp-admin: session {session_id} belongs to the invoking user; refusing to terminate your own session"
        ));
    }
    let argv: Vec<String> = vec!["kill-session".to_string(), session_id.to_string()];
    ensure_user_argv(program, &argv)?;
    let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
    run_user_program(program, &refs, "loginctl")
}
