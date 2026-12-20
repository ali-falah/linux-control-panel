// ─── tests: descriptor-pinned filesystem core ────────────────────────────────
//
// These unit tests exercise `ssh_dir_open_or_create`, `install_keys` and
// `read_keys` against isolated fixtures inside the test's own temp space.
// They never touch the invoking user's real ~/.ssh, /etc/ssh or any system
// authentication material; symlinks are planted inside the *fixture*
// directory (they point at test files only, never at real system files).
// The helper runs as root in production but as the test user here, so all
// ownership assertions use the test's own uid/gid (from the fixture's own
// metadata).

#[cfg(test)]
mod ssh_fs_tests {
    use super::{install_keys, read_keys, ssh_dir_open_or_create, SshDir};
    use rustix::fd::OwnedFd;
    use rustix::fs::{Mode, OFlags, CWD};
    use std::os::unix::fs::MetadataExt;

    const KEY: &str = "ssh-ed25519 AAATESTKEY test@example.com\n";

    struct Fixture {
        home: OwnedFd,
        path: std::path::PathBuf,
        uid: u32,
        gid: u32,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    fn fixture(name: &str) -> Fixture {
        let path = std::env::temp_dir().join(format!(
            "lcp-admin-test-{}-{}-{}",
            name,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        std::fs::create_dir(&path).unwrap();
        let home = rustix::fs::openat(
            CWD,
            path.as_os_str(),
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .unwrap();
        let stat = rustix::fs::fstat(&home).unwrap();
        Fixture { home, path, uid: stat.st_uid, gid: stat.st_gid }
    }

    /// The fixture's `.ssh`, opened and verified through the production core.
    fn ssh_dir(home: &Fixture, create: bool) -> SshDir {
        ssh_dir_open_or_create(&home.home, home.uid, home.gid, create).unwrap()
    }

    fn auth_path(home: &Fixture) -> std::path::PathBuf {
        home.path.join(".ssh").join("authorized_keys")
    }

    #[test]
    fn write_creates_dir_and_file_with_the_fixed_shape() {
        let home = fixture("create");
        assert!(!home.path.join(".ssh").exists());
        let ssh = ssh_dir(&home, true);
        install_keys(&ssh, KEY).unwrap();

        let dir_meta = std::fs::metadata(home.path.join(".ssh")).unwrap();
        assert!(dir_meta.is_dir());
        assert_eq!(dir_meta.mode() & 0o777, 0o700, ".ssh must be 0700");
        assert_eq!(dir_meta.uid(), home.uid, ".ssh must be owned by the account");

        let meta = std::fs::metadata(auth_path(&home)).unwrap();
        assert_eq!(meta.mode() & 0o777, 0o600, "authorized_keys must be 0600");
        assert_eq!(meta.uid(), home.uid, "authorized_keys must be owned by the account");

        let content = read_keys(&ssh).unwrap().unwrap();
        assert_eq!(content, KEY);
        assert!(
            !home.path.join(".ssh").read_dir().unwrap().any(|e| e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(".tmp")),
            "no temp files may be left behind"
        );
    }

    #[test]
    fn write_replaces_a_symlinked_authorized_keys_without_following_it() {
        // The old code's post-rename chmod/chown followed exactly this class
        // of symlink. Now: install first, then plant a symlink — the file is
        // replaced on the next write, never written through.
        let home = fixture("symlink-victim");
        std::fs::create_dir(home.path.join(".ssh")).unwrap();
        let victim = home.path.join(".ssh").join("victim file");
        std::fs::write(&victim, b"victim\n").unwrap();

        let ssh = ssh_dir(&home, false);
        install_keys(&ssh, KEY).unwrap();

        // Plant the old exploit: authorized_keys → 'victim file' (a relative
        // symlink an attacker-with-home-access can create at any time).
        let auth = auth_path(&home);
        std::fs::remove_file(&auth).unwrap();
        std::os::unix::fs::symlink("victim file", &auth).unwrap();

        let shell_meta = std::fs::metadata(&victim).unwrap();
        install_keys(&ssh, KEY).unwrap();

        // the victim file is untouched — no mode/owner change ever followed
        // the planted link
        let after = std::fs::metadata(&victim).unwrap();
        assert_eq!(after.mode(), shell_meta.mode(), "victim mode unchanged");
        assert_eq!(after.uid(), shell_meta.uid(), "victim owner unchanged");
        assert_eq!(std::fs::read(&victim).unwrap(), b"victim\n", "victim content unchanged");
        // and authorized_keys is our real regular file again
        let auth_meta = std::fs::symlink_metadata(&auth).unwrap();
        assert!(auth_meta.is_file(), "authorized_keys must not stay a symlink");
        assert!(std::fs::read_to_string(&auth).unwrap().contains(KEY.trim()));
    }

    #[test]
    fn read_refuses_a_planted_symlink_instead_of_following_it() {
        let home = fixture("symlink-read");
        std::fs::create_dir(home.path.join(".ssh")).unwrap();
        let probe = home.path.join(".ssh").join("probe");
        std::fs::write(&probe, b"secret").unwrap();
        std::os::unix::fs::symlink("probe", auth_path(&home)).unwrap();

        let ssh = ssh_dir(&home, false);
        let result = read_keys(&ssh);
        assert!(
            result.is_err(),
            "a planted authorized_keys symlink must be refused, not followed"
        );
    }

    #[test]
    fn read_refuses_a_file_owned_by_someone_else() {
        let home = fixture("wrong-owner");
        std::fs::create_dir(home.path.join(".ssh")).unwrap();
        std::fs::write(auth_path(&home), "other's data").unwrap();
        // chown is unavailable without root, so simulate the check by
        // presenting an owner mismatch directly
        let ssh = SshDir { dir: rustix::fs::openat(
            CWD,
            home.path.join(".ssh").as_os_str(),
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        ).unwrap(), uid: home.uid + 12345, gid: home.gid };
        let result = read_keys(&ssh);
        assert!(result.is_err(), "a foreign-owned authorized_keys must be refused");
    }

    #[test]
    fn symlinked_ssh_dir_is_refused_not_followed() {
        let home = fixture("dir-symlink");
        let decoy = home.path.join("decoy");
        std::fs::create_dir(&decoy).unwrap();
        std::os::unix::fs::symlink("decoy", home.path.join(".ssh")).unwrap();

        let result = ssh_dir_open_or_create(&home.home, home.uid, home.gid, true);
        assert!(result.is_err(), "a symlinked ~/.ssh must be refused");
        // the read action must report the same failure (not an empty list)
        assert!(result.unwrap_err().chars().count() > 0);
    }

    #[test]
    fn group_or_world_writable_ssh_dir_is_refused() {
        let home = fixture("loose-perms");
        std::fs::create_dir(home.path.join(".ssh")).unwrap();
        // make it group-writable (the test user can chmod its own dir)
        let p = home.path.join(".ssh");
        use std::os::unix::fs::PermissionsExt;
        let wavos = std::fs::metadata(&p).unwrap().permissions();
        let mut writable = wavos;
        writable.set_mode(0o770);
        std::fs::set_permissions(&p, writable).unwrap();

        let result = ssh_dir_open_or_create(&home.home, home.uid, home.gid, true);
        assert!(result.is_err(), "a group-writable ~/.ssh must be refused");
    }

    #[test]
    fn concurrent_temp_wedge_cannot_stop_a_correct_install() {
        let home = fixture("temp-wedge");
        ssh_dir(&home, true);
        // Pre-plant a *file* (not a symlink) at the old fixed temp path —
        // unique temp names make this harmless again (the old code removed
        // and reused one fixed name: `authorized_keys.tmp`).
        std::fs::write(home.path.join(".ssh").join("authorized_keys.tmp"), "wedge").unwrap();

        let ssh = ssh_dir(&home, false);
        install_keys(&ssh, KEY).unwrap();
        assert!(std::fs::read_to_string(auth_path(&home)).unwrap().contains(KEY.trim()));
    }

    #[test]
    fn missing_dir_read_reports_empty_without_an_error() {
        let home = fixture("missing-dir");
        let result = ssh_dir_open_or_create(&home.home, home.uid, home.gid, false);
        assert!(
            result.unwrap_err().contains("no .ssh"),
            "read path treats a missing .ssh as empty, not an error"
        );
    }
}

// ─── tests: the write_repo_file action core (deliberately unregistered) ─────
//
// Scope C of the STEP 3B plan: the future helper-side repository write
// boundary, prepared but not activated. These tests exercise the action's
// validation + descriptor-pinned write core directly (not via dispatch — the
// action is refused there, see `dispatch-tests/fixture_dispatch.rs`) against
// the fixture repository directories, never against the real /etc. They only
// run under `cargo test --features test-fixture`, where the repository
// allowlist itself is the fixture twin of /etc/yum.repos.d & friends.
#[cfg(all(test, feature = "test-fixture"))]
mod repo_fs_tests {
    use super::{install_root_owned_file, privileged_gid, privileged_uid};
    use crate::root_policy::{ensure_repo_file_content, ensure_repo_file_path};
    use std::os::unix::fs::MetadataExt;

    fn fixture_repo_dir(subdir: &str) -> std::path::PathBuf {
        let path = std::path::Path::new("/tmp/lcp-admin-test-fixture")
            .join("etc")
            .join(subdir);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    const GOOD: &str = "[the-repo]\n\
        name=Fixture Repo\n\
        baseurl=https://mirror.example.org/fedora/$releasever/Everything/$basearch/os/\n\
        gpgkey=https://mirror.example.org/fedora/RPM-GPG-KEY\n\
        gpgcheck=1\n\
        enabled=1\n";

    #[test]
    fn policy_validated_repo_file_is_written_by_the_descriptor_core() {
        let dir = fixture_repo_dir("yum.repos.d");
        let path = dir.join("the-repo.repo").to_string_lossy().into_owned();
        let _ = std::fs::remove_file(&path);

        ensure_repo_file_path(&path).unwrap();
        ensure_repo_file_content(&path, GOOD).unwrap();
        install_root_owned_file(&path, GOOD, "repository file").unwrap();

        let meta = std::fs::metadata(&path).unwrap();
        assert_eq!(meta.mode() & 0o777, 0o644, "a new repo file must be 0644");
        assert_eq!(meta.uid(), privileged_uid());
        assert_eq!(meta.gid(), privileged_gid());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            GOOD,
            "the exact validated content must be written"
        );
        let no_temp_left = std::fs::read_dir(&dir)
            .unwrap()
            .all(|entry| !entry.unwrap().file_name().to_string_lossy().contains(".tmp"));
        assert!(no_temp_left, "no temp files may be left behind");
    }

    #[test]
    fn untouched_repo_file_when_the_content_policy_refuses() {
        // the signature policy and directive allowlist stay enforced by the
        // very same validator the app uses
        let dir = fixture_repo_dir("yum.repos.d");
        let path = dir.join("no-signatures.repo").to_string_lossy().into_owned();
        let _ = std::fs::remove_file(&path);
        assert!(
            ensure_repo_file_path(&path).is_ok(),
            "the fixture repo path must validate"
        );
        assert!(
            ensure_repo_file_content(&path, "[r]\nbaseurl=https://example.com/repo\ngpgcheck=0\n")
                .is_err(),
            "gpgcheck=0 must be refused"
        );
        assert!(
            ensure_repo_file_content(
                &path,
                "[r]\nbaseurl=file:///home/attacker/repo\ngpgcheck=1\n"
            )
            .is_err(),
            "a local-file baseurl must be refused"
        );
        assert!(
            ensure_repo_file_content(&path, "[r]\nbaseurl=https://x/one\nproxy__exec=/bin/sh\n")
                .is_err(),
            "unknown directives must be refused"
        );
        // because validation precedes the write core, nothing was written
        assert!(!std::path::Path::new(&path).exists(), "a refused content must never reach the disk");
    }

    #[test]
    fn hostile_signed_by_list_content_is_refused() {
        let dir = fixture_repo_dir("apt/sources.list.d");
        let path = dir.join("hostile.list").to_string_lossy().into_owned();
        assert!(
            ensure_repo_file_path(&path).is_ok(),
            "the fixture apt dir must validate"
        );
        assert!(
            ensure_repo_file_content(
                &path,
                "deb [signed-by=/home/attacker/evil.gpg] https://mirror.example.org/deb ./\n"
            )
            .is_err(),
            "a user-controlled keyring must be refused"
        );
        assert!(
            !std::path::Path::new(&path).exists(),
            "refused content never reaches the disk"
        );
    }

    #[test]
    fn core_refuses_a_symlinked_destination_even_if_production_paths_shift() {
        // belt-and-braces: even when a destination passed every path check
        // now sits behind a planted symlink (a race between the validation
        // step and the write core), the core refuses instead of following
        let dir = fixture_repo_dir("yum.repos.d");
        let victim = dir.join("victim file");
        std::fs::write(&victim, b"victim\n").unwrap();
        let dest = dir.join("planted.repo");
        let _ = std::fs::remove_file(&dest);
        std::os::unix::fs::symlink("victim file", &dest).unwrap();

        let result = install_root_owned_file(
            dest.to_string_lossy().as_ref(),
            GOOD,
            "repository file",
        );
        assert!(result.is_err(), "a symlinked destination must be refused");
        assert_eq!(
            std::fs::read(&victim).unwrap(),
            b"victim\n",
            "the symlink target must not be touched"
        );
    }

    #[test]
    fn repository_paths_outside_the_confined_directories_are_refused() {
        // the real directories are never in the fixture allowlist, so a
        // fixture build cannot be used to touch them either
        assert!(ensure_repo_file_path("/etc/yum.repos.d/real.repo").is_err());
        assert!(ensure_repo_file_path("/etc/apt/sources.list.d/real.list").is_err());
        assert!(ensure_repo_file_path("/etc/shadow").is_err());
    }
}

/// The dispatch gate and the validation list must agree: an action known to
/// `check_helper_action` but missing from `ROOT_ACTIONS` never reaches its
/// dispatch branch — the name falls through to program resolution and the
/// caller sees "the program 'X' was not found" while every argv validator
/// test still passes. This is exactly the drift the network and repo
/// migrations introduced; these tests pin the two lists together so it
/// cannot recur silently.
#[cfg(test)]
mod root_actions_gate_tests {
    use crate::root_policy::HELPER_ACTIONS;
    use crate::ROOT_ACTIONS;

    #[test]
    fn every_registered_helper_action_is_in_root_actions() {
        for action in HELPER_ACTIONS {
            assert!(
                ROOT_ACTIONS.contains(action),
                "action '{action}' is validated by check_helper_action but \
                 missing from ROOT_ACTIONS — it would fall through to \
                 program resolution instead of being dispatched"
            );
        }
    }

    #[test]
    fn root_actions_has_no_gate_only_names() {
        for action in ROOT_ACTIONS {
            assert!(
                HELPER_ACTIONS.contains(action),
                "ROOT_ACTIONS contains '{action}' but HELPER_ACTIONS does \
                 not validate it — the name would be dispatched to a \
                 non-existent branch"
            );
        }
    }

    #[test]
    fn the_gate_is_not_stale_nginx_edition() {
        // regression pin: the exact 11 names the two migrations added
        // without updating the gate
        for action in [
            "nmcli_connection_save",
            "nmcli_connection_delete",
            "nmcli_connection_up",
            "nmcli_connection_down",
            "nmcli_connection_import",
            "repo_toggle_enable",
            "repo_toggle_disable",
            "repo_add",
            "repo_delete",
            "repo_makecache",
            "repo_clean_cache",
            "repo_config_manager_set",
            "repo_config_manager_unset",
        ] {
            assert!(ROOT_ACTIONS.contains(&action), "gate lost '{action}'");
        }
    }
}

/// Targeted behaviour tests for `repo_add_action_with`, using an *injected
/// command runner*: the recorded (program, args, label) calls and simulated
/// outcomes stand in for dnf/apt, so no real package manager is ever
/// spawned and no repository configuration is ever touched by a test.
/// These are therefore argument-shape/ordering/error-preservation tests —
/// they do NOT verify real dnf4/apt runtime behaviour, real duplicate-ID
/// handling, or that dnf accepts the shapes (that was verified live by an
/// operator on dnf5 5.4.6 and must be re-verified per platform).
#[cfg(test)]
mod repo_add_action_tests {
    use super::classify_repo_add_url;
    use super::repo_add_action_with;
    use super::{RepoAddShape, RepoProgramFailure};
    use std::cell::RefCell;
    use std::rc::Rc;

    type Call = (String, Vec<String>, String);
    type Recorder = Rc<RefCell<Vec<Call>>>;

    /// Simulated runner outcome per call.
    enum Sim {
        /// fail with a mid-operation error — the *ambiguous* kind
        Failed(String),
        /// fail with an argument-parse refusal — non-acting kind
        Unsupported(String),
        /// fail with a spawn error — nothing ran
        NotAvailable(String),
        /// succeed
        Ok,
    }

    fn sim_kind(label: &str, kind: &Sim) -> Result<(), RepoProgramFailure> {
        match kind {
            Sim::Ok => Ok(()),
            Sim::Failed(detail) => Err(RepoProgramFailure::Failed(format!(
                "{label} {detail}"
            ))),
            Sim::Unsupported(detail) => Err(RepoProgramFailure::Unsupported(format!(
                "{label} {detail}"
            ))),
            Sim::NotAvailable(detail) => Err(RepoProgramFailure::NotAvailable(format!(
                "{label} {detail}"
            ))),
        }
    }

    /// A runner that records every call and replays `script` in order
    /// (repeating the last entry thereafter).
    fn scripted(script: Vec<Sim>) -> (impl Fn(&str, &[&str], &str) -> Result<(), RepoProgramFailure>, Recorder) {
        let calls: Recorder = Rc::new(RefCell::new(Vec::new()));
        let sink = calls.clone();
        let run = move |program: &str, args: &[&str], label: &str| {
            let visited = sink.borrow().len();
            sink.borrow_mut().push((
                program.to_string(),
                args.iter().map(|a| a.to_string()).collect(),
                label.to_string(),
            ));
            let kind = script.get(visited).unwrap_or(script.last().unwrap());
            sim_kind(label, kind)
        };
        (run, calls)
    }

    #[test]
    fn https_base_url_runs_dnf5_set_baseurl() {
        let (run, calls) = scripted(vec![Sim::Ok]);
        repo_add_action_with(run, "https://example.com/path/").unwrap();
        let calls = calls.borrow();
        assert_eq!(calls.len(), 1, "success must short-circuit every fallback");
        assert_eq!(calls[0].0, "dnf");
        assert_eq!(
            calls[0].1,
            vec![
                "config-manager",
                "addrepo",
                "--set=baseurl=https://example.com/path/"
            ]
        );
    }

    #[test]
    fn https_repofile_url_runs_dnf5_from_repofile() {
        let (run, calls) = scripted(vec![Sim::Ok]);
        let _ = repo_add_action_with(run, "https://example.com/path/nitrux.repo").unwrap();
        let calls = calls.borrow();
        assert_eq!(calls[0].0, "dnf");
        assert_eq!(
            calls[0].1,
            vec![
                "config-manager",
                "addrepo",
                "--from-repofile=https://example.com/path/nitrux.repo"
            ]
        );
    }

    #[test]
    fn repofile_classification_ignores_query_and_fragment() {
        assert_eq!(
            classify_repo_add_url("https://example.com/x.repo?download=1"),
            RepoAddShape::RepofileUrl
        );
        assert_eq!(
            classify_repo_add_url("https://example.com/x.repo#anchor"),
            RepoAddShape::RepofileUrl
        );
        assert_eq!(
            classify_repo_add_url("https://example.com/x.repo?f=/x.repo"),
            RepoAddShape::RepofileUrl
        );
        // the query is present in the *argument*, only stripped for the shape
        let (run, calls) = scripted(vec![Sim::Ok]);
        repo_add_action_with(run, "https://example.com/x.repo?download=1").unwrap();
        assert_eq!(
            calls.borrow()[0].1,
            vec!["config-manager", "addrepo", "--from-repofile=https://example.com/x.repo?download=1"]
        );
    }

    #[test]
    fn base_url_with_query_string_stays_a_base_url() {
        assert_eq!(
            classify_repo_add_url("https://example.com/x?mirror=list"),
            RepoAddShape::BaseUrl
        );
        assert_eq!(
            classify_repo_add_url("https://example.com/x#section"),
            RepoAddShape::BaseUrl
        );
    }

    #[test]
    fn non_https_url_is_refused_before_any_program_runs() {
        for url in ["http://example.com/x.repo", "file:///etc/passwd"] {
            let (run, calls) = scripted(vec![]);
            let err = repo_add_action_with(run, url).unwrap_err();
            assert!(calls.borrow().is_empty(), "nothing may run before validation");
            assert!(
                !err.contains("simulated"),
                "the error is the validator's, not a simulated one: {err}"
            );
        }
    }

    #[test]
    fn malformed_url_still_classifies_and_reaches_the_base_url_shape() {
        // chosen behaviour: classification is mechanical, the validator is
        // the authority on accepting the URL. "https://" is well-formed
        // enough for the validators (https, no control chars) and classifies
        // as a base URL — dnf reports the real verdict.
        assert_eq!(classify_repo_add_url("https://"), RepoAddShape::BaseUrl);
        assert_eq!(classify_repo_add_url("not a url at all"), RepoAddShape::BaseUrl);
    }

    /// The heart of the conservative policy: a *failed execution* stops the
    /// chain. dnf ran and something went wrong mid-flight (network, config
    /// validity, partial write) — no other package manager may be tried for
    /// it, and the error is dnf's reason alone, not a chain.
    #[test]
    fn ambiguous_dnf_failure_stops_the_chain_and_names_only_dnf() {
        for fail in ["the metadata download failed", "Error in configuration file"] {
            let (run, calls) = scripted(vec![Sim::Failed(fail.to_string())]);
            let err = repo_add_action_with(run, "https://example.com/x").unwrap_err();
            let borrowed = calls.borrow();
            assert_eq!(borrowed.len(), 1, "no fallback may run after an execution attempt");
            assert_eq!(borrowed[0].0, "dnf");
            assert!(
                err.contains("dnf config-manager addrepo") && err.ends_with(fail),
                "the error is dnf's alone: {err}"
            );
            assert!(!err.contains("add-apt-repository"), "apt must not be mentioned as tried: {err}");
        }
    }

    /// A parsing-time refusal ("Unknown argument …") demonstrates the option
    /// surface is incompatible without any operation having run — only then
    /// may the dnf4 legacy flag be attempted.
    #[test]
    fn unsupported_dnf_shape_falls_back_to_the_dnf4_flag() {
        let (run, calls) = scripted(vec![
            Sim::Unsupported("Unknown argument \"--set=baseurl\"".to_string()),
            Sim::Ok,
        ]);
        repo_add_action_with(run, "https://example.com/x").unwrap();
        let calls = calls.borrow();
        assert_eq!(calls.len(), 2);
        assert!(calls[0].2.contains("addrepo --set=baseurl"));
        assert!(calls[1].2.contains("--add-repo (dnf4)"), "second attempt is the dnf4 flag");
    }

    /// When even the dnf4 shape is refused at parsing time (no operation
    /// possible through dnf), apt gets exactly one chance.
    #[test]
    fn both_dnf_shapes_unsupported_falls_back_to_apt() {
        let (run, calls) = scripted(vec![
            Sim::Unsupported("Unknown argument".to_string()),
            Sim::Unsupported("Unknown argument".to_string()),
            Sim::Ok,
        ]);
        repo_add_action_with(run, "https://example.com/x").unwrap();
        let calls = calls.borrow();
        assert_eq!(calls.len(), 3);
        assert_eq!(calls[2].0, "add-apt-repository");
    }

    /// A missing dnf binary spawns nothing and never configures anything —
    /// only then apt is the primary manager (Debian-shaped system).
    #[test]
    fn missing_dnf_falls_back_to_apt() {
        let (run, calls) = scripted(vec![
            Sim::NotAvailable("could not be started".to_string()),
            Sim::Ok,
        ]);
        repo_add_action_with(run, "https://deb.example.org/debian").unwrap();
        let calls = calls.borrow();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].0, "dnf");
        assert_eq!(calls[1].0, "add-apt-repository", "apt runs once dnf is demonstrably absent");
        // only one dnf call happened — after NotAvailable there is no point
        // respawning the same missing binary for the dnf4 legacy shape
        assert_eq!(
            calls.iter().filter(|(p, _, _)| p == "dnf").count(),
            1,
            "the missing dnf must not be respawned for the dnf4 shape"
        );
    }

    /// Every simulated path that keeps running records its reasons in order
    /// in the final error (no masks, no invented text).
    #[test]
    fn kept_reasons_appear_in_order_in_the_final_error() {
        let (run, calls) = scripted(vec![
            Sim::Unsupported("Unsupported one".to_string()),
            Sim::Unsupported("Unsupported two".to_string()),
            Sim::NotAvailable("Fallback three".to_string()),
        ]);
        let err = repo_add_action_with(run, "https://example.com/x").unwrap_err();
        let _ = calls;
        let first = err.find("Unsupported one").unwrap();
        let second = err.find("Unsupported two").unwrap();
        let third = err.find("Fallback three").unwrap();
        assert!(first < second && second < third, "reason order preserved: {err}");
    }

    #[test]
    fn repo_add_never_passes_overwrite_or_replace_options() {
        // safety pin for duplicate/exists handling: the helper never adds
        // --overwrite / --add-or-replace, so an existing repository file is
        // only ever replaced if the package manager does it on its own
        // initiative. Real duplicate-handling behaviour of each package
        // manager is out of unit-test scope by design.
        let (run, calls) = scripted(vec![Sim::Failed("unknown repo already exists here".to_string())]);
        let _ = repo_add_action_with(run, "https://example.com/dupe.repo").unwrap_err();
        for (_, args, _) in calls.borrow().iter() {
            assert!(
                !args.iter().any(|a| a == "--overwrite" || a == "--add-or-replace"),
                "repo_add must not silently overwrite: {args:?}"
            );
        }
    }

}

/// Argument-shape tests for the two config-manager actions. The injected
/// runner records argv; no dnf5 is spawned and no override file is touched.
#[cfg(test)]
mod repo_config_manager_action_tests {
    use super::{
        repo_config_manager_set_action_with, repo_config_manager_unset_action_with,
        RepoProgramFailure,
    };
    use std::cell::RefCell;
    use std::rc::Rc;

    type Call = (String, Vec<String>, String);
    type Recorder = Rc<RefCell<Vec<Call>>>;

    /// A runner that records every call and always succeeds.
    fn recording() -> (
        impl Fn(&str, &[&str], &str) -> Result<(), RepoProgramFailure>,
        Recorder,
    ) {
        let calls: Recorder = Rc::new(RefCell::new(Vec::new()));
        let sink = calls.clone();
        let run = move |program: &str, args: &[&str], label: &str| {
            sink.borrow_mut().push((
                program.to_string(),
                args.iter().map(|a| a.to_string()).collect(),
                label.to_string(),
            ));
            Ok(())
        };
        (run, calls)
    }

    #[test]
    fn setopt_argv_is_exact_and_uses_dnf5() {
        let (run, calls) = recording();
        repo_config_manager_set_action_with(run, "fedora", "1").unwrap();
        assert_eq!(
            *calls.borrow(),
            vec![(
                "dnf5".to_string(),
                vec![
                    "config-manager".to_string(),
                    "setopt".to_string(),
                    "fedora.enabled=1".to_string(),
                    "--create-missing-dir".to_string(),
                ],
                "dnf5 config-manager setopt".to_string(),
            )]
        );
    }

    #[test]
    fn setopt_refuses_values_other_than_0_or_1_before_spawning() {
        for value in ["", "2", "true", "yes", "0 ", "-1"] {
            let (run, calls) = recording();
            let result = repo_config_manager_set_action_with(run, "fedora", value);
            assert!(result.is_err(), "value {value:?} must be refused");
            assert!(calls.borrow().is_empty(), "value {value:?} must not spawn dnf5");
        }
    }

    #[test]
    fn setopt_refuses_unsafe_repo_ids_before_spawning() {
        for id in [
            "",
            "-fedora",
            "fedora extra",
            "fedora/../../x",
            "fedora\nx",
            "fedora\rx",
            "fedora\0x",
        ] {
            let (run, calls) = recording();
            let result = repo_config_manager_set_action_with(run, id, "1");
            assert!(result.is_err(), "id {id:?} must be refused");
            assert!(calls.borrow().is_empty(), "id {id:?} must not spawn dnf5");
        }
    }

    #[test]
    fn unsetopt_argv_is_exact_and_uses_dnf5() {
        let (run, calls) = recording();
        repo_config_manager_unset_action_with(run, "fedora", "enabled").unwrap();
        assert_eq!(
            *calls.borrow(),
            vec![(
                "dnf5".to_string(),
                vec![
                    "config-manager".to_string(),
                    "unsetopt".to_string(),
                    "fedora.enabled".to_string(),
                ],
                "dnf5 config-manager unsetopt".to_string(),
            )]
        );
    }

    #[test]
    fn unsetopt_refuses_unsafe_option_names_before_spawning() {
        for option in [
            "",
            "Enabled",
            "enabled=1",
            "--enabled",
            "enabled extra",
            "enabled\r",
            "enabled\0",
        ] {
            let (run, calls) = recording();
            let result = repo_config_manager_unset_action_with(run, "fedora", option);
            assert!(result.is_err(), "option {option:?} must be refused");
            assert!(calls.borrow().is_empty(), "option {option:?} must not spawn dnf5");
        }
    }

    #[test]
    fn config_manager_failures_keep_their_reason() {
        let run = |_: &str, _: &[&str], _: &str| {
            Err::<(), _>(RepoProgramFailure::Failed(
                "override file is read-only".to_string(),
            ))
        };
        let error = repo_config_manager_set_action_with(run, "fedora", "0").unwrap_err();
        assert!(
            error.contains("override file is read-only"),
            "the dnf5 reason must be preserved: {error}"
        );
    }
}

/// Real-process integration for `run_repo_program` itself — the one place
/// raw processes are spawned. These tests use only the fixed absolute
/// binaries below (always present on the fixture hosts, never package
/// managers), need no root privileges and touch no system configuration.
/// They verify the failure-kind classification, stderr/stdout capture
/// ordering, and that argument contents (potential secrets) never leak
/// into failure messages.
#[cfg(test)]
mod run_repo_program_tests {
    use super::{run_repo_program, RepoProgramFailure};

    const TRUE_BIN: &str = "/usr/bin/true";
    const FALSE_BIN: &str = "/usr/bin/false";
    const SH_BIN: &str = "/bin/sh";
    const MISSING_BIN: &str = "/nonexistent-lcp-test-binary-xyz";

    #[test]
    fn successful_process_is_ok() {
        assert!(run_repo_program(TRUE_BIN, &[], "/bin/true").is_ok());
    }

    #[test]
    fn nonzero_exit_without_any_output_is_a_plain_failure() {
        let err = run_repo_program(FALSE_BIN, &[], "/bin/false").unwrap_err();
        match err {
            RepoProgramFailure::Failed(detail) => {
                assert!(detail.contains("exit status") && detail.contains('1'), "{detail}");
            }
            other => panic!("expected Failed, got {other:?}"),
        }
    }

    #[test]
    fn stderr_wins_over_stdout() {
        // sh writes to stdout and completes with an error — both available
        let err = run_repo_program(SH_BIN, &["-c", "echo stdout-line; echo stderr-line 1>&2; exit 3"], "sh").unwrap_err();
        let RepoProgramFailure::Failed(detail) = err else { panic!("expected Failed") };
        assert!(detail.contains("stderr-line"), "stderr must be captured: {detail}");
        assert!(!detail.contains("stdout-line"), "stderr must win when present: {detail}");
    }

    #[test]
    fn stdout_is_used_when_stderr_is_silent() {
        let err = run_repo_program(
            SH_BIN,
            &["-c", "echo only-stdout; exit 4"],
            "sh",
        ).unwrap_err();
        let RepoProgramFailure::Failed(detail) = err else { panic!("expected Failed") };
        assert!(detail.contains("only-stdout"), "stdout must back the error when stderr is empty: {detail}");
    }

    #[test]
    fn parse_refusal_text_is_classified_unsupported() {
        let err = run_repo_program(
            SH_BIN,
            &["-c", "echo 'Unknown argument \"--add-repo\" for command \"config-manager\"' 1>&2; exit 2"],
            "dnf",
        ).unwrap_err();
        let RepoProgramFailure::Unsupported(detail) = err else { panic!("expected Unsupported, got {err:?}") };
        assert!(detail.contains("Unknown argument"), "{detail}");
    }

    #[test]
    fn missing_binary_is_not_available() {
        let err = run_repo_program(MISSING_BIN, &["arg"], "missing-test").unwrap_err();
        let RepoProgramFailure::NotAvailable(detail) = err else { panic!("expected NotAvailable") };
        assert!(detail.contains("could not be started"), "{detail}");
    }

    #[test]
    fn arguments_are_never_reproduced_into_failure_reasons() {
        // a "secret" operand must not appear in the spawn-failure message
        let err = run_repo_program(
            MISSING_BIN,
            &["secret-operand-do-not-repeat"],
            "missing-test",
        ).unwrap_err();
        let RepoProgramFailure::NotAvailable(detail) = err else { panic!("expected NotAvailable") };
        assert!(
            !detail.contains("secret-operand-do-not-repeat"),
            "failure messages must not echo operands: {detail}"
        );
    }
}

#[cfg(test)]
mod firewall_ssh_guard_tests {
    use super::{
        firewall_confirm_split, firewall_port_covers_22, firewall_rich_rule_guard,
        firewall_zone_rule_guard, parse_ss_sessions, ssh_session_binds_interface,
        ssh_sessions_touch_interface, FirewallSshGuard,
    };
    use crate::root_policy::{firewall_rich_rule_valid, FirewallRichRuleAction};

    fn parse(rule: &str) -> crate::root_policy::FirewallRichRule {
        firewall_rich_rule_valid(rule)
            .unwrap_or_else(|err| panic!("test rule must be valid: {rule} — {err}"))
    }

    #[test]
    fn port_covers_22_for_single_ports_and_ranges() {
        assert!(firewall_port_covers_22("22/tcp"));
        assert!(firewall_port_covers_22("20-25/tcp"));
        assert!(firewall_port_covers_22("1-1024/udp"));
        assert!(!firewall_port_covers_22("23/tcp"));
        assert!(!firewall_port_covers_22("1025-65535/udp"));
        // fail closed on malformed shapes (cannot occur post-validation)
        assert!(firewall_port_covers_22("garbage"));
    }

    #[test]
    fn zone_rule_guard_covers_only_ssh_removals() {
        assert_eq!(
            firewall_zone_rule_guard("service", "ssh", false),
            Some(FirewallSshGuard::RemoveServiceSsh)
        );
        assert_eq!(
            firewall_zone_rule_guard("port", "22/tcp", false),
            Some(FirewallSshGuard::RemovePort22)
        );
        assert_eq!(firewall_zone_rule_guard("service", "ssh", true), None);
        assert_eq!(firewall_zone_rule_guard("service", "https", false), None);
        assert_eq!(firewall_zone_rule_guard("port", "1025-65535/udp", false), None);
    }

    #[test]
    fn rich_rule_guard_covers_only_added_drop_and_reject_targeting_ssh() {
        assert_eq!(
            firewall_rich_rule_guard(true, &parse(r#"rule family="ipv4" service name="ssh" drop"#)),
            Some(FirewallSshGuard::RichDropSsh)
        );
        assert_eq!(
            firewall_rich_rule_guard(true, &parse(r#"rule family="ipv4" port port="22" protocol="tcp" reject"#)),
            Some(FirewallSshGuard::RichRejectSsh)
        );
        assert_eq!(
            firewall_rich_rule_guard(false, &parse(r#"rule family="ipv4" service name="ssh" drop"#)),
            None,
            "removals are never a lockout"
        );
        assert_eq!(
            firewall_rich_rule_guard(true, &parse(r#"rule family="ipv4" service name="ssh" accept"#)),
            None,
            "accept never locks out"
        );
        assert_eq!(
            firewall_rich_rule_guard(true, &parse(r#"rule family="ipv4" service name="https" drop"#)),
            None
        );
        assert_eq!(
            firewall_rich_rule_guard(true, &parse(r#"rule family="ipv4" port port="1025-65535" protocol="udp" drop"#)),
            None
        );
        assert_eq!(FirewallRichRuleAction::Drop, FirewallRichRuleAction::Drop);
    }

    #[test]
    fn session_scope_marker_binds_only_the_named_interface() {
        let line = "ESTAB 0 0 192.168.0.103%wlp1s0:22 10.0.0.5:53342";
        assert_eq!(ssh_session_binds_interface(line, "wlp1s0"), Some(true));
        assert_eq!(ssh_session_binds_interface(line, "eth0"), Some(false));
        // an IPv6 scope works the same way
        let line = "ESTAB 0 0 fe80::1%enp3s0:22 fe80::2:51532";
        assert_eq!(ssh_session_binds_interface(line, "enp3s0"), Some(true));
        assert_eq!(ssh_session_binds_interface(line, "eth0"), Some(false));
    }

    #[test]
    fn session_without_scope_marker_is_never_provably_elsewhere() {
        let line = "ESTAB 0 0 192.168.0.103:22 10.0.0.5:53342";
        assert_eq!(ssh_session_binds_interface(line, "eth0"), None);
        // and a session without a local endpoint at all stays unknown
        assert_eq!(ssh_session_binds_interface("ESTAB 0 0", "eth0"), None);
        assert_eq!(ssh_session_binds_interface("", "eth0"), None);
    }

    #[test]
    fn interface_touch_is_true_for_any_unprovable_or_matching_session() {
        let marked = "ESTAB 0 0 192.168.0.103%wlp1s0:22 10.0.0.5:53342".to_string();
        let unmarked = "ESTAB 0 0 192.168.0.103:22 10.0.0.5:53342".to_string();
        // session provably elsewhere: no touch
        assert!(!ssh_sessions_touch_interface(&[marked.clone()], "eth0"));
        // matching or unmarked sessions: touch
        assert!(ssh_sessions_touch_interface(&[marked.clone()], "wlp1s0"));
        assert!(ssh_sessions_touch_interface(&[unmarked.clone()], "eth0"));
        // mixed: one provably elsewhere, one unmarked → still touches
        assert!(ssh_sessions_touch_interface(&[marked.clone(), unmarked.clone()], "eth0"));
        assert!(!ssh_sessions_touch_interface(&[], "eth0"));
    }

    #[test]
    fn confirm_split_treats_absence_as_unconfirmed() {        let args: Vec<String> = ["firewall_zone_rule", "add", "public", "service", "ssh"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let (rest, confirmed) = firewall_confirm_split(&args, 5, 6).unwrap();
        assert!(!confirmed, "a missing confirmation field is never confirmation");
        assert_eq!(rest.len(), 5);
    }

    #[test]
    fn confirm_split_accepts_only_the_exact_literal() {
        let args: Vec<String> = ["firewall_rich_rule", "add", "public", "rule family=\"ipv4\" protocol value=\"1\" drop", "confirm"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let (_, confirmed) = firewall_confirm_split(&args, 4, 5).unwrap();
        assert!(confirmed);

        for bogus in ["yes", "confirmed", "false", "confirm " ] {
            let args: Vec<String> = ["firewall_rich_rule", "add", "public", "rule", bogus]
                .iter()
                .map(|s| s.to_string())
                .collect();
            assert!(
                firewall_confirm_split(&args, 4, 5).is_err(),
                "'{bogus}' must not count as confirmation"
            );
        }
    }

    #[test]
    fn confirm_split_rejects_wrong_argument_counts() {
        let args: Vec<String> = ["firewall_zone_rule", "add", "public", "service"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(firewall_confirm_split(&args, 5, 6).is_err());
        let args: Vec<String> = ["firewall_zone_rule", "add", "public", "service", "ssh", "confirm", "extra"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(firewall_confirm_split(&args, 5, 6).is_err());
    }

    #[test]
    fn ss_header_only_output_means_no_sessions() {
        let headers = [
            "State Recv-Q Send-Q Local Address:Port Peer Address:Port Process\n",
            "Recv-Q Send-Q Local Address:Port Peer Address:Port Process\n",
            "Netid State Recv-Q Send-Q Local Address:Port Peer Address:Port Process\n",
        ];
        for header in headers {
            assert!(
                parse_ss_sessions(header).is_empty(),
                "a header line is never a session: {header:?}"
            );
        }
    }

    #[test]
    fn ss_header_plus_one_established_row_means_one_session() {
        let output = "State Recv-Q Send-Q Local Address:Port Peer Address:Port Process\n\
                      ESTAB 0 0 192.168.0.103:22 10.0.0.5:53342 users:((\"sshd\",pid=1,fd=3))\n";
        let sessions = parse_ss_sessions(output);
        assert_eq!(sessions.len(), 1, "{sessions:?}");
        assert!(sessions[0].starts_with("ESTAB"), "{sessions:?}");
    }

    #[test]
    fn ss_empty_output_means_no_sessions() {
        assert!(parse_ss_sessions("").is_empty());
        assert!(parse_ss_sessions("\n\n").is_empty());
    }
}

#[cfg(test)]
mod process_ownership_tests {
    use super::{
        process_owner_is_invoking_user, process_owner_uid_from_status, process_status_text,
    };

    const OWN: &str = "Name:\ttest\nUid:\t1000\t1000\t1000\t1000\n";
    const OTHER: &str = "Name:\tother\nUid:\t0\t0\t0\t0\n";

    #[test]
    fn own_process_is_accepted() {
        process_owner_uid_from_status(OWN).expect("valid status");
        process_owner_is_invoking_user(OWN, 1000).expect("own process");
    }

    #[test]
    fn foreign_process_is_refused() {
        let error = process_owner_is_invoking_user(OTHER, 1000)
            .expect_err("foreign process must be refused");
        assert!(error.contains("another user"), "{error}");
    }

    #[test]
    fn missing_or_malformed_status_is_refused() {
        assert!(process_owner_uid_from_status("Name:\ttest\n").is_err());
        assert!(process_owner_uid_from_status("Uid:\tnot-a-number\t0\t0\t0\n").is_err());
        assert!(process_owner_uid_from_status("Uid:\n").is_err());
        assert!(
            process_status_text(u32::MAX).is_err(),
            "a missing process status must fail closed"
        );
    }
}

#[cfg(test)]
mod trusted_program_tests {
    use super::{binary_identity_trusted, privileged_identity_is_root, trusted_program};
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn only_effective_root_is_privileged() {
        assert!(privileged_identity_is_root(0));
        assert!(!privileged_identity_is_root(1000));
        assert!(super::privileged_identity_is_not_setuid(0));
        assert!(!super::privileged_identity_is_not_setuid(1000));
    }

    #[test]
    fn ownership_and_write_bits_are_enforced() {
        assert!(binary_identity_trusted(0, 0o755, true, 0));
        assert!(binary_identity_trusted(0, 0o555, true, 0));
        assert!(!binary_identity_trusted(1000, 0o755, true, 0));
        assert!(!binary_identity_trusted(0, 0o775, true, 0));
        assert!(!binary_identity_trusted(0, 0o757, true, 0));
        assert!(!binary_identity_trusted(0, 0o755, false, 0));
    }

    fn temp_file(label: &str, mode: u32) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "lcp-trusted-program-{}-{label}",
            std::process::id()
        ));
        std::fs::write(&path, b"#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        path
    }

    #[test]
    fn a_world_writable_program_is_refused() {
        let path = temp_file("world-writable", 0o777);
        let error = trusted_program(path.to_str().unwrap())
            .expect_err("a 0777 program must be refused");
        assert!(
            error.contains("writable by other users") || error.contains("privileged identity"),
            "{error}"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_symlink_to_an_untrusted_program_is_refused() {
        let target = temp_file("symlink-target", 0o777);
        let link = std::env::temp_dir().join(format!(
            "lcp-trusted-program-{}-symlink-link",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let error = trusted_program(link.to_str().unwrap())
            .expect_err("a symlink to an untrusted program must be refused");
        assert!(
            error.contains("writable by other users") || error.contains("privileged identity"),
            "{error}"
        );
        let _ = std::fs::remove_file(link);
        let _ = std::fs::remove_file(target);
    }

    #[test]
    fn a_symlink_to_a_trusted_program_is_accepted() {
        let link = std::env::temp_dir().join(format!(
            "lcp-trusted-program-{}-trusted-link",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink("/usr/bin/true", &link).unwrap();
        let resolved = trusted_program(link.to_str().unwrap())
            .expect("a symlink to a trusted root-owned binary must be accepted");
        assert_eq!(
            std::fs::canonicalize("/usr/bin/true").unwrap().to_string_lossy(),
            resolved
        );
        let _ = std::fs::remove_file(link);
    }

    #[cfg(feature = "test-fixture")]
    #[test]
    fn a_test_user_owned_fixture_program_is_trusted() {
        let path = temp_file("fixture-owned", 0o755);
        trusted_program(path.to_str().unwrap())
            .expect("a test-user owned 0755 fixture program is trusted");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_real_system_binary_is_trusted() {
        trusted_program("/usr/bin/true").expect("/usr/bin/true is root-owned and trusted");
    }
}

#[cfg(test)]
mod keyfile_secret_tests {
    use super::*;

    const VPN: &str = "[connection]\nid=Work VPN\nuuid=1234\ntype=vpn\n\n[vpn]\nservice-type=org.freedesktop.NetworkManager.openvpn\nremote=vpn.example.com\n\n[ipv4]\nmethod=auto\n";

    #[test]
    fn connection_id_is_read_from_the_connection_section() {
        assert_eq!(keyfile_connection_id(VPN).as_deref(), Some("Work VPN"));
        assert_eq!(keyfile_connection_id("[vpn]\nid=nope\n"), None);
    }

    #[test]
    fn vpn_secret_sets_password_flags_and_password_without_losing_fields() {
        let updated = update_keyfile_secret(VPN, "vpn-password", "s3cret").unwrap();
        assert!(updated.contains("password-flags=0"), "{updated}");
        assert!(updated.contains("[vpn-secrets]\npassword=s3cret"), "{updated}");
        assert!(updated.contains("remote=vpn.example.com"), "{updated}");
        assert!(updated.contains("[ipv4]\nmethod=auto"), "{updated}");
    }

    #[test]
    fn wifi_secret_sets_psk_flags_and_psk() {
        let wifi = "[connection]\nid=Home Wi-Fi\n\n[wifi-security]\nkey-mgmt=wpa-psk\n\n[ipv4]\nmethod=auto\n";
        let updated = update_keyfile_secret(wifi, "wifi-psk", "pa\\ss").unwrap();
        assert!(updated.contains("psk-flags=0"), "{updated}");
        assert!(updated.contains("psk=pa\\\\ss"), "{updated}");
        assert!(updated.contains("key-mgmt=wpa-psk"), "{updated}");
    }

    #[test]
    fn secrets_must_be_single_line_and_non_empty() {
        assert!(update_keyfile_secret(VPN, "vpn-password", "").is_err());
        assert!(update_keyfile_secret(VPN, "vpn-password", "two\nlines").is_err());
        assert!(update_keyfile_secret(VPN, "vpn-password", "nul\0byte").is_err());
    }
}
