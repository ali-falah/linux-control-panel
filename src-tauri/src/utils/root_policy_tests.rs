#[cfg(test)]
mod firewall_policy_tests {
    use super::{
        firewall_interface_name_valid, firewall_port_value_valid, firewall_rich_rule_valid,
        firewall_service_name_valid, firewall_zone_name_valid,
        FirewallRichRuleAction, FirewallRichRuleElement, FirewallRichRuleFamily,
    };

    #[test]
    fn firewall_zone_name_accepts_predefined_and_custom() {
        for zone in [
            "FedoraWorkstation",
            "FedoraServer",
            "public",
            "trusted",
            "drop",
            "custom-zone",
            "zone_1",
        ] {
            assert!(firewall_zone_name_valid(zone).is_ok(), "zone must pass: {zone}");
        }
    }

    #[test]
    fn firewall_zone_name_rejects_empty_and_too_long() {
        assert!(firewall_zone_name_valid("").is_err(), "empty zone must be refused");
        assert!(
            firewall_zone_name_valid(&"a".repeat(65)).is_err(),
            "oversized zone must be refused"
        );
    }

    #[test]
    fn firewall_zone_name_rejects_punctuation_and_path_parts() {
        for zone in ["public/ssh", "public ssh", "public;", "..", ".", "public,drop", "public@host"] {
            assert!(firewall_zone_name_valid(zone).is_err(), "zone must be refused: {zone}");
        }
    }

    #[test]
    fn firewall_service_name_accepts_common_services() {
        for service in ["ssh", "http", "https", "dhcpv6-client", "my-service", "my_service", "7zip"] {
            assert!(firewall_service_name_valid(service).is_ok(), "service must pass: {service}");
        }
    }

    #[test]
    fn firewall_service_name_rejects_bad_shape() {
        for service in ["", "SSH", "https/local", "https ssh", ".ssh", "-ssh", "https;"] {
            assert!(firewall_service_name_valid(service).is_err(), "service must be refused: {service}");
        }
    }

    #[test]
    fn firewall_port_value_accepts_single_ports() {
        for port in ["1/tcp", "22/tcp", "53/udp", "5353/sctp", "5353/dccp", "65535/tcp"] {
            assert!(firewall_port_value_valid(port).is_ok(), "port must pass: {port}");
        }
    }

    #[test]
    fn firewall_port_value_accepts_ranges() {
        for port in ["1025-65535/tcp", "8000-8001/udp", "1-1024/sctp"] {
            assert!(firewall_port_value_valid(port).is_ok(), "range must pass: {port}");
        }
    }

    #[test]
    fn firewall_port_value_rejects_bad_numbers() {
        for port in ["0/tcp", "65536/tcp", "+22/tcp", "22 /tcp", "", "abc/tcp", "22"] {
            assert!(firewall_port_value_valid(port).is_err(), "port must be refused: {port}");
        }
    }

    #[test]
    fn firewall_port_value_rejects_bad_protocols() {
        for port in ["22/TCP", "22/icmp", "22/tacp", "22/tcp ", "8000-8001/udp/extra"] {
            assert!(firewall_port_value_valid(port).is_err(), "protocol must be refused: {port}");
        }
    }

    #[test]
    fn firewall_port_value_rejects_inverted_or_open_ranges() {
        for port in ["-1/tcp", "65535-1/tcp", "8000-/tcp", "-8000/tcp", "8000-8000-8001/tcp"] {
            assert!(firewall_port_value_valid(port).is_err(), "range must be refused: {port}");
        }
    }

    #[test]
    fn firewall_interface_name_accepts_real_linux_ifnames() {
        for ifname in ["lo", "wlp1s0", "wlp0s20f0u3", "enp3s0", "br-lan", "vlan.10", "eth0:1"] {
            assert!(firewall_interface_name_valid(ifname).is_ok(), "iface must pass: {ifname}");
        }
    }

    #[test]
    fn firewall_interface_name_rejects_empty_and_too_long() {
        assert!(firewall_interface_name_valid("").is_err(), "empty interface must be refused");
        assert!(
            firewall_interface_name_valid(&"a".repeat(16)).is_err(),
            "oversized interface name must be refused"
        );
    }

    #[test]
    fn firewall_interface_name_rejects_path_and_control_characters() {
        for ifname in ["../eth0", "eth0/iface", "eth 0", "eth\0", "eth;0", "eth\n"] {
            assert!(firewall_interface_name_valid(ifname).is_err(), "iface must be refused: {ifname}");
        }
    }

    #[test]
    fn firewall_rich_rule_accepts_service() {
        let rule = firewall_rich_rule_valid(r#"rule family="ipv4" service name="ssh" accept"#).unwrap();
        assert_eq!(rule.family, FirewallRichRuleFamily::Ipv4);
        assert_eq!(rule.source, None);
        assert_eq!(rule.destination, None);
        assert_eq!(rule.element, FirewallRichRuleElement::Service("ssh".to_string()));
        assert_eq!(rule.action, FirewallRichRuleAction::Accept);
    }

    #[test]
    fn firewall_rich_rule_accepts_port_and_protocol() {
        let rule = firewall_rich_rule_valid(
            r#"rule family="ipv6" source address="::1" port port="5353" protocol="udp" reject"#,
        ).unwrap();
        assert_eq!(rule.family, FirewallRichRuleFamily::Ipv6);
        assert_eq!(rule.source.unwrap().prefix, None);
        assert_eq!(
            rule.element,
            FirewallRichRuleElement::Port { port: "5353".to_string(), protocol: "udp".to_string() }
        );
        assert_eq!(rule.action, FirewallRichRuleAction::Reject);
    }

    #[test]
    fn firewall_rich_rule_accepts_numeric_protocol() {
        let rule = firewall_rich_rule_valid(
            r#"rule family="ipv4" protocol value="47" accept"#,
        ).unwrap();
        assert_eq!(rule.element, FirewallRichRuleElement::Protocol("47".to_string()));
    }

    #[test]
    fn firewall_rich_rule_accepts_source_and_destination() {
        let rule = firewall_rich_rule_valid(
            r#"rule family="ipv4" source address="192.168.1.0/24" destination address="10.0.0.5/32" port port="8080" protocol="tcp" drop"#,
        ).unwrap();
        assert_eq!(rule.source.unwrap().prefix, Some(24));
        assert_eq!(rule.destination.unwrap().prefix, Some(32));
        assert_eq!(rule.action, FirewallRichRuleAction::Drop);
    }

    #[test]
    fn firewall_rich_rule_accepts_ipv6_prefixes_and_port_ranges() {
        let rule = firewall_rich_rule_valid(
            r#"rule family="ipv6" source address="2001:db8::/32" port port="1025-65535" protocol="tcp" accept"#,
        ).unwrap();
        assert_eq!(rule.source.unwrap().prefix, Some(32));
        assert_eq!(
            rule.element,
            FirewallRichRuleElement::Port { port: "1025-65535".to_string(), protocol: "tcp".to_string() }
        );
    }

    #[test]
    fn firewall_rich_rule_accepts_broad_cidrs_as_valid_input() {
        for rule in [
            r#"rule family="ipv4" source address="0.0.0.0/0" service name="ssh" drop"#,
            r#"rule family="ipv6" source address="::/0" service name="ssh" reject"#,
        ] {
            assert!(firewall_rich_rule_valid(rule).is_ok(), "broad CIDR must be syntactically valid: {rule}");
        }
    }

    #[test]
    fn firewall_rich_rule_rejects_family_and_address_mismatch() {
        for rule in [
            r#"rule family="ipv4" source address="::1" service name="ssh" accept"#,
            r#"rule family="ipv6" destination address="10.0.0.5" service name="ssh" accept"#,
        ] {
            assert!(firewall_rich_rule_valid(rule).is_err(), "mismatched family must be refused: {rule}");
        }
    }

    #[test]
    fn firewall_rich_rule_rejects_missing_or_unknown_family() {
        for rule in [
            r#"rule service name="ssh" accept"#,
            r#"rule family="any" service name="ssh" accept"#,
            r#"rule family="ipv4 service name="ssh" accept"#,
        ] {
            assert!(firewall_rich_rule_valid(rule).is_err(), "family must be refused: {rule}");
        }
    }

    #[test]
    fn firewall_rich_rule_rejects_invalid_prefixes() {
        for rule in [
            r#"rule family="ipv4" source address="10.0.0.0/33" service name="ssh" accept"#,
            r#"rule family="ipv4" source address="10.0.0.0/abc" service name="ssh" accept"#,
            r#"rule family="ipv6" source address="::/129" service name="ssh" accept"#,
        ] {
            assert!(firewall_rich_rule_valid(rule).is_err(), "prefix must be refused: {rule}");
        }
    }

    #[test]
    fn firewall_rich_rule_rejects_advanced_keywords() {
        for rule in [
            r#"rule family="ipv4" priority="-1000" service name="ssh" accept"#,
            r#"rule family="ipv4" service name="ssh" log prefix="blocked" accept"#,
            r#"rule family="ipv4" service name="ssh" mark set="0x1" accept"#,
            r#"rule family="ipv4" forward-port port="22" protocol="tcp" to-port="2222" accept"#,
            r#"rule family="ipv4" source not address="10.0.0.0/8" service name="ssh" accept"#,
            r#"rule family="ipv4" mac address="de:ad:be:ef:00:00" service name="ssh" accept"#,
            r#"rule family="ipv4" ipset="admins" service name="ssh" accept"#,
            r#"rule family="ipv4" masquerade"#,
        ] {
            assert!(firewall_rich_rule_valid(rule).is_err(), "advanced keyword must be refused: {rule}");
        }
    }

    #[test]
    fn firewall_rich_rule_rejects_bad_ports_and_protocols() {
        for rule in [
            r#"rule family="ipv4" port port="0" protocol="tcp" accept"#,
            r#"rule family="ipv4" port port="65536" protocol="tcp" accept"#,
            r#"rule family="ipv4" port port="11-10" protocol="tcp" accept"#,
            r#"rule family="ipv4" port port="22" protocol="icmp" accept"#,
            r#"rule family="ipv4" protocol value="0" accept"#,
            r#"rule family="ipv4" protocol value="256" accept"#,
            r#"rule family="ipv4" protocol value="ICMP" accept"#,
        ] {
            assert!(firewall_rich_rule_valid(rule).is_err(), "port or protocol must be refused: {rule}");
        }
    }

    #[test]
    fn firewall_rich_rule_rejects_unbalanced_quotes_and_trailing_garbage() {
        for rule in [
            r#"rule family="ipv4" service name="ssh accept"#,
            r#"rule family="ipv4" service name="ssh" accept extra"#,
            r#"rule family="ipv4" service name="ssh" accept accept"#,
        ] {
            assert!(firewall_rich_rule_valid(rule).is_err(), "malformed rule must be refused: {rule}");
        }
    }

    #[test]
    fn firewall_rich_rule_rejects_empty_overlong_and_control() {
        assert!(firewall_rich_rule_valid("").is_err(), "empty rule must be refused");
        let oversized = format!("rule family=\"ipv4\" service name=\"ssh\" {}", "x".repeat(512));
        assert!(
            firewall_rich_rule_valid(&oversized).is_err(),
            "oversized rule must be refused"
        );
        assert!(
            firewall_rich_rule_valid("rule\nfamily=\"ipv4\" service name=\"ssh\" accept").is_err(),
            "control character must be refused"
        );
    }

    #[test]
    fn firewall_rich_rule_rejects_missing_element_or_action() {
        for rule in [
            r#"rule family="ipv4" accept"#,
            r#"rule family="ipv4" service name="ssh""#,
        ] {
            assert!(firewall_rich_rule_valid(rule).is_err(), "incomplete rule must be refused: {rule}");
        }
    }

    #[test]
    fn firewall_rich_rule_rejects_unsupported_elements() {
        for rule in [
            r#"rule family="ipv4" icmp-block name="echo-request" accept"#,
            r#"rule family="ipv4" icmp-type name="echo-reply" accept"#,
            r#"rule family="ipv4" source-port port="1025" protocol="tcp" accept"#,
        ] {
            assert!(firewall_rich_rule_valid(rule).is_err(), "unsupported element must be refused: {rule}");
        }
    }

    #[test]
    fn firewall_rich_rule_rejects_duplicate_source_destination_and_element() {
        for rule in [
            r#"rule family="ipv4" source address="10.0.0.1" source address="10.0.0.2" service name="ssh" accept"#,
            r#"rule family="ipv4" destination address="10.0.0.1" destination address="10.0.0.2" service name="ssh" accept"#,
            r#"rule family="ipv4" service name="ssh" protocol value="icmp" accept"#,
        ] {
            assert!(firewall_rich_rule_valid(rule).is_err(), "duplicate component must be refused: {rule}");
        }
    }

    #[test]
    fn firewall_rich_rule_rejects_bad_protocol_values() {
        for rule in [
            r#"rule family="ipv4" protocol value="256" accept"#,
            r#"rule family="ipv4" protocol value="01" accept"#,
            r#"rule family="ipv4" protocol value="-gre" accept"#,
        ] {
            assert!(firewall_rich_rule_valid(rule).is_err(), "protocol value must be refused: {rule}");
        }
    }

    #[test]
    fn firewall_rich_rule_accepts_named_protocol() {
        let rule = firewall_rich_rule_valid(r#"rule family="ipv4" protocol value="gre" accept"#).unwrap();
        assert_eq!(rule.element, FirewallRichRuleElement::Protocol("gre".to_string()));
    }

    #[test]
    fn firewall_rich_rule_rejects_ipv4_prefix_256() {
        assert!(
            firewall_rich_rule_valid(r#"rule family="ipv4" source address="10.0.0.0/256" service name="ssh" accept"#).is_err(),
            "IPv4 /256 must be refused without panicking"
        );
    }

    #[test]
    fn firewall_rich_rule_rejects_ipv4_prefix_999() {
        assert!(
            firewall_rich_rule_valid(r#"rule family="ipv4" source address="10.0.0.0/999" service name="ssh" accept"#).is_err(),
            "IPv4 /999 must be refused without panicking"
        );
    }

    #[test]
    fn firewall_rich_rule_rejects_ipv6_prefix_256() {
        assert!(
            firewall_rich_rule_valid(r#"rule family="ipv6" source address="::1/256" service name="ssh" accept"#).is_err(),
            "IPv6 /256 must be refused without panicking"
        );
    }

    #[test]
    fn firewall_rich_rule_rejects_ipv6_prefix_999() {
        assert!(
            firewall_rich_rule_valid(r#"rule family="ipv6" source address="::1/999" service name="ssh" accept"#).is_err(),
            "IPv6 /999 must be refused without panicking"
        );
    }
}

#[cfg(test)]
mod firewall_ordering_tests {
    use super::{
        firewall_interface_name_valid, firewall_rich_rule_valid, firewall_zone_name_valid,
        FirewallRichRuleAction, FirewallRichRuleElement,
    };

    #[test]
    fn firewall_zone_name_rejects_leading_hyphen() {
        for zone in ["-public", "-", "-_zone", "-1"] {
            assert!(firewall_zone_name_valid(zone).is_err(), "leading hyphen must be refused: {zone}");
        }
    }

    #[test]
    fn firewall_interface_name_rejects_leading_hyphen() {
        for ifname in ["-eth0", "-lo", "-wlp1s0", "-1"] {
            assert!(firewall_interface_name_valid(ifname).is_err(), "leading hyphen must be refused: {ifname}");
        }
    }

    #[test]
    fn firewall_zone_and_interface_valid_names_remain_accepted() {
        for zone in ["public", "FedoraWorkstation", "br-lan"] {
            assert!(firewall_zone_name_valid(zone).is_ok(), "zone must remain accepted: {zone}");
        }
        for ifname in ["br-lan", "vlan.10", "eth0:1"] {
            assert!(firewall_interface_name_valid(ifname).is_ok(), "interface must remain accepted: {ifname}");
        }
    }

    #[test]
    fn firewall_rich_rule_rejects_source_after_element() {
        assert!(
            firewall_rich_rule_valid(r#"rule family="ipv4" service name="ssh" source address="10.0.0.1" accept"#).is_err(),
            "source after element must be refused"
        );
    }

    #[test]
    fn firewall_rich_rule_rejects_destination_after_element() {
        assert!(
            firewall_rich_rule_valid(r#"rule family="ipv4" service name="ssh" destination address="10.0.0.2" accept"#).is_err(),
            "destination after element must be refused"
        );
    }

    #[test]
    fn firewall_rich_rule_rejects_destination_before_source() {
        assert!(
            firewall_rich_rule_valid(r#"rule family="ipv4" destination address="10.0.0.2" source address="10.0.0.1" service name="ssh" accept"#).is_err(),
            "destination before source must be refused"
        );
    }

    #[test]
    fn firewall_rich_rule_accepts_source_and_destination_in_order() {
        let rule = firewall_rich_rule_valid(
            r#"rule family="ipv4" source address="192.168.1.0/24" destination address="10.0.0.5/32" service name="ssh" accept"#,
        ).unwrap();
        assert_eq!(rule.source.unwrap().prefix, Some(24));
        assert_eq!(rule.destination.unwrap().prefix, Some(32));
        assert_eq!(rule.element, FirewallRichRuleElement::Service("ssh".to_string()));
        assert_eq!(rule.action, FirewallRichRuleAction::Accept);
    }

    #[test]
    fn firewall_rich_rule_accepts_source_without_destination() {
        let rule = firewall_rich_rule_valid(r#"rule family="ipv4" source address="10.0.0.1" service name="ssh" accept"#).unwrap();
        assert!(rule.source.is_some());
        assert_eq!(rule.destination, None);
        assert_eq!(rule.element, FirewallRichRuleElement::Service("ssh".to_string()));
    }

    #[test]
    fn firewall_rich_rule_accepts_destination_without_source() {
        let rule = firewall_rich_rule_valid(r#"rule family="ipv4" destination address="10.0.0.2" service name="ssh" accept"#).unwrap();
        assert_eq!(rule.source, None);
        assert!(rule.destination.is_some());
        assert_eq!(rule.element, FirewallRichRuleElement::Service("ssh".to_string()));
    }

    #[test]
    fn firewall_rich_rule_rejects_duplicate_source() {
        assert!(
            firewall_rich_rule_valid(r#"rule family="ipv4" source address="10.0.0.1" source address="10.0.0.2" service name="ssh" accept"#).is_err(),
            "duplicate source must be refused"
        );
    }

    #[test]
    fn firewall_rich_rule_rejects_duplicate_destination() {
        assert!(
            firewall_rich_rule_valid(r#"rule family="ipv4" destination address="10.0.0.1" destination address="10.0.0.2" service name="ssh" accept"#).is_err(),
            "duplicate destination must be refused"
        );
    }

    #[test]
    fn firewall_rich_rule_rejects_multiple_elements() {
        assert!(
            firewall_rich_rule_valid(r#"rule family="ipv4" service name="ssh" protocol value="icmp" accept"#).is_err(),
            "multiple elements must be refused"
        );
    }

    #[test]
    fn firewall_rich_rule_rejects_multiple_actions() {
        assert!(
            firewall_rich_rule_valid(r#"rule family="ipv4" service name="ssh" accept drop"#).is_err(),
            "multiple actions must be refused"
        );
    }

    #[test]
    fn firewall_rich_rule_rejects_missing_element() {
        assert!(
            firewall_rich_rule_valid(r#"rule family="ipv4" accept"#).is_err(),
            "missing element must be refused"
        );
    }

    #[test]
    fn firewall_rich_rule_rejects_missing_action() {
        assert!(
            firewall_rich_rule_valid(r#"rule family="ipv4" service name="ssh""#).is_err(),
            "missing action must be refused"
        );
    }
}

#[cfg(test)]
mod argument_policy_tests {
    use super::{
        classify_repo_origin, ensure_arguments_for_program as check, ensure_program_allowed,
        is_system_owned_repo_path, is_uuid, nmcli_import_allowed_dirs, nmcli_import_path_valid,
        repo_id_is_protected, repo_override_id_valid, repo_override_option_valid,
        AUDIT_LOG_AUTH_SELECTOR, AUDIT_LOG_AUDIT_SELECTOR, HELPER_CLEAR_VALUE,
        READ_AUDIT_LOG_ACTION, REPO_ALLOWED_DIRS, RepoOrigin,
    };

    #[test]
    fn privileged_smartctl_is_not_on_the_generic_allow_list() {
        assert!(
            ensure_program_allowed("/usr/bin/smartctl").is_err(),
            "the generic smartctl channel must be closed; SMART named actions are the only root path"
        );
    }

    #[test]
    fn system_owned_repo_paths_are_the_package_owned_dnf_dirs() {
        assert!(is_system_owned_repo_path("/usr/share/dnf5/repos.d/fedora.repo"));
        assert!(is_system_owned_repo_path("/etc/distro.repos.d/fedora.repo"));
        assert!(!is_system_owned_repo_path("/etc/yum.repos.d/fedora.repo"));
        assert!(!is_system_owned_repo_path(
            "/usr/share/dnf5/repos.d-evil/fedora.repo"
        ));
        assert!(!is_system_owned_repo_path("usr/share/dnf5/repos.d/fedora.repo"));
        assert!(!is_system_owned_repo_path(""));
    }

    #[test]
    fn repo_override_option_names_are_restricted_to_ini_shapes() {
        assert!(repo_override_option_valid("enabled"));
        assert!(repo_override_option_valid("repo_gpgcheck"));
        assert!(repo_override_option_valid("metadata_expire"));
        assert!(!repo_override_option_valid(""));
        assert!(!repo_override_option_valid("Enabled"));
        assert!(!repo_override_option_valid("enabled=1"));
        assert!(!repo_override_option_valid("--enabled"));
        assert!(!repo_override_option_valid("enabled extra"));
        assert!(!repo_override_option_valid("enabled\r"));
        assert!(!repo_override_option_valid("enabled\0"));
        assert!(!repo_override_option_valid("é"));
    }

    #[test]
    fn repo_override_ids_allow_real_dnf_id_alphabet() {
        assert!(repo_override_id_valid("fedora"));
        assert!(repo_override_id_valid("rpmfusion-free-updates"));
        assert!(repo_override_id_valid("copr:copr.fedorainfracloud.org:group_user:project"));
        assert!(repo_override_id_valid("42"));
        assert!(!repo_override_id_valid(""));
        assert!(!repo_override_id_valid("fedora extra"));
        assert!(!repo_override_id_valid("fedora/../../x"));
        assert!(!repo_override_id_valid("fedora\nenabled=1"));
        assert!(!repo_override_id_valid("fedora\renabled=1"));
        assert!(!repo_override_id_valid("fedora\0enabled=1"));
        assert!(!repo_override_id_valid("--fedora"));
    }

    #[test]
    fn protected_repo_ids_cover_the_distribution_families_only() {
        // every release/variant of the distribution's own repositories
        assert!(repo_id_is_protected("fedora"));
        assert!(repo_id_is_protected("fedora-debuginfo"));
        assert!(repo_id_is_protected("fedora-source"));
        assert!(repo_id_is_protected("fedora-cisco-openh264"));
        assert!(repo_id_is_protected("updates"));
        assert!(repo_id_is_protected("updates-testing-debuginfo"));
        assert!(repo_id_is_protected("rpmfusion-free"));
        assert!(repo_id_is_protected("rpmfusion-nonfree-steam-source"));
        // user, vendor and COPR repositories stay deletable
        assert!(!repo_id_is_protected(""));
        assert!(!repo_id_is_protected("beekeeper-studio"));
        assert!(!repo_id_is_protected("google-chrome"));
        assert!(!repo_id_is_protected(
            "copr:copr.fedorainfracloud.org:group_user:project"
        ));
        // COPR ids mention the word but do not start with a protected family
        assert!(!repo_id_is_protected("my-fedora-mirror"));
        assert!(!repo_id_is_protected("fedora-mytool"));
        assert!(!repo_id_is_protected("updates-mytool"));
        assert!(!repo_id_is_protected("rpmfusion-mytool"));
    }

    #[test]
    fn repo_origin_uses_path_package_owner_and_distro_ids() {
        let user_dir = "/etc/yum.repos.d/user.repo";
        let distro_dir = "/usr/share/dnf5/repos.d/fedora.repo";

        assert_eq!(
            classify_repo_origin("fedora", user_dir, None),
            RepoOrigin::Distribution
        );
        assert_eq!(
            classify_repo_origin("my-tool", distro_dir, None),
            RepoOrigin::Distribution
        );
        assert_eq!(
            classify_repo_origin("my-tool", user_dir, Some("fedora-repos")),
            RepoOrigin::Distribution
        );
        assert_eq!(
            classify_repo_origin("google-chrome", user_dir, Some("google-chrome-stable")),
            RepoOrigin::ThirdParty
        );
        assert_eq!(
            classify_repo_origin("google-chrome", distro_dir, Some("google-chrome-stable")),
            RepoOrigin::ThirdParty
        );
        assert_eq!(
            classify_repo_origin("fedora-mytool", user_dir, None),
            RepoOrigin::User
        );
        assert_eq!(RepoOrigin::Distribution.as_str(), "distribution");
        assert_eq!(RepoOrigin::ThirdParty.as_str(), "third-party");
        assert_eq!(RepoOrigin::User.as_str(), "user");
    }

    #[test]
    fn an_unreadable_polkit_rule_is_not_a_stale_rule() {
        use super::{classify_polkit_rule, PolkitRuleCheck, POLKIT_RULE_TEXT};

        assert_eq!(
            classify_polkit_rule(Ok(POLKIT_RULE_TEXT.to_string())),
            PolkitRuleCheck::Verified
        );
        assert!(matches!(
            classify_polkit_rule(Ok("// something else\n".to_string())),
            PolkitRuleCheck::Mismatch(_)
        ));
        assert!(matches!(
            classify_polkit_rule(Err(std::io::Error::from(std::io::ErrorKind::NotFound))),
            PolkitRuleCheck::Mismatch(_)
        ));
        // Fedora ships rules.d as 0750 root:polkitd: only the helper can read it.
        assert!(matches!(
            classify_polkit_rule(Err(std::io::Error::from(
                std::io::ErrorKind::PermissionDenied
            ))),
            PolkitRuleCheck::Unreadable(_)
        ));
    }

    #[test]
    fn privileged_renice_is_not_on_the_generic_allow_list() {
        assert!(
            ensure_program_allowed("/usr/bin/renice").is_err(),
            "the generic renice channel must be closed; process_renice is the only root path"
        );
    }

    #[test]
    fn add_apt_repository_is_not_on_the_generic_allow_list() {
        // The only repository trust paths are the named repo_add and
        // copr_manage actions. The generic program channel must refuse the
        // tool even before its argument policy is consulted.
        assert!(
            ensure_program_allowed("/usr/bin/add-apt-repository").is_err(),
            "add-apt-repository must not be executable through the generic root channel"
        );
    }

    #[test]
    fn firewall_tools_are_not_on_the_generic_allow_list() {
        // The firewall is mutated only through named helper actions. The
        // generic program channel must refuse both tools outright, so no
        // caller can bypass the action-level SSH guards.
        for program in ["firewall-cmd", "ufw"] {
            assert!(
                ensure_program_allowed(program).is_err(),
                "{program} must not be executable through the generic root channel"
            );
        }
    }

    fn ok(program: &str, args: &[&str]) {
        let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        assert!(check(program, &argv).is_ok(), "must be allowed: {program} {args:?}");
    }

    fn refused(program: &str, args: &[&str]) {
        let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        assert!(check(program, &argv).is_err(), "must be refused: {program} {args:?}");
    }

    // Repo file paths that are valid under both plain and test-fixture builds.
    // The allowed dirs differ between the two configurations (REPO_ALLOWED_DIRS
    // is cfg-gated), so the path must match the active configuration.
    #[cfg(feature = "test-fixture")]
    const REPO_FILE_YUM: &str = "/tmp/lcp-admin-test-fixture/etc/yum.repos.d/fedora.repo";
    #[cfg(not(feature = "test-fixture"))]
    const REPO_FILE_YUM: &str = "/etc/yum.repos.d/fedora.repo";

    #[cfg(feature = "test-fixture")]
    const REPO_FILE_APT: &str = "/tmp/lcp-admin-test-fixture/etc/apt/sources.list.d/debian.list";
    #[cfg(not(feature = "test-fixture"))]
    const REPO_FILE_APT: &str = "/etc/apt/sources.list.d/debian.list";

    // ── requirement 1: no low ids or duplicate ids for user/group tools ──────

    #[test]
    fn user_tools_reject_non_unique_ids_and_system_range_ids() {
        // -o / --non-unique: duplicate ids open a privilege confusion
        refused("useradd", &["-o", "-u", "1500", "marvin"]);
        refused("usermod", &["--non-unique", "-u", "1500", "marvin"]);
        refused("groupadd", &["-o", "-g", "1500", "deployers"]);
        // ids below 1000 belong to system accounts
        refused("useradd", &["-u", "0", "marvin"]);
        refused("useradd", &["-u", "999", "marvin"]);
        refused("usermod", &["-u", "499", "marvin"]);
        refused("groupadd", &["-g", "10", "deployers"]);
        refused("groupmod", &["-g", "999", "deployers"]);
        // invalid ids are refused too
        refused("useradd", &["-u", "10abc", "marvin"]);
        refused("groupadd", &["-g", "-", "deployers"]);
    }

    #[test]
    fn user_tools_accept_the_real_shapes_and_reject_unlisted_flags() {
        ok("useradd", &["-m", "-c", "Some Name", "newuser"]);
        ok("useradd", &["-u", "1500", "-m", "newuser"]);
        ok("userdel", &["--force", "goneuser"]);
        ok("usermod", &["-aG", "wheel", "newuser"]);
        ok("usermod", &["-L", "newuser"]);
        ok("groupadd", &["deployers"]);
        ok("groupmod", &["-n", "renamed-group", "old-group"]);
        refused("useradd", &["-P", "newuser"]);
        refused("useradd", &["-c", "Ok Name", "newuser", "-P"]);
        refused("useradd", &["/slash-start"]);
        refused("usermod", &["--prefix", "/home", "newuser"]);
        refused("userdel", &["-r", "goneuser"]);
        refused("usermod", &["-aG"]);
        refused("useradd", &["-m"]);
        // comments are printable words only
        refused("useradd", &["-c", "-leading-dash", "newuser"]);
        refused("useradd", &["-c", "a\nb", "newuser"]);
        ok("useradd", &["-c", "Sorensen (test)", "newuser"]);
    }

    // ── requirement 2: systemctl ─────────────────────────────────────────────

    #[test]
    fn systemctl_only_allows_the_documented_verbs_and_unit_names() {
        for verb in [
            "start", "stop", "restart", "reload", "enable", "disable", "status",
            "is-active", "is-enabled",
        ] {
            ok("systemctl", &[verb, "nginx.service"]);
        }
        ok("systemctl", &["enable", "--now", "cron-daily.timer"]);
        ok("systemctl", &["daemon-reload"]);
        refused("systemctl", &["daemon-reload", "nginx"]);
        ok("systemctl", &["is-active", "auditd"]);
        // exec-adjacent / editor / unit-file verbs are banned
        for verb in ["link", "edit", "import-environment", "set-environment", "mask", "unmask"] {
            refused("systemctl", &[verb, "some.service"]);
        }
        // any argument containing '/' is banned (unit file paths)
        refused("systemctl", &["start", "/opt/evil.service"]);
        refused("systemctl", &["status", "dev/sda.service"]);
    }

    #[test]
    fn systemctl_rejects_other_flags_and_bad_unit_names() {
        refused("systemctl", &["--user", "status", "nginx"]);
        refused("systemctl", &["start", "nginx;id"]);
        refused("systemctl", &["daemon-reload", "nginx"]);
        refused("systemctl", &["status", "nginx\n.service"]);
    }

    #[test]
    fn protected_units_cannot_be_stopped_or_disabled_through_the_helper() {
        // critical core
        refused("systemctl", &["stop", "systemd-logind"]);
        refused("systemctl", &["disable", "systemd-logind.service"]);
        refused("systemctl", &["stop", "dbus-broker"]);
        refused("systemctl", &["disable", "multi-user.target"]);
        // essential infrastructure
        refused("systemctl", &["stop", "firewalld"]);
        refused("systemctl", &["stop", "sshd"]);
        refused("systemctl", &["disable", "NetworkManager"]);
        refused("systemctl", &["stop", "NetworkManager.service"]);
        refused("systemctl", &["disable", "sshd"]);
        // prefix families
        refused("systemctl", &["stop", "systemd-journald-extra.service"]);
        refused("systemctl", &["stop", "networkmanager-wait-online.service"]);
        // unnamespaced traffic stays allowed
        ok("systemctl", &["stop", "nginx"]);
        ok("systemctl", &["disable", "httpd"]);
        ok("systemctl", &["restart", "sshd"]);
        ok("systemctl", &["enable", "--now", "multi-user.target"]);
        ok("systemctl", &["status", "auditd"]);
        ok("systemctl", &["is-active", "auditd"]);
    }

    // ── reader path allowlist ─────────────────────────────────────────────────

    #[test]
    fn readers_only_see_the_allowlist() {
        ok("cat", &["/etc/hosts"]);
        ok("cat", &["/etc/hostname"]);
        // /etc/os-release is a symlink (../usr/lib/os-release) on Fedora:
        // the no-symlink rule wins over the allowlist entry — by design
        refused("cat", &["/etc/os-release"]);
        ok("tail", &["-n", "5", "/var/log/messages"]);
        ok("cat", &["/var/log/nginx/access.log"]);
        ok("ls", &["-l", "/etc/nginx"]);
        ok("grep", &["-i", "server", "/etc/nginx/nginx.conf"]);
        ok("ls", &["/etc/audit/rules.d/99-control-panel.rules"]);
        ok("cat", &["/home/marvin/.config/control-panel/logs/control-panel.log"]);
        // /boot/grub2 (the auditors read grub.cfg) and the ssh config lane
        ok("cat", &["/boot/grub2/grub.cfg"]);
        ok("cat", &["/etc/ssh/sshd_config"]);
        ok("cat", &["/etc/ssh/sshd_config.d/10-hardening.conf"]);
        // the host keys live in /etc/ssh itself and stay off the list
        refused("cat", &["/etc/ssh/ssh_host_ed25519_key"]);
        // the /root deny also applies to the root user's copy of the panel
        // log — the helper would be reading for itself anyway
        refused("cat", &["/root/.config/control-panel/logs/control-panel.log"]);
        // outside the allowlist
        refused("cat", &["/etc/passwd"]);
        refused("cat", &["/var/tmp/whatever.log"]);
        refused("cat", &["/tmp/keys_test"]);
    }

    #[test]
    fn credential_and_policy_files_are_never_readable_and_can_not_escape() {
        refused("cat", &["/etc/shadow"]);
        refused("cat", &["/etc/shadow-"]);
        refused("cat", &["/etc/gshadow"]);
        refused("cat", &["/etc/gshadow-"]);
        refused("cat", &["/etc/sudoers"]);
        refused("grep", &["-i", "pattern", "/etc/sudoers.d/panel"]);
        refused("cat", &["/etc/ssl/private/server.key"]);
        refused("cat", &["/root/.ssh/id_rsa"]);
        refused("tail", &["-n", "5", "/home/marvin/.ssh/id_rsa"]);
        // symlink leaf: refused before it can be resolved
        refused("cat", &["/proc/self/root/etc/shadow"]);
        refused("cat", &["/etc/../root/authorized_keys"]);
        refused("tail", &["-n", "5", "/var/log/../etc/shadow"]);
    }

    // ── requirement 3: dnf/rpm ───────────────────────────────────────────────

    #[test]
    fn dnf_and_rpm_refuse_local_files_and_foreign_roots() {
        // any '/' or archive-suffix operand
        refused("dnf", &["install", "/tmp/payload.rpm"]);
        refused("dnf", &["install", "sub/name"]);
        refused("dnf", &["install", "payload.rpm"]);
        refused("rpm", &["-i", "/tmp/payload.rpm"]);
        refused("rpm", &["-i", "payload.rpm"]);
        refused("rpm", &["-i", "../shadow"]);
        // --installroot / --define / --eval
        for flag in [
            "--installroot",
            "--installroot=/srv/evil",
            "--define",
            "--define=_x=1",
            "--eval",
            "--eval=%(id)",
        ] {
            refused("dnf", &[flag]);
            refused("rpm", &[flag]);
        }
        // --setopt restricted to the timeout knob
        refused("dnf", &["--setopt=x", "install", "pack"]);
        refused("dnf", &["--setopt=reposdir=/tmp/evil", "install", "pack"]);
    }

    #[test]
    fn dnf_accepts_the_real_shapes_and_rejects_foreign_verbs_and_flags() {
        ok("dnf", &["install", "--only-upgrade", "mesa-libGL"]);
        ok("dnf", &[
            "upgrade",
            "--best",
            "--assumeno",
            "--setopt=timeout=120",
            "mesa-libGL",
        ]);
        ok("dnf", &["history", "undo", "42", "-y"]);
        ok("dnf", &["clean", "all"]);
        ok("dnf", &["clean", "expire-cache", "--repo", "fedora"]);
        ok("dnf", &["autoremove", "-y"]);
        ok("dnf", &["makecache"]);
        refused("dnf", &["reinstall", "pack"]);
        refused("dnf", &["clean", "all", "--allowerasing"]);
        refused("dnf", &["--repo=fedora", "clean", "all"]);
        refused("dnf", &["--repo"]);
        refused("rpm", &["--queryformat", "%{}"]);
        refused("rpm", &["-e", "pack"]);
        ok("rpm", &["-q", "systemd"]);
        ok("rpm", &["--quiet", "-q", "systemd"]);

        // copr and config-manager --add-repo are refused until phase 3
        refused("dnf", &["copr", "enable", "owner/repo", "-y"]);
        refused("dnf", &["copr", "disable", "owner/repo", "-y"]);
        refused("dnf", &["config-manager", "--add-repo", "https://example.com/x.repo"]);
    }

    // ── requirement 4: ip ────────────────────────────────────────────────────

    #[test]
    fn ip_only_allows_listed_subcommands_and_never_netns_or_batch() {
        for sub in ["link", "addr", "route", "neigh"] {
            ok("ip", &[sub, "show"]);
        }
        ok("ip", &["-j", "a"]);
        ok("ip", &["-j", "addr", "show"]);
        ok("ip", &["-o", "link", "show"]);
        ok("ip", &["route", "get", "1.1.1.1"]);
        refused("ip", &["link", "set", "dev", "ens3", "up"]);
        refused("ip", &["link", "set", "dev", "ens3", "down"]);
        refused("ip", &["addr", "add", "192.0.2.1/24", "dev", "ens3"]);
        refused("ip", &["route", "flush"]);
        refused("ip", &["netns", "exec", "something"]);
        refused("ip", &["netns", "list"]);
        refused("ip", &["-batch", "/tmp/evil"]);
        refused("ip", &["tunnel", "show"]);
        refused("ip", &["xfrm", "policy"]);
        refused("ip", &["--args"]);
    }

    // ── requirement 5: certbot ───────────────────────────────────────────────

    #[test]
    fn certbot_refuses_hooks_in_any_argument() {
        refused("certbot", &["renew", "--pre-hook", "bad"]);
        refused("certbot", &["--pre-hook=bad"]);
        refused("certbot", &["renew", "--hook-script", "evil"]);
        refused("certbot", &["renew", "--cert-name", "subhooked.example.com"]);
        // the real renewal shape still passes
        ok("certbot", &["renew", "--cert-name", "example.com", "--non-interactive"]);
    }

    // ── path rules ──────────────────────────────────────────────────────────

    #[test]
    fn path_operands_must_be_absolute_without_relative_parts_or_symlinks() {
        refused("cat", &["../etc/shadow"]);
        refused("cat", &["etc/shadow"]);
        refused("cat", &["/etc/../../shadow"]);
        refused("mkdir", &["-p", "relative/dir"]);
        refused("tail", &["-n", "5", "untrusted.log"]);
        ok("cat", &["/etc/hostname"]);
        ok("tail", &["-n", "15000", "/var/log/nginx/access.log"]);
        ok("ls", &["/etc/audit/rules.d/99-control-panel.rules"]);
        ok("mkdir", &["-p", "/etc/nginx/sites-enabled"]);
    }

    // ── everything else: no dash arguments ───────────────────────────────────

    #[test]
    fn dash_arguments_are_refused_for_programs_without_a_flag_list() {
        refused("ufw", &["--force", "enable"]);
        refused("journalctl", &["--no-pager"]);
        refused("getent", &["--dash"]);
        refused("head", &["-o", "/etc/passwd"]);
        // firewall tools are named-action only; the allow-list refusal is
        // asserted in `firewall_tools_are_not_on_the_generic_allow_list`
        ok("getent", &["passwd", "someuser"]);
        ok("hostname", &[]);
    }

    // ── the remaining real call shapes ───────────────────────────────────────

    #[test]
    fn the_remaining_real_call_shapes_are_reviewed() {
        ok("fail2ban-client", &["status"]);
        ok("fail2ban-client", &["status", "sshd"]);
        ok("fail2ban-client", &["set", "sshd", "banip", "192.0.2.1"]);
        ok("fail2ban-client", &["set", "sshd", "unbanip", "::1"]);
        refused("fail2ban-client", &["set", "sshd", "addjail", "new"]);
        refused("fail2ban-client", &["-bogus"]);
        refused("fail2ban-client", &["status", "weird.name"]);

        // firewall tools are named-action only: the generic channel must
        // refuse every invocation, including formerly-permitted operations.
        refused("firewall-cmd", &["--zone", "public", "--add-port=8080/tcp"]);
        refused("firewall-cmd", &["--panic-on"]);
        refused("firewall-cmd", &["--zone", "home", "--permanent"]);
        refused("firewall-cmd", &["--zone", "public", "--add-service=<b>"]);
        refused("firewall-cmd", &["--zone", "public", "--add-port=;id"]);
        refused("firewall-cmd", &["-X", "public"]);

        ok("nmcli", &["-t", "-f", "UUID,NAME,TYPE,DEVICE,STATE", "connection", "show"]);
        ok("nmcli", &["-t", "-c", "no", "-f", "ipv4,ipv6,connection", "connection", "show", "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d"]);
        refused("nmcli", &["connection", "add", "type", "vpn"]);
        refused("nmcli", &["connection", "modify", "name", "ipv4.method", "manual"]);
        refused("nmcli", &["connection", "delete", "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d"]);
        refused("nmcli", &["connection", "up", "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d"]);
        refused("nmcli", &["connection", "down", "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d"]);
        refused("nmcli", &["general", "reload"]);
        refused("nmcli", &["--bogus"]);
        refused("nmcli", &["-f", "this-field-list-is-deliberately-well-over-the-sixty-four-character-limit-for-test-purposes"]);

        // The generic renice program policy still exists for defence in depth,
        // but ensure_program_allowed refuses the generic root channel.
        ok("renice", &["-n", "5", "-p", "4421"]);
        ok("renice", &["-n", "-5", "-p", "4421"]);
        refused("renice", &["-n", "25", "-p", "4421"]);
        refused("renice", &["-n", "5", "-p", "4421$", "x"]);

        ok("lcp-admin", &["process_renice", "4242", "-5"]);
        refused("lcp-admin", &["process_renice", "50", "-5"]);
        refused("lcp-admin", &["process_renice", "4242", "5"]);
        refused("lcp-admin", &["process_renice", "4242", "-21"]);
        refused("lcp-admin", &["process_renice", "not-a-pid", "-5"]);

        ok("loginctl", &["kill-session", "42"]);
        refused("loginctl", &["terminate", "42"]);
        refused("loginctl", &["kill-session", "not-a-number"]);

        ok("nginx", &["-t"]);
        ok("nginx", &["-v"]);
        ok("sshd", &["-T"]);
        refused("sshd", &["-h", "/tmp/evil_host_key"]);
        refused("sshd", &["-T", "footgun"]);

        ok("flatpak", &["uninstall", "--system", "-y", "app/com.example.App/x86_64/stable"]);
        refused("flatpak", &["install", "--from", "evil.flatpakref"]);

        ok("apt-get", &["update"]);
        ok("apt-get", &["remove", "-y", "pack"]);
        ok("apt-get", &["clean"]);
        refused("apt-get", &["install", "pack", "-y", "--autoremove"]);

        ok("add-apt-repository", &["-y", "ppa:some-owner/some-ppa"]);
        ok("add-apt-repository", &["--remove", "-y", "ppa:some-owner/some-ppa"]);
        ok("add-apt-repository", &["-y", "https://example.com/example.repo"]);
        refused("add-apt-repository", &["-y", "--x-www", "ppa:some-owner/some-ppa"]);
        refused("add-apt-repository", &["-y", "ppa:some owner"]);
        refused("add-apt-repository", &["-y", "ppa:"]);
        refused("add-apt-repository", &["-y", "ppa:some-owner/.."]);
        refused("add-apt-repository", &["-y", "ppa:some-owner/name/extra"]);
        refused("add-apt-repository", &["-y", "http://example.com/example.repo"]);

        ok("grep", &["-i", "pattern", "/var/log/messages"]);
        ok("grep", &["-m", "3", "-q", "pattern", "/var/log/messages"]);
        refused("grep", &["--all-match", "pattern", "/var/log/messages"]);
        refused("grep", &["-i", "pattern", "untrusted.log"]);
        refused("grep", &["-i"]);
    }

    // ── nmcli_connection_save: verb + connection + setting.prop/value pairs ──
    #[test]
    fn nmcli_connection_save_validates_verb_connection_and_properties() {
        ok(
            "nmcli_connection_save",
            &["add", "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d", "ipv4.addresses", "192.168.1.10/24"],
        );
        ok(
            "nmcli_connection_save",
            &[
                "modify",
                "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d",
                "ipv4.method",
                "manual",
                "ipv4.dns",
                "8.8.8.8",
                "connection.autoconnect",
                "yes",
            ],
        );
        // The helper translates this sentinel to nmcli's empty clear value;
        // the privileged argv itself must never contain an empty argument.
        ok(
            "nmcli_connection_save",
            &[
                "modify",
                "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d",
                "ipv4.addresses",
                HELPER_CLEAR_VALUE,
            ],
        );
        refused(
            "nmcli_connection_save",
            &["delete", "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d", "ipv4.addresses", "1.2.3.4/24"],
        );
        refused("nmcli_connection_save", &["add"]);
        refused("nmcli_connection_save", &["add", "--evil-connection", "ipv4.addresses", "1.2.3.4/24"]);
        refused(
            "nmcli_connection_save",
            &["add", "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d", "ipv4"],
        );
        refused(
            "nmcli_connection_save",
            &["add", "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d", "ipv4.addresses"],
        );
    }

    // ── nm_store_keyfile_secret: connection + kind, secret on stdin ──
    #[test]
    fn nm_store_keyfile_secret_validates_connection_and_kind() {
        ok(
            "lcp-admin",
            &["nm_store_keyfile_secret", "Work VPN", "vpn-password"],
        );
        ok(
            "lcp-admin",
            &["nm_store_keyfile_secret", "Home Wi-Fi", "wifi-psk"],
        );

        refused("lcp-admin", &["nm_store_keyfile_secret"]);
        refused("lcp-admin", &["nm_store_keyfile_secret", "Work VPN"]);
        refused(
            "lcp-admin",
            &[
                "nm_store_keyfile_secret",
                "Work VPN",
                "vpn-password",
                "extra",
            ],
        );
        refused(
            "lcp-admin",
            &["nm_store_keyfile_secret", "--connection", "vpn-password"],
        );
        refused(
            "lcp-admin",
            &["nm_store_keyfile_secret", "", "vpn-password"],
        );
        refused(
            "lcp-admin",
            &["nm_store_keyfile_secret", "Work\nVPN", "vpn-password"],
        );
        refused(
            "lcp-admin",
            &["nm_store_keyfile_secret", "Work VPN", "password"],
        );
        refused(
            "lcp-admin",
            &["nm_store_keyfile_secret", "Work VPN", "vpn-secrets"],
        );
    }

    // ── nmcli_interface_state: iface + up/down ──
    #[test]
    fn nmcli_interface_state_validates_iface_and_direction() {
        ok("nmcli_interface_state", &["eth0", "up"]);
        ok("nmcli_interface_state", &["wlan0", "down"]);
        refused("nmcli_interface_state", &["lo", "down"]);
        refused("nmcli_interface_state", &["loopback0", "down"]);
        refused("nmcli_interface_state", &["eth0", "toggle"]);
        refused("nmcli_interface_state", &["-eth0", "up"]);
    }

    // ── nmcli_connection_import: type + confined file path ──
    #[test]
    fn nmcli_connection_import_validates_type_and_path() {
        ok("nmcli_connection_import", &["openvpn", "/home/user/myvpn.ovpn"]);
        ok("nmcli_connection_import", &["wireguard", "/tmp/mypeer.conf"]);
        refused("nmcli_connection_import", &["ipsec", "/home/user/myvpn.ovpn"]);
        refused("nmcli_connection_import", &["openvpn", "/home/user/myvpn.conf"]);
        refused("nmcli_connection_import", &["openvpn", "relative/path.ovpn"]);
        refused("nmcli_connection_import", &["openvpn", "/etc/secret.ovpn"]);
        refused("nmcli_connection_import", &["openvpn", "/home/user/../evil.ovpn"]);
        refused(
            "nmcli_connection_import",
            &["openvpn", "/home/user/./evil.ovpn"],
        );
    }

    // ── is_uuid: 8-4-4-4-12 hexadecimal shape ──
    #[test]
    fn connection_uuid_matches_8_4_4_4_12_shape() {
        assert!(is_uuid("8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d"));
        assert!(is_uuid("00000000-0000-0000-0000-000000000000"));
        assert!(is_uuid("FFFFFFFF-FFFF-FFFF-FFFF-FFFFFFFFFFFF"));
        assert!(!is_uuid(""));
        assert!(!is_uuid("not-a-uuid"));
        assert!(!is_uuid("8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5")); // too short
        assert!(!is_uuid("8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d-extra")); // too long
        assert!(!is_uuid("8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5g")); // non-hex
        assert!(!is_uuid("8a3b2c1d4e5f6a7b8c9d0e1f2a3b4c5d")); // no dashes
    }

    // ── nmcli_import_path_valid: confinement ──
    #[test]
    fn nmcli_import_path_confines_to_user_dirs() {
        assert!(
            nmcli_import_path_valid("/home/user/myvpn.ovpn").is_ok(),
            "home directory import must be allowed"
        );
        assert!(
            nmcli_import_path_valid("/tmp/mypeer.conf").is_ok(),
            "tmp directory import must be allowed"
        );
        assert!(
            nmcli_import_path_valid("/var/tmp/import.ovpn").is_ok(),
            "var/tmp directory import must be allowed"
        );
        assert!(
            nmcli_import_path_valid("/run/media/user/disk/file.conf").is_ok(),
            "run/media directory import must be allowed"
        );
        assert!(
            nmcli_import_path_valid("/etc/secret.ovpn").is_err(),
            "system /etc path must be refused"
        );
        assert!(
            nmcli_import_path_valid("/usr/share/file.conf").is_err(),
            "system /usr path must be refused"
        );
        assert!(
            nmcli_import_path_valid("relative/path.ovpn").is_err(),
            "relative path must be refused"
        );
        assert!(
            nmcli_import_path_valid("/home/user/../evil.ovpn").is_err(),
            "parent-dir traversal must be refused"
        );
        assert!(
            nmcli_import_path_valid("/home/user/./evil.conf").is_err(),
            "current-dir component must be refused"
        );
        assert!(!nmcli_import_allowed_dirs().is_empty(), "allowed dirs must be non-empty");
    }

    // ── the helper action ─────────────────────────────────────────────────────

    #[test]
    fn dnf_history_undo_gate_requires_a_numeric_id_and_exact_confirm() {
        ok("lcp-admin", &["dnf_history_undo", "42"]);
        ok("lcp-admin", &["dnf_history_undo", "42", "confirm"]);
        refused("lcp-admin", &["dnf_history_undo"]);
        refused("lcp-admin", &["dnf_history_undo", "0"]);
        refused("lcp-admin", &["dnf_history_undo", "4x"]);
        refused("lcp-admin", &["dnf_history_undo", "42", "yes"]);
        refused("lcp-admin", &["dnf_history_undo", "42", "confirm", "extra"]);
    }

    #[test]
    fn pkg_maintenance_action_gate_accepts_only_the_three_operations() {
        ok("lcp-admin", &["pkg_maintenance", "clean"]);
        ok("lcp-admin", &["pkg_maintenance", "autoremove"]);
        ok("lcp-admin", &["pkg_maintenance", "makecache"]);
        refused("lcp-admin", &["pkg_maintenance"]);
        refused("lcp-admin", &["pkg_maintenance", "update"]);
        refused("lcp-admin", &["pkg_maintenance", "clean", "extra"]);
        refused("lcp-admin", &[]);
    }

    #[test]
    fn helper_action_calls_accept_only_known_actions() {
        ok("lcp-admin", &["install_polkit_rule"]);
        ok("lcp-admin", &["admin_keep"]);
        refused("lcp-admin", &["admin_keep", "extra"]);
        refused("lcp-admin", &[]);
        refused("lcp-admin", &["install_polkit_rule", "extra"]);
        refused("lcp-admin", &["some_other_action"]);
        refused("lcp-admin", &["-rf", "/x"]);
        refused("lcp-admin", &["/usr/bin/dnf"]);
        // The fixed-log read takes only the two named selectors.
        ok("lcp-admin", &[READ_AUDIT_LOG_ACTION, AUDIT_LOG_AUTH_SELECTOR]);
        ok("lcp-admin", &[READ_AUDIT_LOG_ACTION, AUDIT_LOG_AUDIT_SELECTOR]);
        refused("lcp-admin", &[READ_AUDIT_LOG_ACTION]);
        refused("lcp-admin", &[READ_AUDIT_LOG_ACTION, "/etc/shadow"]);
        refused(
            "lcp-admin",
            &[READ_AUDIT_LOG_ACTION, AUDIT_LOG_AUTH_SELECTOR, "extra"],
        );

        // The two file-write actions take only validated destinations.
        ok("lcp-admin", &["write_hosts_file"]);
        refused("lcp-admin", &["write_hosts_file", "extra"]);
        let repo = format!("{}/fixture.repo", REPO_ALLOWED_DIRS[0]);
        ok("lcp-admin", &["write_repo_file", &repo]);
        refused("lcp-admin", &["write_repo_file", "/etc/shadow"]);
        refused("lcp-admin", &["write_repo_file"]);
    }

    // ── nmcli helper action dispatch validation ──
    #[test]
    fn nmcli_connection_save_dispatch_validates_verb_and_connection() {
        ok(
            "lcp-admin",
            &[
                "nmcli_connection_save",
                "add",
                "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d",
                "ipv4.addresses",
                "192.168.1.10/24",
            ],
        );
        ok(
            "lcp-admin",
            &[
                "nmcli_connection_save",
                "modify",
                "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d",
                "ipv4.method",
                "manual",
            ],
        );
        refused(
            "lcp-admin",
            &["nmcli_connection_save", "delete", "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d"],
        ); // wrong verb
        refused("lcp-admin", &["nmcli_connection_save", "add"]); // missing connection
        refused(
            "lcp-admin",
            &[
                "nmcli_connection_save",
                "add",
                "--evil-connection",
                "ipv4.addresses",
                "1.2.3.4/24",
            ],
        ); // connection starts with dash
        refused(
            "lcp-admin",
            &[
                "nmcli_connection_save",
                "add",
                "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d",
                "ipv4", // property without dot
            ],
        );
        refused(
            "lcp-admin",
            &[
                "nmcli_connection_save",
                "add",
                "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d",
                "ipv4.addresses", // missing value
            ],
        );
    }

    #[test]
    fn nmcli_connection_delete_dispatch_requires_uuid() {
        ok(
            "lcp-admin",
            &["nmcli_connection_delete", "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d"],
        );
        refused("lcp-admin", &["nmcli_connection_delete", "not-a-uuid"]);
        refused("lcp-admin", &["nmcli_connection_delete", ""]);
        refused("lcp-admin", &["nmcli_connection_delete", "--evil"]);
        refused("lcp-admin", &["nmcli_connection_delete"]);
    }

    #[test]
    fn nmcli_connection_up_dispatch_requires_uuid() {
        ok(
            "lcp-admin",
            &["nmcli_connection_up", "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d"],
        );
        refused("lcp-admin", &["nmcli_connection_up", "not-a-uuid"]);
        refused("lcp-admin", &["nmcli_connection_up"]);
    }

    #[test]
    fn nmcli_connection_import_dispatch_requires_type_and_file() {
        ok(
            "lcp-admin",
            &["nmcli_connection_import", "openvpn", "/home/user/myvpn.ovpn"],
        );
        ok(
            "lcp-admin",
            &["nmcli_connection_import", "wireguard", "/home/user/mywg.conf"],
        );
        refused("lcp-admin", &["nmcli_connection_import", "openvpn"]);
        refused("lcp-admin", &["nmcli_connection_import", "wireguard", "/tmp/bad.xyz"]);
        refused("lcp-admin", &["nmcli_connection_import"]);
    }

    #[test]
    fn nmcli_connection_down_dispatch_requires_uuid() {
        ok(
            "lcp-admin",
            &["nmcli_connection_down", "8a3b2c1d-4e5f-6a7b-8c9d-0e1f2a3b4c5d"],
        );
        refused("lcp-admin", &["nmcli_connection_down", "not-a-uuid"]);
        refused("lcp-admin", &["nmcli_connection_down"]);
    }

    #[test]
    fn repo_toggle_enable_dispatch_validates_file_and_repo_id() {
        ok(
            "lcp-admin",
            &["repo_toggle_enable", REPO_FILE_YUM, "fedora"],
        );
        ok(
            "lcp-admin",
            &["repo_toggle_enable", REPO_FILE_APT, "debian"],
        );
        refused("lcp-admin", &["repo_toggle_enable", REPO_FILE_YUM]);
        refused("lcp-admin", &["repo_toggle_enable", REPO_FILE_YUM, "--evil"]);
        refused("lcp-admin", &["repo_toggle_enable", REPO_FILE_YUM, ""]);
        refused("lcp-admin", &["repo_toggle_enable"]);
    }

    #[test]
    fn repo_toggle_disable_dispatch_validates_file_and_repo_id() {
        ok(
            "lcp-admin",
            &["repo_toggle_disable", REPO_FILE_YUM, "fedora"],
        );
        ok(
            "lcp-admin",
            &["repo_toggle_disable", REPO_FILE_APT, "debian"],
        );
        refused("lcp-admin", &["repo_toggle_disable", REPO_FILE_YUM]);
        refused("lcp-admin", &["repo_toggle_disable", REPO_FILE_YUM, "--evil"]);
        refused("lcp-admin", &["repo_toggle_disable", REPO_FILE_YUM, ""]);
        refused("lcp-admin", &["repo_toggle_disable"]);
    }

    #[test]
    fn repo_add_dispatch_validates_url() {
        ok(
            "lcp-admin",
            &["repo_add", "https://download.fedoraproject.org/pub/fedora/linux/releases/$releasever/Everything/$basearch/os/"],
        );
        ok("lcp-admin", &["repo_add", "https://deb.debian.org/debian"]);
        refused("lcp-admin", &["repo_add", "http://download.fedoraproject.org/pub/"]);
        refused("lcp-admin", &["repo_add", "ftp://host/repo"]);
        refused("lcp-admin", &["repo_add", "file:///srv/repo"]);
        refused("lcp-admin", &["repo_add", "--evil"]);
        refused("lcp-admin", &["repo_add", ""]);
        refused("lcp-admin", &["repo_add"]);
    }

    #[test]
    fn repo_delete_dispatch_validates_file_path() {
        ok("lcp-admin", &["repo_delete", REPO_FILE_YUM]);
        ok("lcp-admin", &["repo_delete", REPO_FILE_APT]);
        refused("lcp-admin", &["repo_delete"]);
        refused("lcp-admin", &["repo_delete", "--evil"]);
        refused("lcp-admin", &["repo_delete", ""]);
    }

    #[test]
    fn repo_config_manager_set_dispatch_validates_id_and_value() {
        ok("lcp-admin", &["repo_config_manager_set", "fedora", "1"]);
        ok("lcp-admin", &["repo_config_manager_set", "fedora", "0"]);
        ok(
            "lcp-admin",
            &["repo_config_manager_set", "copr:copr.fedorainfracloud.org:group_user:project", "1"],
        );
        refused("lcp-admin", &["repo_config_manager_set", "fedora"]);
        refused("lcp-admin", &["repo_config_manager_set", "fedora", "2"]);
        refused("lcp-admin", &["repo_config_manager_set", "fedora", "true"]);
        refused("lcp-admin", &["repo_config_manager_set", "--evil", "1"]);
        refused("lcp-admin", &["repo_config_manager_set", "fedora extra", "1"]);
        refused("lcp-admin", &["repo_config_manager_set", "fedora/../../x", "1"]);
        refused("lcp-admin", &["repo_config_manager_set", "", "1"]);
        refused("lcp-admin", &["repo_config_manager_set"]);
    }

    #[test]
    fn repo_config_manager_unset_dispatch_validates_id_and_option() {
        ok("lcp-admin", &["repo_config_manager_unset", "fedora", "enabled"]);
        ok("lcp-admin", &["repo_config_manager_unset", "fedora", "gpgcheck"]);
        refused("lcp-admin", &["repo_config_manager_unset", "fedora"]);
        refused("lcp-admin", &["repo_config_manager_unset", "fedora", "enabled=1"]);
        refused("lcp-admin", &["repo_config_manager_unset", "fedora", "--evil"]);
        refused("lcp-admin", &["repo_config_manager_unset", "fedora", "Enabled"]);
        refused("lcp-admin", &["repo_config_manager_unset", "fedora", ""]);
        refused("lcp-admin", &["repo_config_manager_unset", "", "enabled"]);
        refused("lcp-admin", &["repo_config_manager_unset"]);
    }

    #[test]
    fn repo_makecache_dispatch_takes_no_args() {
        ok("lcp-admin", &["repo_makecache"]);
        refused("lcp-admin", &["repo_makecache", "extra"]);
    }

    #[test]
    fn repo_clean_cache_dispatch_validates_repo_id() {
        ok("lcp-admin", &["repo_clean_cache", "fedora"]);
        ok("lcp-admin", &["repo_clean_cache", "updates"]);
        refused("lcp-admin", &["repo_clean_cache"]);
        refused("lcp-admin", &["repo_clean_cache", "--evil"]);
        refused("lcp-admin", &["repo_clean_cache", ""]);
    }

    #[test]
    fn ssh_key_actions_take_one_valid_account_name_only() {
        ok("lcp-admin", &["read_user_ssh_keys", "marvin"]);
        ok("lcp-admin", &["write_user_ssh_keys", "root"]);
        ok("lcp-admin", &["write_user_ssh_keys", "a_1-b"]);
        // the account name never becomes a path fragment: no dots, no slashes
        refused("lcp-admin", &["read_user_ssh_keys", "../root"]);
        refused("lcp-admin", &["read_user_ssh_keys", "/etc/shadow"]);
        refused("lcp-admin", &["read_user_ssh_keys", "mar vin"]);
        refused("lcp-admin", &["read_user_ssh_keys", "marvin;reboot"]);
        refused("lcp-admin", &["read_user_ssh_keys", "-x"]);
        refused("lcp-admin", &["read_user_ssh_keys", ""]);
        refused("lcp-admin", &["read_user_ssh_keys"]);
        refused("lcp-admin", &["write_user_ssh_keys", "marvin", "extra"]);
        // and neither action takes any other shape
        refused("lcp-admin", &["read_user_ssh_keys", "marvin", "marvin"]);
    }

    #[test]
    fn write_profile_sh_takes_exactly_one_profile_d_sh_path() {
        let _fixture_guard = super::lock_fixture_tests();
        use super::ensure_arguments_for_program as check;

        // keep the fixture PROFILE_D_DIR real for the validator's path walk
        #[cfg(feature = "test-fixture")]
        super::ensure_profile_fixture_dir();

        fn path_ok(path: &str) {
            let argv: Vec<String> =
                ["write_profile_sh", path].iter().map(|s| s.to_string()).collect();
            assert!(check("lcp-admin", &argv).is_ok(), "must be allowed: {path}");
        }
        fn path_refused(path: &str) {
            let argv: Vec<String> =
                ["write_profile_sh", path].iter().map(|s| s.to_string()).collect();
            assert!(check("lcp-admin", &argv).is_err(), "must be refused: {path}");
        }
        // PROFILE_D_DIR keeps this test meaningful in production and in a
        // test-fixture build of the helper alike
        let d = super::PROFILE_D_DIR;
        path_ok(&format!("{d}/10-lang.sh"));
        path_ok(&format!("{d}/foo.sh"));
        path_refused("/etc/shadow");
        path_refused(d);
        path_refused(&format!("{d}/x.conf"));
        path_refused(&format!("{d}/../shadow.sh"));
        path_refused(&format!("{d}/sub/x.sh"));
        path_refused(&format!("{d}/.hidden.sh"));
        path_refused(&format!("{d}/wow*x.sh"));
        path_refused("/etc/hosts");
    }

    /// `restore_profile_sh <dest> <backup-sibling>`: exactly two absolute
    /// validated paths — the destination through `validate_profile_sh_path`,
    /// the backup through the revision-sibling shape rule.
    #[test]
    fn restore_profile_sh_takes_one_dest_and_one_backup_sibling() {
        let _fixture_guard = super::lock_fixture_tests();
        use super::{ensure_arguments_for_program as check, restore_profile_sh_backup_shape};

        // keep the fixture PROFILE_D_DIR real for the validator's path walk
        #[cfg(feature = "test-fixture")]
        super::ensure_profile_fixture_dir();

        fn argv_ok(dest: &str, backup: &str) {
            let argv: Vec<String> = ["restore_profile_sh", dest, backup]
                .iter()
                .map(|s| s.to_string())
                .collect();
            assert!(
                check("lcp-admin", &argv).is_ok(),
                "must be allowed: {dest}, {backup}"
            );
        }
        fn argv_refused(dest: &str, backup: &str) {
            let argv: Vec<String> = ["restore_profile_sh", dest, backup]
                .iter()
                .map(|s| s.to_string())
                .collect();
            assert!(
                check("lcp-admin", &argv).is_err(),
                "must be refused: {dest}, {backup}"
            );
        }

        let d = super::PROFILE_D_DIR;
        let dest = format!("{d}/10-lang.sh");
        argv_ok(&dest, &format!("{d}/10-lang.sh.1700000000_1.2.bak"));

        // arity
        argv_refused(&dest, "");
        assert!(check(
            "lcp-admin",
            &["restore_profile_sh".to_string(), dest.clone()]
        )
        .is_err());

        // destination policy
        argv_refused("/etc/shadow", &format!("{d}/10-lang.sh.1700000000_1.2.bak"));
        argv_refused(&format!("{d}/x.conf"), &format!("{d}/x.conf.1700000000_1.2.bak"));

        // backup shape policy (foreign directory, foreign name, no numeric
        // revision, hostile suffix charset) — the shape rule is shared with
        // the helper, so it is cross-checked here directly
        argv_refused(&dest, "/tmp/hostile.bak");
        argv_refused(&dest, &format!("{d}/19-other.sh.1700000000_1.2.bak"));
        argv_refused(&dest, &format!("{d}/10-lang.sh.bak"));
        argv_refused(&dest, &format!("{d}/10-lang.sh.17000000;.txt.bak"));
        assert_eq!(
            restore_profile_sh_backup_shape(&dest, &format!("{d}/10-lang.sh.1700000000_123.456.bak")),
            Ok(()),
            "the exact suffix shape create_backup_sibling writes must count as a revision"
        );
    }
}

// ─── profile.d destination and content policy (F-1) ─────────────────────────

#[cfg(test)]
mod profile_sh_policy_tests {
    use super::{validate_profile_sh_content, validate_profile_sh_path, PROFILE_D_DIR};

    /// A test-fixture build's PROFILE_D_DIR is a temp twin whose directory
    /// tree the validator's real path walk must see. Production builds need
    /// nothing (the validator only walks real directories that always exist
    /// for the allowed shapes).
    #[cfg(feature = "test-fixture")]
    fn ensure_profile_dir() {
        super::ensure_profile_fixture_dir();
    }
    #[cfg(not(feature = "test-fixture"))]
    fn ensure_profile_dir() {}

    fn path_ok(path: &str) {
        assert!(validate_profile_sh_path(path).is_ok(), "path must pass: {path}");
    }
    fn path_refused(path: &str) {
        assert!(validate_profile_sh_path(path).is_err(), "path must fail: {path}");
    }

    #[test]
    fn profile_paths_must_be_exact_profile_d_sh_names() {
        let _fixture_guard = super::lock_fixture_tests();
        ensure_profile_dir();
        // PROFILE_D_DIR is the /etc/profile.d in production and its fixture
        // twin in a test-fixture build of the helper — the tests keep both
        // meaningful.
        let d = PROFILE_D_DIR;
        path_ok(&format!("{d}/lang.sh"));
        path_ok(&format!("{d}/99-panel.sh"));
        path_refused("/etc/shadow");
        path_refused(d);
        path_refused(&format!("{d}/"));
        path_refused(&format!("{d}/x.conf"));
        path_refused(&format!("{d}/sh"));
        path_refused(&format!("{d}/sub/x.sh"));
        path_refused(&format!("{d}/../hosts"));
        path_refused(&format!("{d}/../shadow.sh"));
        path_refused(&format!("{d}/.hidden.sh"));
        path_refused(&format!("{d}/x.sh/../y.sh"));
        path_refused(&format!("{d}/bad name.sh"));
        path_refused(&format!("{d}/wow*x.sh"));
        path_refused(&format!("{d}/wow;.sh"));
        path_refused(&format!("{}\u{0}", format!("{d}/ctrl.sh")));
        path_refused("profile.d/x.sh");
    }

    #[test]
    fn profile_names_reject_non_name_basenames() {
        assert!(validate_profile_sh_path("/etc/profile.d/café.sh").is_err());
        assert!(validate_profile_sh_path(
            "/etc/profile.d/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.sh"
        ).is_err(), "names over 64 characters are refused");
    }

    fn content_ok(content: &str) {
        assert!(validate_profile_sh_content(content).is_ok(), "content must pass: {content:?}");
    }
    fn content_refused(content: &str) {
        assert!(validate_profile_sh_content(content).is_err(), "content must fail: {content:?}");
    }

    #[test]
    fn profile_content_accepts_only_export_lines() {
        content_ok("");
        content_ok("#!/usr/bin/env bash\n# Created by Linux Control Panel\n");
        content_ok("export FOO=\"bar\"\n");
        content_ok("export FOO=\"bar\"\n# comment\n\nexport BAZ='qux'\n");
        content_ok("export EMPTY=\"\"\n");
        content_ok("export NODOT=QnVh\n");
        content_ok("export URL=\"https://example.com/path?x=1\"\n");
        content_ok("export WEIRD=\"spaces  are  fine\"\n");
        content_ok("export PATHLIKE=\"Value Value\"\n");
    }

    #[test]
    fn profile_content_rejects_shell_code() {
        // free command text
        content_refused("ls -la\n");
        content_refused("echo hello\n");
        content_refused("rm -rf /\n");
        // command substitution, expansion, escapes
        content_refused("export X=\"$(touch /tmp/pwned)\"\n");
        content_refused("export X=\"`touch /tmp/pwned`\"\n");
        content_refused("export X=\"${IARGA}\\${READY}\"\n");
        content_refused("export X=\"a\"\"b\"\n");
        content_refused("export X='a'\"; touch\" \n");
        // unquoted specials
        content_refused("export X=a|b\n");
        content_refused("export X=a>b\n");
        content_refused("export X=a;b\n");
        content_refused("export X='a'; touch /tmp/pwned\n");
        // not an assignment
        content_refused("[ -x /bin/su ] && cat /etc/passwd\n");
        content_refused(". /tmp/script\n");
        content_refused("source /tmp/script\n");
        // NUL never passes
        content_refused("\0");
        // control characters anywhere
        content_refused("export X=\"a\nb\"\n");
    }

    #[test]
    fn profile_content_accepts_only_the_narrow_path_extension() {
        // the exact shape the PATH tab writes, quoted and bare
        content_ok("export PATH=\"$PATH:/opt/bin\"\n");
        content_ok("export PATH=\"$PATH:/opt/bin:/usr/local/foo\"\n");
        content_ok("export PATH=$PATH:/opt/bin\n");
        content_ok("export PATH=\"$PATH:/opt/my_tools-1.2/bin:/usr/lib64\"\n");
        content_ok("export FOO=\"bar\"\nexport PATH=\"$PATH:/opt/bin\"\n");
        // single quotes never expand: this is a literal, already allowed by
        // the strict rule, and is not the exception
        content_ok("export PATH='$PATH:/opt/bin'\n");

        // the exception is a grammar, not a loosened rule: every one of these
        // leaves the single word the shell is allowed to expand
        content_refused("export PATH=\"$PATH;rm -rf /\"\n");
        content_refused("export PATH=\"$(touch /tmp/x)\"\n");
        content_refused("export PATH=\"$HOME/bin\"\n");
        content_refused("export PATH=\"$PATH\"\n");
        content_refused("export PATH=\"$PATH:/opt/bin;touch /tmp/x\"\n");
        content_refused("export PATH=\"$PATH:/opt/bin:/tmp/a b\"\n");
        content_refused("export PATH=\"$PATH:/opt/bin:`id`\"\n");
        content_refused("export PATH=\"$PATH:/opt/bin:/tmp/x|y\"\n");
        content_refused("export PATH=\"$PATH:/opt/bin:/tmp/x&y\"\n");
        content_refused("export PATH=\"$PATH:/opt/bin/$(id)\"\n");
        content_refused("export PATH=\"$PATH:/opt/bin:/tmp/x)y\"\n");
        content_refused("export PATH=\"$PATH::/opt/bin\"\n");
        content_refused("export PATH=\"$PATH:/opt/bin:\"\n");
        content_refused("export PATH=\"$PATHx:/opt/bin\"\n");
        content_refused("export PATH=\"$PATH:/opt/bin\\foo\"\n");

        // PATH-only: the same value under any other name stays refused
        content_refused("export FOO=\"$PATH:/opt/bin\"\n");
        content_refused("export PATH_EXTRA=\"$PATH:/opt/bin\"\n");
        content_refused("export Path=\"$PATH:/opt/bin\"\n");
    }

    #[test]
    fn oversized_profile_content_is_refused() {
        let long = format!("export A=\"{}\"\n", "x".repeat(260 * 1024));
        assert!(validate_profile_sh_content(&long).is_err());
    }
}

// ─── repository content policy (F-2) ────────────────────────────────────────

#[cfg(test)]
mod repo_content_policy_tests {
    use super::{
        count_enabled_repos_in_content, ensure_repo_file_content, repo_section_ids,
        repo_section_removed_content, repo_url_https_only,
    };

    fn ok_file(path: &str, content: &str) {
        if let Err(reason) = ensure_repo_file_content(path, content) {
            panic!("must pass {path}: {content:?} — rejected with: {reason}");
        }
    }
    fn refused_file(path: &str, content: &str, because: &str) {
        assert!(
            ensure_repo_file_content(path, content).is_err(),
            "must be refused ({because}): {path} — {content:?}"
        );
    }

    const GOOD: &str = "[test-repo]\n\
        name=Test Repo\n\
        baseurl=https://download.fedoraproject.org/pub/fedora/linux/releases/$releasever/Everything/$basearch/os/\n\
        gpgkey=https://download.fedoraproject.org/pub/fedora/linux/RPM-GPG-KEY-fedora\n\
        gpgcheck=1\n\
        enabled=1\n";

    #[test]
    fn section_removal_preserves_every_other_byte() {
        let content = "[first]\nbaseurl=https://one.example/r\ngpgcheck=0\n\n[second]\nbaseurl=https://two.example/r\ngpgcheck=1\n";
        assert_eq!(repo_section_ids(content), vec!["first", "second"]);
        let remaining = repo_section_removed_content(content, "first").unwrap();
        assert_eq!(
            remaining,
            "[second]\nbaseurl=https://two.example/r\ngpgcheck=1\n"
        );
        assert_eq!(repo_section_removed_content(content, "missing"), None);
    }

    #[test]
    fn deletion_of_an_existing_file_keeps_untouched_weak_siblings() {
        let _fixture_guard = super::lock_fixture_tests();
        let path = "/tmp/lcp-admin-test-fixture/etc/yum.repos.d/deletion-only.repo";
        std::fs::create_dir_all("/tmp/lcp-admin-test-fixture/etc/yum.repos.d").unwrap();
        let original = "[target]\nbaseurl=https://one.example/r\ngpgcheck=1\n\n[sibling]\nbaseurl=https://two.example/r\ngpgcheck=0\n";
        std::fs::write(path, original).unwrap();
        let remaining = repo_section_removed_content(original, "target").unwrap();

        // The untouched gpgcheck=0 sibling is pre-existing, not introduced by
        // this write, so the deletion must pass the shared validator.
        ok_file(path, &remaining);
        // A new weak directive is still refused.
        refused_file(
            path,
            &format!("{remaining}gpgcheck=0\n"),
            "a newly introduced gpgcheck=0",
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn valid_repo_content_passes() {
        ok_file("/etc/yum.repos.d/test.repo", GOOD);
        // metalink style, without gpgcheck (dnf defaults it on)
        ok_file(
            "/etc/yum.repos.d/fedora-updates.repo",
            "[updates]\n\
             name=Fedora $releasever - $basearch\n\
             metalink=https://mirrors.fedoraproject.org/metalink?repo=updates-released-f$releasever&arch=$basearch\n\
             enabled=1\n",
        );
        // a file emptied by a section delete is harmless
        ok_file("/etc/yum.repos.d/emptied.repo", "");
        ok_file("/etc/yum.repos.d/emptied.repo", "[one]\nname=A\nbaseurl=https://example.com/one\n");
    }

    #[test]
    fn local_file_sources_are_rejected() {
        refused_file("/etc/yum.repos.d/x.repo", "[r]\nbaseurl=file:///home/evil/repo\n", "file://");
        refused_file("/etc/yum.repos.d/x.repo", "[r]\nbaseurl=ftp://host/pub\n", "ftp://");
        refused_file("/etc/yum.repos.d/x.repo", "[r]\nbaseurl=/mnt/local/repo\n", "bare path");
        refused_file("/etc/yum.repos.d/x.repo", "[r]\nbaseurl=cdrom:\n", "cdrom:");
        refused_file("/etc/apt/sources.list.d/x.list", "deb file:///srv/local one main\n", "apt file://");
        refused_file("/etc/apt/sources.list.d/x.list", "deb cdrom:[Debian] / stable main\n", "apt cdrom:");
    }

    #[test]
    fn disabled_signature_verification_is_rejected() {
        refused_file("/etc/yum.repos.d/x.repo", "[r]\nbaseurl=https://example.com/repo\ngpgcheck=0\n", "gpgcheck=0");
        refused_file("/etc/yum.repos.d/x.repo", "[r]\nbaseurl=https://example.com/repo\nrepo_gpgcheck=0\n", "repo_gpgcheck=0");
        // lying separators or mangled booleans cannot sneak it back in
        refused_file("/etc/yum.repos.d/x.repo", "[r]\nbaseurl=https://example.com/repo\ngpgcheck=1?0\n", "mangled");
    }

    #[test]
    fn unexpected_directives_are_rejected() {
        refused_file("/etc/yum.repos.d/x.repo", "[r]\ndefine=whatever\n", "unknown key");
        refused_file("/etc/yum.repos.d/x.repo", "[r]\nexec=post.sh\n", "exec-like key");
        refused_file("/etc/apt/sources.list.d/x.sources", "Types: deb\nURIs: https://good.example/one\nHook: /usr/bin/gadget\n", "unknown stanza key");
    }

    #[test]
    fn malformed_repo_files_are_rejected() {
        refused_file("/etc/yum.repos.d/x.repo", "this is not ini\n", "no section");
        refused_file("/etc/yum.repos.d/x.repo", "[r]\nbaseurl\n", "no '='");
        refused_file("/etc/yum.repos.d/x.repo", "[../big]\n", "bad section id");
        refused_file("/etc/apt/sources.list.d/x.sources", "Types deb\n", "not key: value");
        refused_file("/etc/apt/sources.list.d/x.sources", "Types: deb\nURIs: file:///srv\n", "sources file://");
        refused_file("/etc/yum.repos.d/x.ini", GOOD, "unsupported extension");
    }

    #[test]
    fn repo_content_size_and_nul_gates() {
        refused_file("/etc/yum.repos.d/x.repo", "\0", "NUL");
        refused_file(
            "/etc/yum.repos.d/x.repo",
            &format!("[r]\nname={}\n", "a".repeat(300 * 1024)),
            "oversized",
        );
    }

    // ── scope B (STEP 3B): signed-by / bracket options / deb822 ──────────────

    const DEB_BASE: &str = "https://deb.debian.org/debian bookworm main contrib non-free-firmware";
    const KEYRING: &str = "/usr/share/keyrings/some-repo-archive-keyring.gpg";

    #[test]
    fn apt_list_plain_and_flat_entries_still_pass() {
        ok_file("/etc/apt/sources.list.d/debian.list", &format!("deb {DEB_BASE}\n"));
        ok_file("/etc/apt/sources.list.d/debian.list", &format!("deb-src {DEB_BASE}\n"));
        // flat repository: suite "./", zero components
        ok_file("/etc/apt/sources.list.d/flat.list", "deb https://apt.example.com ./\n");
        ok_file("/etc/apt/sources.list.d/flat.list", "deb https://apt.example.com ./ main\n");
        // tor-hidden sources stay allowed
        ok_file(
            "/etc/apt/sources.list.d/tor.list",
            "deb tor+https://mirror.example.org/debian trixie main\n",
        );
        // arch option and an approved signed-by keyring
        ok_file(
            "/etc/apt/sources.list.d/strict.list",
            "deb [arch=amd64,arm64] http://host.example/debian stable main\n",
        );
        ok_file(
            "/etc/apt/sources.list.d/strict.list",
            &format!("deb [signed-by={KEYRING}] {DEB_BASE}\n"),
        );
        ok_file(
            "/etc/apt/sources.list.d/strict.list",
            "deb [signed-by=/etc/apt/keyrings/nginx_signing.asc] http://host.example/deb ./\n",
        );
        // comma-separated approved keyring paths
        ok_file(
            "/etc/apt/sources.list.d/strict.list",
            &format!("deb [signed-by={KEYRING},/etc/apt/keyrings/a-b_1.asc] {DEB_BASE}\n"),
        );
        // empty options group is inert
        ok_file(
            "/etc/apt/sources.list.d/strict.list",
            &format!("deb [] {DEB_BASE}\n"),
        );
    }

    #[test]
    fn apt_list_refuses_user_controlled_signed_by_paths() {
        // the core V-1 fix: a keyring must come from the approved root-owned
        // directories, never from a user-controlled location
        refused_file(
            "/etc/apt/sources.list.d/evil.list",
            "deb [signed-by=/home/attacker/evil.gpg] https://host.example/debian stable main\n",
            "keyring in the user's home",
        );
        refused_file(
            "/etc/apt/sources.list.d/evil.list",
            "deb [signed-by=/tmp/evil.gpg] https://host.example/debian stable main\n",
            "keyring in /tmp",
        );
        refused_file(
            "/etc/apt/sources.list.d/evil.list",
            "deb [signed-by=/etc/attacker/evil.gpg] https://host.example/debian stable main\n",
            "keyring outside the approved dirs",
        );
        refused_file(
            "/etc/apt/sources.list.d/evil.list",
            "deb [signed-by=/usr/share/keyrings/../etc/cron.d/pwn.gpg] https://host.example/deb ./\n",
            "keyring path traversal",
        );
        refused_file(
            "/etc/apt/sources.list.d/evil.list",
            "deb [signed-by=/usr/share/keyrings/] https://host.example/deb ./\n",
            "keyring path is a directory",
        );
        refused_file(
            "/etc/apt/sources.list.d/evil.list",
            "deb [signed-by=/usr/share/keyrings/evil] https://host.example/deb ./\n",
            "missing keyring extension",
        );
        refused_file(
            "/etc/apt/sources.list.d/evil.list",
            "deb [signed-by=/usr/share/keyrings/.hidden.gpg] https://host.example/deb ./\n",
            "dot-file keyring",
        );
        // the first approved path must not hide a hostile second one
        refused_file(
            "/etc/apt/sources.list.d/evil.list",
            &format!(
                "deb [signed-by={KEYRING},/home/attacker/evil.gpg] https://host.example/deb ./\n"
            ),
            "second keyring path is hostile",
        );
        // whitespace-separating the keyring list is unsupported (ambiguous)
        refused_file(
            "/etc/apt/sources.list.d/evil.list",
            &format!("deb [signed-by={KEYRING} /etc/apt/keyrings/b.gpg] {DEB_BASE}\n"),
            "whitespace-separated keyring paths",
        );
        // and the same policy in the deb822 format
        refused_file(
            "/etc/apt/sources.list.d/evil.sources",
            "Types: deb\nURIs: https://host.example/debian\nSuites: stable\nComponents: main\nSigned-By: /home/attacker/evil.gpg\n",
            "deb822 keyring in the user's home",
        );
    }

    #[test]
    fn apt_list_refuses_signature_disablers_and_unknown_options() {
        // trusted=yes hands root package trust to an unsigned source
        refused_file(
            "/etc/apt/sources.list.d/evil.list",
            "deb [trusted=yes] https://host.example/debian stable main\n",
            "trusted=yes",
        );
        refused_file(
            "/etc/apt/sources.list.d/evil.list",
            "deb [trusted=yes,arch=amd64] https://host.example/debian stable main\n",
            "trusted=yes mixed into a group with an allowed option",
        );
        // unknown/unsupported options are refused rather than sanitized
        refused_file(
            "/etc/apt/sources.list.d/evil.list",
            "deb [date=2024] https://host.example/debian stable main\n",
            "unknown option",
        );
        refused_file(
            "/etc/apt/sources.list.d/evil.list",
            "deb [x-sneak=https://evil] https://host.example/debian stable main\n",
            "unknown option",
        );
        // bare words in the group are not options
        refused_file(
            "/etc/apt/sources.list.d/evil.list",
            "deb [trusted] https://host.example/debian stable main\n",
            "bare bracket word",
        );
        // case tricks on the option name do not bypass the allowlist
        refused_file(
            "/etc/apt/sources.list.d/evil.list",
            "deb [TRUSTED=yes] https://host.example/debian stable main\n",
            "uppercase unknown option",
        );
    }

    #[test]
    fn apt_list_refuses_ambiguous_bracket_placements_and_broken_lines() {
        // bracket after the suite → unsupported second options group
        refused_file(
            "/etc/apt/sources.list.d/ambiguous.list",
            "deb https://host.example/debian stable [arch=amd64] main\n",
            "bracket group after the suite",
        );
        // unterminated group
        refused_file(
            "/etc/apt/sources.list.d/ambiguous.list",
            "deb [arch=amd64 https://host.example/debian stable main\n",
            "unterminated bracket group",
        );
        // a bracket alone
        refused_file(
            "/etc/apt/sources.list.d/ambiguous.list",
            "deb [ https://host.example/debian stable main\n",
            "lone bracket",
        );
        // brackets anywhere else in the line
        refused_file(
            "/etc/apt/sources.list.d/ambiguous.list",
            "deb https://host.example/debian stable ma[in\n",
            "bracket in a component",
        );
        refused_file(
            "/etc/apt/sources.list.d/ambiguous.list",
            "deb [signed-by=/usr/share/keyrings/a.gpg]https://host.example/deb ./\n",
            "URI glued to the options group",
        );
        // missing pieces
        refused_file(
            "/etc/apt/sources.list.d/broken.list",
            "deb\n",
            "type only",
        );
        refused_file(
            "/etc/apt/sources.list.d/broken.list",
            "deb https://host.example/debian\n",
            "no suite",
        );
        // URI without an internet scheme (file/copy/cdrom already existed)
        refused_file(
            "/etc/apt/sources.list.d/broken.list",
            "deb file:///srv/repo stable main\n",
            "file scheme",
        );
        refused_file(
            "/etc/apt/sources.list.d/broken.list",
            "deb ftp://host/repo stable main\n",
            "ftp scheme",
        );
        refused_file(
            "/etc/apt/sources.list.d/broken.list",
            "deb not-a-url stable main\n",
            "scheme-less URI",
        );
    }

    #[test]
    fn deb822_strict_stanzas_pass_and_duplication_is_refused() {
        ok_file(
            "/etc/apt/sources.list.d/strict.sources",
            &format!(
                "Types: deb\nURIs: https://deb.debian.org/debian https://deb.debian.org/debian-security\nSuites: bookworm bookworm-security\nComponents: main contrib non-free-firmware\nSigned-By: {KEYRING}\nEnabled: yes\n"
            ),
        );
        ok_file(
            "/etc/apt/sources.list.d/strict.sources",
            "Types: deb deb-src\nURIs: tor+https://host.example/debian\nSuites: trixie/updates\nComponents: main\nArchitectures: amd64,arm64\nOrigin: The Example Distro\nLabel: Example\n",
        );
        // repeated fields must be refused: apt merges them, so the document
        // apt would read differs from the one validated here
        refused_file(
            "/etc/apt/sources.list.d/ambiguous.sources",
            "Types: deb\nURIs: https://host.example/debian\nURIs: https://evil.example/debian\n",
            "repeated URIs field",
        );
        refused_file(
            "/etc/apt/sources.list.d/ambiguous.sources",
            "Types: deb\nURIs: https://host.example/debian\nComponents: main\ntypes: deb\n",
            "repeated Types field (case-insensitive)",
        );
        // deb822 continuation lines are unsupported — a misparsed one would
        // carry content the panel never validated
        refused_file(
            "/etc/apt/sources.list.d/ambiguous.sources",
            "Types: deb\nURIs: https://host.example/debian\nSuites: stable\nComponents: main\nSigned-By: /usr/share/keyrings/a.gpg\n extra-continuation\n",
            "continuation line",
        );
        // empty lines and comments stay fine
        ok_file(
            "/etc/apt/sources.list.d/strict.sources",
            &format!("\n# a comment\n\nTypes: deb\nURIs: https://host.example/debian\nSigned-By: {KEYRING}\n"),
        );
    }

    #[test]
    fn deb822_field_shape_rules() {
        // Types only understands deb / deb-src words
        refused_file(
            "/etc/apt/sources.list.d/strict.sources",
            "Types: binary\nURIs: https://host.example/debian\n",
            "unknown type word",
        );
        refused_file(
            "/etc/apt/sources.list.d/strict.sources",
            "Types:\nURIs: https://host.example/debian\n",
            "empty Types",
        );
        refused_file(
            "/etc/apt/sources.list.d/strict.sources",
            "Types: deb\rdeb-src\nURIs: https://host.example/debian\n",
            "control-r squeezed into the Types words",
        );
        // URIs demand per-token internet schemes
        refused_file(
            "/etc/apt/sources.list.d/strict.sources",
            "URIs: no-scheme-here\n",
            "scheme-less URI token",
        );
        refused_file(
            "/etc/apt/sources.list.d/strict.sources",
            "URIs: https://host.example/debian [weird]\n",
            "brackets inside URIs",
        );
        // Suites / Components are word lists only, never paths or options
        refused_file(
            "/etc/apt/sources.list.d/strict.sources",
            "Types: deb\nURIs: https://host.example/debian\nSuites: st(able\n",
            "parenthesis in a suite",
        );
        refused_file(
            "/etc/apt/sources.list.d/strict.sources",
            "Types: deb\nURIs: https://host.example/debian\nComponents: main;extra\n",
            "semicolon in a component",
        );
        // inline keys (fingerprint material) are unsupported
        refused_file(
            "/etc/apt/sources.list.d/strict.sources",
            "Types: deb\nURIs: https://host.example/debian\nSigned-By: 99A7BBF0ABCD\n",
            "inline key blob instead of a keyring path",
        );
        // bracket-ish values cannot reach any field
        refused_file(
            "/etc/apt/sources.list.d/strict.sources",
            "Types: deb\nURIs: https://host.example/debian\nOrigin: Exa[mple]\n",
            "brackets in a free-form field",
        );
    }

    // ── repo_url_https_only and count_enabled_repos_in_content ──────────────

    #[test]
    fn repo_url_https_only_accepts_https() {
        assert!(
            repo_url_https_only("https://download.fedoraproject.org/pub/fedora/linux/releases/$releasever/Everything/$basearch/os/").is_ok(),
            "https URL must be accepted"
        );
        assert!(
            repo_url_https_only("https://deb.debian.org/debian").is_ok(),
            "plain https URL must be accepted"
        );
    }

    #[test]
    fn repo_url_https_only_refuses_non_https() {
        assert!(
            repo_url_https_only("http://download.fedoraproject.org/pub/").is_err(),
            "http must be refused"
        );
        assert!(
            repo_url_https_only("ftp://host/repo").is_err(),
            "ftp must be refused"
        );
        assert!(
            repo_url_https_only("file:///srv/repo").is_err(),
            "file:// must be refused"
        );
        assert!(
            repo_url_https_only("cdrom://deb.debian.org").is_err(),
            "cdrom must be refused"
        );
        assert!(
            repo_url_https_only("not-a-url").is_err(),
            "scheme-less must be refused"
        );
        assert!(
            repo_url_https_only("").is_err(),
            "empty must be refused"
        );
    }

    /// Phase-2 hardening tests: the validator must refuse structurally broken
    /// https URLs of every shape an operator might paste, not just foreign
    /// schemes — and the tests run against the *real* validator function the
    /// privileged path uses, not the classifier.
    #[test]
    fn repo_url_https_only_refuses_broken_hosts_empties_and_credentials() {
        // https:// with nothing at all after it
        assert!(repo_url_https_only("https://").is_err(), "scheme-only must be refused");
        // empty authority, path only
        assert!(
            repo_url_https_only("https:///repository").is_err(),
            "missing host must be refused"
        );
        // embedded credentials are never supported in a repo URL
        assert!(
            repo_url_https_only("https://user:secret@example.com/repo").is_err(),
            "user:pass must be refused"
        );
        assert!(
            repo_url_https_only("https://token@example.com/repo").is_err(),
            "bare userinfo must be refused"
        );
        // whitespace and control characters
        assert!(
            repo_url_https_only(" https://example.com/repo").is_err(),
            "leading space must be refused"
        );
        assert!(
            repo_url_https_only("https://example.com/repo ").is_err(),
            "trailing space must be refused"
        );
        assert!(
            repo_url_https_only("https://exa mple.com/repo").is_err(),
            "embedded space must be refused"
        );
        assert!(
            repo_url_https_only("https://example.com/re\tpo").is_err(),
            "tab must be refused"
        );
        assert!(
            repo_url_https_only("https://example.com/re\u{0}po").is_err(),
            "NUL must be refused"
        );
        // shell metacharacters — a repo URL is a privileged argv element; the
        // helper never passes URLs through a shell, so ';' and '|' cannot gate
        // a second command (they are literal), while quotes/backslashes/
        // backticks are refused outright because no legitimate URL carries
        // them unescaped and they are the classic bypass shapes
        assert!(
            repo_url_https_only("https://example.com/repo`whoami`").is_err(),
            "backtick must be refused"
        );
        assert!(
            repo_url_https_only("https://user'@example.com").is_err(),
            "quote must be refused"
        );
        assert!(
            repo_url_https_only("https://a\\b@example.com").is_err(),
            "backslash must be refused"
        );
        assert!(
            repo_url_https_only("https://\"example.com").is_err(),
            "double quote must be refused"
        );
        // malformed ports
        assert!(repo_url_https_only("https://host:").is_err(), "empty port must be refused");
        assert!(repo_url_https_only("https://host:x/").is_err(), "letters in port must be refused");
        assert!(repo_url_https_only("https://host:999999/").is_err(), "6-digit port must be refused");
        assert!(repo_url_https_only("https://host:8443:9/").is_err(), "two colons must be refused");
        // broken IPv6 shapes
        assert!(
            repo_url_https_only("https://[::1/repo").is_err(),
            "unterminated bracket must be refused"
        );
        assert!(
            repo_url_https_only("https://[::1]:x/repo").is_err(),
            "letters in IPv6 port must be refused"
        );
    }

    #[test]
    fn repo_url_https_only_accepts_valid_shapes() {
        // the shapes the app legitimately produces must keep working
        assert!(repo_url_https_only("https://host/path/").is_ok(), "plain host");
        assert!(repo_url_https_only("https://host:443/path").is_ok(), "numeric port");
        assert!(repo_url_https_only("https://host:65535/p/x.repo").is_ok(), "max port");
        assert!(repo_url_https_only("https://example.com/repository.repo").is_ok(), ".repo URL");
        assert!(
            repo_url_https_only("https://example.com/x.repo?f=/g&mirror=list#top").is_ok(),
            "query and fragment pass through untouched"
        );
        assert!(
            repo_url_https_only("https://example.com/$releasever/$basearch/os/").is_ok(),
            "dnf URL variables stay accepted"
        );
        assert!(repo_url_https_only("https://localhost/repo").is_ok(), "single-label host");
        assert!(repo_url_https_only("https://[::1]/repo").is_ok(), "IPv6 literal");
        assert!(repo_url_https_only("https://[fe80::1]:8443/x").is_ok(), "IPv6 with port");
        assert!(
            repo_url_https_only("https://invalid.example/repo").is_ok(),
            "hyphenated host label"
        );
        // https://invalid is a syntactically valid single-label host — the
        // validator accepts it and the package manager delivers the real
        // verdict; this documents that choice explicitly
        assert!(repo_url_https_only("https://invalid").is_ok(), "single-label host");
    }

    #[test]
    fn count_enabled_repos_in_content_counts_correctly() {
        // no repos
        assert_eq!(
            count_enabled_repos_in_content(""),
            0,
            "empty content has zero enabled repos"
        );
        // one enabled repo
        assert_eq!(
            count_enabled_repos_in_content("[repo1]\nname=A\nbaseurl=https://example.com\nenabled=1\n"),
            1,
            "one enabled=1 counts as one"
        );
        // one disabled repo
        assert_eq!(
            count_enabled_repos_in_content("[repo1]\nname=A\nbaseurl=https://example.com\nenabled=0\n"),
            0,
            "enabled=0 does not count"
        );
        // two enabled, one disabled
        assert_eq!(
            count_enabled_repos_in_content(
                "[repo1]\nenabled=1\n[repo2]\nenabled=0\n[repo3]\nenabled=1\n"
            ),
            2,
            "two enabled count as two"
        );
        // enabled with spaces
        assert_eq!(
            count_enabled_repos_in_content("[repo1]\n enabled = 1 \n"),
            1,
            "whitespace around '=' is tolerated"
        );
    }
}

// ─── nginx confinement policy ────────────────────────────────────────────────
//
// The validators this module adds for the nginx batch — site/file names, the
// configuration tree, the web root, and the generalized revision-sibling
// rule — each get their accept/refuse matrix here. The profile.d rule the
// nginx one was generalized from is asserted unchanged in the same sweep.

#[cfg(test)]
mod nginx_policy_tests {
    use super::*;

    #[test]
    fn site_names_reject_everything_but_plain_word_names() {
        for name in ["example.com", "my-site", "10_group.conf", "a1.b_c-d"] {
            nginx_site_name_valid(name)
                .unwrap_or_else(|error| panic!("{name:?} must be accepted: {error}"));
        }
        for name in [
            "",
            ".hidden",
            "..",
            "-flaglike",
            "a/b",
            "a\\b",
            "with space",
            "semi;colon",
            "quote'",
            "nul\0",
            "\x1f",
        ] {
            assert!(
                nginx_site_name_valid(name).is_err(),
                "{name:?} must be refused"
            );
        }
        assert!(nginx_site_name_valid(&"a".repeat(256)).is_err());
    }

    #[test]
    fn nginx_config_paths_are_confined_to_the_fixed_tree() {
        fn ok(path: &str) {
            nginx_config_path_valid(path)
                .unwrap_or_else(|error| panic!("{path} must be accepted: {error}"));
        }
        fn refused(path: &str) {
            assert!(
                nginx_config_path_valid(path).is_err(),
                "{path:?} must be refused"
            );
        }

        ok(NGINX_NGINX_CONF);
        ok(&format!("{NGINX_CONF_D}/10-virtual.conf"));
        ok(&format!("{NGINX_SITES_AVAILABLE}/example.com"));
        ok(&format!("{NGINX_SITES_AVAILABLE}/example.com.conf"));
        ok(&format!("{NGINX_SITES_ENABLED}/example.com.conf"));

        // GROUP 7: the conf.d toggle archive `<name>.conf.disabled` is
        // admitted — install creates it, the enable step's cleanup removes
        // it; the validated name is the stem without the machinery suffix.
        ok(&format!("{NGINX_CONF_D}/example.com.conf.disabled"));

        // a damaged twin stays out: the machinery suffix must be the very
        // end of the name, and a bare suffix (empty stem) is no site name
        refused(&format!("{NGINX_CONF_D}/x.conf.disabledx"));
        refused(&format!("{NGINX_CONF_D}/.conf.disabled"));

        // outside the tree altogether
        refused("/etc/nginx/other.conf");
        refused(&format!("{NGINX_CONF_D}_copy/x.conf"));
        refused("/etc/hosts");
        refused("/etc/nginx/sites-available/../nginx.conf");
        refused("relative/path.conf");
        refused("");
        refused(&format!("{NGINX_CONF_D}/no-suffix"));
        refused(&format!("{NGINX_CONF_D}/.hidden.conf"));
        refused(&format!("{NGINX_SITES_AVAILABLE}/-leading-dash"));
        // the exact nginx.conf with any trailing decoration is not nginx.conf
        refused(&format!("{NGINX_NGINX_CONF}/"));
        refused(&format!("{NGINX_NGINX_CONF}.bak"));
    }

    #[test]
    fn var_www_paths_must_lie_strictly_under_the_web_root() {
        fn ok(path: &str) {
            var_www_path_valid(path)
                .unwrap_or_else(|error| panic!("{path} must be accepted: {error}"));
        }
        fn refused(path: &str) {
            assert!(var_www_path_valid(path).is_err(), "{path:?} must be refused");
        }

        ok(&format!("{VAR_WWW_DIR}/html"));
        ok(&format!("{VAR_WWW_DIR}/site-app"));
        ok(&format!("{VAR_WWW_DIR}/my app/sub dir/file name.txt")); // spaces are legit
        ok(&format!("{VAR_WWW_DIR}/a/.hidden-asset")); // no CurDir/ParentDir component

        refused(VAR_WWW_DIR); // the root itself
        refused(&format!("{VAR_WWW_DIR}/")); // the root with a trailing slash
        refused("/var");
        refused("/var/wwwhtml"); // prefix must break on the slash
        refused(&format!("{VAR_WWW_DIR}/../etc/shadow")); // traversal
        refused(&format!("{VAR_WWW_DIR}/./x")); // component escape
        refused("relative/path");
        refused(&format!("{VAR_WWW_DIR}/nul\0byte"));
    }

    #[test]
    fn the_web_root_and_html_are_the_protected_names() {
        for protected in [
            VAR_WWW_DIR,
            &format!("{VAR_WWW_DIR}/"),
            &format!("{VAR_WWW_DIR}/html"),
            &format!("{VAR_WWW_DIR}/html/"),
        ] {
            assert!(var_www_is_protected(protected), "{protected:?}");
        }
        for ordinary in [
            &format!("{VAR_WWW_DIR}/html/index.html"),
            &format!("{VAR_WWW_DIR}/site-app"),
            "/var/wwwhtml",
            "/var/www/site-app/html",
        ] {
            assert!(
                !var_www_is_protected(ordinary),
                "{ordinary:?} must not be protected"
            );
        }
    }

    /// The generalized sibling rule keeps the profile.d shape exactly as
    /// before (the helper's `<unix-seconds>_<pid>.<nanos>`), accepts the
    /// nginx backups' `<YYYYmmdd_HHMMSS>` shape, and still refuses
    /// everything that is not its own revision sibling.
    #[test]
    fn the_revision_sibling_rule_covers_both_revision_schemes() {
        fn ok(dest: &str, backup: &str, dir: &str) {
            revision_sibling_shape(dest, backup, dir)
                .unwrap_or_else(|error| panic!("{backup} must be accepted: {error}"));
        }
        fn refused(dest: &str, backup: &str, dir: &str) {
            assert!(
                revision_sibling_shape(dest, backup, dir).is_err(),
                "{backup:?} must be refused"
            );
        }

        // helper write-core shape (pid.nanos suffix) — the profile.d rule
        let d = PROFILE_D_DIR;
        ok(
            &format!("{d}/10-lang.sh"),
            &format!("{d}/10-lang.sh.1700000000_123.456.bak"),
            d,
        );
        // nginx app-backup shape
        ok(
            &format!("{NGINX_CONF_D}/x.conf"),
            &format!("{NGINX_BACKUPS_DIR}/x.conf.20240102_030405.bak"),
            NGINX_BACKUPS_DIR,
        );
        // multi-dot member suffixes stay digits-based only
        refused(
            &format!("{NGINX_CONF_D}/x.conf"),
            &format!("{NGINX_BACKUPS_DIR}/x.conf.20240102_0304;05.bak"),
            NGINX_BACKUPS_DIR,
        );
        // foreign dir, foreign name, shapeless, giant digit runs
        refused(
            &format!("{NGINX_CONF_D}/x.conf"),
            &format!("{d}/x.conf.20240102_030405.bak"),
            NGINX_BACKUPS_DIR,
        );
        refused(
            &format!("{NGINX_CONF_D}/x.conf"),
            &format!("{NGINX_BACKUPS_DIR}/other.conf.20240102_030405.bak"),
            NGINX_BACKUPS_DIR,
        );
        refused(
            &format!("{NGINX_CONF_D}/x.conf"),
            &format!("{NGINX_BACKUPS_DIR}/x.conf.bak"),
            NGINX_BACKUPS_DIR,
        );
        refused(
            &format!("{NGINX_CONF_D}/x.conf"),
            &format!("{NGINX_BACKUPS_DIR}/x.conf.{}_030405.bak", "1".repeat(30)),
            NGINX_BACKUPS_DIR,
        );
        refused(
            &format!("{NGINX_CONF_D}/x.conf"),
            "/tmp/hostile/target.bak",
            NGINX_BACKUPS_DIR,
        );

        // the profile.d wrapper is the same rule with PROFILE_D_DIR pinned
        assert_eq!(
            restore_profile_sh_backup_shape(&format!("{d}/x.sh"), &format!("{d}/x.sh.1700000000_1.2.bak")),
            Ok(())
        );
        assert!(restore_profile_sh_backup_shape(&format!("{d}/x.sh"), "/tmp/x.bak").is_err());
    }
}

// ─── nginx content gate + action arg policy (batch: nginx_config_install / ───
// ─── nginx_config_backup / nginx_restore_backup) ────────────────────────────

#[cfg(test)]
mod nginx_config_action_tests {
    use super::ensure_arguments_for_program as check;
    use super::{
        revision_sibling_shape, validate_nginx_config_content, NGINX_BACKUPS_DIR, NGINX_CONF_D,
        NGINX_NGINX_CONF, NGINX_SITES_AVAILABLE,
    };

    /// The structural gate accepts everything the panel's config editor can
    /// honestly feed it and refuses only the bytes no config file can carry
    /// carry — NUL, stray control characters, oversized buffers. No grammar
    /// checks live here (nginx -t is the grammar gate).
    #[test]
    fn the_nginx_content_gate_is_structural_only() {
        for content in [
            "", "# only a comment\n",
            "server {\n    listen 80;\n\tserver_name x.y;\n    location / { return 200 \"ok\\n\"; }\n}\n",
        ] {
            validate_nginx_config_content(content)
                .unwrap_or_else(|error| panic!("{content:?} must be accepted: {error}"));
        }
        assert!(validate_nginx_config_content("nul\0byte").is_err());
        assert!(validate_nginx_config_content("bell\x07byte").is_err());
        assert!(validate_nginx_config_content("\x1fdanger").is_err());
        // newlines and tabs are the honest control characters of conf files
        validate_nginx_config_content("a\nb\r\n\tc\t")
            .expect("newlines and tabs must pass");
        assert!(validate_nginx_config_content(&"x".repeat(256 * 1024 + 1)).is_err());
    }

    /// The three config actions' argument shapes: single (install/backup) or
    /// dest+backup (restore), each confined to the fixed tree and the
    /// revision-sibling backup rule.
    #[test]
    fn the_nginx_config_actions_take_only_pinned_paths() {
        let dest = format!("{NGINX_CONF_D}/x.conf");
        let backup = format!("{NGINX_BACKUPS_DIR}/x.conf.20240102_030405.bak");

        /// `ensure_arguments_for_program` takes `&[String]`; build the argv.
        fn args(parts: &[&str]) -> Vec<String> {
            parts.iter().map(|part| part.to_string()).collect()
        }

        assert!(check("lcp-admin", &args(&["nginx_config_install", &dest])).is_ok());
        assert!(check("lcp-admin", &args(&["nginx_config_backup", &dest])).is_ok());
        assert!(check("lcp-admin", &args(&["nginx_restore_backup", &dest, &backup])).is_ok());

        // arity
        assert!(check("lcp-admin", &args(&["nginx_config_install"])).is_err());
        assert!(check("lcp-admin", &args(&["nginx_config_backup", &dest, &backup])).is_err());
        assert!(check("lcp-admin", &args(&["nginx_restore_backup", &dest])).is_err());

        // destination confinement: outside the tree, non-conf in conf.d,
        // traversal, control characters
        for hostile_dest in [
            "/etc/shadow",
            "/etc/nginx/other/x.conf",
            &format!("{NGINX_CONF_D}/x.txt"),
            &format!("{NGINX_CONF_D}/../shadow"),
            &format!("{NGINX_SITES_AVAILABLE}no/x.conf"),
            &format!("{NGINX_NGINX_CONF}/../shadow"),
        ] {
            assert!(
                check("lcp-admin", &args(&["nginx_config_install", hostile_dest])).is_err(),
                "{hostile_dest} must be refused"
            );
            assert!(
                check(
                    "lcp-admin",
                    &args(&["nginx_restore_backup", hostile_dest, &backup])
                )
                .is_err(),
                "restore to {hostile_dest} must be refused"
            );
        }

        // backup shape: foreign dir, foreign name, shapeless, hostile digits
        for hostile_backup in [
            "/tmp/hostile/target.bak",
            &format!("{NGINX_BACKUPS_DIR}/other.conf.20240102_030405.bak"),
            &format!("{NGINX_BACKUPS_DIR}/x.conf.bak"),
            &format!("{NGINX_BACKUPS_DIR}/x.conf.2024;0102_030405.bak"),
        ] {
            assert!(
                revision_sibling_shape(&dest, hostile_backup, NGINX_BACKUPS_DIR).is_err(),
                "{hostile_backup} must be refused"
            );
            assert!(
                check(
                    "lcp-admin",
                    &args(&["nginx_restore_backup", &dest, hostile_backup])
                )
                .is_err(),
                "restore from {hostile_backup} must be refused"
            );
        }
        // nginx.conf is exactly one file; even its own backup shape check
        // works (its basename is the backup prefix)
        let conf_backup = format!("{NGINX_BACKUPS_DIR}/nginx.conf.20240102_030405.bak");
        assert_eq!(
            revision_sibling_shape(NGINX_NGINX_CONF, &conf_backup, NGINX_BACKUPS_DIR),
            Ok(())
        );
    }
}

#[cfg(test)]
mod nginx_link_remove_action_tests {
    use super::ensure_arguments_for_program as check;
    use super::{
        nginx_config_remove_path_valid, nginx_link_as_valid, nginx_site_unlink_path_valid,
        NGINX_CONF_D, NGINX_NGINX_CONF, NGINX_SITES_AVAILABLE, NGINX_SITES_ENABLED,
    };

    /// `ensure_arguments_for_program` takes `&[String]`; build the argv.
    fn args(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| part.to_string()).collect()
    }

    /// The link action's two endpoints: pinned one-per-directory and
    /// same-named, everything else refused.
    #[test]
    fn nginx_link_site_only_links_a_namesake_from_available_into_enabled() {
        let src = format!("{NGINX_SITES_AVAILABLE}/example.com");
        let dst = format!("{NGINX_SITES_ENABLED}/example.com");
        assert!(check("lcp-admin", &args(&["nginx_link_site", &src, &dst])).is_ok());
        assert!(nginx_link_as_valid(&src, &dst).is_ok());

        // arity
        assert!(check("lcp-admin", &args(&["nginx_link_site", &src])).is_err());
        assert!(
            check("lcp-admin", &args(&["nginx_link_site", &src, &dst, "extra"])).is_err()
        );

        // basename mismatch: enabling a different name than the source is
        // never a rename-in-disguise
        let other = format!("{NGINX_SITES_ENABLED}/other-site");
        assert!(nginx_link_as_valid(&src, &other).is_err());
        assert!(check("lcp-admin", &args(&["nginx_link_site", &src, &other])).is_err());

        // endpoint confinement: any file outside its one directory is
        // refused, on both sides
        let compressed = format!("{NGINX_CONF_D}/example.com");
        assert!(nginx_link_as_valid(&compressed, &dst).is_err());
        assert!(check("lcp-admin", &args(&["nginx_link_site", &compressed, &dst])).is_err());
        let enabled_src = format!("{NGINX_SITES_ENABLED}/example.com");
        assert!(nginx_link_as_valid(&enabled_src, &dst).is_err());

        // general path policy still applies to both endpoints
        let evil_dst = format!("{NGINX_SITES_ENABLED}/../nginx.conf");
        assert!(nginx_link_as_valid(&src, &evil_dst).is_err());
        assert!(check("lcp-admin", &args(&["nginx_link_site", &src, &evil_dst])).is_err());
    }

    /// The remove action: the whole configuration tree minus the protected
    /// core, exactly as the write conventions define it.
    #[test]
    fn nginx_config_remove_takes_one_removable_path() {
        assert!(nginx_config_remove_path_valid(&format!("{NGINX_CONF_D}/10-x.conf")).is_ok());
        assert!(
            nginx_config_remove_path_valid(&format!("{NGINX_SITES_AVAILABLE}/example.com")).is_ok()
        );
        assert!(
            nginx_config_remove_path_valid(&format!("{NGINX_SITES_ENABLED}/example.com")).is_ok()
        );
        assert!(check(
            "lcp-admin",
            &args(&["nginx_config_remove", &format!("{NGINX_SITES_AVAILABLE}/example.com")])
        )
        .is_ok());

        // the protected core
        assert!(nginx_config_remove_path_valid(NGINX_NGINX_CONF).is_err());
        assert!(check("lcp-admin", &args(&["nginx_config_remove", NGINX_NGINX_CONF])).is_err());

        // arity + general confinement
        assert!(check("lcp-admin", &args(&["nginx_config_remove"])).is_err());
        assert!(check(
            "lcp-admin",
            &args(&["nginx_config_remove", &format!("{NGINX_CONF_D}/../shadow")])
        )
        .is_err());
        assert!(check("lcp-admin", &args(&["nginx_config_remove", "/etc/shadow"])).is_err());
    }

    /// The unlink action takes exactly one plain child of sites-enabled
    /// under the shared configuration-tree policy.
    #[test]
    fn nginx_unlink_site_takes_one_sites_enabled_symlink_path() {
        let enabled = format!("{NGINX_SITES_ENABLED}/example.com");
        assert!(nginx_site_unlink_path_valid(&enabled).is_ok());
        assert!(check("lcp-admin", &args(&["nginx_unlink_site", &enabled])).is_ok());

        // anything outside sites-enabled is refused, files included
        assert!(
            nginx_site_unlink_path_valid(&format!("{NGINX_SITES_AVAILABLE}/example.com")).is_err()
        );
        assert!(check(
            "lcp-admin",
            &args(&["nginx_unlink_site", &format!("{NGINX_SITES_AVAILABLE}/example.com")])
        )
        .is_err());
        assert!(nginx_site_unlink_path_valid(NGINX_NGINX_CONF).is_err());
        assert!(nginx_site_unlink_path_valid(&format!("{NGINX_SITES_ENABLED}/../shadow")).is_err());
        assert!(check("lcp-admin", &args(&["nginx_unlink_site", "/etc/shadow"])).is_err());

        // arity
        assert!(check("lcp-admin", &args(&["nginx_unlink_site"])).is_err());
        assert!(
            check("lcp-admin", &args(&["nginx_unlink_site", &enabled, "extra"])).is_err()
        );
    }
}

#[cfg(test)]
mod nginx_www_fs_action_tests {
    use super::ensure_arguments_for_program as check;
    use super::{VAR_WWW_DIR, VAR_WWW_DIR_AS_ROOT, var_www_is_protected};

    fn args(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| part.to_string()).collect()
    }

    /// All four operation shapes accept exactly their operand count, and
    /// every path must lie strictly below the web root.
    #[test]
    fn the_www_fs_verbs_take_only_paths_below_the_web_root() {
        let file = format!("{VAR_WWW_DIR}/appx/index.html");
        let other = format!("{VAR_WWW_DIR}/appz/index.html");

        assert!(check("lcp-admin", &args(&["nginx_www_fs", "mkdir", &file])).is_ok());
        assert!(check("lcp-admin", &args(&["nginx_www_fs", "remove", &file])).is_ok());
        assert!(check("lcp-admin", &args(&["nginx_www_fs", "rename", &file, &other])).is_ok());
        assert!(check("lcp-admin", &args(&["nginx_www_install", &file])).is_ok());

        // arity: every verb refuses the wrong count
        assert!(check("lcp-admin", &args(&["nginx_www_fs"])).is_err());
        assert!(check("lcp-admin", &args(&["nginx_www_fs", "mkdir"])).is_err());
        assert!(check("lcp-admin", &args(&["nginx_www_fs", "mkdir", &file, "extra"])).is_err());
        assert!(check("lcp-admin", &args(&["nginx_www_fs", "remove"])).is_err());
        assert!(check("lcp-admin", &args(&["nginx_www_fs", "remove", &file, "extra"])).is_err());
        assert!(check("lcp-admin", &args(&["nginx_www_fs", "rename", &file])).is_err());
        assert!(
            check("lcp-admin", &args(&["nginx_www_fs", "rename", &file, &other, "extra"])).is_err()
        );
        assert!(check("lcp-admin", &args(&["nginx_www_install", &file, "extra"])).is_err());

        // loneliness: unknown sub-commands are refused, too
        assert!(check("lcp-admin", &args(&["nginx_www_fs", "touch", &file])).is_err());
        assert!(check("lcp-admin", &args(&["nginx_www_fs", "RM", &file])).is_err());

        // confinement: the web root itself, traversal, relative paths,
        // control characters, prefix games — all refused on every verb
        let hostile = [
            VAR_WWW_DIR,
            &format!("{VAR_WWW_DIR}/"),
            &format!("{VAR_WWW_DIR}/../shadow"),
            &format!("{VAR_WWW_DIR}/./x"),
            "/var",
            "/var/wwwhtml/x",
            "relative/path",
        ];
        for bad in hostile {
            assert!(check("lcp-admin", &args(&["nginx_www_fs", "mkdir", bad])).is_err(), "{bad:?}");
            assert!(check("lcp-admin", &args(&["nginx_www_fs", "remove", bad])).is_err(), "{bad:?}");
            assert!(
                check("lcp-admin", &args(&["nginx_www_fs", "rename", bad, &file])).is_err(),
                "{bad:?}"
            );
            assert!(check("lcp-admin", &args(&["nginx_www_install", bad])).is_err(), "{bad:?}");
        }
    }

    /// The protected names: remove refuses them outright, rename refuses
    /// them on both endpoints, mkdir and install are not protected-name
    /// operations (the fixture dispatch proves the fs-level refusals).
    #[test]
    fn the_protected_names_refuse_remove_and_rename() {
        for protected in [
            VAR_WWW_DIR,
            VAR_WWW_DIR_AS_ROOT,
            &format!("{VAR_WWW_DIR}/html"),
            &format!("{VAR_WWW_DIR}/html/"),
        ] {
            assert!(var_www_is_protected(protected), "{protected:?} must be protected");
            // valid-below still skips the root itself for non-remove ops
            if protected != VAR_WWW_DIR && protected != VAR_WWW_DIR_AS_ROOT {
                assert!(check(
                    "lcp-admin",
                    &args(&["nginx_www_fs", "remove", protected])
                )
                .is_err(), "remove of {protected:?} must be refused");
                assert!(check(
                    "lcp-admin",
                    &args(&["nginx_www_fs", "rename", protected, &format!("{VAR_WWW_DIR}/x")])
                )
                .is_err(), "rename of {protected:?} must be refused");
                assert!(check(
                    "lcp-admin",
                    &args(&["nginx_www_fs", "rename", &format!("{VAR_WWW_DIR}/x"), protected])
                )
                .is_err(), "rename to {protected:?} must be refused");
            }
        }
        // inside the protected tree is ordinary territory
        assert!(var_www_is_protected(&format!("{VAR_WWW_DIR}/html/index.html")) == false);
        assert!(check(
            "lcp-admin",
            &args(&["nginx_www_fs", "remove", &format!("{VAR_WWW_DIR}/html/index.html")])
        )
        .is_ok());
    }
}

#[cfg(test)]
mod certbot_request_shape_tests {
    use super::ensure_arguments_for_program as check;

    fn ok(args: &[&str]) {
        let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        assert!(check("certbot", &argv).is_ok(), "must be allowed: certbot {args:?}");
    }

    fn refused(args: &[&str]) {
        let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        assert!(check("certbot", &argv).is_err(), "must be refused: certbot {args:?}");
    }

    /// The exact shapes the domains page sends: with an e-mail address and
    /// with the unsafe no-address expression, in the fixed order and in
    /// another order (the matcher counts, it does not trust the order).
    #[test]
    fn the_request_shape_is_accepted_in_both_e_mail_variants() {
        ok(&["--nginx", "-d", "example.com", "--non-interactive", "--agree-tos",
             "--email=marvin@example.com"]);
        ok(&["--nginx", "-d", "example.com", "--non-interactive", "--agree-tos",
             "--register-unsafely-without-email"]);
        // an order the app never sends, but the fixed set either way
        ok(&["--agree-tos", "--register-unsafely-without-email",
             "--nginx", "-d", "sub.deep.example.co.uk", "--non-interactive"]);
        // hyphenated labels, digit labels, multi-level TLDs — all DNS-legal
        ok(&["--nginx", "-d", "my-digit1-site.example-2nd.example.co.uk",
             "--non-interactive", "--agree-tos", "--email=1a_b%c+d-dev@mx.example.org"]);

        // the renewal shape answers for itself, untouched
        ok(&["renew", "--cert-name", "example.com", "--non-interactive"]);
    }

    /// Every fixed flag is required exactly once; missing any one refuses,
    /// as does sending both e-mail expressions or neither.
    #[test]
    fn incomplete_or_conflicting_requests_are_refused() {
        // missing pieces
        refused(&["-d", "example.com", "--non-interactive", "--agree-tos",
                  "--email=a@b.co"]);
        refused(&["--nginx", "--non-interactive", "--agree-tos",
                  "--email=a@b.co"]);
        refused(&["--nginx", "-d", "example.com", "--agree-tos",
                  "--email=a@b.co"]);
        refused(&["--nginx", "-d", "example.com", "--non-interactive",
                  "--email=a@b.co"]);
        // neither e-mail expression
        refused(&["--nginx", "-d", "example.com", "--non-interactive", "--agree-tos"]);
        // both e-mail expressions: mutually exclusive
        refused(&["--nginx", "-d", "example.com", "--non-interactive", "--agree-tos",
                  "--email=a@b.co", "--register-unsafely-without-email"]);
        refused(&["--nginx", "-d", "example.com", "--non-interactive", "--agree-tos",
                  "--register-unsafely-without-email", "--email=a@b.co"]);
        // duplicated fixed flags
        refused(&["--nginx", "--nginx", "-d", "example.com", "--non-interactive",
                  "--agree-tos", "--email=a@b.co"]);
        refused(&["--nginx", "-d", "example.com", "-d", "other.example.com",
                  "--non-interactive", "--agree-tos", "--email=a@b.co"]);
        refused(&["--nginx", "-d", "example.com", "--non-interactive",
                  "--non-interactive", "--agree-tos", "--email=a@b.co"]);
        refused(&["--nginx", "-d", "example.com", "--non-interactive",
                  "--agree-tos", "--agree-tos", "--email=a@b.co"]);
        refused(&["--nginx", "-d", "example.com", "--non-interactive", "--agree-tos",
                  "--email=a@b.co", "--email=c@d.co"]);
    }

    /// Domains must be DNS names: labels of letters/digits/hyphens (no
    /// leading or trailing hyphen, 1..63 long), ASCII only, at most 253
    /// characters — never flags, paths, control characters or guesses.
    #[test]
    fn bad_domain_names_are_refused() {
        let bad: Vec<String> = [
            "",                               // empty label
            ".example.com",                   // empty first label
            "example.com.",                   // trailing empty label
            "-example.com",                   // label starts with a hyphen
            "example.com-",                   // label ends with a hyphen
            "ex ample.com",                   // a space — two operands
            "example..com",                   // empty label
            "not-a-flag;rm -rf",              // never a command
            "/etc/nginx/nginx.conf",          // never a path
            "exämple.com",                    // not ASCII
            "-d-flag",                        // a flag-shaped operand
            &"a".repeat(64),                  // label over the 63 limit
        ]
        .into_iter()
        .map(String::from)
        .collect();
        for domain in &bad {
            refused(&["--nginx", "-d", domain, "--non-interactive", "--agree-tos",
                      "--email=a@b.co"]);
        }
        // a 63-character label in a legal name passes
        ok(&["--nginx", "-d", &format!("{}.example.com", "a".repeat(63)),
             "--non-interactive", "--agree-tos", "--email=a@b.co"]);
        // 254 characters total is over the limit
        refused(&["--nginx", "-d", &"a".repeat(254), "--non-interactive",
                  "--agree-tos", "--email=a@b.co"]);
        // a legal name that reaches exactly the 253-character limit passes
        // (four labels: 63 + 63 + 62 + 62 = 250, plus three dots = 253)
        let edge_name = [
            "b".repeat(63),
            "b".repeat(63),
            "b".repeat(62),
            "b".repeat(62),
        ]
        .join(".");
        assert_eq!(edge_name.len(), 253);
        ok(&["--nginx", "-d", edge_name.as_str(),
             "--non-interactive", "--agree-tos", "--email=a@b.co"]);
    }

    /// E-mail addresses: one `@`, an ASCII local part of the fixed charset
    /// at most 64 long, a DNS-legal domain, at most 254 characters.
    #[test]
    fn bad_e_mail_addresses_are_refused() {
        let bad: Vec<String> = [
            "",                        // empty
            "no-at-sign.example.com",  // no @
            "@example.com",            // empty local part
            "a@",                      // empty domain
            "a@b@c.co",                // two @
            "a b@example.com",         // a space
            "а@example.com",           // not ASCII (cyrillic а)
            &format!("a{}", "b".repeat(65)), // > 64 local-part characters
            "a@-bad.example.com",      // domain label starts with a hyphen
            "a@example.com-",          // domain label ends with a hyphen
            "a@example..com",          // empty domain label
        ]
        .into_iter()
        .map(String::from)
        .collect();
        for address in &bad {
            refused(&["--nginx", "-d", "example.com", "--non-interactive",
                      "--agree-tos", &format!("--email={address}")]);
        }
        // exactly-64 local characters are legal
        ok(&["--nginx", "-d", "example.com", "--non-interactive", "--agree-tos",
             &format!("--email={}@example.com", "a".repeat(64))]);
        // the charset: dots, underscores, percents, pluses, hyphens
        ok(&["--nginx", "-d", "example.com", "--non-interactive", "--agree-tos",
             "--email=first_last%tag+tag-x@example.com"]);
    }

    /// Only the fixed flag set: any other flag, any other operand, and any
    /// 'hook'-carrying argument is refused — and mixed-shape garbage
    /// (request flags and renewal operands together) answers to no shape.
    #[test]
    fn foreign_flags_operands_and_garbage_are_refused() {
        // unknown flags and flag spellings
        for flag in ["--force", "--nginx=-x", "-n", "--email", "--domain", "-x"] {
            refused(&["--nginx", "-d", "example.com", "--non-interactive",
                      "--agree-tos", "--email=a@b.co", flag]);
        }
        // the domain flag is spelled `-d`, not `--domain` or `-D`
        refused(&["-D", "example.com", "--nginx", "--non-interactive",
                  "--agree-tos", "--email=a@b.co"]);
        // unknown operands
        refused(&["--nginx", "-d", "example.com", "--non-interactive",
                  "--agree-tos", "--email=a@b.co", "renew"]);
        refused(&["--nginx", "-d", "example.com", "--non-interactive",
                  "--agree-tos", "--email=a@b.co", "junk"]);
        // the hook blanket refusal wins before any shape analysis
        refused(&["--nginx", "-d", "hook.example.com", "--non-interactive",
                  "--agree-tos", "--email=a@b.co"]);
        refused(&["--nginx", "-d", "example.com", "--non-interactive",
                  "--agree-tos", "--email=monster-hook@example.com"]);
        // mixed-shape garbage: no shape answers for this
        refused(&["renew", "--nginx", "-d", "example.com", "--non-interactive",
                  "--agree-tos", "--email=a@b.co"]);
        refused(&["--cert-name", "example.com", "--nginx", "-d", "example.com",
                  "--non-interactive", "--agree-tos", "--email=a@b.co"]);
        // empty arguments and empty request
        refused(&[]);
        refused(&["--nginx", "-d", "", "--non-interactive", "--agree-tos",
                  "--email=a@b.co"]);
    }
}

#[cfg(test)]
mod dnf_history_validator_tests {
    use super::{
        dnf_history_transaction_id_valid, package_is_kernel_package,
        package_matches_running_kernel, pkg_maintenance_op_valid,
    };

    #[test]
    fn dnf_transaction_ids_are_positive_decimal_u32_values() {
        for valid in ["1", "42", "999999", "4294967295"] {
            dnf_history_transaction_id_valid(valid)
                .unwrap_or_else(|err| panic!("{valid:?} must be valid: {err}"));
        }
        for invalid in [
            "", "0", "00", "-1", "+1", " 42", "42 ", "12a", "1.5", "１", "0x10",
            "12345678901", "4294967296", "4_2",
        ] {
            assert!(
                dnf_history_transaction_id_valid(invalid).is_err(),
                "{invalid:?} must be refused"
            );
        }
    }

    #[test]
    fn maintenance_operations_are_exactly_the_three_supported_names() {
        for valid in ["clean", "autoremove", "makecache"] {
            pkg_maintenance_op_valid(valid)
                .unwrap_or_else(|err| panic!("{valid:?} must be valid: {err}"));
        }
        for invalid in [
            "", "Clean", "update", "clean ", " autoremove", "remove", "history", "make-cache",
        ] {
            assert!(
                pkg_maintenance_op_valid(invalid).is_err(),
                "{invalid:?} must be refused"
            );
        }
    }

    #[test]
    fn kernel_package_family_detection_is_prefix_based() {
        for package in [
            "kernel",
            "kernel-core-6.8.5-301.fc40.x86_64",
            "kernel-modules-extra-6.8.5",
            "linux-image-6.8.0-31-generic",
        ] {
            assert!(
                package_is_kernel_package(package),
                "{package:?} must be treated as a kernel package"
            );
        }
        for package in ["glibc-2.39", "kmod-31", "dracut-100", ""] {
            assert!(
                !package_is_kernel_package(package),
                "{package:?} must not be treated as a kernel package"
            );
        }
    }

    #[test]
    fn running_kernel_matching_is_version_specific() {
        let release = "6.8.5-301.fc40.x86_64";
        // resolved kernel packages that contain the running release
        for package in [
            "kernel-core-6.8.5-301.fc40.x86_64",
            "kernel-modules-6.8.5-301.fc40.x86_64",
            "kernel-devel-6.8.5-301.fc40.x86_64",
            "kernel-core-1:6.8.5-301.fc40.x86_64",
        ] {
            assert!(
                package_matches_running_kernel(package, release),
                "{package:?} must match the running kernel"
            );
        }
        // other versions, non-kernel packages and unusable inputs must not match
        for package in [
            "kernel-core-6.7.4-200.fc39.x86_64",
            "kernel-core-6.8.5-301.fc40.aarch64",
            "glibc-6.8.5-301.fc40.x86_64",
            "kernel",
            "",
        ] {
            assert!(
                !package_matches_running_kernel(package, release),
                "{package:?} must not match the running kernel"
            );
        }
        assert!(!package_matches_running_kernel(
            "kernel-core-6.8.5-301.fc40.x86_64",
            ""
        ));
        assert!(package_matches_running_kernel(
            "  kernel-core-6.8.5-301.fc40.x86_64  ",
            "  6.8.5-301.fc40.x86_64  "
        ));
    }
}

#[cfg(test)]
mod user_management_validator_tests {
    use super::{
        ensure_arguments_for_program, group_name_valid, is_protected_admin_group,
        is_protected_system_user, login_session_id_valid, user_account_name_valid,
        user_fullname_valid, user_password_valid,
    };

    fn check_lcp(args: &[&str]) -> Result<(), String> {
        let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        ensure_arguments_for_program("lcp-admin", &argv)
    }

    #[test]
    fn protected_admin_groups_cover_privilege_and_log_access() {
        for group in [
            "root", "wheel", "sudo", "admin", "adm", "polkitd", "systemd-journal",
            "docker", "libvirt", "SYSTEMD-JOURNAL",
        ] {
            assert!(is_protected_admin_group(group), "{group:?} must be protected");
        }
        for group in ["developers", "users", "docker-users", "wheelz"] {
            assert!(!is_protected_admin_group(group), "{group:?} must stay deletable");
        }
    }

    #[test]
    fn account_group_fullname_and_password_grammars() {
        for valid in ["alice", "a1", "_svc", "dev.user", "dev-user"] {
            user_account_name_valid(valid).unwrap_or_else(|e| panic!("{valid:?}: {e}"));
            group_name_valid(valid).unwrap_or_else(|e| panic!("{valid:?}: {e}"));
        }
        for invalid in ["", "Alice", "1alice", "-alice", "a b", "a/b", "a:b", "é"] {
            assert!(user_account_name_valid(invalid).is_err(), "{invalid:?}");
            assert!(group_name_valid(invalid).is_err(), "{invalid:?}");
        }
        assert!(user_account_name_valid(&"a".repeat(33)).is_err());

        for valid in ["Alice Example", "A. Sorensen (test)", "x"] {
            user_fullname_valid(valid).unwrap_or_else(|e| panic!("{valid:?}: {e}"));
        }
        for invalid in ["", "-dash", "line\nbreak", "tab\there", &"a".repeat(65)] {
            assert!(user_fullname_valid(invalid).is_err(), "{invalid:?}");
        }

        for valid in ["x", "correct horse battery staple", "cölon:allowed"] {
            user_password_valid(valid).unwrap_or_else(|e| panic!("{valid:?}: {e}"));
        }
        for invalid in ["", "a\nb", "a\rb", "a\0b", &"a".repeat(1025)] {
            assert!(user_password_valid(invalid).is_err(), "{invalid:?}");
        }
    }

    #[test]
    fn session_ids_and_protected_accounts() {
        for valid in ["1", "42", "4294967296"] {
            login_session_id_valid(valid).unwrap_or_else(|e| panic!("{valid:?}: {e}"));
        }
        for invalid in ["", "0", "-1", "0x1", "c1", "1 2", "１２"] {
            assert!(login_session_id_valid(invalid).is_err(), "{invalid:?}");
        }
        for protected in ["root", "sshd", "systemd-network", "SYSTEMD-RESOLVE", "polkitd"] {
            assert!(is_protected_system_user(protected), "{protected:?}");
        }
        for allowed in ["alice", "bob", "systemdadmin"] {
            assert!(!is_protected_system_user(allowed), "{allowed:?}");
        }
    }

    #[test]
    fn user_action_gate_validates_shapes_and_verbs() {
        for args in [
            vec!["user_add", "alice"],
            vec!["user_add", "alice", "Alice Example"],
            vec!["user_delete", "alice"],
            vec!["user_delete", "alice", "remove-home"],
            vec!["user_set_password", "alice"],
            vec!["user_toggle_sudo", "alice", "grant"],
            vec!["user_toggle_sudo", "alice", "revoke"],
            vec!["user_modify_group", "alice", "dev", "add"],
            vec!["user_modify_group", "alice", "dev", "remove"],
            vec!["group_manage", "add", "dev"],
            vec!["group_manage", "delete", "dev"],
            vec!["user_lock", "alice", "lock"],
            vec!["user_lock", "alice", "unlock"],
            vec!["session_kill", "42"],
        ] {
            check_lcp(&args).unwrap_or_else(|e| panic!("{args:?} must be valid: {e}"));
        }
        for args in [
            vec!["user_add"],
            vec!["user_add", "-bad"],
            vec!["user_add", "alice", "-bad"],
            vec!["user_delete", "alice", "force"],
            vec!["user_set_password"],
            vec!["user_toggle_sudo", "alice", "yes"],
            vec!["user_modify_group", "alice", "dev", "grant"],
            vec!["group_manage", "remove", "dev"],
            vec!["user_lock", "alice", "disable"],
            vec!["session_kill", "c1"],
            vec!["session_kill", "42", "extra"],
            vec!["user_set_password", "alice", "extra"],
        ] {
            assert!(check_lcp(&args).is_err(), "{args:?} must be refused");
        }
    }

    #[test]
    fn userdel_accepts_remove_but_still_refuses_the_short_form() {
        let helper = |args: &[&str]| {
            let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            ensure_arguments_for_program("userdel", &argv)
        };
        helper(&["--force", "--remove", "alice"]).expect("long remove option must be allowed");
        assert!(helper(&["-r", "alice"]).is_err(), "short -r stays refused");
        assert!(helper(&["--force", "root"]).is_ok(), "account policy is action-level");
    }
}

#[cfg(test)]
mod security_action_validator_tests {
    use super::{
        ctrl_alt_del_verb_valid, ensure_arguments_for_program, ensure_openable_path,
        security_apply_op_valid, security_kernel_param_valid, security_service_unit_valid,
        security_service_verb_valid, security_ssh_param_valid,
    };

    fn check_lcp(args: &[&str]) -> Result<(), String> {
        let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        ensure_arguments_for_program("lcp-admin", &argv)
    }

    #[test]
    fn security_actions_are_closed_allow_lists() {
        for unit in ["auditd", "usbguard", "chronyd", "systemd-timesyncd"] {
            security_service_unit_valid(unit).unwrap_or_else(|e| panic!("{unit:?}: {e}"));
        }
        for unit in ["sshd", "firewalld", "dbus", "auditd.service", ""] {
            assert!(security_service_unit_valid(unit).is_err(), "{unit:?}");
        }
        for verb in ["enable", "disable"] {
            security_service_verb_valid(verb).unwrap_or_else(|e| panic!("{verb:?}: {e}"));
        }
        for verb in ["restart", "start", "stop", "mask", ""] {
            assert!(security_service_verb_valid(verb).is_err(), "{verb:?}");
        }
        for verb in ["mask", "unmask"] {
            ctrl_alt_del_verb_valid(verb).unwrap_or_else(|e| panic!("{verb:?}: {e}"));
        }
        for verb in ["enable", "disable", "start", ""] {
            assert!(ctrl_alt_del_verb_valid(verb).is_err(), "{verb:?}");
        }
    }

    #[test]
    fn security_file_operations_are_closed_and_validated() {
        for (param, value) in [
            ("PermitRootLogin", "prohibit-password"),
            ("PermitRootLogin", "yes"),
            ("PasswordAuthentication", "no"),
            ("PasswordAuthentication", "yes"),
            ("MaxAuthTries", "4"),
            ("MaxAuthTries", "6"),
            ("LoginGraceTime", "60"),
            ("LoginGraceTime", "120"),
            ("X11Forwarding", "no"),
            ("X11Forwarding", "yes"),
        ] {
            security_ssh_param_valid(param, value)
                .unwrap_or_else(|e| panic!("{param}={value}: {e}"));
        }
        for (param, value) in [
            ("PermitRootLogin", "no"),
            ("PasswordAuthentication", "maybe"),
            ("MaxAuthTries", "9"),
            ("Banner", "none"),
            ("LoginGraceTime", "30"),
            ("X11Forwarding", "maybe"),
        ] {
            assert!(
                security_ssh_param_valid(param, value).is_err(),
                "{param}={value} must be refused"
            );
        }

        for key in [
            "kernel.randomize_va_space",
            "net.ipv4.tcp_syncookies",
            "net.ipv4.ip_forward",
            "kernel.kptr_restrict",
            "kernel.dmesg_restrict",
            "net.ipv4.conf.all.accept_redirects",
            "net.ipv4.conf.all.log_martians",
            "fs.suid_dumpable",
            "net.ipv4.conf.all.accept_source_route",
            "net.ipv4.icmp_ignore_bogus_error_responses",
            "net.ipv4.conf.all.rp_filter",
            "kernel.sysrq",
        ] {
            security_kernel_param_valid(key, "1").unwrap_or_else(|e| panic!("{key}: {e}"));
        }
        for (key, value) in [
            ("kernel.panic", "1"),
            ("net.ipv4.ip_forward", "yes"),
            ("fs.suid_dumpable", "yes"),
            ("vm.swappiness", "60"),
            ("kernel.dmesg_restrict", "1
"),
            ("kernel.dmesg_restrict", ""),
        ] {
            assert!(
                security_kernel_param_valid(key, value).is_err(),
                "{key}={value:?} must be refused"
            );
        }

        for op in [
            "password_policy", "tmp_sticky_on", "tmp_sticky_off", "passwd_perms",
            "shadow_perms", "pam_faillock_on", "pam_faillock_off", "umask_on",
            "umask_off", "ssh_idle_on", "ssh_idle_off", "blacklist_fs_on",
            "blacklist_fs_off", "legal_banner_on", "legal_banner_off",
        ] {
            security_apply_op_valid(op).unwrap_or_else(|e| panic!("{op}: {e}"));
        }
        for op in ["", "reboot", "password_policy_extra"] {
            assert!(security_apply_op_valid(op).is_err(), "{op:?}");
        }
    }

    #[test]
    fn only_existing_absolute_paths_reach_a_desktop_handler() {
        let existing = std::env::temp_dir();
        let existing = existing.to_string_lossy();
        ensure_openable_path(&existing).unwrap_or_else(|e| panic!("{existing}: {e}"));

        for path in [
            "",
            "   ",
            "smb://fileserver/share",
            "file:///etc/passwd",
            "relative/dir",
            "../etc",
            "/tmp/../etc/passwd",
            "/definitely/not/a/real/path-12345",
        ] {
            assert!(ensure_openable_path(path).is_err(), "{path:?} must be refused");
        }
    }

    #[test]
    fn security_file_action_gate_enforces_shapes() {
        check_lcp(&["security_apply", "password_policy"]).expect("valid apply");
        check_lcp(&["security_ssh_param", "MaxAuthTries", "4"]).expect("valid ssh pair");
        check_lcp(&["security_kernel_param", "kernel.kptr_restrict", "2"]).expect("valid sysctl");
        check_lcp(&["security_lock_account"]).expect("lock all");
        check_lcp(&["security_lock_account", "alice"]).expect("lock one");
        for args in [
            vec!["security_apply", "reboot"],
            vec!["security_apply"],
            vec!["security_ssh_param", "MaxAuthTries", "9"],
            vec!["security_kernel_param", "kernel.panic", "1"],
            vec!["security_lock_account", "Alice"],
            vec!["security_lock_account", "alice", "extra"],
        ] {
            assert!(check_lcp(&args).is_err(), "{args:?} must be refused");
        }
    }

    #[test]
    fn security_action_gate_enforces_shapes() {
        check_lcp(&["security_service_toggle", "auditd", "enable"]).expect("valid auditd action");
        check_lcp(&["security_service_toggle", "chronyd", "disable"]).expect("valid chronyd action");
        check_lcp(&["security_ctrl_alt_del", "mask"]).expect("valid mask action");
        for args in [
            vec!["security_service_toggle", "auditd"],
            vec!["security_service_toggle", "sshd", "enable"],
            vec!["security_service_toggle", "auditd", "restart"],
            vec!["security_service_toggle", "auditd", "enable", "extra"],
            vec!["security_ctrl_alt_del", "start"],
            vec!["security_ctrl_alt_del", "mask", "extra"],
        ] {
            assert!(check_lcp(&args).is_err(), "{args:?} must be refused");
        }
    }
}

#[cfg(test)]
mod service_manager_validator_tests {
    use super::{
        ensure_arguments_for_program, service_unit_name_valid, unit_action_valid,
    };

    fn check_lcp(args: &[&str]) -> Result<(), String> {
        let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        ensure_arguments_for_program("lcp-admin", &argv)
    }

    #[test]
    fn unit_names_and_protected_action_policy() {
        for unit in ["nginx.service", "cron-daily.timer", "dev-sda.device", "user@1000.service"] {
            service_unit_name_valid(unit).unwrap_or_else(|e| panic!("{unit}: {e}"));
        }
        for unit in ["", "nginx", "-bad.service", "/etc/passwd", "bad;name.service", "a/b.service"] {
            assert!(service_unit_name_valid(unit).is_err(), "{unit:?}");
        }

        for (verb, unit) in [
            ("stop", "systemd-logind.service"),
            ("disable", "dbus-broker.service"),
            ("mask", "systemd-journald.service"),
            ("stop", "firewalld.service"),
            ("disable", "sshd.service"),
            ("mask", "NetworkManager.service"),
        ] {
            assert!(unit_action_valid(verb, unit).is_err(), "{verb} {unit} must be blocked");
        }
        for (verb, unit) in [
            ("restart", "sshd.service"),
            ("start", "firewalld.service"),
            ("unmask", "systemd-logind.service"),
            ("stop", "nginx.service"),
            ("disable", "httpd.service"),
            ("mask", "cups.service"),
        ] {
            unit_action_valid(verb, unit)
                .unwrap_or_else(|e| panic!("{verb} {unit}: {e}"));
        }
        assert!(unit_action_valid("explode", "nginx.service").is_err());
    }

    #[test]
    fn unit_action_gate_enforces_shapes() {
        check_lcp(&["audit_setup"]).expect("valid audit setup");
        assert!(check_lcp(&["audit_setup", "extra"]).is_err());
        check_lcp(&["unit_action", "restart", "nginx.service"]).expect("valid action");
        check_lcp(&["unit_action", "mask", "cups.service"]).expect("valid mask");
        check_lcp(&["unit_dropin_write", "nginx.service"]).expect("valid dropin");
        check_lcp(&["unit_create", "my-app.service"]).expect("valid create");
        check_lcp(&["unit_daemon_reload"]).expect("valid recovery");
        for args in [
            vec!["unit_action", "restart"],
            vec!["unit_action", "explode", "nginx.service"],
            vec!["unit_action", "stop", "sshd.service"],
            vec!["unit_action", "restart", "nginx"],
            vec!["unit_dropin_write"],
            vec!["unit_dropin_write", "-bad.service"],
            vec!["unit_create", "-bad.service"],
            vec!["unit_daemon_reload", "extra"],
        ] {
            assert!(check_lcp(&args).is_err(), "{args:?} must be refused");
        }
    }
}

#[cfg(test)]
mod copr_validator_tests {
    use super::{copr_repo_valid, copr_verb_valid, ensure_arguments_for_program};

    fn check_lcp(args: &[&str]) -> Result<(), String> {
        let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        ensure_arguments_for_program("lcp-admin", &argv)
    }

    #[test]
    fn copr_repo_grammar_is_closed() {
        for repo in [
            "owner/project",
            "ppa:owner/project",
            "owner/project-1.2+x",
            "a_b/c.d",
        ] {
            copr_repo_valid(repo).unwrap_or_else(|e| panic!("{repo:?} must be valid: {e}"));
        }
        for repo in [
            "",
            "owner",
            "owner/",
            "/project",
            "owner/project/extra",
            "-owner/project",
            "owner/-project",
            "owner/.",
            "owner/..",
            "../etc/passwd",
            "own er/project",
            "owner/project:tag",
            "PPA:owner/project",
            "ppa:",
            "owner/pro\nject",
        ] {
            assert!(copr_repo_valid(repo).is_err(), "{repo:?} must be refused");
        }
        let overlong = format!("{}/{}", "a".repeat(120), "b".repeat(120));
        assert!(copr_repo_valid(&overlong).is_err(), "overlong repo must be refused");
    }

    #[test]
    fn copr_verbs_are_enable_or_disable_only() {
        for verb in ["enable", "disable"] {
            copr_verb_valid(verb).unwrap_or_else(|e| panic!("{verb}: {e}"));
        }
        for verb in ["", "install", "ENABLE", "enable ", "--enable"] {
            assert!(copr_verb_valid(verb).is_err(), "{verb:?} must be refused");
        }
    }

    #[test]
    fn nmcli_interface_state_gate_enforces_shape() {
        check_lcp(&["nmcli_interface_state", "eth0", "up"]).expect("valid up");
        check_lcp(&["nmcli_interface_state", "wlan0", "down"]).expect("valid down");
        for args in [
            vec!["nmcli_interface_state"],
            vec!["nmcli_interface_state", "eth0"],
            vec!["nmcli_interface_state", "eth0", "toggle"],
            vec!["nmcli_interface_state", "lo", "down"],
            vec!["nmcli_interface_state", "eth0", "up", "extra"],
        ] {
            assert!(check_lcp(&args).is_err(), "{args:?} must be refused");
        }
    }

    #[test]
    fn copr_action_gate_enforces_exact_shape() {
        check_lcp(&["copr_manage", "enable", "owner/project"]).expect("valid enable");
        check_lcp(&["copr_manage", "disable", "ppa:owner/project"]).expect("valid disable");
        for args in [
            vec!["copr_manage"],
            vec!["copr_manage", "enable"],
            vec!["copr_manage", "enable", "owner/project", "extra"],
            vec!["copr_manage", "install", "owner/project"],
            vec!["copr_manage", "enable", "owner"],
            vec!["copr_manage", "enable", "-owner/project"],
        ] {
            assert!(check_lcp(&args).is_err(), "{args:?} must be refused");
        }
    }
}


#[cfg(test)]
mod polkit_policy_tests {
    use super::{verify_polkit_policy_file, verify_polkit_policy_text};

    const SHIPPED: &str = include_str!("../../polkit/com.controlpanel.pkexec.policy");

    #[test]
    fn the_shipped_policy_passes_verification() {
        verify_polkit_policy_text(SHIPPED).expect("the shipped policy must be valid");
    }

    #[test]
    fn missing_stale_or_weakened_policies_are_refused() {
        let stale_id = SHIPPED.replace(
            "com.controlpanel.helper.packaged",
            "com.controlpanel.helper.other",
        );
        assert!(verify_polkit_policy_text(&stale_id).is_err());

        let generic_program = SHIPPED.replace("/usr/bin/lcp-admin", "/usr/bin/bash");
        assert!(verify_polkit_policy_text(&generic_program).is_err());

        let cached = SHIPPED.replace(
            "<allow_active>auth_admin</allow_active>",
            "<allow_active>auth_admin_keep</allow_active>",
        );
        assert!(verify_polkit_policy_text(&cached).is_err());

        let open = SHIPPED.replace(
            "<allow_any>auth_admin</allow_any>",
            "<allow_any>yes</allow_any>",
        );
        assert!(verify_polkit_policy_text(&open).is_err());

        let malformed = SHIPPED.replace("org.freedesktop.policykit.exec.path\">", "unterminated=\"");
        assert!(verify_polkit_policy_text(&malformed).is_err());

        let truncated = SHIPPED.replace("</annotate>", "");
        assert!(verify_polkit_policy_text(&truncated).is_err());

        let duplicate_action = format!("{SHIPPED}{SHIPPED}");
        assert!(verify_polkit_policy_text(&duplicate_action).is_err());

        let extra_action = SHIPPED.replace(
            "</policyconfig>",
            "<action id=\"com.example.other\"><defaults><allow_any>auth_admin</allow_any><allow_inactive>auth_admin</allow_inactive><allow_active>auth_admin</allow_active></defaults></action></policyconfig>",
        );
        assert!(verify_polkit_policy_text(&extra_action).is_err());
    }

    #[test]
    fn the_packaged_rule_file_matches_the_helper_text() {
        let packaged = include_str!("../../polkit/50-linux-control-panel.rules");
        assert_eq!(packaged, super::POLKIT_RULE_TEXT);
    }

    #[test]
    fn the_installed_rule_must_match_the_shipped_text() {
        use super::{verify_polkit_rule_text, POLKIT_RULE_TEXT};
        verify_polkit_rule_text(POLKIT_RULE_TEXT).expect("the shipped rule text must be valid");
        let weakened = POLKIT_RULE_TEXT.replace("subject.isInGroup(\"wheel\")", "true");
        assert!(verify_polkit_rule_text(&weakened).is_err());
    }

    #[test]
    fn duplicate_policy_files_are_refused() {
        use super::verify_polkit_policy_directory;

        let directory = std::env::temp_dir().join(format!(
            "lcp-polkit-actions-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("com.controlpanel.pkexec.policy"), SHIPPED).unwrap();
        verify_polkit_policy_directory(&directory).expect("a single canonical policy is valid");

        std::fs::write(directory.join("unrelated.policy"), "<policyconfig></policyconfig>").unwrap();
        verify_polkit_policy_directory(&directory)
            .expect("an unrelated policy file must not be treated as a duplicate");

        std::fs::write(
            directory.join("duplicate.policy"),
            SHIPPED.replace("com.controlpanel.helper.packaged", "com.controlpanel.helper.shadow"),
        )
        .unwrap();
        assert!(
            verify_polkit_policy_directory(&directory).is_err(),
            "a second file defining a control-panel helper action must be refused"
        );

        std::fs::write(
            directory.join("duplicate.policy"),
            "<policyconfig><annotate key=\"org.freedesktop.policykit.exec.path\">/usr/bin/lcp-admin</annotate></policyconfig>",
        )
        .unwrap();
        assert!(
            verify_polkit_policy_directory(&directory).is_err(),
            "a second file annotating a helper path must be refused"
        );

        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn override_action_directories_are_scanned_and_fail_closed() {
        use super::verify_polkit_policy_layout;

        let root = std::env::temp_dir().join(format!(
            "lcp-polkit-layout-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let canonical = root.join("usr-share");
        let etc = root.join("etc");
        let run = root.join("run");
        let local = root.join("local");
        std::fs::create_dir_all(&canonical).unwrap();
        std::fs::write(
            canonical.join("com.controlpanel.pkexec.policy"),
            SHIPPED,
        )
        .unwrap();

        // Optional override directories may be absent.
        verify_polkit_policy_layout(&canonical, &[&etc, &run, &local])
            .expect("missing optional action directories are valid");

        std::fs::create_dir_all(&etc).unwrap();
        std::fs::write(etc.join("unrelated.policy"), "<policyconfig></policyconfig>").unwrap();
        verify_polkit_policy_layout(&canonical, &[&etc, &run, &local])
            .expect("an unrelated override policy must not be treated as a conflict");

        // /etc takes precedence: a helper id there must be refused.
        std::fs::write(
            etc.join("shadow.policy"),
            SHIPPED.replace("com.controlpanel.helper.packaged", "com.controlpanel.helper.shadow"),
        )
        .unwrap();
        assert!(
            verify_polkit_policy_layout(&canonical, &[&etc, &run, &local]).is_err(),
            "a conflicting action id in /etc must be refused"
        );
        std::fs::remove_file(etc.join("shadow.policy")).unwrap();

        // /run: even the same filename with unrelated content is a shadow.
        std::fs::create_dir_all(&run).unwrap();
        std::fs::write(
            run.join("com.controlpanel.pkexec.policy"),
            "<policyconfig></policyconfig>",
        )
        .unwrap();
        assert!(
            verify_polkit_policy_layout(&canonical, &[&etc, &run, &local]).is_err(),
            "a same-named policy in /run must be refused even if its content differs"
        );
        std::fs::remove_file(run.join("com.controlpanel.pkexec.policy")).unwrap();

        // /usr/local/share: a helper path annotation is a conflict.
        std::fs::create_dir_all(&local).unwrap();
        std::fs::write(
            local.join("annotate.policy"),
            "<policyconfig><annotate key=\"org.freedesktop.policykit.exec.path\">/usr/bin/lcp-admin</annotate></policyconfig>",
        )
        .unwrap();
        assert!(
            verify_polkit_policy_layout(&canonical, &[&etc, &run, &local]).is_err(),
            "a helper path annotation in /usr/local/share must be refused"
        );

        // An override path that exists but is not a directory must fail closed.
        let not_a_directory = root.join("not-a-directory");
        std::fs::write(&not_a_directory, b"not a directory").unwrap();
        assert!(
            verify_polkit_policy_layout(&canonical, &[&not_a_directory]).is_err(),
            "an unreadable/non-directory override path must fail closed"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_missing_installed_policy_file_is_an_error() {
        let error = verify_polkit_policy_file(
            "/nonexistent-lcp-polkit-policy-for-test.policy",
        )
        .expect_err("a missing policy must be refused");
        assert!(error.contains("could not be read"), "{error}");
    }
}

#[cfg(test)]
mod system_info_validator_tests {
    use super::{
        ensure_arguments_for_program as check, process_renice_valid, smart_device_valid,
    };

    fn check_lcp(args: &[&str]) -> Result<(), String> {
        let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        check("lcp-admin", &argv)
    }

    #[test]
    fn process_renice_only_accepts_negative_priority_and_unprotected_pids() {
        process_renice_valid(4242, -1).expect("negative priority");
        process_renice_valid(4242, -20).expect("minimum priority");
        assert!(process_renice_valid(4242, 0).is_err());
        assert!(process_renice_valid(4242, 5).is_err());
        assert!(process_renice_valid(4242, -21).is_err());
        assert!(process_renice_valid(1, -5).is_err());
        assert!(process_renice_valid(100, -5).is_err());
        assert!(process_renice_valid(101, -5).is_ok());

        check_lcp(&["process_renice", "4242", "-5"]).expect("valid gate shape");
        assert!(check_lcp(&["process_renice", "50", "-5"]).is_err());
        assert!(check_lcp(&["process_renice", "4242", "5"]).is_err());
        assert!(check_lcp(&["process_renice", "4242"]).is_err());
        assert!(check_lcp(&["process_renice", "x", "-5"]).is_err());
    }

    #[test]
    fn smart_device_only_accepts_a_direct_non_symlink_device_path() {
        assert!(smart_device_valid("/etc/passwd").is_err());
        assert!(smart_device_valid("/dev/../etc/passwd").is_err());
        assert!(smart_device_valid("/dev/disk/by-id/foo").is_err());

        #[cfg(not(feature = "test-fixture"))]
        {
            // /dev/null exists but is a character device, not a block device.
            assert!(smart_device_valid("/dev/null").is_err());
        }

        #[cfg(feature = "test-fixture")]
        {
            let _guard = super::lock_fixture_tests();
            let dev_dir = std::path::Path::new("/tmp/lcp-admin-test-fixture/dev");
            std::fs::create_dir_all(dev_dir).unwrap();
            let device = dev_dir.join("validator-sda");
            std::fs::write(&device, b"fixture device").unwrap();
            let device_str = device.to_str().unwrap().to_string();
            smart_device_valid(&device_str).expect("fixture regular file is allowed");
            check_lcp(&["smart_health", &device_str]).expect("valid health gate shape");

            let link = dev_dir.join("validator-link");
            let _ = std::fs::remove_file(&link);
            std::os::unix::fs::symlink(&device, &link).unwrap();
            assert!(smart_device_valid(link.to_str().unwrap()).is_err());
            assert!(check_lcp(&["smart_health", link.to_str().unwrap()]).is_err());

            let _ = std::fs::remove_file(&link);
            let _ = std::fs::remove_file(&device);
        }
    }
}

#[cfg(test)]
mod environment_content_tests {
    use super::*;

    #[test]
    fn accepts_the_documents_the_panel_writes() {
        for content in [
            "",
            "# header\n\nPATH=\"/usr/local/bin:/usr/bin\"\n",
            "EDITOR=vim\nJAVA_HOME=\"/usr/lib/jvm/java-21\"\n",
            "export LEGACY=1\n",
            "not an assignment\n",
        ] {
            assert!(validate_environment_content(content).is_ok(), "{content:?}");
        }
    }

    #[test]
    fn refuses_control_characters_and_oversized_lines() {
        assert!(validate_environment_content("FOO=a\0b\n").is_err());
        assert!(validate_environment_content("FOO=a\rb\n").is_err());
        assert!(validate_environment_content(&format!("FOO={}\n", "x".repeat(9000))).is_err());
        assert!(validate_environment_content(&"#\n".repeat(ENVIRONMENT_CONTENT_MAX / 2 + 1)).is_err());
    }
}

#[cfg(test)]
mod hosts_content_tests {
    use super::*;

    #[test]
    fn accepts_the_documents_the_hosts_editor_writes() {
        let content = "# Local hosts\n\n127.0.0.1\tlocalhost localhost.localdomain\n::1\tlocalhost\n";
        assert!(validate_hosts_content(content).is_ok());
    }

    #[test]
    fn refuses_control_characters_and_oversized_documents() {
        assert!(validate_hosts_content("127.0.0.1\tlocalhost\0evil\n").is_err());
        assert!(validate_hosts_content("127.0.0.1\tlocalhost\r\n").is_err());
        assert!(validate_hosts_content(&"#\n".repeat(HOSTS_CONTENT_MAX / 2 + 1)).is_err());
    }
}
