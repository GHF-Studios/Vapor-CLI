//! Public command vocabulary accepted by Vapor CLI and its shell.

use crate::{metadata::MetadataFormat, workflow::ProjectSelection};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "vapor",
    bin_name = "vapor",
    after_help = "Run `help COMMAND` for details on one command group.\nNormal play launches the persistently selected composition; `launch default` is retained as a compatibility alias. Developer work starts with script-prepared tooling, then `source open SOURCE`."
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

    /// Inspect, export, or restore this Developer setup.
    Setup {
        /// Setup profile operation.
        #[command(subcommand)]
        command: SetupCommand,
    },

    /// Authorize and manage Vapor's optional GitHub Actions runner bridge.
    Actions {
        /// Local GitHub Actions bridge operation.
        #[command(subcommand)]
        command: ActionsBridgeCommand,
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
        !matches!(
            self,
            Self::Installation
                | Self::Binaries
                | Self::Libraries
                | Self::Provider { .. }
                | Self::Actions { .. }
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

/// Local authorization and repository runner management for GitHub Actions.
#[derive(Debug, Subcommand)]
pub enum ActionsBridgeCommand {
    /// Authorize Vapor through the GitHub App Device Flow.
    Authorize,
    /// Show local authorization and registered runner state.
    Status,
    /// Forget the locally stored rotating authorization token.
    #[command(name = "forget", alias = "forget-authorization")]
    ForgetAuthorization,
    /// Download and verify the pinned local Actions runner without registering it.
    InstallRunner,
    /// Register and start this host's per-user Actions runner.
    EnableRunner,
    /// Stop the runner service while retaining registration and installed files.
    DisableRunner,
    /// Unregister this host and remove only its Vapor-managed runner files.
    RemoveRunner,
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
}

/// Complete application/depot root operations.
#[derive(Debug, Subcommand)]
pub enum RootCommand {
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
    /// Stage release outputs as a standalone Vapor app under Vapor User Data.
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

/// Inspect, export, or restore a Developer setup profile.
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
mod actions_bridge_parse_tests {
    use super::{ActionsBridgeCommand, ShellCommand};
    use clap::Parser;

    fn parse(args: &[&str]) -> ActionsBridgeCommand {
        match ShellCommand::try_parse_from(args).expect("valid Actions bridge command") {
            ShellCommand::Actions { command } => command,
            other => panic!("expected Actions bridge command, got {other:?}"),
        }
    }

    #[test]
    fn exposes_authorize_status_and_forget_operations() {
        assert!(matches!(
            parse(&["vapor", "actions", "authorize"]),
            ActionsBridgeCommand::Authorize
        ));
        assert!(matches!(
            parse(&["vapor", "actions", "status"]),
            ActionsBridgeCommand::Status
        ));
        assert!(matches!(
            parse(&["vapor", "actions", "forget"]),
            ActionsBridgeCommand::ForgetAuthorization
        ));
        assert!(matches!(
            parse(&["vapor", "actions", "install-runner"]),
            ActionsBridgeCommand::InstallRunner
        ));
        assert!(matches!(
            parse(&["vapor", "actions", "enable-runner"]),
            ActionsBridgeCommand::EnableRunner
        ));
        assert!(matches!(
            parse(&["vapor", "actions", "disable-runner"]),
            ActionsBridgeCommand::DisableRunner
        ));
        assert!(matches!(
            parse(&["vapor", "actions", "remove-runner"]),
            ActionsBridgeCommand::RemoveRunner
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
