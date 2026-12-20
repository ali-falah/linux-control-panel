use super::*;

/// One change that can interrupt the administrator's SSH session. The
/// variants map to the cases approved for GROUP 2 of the firewall
/// migration. The guard runs in the helper, before any firewall command —
/// the app-side guard alone cannot protect against a direct helper call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FirewallSshGuard {
    RemoveServiceSsh,
    RemovePort22,
    RichDropSsh,
    RichRejectSsh,
    MoveSshInterface,
}

impl FirewallSshGuard {
    fn message(self) -> &'static str {
        match self {
            Self::RemoveServiceSsh => "removing the ssh firewall service",
            Self::RemovePort22 => "removing port 22 from the firewall",
            Self::RichDropSsh => "adding a firewall drop rule for ssh",
            Self::RichRejectSsh => "adding a firewall reject rule for ssh",
            Self::MoveSshInterface => "moving the interface carrying the active SSH session \
                 into a zone that does not permit ssh",
        }
    }
}

/// The confirmation trailing argument: only this exact literal authorizes a
/// protected operation. Its absence is never confirmation.
pub(crate) const FIREWALL_CONFIRM_ARG: &str = "confirm";

/// True when a firewalld port string (`22/tcp`) covers port 22. Unparseable
/// input cannot reach this point (the validators run first), but a malformed
/// value is still treated as covering 22: the guard must fail closed.
pub(crate) fn firewall_port_covers_22(value: &str) -> bool {
    let Some((ports, _protocol)) = value.split_once('/') else {
        return true;
    };
    const SSH_PORT: u16 = 22;
    let (start, end) = ports.split_once('-').map_or((ports, ports), |(s, e)| (s, e));
    let start: u16 = start.parse().unwrap_or(SSH_PORT);
    let end: u16 = end.parse().unwrap_or(SSH_PORT);
    start <= SSH_PORT && SSH_PORT <= end
}

/// The GROUP 2 SSH lockout guard for a zone rule. Removes only; adds never
/// lock the administrator out.
pub(crate) fn firewall_zone_rule_guard(kind: &str, value: &str, add: bool) -> Option<FirewallSshGuard> {
    if add {
        return None;
    }
    match kind {
        "service" if value == "ssh" => Some(FirewallSshGuard::RemoveServiceSsh),
        "port" if firewall_port_covers_22(value) => Some(FirewallSshGuard::RemovePort22),
        _ => None,
    }
}

/// The GROUP 2 SSH lockout guard for a rich rule: an added drop or reject
/// targeting the ssh service or a port range covering 22.
pub(crate) fn firewall_rich_rule_guard(
    add: bool,
    parsed: &root_policy::FirewallRichRule,
) -> Option<FirewallSshGuard> {
    use root_policy::{FirewallRichRuleAction, FirewallRichRuleElement};
    if !add {
        return None;
    }
    let targets_ssh = match &parsed.element {
        FirewallRichRuleElement::Service(name) => name == "ssh",
        FirewallRichRuleElement::Port { port, .. } => {
            firewall_port_covers_22(&format!("{port}/tcp"))
        }
        FirewallRichRuleElement::Protocol(_) => false,
    };
    if !targets_ssh {
        return None;
    }
    match parsed.action {
        FirewallRichRuleAction::Drop => Some(FirewallSshGuard::RichDropSsh),
        FirewallRichRuleAction::Reject => Some(FirewallSshGuard::RichRejectSsh),
        FirewallRichRuleAction::Accept => None,
    }
}

/// Best-effort SSH session detection inside the helper. `None` means the
/// probe failed — an inconclusive, not a negative, answer.
pub(crate) fn detect_ssh_sessions() -> Option<Vec<String>> {
    let ss = trusted_program(ss_bin()?).ok()?;
    let output = std::process::Command::new(ss)
        .args(["-tnp", "state", "established", "( sport = :22 )"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Some(parse_ss_sessions(&stdout))
}

/// Parse `ss` output into session rows. Every header shape `ss` produces is
/// filtered: "Netid …" (narrow output), "Recv-Q …" (flagless `ss`) and
/// "State Recv-Q …" (`ss state established`). An established row itself
/// never starts with those headers, so this filter cannot hide a session.
pub(crate) fn parse_ss_sessions(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter(|line| !line.starts_with("Netid"))
        .filter(|line| !line.starts_with("Recv-Q"))
        .filter(|line| !line.starts_with("State"))
        .map(str::to_string)
        .collect()
}

/// Enforce the SSH confirmation gate *before* any firewall command runs.
///
/// The confirmation contract: the caller must pass the exact trailing
/// argument `confirm` to authorize a protected operation. A missing
/// argument and any other text are both "not confirmed" — there is no false
/// value to misuse, and nothing else can be smuggled through validation.
///
/// Detection stays best-effort per the approved GROUP 2 policy: an empty
/// session list is a negative answer, an inconclusive probe fails open with
/// a warning on stderr.
pub(crate) fn enforce_ssh_guard(guard: Option<FirewallSshGuard>, confirmed: bool) -> Result<(), String> {
    let Some(guard) = guard else {
        return Ok(());
    };
    match detect_ssh_sessions() {
        Some(sessions) if sessions.is_empty() => Ok(()),
        Some(_) if confirmed => Ok(()),
        Some(_) => Err(ssh_guard_confirmation_error(guard)),
        None => {
            eprintln!(
                "lcp-admin: warning: SSH session detection was inconclusive; \
                 proceeding with {} without confirmation",
                guard.message()
            );
            Ok(())
        }
    }
}

/// The interface-zone variant of the SSH guard: unlike the service/port
/// cases, the gate re-checks that the detected session is plausibly carried
/// by the interface being moved. `sessions` is the single, action-wide
/// probe result shared with the guard computation — probing again could
/// disagree and silently clear a detected session. The inconclusive policy
/// and the confirmation message are the approved GROUP 2 ones.
pub(crate) fn enforce_ssh_guard_for_interface(
    guard: Option<FirewallSshGuard>,
    sessions: Option<&[String]>,
    interface: &str,
    confirmed: bool,
) -> Result<(), String> {
    let Some(guard) = guard else {
        return Ok(());
    };
    match sessions {
        Some(_) if confirmed => Ok(()),
        Some(sessions)
            if !sessions.is_empty() && ssh_sessions_touch_interface(sessions, interface) =>
        {
            Err(ssh_guard_confirmation_error(guard))
        }
        Some(_) => Ok(()),
        None => {
            eprintln!(
                "lcp-admin: warning: SSH session detection was inconclusive; \
                 proceeding with {} without confirmation",
                guard.message()
            );
            Ok(())
        }
    }
}

/// The confirmation error a GROUP 2/4 SSH guard produces when it fires
/// unconfirmed. One constructor so the message stays byte-identical
/// everywhere it is issued.
pub(crate) fn ssh_guard_confirmation_error(guard: FirewallSshGuard) -> String {
    format!(
        "CONFIRMATION_REQUIRED: This change can interrupt an active SSH session ({}) \
         detected by lcp-admin. It may make the firewall impossible to administer \
         remotely. Retry the same action with the explicit 'confirm' argument to proceed.",
        guard.message()
    )
}

pub(crate) fn ufw_bin() -> Option<&'static str> {
    UFW_CANDIDATES
        .iter()
        .find(|path| std::path::Path::new(path).is_file())
        .copied()
}

pub(crate) fn firewalld_available() -> bool {
    std::path::Path::new(FIREWALL_CMD_BIN).is_file()
}

pub(crate) fn firewall_program_detail(output: std::process::Output, label: &str) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let detail = match (stderr.is_empty(), stdout.is_empty()) {
        (false, false) => format!("{stderr}; stdout: {stdout}"),
        (false, true) => stderr,
        (true, false) => stdout,
        (true, true) => format!("exit status {}", output.status),
    };
    format!("{label} failed: {detail}")
}

pub(crate) fn run_firewall_program(program: &str, args: &[&str], label: &str) -> Result<(), String> {
    let program = trusted_program(program)?;
    let output = std::process::Command::new(&program)
        .args(args)
        .output()
        .map_err(|e| format!("{label} could not be started ({e})"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(firewall_program_detail(output, label))
}

/// Apply the runtime rule first, then the permanent one. The permanent rule
/// is never attempted if the runtime rule already failed. If permanent fails,
/// the caller is told exactly what remains changed at runtime.
pub(crate) fn run_firewall_two_phase(
    program: &str,
    runtime_args: &[&str],
    permanent_args: &[&str],
    label: &str,
    add: bool,
) -> Result<(), String> {
    run_firewall_program(program, runtime_args, label)?;
    if let Err(permanent_error) = run_firewall_program(program, permanent_args, label) {
        let operation = if add { "added" } else { "removed" };
        return Err(format!(
            "{permanent_error}; the runtime rule was {operation}, but the permanent rule was not"
        ));
    }
    Ok(())
}

pub(crate) fn firewall_rule_flag(add: bool, kind: &str, value: &str) -> String {
    match kind {
        "service" => format!("--{}-service={}", if add { "add" } else { "remove" }, value),
        "port" => format!("--{}-port={}", if add { "add" } else { "remove" }, value),
        _ => unreachable!("validated firewall rule kind"),
    }
}

pub(crate) fn firewall_rich_address_text(address: root_policy::FirewallRichAddress) -> String {
    match address.prefix {
        Some(prefix) => format!("{}/{prefix}", address.address),
        None => address.address.to_string(),
    }
}

pub(crate) fn firewall_rich_rule_text(rule: &FirewallRichRule) -> String {
    let family = match rule.family {
        FirewallRichRuleFamily::Ipv4 => "ipv4",
        FirewallRichRuleFamily::Ipv6 => "ipv6",
    };
    let mut text = format!("rule family=\"{family}\"");
    if let Some(address) = rule.source {
        text.push_str(&format!(" source address=\"{}\"", firewall_rich_address_text(address)));
    }
    if let Some(address) = rule.destination {
        text.push_str(&format!(" destination address=\"{}\"", firewall_rich_address_text(address)));
    }
    match &rule.element {
        FirewallRichRuleElement::Service(name) => {
            text.push_str(&format!(" service name=\"{name}\""));
        }
        FirewallRichRuleElement::Port { port, protocol } => {
            text.push_str(&format!(" port port=\"{port}\" protocol=\"{protocol}\""));
        }
        FirewallRichRuleElement::Protocol(value) => {
            text.push_str(&format!(" protocol value=\"{value}\""));
        }
    }
    match rule.action {
        FirewallRichRuleAction::Accept => text.push_str(" accept"),
        FirewallRichRuleAction::Reject => text.push_str(" reject"),
        FirewallRichRuleAction::Drop => text.push_str(" drop"),
    }
    text
}

pub(crate) fn firewall_action_add(verb: &str, action: &str) -> Result<bool, String> {
    match verb {
        "add" => Ok(true),
        "remove" => Ok(false),
        other => Err(format!("lcp-admin: the {action} verb must be add or remove, got: {other}")),
    }
}

/// Split the optional trailing `confirm` argument off a firewall action's
/// argv. The extension argument is only ever the exact literal `confirm` —
/// a missing trailing argument and any other text both mean "not
/// confirmed", so neither a missing field nor a stray value can authorize.
pub(crate) fn firewall_confirm_split(
    args: &[String],
    min_len: usize,
    max_len: usize,
) -> Result<(&[String], bool), String> {
    if args.len() == min_len {
        return Ok((args, false));
    }
    if args.len() == max_len && args[min_len] == FIREWALL_CONFIRM_ARG {
        return Ok((&args[..min_len], true));
    }
    if args.len() == max_len {
        return Err(format!(
            "lcp-admin: the trailing argument '{}' is not a valid confirmation \
             (only '{FIREWALL_CONFIRM_ARG}' confirms); without it the action is unconfirmed.",
            args[min_len]
        ));
    }
    Err(format!(
        "lcp-admin: this action takes {min_len} arguments, optionally followed by \
         '{FIREWALL_CONFIRM_ARG}'."
    ))
}

/// `firewall_zone_rule <add|remove> <zone> <service|port> <value>`.
/// firewalld runs runtime and permanent rules separately; ufw writes its
/// persistent rule directly. The SSH confirmation contract is enforced here,
/// inside the privileged boundary, before any tool runs.
pub(crate) fn firewall_zone_rule_action(
    add: bool,
    zone: &str,
    kind: &str,
    value: &str,
    confirmed: bool,
) -> Result<(), String> {
    // The zone is empty only on the documented ufw path: ufw has no zone
    // concept. firewalld always needs a real zone.
    if firewalld_available() && zone.is_empty() {
        return Err("lcp-admin: a zone is required for a firewalld zone rule".to_string());
    }
    if !zone.is_empty() {
        firewall_zone_name_valid(zone)?;
    }
    match kind {
        "service" => firewall_service_name_valid(value)?,
        "port" => firewall_port_value_valid(value)?,
        other => return Err(format!("lcp-admin: the firewall rule kind must be service or port, got: {other}")),
    }

    // The guard runs after validation and before any command executes: a
    // refused operation must leave the tooling untouched.
    let guard = firewall_zone_rule_guard(kind, value, add);
    enforce_ssh_guard(guard, confirmed)?;

    if firewalld_available() {
        let flag = firewall_rule_flag(add, kind, value);
        let zone_flag = format!("--zone={zone}");
        let permanent_flag = "--permanent";
        return run_firewall_two_phase(
            FIREWALL_CMD_BIN,
            &[zone_flag.as_str(), flag.as_str()],
            &[zone_flag.as_str(), flag.as_str(), permanent_flag],
            "firewall-cmd",
            add,
        );
    }

    if let Some(ufw) = ufw_bin() {
        // Never discard the zone silently: ufw has no zone concept, so a
        // requested firewalld-style zone cannot be honored. Refuse with an
        // explicit explanation instead of implying the zone was modified.
        if !zone.is_empty() {
            return Err(format!(
                "lcp-admin: ufw has no firewalld-style zones; the requested zone '{zone}' \
                 cannot be honored — the rule '{value}' would apply globally. \
                 No rule was changed: submit a zone-less request or use a firewalld backend."
            ));
        }
        let mut args = Vec::with_capacity(3);
        if !add {
            args.push("delete");
        }
        args.push("allow");
        args.push(value);
        return run_firewall_program(ufw, &args, "ufw");
    }

    Err("lcp-admin: neither firewalld nor ufw is available".to_string())
}

/// `firewall_rich_rule <add|remove> <zone> <rule>`. firewalld only; ufw has
/// no rich-language equivalent and is refused explicitly. The rule string is
/// rebuilt from the parsed structure before the SSH guard evaluates it.
pub(crate) fn firewall_rich_rule_action(
    add: bool,
    zone: &str,
    rule: &str,
    confirmed: bool,
) -> Result<(), String> {
    // firewall_rich_rule is firewalld only: a zone is always required.
    if zone.is_empty() {
        return Err("lcp-admin: a zone is required for a firewalld rich rule".to_string());
    }
    firewall_zone_name_valid(zone)?;
    let parsed = firewall_rich_rule_valid(rule)?;

    let guard = firewall_rich_rule_guard(add, &parsed);
    enforce_ssh_guard(guard, confirmed)?;

    let rule = firewall_rich_rule_text(&parsed);
    if firewalld_available() {
        let flag = format!("--{}-rich-rule={rule}", if add { "add" } else { "remove" });
        let zone_flag = format!("--zone={zone}");
        let permanent_flag = "--permanent";
        return run_firewall_two_phase(
            FIREWALL_CMD_BIN,
            &[zone_flag.as_str(), flag.as_str()],
            &[zone_flag.as_str(), flag.as_str(), permanent_flag],
            "firewall-cmd",
            add,
        );
    }

    if ufw_bin().is_some() {
        return Err("lcp-admin: firewall_rich_rule is supported by firewalld only; ufw does not manage rich rules".to_string());
    }

    Err("lcp-admin: neither firewalld nor ufw is available".to_string())
}

/// Does this `ss` session line bind to the given local interface? The local
/// endpoint of session lines may carry the scope marker
/// `192.168.0.103%wlp1s0:22`. `None` means the line does not name an
/// interface at all — the caller treats that as "possibly this interface",
/// never as "provably elsewhere": the lockout risk must not be waved away
/// because a marker is missing.
pub(crate) fn ssh_session_binds_interface(line: &str, interface: &str) -> Option<bool> {
    if line.is_empty() || interface.is_empty() {
        return None;
    }
    let local = line.split_whitespace().nth(3)?;
    local.split_once('%').map(|(_, tail)| {
        tail.split(':').next() == Some(interface)
    })
}

/// True when any detected session could plausibly be carried by
/// `interface`. A session is provably elsewhere only when its scope marker
/// names a different interface.
pub(crate) fn ssh_sessions_touch_interface(sessions: &[String], interface: &str) -> bool {
    sessions
        .iter()
        .any(|line| ssh_session_binds_interface(line, interface) != Some(false))
}

/// Read-only probe: does the firewalld zone permit the ssh service? A probe
/// that cannot run or an explicit "no" both count as not permitting: the
/// guard then applies and, if it fires, explicit confirmation still allows
/// the operator to proceed — never a silent application.
pub(crate) fn firewall_zone_permits_ssh(zone: &str) -> bool {
    let Ok(program) = trusted_program(FIREWALL_CMD_BIN) else {
        return false;
    };
    if let Ok(output) = std::process::Command::new(program)
        .args(["--zone", zone, "--query-service=ssh"])
        .output()
    {
        output.status.success()
    } else {
        false
    }
}

/// The GROUP 4 SSH guard for interface-zone moves. The guard fires only
/// when the destination zone does not permit ssh AND the detected session
/// could plausibly be carried by the interface being moved. An inconclusive
/// session probe is handed down unchanged to the GROUP 2 warning/fail-open
/// path. `sessions` is computed exactly once per action by the caller and
/// reused by the enforcement: two probes could disagree and let a detected
/// session disappear between decisions.
///
/// The zone's ssh permission is probed only when a session was actually
/// seen: no session, no probe.
pub(crate) fn firewall_interface_zone_guard(
    zone: &str,
    interface: &str,
    sessions: Option<&[String]>,
) -> Option<FirewallSshGuard> {
    match sessions {
        Some(sessions) if sessions.is_empty() => None,
        Some(sessions) => {
            if firewall_zone_permits_ssh(zone)
                || !ssh_sessions_touch_interface(sessions, interface)
            {
                None
            } else {
                Some(FirewallSshGuard::MoveSshInterface)
            }
        }
        // Inconclusive: the guard variant still applies; enforcement warns
        // on stderr and proceeds per the approved GROUP 2 policy.
        None if firewall_zone_permits_ssh(zone) => None,
        None => Some(FirewallSshGuard::MoveSshInterface),
    }
}

/// `firewall_interface_zone <zone> <interface> [confirm]`. firewalld only:
/// ufw binds all interfaces globally and is refused explicitly before
/// anything runs. Runtime first, then permanent; a permanent failure after
/// runtime success reports the partial state and promises no rollback.
pub(crate) fn firewall_interface_zone_action(
    zone: &str,
    interface: &str,
    confirmed: bool,
) -> Result<(), String> {
    if zone.is_empty() {
        return Err("lcp-admin: a zone is required for an interface-zone binding".to_string());
    }
    firewall_zone_name_valid(zone)?;
    firewall_interface_name_valid(interface)?;

    if !firewalld_available() {
        if ufw_bin().is_some() {
            return Err(
                "lcp-admin: firewall_interface_zone is supported by firewalld only; ufw \
                 has no firewalld-style zones and binds interfaces globally"
                    .to_string(),
            );
        }
        return Err("lcp-admin: neither firewalld nor ufw is available".to_string());
    }

    // The SSH probe runs exactly once per action: guard computation and
    // enforcement share this single result, so a hypothetical second probe
    // can never disagree with the decision.
    let sessions = detect_ssh_sessions();
    let guard = firewall_interface_zone_guard(zone, interface, sessions.as_deref());
    enforce_ssh_guard_for_interface(guard, sessions.as_deref(), interface, confirmed)?;

    let zone_flag = format!("--zone={zone}");
    let change_flag = format!("--change-interface={interface}");
    run_firewall_program(
        FIREWALL_CMD_BIN,
        &[zone_flag.as_str(), change_flag.as_str()],
        "firewall-cmd",
    )?;
    if let Err(permanent_error) = run_firewall_program(
        FIREWALL_CMD_BIN,
        &[zone_flag.as_str(), change_flag.as_str(), "--permanent"],
        "firewall-cmd",
    ) {
        return Err(format!(
            "{permanent_error}; the interface {interface} was bound to zone {zone} at \
             runtime, but the persistent configuration was not"
        ));
    }
    Ok(())
}

/// `firewall_enable_hardened <firewalld|ufw> [confirm]`. Enables the chosen
/// backend with a deny-by-default posture. Confirmation is mandatory: both
/// backends can cut the administrator's network access. The backend is named
/// explicitly by the caller — there is no silent fallback, so an ambiguous or
/// unsupported host is refused instead of guessing.
pub(crate) fn firewall_enable_hardened_action(backend: &str, confirmed: bool) -> Result<(), String> {
    const FIREWALLD: &str = "firewalld";
    const UFW: &str = "ufw";
    if backend != FIREWALLD && backend != UFW {
        return Err(format!(
            "lcp-admin: the firewall backend must be firewalld or ufw, got: {backend}"
        ));
    }

    let firewalld = firewalld_available();
    let ufw = ufw_bin();
    match backend {
        FIREWALLD if !firewalld => {
            return Err(match ufw {
                Some(_) => "lcp-admin: firewalld is not installed on this host; \
                           ufw is the available firewall backend"
                    .to_string(),
                None => "lcp-admin: firewalld is not installed on this host".to_string(),
            })
        }
        UFW if ufw.is_none() => {
            return Err(if firewalld {
                "lcp-admin: ufw is not installed on this host; \
                 firewalld is the available firewall backend"
                    .to_string()
            } else {
                "lcp-admin: ufw is not installed on this host".to_string()
            })
        }
        FIREWALLD if !std::path::Path::new(SYSTEMCTL_BIN).is_file() => {
            return Err("lcp-admin: systemctl is not available; firewalld cannot be enabled".to_string())
        }
        _ => {}
    }

    // GROUP 3 safety policy: probe exactly once and fail closed. An
    // inconclusive probe is a hard stop even with explicit confirmation: the
    // operation applies a deny-by-default policy and could cut off an
    // undetected SSH session.
    let sessions = match detect_ssh_sessions() {
        Some(sessions) => sessions,
        None => {
            return Err(
                "lcp-admin: SSH session detection failed; hardening the firewall is blocked \
                 (fail closed) because it would restrict an undetected SSH session"
                    .to_string(),
            )
        }
    };

    // Confirmation is mandatory for both backends and both definite probe
    // results: an affirmative session list and a clean negative can both be
    // followed by a network-restricting change.
    if !confirmed {
        let detail = if sessions.is_empty() {
            " No active SSH session was visible, but the new policy still restricts network \
             access."
                .to_string()
        } else {
            format!(
                " Active SSH session(s) detected: {}.",
                sessions.join("; ")
            )
        };
        return Err(format!(
            "CONFIRMATION_REQUIRED: Enabling {backend} with a deny-by-default policy can \
             interrupt network access, including the SSH session used to administer this \
             host.{detail} Retry the same action with the explicit 'confirm' argument to \
             proceed."
        ));
    }

    match backend {
        FIREWALLD => {
            run_firewall_program(SYSTEMCTL_BIN, &["enable", "--now", "firewalld"], "systemctl")?;
            if let Err(runtime_error) = run_firewall_program(
                FIREWALL_CMD_BIN,
                &["--set-default-zone=drop"],
                "firewall-cmd",
            ) {
                return Err(format!(
                    "{runtime_error}; firewalld was enabled and is running, but its default \
                     zone was not changed to drop and the permanent configuration was not \
                     updated"
                ));
            }
            if let Err(permanent_error) = run_firewall_program(
                FIREWALL_CMD_BIN,
                &["--set-default-zone=drop", "--permanent"],
                "firewall-cmd",
            ) {
                return Err(format!(
                    "{permanent_error}; the default zone was set to drop at runtime, but the \
                     persistent configuration was not"
                ));
            }
        }
        _ => {
            let ufw = ufw_bin().expect("ufw availability checked above");
            run_firewall_program(ufw, &["default", "deny", "incoming"], "ufw")?;
            if let Err(enable_error) = run_firewall_program(ufw, &["--force", "enable"], "ufw") {
                return Err(format!(
                    "{enable_error}; the default incoming policy was set to deny, but ufw was \
                     not enabled"
                ));
            }
        }
    }
    Ok(())
}

/// `firewall_panic <enable|disable> [confirm]`. firewalld only: ufw has no
/// panic mode and is refused explicitly before anything runs. Enabling runs
/// the GROUP 3 fail-closed SSH guard inside the helper; disabling needs no
/// confirmation. Panic applies globally: there is no zone argument.
pub(crate) fn firewall_panic_action(enable: bool, confirmed: bool) -> Result<(), String> {
    if !firewalld_available() {
        if ufw_bin().is_some() {
            return Err(
                "lcp-admin: firewall_panic is supported by firewalld only; ufw has no panic mode"
                    .to_string(),
            );
        }
        return Err("lcp-admin: neither firewalld nor ufw is available".to_string());
    }

    // GROUP 3 SSH guard for enabling: unlike GROUP 2's guards this one
    // fails CLOSED — an inconclusive probe blocks panic enablement even
    // with explicit confirmation, because panic mode severs every
    // connection.
    if enable {
        match detect_ssh_sessions() {
            Some(sessions) if !sessions.is_empty() && !confirmed => {
                return Err(format!(
                    "CONFIRMATION_REQUIRED: Enabling firewalld panic mode with an active SSH \
                     session ({}) detected by lcp-admin will sever every connection, including \
                     the session you are working from. Retry the same action with the explicit \
                     'confirm' argument to proceed.",
                    sessions.join("; ")
                ));
            }
            Some(_) => {}
            None => {
                return Err(
                    "lcp-admin: SSH session detection failed; enabling panic mode is blocked \
                     (fail closed) because it would cut off an undetected SSH session"
                        .to_string(),
                );
            }
        }
    }

    // Panic mode is a runtime-only switch. `firewall-cmd` rejects combining
    // --panic-on/--panic-off with --permanent, and there is no persistent
    // panic state to write, so a second "permanent" phase would turn a
    // successful toggle into a false failure.
    let arg = if enable { "--panic-on" } else { "--panic-off" };
    run_firewall_program(FIREWALL_CMD_BIN, &[arg], "firewall-cmd")
}
