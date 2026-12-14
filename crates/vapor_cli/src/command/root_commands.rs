//! Execution of application-root build, deployment, packaging, and publishing.

mod candidate;
mod release_package;

use super::client_commands::{
    connect_client_service, print_service_operation_message, send_client_action,
};
use super::content_commands::open_workspace_in_service;
use super::{
    RootCommand, ShellState, StandalonePackagePlatform, resolve_publish_runtime_targets,
    resolve_runtime_targets,
};
use crate::{
    app_local_tools::AppToolRequirement,
    distribution::StageOptions,
    metadata::{ResolvedMetadata, ValidationPlan},
    workflow::CargoWorkflow,
    workspace::WorkspaceManifest,
};
use std::{
    path::Path,
    time::{Duration, Instant},
};
use vapor_client_protocol::{ClientAction, ClientEvent, ProtocolFrame, PublishingAction};

pub(super) fn execute_standalone_stage_from_source(
    command: &RootCommand,
    source_root: &Path,
) -> Result<(), String> {
    let RootCommand::StageStandalone {
        target,
        release_targets,
        host_only,
    } = command
    else {
        return Err("standalone release staging requires `root stage-standalone`".to_owned());
    };
    let workspace_manifest = WorkspaceManifest::load_from_source_root(source_root)?;
    let targets =
        super::resolve_runtime_targets(&workspace_manifest, target, *release_targets, *host_only)?;
    let (staged_root, promoted) =
        vapor_client_provider::standalone_release::stage_standalone_release(
            source_root,
            &workspace_manifest,
            &targets,
        )?;
    println!(
        "Staged {promoted} release artifact(s) for [{}] at {}.",
        targets.join(", "),
        staged_root.display()
    );
    println!(
        "This did not deploy into an App Instance. Package the staged root with `vapor root package-standalone`."
    );
    Ok(())
}

pub(super) fn execute_standalone_package(command: &RootCommand) -> Result<(), String> {
    let RootCommand::PackageStandalone {
        source_root,
        stage_root,
        platform,
        version,
        output,
    } = command
    else {
        return Err("standalone archive packaging requires `root package-standalone`".into());
    };
    package_standalone(source_root, stage_root, *platform, version, output)
}

pub(super) fn execute_release_candidate_package(command: &RootCommand) -> Result<(), String> {
    let RootCommand::PackageReleaseCandidate {
        source_root,
        linux_stage_root,
        windows_stage_root,
        platform_source_root,
        openssh_root,
        bootstrap_versions,
        output_dir,
    } = command
    else {
        return Err("paired release packaging requires `root package-release-candidate`".into());
    };
    release_package::package_release_candidate(
        source_root,
        linux_stage_root,
        windows_stage_root,
        platform_source_root,
        openssh_root,
        bootstrap_versions,
        output_dir,
    )
}

fn package_standalone(
    source_root: &Path,
    stage_root: &Path,
    platform: StandalonePackagePlatform,
    version: &str,
    output: &Path,
) -> Result<(), String> {
    let platform = match platform {
        StandalonePackagePlatform::LinuxX86_64 => {
            vapor_core::standalone_package::StandalonePlatform::LinuxX86_64
        }
        StandalonePackagePlatform::WindowsX86_64 => {
            vapor_core::standalone_package::StandalonePlatform::WindowsX86_64
        }
    };
    let app_manifest = source_root.join("Standalone-App.vapor.toml");
    let home_marker = source_root.join("release/Vapor-Home.toml");
    let archive = vapor_core::standalone_package::package_standalone_archive(
        stage_root,
        &app_manifest,
        &home_marker,
        platform,
        version,
        output,
    )
    .map_err(|error| error.to_string())?;
    println!(
        "Prepared {} archive at {}.",
        platform.archive_name(),
        archive.path.display()
    );
    println!("size: {} bytes", archive.size);
    println!("SHA-256: {}", archive.sha256);
    Ok(())
}

pub(super) fn execute_root(command: RootCommand, state: &ShellState) -> Result<(), String> {
    let metadata = ResolvedMetadata::resolve(state);
    match command {
        RootCommand::PackageStandalone {
            source_root,
            stage_root,
            platform,
            version,
            output,
        } => package_standalone(&source_root, &stage_root, platform, &version, &output)?,
        candidate @ RootCommand::PackageReleaseCandidate { .. } => {
            execute_release_candidate_package(&candidate)?;
        }
        RootCommand::Candidate {
            version,
            submit,
            submit_existing,
        } => {
            let paths = state.active_paths()?;
            let source = paths.source().root();
            let output = candidate::output_root(&state.installation().vapor_root())?;
            if let Some(directory) = submit_existing {
                candidate::resume(source, &output, &directory)?;
            } else {
                let version = version.ok_or("candidate creation requires --version")?;
                let identity = candidate::preflight(source, &version)?;
                execute_root(
                    RootCommand::Build {
                        project: None,
                        release: true,
                        target: candidate::targets(),
                        release_targets: false,
                        host_only: false,
                    },
                    state,
                )?;
                // Recheck provenance after compilation before accepting its output.
                candidate::ensure_identity(source, &identity)?;
                let manifest = metadata.workspace_manifest()?;
                let (stage, _) =
                    vapor_client_provider::standalone_release::stage_standalone_release(
                        source,
                        manifest,
                        &candidate::targets(),
                    )?;
                candidate::finish(source, &output, &stage, &identity, submit)?;
            }
        }
        RootCommand::PublishCandidate {
            candidate_tag,
            validation_run_id,
        } => {
            candidate::publish_validated_candidate(
                &candidate_tag,
                validation_run_id,
                candidate::run_gh,
            )?;
        }
        RootCommand::Build {
            project,
            release,
            target,
            release_targets,
            host_only,
        } => {
            metadata.validate(
                &ValidationPlan::new("build the Vapor application")
                    .app_local_tools(&[AppToolRequirement::Rust])
                    .workspace(),
            )?;
            let workspace_manifest = metadata.workspace_manifest()?;
            let targets =
                resolve_runtime_targets(workspace_manifest, &target, release_targets, host_only)?;
            let workflow = if release {
                CargoWorkflow::BuildRelease
            } else {
                CargoWorkflow::Build
            };
            let selection = project.map_or(
                vapor_client_protocol::WorkspaceProjectSelection::Installable,
                vapor_client_protocol::WorkspaceProjectSelection::Named,
            );
            run_root_workflow_targets(state, workflow, &targets, selection)?;
            println!(
                "hint: deploy built app outputs with `root deploy`, package with `root package`, or publish with `root publish`"
            );
        }
        RootCommand::StageStandalone {
            target,
            release_targets,
            host_only,
        } => {
            metadata
                .validate(&ValidationPlan::new("stage a standalone Vapor release").workspace())?;
            let workspace_manifest = metadata.workspace_manifest()?;
            let targets =
                resolve_runtime_targets(workspace_manifest, &target, release_targets, host_only)?;
            let active_paths = state.active_paths()?;
            let (staged_root, promoted) =
                vapor_client_provider::standalone_release::stage_standalone_release(
                    active_paths.source().root(),
                    workspace_manifest,
                    &targets,
                )?;
            println!(
                "Staged {promoted} release artifact(s) for [{}] at {}.",
                targets.join(", "),
                staged_root.display()
            );
            println!(
                "This did not deploy into the active app root. Package the staged root with `vapor root package-standalone`."
            );
        }
        RootCommand::Deploy {
            skip_docs,
            release,
            target,
            release_targets,
            host_only,
        } => {
            metadata.validate(
                &ValidationPlan::new("deploy the Vapor application locally")
                    .app_local_tools(&[AppToolRequirement::Rust])
                    .workspace(),
            )?;
            let workspace_manifest = metadata.workspace_manifest()?;
            let targets =
                resolve_runtime_targets(workspace_manifest, &target, release_targets, host_only)?;
            let mut client = connect_client_service(state)?;
            open_workspace_in_service(&mut client, state)?;
            let event = send_client_action(
                &mut client,
                ClientAction::Workspace(
                    vapor_client_protocol::WorkspaceAction::DeployApplication {
                        target_triples: targets.clone(),
                        skip_documentation: skip_docs,
                        release,
                    },
                ),
            )?
            .ok_or_else(|| {
                "Vapor Client accepted application deployment without returning its completion"
                    .to_owned()
            })?;
            print_service_operation_message(Some(event));
            if metadata.distribution_manifest().is_ok() {
                println!(
                    "hint: package with `root package` or review Steam publication with `root publish --dry-run`"
                );
            } else {
                println!(
                    "hint: Vapor standalone releases are independent; Steam publication requires a valid depot policy on the selected source"
                );
            }
        }
        RootCommand::Package {
            target,
            release_targets,
            host_only,
        } => {
            metadata.validate(&ValidationPlan::new("package the Vapor application").workspace())?;
            let targets = resolve_runtime_targets(
                metadata.workspace_manifest()?,
                &target,
                release_targets,
                host_only,
            )?;
            let mut client = connect_client_service(state)?;
            open_workspace_in_service(&mut client, state)?;
            let event = send_client_action(
                &mut client,
                ClientAction::Workspace(
                    vapor_client_protocol::WorkspaceAction::PackageApplication {
                        target_triples: targets,
                    },
                ),
            )?
            .ok_or_else(|| {
                "Vapor Client accepted application packaging without returning its completion"
                    .to_owned()
            })?;
            print_service_operation_message(Some(event));
            if metadata.distribution_manifest().is_ok() {
                println!(
                    "hint: this stages standalone bundles and declared Steam depots; `root publish --dry-run` previews the Steam upload"
                );
            } else {
                println!(
                    "hint: this source has no valid Steam depot policy; Vapor standalone releases are handled independently"
                );
            }
        }
        RootCommand::Publish {
            account,
            branch,
            target,
            release_targets,
            host_only,
            description,
            dry_run,
            yes,
        } => {
            if !dry_run && !yes {
                return Err(
                    "real app publication requires --yes after reviewing a dry-run plan".to_owned(),
                );
            }
            if !dry_run && account.as_deref().is_none_or(str::is_empty) {
                return Err(
                    "real app publication requires --account ACCOUNT after reviewing --dry-run"
                        .to_owned(),
                );
            }
            let tool_requirements = if dry_run {
                Vec::new()
            } else {
                vec![AppToolRequirement::SteamCmd]
            };
            metadata.validate(
                &ValidationPlan::new("publish manifest-declared application content")
                    .app_local_tools(&tool_requirements)
                    .workspace()
                    .distribution(),
            )?;
            let targets = resolve_publish_runtime_targets(
                metadata.workspace_manifest()?,
                &target,
                release_targets,
                host_only,
                dry_run,
                "app publication",
            )?;
            let stage_options = StageOptions::runtime().with_runtime_targets(targets.clone());
            let mut client = connect_client_service(state)?;
            crate::diagnostics::event("application release: opening selected source workspace");
            open_workspace_in_service(&mut client, state)?;
            crate::diagnostics::event(
                "application release: source workspace opened; requesting manifest staging",
            );
            let stage_event = send_client_action(
                &mut client,
                ClientAction::Publishing(PublishingAction::StageApplication {
                    account: account.clone().unwrap_or_else(|| "dry-run".to_owned()),
                    branch: branch.clone(),
                    description: description.clone(),
                    runtime_targets: targets.clone(),
                }),
            )?
            .ok_or_else(|| {
                "Vapor Client accepted application release staging without returning its completion"
                    .to_owned()
            })?;
            crate::diagnostics::event(format!(
                "root publish: release stage operation {} completed; awaiting its review snapshot",
                stage_event.id
            ));
            let review = wait_for_application_release_review(&mut client, &stage_event.id)?;
            print_service_operation_message(Some(stage_event));
            println!("payload: manifest-declared application content");
            println!(
                "ABI targets: {}",
                stage_options.runtime_targets().join(", ")
            );
            println!("app id: {}", review.app_id);
            println!("depot ids: {}", display_depot_ids(&review.depot_ids));
            println!("staged files: {}", review.files);
            println!("payload fingerprint: {}", review.fingerprint);
            println!("SteamPipe build script: {}", review.build_script);
            if dry_run {
                println!(
                    "hint: review the staged content, then run `root publish --account ACCOUNT --yes`"
                );
            } else {
                let confirmation =
                    format!("PUBLISH APPLICATION {} TO {}", review.app_id, review.branch);
                let event = send_client_action(
                    &mut client,
                    ClientAction::Publishing(PublishingAction::PublishApplication {
                        review_id: review.review_id,
                        confirmation,
                    }),
                )?;
                print_service_operation_message(event);
                println!("hint: Steam accepted the app upload; verify the target beta branch");
            }
        }
    }
    Ok(())
}

fn display_depot_ids(depot_ids: &[u32]) -> String {
    depot_ids
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn wait_for_application_release_review(
    client: &mut vapor_client::Client,
    operation_id: &str,
) -> Result<vapor_client_protocol::ApplicationReleaseSnapshot, String> {
    const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(5);
    let deadline = Instant::now() + SNAPSHOT_TIMEOUT;
    loop {
        if let Some(review) = client
            .latest_snapshot()
            .application_release
            .as_ref()
            .filter(|review| review.review_id == operation_id && review.planned)
        {
            return Ok(review.clone());
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(
                "Vapor Client completed release staging without returning its review snapshot"
                    .to_owned(),
            );
        }
        match client
            .recv_timeout(remaining)
            .map_err(|error| error.to_string())?
        {
            ProtocolFrame::Event(ClientEvent::ProtocolError(error)) => return Err(error.message),
            ProtocolFrame::Event(_) | ProtocolFrame::Response(_) => {}
            _ => {
                return Err(
                    "Vapor Client sent an unexpected frame while returning the release review"
                        .to_owned(),
                );
            }
        }
    }
}

fn run_root_workflow_targets(
    state: &ShellState,
    workflow: CargoWorkflow,
    targets: &[String],
    selection: vapor_client_protocol::WorkspaceProjectSelection,
) -> Result<(), String> {
    super::execute_workspace_tool(state, workflow, selection, targets).map(|_| ())
}
