//! Execution of authored-source registration and workspace commands.

use super::{ShellState, SourceCommand, SourceTemplate, print_warnings};
use crate::{
    diagnostics, discovery::EnvironmentPaths, state::SourceRootKind, workspace::WorkspaceManifest,
};
use std::path::PathBuf;
use vapor_client_protocol::{AuthoringAction, AuthoringResultKind, ClientAction};

pub(super) fn execute_source(command: SourceCommand, state: &mut ShellState) -> Result<(), String> {
    match command {
        SourceCommand::Init {
            template,
            path,
            organization,
            name,
            app_id,
        } => execute_source_init(template, path, organization, name, app_id, state),
        SourceCommand::Status => execute_source_status(state),
        SourceCommand::Open { source } => execute_source_open(&source, state),
        SourceCommand::Close => execute_source_close(state),
        SourceCommand::List => execute_source_list(state),
        SourceCommand::Add { path } => execute_source_add(state, path),
        SourceCommand::Remove { source } => execute_source_remove(state, &source),
        SourceCommand::Sync => {
            let source = state.active_paths()?.source();
            println!("source: {}", source.identity_id());
            println!("  root: {}", source.root().display());
            println!(
                "sync: not yet applied; controlled Git/provider synchronization will attach here"
            );
            println!("hint: inspect source state with `source status`");
            Ok(())
        }
        SourceCommand::External(arguments) => super::execute_installer_group("source", &arguments),
        SourceCommand::Repair { write } => {
            let sources = registered_sources(state)?;
            let installation = vapor_core::VaporInstallation::from_explicit_root(
                state.installation().root().to_path_buf(),
            )
            .map_err(|error| error.to_string())?;
            let path_repair = vapor_core::repair_source_state_paths(&installation, write)
                .map_err(|error| error.to_string())?;
            let superworkspace_repair =
                vapor_core::repair_canonical_superworkspace(&installation, write)
                    .map_err(|error| error.to_string())?;
            let metadata_repair_applicable = state
                .source()
                .is_some_and(|source| source_metadata_repair_applies(source.kind()));
            let metadata_repair = if metadata_repair_applicable {
                let paths = state.active_paths()?;
                let mut client = super::connect_client_service(state)?;
                let (_, result) = super::send_client_action_with_authoring_result(
                    &mut client,
                    ClientAction::Authoring(AuthoringAction::RepairSourceMetadata {
                        workspace_root: paths.source().root().display().to_string(),
                        write_changes: write,
                    }),
                )?;
                match result {
                    Some(AuthoringResultKind::SourceMetadataRepaired {
                        write_changes,
                        actions,
                    }) => Some((write_changes, actions)),
                    _ => {
                        return Err(
                            "Vapor Client service returned an unexpected source repair result"
                                .to_owned(),
                        );
                    }
                }
            } else {
                None
            };
            println!("Source Repair");
            println!();
            println!("Status");
            println!("  Saved sources: {}", sources.len());
            println!(
                "  Canonical Superworkspace: {}",
                if superworkspace_repair.needs_repair {
                    if superworkspace_repair.written {
                        "repointed to selected Vapor root"
                    } else {
                        "repoint available"
                    }
                } else {
                    "aligned with selected Vapor root"
                }
            );
            if superworkspace_repair.needs_repair {
                println!(
                    "    registration: {}",
                    superworkspace_repair.current.as_deref().map_or_else(
                        || "(not registered)".to_owned(),
                        |path| path.display().to_string()
                    )
                );
                println!(
                    "    selected root: {}",
                    superworkspace_repair.selected_root.display()
                );
            }
            if path_repair.changes.is_empty() {
                println!("  Root-relative source paths: already portable");
            } else {
                println!(
                    "  Root-relative source paths: {} {}",
                    path_repair.changes.len(),
                    if path_repair.written {
                        "repaired"
                    } else {
                        "available"
                    }
                );
                for change in &path_repair.changes {
                    println!(
                        "    - {}: {} -> {}",
                        change.field,
                        change.previous.display(),
                        change.repaired.display()
                    );
                }
            }
            if let Some(source) = state.source() {
                println!("  Source project: {}", source.id());
                println!("    root: {}", source.root().display());
                match WorkspaceManifest::load(state.active_paths()?) {
                    Ok(manifest) => {
                        println!("  Registered Vapor projects: {}", manifest.projects().len());
                        print_registered_projects(&manifest);
                    }
                    Err(error) => {
                        println!("  Workspace manifest: invalid");
                        println!("    {error}");
                    }
                }
                if let Some((write_changes, actions)) = &metadata_repair {
                    if actions.is_empty() {
                        println!("  Metadata repairs: none");
                    } else {
                        println!(
                            "  Metadata repairs: {} {}",
                            actions.len(),
                            if *write_changes {
                                "applied"
                            } else {
                                "available"
                            }
                        );
                        for action in actions {
                            println!(
                                "    - [{}] {} -> workshop-id {}",
                                action.section, action.reference_id, action.workshop_id
                            );
                            println!("      manifest: {}", action.manifest);
                        }
                    }
                } else if !metadata_repair_applicable {
                    println!("  Metadata repairs: not applicable to an application root");
                }
            } else {
                println!("  Source project: none open");
            }
            println!();
            println!("Next");
            let repair_pending = (!path_repair.written && !path_repair.changes.is_empty())
                || (superworkspace_repair.needs_repair && !superworkspace_repair.written)
                || metadata_repair
                    .as_ref()
                    .is_some_and(|(write_changes, actions)| !*write_changes && !actions.is_empty());
            if repair_pending {
                println!("  source repair --write");
            } else if state.source().is_some() {
                println!("  source status");
            } else if sources.is_empty() {
                println!("  source open /path/to/source");
            } else {
                println!("  source list");
            }
            Ok(())
        }
        SourceCommand::RelocateHome { path, write } => {
            let installation = vapor_core::VaporInstallation::from_explicit_root(
                state.installation().root().to_path_buf(),
            )
            .map_err(|error| error.to_string())?;
            let report = vapor_core::source::migrate_source_home(&installation, &path, write)
                .map_err(|error| error.to_string())?;
            println!("Source Home Migration");
            println!();
            println!("  existing home: {}", report.source_home.display());
            println!("  managed home:  {}", report.destination.display());
            println!("  registered sources: {}", report.registered_sources);
            if let Some(superworkspace) = &report.superworkspace_repoint {
                println!(
                    "  Superworkspace {}: {}",
                    if write {
                        "repointed to"
                    } else {
                        "would repoint to"
                    },
                    superworkspace.display()
                );
            }
            if report.timestamps_reconciled > 0 {
                println!(
                    "  matching file timestamps {}: {}",
                    if write { "restored" } else { "would restore" },
                    report.timestamps_reconciled
                );
            }
            if report.already_migrated {
                if report.written {
                    if report.superworkspace_repoint.is_some() && report.timestamps_reconciled > 0 {
                        println!(
                            "  result: already registered; root state and matching file timestamps updated"
                        );
                    } else if report.superworkspace_repoint.is_some() {
                        println!(
                            "  result: already registered; Superworkspace registration repointed"
                        );
                    } else {
                        println!("  result: already registered; matching file timestamps restored");
                    }
                } else if report.timestamps_reconciled > 0
                    || report.superworkspace_repoint.is_some()
                {
                    println!("  result: preview only; no files or registrations changed");
                } else {
                    println!(
                        "  result: already registered under the selected root; no files changed"
                    );
                }
                println!("  old home: retained; changes made there are not merged");
            } else if report.written {
                println!("  result: copied, verified, and repointed");
                println!("  original: retained as a fallback");
            } else {
                println!("  result: preview only; no files or registrations changed");
                println!(
                    "  apply with: source relocate-home \"{}\" --write",
                    path.display()
                );
            }
            Ok(())
        }
    }
}

fn execute_source_init(
    template: SourceTemplate,
    path: PathBuf,
    organization: String,
    name: String,
    app_id: Option<u32>,
    state: &mut ShellState,
) -> Result<(), String> {
    let target = if path.is_absolute() {
        path
    } else if let Ok(current) = state.current_dir() {
        current.join(path)
    } else {
        std::env::current_dir()
            .map_err(|error| format!("failed to read invocation directory: {error}"))?
            .join(path)
    };
    let (root, workspace_id, packagepack_id) = match template {
        SourceTemplate::BasicContent => {
            let mut client = super::connect_client_service(state)?;
            let (_, result) = super::send_client_action_with_authoring_result(
                &mut client,
                ClientAction::Authoring(AuthoringAction::InitializeSourceWorkspace {
                    path: target.display().to_string(),
                    organization,
                    name,
                    app_id,
                }),
            )?;
            match result {
                Some(AuthoringResultKind::SourceWorkspaceCreated {
                    root,
                    workspace_id,
                    packagepack_id,
                    ..
                }) => (PathBuf::from(root), workspace_id, packagepack_id),
                _ => {
                    return Err(
                        "Vapor Client service returned an unexpected workspace result".to_owned(),
                    );
                }
            }
        }
    };
    let paths =
        EnvironmentPaths::from_installation_and_source_path(state.installation().clone(), &root)?;
    let name = source_name(paths.source().identity_id()).to_owned();
    let id = paths.source().identity_id().to_owned();
    let root = paths.source().root().to_path_buf();
    print_warnings(state.open_paths(paths)?);
    diagnostics::record_source_context(state.source());
    report_rustrover_reconciliation(state, &root);

    println!("Source Created");
    println!();
    println!("Status");
    println!("  Template: basic-content");
    println!("  Source project: {name}");
    println!("    id: {id}");
    println!("    root: {}", root.display());
    println!("  Workspace: {workspace_id}");
    println!("  Packagepack: {packagepack_id}");
    println!();
    println!("Next");
    println!("  content validate");
    println!();
    println!("Then");
    println!("  content deploy {packagepack_id} --select");
    Ok(())
}

fn execute_source_status(state: &ShellState) -> Result<(), String> {
    let sources = registered_sources(state)?;
    println!("Source Status");
    println!();
    println!("Status");
    if let Some(source) = state.source() {
        println!("  Source project: open");
        println!("    id: {}", source.id());
        println!("    root: {}", source.root().display());
        println!("    current: {}", state.current_dir()?.display());
        match WorkspaceManifest::load(state.active_paths()?) {
            Ok(manifest) => {
                println!("  Cargo workspaces: {}", manifest.cargo_projects().len());
                println!("  Registered Vapor projects: {}", manifest.projects().len());
                print_registered_projects(&manifest);
            }
            Err(error) => {
                println!("  Workspace manifest: invalid");
                println!("    {error}");
            }
        }
    } else {
        println!("  Source project: none open");
    }
    println!("  Saved sources: {}", sources.len());
    println!();
    println!("Next");
    if state.source().is_some() {
        println!("  metadata");
    } else if sources.is_empty() {
        println!("  source open /path/to/source");
    } else {
        println!("  source list");
    }
    Ok(())
}

fn print_registered_projects(manifest: &WorkspaceManifest) {
    for project in manifest.projects() {
        println!("    - {} ({})", project.id(), project.kind());
        println!("      path: {}", project.path().display());
    }
}

fn source_metadata_repair_applies(kind: SourceRootKind) -> bool {
    kind == SourceRootKind::Workspace
}

fn execute_source_open(source: &str, state: &mut ShellState) -> Result<(), String> {
    let path = resolve_source_target(state, source)?;
    let paths =
        EnvironmentPaths::from_installation_and_source_path(state.installation().clone(), &path)?;
    apply_source_action(
        state,
        AuthoringAction::OpenSource {
            root: paths.source().root().display().to_string(),
        },
    )?;
    let name = source_name(paths.source().identity_id()).to_owned();
    let id = paths.source().identity_id().to_owned();
    let root = paths.source().root().to_path_buf();
    print_warnings(state.open_paths(paths)?);
    diagnostics::record_source_context(state.source());
    report_rustrover_reconciliation(state, &root);
    println!("Source Opened");
    println!();
    println!("Status");
    println!("  Source project: {name}");
    println!("    id: {id}");
    println!("    root: {}", root.display());
    println!();
    println!("Next");
    println!("  metadata");
    println!();
    println!("Then");
    println!("  validate");
    Ok(())
}

fn execute_source_close(state: &mut ShellState) -> Result<(), String> {
    apply_source_action(state, AuthoringAction::CloseSource)?;
    state.close_source();
    diagnostics::record_source_context(state.source());
    println!("Source Closed");
    println!();
    println!("Next");
    println!("  source list");
    Ok(())
}

fn execute_source_list(state: &ShellState) -> Result<(), String> {
    let sources = registered_sources(state)?;
    println!("Saved Sources");
    println!();
    if sources.is_empty() {
        println!("Status");
        println!("  Saved sources: none");
        println!();
        println!("Next");
        println!("  source open /path/to/source");
    } else {
        println!("Status");
        for root in sources {
            let identity = EnvironmentPaths::from_installation_and_source_path(
                state.installation().clone(),
                std::path::Path::new(&root),
            )
            .map(|paths| paths.source().identity_id().to_owned())
            .unwrap_or_else(|_| "unavailable source".to_owned());
            println!("  {}", source_name(&identity));
            println!("    id: {identity}");
            println!("    root: {root}");
        }
        println!();
        println!("Next");
        println!("  source open NAME");
    }
    Ok(())
}

fn execute_source_add(state: &ShellState, path: Option<PathBuf>) -> Result<(), String> {
    let path = path.unwrap_or(
        std::env::current_dir()
            .map_err(|error| format!("failed to read the invocation directory: {error}"))?,
    );
    let paths =
        EnvironmentPaths::from_installation_and_source_path(state.installation().clone(), &path)?;
    let name = source_name(paths.source().identity_id());
    let id = paths.source().identity_id().to_owned();
    let root = paths.source().root().to_path_buf();
    apply_source_action(
        state,
        AuthoringAction::RememberSource {
            root: root.display().to_string(),
        },
    )?;
    report_rustrover_reconciliation(state, &root);
    println!("Source Saved");
    println!();
    println!("Status");
    println!("  Source project: {name}");
    println!("    id: {id}");
    println!("    root: {}", root.display());
    println!();
    println!("Next");
    println!("  source open {name}");
    Ok(())
}

fn execute_source_remove(state: &ShellState, source: &str) -> Result<(), String> {
    let root = resolve_source_target(state, source)?;
    apply_source_action(
        state,
        AuthoringAction::ForgetSource {
            root: root.display().to_string(),
        },
    )?;
    println!("Forgot source: {}", root.display());
    Ok(())
}

fn apply_source_action(state: &ShellState, action: AuthoringAction) -> Result<(), String> {
    let mut client = super::connect_client_service(state)?;
    let (_, result) = super::send_client_action_with_authoring_result(
        &mut client,
        ClientAction::Authoring(action),
    )?;
    if !matches!(result, Some(AuthoringResultKind::RegisteredSources { .. })) {
        return Err("Vapor Client service returned an unexpected source result".to_owned());
    }
    Ok(())
}

/// Keep RustRover's project-local model current when Vapor learns about a
/// source. IDE synchronization is opportunistic: registering or opening a
/// source remains successful if RustRover configuration cannot be updated.
fn report_rustrover_reconciliation(state: &ShellState, source_root: &std::path::Path) {
    let result = vapor_core::VaporInstallation::from_explicit_root(
        state.installation().root().to_path_buf(),
    )
    .map_err(|error| error.to_string())
    .and_then(|installation| {
        vapor_core::reconcile_existing_development_environment_for(&installation, source_root)
            .map_err(|error| error.to_string())
    });

    match result {
        Ok(changed) if !changed.is_empty() => {
            println!("RustRover project configuration updated:");
            for path in changed {
                println!("  {}", path.display());
            }
        }
        Ok(_) => {}
        Err(error) => eprintln!(
            "warning: source is ready, but RustRover project configuration could not be reconciled: {error}"
        ),
    }
}

fn registered_sources(state: &ShellState) -> Result<Vec<String>, String> {
    let mut client = super::connect_client_service(state)?;
    let (_, result) = super::send_client_action_with_authoring_result(
        &mut client,
        ClientAction::Authoring(AuthoringAction::ListRegisteredSources),
    )?;
    match result {
        Some(AuthoringResultKind::RegisteredSources { roots, .. }) => Ok(roots),
        _ => Err("Vapor Client service did not return registered sources".to_owned()),
    }
}

fn resolve_source_target(state: &ShellState, source: &str) -> Result<PathBuf, String> {
    let candidate = PathBuf::from(source);
    if candidate.exists() || source.contains('/') || source.contains('\\') || source == "." {
        return Ok(candidate);
    }
    let sources = registered_sources(state)?;
    let mut identities = Vec::with_capacity(sources.len());
    for root in sources {
        let Ok(paths) = EnvironmentPaths::from_installation_and_source_path(
            state.installation().clone(),
            std::path::Path::new(&root),
        ) else {
            continue;
        };
        identities.push((root, paths.source().identity_id().to_owned()));
    }
    if let Some(root) = resolve_registered_source_match(source, &identities)? {
        return Ok(root);
    }
    Err(format!(
        "unknown Vapor source '{source}'\nhelp: add it with `vapor source add PATH`, or open by path"
    ))
}

fn resolve_registered_source_match(
    source: &str,
    registered: &[(String, String)],
) -> Result<Option<PathBuf>, String> {
    let mut roots = registered
        .iter()
        .filter(|(_, identity)| identity == source || source_name(identity) == source)
        .map(|(root, _)| root.as_str())
        .collect::<Vec<_>>();
    roots.sort_unstable();
    roots.dedup();

    match roots.as_slice() {
        [] => Ok(None),
        [root] => Ok(Some(PathBuf::from(root))),
        _ => Err(format!(
            "Vapor source '{source}' matches multiple saved sources\nhelp: open one by path with `source open PATH`\n{}",
            roots
                .iter()
                .map(|root| format!("  {root}"))
                .collect::<Vec<_>>()
                .join("\n")
        )),
    }
}

fn source_name(identity: &str) -> &str {
    identity.rsplit('/').next().unwrap_or(identity)
}

#[cfg(test)]
mod tests {
    use super::{resolve_registered_source_match, source_metadata_repair_applies};
    use crate::state::SourceRootKind;
    use std::path::PathBuf;

    #[test]
    fn resolves_a_unique_registered_source_name() {
        let sources = vec![
            (
                "/home/user/Vapor/sources/Vapor-CLI".to_owned(),
                "ghf-studios/vapor-cli".to_owned(),
            ),
            (
                "/home/user/Vapor/sources/Loo-Cast".to_owned(),
                "ghf-studios/loo-cast".to_owned(),
            ),
        ];

        let resolved = resolve_registered_source_match("vapor-cli", &sources)
            .expect("unique source name resolves")
            .expect("source exists");

        assert_eq!(
            resolved,
            PathBuf::from("/home/user/Vapor/sources/Vapor-CLI")
        );
    }

    #[test]
    fn rejects_ambiguous_source_name_and_lists_paths() {
        let sources = vec![
            (
                "/home/user/Vapor/sources/Loo-Cast".to_owned(),
                "ghf-studios/loo-cast".to_owned(),
            ),
            (
                "/home/user/Vapor/sources/Vapor-Client".to_owned(),
                "ghf-studios/loo-cast".to_owned(),
            ),
        ];

        let error = resolve_registered_source_match("loo-cast", &sources)
            .expect_err("duplicate identity must be disambiguated by path");

        assert!(error.contains("/home/user/Vapor/sources/Loo-Cast"));
        assert!(error.contains("/home/user/Vapor/sources/Vapor-Client"));
        assert!(error.contains("source open PATH"));
    }

    #[test]
    fn source_metadata_repair_only_applies_to_workspaces() {
        assert!(!source_metadata_repair_applies(SourceRootKind::Root));
        assert!(source_metadata_repair_applies(SourceRootKind::Workspace));
    }
}

pub(crate) fn active_source_root(state: &ShellState) -> Result<Option<PathBuf>, String> {
    if let Some(root) = std::env::var_os("VAPOR_WORKSPACE").filter(|value| !value.is_empty()) {
        return Ok(Some(PathBuf::from(root)));
    }
    let mut client = super::connect_client_service(state)?;
    crate::diagnostics::event(
        "source context: requesting registered-source selection from service",
    );
    let (_, result) = super::send_client_action_with_authoring_result(
        &mut client,
        ClientAction::Authoring(AuthoringAction::ListRegisteredSources),
    )?;
    match result {
        Some(AuthoringResultKind::RegisteredSources { active, .. }) => {
            crate::diagnostics::event(format!(
                "source context: service returned active source: {}",
                active.as_deref().unwrap_or("none")
            ));
            Ok(active.map(PathBuf::from))
        }
        _ => Err("Vapor Client service did not return the active source".to_owned()),
    }
}
