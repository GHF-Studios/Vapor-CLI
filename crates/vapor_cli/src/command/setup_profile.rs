//! Developer setup inventory, portable export, and explicit restore.

use super::SetupCommand;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use vapor_core::{DeveloperSetupInventory, RepositoryInventory, VaporInstallation};

pub(super) fn execute(command: SetupCommand) -> Result<(), String> {
    let installation = VaporInstallation::discover()
        .map_err(|error| format!("could not discover the active Vapor installation: {error}"))?;
    let command = match command {
        SetupCommand::Restore {
            profile,
            super_workspace,
        } => return restore_profile(&installation, &profile, super_workspace.as_deref()),
        command => command,
    };
    let inventory = vapor_core::inspect_developer_setup(&installation)
        .map_err(|error| format!("could not inspect the Developer setup: {error}"))?;

    match command {
        SetupCommand::Inspect { json: true } => {
            println!("{}", json_profile(&inventory)?);
        }
        SetupCommand::Inspect { json: false } => print_human_profile(&inventory),
        SetupCommand::Export { output, portable } => {
            let contents = if portable {
                portable_json_profile(&inventory)?
            } else {
                json_profile(&inventory)?
            };
            fs::write(&output, contents).map_err(|error| {
                format!(
                    "could not write setup profile to '{}': {error}",
                    output.display()
                )
            })?;
            if portable {
                let profile = vapor_core::portable_developer_setup_profile(&inventory);
                println!(
                    "Exported portable Developer desired-state profile to {} ({})",
                    output.display(),
                    if profile.sources_complete {
                        "repository pins are complete"
                    } else {
                        "source inventory is incomplete; restore will require repair"
                    }
                );
            } else {
                println!(
                    "Exported local Developer setup inventory to {} (contains host paths; review before sharing)",
                    output.display()
                );
            }
            if !inventory.diagnostics.is_empty() {
                println!(
                    "note: the exported profile contains incomplete-data diagnostics; run `vapor setup inspect` for details"
                );
            }
        }
        SetupCommand::Restore { .. } => unreachable!("handled before inventory inspection"),
    }
    Ok(())
}

fn restore_profile(
    installation: &VaporInstallation,
    profile_path: &Path,
    superworkspace_override: Option<&Path>,
) -> Result<(), String> {
    let profile_text = fs::read_to_string(profile_path).map_err(|error| {
        format!(
            "could not read portable setup profile '{}': {error}",
            profile_path.display()
        )
    })?;
    let profile: vapor_core::PortableDeveloperSetupProfile = serde_json::from_str(&profile_text)
        .map_err(|error| {
            format!(
                "portable setup profile '{}' is invalid JSON: {error}",
                profile_path.display()
            )
        })?;
    vapor_core::validate_portable_developer_setup_profile(&profile)
        .map_err(|error| format!("portable setup profile is not restorable: {error}"))?;
    if profile.role != "developer" {
        return Err(
            "setup restore currently restores Developer profiles only; export a Developer setup profile"
                .to_owned(),
        );
    }

    let requested_root = match superworkspace_override {
        Some(root) => root.to_path_buf(),
        None => installation
            .superworkspace_root()
            .map_err(|error| format!("could not resolve canonical Superworkspace: {error}"))?,
    };
    reject_symlink_root_if_present(&requested_root)?;

    // Provision Vapor-managed developer tools before source acquisition. Git
    // remains a separately installed host prerequisite.
    vapor_core::ensure_developer_role(installation)
        .map_err(|error| format!("Developer tool setup did not complete: {error}"))?;

    // Resolve system Git before creating any directories.
    let git = vapor_core::git_provider::resolve()
        .map_err(|error| format!("portable setup restore requires system Git: {error}"))?;

    fs::create_dir_all(&requested_root).map_err(|error| {
        format!(
            "could not create Superworkspace '{}': {error}",
            requested_root.display()
        )
    })?;
    let superworkspace_root = fs::canonicalize(&requested_root).map_err(|error| {
        format!(
            "could not resolve Superworkspace '{}': {error}",
            requested_root.display()
        )
    })?;
    let workspace_profile = profile
        .superworkspace
        .as_ref()
        .expect("validated profile has Superworkspace");
    let mut pending = Vec::new();
    for repository in &workspace_profile.repositories {
        let relative = PathBuf::from(&repository.relative_path);
        let destination = superworkspace_root.join(&relative);
        if fs::symlink_metadata(&destination).is_ok() {
            println!("preserving existing source tree: {}", destination.display());
            continue;
        }
        if let Some(parent) = destination.parent() {
            ensure_no_symlink_path(&superworkspace_root, parent)?;
            fs::create_dir_all(parent).map_err(|error| {
                format!(
                    "could not prepare source parent '{}': {error}",
                    parent.display()
                )
            })?;
        }
        let stage_container = staging_sibling(&destination);
        fs::create_dir(&stage_container).map_err(|error| {
            format!(
                "could not reserve restore staging directory '{}': {error}",
                stage_container.display()
            )
        })?;
        let stage = stage_container.join("checkout");
        let remote = repository
            .remote_url
            .as_deref()
            .expect("validated repository has remote");
        let commit = repository
            .commit
            .as_deref()
            .expect("validated repository has commit");
        let result = clone_repository(&git, remote, commit, &stage, repository);
        if let Err(error) = result {
            let _ = fs::remove_dir_all(&stage_container);
            for (_, _, staged_container) in &pending {
                let _ = fs::remove_dir_all(staged_container);
            }
            return Err(error);
        }
        pending.push((destination, stage, stage_container));
    }

    for (destination, stage, stage_container) in &pending {
        if fs::symlink_metadata(destination).is_ok() {
            for (_, _, staged_container) in &pending {
                let _ = fs::remove_dir_all(staged_container);
            }
            return Err(format!(
                "source destination '{}' appeared during restore; refusing to overwrite it",
                destination.display()
            ));
        }
        if let Err(error) = fs::rename(stage, destination) {
            for (_, _, staged_container) in &pending {
                let _ = fs::remove_dir_all(staged_container);
            }
            return Err(format!(
                "could not activate restored source '{}' from '{}': {error}",
                destination.display(),
                stage.display()
            ));
        }
        let _ = fs::remove_dir(stage_container);
    }

    let superworkspace =
        vapor_core::configure_superworkspace(installation, &superworkspace_root)
            .map_err(|error| format!("could not register restored Superworkspace: {error}"))?;
    let mut restored_sources = Vec::new();
    for relative in &workspace_profile.registered_sources {
        let source_root = superworkspace.root.join(relative);
        if !source_root.is_dir() {
            return Err(format!(
                "registered source '{}' is missing after repository restore",
                source_root.display()
            ));
        }
        vapor_core::remember_source(installation, &source_root).map_err(|error| {
            format!(
                "could not register restored source '{}': {error}",
                source_root.display()
            )
        })?;
        restored_sources.push(source_root);
    }
    if let Some(active) = &workspace_profile.active_source {
        let active_root = superworkspace.root.join(active);
        vapor_core::open_source(installation, &active_root).map_err(|error| {
            format!(
                "could not select restored active source '{}': {error}",
                active_root.display()
            )
        })?;
    }

    vapor_core::maintenance::reconcile_existing_development_environment_for(
        installation,
        &superworkspace.root,
    )
    .map_err(|error| format!("RustRover workspace setup did not complete: {error}"))?;

    println!(
        "Portable Vapor setup restored into {}",
        superworkspace.root.display()
    );
    println!("  source roots registered: {}", restored_sources.len());
    println!("  new source trees restored: {}", pending.len());
    println!("  existing source trees preserved without modification");
    if profile.actions_runner_registration_requires_reauthorization {
        println!("  GitHub Actions runner: reauthorization and registration are host-specific");
    }
    if profile.actions_runner_payload_requested {
        println!("  GitHub Actions runner payload: reacquire through Vapor if needed");
    }
    Ok(())
}

fn reject_symlink_root_if_present(root: &Path) -> Result<(), String> {
    match fs::symlink_metadata(root) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => Err(format!(
            "Superworkspace destination '{}' must be a real directory, not a symlink or file",
            root.display()
        )),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "could not inspect Superworkspace destination '{}': {error}",
            root.display()
        )),
    }
}

fn ensure_no_symlink_path(root: &Path, path: &Path) -> Result<(), String> {
    let relative = path.strip_prefix(root).map_err(|_| {
        format!(
            "restore staging path '{}' escapes Superworkspace '{}'",
            path.display(),
            root.display()
        )
    })?;
    let mut current = root.to_path_buf();
    for component in relative.components() {
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err(format!(
                    "restore path component '{}' is not a real directory",
                    current.display()
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!(
                    "could not inspect restore path component '{}': {error}",
                    current.display()
                ));
            }
        }
    }
    Ok(())
}

fn staging_sibling(destination: &Path) -> PathBuf {
    static NEXT_STAGE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let suffix = NEXT_STAGE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    destination.with_file_name(format!(
        ".vapor-restore-{}-{nonce}-{suffix}",
        std::process::id()
    ))
}

fn clone_repository(
    git: &vapor_core::git_provider::GitProvider,
    remote: &str,
    commit: &str,
    stage: &Path,
    repository: &vapor_core::PortableRepositoryPin,
) -> Result<(), String> {
    let stage_path = stage.to_string_lossy().into_owned();
    run_git(
        git,
        ["clone", "--no-checkout", "--", remote, stage_path.as_str()],
    )?;
    run_git(
        git,
        ["-C", stage_path.as_str(), "checkout", "--detach", commit],
    )?;
    run_git(
        git,
        [
            "-C",
            stage_path.as_str(),
            "submodule",
            "update",
            "--init",
            "--recursive",
        ],
    )?;
    restore_nested_repository_commits(git, stage, repository)?;
    verify_repository_pins(git, stage, repository, Path::new(""))
}

fn restore_nested_repository_commits(
    git: &vapor_core::git_provider::GitProvider,
    staged_root: &Path,
    repository: &vapor_core::PortableRepositoryPin,
) -> Result<(), String> {
    let overrides = observed_submodule_commits(repository)?;
    for (relative, observed) in overrides {
        let child_path = staged_root.join(relative).to_string_lossy().into_owned();
        run_git(
            git,
            ["-C", child_path.as_str(), "fetch", "--all", "--tags"],
        )?;
        run_git(
            git,
            ["-C", child_path.as_str(), "checkout", "--detach", observed.as_str()],
        )?;
        run_git(
            git,
            [
                "-C",
                child_path.as_str(),
                "submodule",
                "update",
                "--init",
                "--recursive",
            ],
        )?;
    }
    Ok(())
}

fn observed_submodule_commits(
    repository: &vapor_core::PortableRepositoryPin,
) -> Result<Vec<(PathBuf, String)>, String> {
    fn collect(
        repository: &vapor_core::PortableRepositoryPin,
        parent_relative: &Path,
        output: &mut Vec<(PathBuf, String)>,
    ) -> Result<(), String> {
        for submodule in &repository.submodules {
            let child = Path::new(&submodule.relative_path)
                .strip_prefix(&repository.relative_path)
                .map_err(|_| {
                    "portable submodule path is outside its parent repository".to_owned()
                })?;
            let relative = parent_relative.join(child);
            let observed = submodule.commit.as_deref().expect("validated commit");
            if submodule.expected_commit.as_deref() != Some(observed) {
                output.push((relative.clone(), observed.to_owned()));
            }
            collect(submodule, &relative, output)?;
        }
        Ok(())
    }

    let mut output = Vec::new();
    collect(repository, Path::new(""), &mut output)?;
    Ok(output)
}

fn verify_repository_pins(
    git: &vapor_core::git_provider::GitProvider,
    staged_root: &Path,
    repository: &vapor_core::PortableRepositoryPin,
    relative: &Path,
) -> Result<(), String> {
    let checkout = staged_root.join(relative);
    let output = git
        .run_output_for_identity(["-C", &checkout.to_string_lossy(), "rev-parse", "HEAD"])
        .map_err(|error| format!("could not verify restored repository: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "restored repository '{}' has no readable commit identity",
            checkout.display()
        ));
    }
    let actual = String::from_utf8_lossy(&output.stdout)
        .trim()
        .to_ascii_lowercase();
    let expected = repository.commit.as_deref().expect("validated commit");
    if actual != expected {
        return Err(format!(
            "restored repository '{}' is at {actual}, expected {expected}",
            checkout.display()
        ));
    }
    for submodule in &repository.submodules {
        let child = Path::new(&submodule.relative_path)
            .strip_prefix(&repository.relative_path)
            .map_err(|_| "portable submodule path is outside its parent repository".to_owned())?;
        verify_repository_pins(git, staged_root, submodule, &relative.join(child))?;
    }
    Ok(())
}

fn run_git<I, S>(git: &vapor_core::git_provider::GitProvider, arguments: I) -> Result<(), String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let output = git
        .run_output(arguments)
        .map_err(|error| format!("could not run system Git: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    Err(if stderr.is_empty() {
        format!("system Git exited with {}", output.status)
    } else {
        format!("system Git failed: {stderr}")
    })
}

fn json_profile(inventory: &DeveloperSetupInventory) -> Result<String, String> {
    serde_json::to_string_pretty(inventory)
        .map_err(|error| format!("could not encode setup profile as JSON: {error}"))
}

fn portable_json_profile(inventory: &DeveloperSetupInventory) -> Result<String, String> {
    let profile = vapor_core::portable_developer_setup_profile(inventory);
    serde_json::to_string_pretty(&profile)
        .map_err(|error| format!("could not encode portable setup profile as JSON: {error}"))
}

fn print_human_profile(inventory: &DeveloperSetupInventory) {
    println!("Vapor Developer setup (schema {})", inventory.schema);
    println!(
        "host: {} / {} / {} ({})",
        inventory.host.operating_system,
        inventory.host.architecture,
        inventory.host.abi,
        inventory.host.target_triple
    );
    println!(
        "Active App Instance: {}",
        inventory.roots.app_instance_root.display()
    );
    println!("User Data: {}", inventory.roots.user_data.display());
    println!(
        "role: {}{}",
        inventory.role.role,
        if inventory.role.valid {
            ""
        } else {
            " (invalid state)"
        }
    );
    println!(
        "active release: {}{}",
        inventory
            .installation
            .active_release
            .as_deref()
            .unwrap_or("not recorded"),
        if inventory.installation.active_release_present {
            ""
        } else {
            " (payload missing)"
        }
    );
    if let Some(pin) = &inventory.installation.toolchain_pin {
        println!(
            "Rust toolchain pin: {} {} ({})",
            pin.channel, pin.version, pin.date
        );
    } else {
        println!("Rust toolchain pin: missing or unreadable");
    }

    match &inventory.roots.superworkspace {
        Some(path) => println!("Superworkspace: {}", path.display()),
        None => println!("Superworkspace: not registered or discoverable"),
    }
    println!(
        "source graph: {} ({} known source roots)",
        if inventory.sources.complete {
            "complete"
        } else {
            "incomplete"
        },
        inventory.sources.known_source_count
    );
    for source in &inventory.sources.registered_sources {
        let location = source
            .relative_path
            .as_deref()
            .unwrap_or(if source.external {
                "external path omitted"
            } else {
                "unresolved"
            });
        let presence = if source.present { "present" } else { "missing" };
        let graph = if source.matches_source_graph {
            "in source graph"
        } else {
            "absent from source graph"
        };
        println!("  registered source: {location} ({presence}; {graph})");
    }
    if let Some(active) = &inventory.sources.active_source {
        println!(
            "active source: {}",
            active
                .relative_path
                .as_deref()
                .unwrap_or(if active.external {
                    "external source path"
                } else {
                    "not resolved"
                })
        );
    }
    for repository in &inventory.sources.repositories {
        print_repository(repository, 1);
    }

    println!("managed tools:");
    for tool in &inventory.managed_tools {
        let readiness = match tool.installed {
            Some(true) => "ready",
            Some(false) => "missing",
            None => "unknown",
        };
        print!("  {}: {readiness}", tool.provider);
        if let Some(version) = &tool.version {
            print!(" ({version})");
        }
        if let Some(detail) = &tool.detail {
            print!(" — {detail}");
        }
        println!();
    }

    println!("integrations (presence only):");
    let integrations = &inventory.integrations;
    print_presence(
        "GitHub authorization",
        integrations.github_authorization_present,
    );
    print_presence(
        "Platform SSH private key",
        integrations.platform_ssh_private_key_present,
    );
    println!(
        "  Platform SSH state root: {}",
        integrations.platform_ssh_state_root.display()
    );
    print_presence(
        "Platform SSH public key",
        integrations.platform_ssh_public_key_present,
    );
    print_presence(
        "Platform known-hosts file",
        integrations.platform_known_hosts_present,
    );
    print_presence(
        "Actions runner payload",
        integrations.actions_runner_payload_present,
    );
    print_presence(
        "Actions runner registration state",
        integrations.actions_runner_registration_state_present,
    );
    print_presence(
        "Actions runner credentials",
        integrations.actions_runner_credentials_present,
    );
    match integrations.actions_runner_native_autostart_present {
        Some(present) => print_presence("Actions runner autostart", present),
        None => println!("  Actions runner autostart: not inspected on this host"),
    }

    println!("derived data (not included in exports as file contents):");
    for item in &inventory.derived_data {
        println!(
            "  {}: {} ({})",
            item.kind,
            if item.present { "present" } else { "absent" },
            item.path.display()
        );
    }

    if inventory.diagnostics.is_empty() {
        println!("diagnostics: none");
    } else {
        println!("incomplete-data diagnostics:");
        for diagnostic in &inventory.diagnostics {
            println!("  - {diagnostic}");
        }
    }
}

fn print_repository(repository: &RepositoryInventory, depth: usize) {
    let indent = "  ".repeat(depth);
    println!(
        "{indent}{}: {}",
        repository.relative_path, repository.availability
    );
    if let Some(url) = &repository.remote_url {
        println!("{indent}  remote: {url}");
    }
    if let Some(expected) = &repository.expected_commit {
        println!("{indent}  expected: {expected}");
    }
    if let Some(observed) = &repository.observed_commit {
        println!("{indent}  checked out: {observed}");
    }
    if let Some(matches) = repository.commit_matches_expected {
        println!("{indent}  pin matches checkout: {matches}");
    }
    if let Some(dirty) = &repository.dirty {
        println!(
            "{indent}  working tree: {} ({} changed, {} untracked entries)",
            if dirty.dirty { "dirty" } else { "clean" },
            dirty.changed_entries,
            dirty.untracked_entries
        );
    }
    for child in &repository.submodules {
        print_repository(child, depth + 1);
    }
}

fn print_presence(label: &str, present: bool) {
    println!("  {label}: {}", if present { "present" } else { "absent" });
}

#[cfg(test)]
mod tests {
    use super::observed_submodule_commits;
    use std::path::PathBuf;
    use vapor_core::PortableRepositoryPin;

    fn pin(path: &str, commit: char, expected_commit: Option<char>) -> PortableRepositoryPin {
        PortableRepositoryPin {
            relative_path: path.to_owned(),
            remote_url: Some(format!("https://github.com/GHF-Studios/{path}")),
            commit: Some(commit.to_string().repeat(40)),
            expected_commit: expected_commit.map(|value| value.to_string().repeat(40)),
            local_changes_excluded: false,
            submodules: Vec::new(),
        }
    }

    #[test]
    fn setup_restore_plans_clean_observed_submodule_commits_in_parent_first_order() {
        let mut root = pin("sources/platform", 'a', None);
        let mut child = pin("sources/platform/Atlas", 'c', Some('b'));
        child
            .submodules
            .push(pin("sources/platform/Atlas/Docs", 'f', Some('e')));
        root.submodules.push(child);
        root.submodules
            .push(pin("sources/platform/Artifact", 'd', Some('d')));

        let overrides = observed_submodule_commits(&root).expect("valid profile paths");

        assert_eq!(
            overrides,
            vec![
                (PathBuf::from("Atlas"), "c".repeat(40)),
                (PathBuf::from("Atlas/Docs"), "f".repeat(40)),
            ]
        );
    }
}
