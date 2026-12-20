// ─── Firewall validators (migration batch 4) ─────────────────────────────────
//
// firewalld and ufw both expose command-line interfaces, but the panel may not
// pass their raw arguments through. Every operand is checked here before a
// privileged command can see it. The validators accept the narrow grammar the
// panel itself can produce; anything richer is refused until it is designed.

/// A firewalld zone name: one to 64 ASCII letters, digits, underscores or
/// dashes. Predefined zones include mixed case (`FedoraWorkstation`).
pub fn firewall_zone_name_valid(value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > 64 {
        return Err("The firewall zone name must be 1 to 64 characters.".to_string());
    }
    let first = value.chars().next().expect("non-empty zone name");
    if !first.is_ascii_alphanumeric() {
        return Err(format!("The firewall zone name must start with a letter or digit: {value}"));
    }
    if !value.is_ascii()
        || !value.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '_' | '-')
        })
    {
        return Err(format!("The firewall zone name contains unsafe characters: {value}"));
    }
    Ok(())
}

/// A firewalld service name: lowercase ASCII word characters only. The
/// firewalld service definition is responsible for whether the name exists.
pub fn firewall_service_name_valid(value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > 64 {
        return Err("The firewall service name must be 1 to 64 characters.".to_string());
    }
    let mut chars = value.chars();
    let first = chars.next().expect("non-empty service name");
    if !first.is_ascii_lowercase() && !first.is_ascii_digit() {
        return Err(format!("The firewall service name must start with a lowercase letter or digit: {value}"));
    }
    if !value.chars().all(|c| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-')
    }) {
        return Err(format!("The firewall service name contains unsafe characters: {value}"));
    }
    Ok(())
}

/// Protocols firewalld accepts for an IP port.
const FIREWALL_PORT_PROTOCOLS: &[&str] = &["tcp", "udp", "sctp", "dccp"];

fn firewall_port_number_valid(part: &str) -> Result<(), String> {
    if part.is_empty() || part.len() > 5 {
        return Err(format!("The firewall port number is out of range: {part}"));
    }
    if !part.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("The firewall port number is not numeric: {part}"));
    }
    let value: u32 = part
        .parse()
        .map_err(|_| format!("The firewall port number is not numeric: {part}"))?;
    if value == 0 || value > 65535 {
        return Err(format!("The firewall port number must be 1 to 65535: {part}"));
    }
    Ok(())
}

fn firewall_port_part_valid(value: &str) -> Result<(), String> {
    match value.split_once('-') {
        Some((start, end)) => {
            firewall_port_number_valid(start)?;
            firewall_port_number_valid(end)?;
            let start: u32 = start.parse().unwrap_or(0);
            let end: u32 = end.parse().unwrap_or(0);
            if start > end {
                return Err(format!("The firewall port range starts after it ends: {value}"));
            }
            Ok(())
        }
        None => firewall_port_number_valid(value),
    }
}

/// A firewalld port value: `22/tcp`, `53/udp` or an inclusive range such as
/// `1025-65535/tcp`.
pub fn firewall_port_value_valid(value: &str) -> Result<(), String> {
    let Some((ports, protocol)) = value.split_once('/') else {
        return Err(format!("The firewall port must include a protocol: {value}"));
    };
    if !FIREWALL_PORT_PROTOCOLS.contains(&protocol) {
        return Err(format!(
            "The firewall port protocol must be one of {}: {protocol}",
            FIREWALL_PORT_PROTOCOLS.join(", ")
        ));
    }
    firewall_port_part_valid(ports)
}

/// A Linux network interface name: at most 15 bytes, no path separators and
/// no characters outside the kernel's interface-name alphabet.
pub fn firewall_interface_name_valid(value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > 15 {
        return Err("The firewall interface name must be 1 to 15 bytes.".to_string());
    }
    let first = value.chars().next().expect("non-empty interface name");
    if !first.is_ascii_alphanumeric() {
        return Err(format!("The firewall interface name must start with a letter or digit: {value}"));
    }
    if !value.is_ascii()
        || !value.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':')
        })
    {
        return Err(format!("The firewall interface name contains unsafe characters: {value}"));
    }
    Ok(())
}

/// The family a rich rule applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirewallRichRuleFamily {
    Ipv4,
    Ipv6,
}

/// One source or destination address, optionally with an explicit prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FirewallRichAddress {
    pub address: std::net::IpAddr,
    pub prefix: Option<u8>,
}

/// The element a rich rule matches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FirewallRichRuleElement {
    Service(String),
    Port { port: String, protocol: String },
    Protocol(String),
}

/// The action a rich rule applies to its matching element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirewallRichRuleAction {
    Accept,
    Reject,
    Drop,
}

/// A parsed and validated firewalld rich rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirewallRichRule {
    pub family: FirewallRichRuleFamily,
    pub source: Option<FirewallRichAddress>,
    pub destination: Option<FirewallRichAddress>,
    pub element: FirewallRichRuleElement,
    pub action: FirewallRichRuleAction,
}

const FIREWALL_RICH_RULE_MAX: usize = 512;

fn rich_attr<'a>(token: &'a str, key: &str) -> Result<&'a str, String> {
    let prefix = format!("{key}=\"");
    if !token.starts_with(prefix.as_str()) || !token.ends_with('"') {
        return Err(format!("The rich rule expected {key} with a quoted value, got: {token}"));
    }
    let value = &token[prefix.len()..token.len() - 1];
    if value.contains('"')
        || value.chars().any(|c| c.is_control())
    {
        return Err(format!("The rich rule {key} value contains unsafe characters."));
    }
    Ok(value)
}

fn rich_address_valid(
    token: &str,
    family: FirewallRichRuleFamily,
) -> Result<FirewallRichAddress, String> {
    let value = rich_attr(token, "address")?;
    let (address_text, prefix_text) = match value.split_once('/') {
        Some((address, prefix)) => (address, Some(prefix)),
        None => (value, None),
    };
    let prefix = match prefix_text {
        Some(text) => {
            if text.is_empty() || text.len() > 3 || !text.chars().all(|c| c.is_ascii_digit()) {
                return Err(format!("The rich rule address prefix is invalid: {value}"));
            }
            let prefix: u8 = text
                .parse()
                .map_err(|_| format!("The rich rule address prefix is invalid: {value}"))?;
            let max = match family {
                FirewallRichRuleFamily::Ipv4 => 32,
                FirewallRichRuleFamily::Ipv6 => 128,
            };
            if prefix > max {
                return Err(format!("The rich rule address prefix is too large for this family: {value}"));
            }
            Some(prefix)
        }
        None => None,
    };
    let address = match family {
        FirewallRichRuleFamily::Ipv4 => address_text.parse::<std::net::Ipv4Addr>().map(std::net::IpAddr::V4),
        FirewallRichRuleFamily::Ipv6 => address_text.parse::<std::net::Ipv6Addr>().map(std::net::IpAddr::V6),
    }
    .map_err(|_| format!("The rich rule address is not a valid address for this family: {value}"))?;
    Ok(FirewallRichAddress { address, prefix })
}

fn rich_protocol_value_valid(value: &str) -> Result<String, String> {
    if value.chars().all(|c| c.is_ascii_digit()) {
        if value.len() > 1 && value.starts_with('0') {
            return Err(format!("The rich rule protocol number must not have a leading zero: {value}"));
        }
        let number: u32 = value
            .parse()
            .map_err(|_| format!("The rich rule protocol number is invalid: {value}"))?;
        if number == 0 || number > 255 {
            return Err(format!("The rich rule protocol number must be 1 to 255: {value}"));
        }
        return Ok(number.to_string());
    }
    if value.is_empty() || value.len() > 32 {
        return Err(format!("The rich rule protocol value is invalid: {value}"));
    }
    let mut chars = value.chars();
    let first = chars.next().expect("non-empty protocol value");
    if !first.is_ascii_lowercase() && !first.is_ascii_digit() {
        return Err(format!("The rich rule protocol value is invalid: {value}"));
    }
    if !value.chars().all(|c| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-')
    }) {
        return Err(format!("The rich rule protocol value is invalid: {value}"));
    }
    Ok(value.to_string())
}

/// Parse and validate the firewalld rich-language subset supported by the
/// panel. Anything outside this subset is refused, including logging, limits,
/// priority, marking and port forwarding.
pub fn firewall_rich_rule_valid(rule: &str) -> Result<FirewallRichRule, String> {
    if rule.is_empty() || rule.len() > FIREWALL_RICH_RULE_MAX {
        return Err(format!(
            "The rich rule must be 1 to {FIREWALL_RICH_RULE_MAX} bytes."
        ));
    }
    if rule.chars().any(|c| c.is_control()) {
        return Err("The rich rule contains control characters.".to_string());
    }

    let tokens: Vec<&str> = rule.split_ascii_whitespace().collect();
    if tokens.first() != Some(&"rule") {
        return Err("The rich rule must start with 'rule'.".to_string());
    }
    let family_token = tokens.get(1).copied().unwrap_or("");
    let family = match rich_attr(family_token, "family")? {
        "ipv4" => FirewallRichRuleFamily::Ipv4,
        "ipv6" => FirewallRichRuleFamily::Ipv6,
        other => return Err(format!("The rich rule family must be ipv4 or ipv6, got: {other}")),
    };

    let mut index = 2;

    // The accepted grammar is fixed: an optional source, an optional
    // destination, exactly one element and exactly one action. Parse the
    // phases in order; a token in the wrong phase is a grammar error.
    let mut source = None;
    if tokens.get(index) == Some(&"source") {
        let token = tokens.get(index + 1).copied().unwrap_or("");
        source = Some(rich_address_valid(token, family)?);
        index += 2;
    }
    if tokens.get(index) == Some(&"source") {
        return Err("The rich rule has more than one source.".to_string());
    }

    let mut destination = None;
    if tokens.get(index) == Some(&"destination") {
        let token = tokens.get(index + 1).copied().unwrap_or("");
        destination = Some(rich_address_valid(token, family)?);
        index += 2;
    }
    if tokens.get(index) == Some(&"destination") {
        return Err("The rich rule has more than one destination.".to_string());
    }
    if tokens.get(index) == Some(&"source") {
        return Err("The rich rule source must precede destination.".to_string());
    }

    let element_token = tokens.get(index).copied().unwrap_or("");
    let element = match element_token {
        "service" => {
            let token = tokens.get(index + 1).copied().unwrap_or("");
            let name = rich_attr(token, "name")?;
            firewall_service_name_valid(name)?;
            index += 2;
            FirewallRichRuleElement::Service(name.to_string())
        }
        "port" => {
            let port_token = tokens.get(index + 1).copied().unwrap_or("");
            let protocol_token = tokens.get(index + 2).copied().unwrap_or("");
            let port = rich_attr(port_token, "port")?;
            let protocol = rich_attr(protocol_token, "protocol")?;
            if !FIREWALL_PORT_PROTOCOLS.contains(&protocol) {
                return Err(format!(
                    "The rich rule port protocol must be one of {}: {protocol}",
                    FIREWALL_PORT_PROTOCOLS.join(", ")
                ));
            }
            firewall_port_part_valid(port)?;
            index += 3;
            FirewallRichRuleElement::Port {
                port: port.to_string(),
                protocol: protocol.to_string(),
            }
        }
        "protocol" => {
            let token = tokens.get(index + 1).copied().unwrap_or("");
            let value = rich_attr(token, "value")?;
            index += 2;
            FirewallRichRuleElement::Protocol(rich_protocol_value_valid(value)?)
        }
        "source" | "destination" => {
            return Err("The rich rule source and destination must precede its element.".to_string())
        }
        "" => return Err("The rich rule must contain an element.".to_string()),
        other => {
            return Err(format!("The rich rule must contain an element, got: {other}"));
        }
    };
    if matches!(tokens.get(index).copied(), Some("service" | "port" | "protocol")) {
        return Err("The rich rule has more than one element.".to_string());
    }
    if matches!(tokens.get(index).copied(), Some("source" | "destination")) {
        return Err("The rich rule source and destination must precede its element.".to_string());
    }

    let action_token = tokens.get(index).copied().unwrap_or("");
    let action = match action_token {
        "accept" => FirewallRichRuleAction::Accept,
        "reject" => FirewallRichRuleAction::Reject,
        "drop" => FirewallRichRuleAction::Drop,
        "service" | "port" | "protocol" => return Err("The rich rule has more than one element.".to_string()),
        "source" | "destination" => {
            return Err("The rich rule source and destination must precede its element.".to_string())
        }
        "" => return Err("The rich rule must contain accept, reject or drop.".to_string()),
        other => {
            return Err(format!(
                "The rich rule must contain accept, reject or drop, got: {other}"
            ));
        }
    };
    index += 1;

    if tokens.get(index).is_some_and(|token| matches!(*token, "accept" | "reject" | "drop")) {
        return Err("The rich rule has more than one action.".to_string());
    }
    if index != tokens.len() {
        return Err("The rich rule has content after its action.".to_string());
    }

    Ok(FirewallRichRule {
        family,
        source,
        destination,
        element,
        action,
    })
}
