//! Application startup and the interactive read/evaluate loop.

use crate::{
    app_local_tools,
    command::{
        self, AppCommand, CleanupCommand, ClientCommand, ContentCommand, Control,
        DiagnosticsCommand, LaunchCommand, PlatformCommand, ProviderCommand, RootCommand,
        ScriptCommand, SetupCommand, ShellCommand, SnapshotCommand, SourceCommand, TaskCommand,
        WorkspaceCommand,
    },
    diagnostics::{self, CaptureOptions},
    discovery::EnvironmentPaths,
    launch_session,
    metadata::MetadataFormat,
    prompt::VaporPrompt,
    state::ShellState,
};
use clap::{Parser, Subcommand, error::ErrorKind};
use clap_repl::{ClapEditor, ReadCommandOutput};
use std::{
    ffi::OsString,
    io::{self, Write},
};

enum StartupMode {
    Repl { startup_script: Option<String> },
    Direct(ShellCommand),
    Exit,
}

struct Startup {
    mode: StartupMode,
    diagnostics: CaptureOptions,
}

/// Discover the containing Vapor workspace and run the interactive shell.
///
/// # Errors
///
/// Returns an error before entering the REPL when executable discovery, root
/// manifest validation, or initial state construction fails.
pub fn run() -> Result<(), String> {
    let startup = parse_startup()?;
    if let StartupMode::Direct(ShellCommand::Root {
        command: command @ RootCommand::StageStandalone { .. },
    }) = &startup.mode
    {
        let source_root = std::env::current_dir()
            .map_err(|error| format!("failed to resolve the invocation directory: {error}"))?;
        return command::execute_standalone_stage_from_source(command, &source_root);
    }
    if let StartupMode::Direct(ShellCommand::Root {
        command: command @ RootCommand::PackageStandalone { .. },
    }) = &startup.mode
    {
        return command::execute_standalone_package(command);
    }
    if let StartupMode::Direct(ShellCommand::Root {
        command: command @ RootCommand::PackageReleaseCandidate { .. },
    }) = &startup.mode
    {
        return command::execute_release_candidate_package(command);
    }
    if matches!(startup.mode, StartupMode::Exit) {
        return Ok(());
    }

    diagnostics::init_from_current_exe(startup.diagnostics);
    let result = match startup.mode {
        StartupMode::Direct(ShellCommand::Client { command }) => command::execute_client(command),
        StartupMode::Direct(ShellCommand::Platform { command }) => {
            command::execute_platform_ssh(command)
        }
        StartupMode::Direct(ShellCommand::Setup { command }) => command::execute_setup(command),
        StartupMode::Direct(ShellCommand::App { command }) => command::execute_app(command),
        StartupMode::Direct(ShellCommand::Workspace { command }) => {
            command::execute_workspace(command)
        }
        mode => run_inner(mode),
    };
    if let Err(error) = &result {
        diagnostics::event(format!("run error: {error}"));
    }
    diagnostics::finish(result.is_ok());
    result
}

fn run_inner(startup: StartupMode) -> Result<(), String> {
    diagnostics::event(format!("startup mode: {}", startup.diagnostic_label()));
    diagnostics::record_startup_mode(startup.diagnostic_label());

    diagnostics::event("startup: discovering installation");
    let installation = EnvironmentPaths::discover_installation()?;
    diagnostics::record_installation(&installation);
    diagnostics::event(format!(
        "installation: {} ({})",
        installation.root().display(),
        installation.identity_id()
    ));
    let mut state = ShellState::closed(installation);
    let restore_source = match &startup {
        StartupMode::Repl { .. } => true,
        StartupMode::Direct(command) => command.requires_saved_source_context(),
        StartupMode::Exit => false,
    };
    if restore_source {
        diagnostics::event("startup: restoring saved source selection");
        open_saved_source(&mut state)?;
        diagnostics::event("startup: saved source selection restored");
    }
    diagnostics::record_source_context(state.source());

    if let StartupMode::Direct(command) = startup {
        diagnostics::event(format!("direct command: {command:?}"));
        diagnostics::record_direct_command(format!("{command:?}"));
        diagnostics::step(format!("direct command: {command:?}"));
        command::execute(command, &mut state)?;
        return Ok(());
    }

    let StartupMode::Repl { startup_script } = startup else {
        unreachable!("direct and exit startup modes returned before the REPL")
    };
    if let Some(script) = startup_script {
        print_startup_script_header(&script);
        diagnostics::event(format!("startup script: {script}"));
        diagnostics::record_startup_script(&script);
        diagnostics::step(format!("startup script: {script}"));
        if let Err(error) = command::run_script(&script, false, &mut state) {
            diagnostics::record_error(format!("startup script error: {error}"));
            eprintln!("error: {error}");
        }
        println!();
        println!("The Vapor shell is still open. Use `help` for commands or `exit` to close it.");
        println!();
    } else {
        print_startup_overview(&state);
    }

    run_shell(state);
    Ok(())
}

fn print_startup_script_header(script: &str) {
    println!("Vapor Shell");
    println!();
    println!("Startup script");
    println!("  {script}");
    println!();
}

fn print_startup_overview(state: &ShellState) {
    let installation = state.installation();
    let tool_status = app_local_tools::inspect(installation);
    let installer_failure = launch_session::installer_bootstrap_failure(installation.vapor_root());

    println!("Vapor Shell");
    println!();
    println!("Status");
    println!("  App root: {}", installation.root().display());
    let runtime_tools_ready = [
        vapor_core::product_layout::state_root_for(&installation.vapor_root())
            .ok()
            .map(|state| state.join("installer/player.toml")),
        Some(
            installation
                .root()
                .join(".vapor/state/installer/player.toml"),
        ),
    ]
    .into_iter()
    .flatten()
    .find_map(|path| std::fs::read_to_string(path).ok())
    .is_some_and(|receipt| {
        receipt
            .lines()
            .any(|line| line.trim() == "state = \"ready\"")
    });
    println!(
        "  Player setup: {}",
        if runtime_tools_ready {
            "ready"
        } else {
            "not installed"
        }
    );
    println!(
        "  Development tools: {}",
        if tool_status.complete() {
            "ready"
        } else {
            "not installed"
        }
    );
    if let Some(failure) = &installer_failure {
        println!("  Installer: failed");
        println!("    error: {}", failure.message());
        if let Some(log) = failure.log() {
            println!("    log: {}", log.display());
        }
        println!("    command: vapor setup player");
    }
    match state.source() {
        Some(source) => {
            println!("  Source project: {}", source.id());
            println!("    root: {}", source.root().display());
        }
        None => println!("  Source project: none open"),
    }

    println!();
    println!("Next");
    if installer_failure.is_some() {
        println!("  run `vapor setup player`");
    } else if !runtime_tools_ready {
        println!("  vapor setup player");
    } else if !tool_status.complete() && state.source().is_some() {
        println!("  vapor setup developer install");
    } else if state.source().is_none() {
        println!("  launch default");
    } else {
        println!("  validate");
    }

    println!();
    println!("Use `help` for commands. Use `exit` to close Vapor.");
    println!();
}

fn parse_startup() -> Result<Startup, String> {
    if std::env::args_os().len() <= 1 {
        return Ok(Startup {
            mode: StartupMode::Repl {
                startup_script: None,
            },
            diagnostics: CaptureOptions::disabled(),
        });
    }

    match HostCommand::try_parse() {
        Ok(command) => command.into_startup_mode(),
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) =>
        {
            error
                .print()
                .map_err(|print_error| print_error.to_string())?;
            Ok(Startup {
                mode: StartupMode::Exit,
                diagnostics: CaptureOptions::disabled(),
            })
        }
        Err(host_error) => match ShellCommand::try_parse() {
            Ok(_) => Err(shell_only_error()),
            Err(shell_error)
                if matches!(
                    shell_error.kind(),
                    ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
                ) =>
            {
                shell_error
                    .print()
                    .map_err(|print_error| print_error.to_string())?;
                eprintln!(
                    "note: this is shell command help; run `vapor` to enter the shell or use `vapor task run NAME --workspace PATH`"
                );
                Ok(Startup {
                    mode: StartupMode::Exit,
                    diagnostics: CaptureOptions::disabled(),
                })
            }
            Err(_) => Err(host_error.to_string()),
        },
    }
}

fn shell_only_error() -> String {
    "this command must run inside the interactive Vapor shell\nhelp: run `vapor` to enter the shell, or run a repository task with `vapor task run NAME --workspace PATH`"
        .to_owned()
}

#[derive(Debug, Parser)]
#[command(
    name = "vapor",
    bin_name = "vapor",
    about = "Open Vapor Shell or run a Vapor workflow command",
    after_help = "Run `vapor` with no command to enter the interactive Shell.\nUse `vapor launch --current-workspace` from inside a workspace to run its default source configuration.\nUse `vapor branch status` to inspect branches, `vapor branch refresh --repository NAME --remote REMOTE` to refresh remote-tracking refs, and `vapor branch pull preview ...` / `pull confirm ...` to review and apply one fast-forward.\nUse `vapor branch task start ID --repository NAME` to start linked work, `vapor branch task attach ID --repository NAME --branch NAME --base NAME` to register an existing branch, and `vapor branch task show ID` to inspect it. Preview with `vapor branch task preview ID`, then integrate using the printed token with `vapor branch task integrate ID --confirm-plan TOKEN`.\nList validated repository recipes with `vapor task list [--workspace PATH]`; run one with `vapor task run NAME --workspace PATH`.\nUse `vapor --startup-script NAME` to run an app/source script before the prompt.\nUse `vapor ide status`, `vapor ide repair`, or `vapor ide sync` for project-local RustRover state. Use `vapor app install|update|repair|uninstall` for the Vapor app lifecycle. Use `vapor workspace create` and `vapor source clone` to prepare source workspaces. Use `vapor setup player`, `vapor setup repair`, and `vapor setup developer install` for setup actions. Use `vapor setup inspect`, `vapor setup export`, and `vapor setup restore` for setup profiles.\nUse source commands to choose the project you want Vapor to work with."
)]
struct HostCommand {
    /// Capture this run for explicit private-test diagnostics handling.
    #[arg(long, global = true)]
    send_diagnostics: bool,
    /// Run `resources/vapor/vapor-scripts/<NAME>.vapor` before entering the interactive shell.
    #[arg(long, value_name = "NAME")]
    startup_script: Option<String>,
    #[command(subcommand)]
    command: Option<HostSubcommand>,
}

#[derive(Debug, Subcommand)]
enum HostSubcommand {
    /// Launch a playable Vapor composition.
    Launch {
        #[arg(long)]
        current_workspace: bool,
        /// Mark this local development run as a profiling session.
        #[arg(long)]
        profiling: bool,
        #[command(subcommand)]
        command: Option<LaunchCommand>,
    },
    /// Manage Vapor's standalone app installation and releases.
    App {
        #[command(subcommand)]
        command: AppCommand,
    },
    /// Create or manage Vapor's source workspace.
    Workspace {
        #[command(subcommand)]
        command: WorkspaceCommand,
    },
    /// Inspect project-local IDE state or synchronize IDE workflows.
    Ide {
        #[command(subcommand)]
        command: crate::command::IdeCommand,
    },
    /// Build and locally deploy the Vapor Client workspace from source.
    Client {
        #[command(subcommand)]
        command: ClientCommand,
    },
    /// Request temporary, operator-approved Platform SSH access.
    Platform {
        #[command(subcommand)]
        command: PlatformCommand,
    },
    /// Manage authored source roots.
    Source {
        #[command(subcommand)]
        command: SourceCommand,
    },
    /// Manage setup lifecycle and portable setup profiles.
    Setup {
        #[command(subcommand)]
        command: SetupCommand,
    },
    /// Inspect branches across Vapor's registered Superworkspace.
    Branch {
        #[command(subcommand)]
        command: crate::command::BranchCommand,
    },
    /// Print the standalone Vapor home.
    Installation,
    /// Inspect or remove selected generated data in the canonical Vapor home.
    Cleanup {
        #[command(subcommand)]
        command: CleanupCommand,
    },
    /// Print the app-local binary directory.
    Binaries,
    /// Print the app-local library directory.
    Libraries,
    /// Report resolved metadata for the remembered/open source.
    Metadata {
        #[arg(long, value_enum, default_value_t)]
        format: MetadataFormat,
    },
    /// Run content lifecycle operations against the remembered/open source.
    Content {
        #[command(subcommand)]
        command: ContentCommand,
    },
    /// Run root app/depot operations against the remembered/open source.
    Root {
        #[command(subcommand)]
        command: RootCommand,
    },
    /// Prepare a local Vapor-managed Cargo snapshot candidate for measurement.
    Snapshot {
        #[command(subcommand)]
        command: SnapshotCommand,
    },
    /// Run a source-controlled Vapor script.
    Script {
        #[command(subcommand)]
        command: ScriptCommand,
    },
    /// Run a repository task through Vapor.
    Task {
        #[command(subcommand)]
        command: TaskCommand,
    },
    /// Inspect or link external developer providers.
    Provider {
        #[command(subcommand)]
        command: ProviderCommand,
    },
    /// Author workspaces and content, and manage SDK release operations.
    Sdk {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<OsString>,
    },
    /// Inspect or ship private-test launch diagnostics.
    Diagnostics {
        #[command(subcommand)]
        command: DiagnosticsCommand,
    },
}

impl HostCommand {
    fn into_startup_mode(self) -> Result<Startup, String> {
        let diagnostics = CaptureOptions {
            enabled: self.send_diagnostics,
            upload: self.send_diagnostics,
        };
        match (self.startup_script, self.command) {
            (Some(script), None) => Ok(Startup {
                mode: StartupMode::Repl {
                    startup_script: Some(script),
                },
                diagnostics,
            }),
            (None, Some(command)) => Ok(Startup {
                mode: StartupMode::Direct(command.into_shell_command()),
                diagnostics,
            }),
            (None, None) => Ok(Startup {
                mode: StartupMode::Repl {
                    startup_script: None,
                },
                diagnostics,
            }),
            (Some(_), Some(_)) => Err(
                "--startup-script enters the interactive shell and cannot be combined with a one-shot command"
                    .to_owned(),
            ),
        }
    }
}

impl HostSubcommand {
    fn into_shell_command(self) -> ShellCommand {
        match self {
            HostSubcommand::Launch {
                current_workspace,
                profiling,
                command,
            } => ShellCommand::Launch {
                current_workspace,
                profiling,
                command,
            },
            HostSubcommand::App { command } => ShellCommand::App { command },
            HostSubcommand::Workspace { command } => ShellCommand::Workspace { command },
            HostSubcommand::Ide { command } => ShellCommand::Ide { command },
            HostSubcommand::Client { command } => ShellCommand::Client { command },
            HostSubcommand::Platform { command } => ShellCommand::Platform { command },
            HostSubcommand::Source { command } => ShellCommand::Source { command },
            HostSubcommand::Setup { command } => ShellCommand::Setup { command },
            HostSubcommand::Branch { command } => ShellCommand::Branch { command },
            HostSubcommand::Installation => ShellCommand::Installation,
            HostSubcommand::Cleanup { command } => ShellCommand::Cleanup { command },
            HostSubcommand::Binaries => ShellCommand::Binaries,
            HostSubcommand::Libraries => ShellCommand::Libraries,
            HostSubcommand::Metadata { format } => ShellCommand::Metadata { format },
            HostSubcommand::Content { command } => ShellCommand::Content { command },
            HostSubcommand::Root { command } => ShellCommand::Root { command },
            HostSubcommand::Snapshot { command } => ShellCommand::Snapshot { command },
            HostSubcommand::Script { command } => ShellCommand::Script { command },
            HostSubcommand::Task { command } => ShellCommand::Task { command },
            HostSubcommand::Provider { command } => ShellCommand::Provider { command },
            HostSubcommand::Sdk { args } => ShellCommand::Sdk { args },
            HostSubcommand::Diagnostics { command } => ShellCommand::Diagnostics { command },
        }
    }
}

impl StartupMode {
    fn diagnostic_label(&self) -> &'static str {
        match self {
            Self::Repl {
                startup_script: Some(_),
            } => "repl-with-startup-script",
            Self::Repl {
                startup_script: None,
            } => "repl",
            Self::Direct(_) => "direct",
            Self::Exit => "exit",
        }
    }
}

fn open_saved_source(state: &mut ShellState) -> Result<(), String> {
    if let Some(source) = command::active_source_root(state)? {
        match EnvironmentPaths::from_installation_and_source_path(
            state.installation().clone(),
            &source,
        ) {
            Ok(paths) => command::print_warnings(state.open_paths(paths)?),
            Err(error) => {
                eprintln!("warning: active source is invalid: {error}");
                eprintln!(
                    "hint: choose another source with `source open NAME` or clear it with `source close`"
                );
            }
        }
    }
    Ok(())
}

fn run_shell(mut state: ShellState) {
    if std::env::var_os("VAPOR_PLAIN_INPUT").is_some() {
        run_plain_input_shell(state);
        return;
    }

    let mut editor = ClapEditor::<ShellCommand>::builder()
        .with_prompt(prompt_for(&state))
        .build();

    loop {
        editor.set_prompt(prompt_for(&state));

        match editor.read_command() {
            ReadCommandOutput::Command(command) => {
                let summary = format!("{command:?}");
                diagnostics::step(format!("shell command: {summary}"));
                match command::execute(command, &mut state) {
                    Ok(Control::Continue) => {
                        diagnostics::event(format!("shell command ok: {summary}"));
                    }
                    Ok(Control::Exit) => {
                        diagnostics::event("shell command requested exit");
                        break;
                    }
                    Err(error) => {
                        diagnostics::record_error(format!(
                            "shell command error: {summary}: {error}"
                        ));
                        eprintln!("error: {error}");
                    }
                }
            }
            ReadCommandOutput::EmptyLine | ReadCommandOutput::CtrlC => {}
            ReadCommandOutput::CtrlD => break,
            ReadCommandOutput::ClapError(error) => {
                let _ = error.print();
            }
            ReadCommandOutput::ShlexError => {
                eprintln!("error: input contains invalid or unclosed quoting");
            }
            ReadCommandOutput::ReedlineError(error) => {
                eprintln!("error: terminal input failed: {error}");
                break;
            }
        }
    }
}

/// Run the shell using the operating system's normal echoed line input.
///
/// Some Windows console hosts do not repaint the editable input line reliably
/// through Reedline. The launch wrapper opts into this simpler input path there
/// so typed commands remain visible and usable.
fn run_plain_input_shell(mut state: ShellState) {
    let stdin = io::stdin();
    let mut line = String::new();

    loop {
        print!("{}> ", state.prompt_context());
        if let Err(error) = io::stdout().flush() {
            eprintln!("error: terminal output failed: {error}");
            break;
        }

        line.clear();
        match stdin.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(error) => {
                eprintln!("error: terminal input failed: {error}");
                break;
            }
        }

        let Some(command) = parse_plain_input(&line) else {
            continue;
        };
        let summary = format!("{command:?}");
        diagnostics::step(format!("shell command: {summary}"));
        match command::execute(command, &mut state) {
            Ok(Control::Continue) => {
                diagnostics::event(format!("shell command ok: {summary}"));
            }
            Ok(Control::Exit) => {
                diagnostics::event("shell command requested exit");
                break;
            }
            Err(error) => {
                diagnostics::record_error(format!("shell command error: {summary}: {error}"));
                eprintln!("error: {error}");
            }
        }
    }
}

fn parse_plain_input(line: &str) -> Option<ShellCommand> {
    let words = match shlex::split(line) {
        Some(words) => words,
        None => {
            eprintln!("error: input contains invalid or unclosed quoting");
            return None;
        }
    };
    if words.is_empty() {
        return None;
    }

    let arguments = std::iter::once("vapor".to_owned())
        .chain(words)
        .collect::<Vec<_>>();
    match ShellCommand::try_parse_from(arguments) {
        Ok(command) => Some(command),
        Err(error) => {
            let _ = error.print();
            None
        }
    }
}

fn prompt_for(state: &ShellState) -> Box<VaporPrompt> {
    Box::new(VaporPrompt::new(state.prompt_context()))
}

#[cfg(test)]
mod plain_input_tests {
    use super::parse_plain_input;
    use crate::command::ShellCommand;

    #[test]
    fn plain_input_parses_commands_after_shell_quoting() {
        assert!(matches!(
            parse_plain_input("exit"),
            Some(ShellCommand::Exit)
        ));
        assert!(parse_plain_input("  \t ").is_none());
        assert!(parse_plain_input("source open 'unfinished").is_none());
        assert!(matches!(
            parse_plain_input("source open 'My Workspace'"),
            Some(ShellCommand::Source {
                command: crate::command::SourceCommand::Open { source }
            }) if source == "My Workspace"
        ));
    }
}

#[cfg(test)]
mod host_snapshot_command_tests {
    use super::{HostCommand, StartupMode};
    use crate::command::{ShellCommand, SnapshotCommand};
    use clap::Parser;

    #[test]
    fn local_snapshot_preparation_is_a_one_shot_vapor_command() {
        let startup = HostCommand::try_parse_from([
            "vapor",
            "snapshot",
            "prepare-local",
            "--max-index-bytes",
            "65536",
            "--max-entries",
            "1000000",
            "--max-file-bytes",
            "68719476736",
            "--max-path-bytes",
            "4096",
            "--max-compressed-bytes",
            "17179869184",
        ])
        .expect("host command parses the local candidate operation")
        .into_startup_mode()
        .expect("one-shot operation has no startup-script conflict");

        assert!(matches!(
            startup.mode,
            StartupMode::Direct(ShellCommand::Snapshot {
                command: SnapshotCommand::PrepareLocal { .. }
            })
        ));
    }
}

#[cfg(test)]
mod host_branch_command_tests {
    use super::{HostCommand, StartupMode};
    use crate::command::{BranchCommand, BranchConflictCommand, ShellCommand};
    use clap::Parser;

    #[test]
    fn branch_status_is_available_as_a_one_shot_vapor_command() {
        let startup = HostCommand::try_parse_from(["vapor", "branch", "status"])
            .expect("host command parses")
            .into_startup_mode()
            .expect("one-shot command has no startup-script conflict");

        assert!(matches!(
            startup.mode,
            StartupMode::Direct(ShellCommand::Branch {
                command: BranchCommand::Status
            })
        ));
    }

    #[test]
    fn branch_changes_is_available_as_a_one_shot_vapor_command() {
        let startup = HostCommand::try_parse_from([
            "vapor",
            "branch",
            "changes",
            "--repository",
            "Vapor-CLI",
        ])
        .expect("host command parses")
        .into_startup_mode()
        .expect("one-shot command has no startup-script conflict");

        assert!(matches!(
            startup.mode,
            StartupMode::Direct(ShellCommand::Branch {
                command: BranchCommand::Changes { repositories }
            }) if repositories == ["Vapor-CLI"]
        ));
    }

    #[test]
    fn branch_diff_is_available_as_a_one_shot_vapor_command() {
        let startup = HostCommand::try_parse_from([
            "vapor",
            "branch",
            "diff",
            "--repository",
            "Vapor-CLI",
            "--unstaged",
        ])
        .expect("host command parses")
        .into_startup_mode()
        .expect("one-shot command has no startup-script conflict");

        assert!(matches!(
            startup.mode,
            StartupMode::Direct(ShellCommand::Branch {
                command: BranchCommand::Diff {
                    repository,
                    staged: false,
                    unstaged: true,
                    paths
                }
            }) if repository == "Vapor-CLI" && paths.is_empty()
        ));
    }

    #[test]
    fn branch_log_is_available_as_a_one_shot_vapor_command() {
        let startup = HostCommand::try_parse_from([
            "vapor",
            "branch",
            "log",
            "--repository",
            "Vapor-CLI",
            "--branch",
            "dev",
            "--limit",
            "12",
        ])
        .expect("host command parses")
        .into_startup_mode()
        .expect("one-shot command has no startup-script conflict");

        assert!(matches!(
            startup.mode,
            StartupMode::Direct(ShellCommand::Branch {
                command: BranchCommand::Log {
                    repository,
                    branch,
                    limit: 12
                }
            }) if repository == "Vapor-CLI" && branch.as_deref() == Some("dev")
        ));
    }

    #[test]
    fn branch_conflict_resolution_is_available_as_a_one_shot_vapor_command() {
        let startup = HostCommand::try_parse_from([
            "vapor",
            "branch",
            "conflict",
            "resolve",
            "--repository",
            "Vapor-CLI",
            "--path",
            "README.md",
            "--choice",
            "theirs",
        ])
        .expect("host command parses")
        .into_startup_mode()
        .expect("one-shot command has no startup-script conflict");

        assert!(matches!(
            startup.mode,
            StartupMode::Direct(ShellCommand::Branch {
                command: BranchCommand::Conflict {
                    command: BranchConflictCommand::Resolve {
                        repository,
                        path,
                        choice: crate::command::BranchConflictChoice::Theirs
                    }
                }
            }) if repository == "Vapor-CLI" && path == "README.md"
        ));
    }

    #[test]
    fn branch_task_show_is_available_as_a_one_shot_vapor_command() {
        let startup = HostCommand::try_parse_from(["vapor", "branch", "task", "show", "task-17"])
            .expect("host command parses")
            .into_startup_mode()
            .expect("one-shot command has no startup-script conflict");

        assert!(matches!(
            startup.mode,
            StartupMode::Direct(ShellCommand::Branch {
                command: BranchCommand::Task {
                    command: crate::command::BranchTaskCommand::Show { id }
                }
            }) if id == "task-17"
        ));
    }

    #[test]
    fn branch_task_checkout_is_available_as_a_one_shot_vapor_command() {
        let startup = HostCommand::try_parse_from([
            "vapor",
            "branch",
            "task",
            "checkout",
            "task-17",
            "--repository",
            "Vapor-CLI",
        ])
        .expect("host command parses")
        .into_startup_mode()
        .expect("one-shot command has no startup-script conflict");

        assert!(matches!(
            startup.mode,
            StartupMode::Direct(ShellCommand::Branch {
                command: BranchCommand::Task {
                    command: crate::command::BranchTaskCommand::Checkout { id, repository }
                }
            }) if id == "task-17" && repository == "Vapor-CLI"
        ));
    }

    #[test]
    fn branch_task_preview_and_integrate_are_available_as_one_shot_commands() {
        let preview = HostCommand::try_parse_from([
            "vapor",
            "branch",
            "task",
            "preview",
            "task-17",
            "--strategy",
            "ff-only",
        ])
        .expect("task preview command parses")
        .into_startup_mode()
        .expect("preview operation has no startup-script conflict");
        let integrate = HostCommand::try_parse_from([
            "vapor",
            "branch",
            "task",
            "integrate",
            "task-17",
            "--strategy",
            "ff-only",
            "--confirm-plan",
            "v1-0123456789abcdef",
        ])
        .expect("task integration command parses")
        .into_startup_mode()
        .expect("one-shot operation has no startup-script conflict");
        assert!(matches!(
            preview.mode,
            StartupMode::Direct(ShellCommand::Branch {
                command: BranchCommand::Task {
                    command: crate::command::BranchTaskCommand::Preview {
                        id,
                        strategy: crate::command::BranchTaskMergeStrategy::FfOnly,
                        ..
                    }
                }
            }) if id == "task-17"
        ));
        assert!(matches!(
            integrate.mode,
            StartupMode::Direct(ShellCommand::Branch {
                command: BranchCommand::Task {
                    command: crate::command::BranchTaskCommand::Integrate {
                        id,
                        confirm_plan,
                        strategy: crate::command::BranchTaskMergeStrategy::FfOnly,
                        ..
                    }
                }
            }) if id == "task-17" && confirm_plan == "v1-0123456789abcdef"
        ));
    }

    #[test]
    fn branch_push_confirmation_is_available_as_a_one_shot_command() {
        let startup = HostCommand::try_parse_from([
            "vapor",
            "branch",
            "push",
            "confirm",
            "--repository",
            "Vapor-CLI",
            "--remote",
            "origin",
            "--branch",
            "dev",
            "--confirm-plan",
            "p1-0123456789abcdef",
        ])
        .expect("one-shot push confirmation parses")
        .into_startup_mode()
        .expect("one-shot command has no startup-script conflict");

        assert!(matches!(
            startup.mode,
            StartupMode::Direct(ShellCommand::Branch {
                command: BranchCommand::Push {
                    command: crate::command::BranchPushCommand::Confirm {
                        repository,
                        remote,
                        branch,
                        confirm_plan,
                    }
                }
            }) if repository == "Vapor-CLI" && remote == "origin" && branch == "dev"
                && confirm_plan == "p1-0123456789abcdef"
        ));
    }

    #[test]
    fn branch_pull_preview_and_confirmation_are_available_as_one_shot_commands() {
        let preview = HostCommand::try_parse_from([
            "vapor",
            "branch",
            "pull",
            "preview",
            "--repository",
            "Vapor-CLI",
            "--remote",
            "origin",
            "--branch",
            "dev",
        ])
        .expect("one-shot pull preview parses")
        .into_startup_mode()
        .expect("one-shot command has no startup-script conflict");
        let confirm = HostCommand::try_parse_from([
            "vapor",
            "branch",
            "pull",
            "confirm",
            "--repository",
            "Vapor-CLI",
            "--remote",
            "origin",
            "--branch",
            "dev",
            "--confirm-plan",
            "r1-0123456789abcdef",
        ])
        .expect("one-shot pull confirmation parses")
        .into_startup_mode()
        .expect("one-shot command has no startup-script conflict");

        assert!(matches!(
            preview.mode,
            StartupMode::Direct(ShellCommand::Branch {
                command: BranchCommand::Pull {
                    command: crate::command::BranchPullCommand::Preview {
                        repository,
                        remote,
                        branch,
                    }
                }
            }) if repository == "Vapor-CLI" && remote == "origin" && branch == "dev"
        ));
        assert!(matches!(
            confirm.mode,
            StartupMode::Direct(ShellCommand::Branch {
                command: BranchCommand::Pull {
                    command: crate::command::BranchPullCommand::Confirm {
                        repository,
                        remote,
                        branch,
                        confirm_plan,
                    }
                }
            }) if repository == "Vapor-CLI" && remote == "origin" && branch == "dev"
                && confirm_plan == "r1-0123456789abcdef"
        ));
    }

    #[test]
    fn branch_refresh_is_available_as_a_one_shot_command() {
        let startup = HostCommand::try_parse_from([
            "vapor",
            "branch",
            "refresh",
            "--repository",
            "Vapor-CLI",
            "--remote",
            "origin",
        ])
        .expect("one-shot branch refresh parses")
        .into_startup_mode()
        .expect("one-shot command has no startup-script conflict");

        assert!(matches!(
            startup.mode,
            StartupMode::Direct(ShellCommand::Branch {
                command: BranchCommand::Refresh { repository, remote }
            }) if repository == "Vapor-CLI" && remote == "origin"
        ));
    }
}

#[cfg(test)]
mod setup_host_command_tests {
    use super::{HostCommand, HostSubcommand};
    use crate::command::{AppCommand, SetupCommand, WorkspaceCommand};
    use clap::Parser;

    #[test]
    fn setup_lifecycle_actions_are_available_as_direct_vapor_commands() {
        let parsed =
            HostCommand::try_parse_from(["vapor", "setup", "developer", "install", "--dry-run"])
                .expect("parse direct setup action");
        assert!(matches!(
            parsed.command,
            Some(HostSubcommand::Setup {
                command: SetupCommand::External(arguments)
            }) if arguments == ["developer", "install", "--dry-run"]
        ));

        let parsed = HostCommand::try_parse_from(["vapor", "app", "uninstall", "--confirm"])
            .expect("parse direct app lifecycle action");
        assert!(matches!(
            parsed.command,
            Some(HostSubcommand::App {
                command: AppCommand::External(arguments)
            }) if arguments == ["uninstall", "--confirm"]
        ));

        let parsed =
            HostCommand::try_parse_from(["vapor", "source", "clone", "Vapor-Client", "--dry-run"])
                .expect("parse direct source clone action");
        assert!(matches!(
            parsed.command,
            Some(HostSubcommand::Source {
                command: crate::command::SourceCommand::External(arguments)
            }) if arguments == ["clone", "Vapor-Client", "--dry-run"]
        ));

        let parsed = HostCommand::try_parse_from([
            "vapor",
            "workspace",
            "create",
            "--path",
            "/tmp/vapor-workspace",
            "--dry-run",
        ])
        .expect("parse direct workspace action");
        assert!(matches!(
            parsed.command,
            Some(HostSubcommand::Workspace {
                command: WorkspaceCommand::External(arguments)
            }) if arguments == ["create", "--path", "/tmp/vapor-workspace", "--dry-run"]
        ));

        let parsed = HostCommand::try_parse_from(["vapor", "ide", "sync"])
            .expect("parse direct IDE synchronization action");
        assert!(matches!(
            parsed.command,
            Some(HostSubcommand::Ide {
                command: crate::command::IdeCommand::External(arguments)
            }) if arguments == ["sync"]
        ));
    }
}
