//! Public command vocabulary accepted by Vapor CLI and its shell.

use crate::{metadata::MetadataFormat, workflow::ProjectSelection};
use clap::{Parser, Subcommand, ValueEnum};
use std::{ffi::OsString, path::PathBuf};

#[derive(Debug, Parser)]
#[command(
    name = "vapor",
    bin_name = "vapor",
    after_help = "Run `help COMMAND` for details on one command group.\nNormal play launches the persistently selected composition; `launch default` is retained as a compatibility alias. Developer work starts with script-prepared tooling, then `source open SOURCE`. Use `branch status` to inspect branches across the Vapor Superworkspace."
)]
/// Commands accepted by the Vapor shell and its narrow host facades.
pub enum ShellCommand {
    /// Launch a playable Vapor composition.
    Launch {
        /// Run the nearest workspace's default source configuration from the
        /// current directory.
        #[arg(long)]
        current_workspace: bool,
        /// Mark this local development run as a profiling session.
        /// This starts telemetry session capture; use the Devtools/Tracy UI for analysis.
        #[arg(long)]
        profiling: bool,
        /// Installed composition to launch. Omit to launch the persistent selection.
        #[command(subcommand)]
        command: Option<LaunchCommand>,
    },

    /// Install, verify, repair, update, or launch a playable composition through the Client service.
    Composition {
        /// Composition lifecycle operation.
        #[command(subcommand)]
        command: CompositionCommand,
    },

    /// View and advance the shared Player and Developer tutorial journeys.
    Journey {
        /// Journey progress operation.
        #[command(subcommand)]
        command: JourneyCommand,
    },

    /// Manage Vapor's standalone app installation and releases.
    App {
        /// App lifecycle operation.
        #[command(subcommand)]
        command: AppCommand,
    },
    /// Build and locally deploy the Vapor Client workspace from source.
    Client {
        /// Client operation.
        #[command(subcommand)]
        command: ClientCommand,
    },

    /// Open, index, inspect, sync, or repair authored source roots.
    Source {
        /// Source operation.
        #[command(subcommand)]
        command: SourceCommand,
    },

    /// Inspect branches across Vapor's registered Superworkspace.
    Branch {
        /// Branch overview operation.
        #[command(subcommand)]
        command: BranchCommand,
    },

    /// Print the standalone Vapor home.
    Installation,

    /// Inspect Vapor storage and remove explicitly reviewed generated data.
    Cleanup {
        /// Selected storage read or write operation.
        #[command(subcommand)]
        command: CleanupCommand,
    },

    /// Print the directory containing the running Vapor shell binary.
    Binaries,

    /// Print the installation's conventional library directory, when present.
    Libraries,

    /// Show resolved source, installation, setup, and Cargo metadata.
    Metadata {
        /// Output representation for people or automation.
        #[arg(long, value_enum, default_value_t)]
        format: MetadataFormat,
    },

    /// Format Cargo workspaces through app-local Rust/Cargo.
    Fmt {
        /// Cargo workspace name to format, or `all`.
        #[arg(long, value_name = "PROJECT", default_value = "all")]
        project: ProjectSelection,
    },

    /// Check Cargo workspaces through app-local Rust/Cargo.
    Check {
        /// Cargo workspace name to check, or `all`.
        #[arg(long, value_name = "PROJECT", default_value = "all")]
        project: ProjectSelection,
    },

    /// Test Cargo workspaces through app-local Rust/Cargo.
    Test {
        /// Cargo workspace name to test, or `all`.
        #[arg(long, value_name = "PROJECT", default_value = "all")]
        project: ProjectSelection,
    },

    /// Build Cargo workspaces through app-local Rust/Cargo.
    Build {
        /// Cargo workspace name to build, or `all`.
        #[arg(long, value_name = "PROJECT", default_value = "all")]
        project: ProjectSelection,
    },

    /// Refresh Cargo.lock through Vapor-managed Cargo using only the local cache.
    ResolveLockfile {
        /// Cargo workspace name to refresh, or `all`.
        #[arg(long, value_name = "PROJECT", default_value = "all")]
        project: ProjectSelection,
    },

    /// Clear the active workspace's Vapor-managed development build caches.
    Clean,

    /// Run formatting, checking, tests, Clippy, and Rustdoc.
    Validate {
        /// Cargo workspace name to validate, or `all`.
        #[arg(long, value_name = "PROJECT", default_value = "all")]
        project: ProjectSelection,
    },

    /// Build, locate, or open installed documentation.
    Docs {
        /// Documentation operation.
        #[command(subcommand)]
        command: DocsCommand,
    },

    /// Inspect or repair project-local IDE settings.
    Ide {
        /// IDE setup operation.
        #[command(subcommand)]
        command: IdeCommand,
    },

    /// Create or manage Vapor's source workspace.
    Workspace {
        /// Superworkspace lifecycle operation.
        #[command(subcommand)]
        command: WorkspaceCommand,
    },
    /// Build, package, or publish the application/depot root.
    Root {
        /// Root application operation.
        #[command(subcommand)]
        command: RootCommand,
    },

    /// Prepare a local Vapor-managed Cargo snapshot candidate for measurement.
    Snapshot {
        /// Local snapshot operation.
        #[command(subcommand)]
        command: SnapshotCommand,
    },

    /// Inspect or operate on typed Workshop/content nodes.
    Content {
        /// Content operation.
        #[command(subcommand)]
        command: ContentCommand,
    },

    /// Run a source-controlled sequence of Vapor commands.
    Script {
        /// Script operation.
        #[command(subcommand)]
        command: ScriptCommand,
    },

    /// Run a task declared in a repository's `tasks` directory.
    Task {
        /// Repository task operation.
        #[command(subcommand)]
        command: TaskCommand,
    },

    /// Inspect or link external developer providers.
    Provider {
        /// Provider operation.
        #[command(subcommand)]
        command: ProviderCommand,
    },

    /// Request temporary SSH access to the Vapor Platform host.
    Platform {
        /// Platform operation.
        #[command(subcommand)]
        command: PlatformCommand,
    },

    /// Manage setup lifecycle actions and portable setup profiles.
    Setup {
        /// Setup profile operation.
        #[command(subcommand)]
        command: SetupCommand,
    },

    /// Open or inspect tools managed by the pinned Vapor toolchain.
    Toolchain {
        /// Toolchain operation.
        #[command(subcommand)]
        command: ToolchainCommand,
    },

    /// Author workspaces and content, and manage SDK release operations.
    Sdk {
        /// Arguments accepted by the SDK command surface.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<std::ffi::OsString>,
    },

    /// Inspect or ship private-test launch diagnostics.
    Diagnostics {
        /// Diagnostics operation.
        #[command(subcommand)]
        command: DiagnosticsCommand,
    },

    /// Exit the Vapor sub-shell.
    #[command(alias = "quit")]
    Exit,
}

impl ShellCommand {
    /// Whether this command needs the remembered source selection restored
    /// before it runs. Installation, provider maintenance, and SDK commands are
    /// deliberately usable without a running Vapor Client service.
    pub fn requires_saved_source_context(&self) -> bool {
        if matches!(
            self,
            Self::Task {
                command: TaskCommand::Run {
                    workspace: Some(_),
                    ..
                } | TaskCommand::List { workspace: Some(_) },
            }
        ) {
            return false;
        }
        !matches!(
            self,
            Self::Installation
                | Self::Binaries
                | Self::Libraries
                | Self::Provider { .. }
                | Self::Branch { .. }
                | Self::Setup { .. }
                | Self::Sdk { .. }
                | Self::Diagnostics { .. }
        )
    }
}

/// Playable launch targets.
#[derive(Debug, Subcommand)]
pub enum LaunchCommand {
    /// Compatibility alias for launching the persistent selection.
    Default,
    /// Launch the composition selected in Studio through Client.
    Selected,
    /// Launch the immutable default Packagepack shipped with this Steam app.
    BundledDefault,
}

/// Read the canonical Vapor storage inventory or delete one listed item.
#[derive(Debug, Subcommand, Clone)]
pub enum CleanupCommand {
    /// List storage areas and cleanup candidates.
    List {
        /// Emit structured JSON for other Vapor tools.
        #[arg(long)]
        json: bool,
    },
    /// Inspect one exact candidate ID from `cleanup list` without changing files.
    Inspect {
        /// Exact candidate ID printed by `cleanup list`.
        id: String,
    },
    /// Remove one exact candidate ID from `cleanup list`.
    Remove {
        /// Exact candidate ID printed by `cleanup list`.
        id: String,
        /// Byte count shown during review. Removal is refused if it has changed.
        #[arg(long, required = true)]
        expected_bytes: u64,
        /// Exact phrase `DELETE <ID>` shown by `cleanup inspect`.
        #[arg(long, required = true)]
        confirm: String,
    },
}

#[derive(Debug, Subcommand)]
/// Operations on an installed playable composition through the shared service.
pub enum CompositionCommand {
    /// List compositions and their local installation state from the shared service.
    List,
    /// Select the composition Steam Play will launch.
    Select {
        /// Existing composition ID shown by `composition list`.
        composition_id: String,
    },
    /// Install the composition's exact resolved content graph.
    Install {
        /// ID shown by the composition list in Studio.
        composition_id: String,
    },
    /// Verify the installed content graph and executable.
    Verify {
        /// ID shown by the composition list in Studio.
        composition_id: String,
    },
    /// Repair the composition's installed content graph.
    Repair {
        /// ID shown by the composition list in Studio.
        composition_id: String,
    },
    /// Update the composition from its selected source or Workshop content.
    Update {
        /// ID shown by the composition list in Studio.
        composition_id: String,
    },
    /// Launch the installed composition and wait for it to exit.
    Launch {
        /// ID shown by the composition list in Studio.
        composition_id: String,
    },
}

impl CompositionCommand {
    /// Return the selected composition identity.
    pub fn composition_id(&self) -> Option<&str> {
        match self {
            Self::List => None,
            Self::Install { composition_id }
            | Self::Select { composition_id }
            | Self::Verify { composition_id }
            | Self::Repair { composition_id }
            | Self::Update { composition_id }
            | Self::Launch { composition_id } => Some(composition_id),
        }
    }

    /// Return the operation's stable command name.
    pub fn operation_name(&self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Select { .. } => "select",
            Self::Install { .. } => "install",
            Self::Verify { .. } => "verify",
            Self::Repair { .. } => "repair",
            Self::Update { .. } => "update",
            Self::Launch { .. } => "launch",
        }
    }
}

#[derive(Debug, Subcommand)]
/// Shared guided onboarding progress.
pub enum JourneyCommand {
    /// Show quests, prerequisites, and earned points.
    Status,
    /// Confirm a learning step that Vapor cannot observe directly.
    Confirm {
        /// Stable quest ID shown by `journey status`.
        quest_id: String,
    },
}

/// Utilities installed by the version-pinned Vapor toolchain.
#[derive(Debug, Subcommand)]
pub enum ToolchainCommand {
    /// Open Tracy for live capture and trace inspection.
    Tracy,
}

#[derive(Debug, Subcommand)]
/// Vapor Client deployment operations.
pub enum ClientCommand {
    /// Launch the locally deployed Steam entrypoint without Steam.
    Launch {
        /// Entrypoint mode; defaults to the player Launcher.
        #[arg(value_enum, default_value = "launcher")]
        mode: ClientLaunchMode,
        /// Arguments forwarded to the selected entrypoint mode after `--`.
        #[arg(last = true, allow_hyphen_values = true)]
        arguments: Vec<std::ffi::OsString>,
    },

    /// Deploy the active Vapor Client workspace.
    Deploy {
        /// Deployment target.
        #[command(subcommand)]
        command: ClientDeployCommand,
    },
}

/// Vapor Platform operations available from the local client.
#[derive(Debug, Subcommand)]
pub enum PlatformCommand {
    /// Request a temporary, explicitly approved SSH grant.
    Ssh {
        /// SSH access request operation.
        #[command(subcommand)]
        command: PlatformSshCommand,
    },
}

/// Temporary SSH access request operations.
#[derive(Debug, Subcommand)]
pub enum PlatformSshCommand {
    /// Submit this machine's dedicated SSH public key for approval.
    Request {
        /// Short reason shown to the operator approving the request.
        #[arg(long, default_value = "Vapor development work from this machine")]
        purpose: String,
        /// Requested grant duration, from 1 to 8 hours.
        #[arg(long, default_value_t = 8, value_parser = clap::value_parser!(u8).range(1..=8))]
        duration_hours: u8,
        /// Requested capability. Defaults to deployment and service control.
        #[arg(long, value_enum, value_delimiter = ',', default_values = ["vapor-deploy", "vapor-service-control"])]
        capability: Vec<PlatformSshCapability>,
    },

    /// Show locally known request statuses, or one selected request.
    Status {
        /// Local request identifier; omit to list locally tracked requests.
        request_id: Option<String>,
    },

    /// Start an interactive SSH connection for an active approved grant.
    Connect {
        /// Local request identifier.
        request_id: String,
    },

    /// Run one remote command for an active approved grant.
    Exec {
        /// Local request identifier.
        request_id: String,
        /// Remote command and arguments after `--`.
        #[arg(last = true, required = true, allow_hyphen_values = true)]
        command: Vec<std::ffi::OsString>,
    },

    /// Confirm the HTTPS-published host fingerprint and update Vapor's known-hosts pin.
    TrustHost {
        /// SHA256 fingerprint displayed by Platform SSH status or connection diagnostics.
        #[arg(long)]
        fingerprint: String,
    },

    /// Remove this machine's dedicated SSH key pair.
    RemoveKey,
}

/// Capabilities that may be requested for a temporary SSH grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PlatformSshCapability {
    /// Deploy approved Vapor services.
    VaporDeploy,
    /// Start, stop, or inspect approved Vapor services.
    VaporServiceControl,
    /// Request broad host administration. The operator must confirm separately.
    HostAdmin,
}

impl PlatformSshCapability {
    pub(crate) fn as_api_value(self) -> &'static str {
        match self {
            Self::VaporDeploy => "vapor_deploy",
            Self::VaporServiceControl => "vapor_service_control",
            Self::HostAdmin => "host_admin",
        }
    }
}

/// Modes accepted by the deployed Vapor Steam entrypoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ClientLaunchMode {
    /// Open the Vapor Launcher player experience.
    #[value(alias = "play")]
    Launcher,
    /// Open the small product chooser.
    Chooser,
    /// Open the Vapor Studio home screen.
    Studio,
    /// Open the Vapor command shell.
    Shell,
    /// Open the installation/setup flow.
    Installer,
    /// Open the Rust workspace IDE.
    Ide,
    /// Open the storage accounting and targeted cleanup tool.
    Cleanup,
}

pub(super) fn client_launch_arguments(
    mode: ClientLaunchMode,
    arguments: Vec<std::ffi::OsString>,
) -> Vec<std::ffi::OsString> {
    let mode = match mode {
        ClientLaunchMode::Launcher => "launcher",
        ClientLaunchMode::Chooser => "chooser",
        ClientLaunchMode::Studio => "studio",
        ClientLaunchMode::Shell => "shell",
        ClientLaunchMode::Installer => "installer",
        ClientLaunchMode::Ide => "ide",
        ClientLaunchMode::Cleanup => "cleanup",
    };
    std::iter::once(std::ffi::OsString::from(mode))
        .chain(arguments)
        .collect()
}

#[derive(Debug, Subcommand)]
/// Local Vapor Client deployment targets.
pub enum ClientDeployCommand {
    /// Build and promote the source-authoritative local Vapor App Instance.
    Local,
}

/// Private-test diagnostics operations.
#[derive(Debug, Subcommand)]
pub enum DiagnosticsCommand {
    /// Report local diagnostics capture and upload state.
    Status,
    /// Upload the current/latest local diagnostics run through the configured transport.
    #[command(alias = "submit", alias = "send")]
    Upload {
        /// Preview the local run and transport without sending it.
        #[arg(long)]
        dry_run: bool,
    },
}

/// External developer provider operations.
#[derive(Debug, Subcommand)]
pub enum ProviderCommand {
    /// Inspect and run the host-installed developer Git provider.
    Git {
        /// Git provider operation.
        #[command(subcommand)]
        command: GitProviderCommand,
    },
}

/// Developer Git provider operations.
#[derive(Debug, Subcommand)]
pub enum GitProviderCommand {
    /// Report how system Git is currently resolved.
    Status,
    /// Run a Git command through the system provider Vapor detected on PATH.
    Run {
        /// Git arguments. Use `--` before this list to pass Git options unchanged.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
        args: Vec<std::ffi::OsString>,
    },
}

/// Documentation operations.
#[derive(Debug, Subcommand)]
pub enum DocsCommand {
    /// Build all declared Rustdoc into the installation.
    Build,
    /// Publish the curated public documentation site to Vapor Docs.
    Publish,
    /// Print an installed documentation path.
    Path {
        /// Optional documentation section.
        topic: Option<String>,
    },
    /// Open installed documentation without blocking the shell.
    Open {
        /// Optional documentation section.
        topic: Option<String>,
    },
}

/// Authored source-root operations.
#[derive(Debug, Subcommand)]
pub enum SourceCommand {
    /// Create a new authored source workspace from a Vapor template.
    Init {
        /// Template to create.
        #[arg(value_enum)]
        template: SourceTemplate,
        /// Target workspace path. It must be empty or absent.
        #[arg(value_name = "PATH")]
        path: PathBuf,
        /// Owning organization namespace, such as a Steam publisher or studio slug.
        #[arg(long)]
        organization: String,
        /// Workspace slug.
        #[arg(long)]
        name: String,
        /// Steam AppID used in generated Workshop metadata. Defaults to the installed app.
        #[arg(long)]
        app_id: Option<u32>,
    },
    /// Report active source and indexed source state.
    Status,
    /// Open an indexed source name or external source path.
    Open {
        /// Indexed source name, full source ID, or filesystem path.
        #[arg(value_name = "SOURCE")]
        source: String,
    },
    /// Close the active source while keeping the app shell alive.
    Close,
    /// List indexed source roots.
    List,
    /// Index a source root without opening it.
    Add {
        /// Source path; defaults to the process working directory.
        #[arg(value_name = "SOURCE_PATH")]
        path: Option<PathBuf>,
    },
    /// Remove an indexed source by local name or full ID.
    Remove {
        /// Indexed source name or full source ID.
        #[arg(value_name = "SOURCE")]
        source: String,
    },
    /// Synchronize authored source through controlled source providers.
    Sync,
    /// Inspect or repair source registration and authored metadata.
    Repair {
        /// Apply safe source metadata repairs instead of only reporting them.
        #[arg(long)]
        write: bool,
    },
    /// Copy the registered source home under the selected Vapor root, verify it, and update source paths.
    RelocateHome {
        /// Existing source-home directory, such as ~/Vapor/sources.
        #[arg(value_name = "SOURCE_HOME")]
        path: PathBuf,
        /// Apply the verified copy and registry update; the original is retained.
        #[arg(long)]
        write: bool,
    },
    /// Run a source lifecycle operation through Vapor's bundled setup manager.
    #[command(external_subcommand)]
    External(Vec<OsString>),
}

/// Vapor-native branch operations.
#[derive(Debug, Subcommand, Clone, PartialEq, Eq)]
pub enum BranchCommand {
    /// Show branch and worktree state for each registered workspace repository.
    Status,
    /// List local branches and cached remote-tracking refs without contacting remotes.
    List {
        /// Optional repeated exact repository names from `branch status`; omitted means all.
        #[arg(long = "repository", alias = "repo", value_name = "NAME")]
        repositories: Vec<String>,
    },
    /// Create a local branch without changing the current checkout.
    Create {
        /// Repository name exactly as shown by `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
        /// New local branch name.
        #[arg(long, required = true, value_name = "BRANCH")]
        name: String,
        /// Commit-ish to create the branch from; omitted means the current commit.
        #[arg(long, value_name = "REF")]
        from: Option<String>,
    },
    /// Switch to an existing local branch in one registered repository.
    Checkout {
        /// Repository name exactly as shown by `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
        /// Existing local branch name.
        #[arg(long, required = true, value_name = "BRANCH")]
        branch: String,
    },
    /// Explicitly refresh branch-tracking refs from one configured remote.
    Refresh {
        /// Repository name exactly as shown by `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
        /// Existing remote name in that repository.
        #[arg(long, required = true, value_name = "REMOTE")]
        remote: String,
    },
    /// Show staged, unstaged, untracked, and conflicted paths without changing them.
    Changes {
        /// Optional repeated exact repository names from `branch status`; omitted means all.
        #[arg(long = "repository", alias = "repo", value_name = "NAME")]
        repositories: Vec<String>,
    },
    /// Show staged and unstaged patch content for one registered repository.
    Diff {
        /// Repository name exactly as shown by `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
        /// Show only staged changes.
        #[arg(long, conflicts_with = "unstaged")]
        staged: bool,
        /// Show only unstaged changes.
        #[arg(long)]
        unstaged: bool,
        /// Optional repeated literal repository-relative paths.
        #[arg(long = "path", value_name = "PATH")]
        paths: Vec<String>,
    },
    /// Show recent local commit history for one registered repository.
    Log {
        /// Repository name exactly as shown by `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
        /// Existing local branch; omitted means the current commit.
        #[arg(long, value_name = "BRANCH")]
        branch: Option<String>,
        /// Maximum commits to show, from 1 through 100.
        #[arg(long, default_value_t = 20, value_name = "COUNT")]
        limit: usize,
    },
    /// Inspect and resolve a merge conflict in one registered repository.
    Conflict {
        /// Selected conflict operation.
        #[command(subcommand)]
        command: BranchConflictCommand,
    },
    /// Stage only explicitly selected paths in one registered repository.
    Stage {
        /// Repository name exactly as shown by `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
        /// Repository-relative paths to stage; repeat to select multiple paths.
        #[arg(long = "path", required = true, value_name = "PATH")]
        paths: Vec<String>,
    },
    /// Remove only explicitly selected paths from the index, preserving working-tree contents.
    Unstage {
        /// Repository name exactly as shown by `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
        /// Repository-relative paths to unstage; repeat to select multiple paths.
        #[arg(long = "path", required = true, value_name = "PATH")]
        paths: Vec<String>,
    },
    /// Commit only explicitly selected, staged paths in one registered repository.
    Commit {
        /// Repository name exactly as shown by `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
        /// Commit message.
        #[arg(long, short, required = true, value_name = "MESSAGE")]
        message: String,
        /// Repository-relative paths to commit; repeat to select multiple paths.
        #[arg(long = "path", required = true, value_name = "PATH")]
        paths: Vec<String>,
    },
    /// Preview or explicitly confirm one remote branch push.
    Push {
        /// Selected push operation.
        #[command(subcommand)]
        command: BranchPushCommand,
    },
    /// Preview or confirm a fast-forward update from one remote branch.
    Pull {
        /// Selected pull operation.
        #[command(subcommand)]
        command: BranchPullCommand,
    },
    /// Inspect, start, attach, and integrate Vapor branch tasks across selected repositories.
    Task {
        /// Selected task operation.
        #[command(subcommand)]
        command: BranchTaskCommand,
    },
}

/// A remote push is always previewed and explicitly confirmed for one ref.
#[derive(Debug, Subcommand, Clone, PartialEq, Eq)]
pub enum BranchPushCommand {
    /// Inspect the exact remote ref update and print a confirmation token.
    Preview {
        /// Repository name exactly as shown by `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
        /// Existing remote name.
        #[arg(long, required = true, value_name = "REMOTE")]
        remote: String,
        /// Destination branch on the remote.
        #[arg(long, required = true, value_name = "BRANCH")]
        branch: String,
    },
    /// Recompute a matching preview and push exactly one branch ref.
    Confirm {
        /// Repository name exactly as shown by `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
        /// Existing remote name.
        #[arg(long, required = true, value_name = "REMOTE")]
        remote: String,
        /// Destination branch on the remote.
        #[arg(long, required = true, value_name = "BRANCH")]
        branch: String,
        /// Token printed by a matching successful push preview.
        #[arg(long, required = true, value_name = "TOKEN")]
        confirm_plan: String,
    },
}

/// A remote pull is previewed and explicitly confirmed for one checked-out branch.
#[derive(Debug, Subcommand, Clone, PartialEq, Eq)]
pub enum BranchPullCommand {
    /// Fetch one remote branch and show the exact fast-forward plan.
    Preview {
        /// Repository name exactly as shown by `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
        /// Existing remote name.
        #[arg(long, required = true, value_name = "REMOTE")]
        remote: String,
        /// Local branch to update; it must already be checked out.
        #[arg(long, required = true, value_name = "BRANCH")]
        branch: String,
    },
    /// Re-fetch the same branch and fast-forward only if the preview is unchanged.
    Confirm {
        /// Repository name exactly as shown by `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
        /// Existing remote name.
        #[arg(long, required = true, value_name = "REMOTE")]
        remote: String,
        /// Local branch to update; it must already be checked out.
        #[arg(long, required = true, value_name = "BRANCH")]
        branch: String,
        /// Token printed by a matching successful pull preview.
        #[arg(long, required = true, value_name = "TOKEN")]
        confirm_plan: String,
    },
}

/// A named unit of branch work that may include several declared repositories.
#[derive(Debug, Subcommand, Clone, PartialEq, Eq)]
pub enum BranchTaskCommand {
    /// List task-to-repository branch links saved under the selected Vapor root.
    List,
    /// Compare one saved task with live local branch and worktree state.
    Show {
        /// Stable task identifier shown by `branch task list`.
        id: String,
    },
    /// Preview integrating the saved task branches into their recorded bases.
    Preview {
        /// Stable task identifier shown by `branch task list`.
        id: String,
        /// Optional repeated subset of repositories linked to the saved task.
        #[arg(long = "repository", alias = "repo", value_name = "NAME")]
        repositories: Vec<String>,
        /// Whether divergent histories may create a merge commit.
        #[arg(long, value_enum, default_value_t = BranchTaskMergeStrategy::Merge)]
        strategy: BranchTaskMergeStrategy,
    },
    /// Integrate saved task branches into their recorded base branches.
    Integrate {
        /// Stable task identifier shown by `branch task list`.
        id: String,
        /// Optional repeated subset of repositories linked to the saved task.
        #[arg(long = "repository", alias = "repo", value_name = "NAME")]
        repositories: Vec<String>,
        /// Whether divergent histories may create a merge commit.
        #[arg(long, value_enum, default_value_t = BranchTaskMergeStrategy::Merge)]
        strategy: BranchTaskMergeStrategy,
        /// Confirmation token printed by a successful matching preview.
        #[arg(long, required = true, value_name = "TOKEN")]
        confirm_plan: String,
    },
    /// Return to one saved task branch without creating or changing refs.
    Checkout {
        /// Stable task identifier shown by `branch task list`.
        id: String,
        /// Exact repository name from `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
    },
    /// Continue a matching saved task merge after conflicts have been resolved.
    Continue {
        /// Stable task identifier shown by `branch task list`.
        id: String,
        /// Exact repository name from `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
    },
    /// Abort a matching saved task merge and restore its pre-merge state.
    Abort {
        /// Stable task identifier shown by `branch task list`.
        id: String,
        /// Exact repository name from `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
    },
    /// Start one task by creating the same local branch in each selected repository.
    Start {
        /// Stable task identifier, also used as the default branch name.
        id: String,
        /// Repeated repository names exactly as shown by `branch status`.
        #[arg(
            long = "repository",
            alias = "repo",
            required = true,
            value_name = "NAME"
        )]
        repositories: Vec<String>,
        /// Optional task summary shown in task listings.
        #[arg(long)]
        title: Option<String>,
        /// Local Git branch name to create; defaults to the task identifier.
        #[arg(long)]
        branch: Option<String>,
        /// Whether the task branch is intended to be retained or temporary.
        #[arg(long, value_enum, default_value_t = BranchTaskLifetime::Temporary)]
        lifetime: BranchTaskLifetime,
    },
    /// Attach an existing local branch to a task without switching or changing it.
    Attach {
        /// Stable task identifier shown by `branch task list`.
        id: String,
        /// Exact repository name from `branch status`.
        #[arg(
            long = "repository",
            alias = "repo",
            required = true,
            value_name = "NAME"
        )]
        repository: String,
        /// Existing local branch to track under this task.
        #[arg(long, required = true)]
        branch: String,
        /// Existing local branch to use as the integration target.
        #[arg(long, required = true)]
        base: String,
        /// Optional task summary; only used when creating a new task record.
        #[arg(long)]
        title: Option<String>,
        /// Retention intent; only used when creating a new task record.
        #[arg(long, value_enum)]
        lifetime: Option<BranchTaskLifetime>,
    },
}

/// Conflict inspection and explicit side selection during a saved task merge.
#[derive(Debug, Subcommand, Clone, PartialEq, Eq)]
pub enum BranchConflictCommand {
    /// Show the base, target, and task-branch versions of one conflicted path.
    Show {
        /// Repository name exactly as shown by `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
        /// Exact repository-relative conflicted path.
        #[arg(long, required = true, value_name = "PATH")]
        path: String,
    },
    /// Select and stage one side for an exact conflicted path.
    Resolve {
        /// Repository name exactly as shown by `branch status`.
        #[arg(long, alias = "repo", required = true, value_name = "NAME")]
        repository: String,
        /// Exact repository-relative conflicted path.
        #[arg(long, required = true, value_name = "PATH")]
        path: String,
        /// Which saved task merge side to keep.
        #[arg(long, value_enum, required = true)]
        choice: BranchConflictChoice,
    },
}

/// A conflict side chosen explicitly by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum BranchConflictChoice {
    /// Keep the recorded integration base branch's content.
    Ours,
    /// Keep the saved task branch's content.
    Theirs,
}

/// Vapor's branch retention intent; this does not constrain Git operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BranchTaskLifetime {
    /// The branch is intended to be kept as a lasting channel or work branch.
    Persistent,
    /// The branch is expected to be retired after its work is integrated.
    Temporary,
}

/// Local integration policy for a recorded branch task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum BranchTaskMergeStrategy {
    /// Fast-forward when possible; create a merge commit for clean divergence.
    Merge,
    /// Refuse integration unless the recorded target can fast-forward.
    FfOnly,
}

/// Built-in source workspace templates.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum SourceTemplate {
    /// Basic engine, game, and packagepack content workspace.
    BasicContent,
}

/// Project-local IDE setup operations.
#[derive(Debug, Subcommand)]
pub enum IdeCommand {
    /// Report RustRover/JetBrains project-local setup state.
    Status,
    /// Write project-local settings for app-local Rust/Cargo.
    Repair {
        /// Preview IDE files without writing them.
        #[arg(long)]
        dry_run: bool,
    },
    /// Run an IDE workflow operation through Vapor's bundled setup manager.
    #[command(external_subcommand)]
    External(Vec<OsString>),
}

/// Complete application/depot root operations.
#[derive(Debug, Subcommand)]
pub enum RootCommand {
    /// Package an already-staged standalone Vapor app for an explicit target.
    PackageStandalone {
        /// Vapor Client source checkout containing the product manifest and home marker.
        #[arg(long, value_name = "DIRECTORY")]
        source_root: PathBuf,
        /// Standalone app root produced by `root stage-standalone`.
        #[arg(long, value_name = "DIRECTORY")]
        stage_root: PathBuf,
        /// Target platform to package; independent of the current host.
        #[arg(long, value_enum)]
        platform: StandalonePackagePlatform,
        /// Exact pre-alpha release version to write into App.vapor.toml.
        #[arg(long)]
        version: String,
        /// Destination archive path with the canonical platform filename.
        #[arg(long, value_name = "FILE")]
        output: PathBuf,
    },
    /// Package staged Linux and Windows apps into one unsigned release candidate.
    PackageReleaseCandidate {
        /// Client source context containing release manifests and verification helpers.
        #[arg(long, value_name = "DIRECTORY")]
        source_root: PathBuf,
        /// Independently staged Linux app root.
        #[arg(long, value_name = "DIRECTORY")]
        linux_stage_root: PathBuf,
        /// Independently staged Windows app root.
        #[arg(long, value_name = "DIRECTORY")]
        windows_stage_root: PathBuf,
        /// Platform Server source context containing the release-bundle preparation helper.
        #[arg(long, value_name = "DIRECTORY")]
        platform_source_root: PathBuf,
        /// Directory receiving the paired unsigned candidate assets. Must not already exist.
        #[arg(long, value_name = "DIRECTORY")]
        output_dir: PathBuf,
        /// Signed stable bootstrap version for each target; provide once per platform.
        #[arg(long = "bootstrap-version", required = true, num_args = 1..)]
        bootstrap_versions: Vec<String>,
        /// Pre-packaged managed OpenSSH assets, with linux/ and windows/ subdirectories.
        #[arg(long, value_name = "DIRECTORY")]
        openssh_root: PathBuf,
    },
    /// Build root application projects into Vapor-home build outputs.
    Build {
        /// Build one declared Cargo workspace instead of all installable workspaces.
        #[arg(long, value_name = "PROJECT")]
        project: Option<String>,
        /// Build optimized release artifacts without promoting them.
        #[arg(long)]
        release: bool,
        /// Rust target triple for root application binaries. May be repeated.
        #[arg(long, value_name = "TARGET")]
        target: Vec<String>,
        /// Build the manifest runtime target matrix. This is the default when declared.
        #[arg(long)]
        release_targets: bool,
        /// Build only Cargo's host target for a local smoke pass.
        #[arg(long)]
        host_only: bool,
    },
    /// Build an unsigned paired release candidate, optionally handing it to GitHub.
    Candidate {
        /// Exact pre-alpha release version; required when building a new candidate.
        #[arg(
            long,
            required_unless_present = "submit_existing",
            conflicts_with = "submit_existing"
        )]
        version: Option<String>,
        /// Upload this candidate and request protected hosted verification/publication.
        #[arg(long, conflicts_with = "submit_existing")]
        submit: bool,
        /// Revalidate and submit a saved candidate without rebuilding.
        #[arg(long, value_name = "DIRECTORY")]
        submit_existing: Option<PathBuf>,
    },
    /// Publish an exact signed candidate produced by a successful hosted validation run.
    PublishCandidate {
        /// Exact local candidate draft tag, including the vapor-candidate- prefix.
        #[arg(long)]
        candidate_tag: String,
        /// Successful validation workflow run whose signed artifact should be published.
        #[arg(long)]
        validation_run_id: u64,
    },
    /// Stage release outputs as a standalone Vapor app under the selected root.
    StageStandalone {
        /// Rust target triple to include. May be repeated.
        #[arg(long, value_name = "TARGET")]
        target: Vec<String>,
        /// Stage the manifest runtime target matrix. This is the default when declared.
        #[arg(long)]
        release_targets: bool,
        /// Stage only Cargo's host target for a local smoke pass.
        #[arg(long)]
        host_only: bool,
    },
    /// Promote already-built root application outputs into the local app root.
    Deploy {
        /// Skip rebuilding installed documentation.
        #[arg(long)]
        skip_docs: bool,
        /// Promote release-profile outputs instead of debug-profile outputs.
        #[arg(long)]
        release: bool,
        /// Rust target triple for root application binaries. May be repeated.
        #[arg(long, value_name = "TARGET")]
        target: Vec<String>,
        /// Deploy the manifest runtime target matrix. This is the default when declared.
        #[arg(long)]
        release_targets: bool,
        /// Deploy only Cargo's host target for a local smoke pass.
        #[arg(long)]
        host_only: bool,
    },
    /// Stage standalone runtime bundles and any optional Steam depot payloads.
    Package {
        /// Runtime target triple to stage launch scripts for. May be repeated.
        #[arg(long, value_name = "TARGET")]
        target: Vec<String>,
        /// Stage the manifest runtime target matrix. This is the default when declared.
        #[arg(long)]
        release_targets: bool,
        /// Stage only the host target for a local smoke pass.
        #[arg(long)]
        host_only: bool,
    },
    /// Validate, build, stage, preview, or upload the complete Steam app/depot.
    Publish {
        /// Dedicated Steam build account. Required for real uploads.
        #[arg(long)]
        account: Option<String>,
        /// Existing non-default beta branch; defaults to the distribution manifest.
        #[arg(long)]
        branch: Option<String>,
        /// ABI target triple whose manifest-declared files are staged. May be repeated.
        #[arg(long, value_name = "TARGET")]
        target: Vec<String>,
        /// Stage every target declared by the product manifest.
        #[arg(long)]
        release_targets: bool,
        /// Stage only the host target for a local package preview.
        #[arg(long)]
        host_only: bool,
        /// Steam release description.
        #[arg(long, default_value = "Loo-Cast content release")]
        description: String,
        /// Generate staging and a preview VDF without uploading.
        #[arg(long)]
        dry_run: bool,
        /// Confirm the real network upload.
        #[arg(long)]
        yes: bool,
    },
}

/// Supported standalone archive target, independent of the current host OS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum StandalonePackagePlatform {
    /// Linux x86-64 GNU/Linux runtime.
    #[value(name = "linux-x86_64")]
    LinuxX86_64,
    /// Windows x86-64 GNU ABI runtime.
    #[value(name = "windows-x86_64")]
    WindowsX86_64,
}

/// Local-only snapshot candidate operations. These never publish to Build Cache.
#[derive(Debug, Clone, Subcommand)]
pub enum SnapshotCommand {
    /// Build the complete registered recipe and write an unsigned local archive.
    PrepareLocal {
        /// Maximum serialized snapshot index size, in bytes.
        #[arg(long, value_name = "BYTES")]
        max_index_bytes: usize,
        /// Maximum number of indexed archive entries.
        #[arg(long, value_name = "COUNT")]
        max_entries: u64,
        /// Maximum total file payload size, in bytes.
        #[arg(long, value_name = "BYTES")]
        max_file_bytes: u64,
        /// Maximum logical path length, in bytes.
        #[arg(long, value_name = "BYTES")]
        max_path_bytes: usize,
        /// Maximum compressed archive size, in bytes.
        #[arg(long, value_name = "BYTES")]
        max_compressed_bytes: u64,
    },
}

/// Typed content-node operations.
#[derive(Debug, Subcommand)]
pub enum ContentCommand {
    /// Report the active Workshop/content node.
    Status,
    /// List source artifacts and installed content state.
    List,
    /// Validate source content metadata, dependencies, conflicts, and publication intent.
    Validate {
        /// Artifact ID, local name, or PublishedFileId. Omit to validate all.
        #[arg(value_name = "ARTIFACT")]
        artifact: Option<String>,
    },
    /// Build the active content workspace through app-local Cargo.
    Build {
        /// Rust target triple for content runtime outputs. May be repeated.
        #[arg(long, value_name = "TARGET")]
        target: Vec<String>,
        /// Build the manifest runtime target matrix. This is the default when declared.
        #[arg(long)]
        release_targets: bool,
        /// Build only Cargo's host target for a local smoke pass.
        #[arg(long)]
        host_only: bool,
    },
    /// Build and locally install source content without Workshop publication.
    Deploy {
        /// Artifact ID, local name, or PublishedFileId.
        #[arg(value_name = "ARTIFACT_OR_WORKSHOP_ID")]
        artifact: String,
        /// Select the deployed artifact as the active packagepack.
        #[arg(long)]
        select: bool,
        /// Rust target triple for content runtime outputs. May be repeated.
        #[arg(long, value_name = "TARGET")]
        target: Vec<String>,
        /// Deploy the manifest runtime target matrix. This is the default when declared.
        #[arg(long)]
        release_targets: bool,
        /// Deploy only Cargo's host target for a local smoke pass.
        #[arg(long)]
        host_only: bool,
    },
    /// Stage a content package under the Vapor home.
    Package {
        /// Artifact ID, local name, or PublishedFileId.
        #[arg(value_name = "ARTIFACT")]
        artifact: String,
        /// Rust target triple for dry-run/custom content runtime outputs. May be repeated.
        #[arg(long, value_name = "TARGET")]
        target: Vec<String>,
        /// Package the manifest runtime target matrix. This is the default when declared.
        #[arg(long)]
        release_targets: bool,
        /// Package only the host target for a dry-run/local smoke pass.
        #[arg(long)]
        host_only: bool,
        /// Preview package output without writing it.
        #[arg(long)]
        dry_run: bool,
    },
    /// Acquire content into the app-owned cache.
    Acquire {
        /// Authored artifact selector or Steam Workshop PublishedFileId.
        #[arg(value_name = "ARTIFACT_OR_WORKSHOP_ID")]
        target: String,
    },
    /// Subscribe to a Steam Workshop item and acquire it through the shared Client service.
    Subscribe {
        /// Steam Workshop PublishedFileId.
        #[arg(value_name = "PUBLISHED_FILE_ID")]
        target: String,
    },
    /// Download content into the app-owned cache.
    Download {
        /// Authored artifact selectors or Steam Workshop PublishedFileIds.
        #[arg(value_name = "ARTIFACT_OR_WORKSHOP_ID", required = true, num_args = 1..)]
        targets: Vec<String>,
    },
    /// Install source or cached content into the Vapor home.
    Install {
        /// Artifact ID, local name, PublishedFileId, or cached Workshop ID.
        #[arg(value_name = "ARTIFACT_OR_WORKSHOP_ID")]
        target: String,
        /// Steam account used when Workshop content must be downloaded.
        #[arg(long)]
        account: Option<String>,
    },
    /// Update installed content from source or cache.
    Update {
        /// Artifact ID, local name, PublishedFileId, or cached Workshop ID. Omit to update all.
        #[arg(value_name = "ARTIFACT_OR_WORKSHOP_ID")]
        target: Option<String>,
    },
    /// Verify installed content fingerprints and receipts.
    Verify {
        /// Artifact ID, local name, PublishedFileId, or cached Workshop ID. Omit to verify all.
        #[arg(value_name = "ARTIFACT_OR_WORKSHOP_ID")]
        target: Option<String>,
    },
    /// Report the selected packagepack.
    Selected,
    /// Select an installed packagepack for play.
    Select {
        /// Installed packagepack artifact ID or PublishedFileId.
        #[arg(value_name = "ARTIFACT_OR_WORKSHOP_ID")]
        target: String,
    },
    /// Clear the selected packagepack.
    Deselect,
    /// Repair corrupted installed content from source or cache.
    Repair {
        /// Artifact ID, local name, PublishedFileId, or cached Workshop ID. Omit to repair all.
        #[arg(value_name = "ARTIFACT_OR_WORKSHOP_ID")]
        target: Option<String>,
    },
    /// Disable installed content without deleting it.
    Disable {
        /// Artifact ID, local name, PublishedFileId, or cached Workshop ID.
        #[arg(value_name = "ARTIFACT_OR_WORKSHOP_ID")]
        target: String,
    },
    /// Enable disabled content.
    Enable {
        /// Artifact ID, local name, PublishedFileId, or cached Workshop ID.
        #[arg(value_name = "ARTIFACT_OR_WORKSHOP_ID")]
        target: String,
    },
    /// Uninstall content and remove installed-state records.
    Uninstall {
        /// Artifact ID, local name, PublishedFileId, or cached Workshop ID.
        #[arg(value_name = "ARTIFACT_OR_WORKSHOP_ID")]
        target: String,
    },
    /// Preview creation of a new Workshop item.
    Create {
        /// Artifact ID or local name.
        #[arg(value_name = "ARTIFACT")]
        artifact: String,
        /// Dedicated Steam publishing account. Required for real creation.
        #[arg(long)]
        account: Option<String>,
        /// Rust target triple for dry-run/custom content runtime outputs. May be repeated.
        #[arg(long, value_name = "TARGET")]
        target: Vec<String>,
        /// Package the manifest runtime target matrix. This is the default when declared.
        #[arg(long)]
        release_targets: bool,
        /// Package only the host target for a dry-run/local smoke pass.
        #[arg(long)]
        host_only: bool,
        /// Preview the SteamUGC create request without changing authority.
        #[arg(long)]
        dry_run: bool,
        /// Confirm the real Workshop create/upload.
        #[arg(long)]
        yes: bool,
    },
    /// Publish or preview a Workshop item update.
    Publish {
        /// Artifact IDs or local names.
        #[arg(value_name = "ARTIFACT", required = true, num_args = 1..)]
        artifacts: Vec<String>,
        /// Dedicated Steam publishing account. Required for real uploads.
        #[arg(long)]
        account: Option<String>,
        /// Rust target triple for dry-run/custom content runtime outputs. May be repeated.
        #[arg(long, value_name = "TARGET")]
        target: Vec<String>,
        /// Package the manifest runtime target matrix. This is the default when declared.
        #[arg(long)]
        release_targets: bool,
        /// Package only the host target for a dry-run/local smoke pass.
        #[arg(long)]
        host_only: bool,
        /// Workshop update note.
        #[arg(long)]
        change_note: Option<String>,
        /// Generate package and provider preview without uploading.
        #[arg(long)]
        dry_run: bool,
        /// Confirm the real network upload.
        #[arg(long)]
        yes: bool,
    },
    /// Preview deletion or retirement of a Workshop item.
    Delete {
        /// Artifact ID, local name, or PublishedFileId.
        #[arg(value_name = "ARTIFACT_OR_WORKSHOP_ID")]
        target: String,
        /// Preview the SteamUGC delete request without changing authority.
        #[arg(long)]
        dry_run: bool,
        /// Confirm a real authority-changing delete request.
        #[arg(long)]
        yes: bool,
    },
}

/// Vapor command-script operations.
#[derive(Debug, Subcommand)]
pub enum ScriptCommand {
    /// Run `resources/vapor/vapor-scripts/<NAME>.vapor`.
    Run {
        /// Script filename stem under `resources/vapor/vapor-scripts`.
        name: String,
        /// Print commands without executing them.
        #[arg(long)]
        dry_run: bool,
    },
}

/// Repository task operations.
#[derive(Debug, Subcommand)]
pub enum TaskCommand {
    /// List and validate `tasks/*.vapor` from a registered workspace.
    List {
        /// Repository root to use instead of the currently open source.
        #[arg(long, value_name = "PATH")]
        workspace: Option<PathBuf>,
    },
    /// Run `tasks/<NAME>.vapor` from a registered workspace.
    Run {
        /// Task filename stem inside the repository's `tasks` directory.
        name: String,
        /// Repository root to use instead of the currently open source.
        #[arg(long, value_name = "PATH")]
        workspace: Option<PathBuf>,
        /// Print commands without executing them.
        #[arg(long)]
        dry_run: bool,
    },
}

/// Create or manage Vapor's Superworkspace.
#[derive(Debug, Subcommand)]
pub enum WorkspaceCommand {
    /// Run a Superworkspace lifecycle operation through Vapor's bundled setup manager.
    #[command(external_subcommand)]
    External(Vec<OsString>),
}

/// Manage Vapor's standalone app installation and releases.
#[derive(Debug, Subcommand)]
pub enum AppCommand {
    /// Run an app lifecycle action through Vapor's bundled setup manager.
    #[command(external_subcommand)]
    External(Vec<OsString>),
}

/// Manage setup lifecycle actions and inspect, export, or restore setup profiles.
#[derive(Debug, Subcommand)]
pub enum SetupCommand {
    /// Show the current setup, including any incomplete or missing pieces.
    Inspect {
        /// Print the serializable profile as JSON to standard output.
        #[arg(long)]
        json: bool,
    },
    /// Export a secret-free JSON profile to an explicitly chosen file.
    Export {
        /// Destination file for the exported JSON profile.
        #[arg(long, value_name = "PATH")]
        output: PathBuf,
        /// Export a host-independent desired-state profile for future restore.
        #[arg(long)]
        portable: bool,
    },
    /// Restore a portable Developer setup into missing source paths.
    Restore {
        /// Portable profile previously produced by `setup export --portable`.
        #[arg(long, value_name = "PATH")]
        profile: PathBuf,
        /// Override the canonical Superworkspace destination.
        #[arg(long, value_name = "PATH")]
        super_workspace: Option<PathBuf>,
    },
    /// Run a setup lifecycle action through Vapor's bundled setup manager.
    #[command(external_subcommand)]
    External(Vec<OsString>),
}

#[cfg(test)]
mod platform_ssh_parse_tests {
    use super::{PlatformCommand, PlatformSshCapability, PlatformSshCommand, ShellCommand};
    use clap::Parser;

    fn request(args: &[&str]) -> PlatformSshCommand {
        match ShellCommand::try_parse_from(args).expect("valid request") {
            ShellCommand::Platform {
                command: PlatformCommand::Ssh { command },
            } => command,
            other => panic!("expected platform ssh command, got {other:?}"),
        }
    }

    #[test]
    fn request_defaults_to_eight_hours() {
        match request(&[
            "vapor",
            "platform",
            "ssh",
            "request",
            "--purpose",
            "debug host",
            "--capability",
            "vapor-deploy",
        ]) {
            PlatformSshCommand::Request { duration_hours, .. } => assert_eq!(duration_hours, 8),
            other => panic!("expected SSH request command, got {other:?}"),
        }
    }

    #[test]
    fn request_accepts_repeated_typed_capabilities() {
        match request(&[
            "vapor",
            "platform",
            "ssh",
            "request",
            "--purpose",
            "inspect release config",
            "--capability",
            "vapor-deploy",
            "--capability",
            "vapor-service-control",
        ]) {
            PlatformSshCommand::Request { capability, .. } => assert_eq!(
                capability,
                [
                    PlatformSshCapability::VaporDeploy,
                    PlatformSshCapability::VaporServiceControl
                ]
            ),
            other => panic!("expected SSH request command, got {other:?}"),
        }
    }

    #[test]
    fn request_rejects_duration_outside_server_policy() {
        for hours in ["0", "9", "255"] {
            assert!(
                ShellCommand::try_parse_from([
                    "vapor",
                    "platform",
                    "ssh",
                    "request",
                    "--purpose",
                    "inspect",
                    "--capability",
                    "vapor-deploy",
                    "--duration-hours",
                    hours,
                ])
                .is_err()
            );
        }
    }

    #[test]
    fn status_accepts_an_optional_request_id() {
        assert!(matches!(
            request(&["vapor", "platform", "ssh", "status"]),
            PlatformSshCommand::Status { request_id: None }
        ));
        assert!(matches!(
            request(&[
                "vapor",
                "platform",
                "ssh",
                "status",
                "d9e256e7-8bbe-4c7e-be5d-2d11b5e2e190"
            ]),
            PlatformSshCommand::Status {
                request_id: Some(_)
            }
        ));
    }

    #[test]
    fn exec_preserves_arguments_after_the_separator() {
        match request(&[
            "vapor",
            "platform",
            "ssh",
            "exec",
            "d9e256e7-8bbe-4c7e-be5d-2d11b5e2e190",
            "--",
            "printf",
            "hello world",
            "--literal",
        ]) {
            PlatformSshCommand::Exec { command, .. } => {
                assert_eq!(command, ["printf", "hello world", "--literal"])
            }
            other => panic!("expected SSH exec command, got {other:?}"),
        }
    }

    #[test]
    fn connect_and_explicit_host_trust_parse() {
        assert!(matches!(
            request(&[
                "vapor",
                "platform",
                "ssh",
                "connect",
                "d9e256e7-8bbe-4c7e-be5d-2d11b5e2e190"
            ]),
            PlatformSshCommand::Connect { .. }
        ));
        assert!(matches!(
            request(&[
                "vapor",
                "platform",
                "ssh",
                "trust-host",
                "--fingerprint",
                "SHA256:abc"
            ]),
            PlatformSshCommand::TrustHost { .. }
        ));
    }
}

#[cfg(test)]
mod branch_command_parse_tests {
    use super::{
        BranchCommand, BranchConflictChoice, BranchConflictCommand, BranchPullCommand,
        BranchPushCommand, BranchTaskCommand, BranchTaskLifetime, BranchTaskMergeStrategy,
        ShellCommand,
    };
    use clap::Parser;

    #[test]
    fn branch_status_is_a_vapor_native_command() {
        assert!(matches!(
            ShellCommand::try_parse_from(["vapor", "branch", "status"])
                .expect("branch status parses"),
            ShellCommand::Branch {
                command: BranchCommand::Status
            }
        ));
    }

    #[test]
    fn branch_list_accepts_optional_repeated_repository_selection() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "list",
                "--repository",
                "Vapor",
                "--repo",
                "Vapor-CLI"
            ])
            .expect("branch list parses"),
            ShellCommand::Branch {
                command: BranchCommand::List { repositories }
            } if repositories == ["Vapor", "Vapor-CLI"]
        ));
    }

    #[test]
    fn branch_create_and_checkout_require_exact_repository_and_branch_names() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "create",
                "--repository",
                "Vapor-CLI",
                "--name",
                "feature/workbench",
                "--from",
                "dev"
            ])
            .expect("branch create parses"),
            ShellCommand::Branch {
                command: BranchCommand::Create { repository, name, from }
            } if repository == "Vapor-CLI" && name == "feature/workbench" && from.as_deref() == Some("dev")
        ));
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "checkout",
                "--repository",
                "Vapor-CLI",
                "--branch",
                "feature/workbench"
            ])
            .expect("branch checkout parses"),
            ShellCommand::Branch {
                command: BranchCommand::Checkout { repository, branch }
            } if repository == "Vapor-CLI" && branch == "feature/workbench"
        ));
    }

    #[test]
    fn branch_changes_accepts_optional_repository_selection() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "changes",
                "--repository",
                "Vapor",
                "--repo",
                "Vapor-CLI"
            ])
            .expect("branch changes parses"),
            ShellCommand::Branch {
                command: BranchCommand::Changes { repositories }
            } if repositories == ["Vapor", "Vapor-CLI"]
        ));
    }

    #[test]
    fn branch_diff_accepts_local_scope_and_staged_selection() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "diff",
                "--repository",
                "Vapor-CLI",
                "--staged",
                "--path",
                "crates/vapor_cli/src/main.rs"
            ])
            .expect("branch diff parses"),
            ShellCommand::Branch {
                command: BranchCommand::Diff {
                    repository,
                    staged: true,
                    unstaged: false,
                    paths
                }
            } if repository == "Vapor-CLI" && paths == ["crates/vapor_cli/src/main.rs"]
        ));
        assert!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "diff",
                "--repository",
                "Vapor-CLI",
                "--staged",
                "--unstaged"
            ])
            .is_err()
        );
    }

    #[test]
    fn branch_log_accepts_a_selected_local_branch_and_bounded_limit() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "log",
                "--repository",
                "Vapor-CLI",
                "--branch",
                "dev",
                "--limit",
                "12"
            ])
            .expect("branch log parses"),
            ShellCommand::Branch {
                command: BranchCommand::Log {
                    repository,
                    branch,
                    limit: 12
                }
            } if repository == "Vapor-CLI" && branch.as_deref() == Some("dev")
        ));
    }

    #[test]
    fn branch_conflict_show_and_resolve_require_exact_paths_and_choice() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor", "branch", "conflict", "show", "--repository", "Vapor-CLI",
                "--path", "README.md"
            ])
            .expect("conflict show parses"),
            ShellCommand::Branch {
                command: BranchCommand::Conflict {
                    command: BranchConflictCommand::Show { repository, path }
                }
            } if repository == "Vapor-CLI" && path == "README.md"
        ));

        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor", "branch", "conflict", "resolve", "--repository", "Vapor-CLI",
                "--path", "README.md", "--choice", "theirs"
            ])
            .expect("conflict resolve parses"),
            ShellCommand::Branch {
                command: BranchCommand::Conflict {
                    command: BranchConflictCommand::Resolve {
                        repository,
                        path,
                        choice: BranchConflictChoice::Theirs
                    }
                }
            } if repository == "Vapor-CLI" && path == "README.md"
        ));
    }

    #[test]
    fn branch_task_continue_and_abort_require_repository_identity() {
        for operation in ["continue", "abort"] {
            assert!(
                ShellCommand::try_parse_from([
                    "vapor",
                    "branch",
                    "task",
                    operation,
                    "feature-42",
                    "--repository",
                    "Vapor-CLI"
                ])
                .is_ok()
            );
            assert!(
                ShellCommand::try_parse_from(["vapor", "branch", "task", operation, "feature-42"])
                    .is_err()
            );
        }
    }

    #[test]
    fn branch_task_checkout_requires_repository_identity() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "task",
                "checkout",
                "feature-42",
                "--repository",
                "Vapor-CLI"
            ])
            .expect("task checkout parses"),
            ShellCommand::Branch {
                command: BranchCommand::Task {
                    command: BranchTaskCommand::Checkout { id, repository }
                }
            } if id == "feature-42" && repository == "Vapor-CLI"
        ));
        assert!(
            ShellCommand::try_parse_from(["vapor", "branch", "task", "checkout", "feature-42"])
                .is_err()
        );
    }

    #[test]
    fn branch_stage_and_commit_require_a_repository_and_explicit_paths() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "stage",
                "--repository",
                "Vapor-CLI",
                "--path",
                "crates/vapor_cli/src/main.rs",
                "--path",
                "docs/commands.md"
            ])
            .expect("branch stage parses"),
            ShellCommand::Branch {
                command: BranchCommand::Stage { repository, paths }
            } if repository == "Vapor-CLI" && paths == [
                "crates/vapor_cli/src/main.rs",
                "docs/commands.md"
            ]
        ));
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "commit",
                "--repository",
                "Vapor-CLI",
                "--message",
                "Improve branch tooling",
                "--path",
                "crates/vapor_cli/src/main.rs"
            ])
            .expect("branch commit parses"),
            ShellCommand::Branch {
                command: BranchCommand::Commit {
                    repository,
                    message,
                    paths
                }
            } if repository == "Vapor-CLI"
                && message == "Improve branch tooling"
                && paths == ["crates/vapor_cli/src/main.rs"]
        ));
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "unstage",
                "--repository",
                "Vapor-CLI",
                "--path",
                "docs/commands.md"
            ])
            .expect("branch unstage parses"),
            ShellCommand::Branch {
                command: BranchCommand::Unstage { repository, paths }
            } if repository == "Vapor-CLI" && paths == ["docs/commands.md"]
        ));
    }

    #[test]
    fn branch_push_preview_and_confirmation_require_exact_scope() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor", "branch", "push", "preview", "--repository", "Vapor-CLI", "--remote",
                "origin", "--branch", "dev"
            ])
            .expect("push preview parses"),
            ShellCommand::Branch {
                command: BranchCommand::Push {
                    command: BranchPushCommand::Preview {
                        repository,
                        remote,
                        branch,
                    }
                }
            } if repository == "Vapor-CLI" && remote == "origin" && branch == "dev"
        ));
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor", "branch", "push", "confirm", "--repository", "Vapor-CLI", "--remote",
                "origin", "--branch", "dev", "--confirm-plan", "p1-0123456789abcdef"
            ])
            .expect("push confirmation parses"),
            ShellCommand::Branch {
                command: BranchCommand::Push {
                    command: BranchPushCommand::Confirm {
                        repository,
                        remote,
                        branch,
                        confirm_plan,
                    }
                }
            } if repository == "Vapor-CLI" && remote == "origin" && branch == "dev"
                && confirm_plan == "p1-0123456789abcdef"
        ));
        assert!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "push",
                "confirm",
                "--repository",
                "Vapor-CLI",
                "--remote",
                "origin",
                "--branch",
                "dev"
            ])
            .is_err()
        );
    }

    #[test]
    fn branch_pull_preview_and_confirmation_require_exact_scope() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor", "branch", "pull", "preview", "--repository", "Vapor-CLI", "--remote",
                "origin", "--branch", "dev"
            ])
            .expect("pull preview parses"),
            ShellCommand::Branch {
                command: BranchCommand::Pull {
                    command: BranchPullCommand::Preview {
                        repository,
                        remote,
                        branch,
                    }
                }
            } if repository == "Vapor-CLI" && remote == "origin" && branch == "dev"
        ));
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor", "branch", "pull", "confirm", "--repository", "Vapor-CLI", "--remote",
                "origin", "--branch", "dev", "--confirm-plan", "r1-0123456789abcdef"
            ])
            .expect("pull confirmation parses"),
            ShellCommand::Branch {
                command: BranchCommand::Pull {
                    command: BranchPullCommand::Confirm {
                        repository,
                        remote,
                        branch,
                        confirm_plan,
                    }
                }
            } if repository == "Vapor-CLI" && remote == "origin" && branch == "dev"
                && confirm_plan == "r1-0123456789abcdef"
        ));
        assert!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "pull",
                "confirm",
                "--repository",
                "Vapor-CLI",
                "--remote",
                "origin",
                "--branch",
                "dev"
            ])
            .is_err()
        );
    }

    #[test]
    fn branch_refresh_requires_one_repository_and_remote() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "refresh",
                "--repository",
                "Vapor-CLI",
                "--remote",
                "origin"
            ])
            .expect("branch refresh parses"),
            ShellCommand::Branch {
                command: BranchCommand::Refresh { repository, remote }
            } if repository == "Vapor-CLI" && remote == "origin"
        ));
        assert!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "refresh",
                "--repository",
                "Vapor-CLI"
            ])
            .is_err()
        );
        assert!(
            ShellCommand::try_parse_from(["vapor", "branch", "refresh", "--remote", "origin"])
                .is_err()
        );
    }

    #[test]
    fn branch_task_start_requires_explicit_workspace_repositories() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "task",
                "start",
                "feature-42",
                "--repository",
                "Vapor-CLI",
                "--repo",
                "Vapor",
                "--title",
                "Branch workflow",
                "--lifetime",
                "persistent"
            ])
            .expect("task start parses"),
            ShellCommand::Branch {
                command: BranchCommand::Task {
                    command: BranchTaskCommand::Start {
                        id,
                        repositories,
                        title,
                        branch,
                        lifetime: BranchTaskLifetime::Persistent
                    }
                }
            } if id == "feature-42"
                && repositories == ["Vapor-CLI", "Vapor"]
                && title.as_deref() == Some("Branch workflow")
                && branch.is_none()
        ));
    }

    #[test]
    fn branch_task_listing_has_a_short_shell_command() {
        assert!(matches!(
            ShellCommand::try_parse_from(["vapor", "branch", "task", "list"])
                .expect("task list parses"),
            ShellCommand::Branch {
                command: BranchCommand::Task {
                    command: BranchTaskCommand::List
                }
            }
        ));
    }

    #[test]
    fn branch_task_show_takes_one_saved_task_identifier() {
        assert!(matches!(
            ShellCommand::try_parse_from(["vapor", "branch", "task", "show", "feature-42"])
                .expect("task show parses"),
            ShellCommand::Branch {
                command: BranchCommand::Task {
                    command: BranchTaskCommand::Show { id }
                }
            } if id == "feature-42"
        ));
    }

    #[test]
    fn branch_task_preview_defaults_to_merge_and_accepts_repository_selection() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor", "branch", "task", "preview", "feature-42", "--repository", "Vapor"
            ])
            .expect("task preview parses"),
            ShellCommand::Branch {
                command: BranchCommand::Task {
                    command: BranchTaskCommand::Preview {
                        id,
                        repositories,
                        strategy: BranchTaskMergeStrategy::Merge
                    }
                }
            } if id == "feature-42" && repositories == ["Vapor"]
        ));
    }

    #[test]
    fn branch_task_integrate_supports_explicit_fast_forward_only_mode() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "task",
                "integrate",
                "feature-42",
                "--strategy",
                "ff-only",
                "--confirm-plan",
                "v1-0123456789abcdef",
            ])
            .expect("task integration parses"),
            ShellCommand::Branch {
                command: BranchCommand::Task {
                    command: BranchTaskCommand::Integrate {
                        id,
                        confirm_plan,
                        repositories,
                        strategy: BranchTaskMergeStrategy::FfOnly
                    }
                }
            } if id == "feature-42" && repositories.is_empty() && confirm_plan == "v1-0123456789abcdef"
        ));
    }

    #[test]
    fn branch_task_integrate_requires_a_preview_confirmation_token() {
        assert!(
            ShellCommand::try_parse_from(["vapor", "branch", "task", "integrate", "feature-42",])
                .is_err()
        );
    }

    #[test]
    fn branch_task_attach_requires_an_explicit_existing_branch_and_base() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "branch",
                "task",
                "attach",
                "workspace-git",
                "--repository",
                "Vapor-CLI",
                "--branch",
                "feature/cli",
                "--base",
                "dev",
            ])
            .expect("task attach parses"),
            ShellCommand::Branch {
                command: BranchCommand::Task {
                    command: BranchTaskCommand::Attach {
                        id,
                        repository,
                        branch,
                        base,
                        title: None,
                        lifetime: None,
                    }
                }
            } if id == "workspace-git"
                && repository == "Vapor-CLI"
                && branch == "feature/cli"
                && base == "dev"
        ));
    }
}

#[cfg(test)]
mod setup_profile_parse_tests {
    use super::{SetupCommand, ShellCommand};
    use clap::Parser;
    use std::path::PathBuf;

    #[test]
    fn setup_inspect_supports_human_and_json_modes() {
        assert!(matches!(
            ShellCommand::try_parse_from(["vapor", "setup", "inspect"]).unwrap(),
            ShellCommand::Setup {
                command: SetupCommand::Inspect { json: false }
            }
        ));
        assert!(matches!(
            ShellCommand::try_parse_from(["vapor", "setup", "inspect", "--json"]).unwrap(),
            ShellCommand::Setup {
                command: SetupCommand::Inspect { json: true }
            }
        ));
    }

    #[test]
    fn setup_export_requires_an_explicit_destination() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "setup",
                "export",
                "--output",
                "developer-setup.json"
            ])
            .unwrap(),
            ShellCommand::Setup {
                command: SetupCommand::Export {
                    output,
                    portable: false
                }
            } if output == PathBuf::from("developer-setup.json")
        ));
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "setup",
                "export",
                "--output",
                "portable.json",
                "--portable"
            ])
            .unwrap(),
            ShellCommand::Setup {
                command: SetupCommand::Export {
                    output,
                    portable: true
                }
            } if output == PathBuf::from("portable.json")
        ));
        assert!(ShellCommand::try_parse_from(["vapor", "setup", "export"]).is_err());
    }

    #[test]
    fn setup_forwards_player_and_developer_actions_to_the_managed_installer() {
        assert!(matches!(
            ShellCommand::try_parse_from(["vapor", "setup", "player", "--dry-run"]).unwrap(),
            ShellCommand::Setup {
                command: SetupCommand::External(arguments)
            } if arguments == ["player", "--dry-run"]
        ));
        assert!(matches!(
            ShellCommand::try_parse_from(["vapor", "setup", "developer", "install", "--dry-run"]).unwrap(),
            ShellCommand::Setup {
                command: SetupCommand::External(arguments)
            } if arguments == ["developer", "install", "--dry-run"]
        ));
    }

    #[test]
    fn app_lifecycle_actions_are_forwarded_to_the_managed_installer() {
        assert!(matches!(
            ShellCommand::try_parse_from(["vapor", "app", "uninstall", "--confirm"]).unwrap(),
            ShellCommand::App {
                command: super::AppCommand::External(arguments)
            } if arguments == ["uninstall", "--confirm"]
        ));
    }

    #[test]
    fn setup_restore_requires_a_profile_and_accepts_superworkspace_override() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "setup",
                "restore",
                "--profile",
                "developer.json",
                "--super-workspace",
                "Vapor"
            ])
            .unwrap(),
            ShellCommand::Setup {
                command: SetupCommand::Restore { profile, super_workspace }
            } if profile == PathBuf::from("developer.json")
                && super_workspace == Some(PathBuf::from("Vapor"))
        ));
        assert!(ShellCommand::try_parse_from(["vapor", "setup", "restore"]).is_err());
    }
}

#[cfg(test)]
mod candidate_parse_tests {
    use super::{RootCommand, ShellCommand};
    use clap::Parser;
    use std::path::PathBuf;

    #[test]
    fn standalone_package_accepts_explicit_cross_platform_inputs() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "root",
                "package-standalone",
                "--source-root",
                "Client",
                "--stage-root",
                "stage",
                "--platform",
                "windows-x86_64",
                "--version",
                "0.5.0-pre-alpha-0.1.9",
                "--output",
                "vapor-windows.tar.gz"
            ])
            .unwrap(),
            ShellCommand::Root {
                command: RootCommand::PackageStandalone {
                    source_root,
                    stage_root,
                    platform: super::StandalonePackagePlatform::WindowsX86_64,
                    version,
                    output,
                }
            } if source_root == PathBuf::from("Client")
                && stage_root == PathBuf::from("stage")
                && version == "0.5.0-pre-alpha-0.1.9"
                && output == PathBuf::from("vapor-windows.tar.gz")
        ));
        assert!(
            ShellCommand::try_parse_from([
                "vapor",
                "root",
                "package-standalone",
                "--source-root",
                "Client",
                "--stage-root",
                "stage",
                "--platform",
                "macos",
                "--version",
                "0.5.0-pre-alpha-0.1.9",
                "--output",
                "vapor-linux.tar.gz"
            ])
            .is_err()
        );
    }

    #[test]
    fn release_candidate_packaging_accepts_both_independent_stages() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "root",
                "package-release-candidate",
                "--source-root",
                "repo",
                "--linux-stage-root",
                "linux-stage",
                "--windows-stage-root",
                "windows-stage",
                "--platform-source-root",
                "platform",
                "--openssh-root",
                "openssh",
                "--output-dir",
                "candidate",
                "--bootstrap-version",
                "0.5.0-pre-alpha-0.1.9",
                "--bootstrap-version",
                "0.5.0-pre-alpha-0.1.10"
            ])
            .unwrap(),
            ShellCommand::Root {
                command: RootCommand::PackageReleaseCandidate {
                    source_root,
                    linux_stage_root,
                    windows_stage_root,
                    platform_source_root,
                    openssh_root,
                    output_dir,
                    bootstrap_versions,
                }
            } if source_root == PathBuf::from("repo")
                && linux_stage_root == PathBuf::from("linux-stage")
                && windows_stage_root == PathBuf::from("windows-stage")
                && platform_source_root == PathBuf::from("platform")
                && openssh_root == PathBuf::from("openssh")
                && output_dir == PathBuf::from("candidate")
                && bootstrap_versions == vec![
                    "0.5.0-pre-alpha-0.1.9".to_owned(),
                    "0.5.0-pre-alpha-0.1.10".to_owned()
                ]
        ));
    }

    #[test]
    fn candidate_defaults_to_local_only() {
        assert!(matches!(ShellCommand::try_parse_from([
            "vapor", "root", "candidate", "--version", "0.5.0-pre-alpha-0.1.7"
        ]).unwrap(), ShellCommand::Root { command: RootCommand::Candidate {
            version: Some(version), submit: false, submit_existing: None,
        }} if version == "0.5.0-pre-alpha-0.1.7"));
    }

    #[test]
    fn candidate_submission_requires_an_explicit_option() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "root",
                "candidate",
                "--version",
                "0.5.0-pre-alpha-0.1.7",
                "--submit"
            ])
            .unwrap(),
            ShellCommand::Root {
                command: RootCommand::Candidate { submit: true, .. }
            }
        ));
        assert!(matches!(ShellCommand::try_parse_from([
            "vapor", "root", "candidate", "--submit-existing", "candidate-directory"
        ]).unwrap(), ShellCommand::Root { command: RootCommand::Candidate {
            version: None, submit: false, submit_existing: Some(directory)
        }} if directory.to_str() == Some("candidate-directory")));
    }

    #[test]
    fn candidate_rejects_missing_version_or_conflicting_resume_options() {
        assert!(ShellCommand::try_parse_from(["vapor", "root", "candidate"]).is_err());
        assert!(
            ShellCommand::try_parse_from([
                "vapor",
                "root",
                "candidate",
                "--submit-existing",
                "saved",
                "--version",
                "0.5.0-pre-alpha-0.1.7"
            ])
            .is_err()
        );
        assert!(
            ShellCommand::try_parse_from([
                "vapor",
                "root",
                "candidate",
                "--submit-existing",
                "saved",
                "--submit"
            ])
            .is_err()
        );
    }

    #[test]
    fn publish_candidate_requires_exact_tag_and_validation_run_id() {
        assert!(matches!(ShellCommand::try_parse_from([
            "vapor", "root", "publish-candidate", "--candidate-tag",
            "vapor-candidate-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "--validation-run-id", "12345"
        ]).unwrap(), ShellCommand::Root { command: RootCommand::PublishCandidate {
            candidate_tag, validation_run_id: 12345,
        }} if candidate_tag.starts_with("vapor-candidate-")));
        assert!(
            ShellCommand::try_parse_from([
                "vapor",
                "root",
                "publish-candidate",
                "--candidate-tag",
                "vapor-candidate-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
            ])
            .is_err()
        );
    }
}

#[cfg(test)]
mod root_deploy_profile_tests {
    use super::{RootCommand, ShellCommand};
    use clap::Parser;

    #[test]
    fn root_deploy_accepts_explicit_release_profile() {
        let parsed = ShellCommand::try_parse_from([
            "vapor",
            "root",
            "deploy",
            "--release",
            "--host-only",
            "--skip-docs",
        ])
        .unwrap();
        assert!(matches!(
            parsed,
            ShellCommand::Root {
                command: RootCommand::Deploy { release: true, .. }
            }
        ));
    }
}

#[cfg(test)]
mod bundled_installer_parse_tests {
    use super::{ShellCommand, SourceCommand, WorkspaceCommand};
    use clap::Parser;

    #[test]
    fn source_clone_is_available_through_vapor_source() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "source",
                "clone",
                "Vapor-Client",
                "--dry-run"
            ])
            .unwrap(),
            ShellCommand::Source {
                command: SourceCommand::External(arguments)
            } if arguments == ["clone", "Vapor-Client", "--dry-run"]
        ));
    }

    #[test]
    fn workspace_creation_is_available_through_vapor_workspace() {
        assert!(matches!(
            ShellCommand::try_parse_from([
                "vapor",
                "workspace",
                "create",
                "--path",
                "/tmp/vapor-workspace",
                "--dry-run"
            ])
            .unwrap(),
            ShellCommand::Workspace {
                command: WorkspaceCommand::External(arguments)
            } if arguments == ["create", "--path", "/tmp/vapor-workspace", "--dry-run"]
        ));
    }
}

#[cfg(test)]
mod bundled_ide_parse_tests {
    use super::{IdeCommand, ShellCommand};
    use clap::Parser;

    #[test]
    fn ide_sync_is_available_through_vapor_ide() {
        assert!(matches!(
            ShellCommand::try_parse_from(["vapor", "ide", "sync"]).unwrap(),
            ShellCommand::Ide {
                command: IdeCommand::External(arguments)
            } if arguments == ["sync"]
        ));
    }
}
