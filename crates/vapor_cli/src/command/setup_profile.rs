//! Developer setup inventory, portable export, and explicit restore.

use super::SetupCommand;
use std::{fs, path::Path};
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
        SetupCommand::External(_) => unreachable!("handled by the Installer bridge"),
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
    let report = vapor_core::restore_portable_developer_setup(
        installation,
        &profile,
        superworkspace_override,
    )
    .map_err(|error| error.to_string())?;

    println!(
        "Portable Vapor Developer setup restored into {}",
        report.superworkspace_root.display()
    );
    println!(
        "  new source trees restored: {}",
        report.restored_source_roots.len()
    );
    println!(
        "  existing source trees preserved: {}",
        report.preserved_source_roots.len()
    );
    for preserved in &report.preserved_source_roots {
        println!(
            "    {}{}",
            preserved.root.display(),
            if preserved.has_local_changes {
                " (with local changes)"
            } else {
                ""
            }
        );
    }
    println!(
        "  source roots registered: {}",
        report.registered_source_roots.len()
    );
    println!(
        "  RustRover reconciled: {}",
        if report.ide_reconciled { "yes" } else { "no" }
    );
    println!(
        "  version policy: export-time versions are observations; restore uses current Vapor policy"
    );
    for note in &report.version_observation_notes {
        println!("  version note: {note}");
    }
    for path in &report.staging_cleanup_warnings {
        println!(
            "  warning: restore staging directory remains at {}",
            path.display()
        );
    }
    Ok(())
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
    println!("Vapor root: {}", inventory.roots.vapor_root.display());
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

    println!("host prerequisites:");
    for requirement in &inventory.host_prerequisites {
        let readiness = match requirement.installed {
            Some(true) => "ready",
            Some(false) => "missing",
            None => "unknown",
        };
        print!("  {}: {readiness}", requirement.provider);
        if let Some(version) = &requirement.version {
            print!(" ({version})");
        }
        if let Some(detail) = &requirement.detail {
            print!(" — {detail}");
        }
        println!();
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
