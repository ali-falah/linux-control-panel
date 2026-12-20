use std::ffi::OsStr;
use std::process::{Child, Output, Stdio};

// ─── Centralised privilege escalation ─────────────────────────────────────────
//
// Every privileged step of the app goes through this module. The rules are:
//
//  * the app NEVER handles a password unless the user explicitly typed it into
//    the app's own prompt (PolicyKit keeps the password in the desktop agent),
//  * a password is only ever piped into `sudo`'s stdin — never an argument,
//    never an environment variable, never a log line,
//  * only programs from a fixed allow list may run as root, so the frontend
//    can never turn the app into "run this as root",
//  * the program is verified to be a root owned binary that no other user can
//    modify, so a user writable copy can never be executed with root rights,
//  * no shell is involved: a privileged call is always a program plus a
//    validated argument vector,
//  * no `pkexec` call is even started while admin mode is off — the status
//    bar's toggle (backed by the real PolicyKit state) is the only way to
//    turn it on, so a privileged step can never raise a prompt uninvited.
//    The single exception is the helper's own bootstrap actions
//    (`admin_keep`, `install_polkit_rule`): they are what makes turning it on
//    possible, and neither can run anything but the panel's fixed rule.

pub use crate::utils::root_policy::{
    ensure_arguments_for_program, ensure_no_shell_escape, ensure_program_allowed,
    ensure_repo_file_content, ensure_repo_file_path, ensure_safe_arguments, ensure_safe_operand,
    resolve_root_program, verify_trusted_binary, validate_profile_sh_content,
    validate_profile_sh_path, ALLOWED_ROOT_PROGRAMS, ENVIRONMENT_PATH, HOSTS_FILE,
};

use crate::commands::admin::AdminModeState;

/// The message shown when a privileged action is attempted while admin mode is
/// off. The call is refused before anything is started, so no prompt can
/// appear uninvited.
pub const ADMIN_MODE_OFF_MESSAGE: &str =
    "Admin mode is off — turn it on in the status bar to continue";

/// The last real PolicyKit snapshot and when it was taken. The status bar's
/// five-second poll feeds it; the gate reuses it and re-reads only when it is
/// older than `ADMIN_STATE_MAX_AGE`, so a burst of calls can not hammer
/// pkcheck.
static ADMIN_STATE: std::sync::Mutex<Option<(std::time::Instant, AdminModeState)>> =
    std::sync::Mutex::new(None);

/// How long a snapshot may be reused before the gate asks PolicyKit again.
const ADMIN_STATE_MAX_AGE: std::time::Duration = std::time::Duration::from_secs(2);

/// Record a real PolicyKit reading: it becomes the snapshot the gate reuses.
pub(crate) fn record_admin_state(state: &AdminModeState) {
    if let Ok(mut guard) = ADMIN_STATE.lock() {
        *guard = Some((std::time::Instant::now(), state.clone()));
    }
}

/// The real admin state, from the last snapshot when it is fresh enough.
pub fn admin_state() -> AdminModeState {
    if let Ok(guard) = ADMIN_STATE.lock() {
        if let Some((at, state)) = guard.as_ref() {
            if at.elapsed() < ADMIN_STATE_MAX_AGE {
                return state.clone();
            }
        }
    }
    refresh_admin_state()
}

/// Read the real state now. Used after a call that may have changed it.
pub fn refresh_admin_state() -> AdminModeState {
    crate::commands::admin::read_admin_mode_state()
}

/// Whether this is a bootstrap call that must be allowed while admin mode is
/// off, because it is what makes turning admin mode on possible at all:
///
///  * `admin_keep` — inert; it opens nothing and only exits 0 after taking the
///    kept authorisation.
///  * `install_polkit_rule` — writes only the panel's own fixed rules.d text
///    (the helper verifies it byte for byte). On a source checkout or an
///    AppImage nothing else installs that rule, and without it PolicyKit keeps
///    no authorisation at all — so refusing this call while OFF would leave
///    admin mode permanently unreachable.
///
/// Both take no path, no command and no free-form data, so the strongest thing
/// they can do is "the root owned helper may run as root" — exactly what the
/// rule grants deliberately.
fn raises_admin_authorisation(program: &str, args: &[String]) -> bool {
    // Two call shapes reach here: the resolved helper directly
    // (`lcp-admin admin_keep`) and the command wrapper
    // (`pkexec /usr/bin/lcp-admin admin_keep`).
    let (target, rest) = if program == "pkexec" {
        match args.split_first() {
            Some((first, rest)) => (first.as_str(), rest),
            None => return false,
        }
    } else {
        (program, args)
    };
    if !std::path::Path::new(target)
        .file_name()
        .is_some_and(|name| name == "lcp-admin")
    {
        return false;
    }
    match rest {
        [action] => action.as_str() == "admin_keep" || action.as_str() == "install_polkit_rule",
        _ => false,
    }
}

/// Refuse a privileged call while admin mode is off, before anything is
/// started. A state that can not be read fails closed: the specific error is
/// returned instead of claiming ON or raising a prompt.
fn ensure_admin_mode(program: &str, args: &[String]) -> Result<(), String> {
    if raises_admin_authorisation(program, args) {
        return Ok(());
    }
    let state = admin_state();
    if state.on {
        Ok(())
    } else {
        Err(state.error.unwrap_or_else(|| ADMIN_MODE_OFF_MESSAGE.to_string()))
    }
}

fn permission_denied(message: String) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::PermissionDenied, message)
}

#[cfg(test)]
static SPAWN_ATTEMPTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Test-only spy: proves a refused call never reached the kernel.
fn note_spawn_attempt() {
    #[cfg(test)]
    SPAWN_ATTEMPTS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

/// Test-only: inject a snapshot instead of querying the host's PolicyKit.
/// The snapshot is cleared when the guard drops, and the lock keeps the tests
/// that manipulate it from overwriting each other.
#[cfg(test)]
fn cache_admin_state_for_test(state: AdminModeState) -> AdminStateGuard {
    let lock = ADMIN_STATE_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Ok(mut guard) = ADMIN_STATE.lock() {
        *guard = Some((std::time::Instant::now(), state));
    }
    AdminStateGuard(lock)
}

#[cfg(test)]
static ADMIN_STATE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
struct AdminStateGuard(#[allow(dead_code)] std::sync::MutexGuard<'static, ()>);

#[cfg(test)]
impl Drop for AdminStateGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = ADMIN_STATE.lock() {
            *guard = None;
        }
    }
}

/// Write a privileged call to the application log — the exact command that
/// ran is needed when something goes wrong.
fn log_privileged_call(args: &[String]) {
    crate::log_to_file("INFO", &format!("privileged call: {}", args.join(" ")));
}

/// How a privileged step authenticates the user.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RootAuth {
    /// PolicyKit agent (`pkexec`). The desktop agent collects the password and
    /// hands it to the privileged program directly — the app never sees it.
    Polkit,
    /// `sudo` with a password the user typed into the app. The password is
    /// piped into sudo's stdin, never passed as an argument.
    SudoPassword(String),
}

impl RootAuth {
    /// The password, if this authentication method uses one.
    pub fn password(&self) -> Option<&str> {
        match self {
            RootAuth::SudoPassword(password) => Some(password.as_str()),
            RootAuth::Polkit => None,
        }
    }
}

/// Build the privileged command for `program`.
///
/// * `RootAuth::Polkit` → `pkexec -- <program> <args>`
/// * `RootAuth::SudoPassword` → `sudo -S -p "" -- <program> <args>`
///
/// The command is returned together with the password that has to be written
/// to its stdin (if any). The password is never part of the argument list.
pub fn build_privileged_command(
    program: &str,
    args: &[String],
    auth: &RootAuth,
) -> Result<(std::process::Command, Option<String>), String> {
    if matches!(auth, RootAuth::Polkit) {
        ensure_admin_mode(program, args)?;
    }
    ensure_program_allowed(program)?;
    ensure_no_shell_escape(program, args)?;
    ensure_safe_arguments(args)?;
    verify_trusted_binary(program)?;
    // NOTE: the per-program argument policy is enforced inside
    // `privileged_argv` (the single place the final argv is built).

    let argv = privileged_argv(program, args, auth)?;
    let mut cmd = std::process::Command::new(&argv[0]);
    cmd.args(&argv[1..]);
    Ok((cmd, auth.password().map(|password| password.to_string())))
}

/// The absolute path of pkexec.
fn pkexec_path() -> String {
    resolve_root_program("pkexec").unwrap_or_else(|| String::from("/usr/bin/pkexec"))
}

/// The full argument vector for a privileged call.
///
/// * `RootAuth::Polkit` -> `pkexec -- <program> <args>`
/// * `RootAuth::SudoPassword` -> `sudo -S -p "" -- <program> <args>`
pub fn privileged_argv(
    program: &str,
    args: &[String],
    auth: &RootAuth,
) -> Result<Vec<String>, String> {
    privileged_argv_with_helper(program, args, auth, privileged_helper_for_call())
}

/// Test-only deterministic helper path. The real host install state must not
/// change the shape of the argv the unit tests assert.
#[cfg(test)]
fn privileged_helper_for_call() -> Option<&'static str> {
    Some("/usr/bin/lcp-admin")
}

#[cfg(not(test))]
fn privileged_helper_for_call() -> Option<&'static str> {
    crate::commands::admin::installed_helper_path()
}

/// The argument vector for a privileged call with an explicit helper choice.
///
/// A `None` helper means a generic program would have to run under pkexec
/// directly. That fallback is refused: the helper is the only authorised root
/// target, so a missing helper is a hard error rather than a silent
/// degradation to a generic root channel.
fn privileged_argv_with_helper(
    program: &str,
    args: &[String],
    auth: &RootAuth,
    helper: Option<&str>,
) -> Result<Vec<String>, String> {
    ensure_program_allowed(program)?;
    ensure_no_shell_escape(program, args)?;
    ensure_safe_arguments(args)?;
    // the per-program argument policy: same rules the helper enforces
    ensure_arguments_for_program(program, args)?;
    verify_trusted_binary(program)?;

    let mut argv: Vec<String> = Vec::new();
    match auth {
        RootAuth::Polkit => {
            // A missing, stale or weakened installed policy changes the
            // authorization boundary; refuse before pkexec is even started.
            // Unit tests exercise the policy parser separately.
            #[cfg(not(test))]
            crate::utils::root_policy::verify_installed_polkit_policy()?;

            // NOTE: pkexec does not understand the "--" separator — it would
            // try to execute a program called "--". The program is passed as an
            // absolute path, so there is nothing to disambiguate.
            // pkexec itself is addressed by its absolute path as well, so the
            // call does not depend on the PATH of the desktop session. The
            // resolved agent binary is verified before it is started.
            let pkexec = pkexec_path();
            verify_trusted_binary(&pkexec)?;
            argv.push(pkexec.clone());
            if program.ends_with("/lcp-admin") {
                // named action on the helper itself: the helper is the pkexec
                // target, so there is no program argument — the action and its
                // parameters follow directly (their policy is
                // `ensure_arguments_for_program`'s check_helper_action).
                return Ok(vec![pkexec, program.to_string()]
                    .into_iter()
                    .chain(args.iter().cloned())
                    .collect());
            }
            // Generic programs are never run under pkexec directly. The root
            // owned helper is the only authorised target; it re-validates the
            // program and arguments and then runs it as root.
            let Some(helper) = helper else {
                return Err(
                    "The administrator helper is not installed; refusing to run a generic \
                     privileged program. Install the package or the root-owned helper first."
                        .to_string(),
                );
            };
            argv.push(helper.to_string());
        }
        RootAuth::SudoPassword(_) => {
            // `-S` reads the password from stdin, an empty prompt suppresses
            // sudo's own prompt, `--` ends sudo's option parsing. The helper
            // is still the only target: sudo authenticates, then the helper
            // re-validates and executes the requested program. There is no
            // direct sudo-to-generic-program route.
            let sudo = resolve_root_program("sudo").ok_or_else(|| {
                "sudo was not found on this system; refusing a generic privileged program."
                    .to_string()
            })?;
            verify_trusted_binary(&sudo)?;
            argv.push(sudo);
            argv.push(String::from("-S"));
            argv.push(String::from("-p"));
            argv.push(String::new());
            argv.push(String::from("--"));
            let Some(helper) = helper else {
                return Err(
                    "The administrator helper is not installed; refusing to run a generic \
                     privileged program. Install the package or the root-owned helper first."
                        .to_string(),
                );
            };
            argv.push(helper.to_string());
        }
    }
    argv.push(program.to_string());
    argv.extend(args.iter().cloned());
    Ok(argv)
}

/// Build the privileged command for `program` (async variant).
pub fn build_privileged_tokio_command(
    program: &str,
    args: &[String],
    auth: &RootAuth,
) -> Result<(::tokio::process::Command, Option<String>), String> {
    if matches!(auth, RootAuth::Polkit) {
        ensure_admin_mode(program, args)?;
    }
    let argv = privileged_argv(program, args, auth)?;
    let mut cmd = ::tokio::process::Command::new(&argv[0]);
    cmd.args(&argv[1..]);
    Ok((cmd, auth.password().map(|password| password.to_string())))
}

/// Hard wall-clock limit for a single privileged action. Firewall, Nginx,
/// user, network-manager and every other helper call runs through the runners
/// below; none may hold the app (or an authorisation) forever.
const PRIVILEGED_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// Upper bound on the stdout/stderr kept from one privileged call. Everything
/// past this is still read and discarded, so a chatty child never blocks on a
/// full pipe.
const MAX_CAPTURED_OUTPUT: usize = 8 * 1024 * 1024;

/// The one marker line appended when a stream is cut at `MAX_CAPTURED_OUTPUT`,
/// so a caller is never silently handed partial text.
const OUTPUT_TRUNCATED_MARKER: &[u8] = b"\n[output truncated at 8 MiB]\n";

/// Read one pipe, keeping at most `MAX_CAPTURED_OUTPUT` bytes. The rest is
/// still read and discarded so the child can never block on a full pipe.
async fn read_capped<R>(reader: Option<R>) -> std::io::Result<Vec<u8>>
where
    R: ::tokio::io::AsyncRead + Unpin,
{
    use ::tokio::io::AsyncReadExt;

    let Some(mut reader) = reader else {
        return Ok(Vec::new());
    };
    let mut captured: Vec<u8> = Vec::new();
    let mut truncated = false;
    let mut buf = [0u8; 8192];
    loop {
        let read = reader.read(&mut buf).await?;
        if read == 0 {
            break;
        }
        if captured.len() >= MAX_CAPTURED_OUTPUT {
            truncated = true;
            continue;
        }
        let take = (MAX_CAPTURED_OUTPUT - captured.len()).min(read);
        captured.extend_from_slice(&buf[..take]);
        if take < read {
            truncated = true;
        }
    }
    if truncated {
        captured.extend_from_slice(OUTPUT_TRUNCATED_MARKER);
    }
    Ok(captured)
}

/// Wait for a spawned privileged child under `PRIVILEGED_TIMEOUT`, capturing a
/// bounded amount of stdout/stderr. On expiry the child is killed (its
/// `kill_on_drop` also covers the drop path) and an error naming the program is
/// returned; no orphan is left behind.
async fn wait_with_bounded_output(
    mut child: ::tokio::process::Child,
    program: &str,
) -> Result<Output, String> {
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let collect = async {
        let (status, stdout, stderr) =
            ::tokio::join!(child.wait(), read_capped(stdout), read_capped(stderr));
        Ok::<Output, std::io::Error>(Output {
            status: status?,
            stdout: stdout?,
            stderr: stderr?,
        })
    };

    match ::tokio::time::timeout(PRIVILEGED_TIMEOUT, collect).await {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(e)) => Err(format!("Failed to run {program} with administrator rights: {e}")),
        Err(_) => {
            // The direct child is only the pkexec/sudo launcher. Both privileged
            // commands are spawned in their own process group, so kill the whole
            // group first; otherwise the helper it started keeps running with
            // root rights after the launcher dies. child.kill()/wait() stay as a
            // fallback and reap the child.
            if let Some(pid) = child.id() {
                // SAFETY: the child was spawned with process_group(0), so its
                // pid is also its process group id; SIGKILL to that group only
                // reaches this app's own privileged call.
                unsafe {
                    libc::kill(-(pid as i32), libc::SIGKILL);
                }
            }
            let _ = child.kill().await;
            let _ = child.wait().await;
            Err(format!(
                "Privileged action timed out after 10 minutes: {program}"
            ))
        }
    }
}

/// Run a privileged program and capture its output.
///
/// The password (if any) is written to the program's stdin and the stdin is
/// closed afterwards, so it can never be read by the program itself.
pub async fn run_privileged_output(
    program: &str,
    args: &[String],
    auth: &RootAuth,
) -> Result<std::process::Output, String> {
    use ::tokio::io::AsyncWriteExt;

    let (mut cmd, password) = build_privileged_tokio_command(program, args, auth)?;
    cmd.kill_on_drop(true);
    // A timed-out call must kill the helper, not just the launcher; the whole
    // tree shares this process group (see wait_with_bounded_output).
    cmd.process_group(0);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    if password.is_some() {
        cmd.stdin(Stdio::piped());
    }

    note_spawn_attempt();
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start {program} with administrator rights: {e}"))?;

    if let Some(password) = password {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(password.as_bytes()).await;
            let _ = stdin.write_all(b"\n").await;
            let _ = stdin.shutdown().await;
        }
    }

    let output = wait_with_bounded_output(child, program).await?;
    // Read the authorisation back from PolicyKit; a sudo password is not a
    // PolicyKit authorisation, so nothing is recorded for that path.
    if matches!(auth, RootAuth::Polkit) {
        let _ = refresh_admin_state();
    }
    Ok(output)
}

/// Run a privileged program, write `input` bytes to its stdin and capture the
/// output.
///
/// This is how data (a crontab, a configuration file, a web file install
/// carrying an image or an archive) is handed over to a privileged program
/// without ever passing it through a shell and with no re-encoding anywhere in
/// between.
pub async fn run_privileged_with_stdin_bytes(
    program: &str,
    args: &[String],
    auth: &RootAuth,
    input: &[u8],
) -> Result<std::process::Output, String> {
    use ::tokio::io::AsyncWriteExt;

    if auth.password().is_some() {
        return Err(
            "A program that reads its input from stdin cannot be combined with a sudo password."
                .to_string(),
        );
    }
    let (mut cmd, password) = build_privileged_tokio_command(program, args, auth)?;
    cmd.kill_on_drop(true);
    // Same process-group rule as run_privileged_output: on timeout the group is
    // killed so no privileged helper is left behind.
    cmd.process_group(0);
    cmd.stdin(Stdio::piped());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    note_spawn_attempt();
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start {program} with administrator rights: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        if let Some(password) = password {
            let _ = stdin.write_all(password.as_bytes()).await;
            let _ = stdin.write_all(b"\n").await;
        }
        let _ = stdin.write_all(input).await;
        let _ = stdin.shutdown().await;
    }

    let output = wait_with_bounded_output(child, program).await?;
    // Read the authorisation back from PolicyKit instead of starting an
    // app-side timer.
    let _ = refresh_admin_state();
    Ok(output)
}

/// Default error when a named helper action is attempted without the helper.
pub const NAMED_HELPER_MISSING: &str =
    "The administrator helper is not installed; the action was not executed.";

/// Run one named `lcp-admin` action through the installed helper.
///
/// `args` is the complete helper argument vector (action name followed by its
/// validated parameters). `missing_error` lets callers keep a more specific
/// message when the helper is absent; `None` uses `NAMED_HELPER_MISSING`.
pub async fn run_named_helper(
    args: &[String],
    input: &[u8],
    missing_error: Option<&str>,
) -> Result<std::process::Output, String> {
    let helper = crate::commands::admin::installed_helper_path().ok_or_else(|| {
        missing_error.unwrap_or(NAMED_HELPER_MISSING).to_string()
    })?;
    run_privileged_with_stdin_bytes(helper, args, &RootAuth::Polkit, input).await
}

/// Run one named helper action and return its stdout.
///
/// A non-zero exit maps to the helper's trimmed stderr, matching the error
/// contract every command module used before.
pub async fn run_named_helper_checked(
    args: &[String],
    input: &str,
    missing_error: Option<&str>,
) -> Result<String, String> {
    let output = run_named_helper(args, input.as_bytes(), missing_error).await?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Run one of the app's own fixed maintenance scripts with administrator
/// rights.
///
/// The script **must** be a compile time literal of the app. Values that come
/// from the user are never interpolated into the script — they are passed as
/// positional parameters (`$1`, `$2`, …) and have to be quoted inside the
/// script.
pub async fn run_privileged_script(script: &str) -> std::io::Result<std::process::Output> {
    run_privileged_script_with_args(script, &[]).await
}

/// The argument vector for one of the app's own fixed maintenance scripts.
///
/// `pkexec <shell> -c <script> [args…]` — note that pkexec does not
/// understand the "--" separator.
fn privileged_script_argv(shell: &str, script: &str, args: &[String]) -> Vec<String> {
    let mut argv = vec![pkexec_path(), shell.to_string(), String::from("-c"), script.to_string()];
    argv.extend(args.iter().cloned());
    argv
}

/// Run one of the app's own fixed maintenance scripts with administrator
/// rights, passing the given positional parameters.
pub async fn run_privileged_script_with_args(
    script: &str,
    args: &[String],
) -> std::io::Result<std::process::Output> {
    let deny = |message: String| std::io::Error::new(std::io::ErrorKind::PermissionDenied, message);
    ensure_safe_arguments(args).map_err(deny)?;

    let shell = resolve_root_program("bash").ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "bash was not found on this system.",
        )
    })?;
    ensure_program_allowed(&shell).map_err(deny)?;
    verify_trusted_binary(&shell).map_err(deny)?;
    ensure_admin_mode(&shell, args).map_err(deny)?;

    let argv = privileged_script_argv(&shell, script, args);
    let mut cmd = ::tokio::process::Command::new(&argv[0]);
    cmd.args(&argv[1..]);
    cmd.kill_on_drop(true);
    cmd.process_group(0);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    note_spawn_attempt();
    let child = cmd
        .spawn()
        .map_err(|e| std::io::Error::new(e.kind(), format!("Failed to run the administrator script: {e}")))?;
    let output = wait_with_bounded_output(child, "the administrator script")
        .await
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    if output.status.success() {
        let _ = refresh_admin_state();
    }
    Ok(output)
}

/// Drop the cached sudo credential again, so a password typed for one action
/// does not stay usable for the rest of the session.
pub fn invalidate_cached_credentials() {
    // This is an unprivileged credential-clearing call, but it must still not
    // execute a PATH-resolved `sudo`. Resolve and verify the real binary.
    let Some(sudo) = resolve_root_program("sudo") else {
        return;
    };
    if verify_trusted_binary(&sudo).is_err() {
        return;
    }
    let _ = std::process::Command::new(sudo)
        .arg("-k")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Detect an authentication failure in the output of a privileged program.
pub fn is_auth_failure(stderr: &str, stdout: &str) -> bool {
    let combined = format!("{stderr} {stdout}").to_lowercase();
    combined.contains("not authorized")
        || combined.contains("polkit-error-quark")
        || combined.contains("authentication failed")
        || combined.contains("incorrect password")
        || combined.contains("sorry, try again")
        || combined.contains("no password was provided")
        || combined.contains("a password is required")
        || combined.contains("action matches no rule")
        || combined.contains("dismissed")
        || combined.contains("canceled")
        || combined.contains("cancelled")
}

// A wrapper that mimics std::process::Command and tokio::process::Command
pub struct Command {
    program: String,
    args: Vec<String>,
}

/// The argument vector of a privileged call, after it has been validated.
///
/// A command created with "pkexec" is rewritten to
/// `pkexec -- <absolute program> <args>`: the program is resolved to an
/// absolute path, checked against the allow list and verified to be a root
/// owned binary. A program that is not allowed never reaches the kernel with
/// root rights.
fn validated_privileged_argv(
    program: &str,
    args: &[String],
) -> Result<Option<Vec<String>>, std::io::Error> {
    if program == "sudo" {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Direct sudo is not a permitted privileged channel; use the administrator helper.",
        ));
    }
    if program != "pkexec" {
        return Ok(None);
    }
    let (first, rest) = args.split_first().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "No program given for the administrator operation.",
        )
    })?;

    let resolved = resolve_root_program(first).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("Refused to run {first} with administrator rights: the program was not found."),
        )
    })?;

    // The argument vector is built in exactly one place (`privileged_argv`) so
    // that the call the app makes and the call that is verified can never
    // drift apart again.
    let argv = privileged_argv(&resolved, rest, &RootAuth::Polkit).map_err(|message| {
        std::io::Error::new(std::io::ErrorKind::PermissionDenied, message)
    })?;
    Ok(Some(argv))
}

impl Command {
    pub fn new<S: AsRef<OsStr>>(program: S) -> Self {
        Self {
            program: program.as_ref().to_string_lossy().to_string(),
            args: Vec::new(),
        }
    }

    pub fn arg<S: AsRef<OsStr>>(&mut self, arg: S) -> &mut Self {
        self.args.push(arg.as_ref().to_string_lossy().to_string());
        self
    }

    pub fn args<I, S>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        for arg in args {
            self.args.push(arg.as_ref().to_string_lossy().to_string());
        }
        self
    }

    pub fn output(&mut self) -> std::io::Result<Output> {
        let mut cmd = std::process::Command::new(&self.program);
        let privileged = self.program == "pkexec" || self.program == "sudo";
        if self.program == "pkexec" {
            ensure_admin_mode(&self.program, &self.args).map_err(permission_denied)?;
        }
        match validated_privileged_argv(&self.program, &self.args)? {
            Some(argv) => {
                cmd = std::process::Command::new(&argv[0]);
                cmd.args(&argv[1..]);
            }
            None => {
                cmd.args(&self.args);
            }
        }
        note_spawn_attempt();
        let output = cmd.output()?;
        if privileged && output.status.success() && self.program == "pkexec" {
            let _ = refresh_admin_state();
        }
        Ok(output)
    }

    pub fn spawn(&mut self) -> std::io::Result<Child> {
        let mut cmd = std::process::Command::new(&self.program);
        if self.program == "pkexec" {
            ensure_admin_mode(&self.program, &self.args).map_err(permission_denied)?;
        }
        match validated_privileged_argv(&self.program, &self.args)? {
            Some(argv) => {
                cmd = std::process::Command::new(&argv[0]);
                cmd.args(&argv[1..]);
            }
            None => {
                cmd.args(&self.args);
            }
        }
        note_spawn_attempt();
        cmd.spawn()
    }
}

pub mod tokio {
    use super::*;
    use ::tokio::process::Child as TokioChild;
    use std::path::{Path, PathBuf};

    pub struct Command {
        program: String,
        args: Vec<String>,
        capture_stdout: bool,
        capture_stderr: bool,
        current_dir: Option<PathBuf>,
        envs: Vec<(String, String)>,
        kill_on_drop: bool,
    }

    impl Command {
        pub fn new<S: AsRef<OsStr>>(program: S) -> Self {
            Self {
                program: program.as_ref().to_string_lossy().to_string(),
                args: Vec::new(),
                capture_stdout: false,
                capture_stderr: false,
                current_dir: None,
                envs: Vec::new(),
                kill_on_drop: false,
            }
        }

        pub fn arg<S: AsRef<OsStr>>(&mut self, arg: S) -> &mut Self {
            self.args.push(arg.as_ref().to_string_lossy().to_string());
            self
        }

        pub fn args<I, S>(&mut self, args: I) -> &mut Self
        where
            I: IntoIterator<Item = S>,
            S: AsRef<OsStr>,
        {
            for arg in args {
                self.args.push(arg.as_ref().to_string_lossy().to_string());
            }
            self
        }

        pub fn current_dir<P: AsRef<Path>>(&mut self, dir: P) -> &mut Self {
            self.current_dir = Some(dir.as_ref().to_path_buf());
            self
        }

        pub fn env<K: AsRef<OsStr>, V: AsRef<OsStr>>(&mut self, key: K, value: V) -> &mut Self {
            self.envs.push((
                key.as_ref().to_string_lossy().to_string(),
                value.as_ref().to_string_lossy().to_string(),
            ));
            self
        }

        pub fn stdin<T: Into<Stdio>>(&mut self, _cfg: T) -> &mut Self {
            self
        }

        pub fn stdout<T: Into<Stdio>>(&mut self, _cfg: T) -> &mut Self {
            self.capture_stdout = true;
            self
        }

        pub fn stderr<T: Into<Stdio>>(&mut self, _cfg: T) -> &mut Self {
            self.capture_stderr = true;
            self
        }

        /// Kill the child if the owning future is dropped (e.g. on a timeout).
        pub fn kill_on_drop(&mut self, kill: bool) -> &mut Self {
            self.kill_on_drop = kill;
            self
        }

        pub async fn output(&mut self) -> std::io::Result<Output> {
            let mut cmd = ::tokio::process::Command::new(&self.program);
            let privileged = self.program == "pkexec" || self.program == "sudo";
            if self.program == "pkexec" {
                ensure_admin_mode(&self.program, &self.args).map_err(permission_denied)?;
            }
            if let Some(ref path) = self.current_dir {
                cmd.current_dir(path);
            }
            match validated_privileged_argv(&self.program, &self.args)? {
                Some(argv) => {
                    cmd = ::tokio::process::Command::new(&argv[0]);
                    if let Some(ref path) = self.current_dir {
                        cmd.current_dir(path);
                    }
                    cmd.args(&argv[1..]);
                }
                None => {
                cmd.args(&self.args);
            }
            }
            for (key, value) in &self.envs {
                cmd.env(key, value);
            }
            cmd.kill_on_drop(self.kill_on_drop);
            cmd.stdout(Stdio::piped());
            cmd.stderr(Stdio::piped());
            note_spawn_attempt();
            let output = cmd.output().await.map_err(|e| {
                // Name the command in the error — "No such file or directory"
                // on its own says nothing about what could not be started.
                let command = format!(
                    "{} {}",
                    cmd.as_std().get_program().to_string_lossy(),
                    self.args.join(" ")
                );
                crate::log_to_file("ERROR", &format!("privileged command failed to start: {command}: {e}"));
                std::io::Error::new(e.kind(), format!("{command}: {e}"))
            })?;
            if privileged {
                log_privileged_call(&self.args);
            }
            if privileged && output.status.success() && self.program == "pkexec" {
                let _ = refresh_admin_state();
            }
            Ok(output)
        }

        pub fn spawn(&mut self) -> std::io::Result<TokioChild> {
            let mut cmd = ::tokio::process::Command::new(&self.program);
            if self.program == "pkexec" {
                ensure_admin_mode(&self.program, &self.args).map_err(permission_denied)?;
            }
            if let Some(ref path) = self.current_dir {
                cmd.current_dir(path);
            }
            match validated_privileged_argv(&self.program, &self.args)? {
                Some(argv) => {
                    cmd = ::tokio::process::Command::new(&argv[0]);
                    if let Some(ref path) = self.current_dir {
                        cmd.current_dir(path);
                    }
                    cmd.args(&argv[1..]);
                }
                None => {
                cmd.args(&self.args);
            }
            }
            for (key, value) in &self.envs {
                cmd.env(key, value);
            }
            cmd.kill_on_drop(self.kill_on_drop);
            if self.capture_stdout { cmd.stdout(Stdio::piped()); }
            if self.capture_stderr { cmd.stderr(Stdio::piped()); }
            note_spawn_attempt();
            cmd.spawn()
        }
    }
}

/// The validating named action that owns one root config destination.
///
/// There is no generic root-write channel: every path has to be one of the
/// destinations a named helper action validates (with the shared validators
/// from `root_policy`), and the helper re-checks both path and content before
/// its descriptor-pinned write core publishes the file.
fn root_write_action(path: &str) -> Result<Vec<String>, String> {
    if path == HOSTS_FILE {
        return Ok(vec![String::from("write_hosts_file")]);
    }
    if path == ENVIRONMENT_PATH {
        return Ok(vec![String::from("write_environment_file")]);
    }
    if validate_profile_sh_path(path).is_ok() {
        return Ok(vec![String::from("write_profile_sh"), path.to_string()]);
    }
    if ensure_repo_file_path(path).is_ok() {
        return Ok(vec![String::from("write_repo_file"), path.to_string()]);
    }
    Err(format!("Blocked write to unsupported privileged path: {path}"))
}

/// Write file contents to a root-owned path through its validating named
/// helper action. The helper keeps a revision backup and atomically replaces
/// the file from a descriptor-pinned temporary sibling, so a failed write
/// cannot truncate it. Content travels on stdin — never in a command string.
pub async fn write_file_as_root(path: &str, content: &str) -> Result<(), String> {
    let args = root_write_action(path)?;
    // Fail closed before resolving the helper: no prompt while admin mode is
    // off, and the old fixed-script channel stays unreachable.
    ensure_admin_mode("/usr/bin/lcp-admin", &args)?;

    let output = run_named_helper(
        &args,
        content.as_bytes(),
        Some("The administrator helper is not installed; the file was not written."),
    )
    .await?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).to_string();
        let out = String::from_utf8_lossy(&output.stdout).to_string();
        let combined = if err.is_empty() { out } else { err };
        return Err(format!("Failed to write {path}: {combined}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_outside_the_allow_list_is_refused() {
        assert!(ensure_program_allowed("/usr/bin/dnf").is_ok());
        assert!(ensure_program_allowed("/usr/bin/systemctl").is_ok());
        // the frontend can never pick an arbitrary program
        assert!(ensure_program_allowed("/usr/bin/curl").is_err());
        // shells (and the other migrated call types) are refused even when
        // known — until their named actions exist
        assert!(ensure_program_allowed("/bin/sh").is_err());
    }

    #[test]
    fn call_types_pending_migration_are_refused_with_a_migration_message() {
        for name in [
            "bash", "sh", "stdbuf", "awk", "gawk", "find", "sed", "tee", "cp", "mv", "rm",
            "chmod", "chown", "visudo", "ln", "link", "install", "touch", "mktemp", "gzip",
            "x509", "crontab", "chpasswd", "passwd", "gpasswd", "usermod",
        ] {
            let error = ensure_program_allowed(&format!("/usr/bin/{name}"))
                .expect_err("the call type must be refused");
            assert!(
                error.contains("temporarily disabled"),
                "the refusal must say the call type is pending migration: {error}"
            );
        }
        // pure readers and services are untouched
        assert!(ensure_program_allowed("/usr/bin/cat").is_ok());
        assert!(ensure_program_allowed("/usr/bin/systemctl").is_ok());
        assert!(ensure_program_allowed("/usr/bin/useradd").is_ok());
    }

    #[test]
    fn a_shell_escape_is_refused() {
        let args = vec!["-c".to_string(), "id".to_string()];
        assert!(ensure_no_shell_escape("/bin/bash", &args).is_err());
        let plain = vec!["restart".to_string(), "nginx".to_string()];
        assert!(ensure_no_shell_escape("/bin/bash", &plain).is_ok());
    }

    #[test]
    fn control_characters_and_empty_arguments_are_refused() {
        assert!(ensure_safe_arguments(&["ok".to_string()]).is_ok());
        assert!(ensure_safe_arguments(&["".to_string()]).is_err());
        assert!(ensure_safe_arguments(&["a\nb".to_string()]).is_err());
        assert!(ensure_safe_arguments(&["a\0b".to_string()]).is_err());
    }

    #[test]
    fn a_binary_that_is_not_root_owned_is_refused() {
        // /tmp is writable by every user
        assert!(verify_trusted_binary("/tmp").is_err());
    }

    #[test]
    fn an_operand_that_would_be_read_as_an_option_is_refused() {
        assert!(ensure_safe_operand("mesa-libGL", "package").is_ok());
        assert!(ensure_safe_operand("--setopt=reposdir=/tmp/evil", "package").is_err());
        assert!(ensure_safe_operand("-rf", "path").is_err());
        assert!(ensure_safe_operand("", "package").is_err());
        assert!(ensure_safe_operand("a\nb", "package").is_err());
    }

    #[test]
    fn only_repository_files_of_the_package_manager_are_allowed() {
        // Assert against the list the validator itself uses. Under
        // `--features test-fixture` that list is the /tmp mirror, so
        // hard-coded /etc paths would test the wrong configuration.
        let allowed = crate::utils::root_policy::REPO_ALLOWED_DIRS;
        let repo = format!("{}/example.repo", allowed[0]);
        let list = format!("{}/example.list", allowed[2]);
        assert!(ensure_repo_file_path(&repo).is_ok(), "{repo} must be allowed");
        assert!(ensure_repo_file_path(&list).is_ok(), "{list} must be allowed");
        // an arbitrary file must never be touched with root rights
        assert!(ensure_repo_file_path("/etc/shadow").is_err());
        assert!(ensure_repo_file_path("/etc/passwd").is_err());
        assert!(ensure_repo_file_path(&format!("{}/../../shadow", allowed[0])).is_err());
        assert!(ensure_repo_file_path("/tmp/whatever.repo").is_err());
        assert!(ensure_repo_file_path("relative/path.repo").is_err());
        // a repository file outside every allowed directory is refused
        assert!(ensure_repo_file_path("/etc/example.repo").is_err());
    }

    #[test]
    fn the_privileged_command_does_not_contain_a_separator_pkexec_does_not_understand() {
        // this is the path the app really takes: the wrapper turns
        // `pkexec systemctl restart nginx.service` into the final argv
        let call = vec![
            String::from("systemctl"),
            String::from("restart"),
            String::from("nginx.service"),
        ];
        // this is the path the app really takes: the wrapper turns
        // `pkexec systemctl restart nginx.service` into the final argv.
        // Generic programs are always re-routed through the helper; the unit
        // test pins a deterministic helper path instead of the host state.
        let argv = validated_privileged_argv("pkexec", &call).unwrap().unwrap();
        // pkexec is addressed by its absolute path, so the call does not
        // depend on the PATH of the desktop session
        assert_eq!(argv[0], "/usr/bin/pkexec");
        // pkexec would try to run a program called "--"
        assert!(!argv.iter().any(|arg| arg == "--"));
        assert_eq!(argv[1], "/usr/bin/lcp-admin");
        assert_eq!(argv[2], "/usr/bin/systemctl");
        assert_eq!(argv[3], "restart");
        assert_eq!(argv[4], "nginx.service");
    }

    #[test]
    fn a_generic_pkexec_call_without_the_helper_fails_closed() {
        let args = vec![String::from("restart"), String::from("nginx.service")];
        let error = privileged_argv_with_helper(
            "/usr/bin/systemctl",
            &args,
            &RootAuth::Polkit,
            None,
        )
        .expect_err("a missing helper must not fall back to generic pkexec");
        assert!(
            error.contains("administrator helper is not installed"),
            "the refusal must explain the missing helper: {error}"
        );
    }

    #[test]
    fn no_privileged_command_ever_contains_a_separator_pkexec_does_not_understand() {
        // the wrapper (used by every module)
        let call = vec![
            String::from("systemctl"),
            String::from("stop"),
            String::from("nginx.service"),
        ];
        let argv = validated_privileged_argv("pkexec", &call).unwrap().unwrap();
        assert!(!argv.iter().any(|arg| arg == "--"), "{argv:?}");

        // the dnf path
        let args = vec![String::from("upgrade"), String::from("--best")];
        let argv = privileged_argv("/usr/bin/dnf", &args, &RootAuth::Polkit).unwrap();
        assert!(!argv.iter().any(|arg| arg == "--"), "{argv:?}");

        // the fixed script path (audit, cron)
        let argv = privileged_script_argv("/bin/bash", "set -e", &[]);
        assert!(!argv.iter().any(|arg| arg == "--"), "{argv:?}");
        assert_eq!(argv[0], "/usr/bin/pkexec");
        assert_eq!(argv[1], "/bin/bash");
        assert_eq!(argv[2], "-c");
    }

    #[test]
    fn an_authentication_failure_is_detected() {
        assert!(is_auth_failure("Error executing command as another user: Not authorized", ""));
        assert!(is_auth_failure("Sorry, try again.", ""));
        assert!(!is_auth_failure("Complete!", ""));
    }

    // ── STEP 5A regression guards (W-C1, W-9, W-7) ────────────────────────

    /// The shipped pkexec policy may annotate nothing but the two lcp-admin
    /// paths, and its defaults must never cache an authorisation. (W-C1)
    #[test]
    fn the_pkexec_policy_annotates_only_the_lcp_admin_helper_without_caching() {
        let policy = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("polkit/com.controlpanel.pkexec.policy"),
        )
        .expect("the bundled polkit policy must exist in the repository");

        // every executable-path annotation is the helper, nothing else
        let mut annotated = 0;
        for line in policy.lines() {
            let Some(rest) = line.split("org.freedesktop.policykit.exec.path").nth(1) else {
                continue;
            };
            annotated += 1;
            let value = rest
                .split('>')
                .nth(1)
                .and_then(|r| r.split('<').next())
                .unwrap_or("");
            assert!(
                value.ends_with("/lcp-admin"),
                "the policy annotates a program other than the helper: {value:?}"
            );
        }
        assert_eq!(
            annotated, 2,
            "one action per helper install path, nothing more"
        );

        // the policy must not cache an authorisation — the five-minute keep
        // lives exclusively in the rules.d rule the helper installs. XML
        // comments are stripped first so prose cannot mask a real value.
        let body = strip_xml_comments(&policy);
        assert!(
            !body.contains("keep"),
            "the policy must not use auth_admin_keep defaults (W-C1)"
        );
    }

    /// The webview capability set grants no direct shell execution. (W-9)
    #[test]
    fn the_capability_set_grants_no_direct_shell_execution() {
        let caps = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("capabilities/default.json"),
        )
        .expect("the default capability must exist");

        assert!(
            !caps.contains("allow-spawn"),
            "the frontend must not be able to spawn shell processes"
        );
        assert!(
            !caps.contains("allow-execute"),
            "no direct frontend pkexec — the Rust command layer owns privileged calls"
        );
        assert!(
            !caps.contains("\"args\""),
            "no shell command may accept arbitrary arguments straight from JS"
        );

        // opening URLs in the user's browser must keep working
        let json: serde_json::Value = serde_json::from_str(&caps).unwrap();
        assert!(
            json["permissions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p.as_str() == Some("shell:allow-open")),
            "shell:allow-open must remain for legitimate URL opening"
        );
        // and no off-scope entry like the old `{"name": …, "path": ".*"}`
        assert!(
            !caps.contains("\"path\""),
            "shell:allow-open takes no scope entries — the plugin-config regex governs it"
        );
    }

    /// The webview CSP is restrictive and `shell.open` is scheme-limited. (W-9/W-10)
    #[test]
    fn the_webview_csp_is_restrictive_and_shell_open_is_https_only() {
        let conf = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json"),
        )
        .expect("tauri.conf.json must exist");

        let json: serde_json::Value = serde_json::from_str(&conf).unwrap();
        let csp = json["app"]["security"]["csp"]
            .as_str()
            .expect("a restrictive CSP must be configured");
        assert!(csp.contains("script-src 'self'"), "only local scripts");
        assert!(
            !csp.contains("'unsafe-eval'"),
            "no eval-shaped hole in the CSP"
        );
        assert!(
            csp.contains("https://fonts.googleapis.com")
                && csp.contains("https://fonts.gstatic.com"),
            "the Google-fonts load the UI relies on must keep working"
        );
        assert!(
            json["plugins"]["shell"]["open"].as_str() == Some("https?://\\S+"),
            "shell.open must be limited to http(s) URLs via the plugin regex"
        );
    }

    /// The rules.d rule and the bundled `.policy` file must name each other
    /// exactly: the rule may only match the custom action ids the policy
    /// annotates with an exec path, and every such id must be matched. This
    /// is the drift guard for the live finding that the rule checked the
    /// generic `org.freedesktop.policykit.exec` action — an id pkexec only
    /// substitutes away, so the rule never fired and the keep never existed.
    /// (W-7)
    #[test]
    fn the_polkit_rule_matches_exactly_the_actions_the_policy_annotates() {
        let policy = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("polkit/com.controlpanel.pkexec.policy"),
        )
        .expect("the bundled polkit policy must exist in the repository");

        // The two custom action ids, each pinned to one helper install path.
        let mut annotated: Vec<&str> = Vec::new();
        let mut annotated_paths: Vec<String> = Vec::new();
        let policy_body = strip_xml_comments(&policy);
        for block in policy_body.split("<action id=\"").skip(1) {
            let id = block.split('"').next().unwrap_or_default();
            // find the block's own body (up to the next action, if any)
            let body = match block.find("<action id=\"") {
                Some(next) => &block[..next],
                None => block,
            };
            let Some(rest) = body.split("org.freedesktop.policykit.exec.path").nth(1) else {
                continue;
            };
            let value = rest
                .split('>')
                .nth(1)
                .and_then(|r| r.split('<').next())
                .unwrap_or_default()
                .to_string();
            annotated.push(id);
            annotated_paths.push(value);
        }

        assert_eq!(
            annotated,
            Vec::from(crate::utils::root_policy::HELPER_ACTION_IDS),
            "the policy's annotated action ids and the constants the app and rule use must be identical"
        );
        assert_eq!(
            annotated_paths,
            vec![
                crate::commands::admin::HELPER_PATH.to_string(),
                crate::commands::admin::PACKAGED_HELPER_PATH.to_string(),
            ],
            "each annotated action must pin exactly one known helper install path"
        );

        // The rule must match exactly those ids — the generic exec action
        // never carries the keep, and no other id may gain it.
        let rule = crate::utils::root_policy::POLKIT_RULE_TEXT;
        let mut rule_ids: Vec<&str> = Vec::new();
        let mut rest = rule;
        while let Some(rest_at) = rest.find("action.id == \"") {
            rest = &rest[rest_at + "action.id == \"".len()..];
            rule_ids.push(rest.split('"').next().unwrap_or_default());
        }
        assert_eq!(
            rule_ids,
            annotated,
            "the rule must check every annotated action id and nothing else"
        );
        assert!(
            !rule.contains("org.freedesktop.policykit.exec"),
            "the generic exec action must not appear in the rule: pkexec substitutes it away, so the keep would never fire"
        );
    }

    /// Strips `<!-- … -->` XML comments so value checks see only the policy body.
    fn strip_xml_comments(xml: &str) -> String {
        let mut out = String::with_capacity(xml.len());
        let mut rest = xml;
        while let Some(start) = rest.find("<!--") {
            out.push_str(&rest[..start]);
            let Some(end) = rest[start..].find("-->") else {
                rest = "";
                break;
            };
            rest = &rest[start + end + 3..];
        }
        out.push_str(rest);
        out
    }

    // ── STEP 2: the admin-mode gate ───────────────────────────────────────

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        ::tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a test runtime")
            .block_on(future)
    }

    #[test]
    fn a_privileged_call_while_admin_mode_is_off_is_refused_without_spawning() {
        let _state = cache_admin_state_for_test(AdminModeState {
            on: false,
            expires_at: None,
            error: None,
        });
        let before = SPAWN_ATTEMPTS.load(std::sync::atomic::Ordering::SeqCst);
        let error = block_on(run_privileged_output(
            "/usr/bin/systemctl",
            &["restart".to_string(), "nginx.service".to_string()],
            &RootAuth::Polkit,
        ))
        .expect_err("a call while admin mode is off must be refused");
        assert_eq!(error, ADMIN_MODE_OFF_MESSAGE);
        assert_eq!(
            SPAWN_ATTEMPTS.load(std::sync::atomic::Ordering::SeqCst),
            before,
            "no process may be spawned while admin mode is off"
        );
    }

    #[test]
    fn the_pkexec_command_wrapper_is_refused_without_spawning() {
        let _state = cache_admin_state_for_test(AdminModeState {
            on: false,
            expires_at: None,
            error: None,
        });
        let before = SPAWN_ATTEMPTS.load(std::sync::atomic::Ordering::SeqCst);
        let mut cmd = super::tokio::Command::new("pkexec");
        cmd.args(["systemctl", "restart", "nginx.service"]);
        let error = block_on(cmd.output()).expect_err("admin mode is off");
        assert_eq!(error.to_string(), ADMIN_MODE_OFF_MESSAGE);
        assert_eq!(
            SPAWN_ATTEMPTS.load(std::sync::atomic::Ordering::SeqCst),
            before,
            "the wrapper must not spawn while admin mode is off"
        );
    }

    #[test]
    fn the_fixed_script_channel_is_unreachable_and_root_writes_use_named_actions() {
        let _state = cache_admin_state_for_test(AdminModeState {
            on: false,
            expires_at: None,
            error: None,
        });
        let before = SPAWN_ATTEMPTS.load(std::sync::atomic::Ordering::SeqCst);

        // The shell-script channel stays fail-closed — a root write can no
        // longer reach it through `write_file_as_root`.
        let error = block_on(run_privileged_script_with_args("set -e", &[]))
            .expect_err("the shell-script channel must be refused");
        let message = error.to_string();
        assert!(
            message.contains("temporarily disabled") || message.contains("Refused"),
            "the shell channel must be refused by policy: {message}"
        );

        // The file writer now selects a validated named helper action for
        // every destination it supports, and refuses any other path.
        assert_eq!(
            root_write_action(HOSTS_FILE).unwrap(),
            vec![String::from("write_hosts_file")]
        );
        assert_eq!(
            root_write_action(ENVIRONMENT_PATH).unwrap(),
            vec![String::from("write_environment_file")]
        );
        let error = root_write_action("/etc/shadow").unwrap_err();
        assert!(
            error.contains("Blocked write to unsupported privileged path"),
            "{error}"
        );

        // With admin mode off the new route is gated before anything spawns.
        let error = block_on(write_file_as_root(HOSTS_FILE, "127.0.0.1 localhost\n"))
            .expect_err("a gated root write must be refused");
        assert_eq!(error, ADMIN_MODE_OFF_MESSAGE);
        assert_eq!(
            SPAWN_ATTEMPTS.load(std::sync::atomic::Ordering::SeqCst),
            before,
            "neither the shell channel nor the named-action route may spawn"
        );
    }

    #[test]
    fn the_sudo_command_wrapper_is_refused_without_spawning() {
        let before = SPAWN_ATTEMPTS.load(std::sync::atomic::Ordering::SeqCst);
        let mut cmd = super::tokio::Command::new("sudo");
        cmd.args(["dnf", "install", "example"]);
        let error = block_on(cmd.output()).expect_err("direct sudo must be refused");
        assert!(
            error.to_string().contains("Direct sudo is not a permitted privileged channel"),
            "{error}"
        );
        assert_eq!(
            SPAWN_ATTEMPTS.load(std::sync::atomic::Ordering::SeqCst),
            before,
            "the refused sudo wrapper must not spawn"
        );
    }

    #[test]
    fn an_unreadable_admin_state_fails_closed_instead_of_prompting() {
        let _state = cache_admin_state_for_test(AdminModeState {
            on: false,
            expires_at: None,
            error: Some("PolicyKit (pkcheck) is not available: missing".to_string()),
        });
        assert_eq!(
            ensure_admin_mode("/usr/bin/systemctl", &["restart".to_string()]).unwrap_err(),
            "PolicyKit (pkcheck) is not available: missing"
        );
    }

    #[test]
    fn only_the_bootstrap_calls_bypass_the_gate() {
        let keep = vec![String::from("admin_keep")];
        assert!(raises_admin_authorisation("/usr/local/libexec/lcp-admin", &keep));
        assert!(raises_admin_authorisation(
            "pkexec",
            &[String::from("/usr/bin/lcp-admin"), String::from("admin_keep")]
        ));
        // The rule installer is the other bootstrap call: without it a source
        // checkout can never take a kept authorisation in the first place.
        assert!(raises_admin_authorisation(
            "/usr/local/libexec/lcp-admin",
            &[String::from("install_polkit_rule")]
        ));
        assert!(raises_admin_authorisation(
            "pkexec",
            &[
                String::from("/usr/local/libexec/lcp-admin"),
                String::from("install_polkit_rule")
            ]
        ));
        // any other helper action, any extra argument and any other program
        // must still be gated
        assert!(!raises_admin_authorisation(
            "/usr/bin/lcp-admin",
            &["read_user_ssh_keys".to_string(), "marvin".to_string()]
        ));
        assert!(!raises_admin_authorisation(
            "/usr/bin/lcp-admin",
            &["install_polkit_rule".to_string(), "extra".to_string()]
        ));
        assert!(!raises_admin_authorisation(
            "/usr/bin/lcp-admin",
            &["admin_keep".to_string(), "extra".to_string()]
        ));
        assert!(!raises_admin_authorisation("/usr/bin/systemctl", &keep));
        assert!(!raises_admin_authorisation(
            "/usr/bin/pkexec",
            &[
                String::from("/usr/bin/lcp-admin"),
                String::from("install_polkit_rule")
            ]
        ));
    }
}
