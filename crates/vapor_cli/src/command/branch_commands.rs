//! Read-only branch inspection across Vapor's declared workspace graph.

use super::{
    BranchCommand, BranchConflictChoice, BranchConflictCommand, BranchPullCommand,
    BranchPushCommand, BranchTaskCommand, BranchTaskLifetime, BranchTaskMergeStrategy, ShellState,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashSet, hash_map::DefaultHasher},
    ffi::OsString,
    fs,
    hash::{Hash, Hasher},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use vapor_core::{
    git_provider::{self, GitProvider},
    superworkspace::{SuperworkspaceRepository, VaporSuperworkspace},
};

pub(super) fn execute(command: BranchCommand, state: &ShellState) -> Result<(), String> {
    match command {
        BranchCommand::Status => execute_status(state),
        BranchCommand::List { repositories } => execute_list(&repositories, state),
        BranchCommand::Create {
            repository,
            name,
            from,
        } => execute_create(&repository, &name, from.as_deref(), state),
        BranchCommand::Checkout { repository, branch } => {
            execute_checkout(&repository, &branch, state)
        }
        BranchCommand::Refresh { repository, remote } => {
            execute_refresh(&repository, &remote, state)
        }
        BranchCommand::Changes { repositories } => execute_changes(&repositories, state),
        BranchCommand::Diff {
            repository,
            staged,
            unstaged,
            paths,
        } => execute_diff(&repository, staged, unstaged, &paths, state),
        BranchCommand::Log {
            repository,
            branch,
            limit,
        } => execute_log(&repository, branch.as_deref(), limit, state),
        BranchCommand::Conflict { command } => execute_conflict(command, state),
        BranchCommand::Stage { repository, paths } => execute_stage(&repository, &paths, state),
        BranchCommand::Unstage { repository, paths } => execute_unstage(&repository, &paths, state),
        BranchCommand::Commit {
            repository,
            message,
            paths,
        } => execute_commit(&repository, &message, &paths, state),
        BranchCommand::Push { command } => execute_push(command, state),
        BranchCommand::Pull { command } => execute_pull(command, state),
        BranchCommand::Task { command } => execute_task(command, state),
    }
}

fn execute_refresh(repository_name: &str, remote: &str, state: &ShellState) -> Result<(), String> {
    let (repository, git) = selected_repository(repository_name, state)?;
    refresh_remote_branches(&git, &repository.root, remote)?;
    println!(
        "Refreshed branch-tracking refs from '{remote}' in {}.",
        repository.name
    );
    println!("Local branches, checkout, index, and working tree were not changed.");
    println!("No tags, pruning, submodule recursion, or FETCH_HEAD update was performed.");
    Ok(())
}

fn refresh_remote_branches(git: &GitProvider, root: &Path, remote: &str) -> Result<(), String> {
    if remote.is_empty() || remote.starts_with('-') {
        return Err("remote must be an existing configured remote name".to_owned());
    }

    let remotes = git_for_repository(git, root, ["remote"])?;
    if !remotes.status.success() {
        return Err(command_failure(
            "could not list configured remotes",
            &remotes,
        ));
    }
    if !String::from_utf8_lossy(&remotes.stdout)
        .lines()
        .any(|configured| configured == remote)
    {
        return Err(format!(
            "remote '{remote}' is not configured in this repository"
        ));
    }

    let fetch_urls = git_for_repository(git, root, ["remote", "get-url", "--all", remote])?;
    if !fetch_urls.status.success() {
        return Err(remote_command_failure(
            "could not inspect the selected remote; no refs were changed",
            &fetch_urls,
        ));
    }
    let fetch_urls = String::from_utf8_lossy(&fetch_urls.stdout)
        .lines()
        .filter(|url| !url.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if fetch_urls.len() != 1 {
        return Err(format!(
            "remote '{remote}' resolves to {} fetch URLs; Vapor requires exactly one",
            fetch_urls.len()
        ));
    }

    let uploadpack_key = remote_config_key(remote, "uploadpack");
    let uploadpack = git_for_repository_args(
        git,
        root,
        [
            OsString::from("config"),
            OsString::from("--get-all"),
            uploadpack_key,
        ],
    )?;
    match uploadpack.status.code() {
        Some(0) if !uploadpack.stdout.is_empty() => {
            return Err(format!(
                "remote '{remote}' has a custom upload-pack command; Vapor refresh requires the standard transport"
            ));
        }
        Some(0) | Some(1) => {}
        _ => {
            return Err(command_failure(
                "could not inspect Git remote transport settings",
                &uploadpack,
            ));
        }
    }

    let tracking_pattern = format!("refs/remotes/{remote}/*");
    let valid_tracking_pattern = git_for_repository(
        git,
        root,
        [
            "check-ref-format",
            "--refspec-pattern",
            tracking_pattern.as_str(),
        ],
    )?;
    if !valid_tracking_pattern.status.success() {
        return Err(format!(
            "remote '{remote}' cannot map safely to remote-tracking refs"
        ));
    }

    let refspec = format!("+refs/heads/*:{tracking_pattern}");
    let fetch = git_for_repository(
        git,
        root,
        [
            "-c",
            "maintenance.auto=false",
            "fetch",
            "--atomic",
            "--no-tags",
            "--no-prune",
            "--no-recurse-submodules",
            "--no-write-fetch-head",
            "--quiet",
            remote,
            refspec.as_str(),
        ],
    )?;
    if !fetch.status.success() {
        return Err(remote_command_failure(
            "remote refresh failed; no remote-tracking refs were changed",
            &fetch,
        ));
    }

    Ok(())
}

fn execute_status(state: &ShellState) -> Result<(), String> {
    let source_state =
        vapor_core::source::source_state_at_vapor_root(&state.installation().vapor_root())
            .map_err(|error| error.to_string())?;
    let superworkspace_root = source_state.superworkspace.ok_or_else(|| {
        format!(
            "no Vapor Superworkspace is registered in {}\nhint: complete Vapor Developer setup or register a Superworkspace first",
            source_state.state_path.display()
        )
    })?;
    let superworkspace = VaporSuperworkspace::discover_from(&superworkspace_root)
        .map_err(|error| error.to_string())?;
    let git = git_provider::resolve()?;

    println!("Vapor Branch Status");
    println!("Superworkspace: {}", superworkspace.root.display());
    println!("Git: {} ({})", git.path().display(), git.version());
    println!("Repositories: {}", superworkspace.repositories.len());

    for repository in &superworkspace.repositories {
        println!();
        println!("{} [{}]", repository.name, repository.kind);
        match inspect_repository(&git, repository) {
            Ok(status) => print_status(&status),
            Err(error) => {
                println!("  status: unavailable");
                println!("  detail: {error}");
            }
        }
    }

    Ok(())
}

fn execute_list(requested_repositories: &[String], state: &ShellState) -> Result<(), String> {
    let superworkspace = registered_superworkspace(state)?;
    let repository_names = superworkspace
        .repositories
        .iter()
        .map(|repository| repository.name.clone())
        .collect::<Vec<_>>();
    let selected_names = if requested_repositories.is_empty() {
        repository_names
    } else {
        select_repositories(&repository_names, requested_repositories)?
    };
    let git = git_provider::resolve()?;

    println!("Vapor Branches");
    println!("Superworkspace: {}", superworkspace.root.display());
    println!("Git: {} ({})", git.path().display(), git.version());
    for repository in superworkspace
        .repositories
        .iter()
        .filter(|repository| selected_names.contains(&repository.name))
    {
        println!();
        println!("{} [{}]", repository.name, repository.kind);
        match list_branch_refs(&git, &repository.root) {
            Ok(inventory) => print_branch_refs(&inventory),
            Err(error) => {
                println!("  refs: unavailable");
                println!("  detail: {error}");
            }
        }
    }
    println!();
    println!("Remote-tracking refs are cached observations and may be stale; nothing was fetched.");
    Ok(())
}

fn execute_create(
    repository_name: &str,
    branch: &str,
    from: Option<&str>,
    state: &ShellState,
) -> Result<(), String> {
    let (repository, git) = selected_repository(repository_name, state)?;
    let commit = create_local_branch(&git, &repository.root, branch, from)?;
    println!(
        "Created local branch '{branch}' in {} at {}. The current checkout was not changed.",
        repository.name,
        short_commit(&commit)
    );
    Ok(())
}

fn create_local_branch(
    git: &GitProvider,
    root: &Path,
    branch: &str,
    from: Option<&str>,
) -> Result<String, String> {
    vapor_core::git_workspace::create_local_branch(git, root, branch, from)
}

fn execute_checkout(repository_name: &str, branch: &str, state: &ShellState) -> Result<(), String> {
    let (repository, git) = selected_repository(repository_name, state)?;
    let already_current = switch_existing_local_branch(&git, &repository, branch)?;
    if already_current {
        println!(
            "Branch '{branch}' is already checked out in {}.",
            repository.name
        );
    } else {
        println!(
            "Checked out local branch '{branch}' in {}.",
            repository.name
        );
    }
    Ok(())
}

type BranchRefInventory = vapor_core::git_workspace::GitBranchInventory;

fn list_branch_refs(git: &GitProvider, root: &Path) -> Result<BranchRefInventory, String> {
    vapor_core::git_workspace::inspect_branch_refs(git, root)
}

fn print_branch_refs(inventory: &BranchRefInventory) {
    print!("{}", format_branch_refs(inventory));
}

fn format_branch_refs(inventory: &BranchRefInventory) -> String {
    let mut rendered = String::new();
    if let Some(current) = &inventory.current {
        rendered.push_str(&format!(
            "  current: {}\n",
            escape_terminal_controls(current)
        ));
    } else {
        rendered.push_str("  current: detached HEAD\n");
    }
    rendered.push_str("  local:\n");
    if inventory.local.is_empty() {
        rendered.push_str("    (none)\n");
    }
    for branch in &inventory.local {
        let marker = if inventory.current.as_deref() == Some(branch.as_str()) {
            "*"
        } else {
            " "
        };
        rendered.push_str(&format!(
            "    {marker} {}\n",
            escape_terminal_controls(branch)
        ));
    }
    rendered.push_str("  cached remote-tracking:\n");
    if inventory.remote_tracking.is_empty() {
        rendered.push_str("    (none)\n");
    }
    for branch in &inventory.remote_tracking {
        rendered.push_str(&format!("      {}\n", escape_terminal_controls(branch)));
    }
    rendered
}

fn execute_changes(requested_repositories: &[String], state: &ShellState) -> Result<(), String> {
    let source_state =
        vapor_core::source::source_state_at_vapor_root(&state.installation().vapor_root())
            .map_err(|error| error.to_string())?;
    let superworkspace_root = source_state.superworkspace.ok_or_else(|| {
        format!(
            "no Vapor Superworkspace is registered in {}\nhint: complete Vapor Developer setup or register a Superworkspace first",
            source_state.state_path.display()
        )
    })?;
    let superworkspace = VaporSuperworkspace::discover_from(&superworkspace_root)
        .map_err(|error| error.to_string())?;
    let git = git_provider::resolve()?;
    let repository_names = superworkspace
        .repositories
        .iter()
        .map(|repository| repository.name.clone())
        .collect::<Vec<_>>();
    let selected_names = if requested_repositories.is_empty() {
        repository_names
    } else {
        select_repositories(&repository_names, requested_repositories)?
    };

    println!("Vapor Branch Changes");
    println!("Superworkspace: {}", superworkspace.root.display());
    println!("Git: {} ({})", git.path().display(), git.version());

    for repository in superworkspace
        .repositories
        .iter()
        .filter(|repository| selected_names.contains(&repository.name))
    {
        println!();
        println!("{} [{}]", repository.name, repository.kind);
        match inspect_repository_changes(&git, repository) {
            Ok((changes, staged_stat, unstaged_stat)) => {
                print_changes("staged", &changes.staged, &staged_stat);
                print_changes("unstaged", &changes.unstaged, &unstaged_stat);
                print_changes("untracked", &changes.untracked, "");
                print_changes("conflicts", &changes.conflicted, "");
                if changes.is_empty() {
                    println!("  no local changes");
                }
            }
            Err(error) => {
                println!("  changes: unavailable");
                println!("  detail: {error}");
            }
        }
    }

    Ok(())
}

fn execute_stage(
    repository_name: &str,
    paths: &[String],
    state: &ShellState,
) -> Result<(), String> {
    let (repository, git) = selected_repository(repository_name, state)?;
    stage_selected_paths(&git, &repository.root, paths)?;
    println!("Staged selected paths in {}:", repository.name);
    for path in paths {
        println!("  {path}");
    }
    println!(
        "Review with `vapor branch changes --repository {}`.",
        repository.name
    );
    Ok(())
}

fn execute_diff(
    repository_name: &str,
    staged_only: bool,
    unstaged_only: bool,
    paths: &[String],
    state: &ShellState,
) -> Result<(), String> {
    let (repository, git) = selected_repository(repository_name, state)?;
    let show_staged = staged_only || (!staged_only && !unstaged_only);
    let show_unstaged = unstaged_only || (!staged_only && !unstaged_only);

    println!("Vapor Branch Diff");
    println!("Repository: {}", escape_terminal_controls(&repository.name));
    if !paths.is_empty() {
        println!("Paths: {}", escape_terminal_controls(&paths.join(", ")));
    }
    if show_staged {
        print_diff_section(&git, &repository.root, "staged", true, paths)?;
    }
    if show_unstaged {
        print_diff_section(&git, &repository.root, "unstaged", false, paths)?;
    }
    println!("Untracked file contents are not included; see `branch changes`.");
    println!("This command is local and read-only; it does not fetch or contact a remote.");
    Ok(())
}

fn execute_log(
    repository_name: &str,
    branch: Option<&str>,
    limit: usize,
    state: &ShellState,
) -> Result<(), String> {
    let (repository, git) = selected_repository(repository_name, state)?;
    let history = branch_history(&git, &repository.root, branch, limit)?;

    println!("Vapor Branch History");
    println!("Repository: {}", escape_terminal_controls(&repository.name));
    println!(
        "Revision: {}",
        escape_terminal_controls(branch.unwrap_or("HEAD"))
    );
    if history.is_empty() {
        println!("No commits found.");
    } else {
        print!("{history}");
    }
    println!("This command is local and read-only; it does not fetch or contact a remote.");
    Ok(())
}

fn execute_conflict(command: BranchConflictCommand, state: &ShellState) -> Result<(), String> {
    match command {
        BranchConflictCommand::Show { repository, path } => {
            let (repository, git) = selected_repository(&repository, state)?;
            show_conflict(&git, &repository.root, &path)
        }
        BranchConflictCommand::Resolve {
            repository,
            path,
            choice,
        } => {
            let (repository, git) = selected_repository(&repository, state)?;
            resolve_conflict(&git, &repository.root, &path, choice)?;
            println!(
                "Selected {} for {} and staged the resolution.",
                match choice {
                    BranchConflictChoice::Ours => "ours",
                    BranchConflictChoice::Theirs => "theirs",
                },
                escape_terminal_controls(&path)
            );
            Ok(())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct UnmergedEntry {
    object: String,
    stage: u8,
    path: String,
}

fn unmerged_entries(git: &GitProvider, root: &Path) -> Result<Vec<UnmergedEntry>, String> {
    let output = git_for_repository(git, root, ["ls-files", "--unmerged", "-z"])?;
    if !output.status.success() {
        return Err(command_failure(
            "could not inspect merge conflicts",
            &output,
        ));
    }
    let mut entries = Vec::new();
    for record in output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
    {
        let Some(separator) = record.iter().position(|byte| *byte == b'\t') else {
            return Err("Git returned a malformed unmerged-index record".to_owned());
        };
        let (metadata, path_with_separator) = record.split_at(separator);
        let path = &path_with_separator[1..];
        let metadata = String::from_utf8_lossy(metadata);
        let mut fields = metadata.split_ascii_whitespace();
        let _mode = fields.next();
        let object = fields
            .next()
            .ok_or_else(|| "Git returned a conflict without an object ID".to_owned())?;
        let stage = fields
            .next()
            .and_then(|stage| stage.parse::<u8>().ok())
            .filter(|stage| (1..=3).contains(stage))
            .ok_or_else(|| "Git returned an invalid conflict stage".to_owned())?;
        if fields.next().is_some() {
            return Err("Git returned a malformed conflict stage record".to_owned());
        }
        let path = String::from_utf8_lossy(path).into_owned();
        entries.push(UnmergedEntry {
            object: object.to_owned(),
            stage,
            path,
        });
    }
    Ok(entries)
}

fn show_conflict(git: &GitProvider, root: &Path, path: &str) -> Result<(), String> {
    validate_selected_paths(&[path.to_owned()])?;
    if merge_head(git, root)?.is_none() {
        return Err("no Git merge is in progress in this repository".to_owned());
    }
    ensure_only_merge_in_progress(git, root)?;
    let entries = unmerged_entries(git, root)?
        .into_iter()
        .filter(|entry| entry.path == path)
        .collect::<Vec<_>>();
    if entries.is_empty() {
        return Err(format!(
            "'{}' is not an unresolved merge path",
            escape_terminal_controls(path)
        ));
    }

    println!("Vapor Merge Conflict");
    println!("Path: {}", escape_terminal_controls(path));
    for (stage, label) in [
        (1, "base"),
        (2, "ours (integration base)"),
        (3, "theirs (task branch)"),
    ] {
        let Some(entry) = entries.iter().find(|entry| entry.stage == stage) else {
            println!("\n--- {label}: deleted on this side ---");
            continue;
        };
        println!("\n--- {label} ---");
        print_conflict_blob(git, root, &entry.object)?;
    }
    println!(
        "\nChoose a side with `branch conflict resolve`, or edit the file and use `branch stage`."
    );
    Ok(())
}

const MAX_CONFLICT_SIDE_BYTES: u64 = 64 * 1024;

fn print_conflict_blob(git: &GitProvider, root: &Path, object: &str) -> Result<(), String> {
    let size = git_for_repository(git, root, ["cat-file", "-s", object])?;
    if !size.status.success() {
        return Err(command_failure("could not inspect a conflict side", &size));
    }
    let size = String::from_utf8_lossy(&size.stdout)
        .trim()
        .parse::<u64>()
        .map_err(|_| "Git returned an invalid conflict blob size".to_owned())?;
    if size > MAX_CONFLICT_SIDE_BYTES {
        println!("[content omitted: {size} bytes exceeds the 65536-byte display limit]");
        return Ok(());
    }
    let blob = git_for_repository(git, root, ["cat-file", "blob", object])?;
    if !blob.status.success() {
        return Err(command_failure("could not read a conflict side", &blob));
    }
    if blob.stdout.contains(&0) {
        println!("[binary content omitted: {size} bytes]");
        return Ok(());
    }
    let content = std::str::from_utf8(&blob.stdout)
        .map_err(|_| "conflict side is not UTF-8 text; resolve it with the editor".to_owned())?;
    print!("{}", escape_terminal_controls(content));
    if !content.ends_with('\n') {
        println!();
    }
    Ok(())
}

fn resolve_conflict(
    git: &GitProvider,
    root: &Path,
    path: &str,
    choice: BranchConflictChoice,
) -> Result<(), String> {
    validate_selected_paths(&[path.to_owned()])?;
    if merge_head(git, root)?.is_none() {
        return Err("no Git merge is in progress in this repository".to_owned());
    }
    ensure_only_merge_in_progress(git, root)?;
    let entries = unmerged_entries(git, root)?
        .into_iter()
        .filter(|entry| entry.path == path)
        .collect::<Vec<_>>();
    if entries.is_empty() {
        return Err(format!(
            "'{}' is not an unresolved merge path",
            escape_terminal_controls(path)
        ));
    }
    let selected_stage = match choice {
        BranchConflictChoice::Ours => 2,
        BranchConflictChoice::Theirs => 3,
    };
    if entries.iter().any(|entry| entry.stage == selected_stage) {
        let side = match choice {
            BranchConflictChoice::Ours => "--ours",
            BranchConflictChoice::Theirs => "--theirs",
        };
        let checkout = git_for_repository_args(
            git,
            root,
            [
                OsString::from("--literal-pathspecs"),
                OsString::from("checkout"),
                OsString::from(side),
                OsString::from("--"),
                OsString::from(path),
            ],
        )?;
        if !checkout.status.success() {
            return Err(command_failure(
                "could not select the conflict side",
                &checkout,
            ));
        }
        let add = git_for_repository_args(
            git,
            root,
            [
                OsString::from("--literal-pathspecs"),
                OsString::from("add"),
                OsString::from("-A"),
                OsString::from("--"),
                OsString::from(path),
            ],
        )?;
        if !add.status.success() {
            return Err(command_failure(
                "could not stage the selected resolution",
                &add,
            ));
        }
    } else {
        let remove = git_for_repository_args(
            git,
            root,
            [
                OsString::from("--literal-pathspecs"),
                OsString::from("rm"),
                OsString::from("--force"),
                OsString::from("--"),
                OsString::from(path),
            ],
        )?;
        if !remove.status.success() {
            return Err(command_failure(
                "could not select the deleted side",
                &remove,
            ));
        }
    }
    Ok(())
}

fn branch_history(
    git: &GitProvider,
    root: &Path,
    branch: Option<&str>,
    limit: usize,
) -> Result<String, String> {
    if !(1..=100).contains(&limit) {
        return Err("history limit must be between 1 and 100".to_owned());
    }
    let revision = if let Some(branch) = branch {
        let revision = format!("refs/heads/{branch}");
        let valid = git_for_repository(git, root, ["check-ref-format", revision.as_str()])?;
        if !valid.status.success() {
            return Err("branch must name a valid local branch".to_owned());
        }
        let exists = git_for_repository(
            git,
            root,
            ["show-ref", "--verify", "--quiet", revision.as_str()],
        )?;
        if !exists.status.success() {
            return Err(format!(
                "local branch '{}' was not found",
                escape_terminal_controls(branch)
            ));
        }
        revision
    } else {
        "HEAD".to_owned()
    };

    let limit = limit.to_string();
    let output = git_for_repository(
        git,
        root,
        [
            "--no-pager",
            "log",
            "--date=short",
            "--format=%h %ad %s",
            "--max-count",
            limit.as_str(),
            "--end-of-options",
            revision.as_str(),
        ],
    )?;
    if !output.status.success() {
        return Err(command_failure(
            "could not read local commit history",
            &output,
        ));
    }
    Ok(escape_terminal_controls(&String::from_utf8_lossy(
        &output.stdout,
    )))
}

fn print_diff_section(
    git: &GitProvider,
    root: &Path,
    label: &str,
    staged: bool,
    paths: &[String],
) -> Result<(), String> {
    let patch = diff_selected_changes(git, root, staged, paths)?;
    println!();
    println!("{label} patch:");
    if patch.is_empty() {
        println!("  no {label} changes");
    } else {
        print!("{patch}");
        if !patch.ends_with('\n') {
            println!();
        }
    }
    Ok(())
}

fn diff_selected_changes(
    git: &GitProvider,
    root: &Path,
    staged: bool,
    paths: &[String],
) -> Result<String, String> {
    let scope = if staged {
        vapor_core::git_workspace::GitDiffScope::Staged
    } else {
        vapor_core::git_workspace::GitDiffScope::Unstaged
    };
    let preview = vapor_core::git_workspace::inspect_diff(git, root, scope, paths)?;
    let mut patch = preview.patch;
    if preview.truncated {
        patch.push_str("\n[Preview truncated at 256 KiB by Vapor.]\n");
    }
    Ok(patch)
}

fn escape_terminal_controls(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if character == '\n' {
            escaped.push('\n');
        } else if character.is_control() {
            escaped.push_str(&format!("\\x{:02x}", character as u32));
        } else if is_unicode_format_control(character) {
            escaped.push_str(&format!("\\u{{{:x}}}", character as u32));
        } else {
            escaped.push(character);
        }
    }
    escaped
}

fn is_unicode_format_control(character: char) -> bool {
    matches!(
        character as u32,
        0x00ad
            | 0x061c
            | 0x180e
            | 0x200b..=0x200f
            | 0x202a..=0x202e
            | 0x2060..=0x2064
            | 0x2066..=0x206f
            | 0xfeff
    )
}

fn execute_commit(
    repository_name: &str,
    message: &str,
    paths: &[String],
    state: &ShellState,
) -> Result<(), String> {
    let (repository, git) = selected_repository(repository_name, state)?;
    commit_selected_paths(&git, &repository.root, message, paths)?;
    println!("Committed selected paths in {}:", repository.name);
    for path in paths {
        println!("  {path}");
    }
    Ok(())
}

fn execute_unstage(
    repository_name: &str,
    paths: &[String],
    state: &ShellState,
) -> Result<(), String> {
    let (repository, git) = selected_repository(repository_name, state)?;
    unstage_selected_paths(&git, &repository.root, paths)?;
    println!("Unstaged selected paths in {}:", repository.name);
    for path in paths {
        println!("  {path}");
    }
    println!("Working-tree contents were left in place.");
    Ok(())
}

fn execute_push(command: BranchPushCommand, state: &ShellState) -> Result<(), String> {
    match command {
        BranchPushCommand::Preview {
            repository,
            remote,
            branch,
        } => preview_branch_push(&repository, &remote, &branch, state),
        BranchPushCommand::Confirm {
            repository,
            remote,
            branch,
            confirm_plan,
        } => confirm_branch_push(&repository, &remote, &branch, &confirm_plan, state),
    }
}

fn execute_pull(command: BranchPullCommand, state: &ShellState) -> Result<(), String> {
    match command {
        BranchPullCommand::Preview {
            repository,
            remote,
            branch,
        } => preview_branch_pull(&repository, &remote, &branch, state),
        BranchPullCommand::Confirm {
            repository,
            remote,
            branch,
            confirm_plan,
        } => confirm_branch_pull(&repository, &remote, &branch, &confirm_plan, state),
    }
}

#[derive(Debug)]
struct PullPlan {
    repository: String,
    root: PathBuf,
    branch: String,
    local_commit: String,
    remote: String,
    remote_url: String,
    remote_ref: String,
    remote_commit: String,
    commits_to_receive: Vec<String>,
    update_needed: bool,
}

fn preview_branch_pull(
    repository_name: &str,
    remote: &str,
    branch: &str,
    state: &ShellState,
) -> Result<(), String> {
    let (repository, git) = selected_repository(repository_name, state)?;
    let plan = build_pull_plan(&git, repository.name, repository.root, remote, branch)?;
    print_pull_plan(&plan);
    println!("  confirmation token: {}", pull_plan_token(&plan));
    println!();
    println!("No local branch was changed. Confirm with this token to apply the fast-forward.");
    Ok(())
}

fn confirm_branch_pull(
    repository_name: &str,
    remote: &str,
    branch: &str,
    confirm_plan: &str,
    state: &ShellState,
) -> Result<(), String> {
    let (repository, git) = selected_repository(repository_name, state)?;
    let plan = build_pull_plan(&git, repository.name, repository.root, remote, branch)?;
    print_pull_plan(&plan);
    let current_token = pull_plan_token(&plan);
    println!("  confirmation token: {current_token}");
    if !confirm_pull_plan(&git, &plan, confirm_plan)? {
        println!("The local branch is already up to date; no checkout change was needed.");
        return Ok(());
    }
    println!(
        "Fast-forwarded {} to {}.",
        plan.branch,
        short_commit(&plan.remote_commit)
    );
    println!("No other local branch, tag, or remote ref was selected.");
    Ok(())
}

fn confirm_pull_plan(
    git: &GitProvider,
    plan: &PullPlan,
    confirm_plan: &str,
) -> Result<bool, String> {
    if confirm_plan != pull_plan_token(plan) {
        return Err(
            "pull preview changed; the local branch was not updated. Review the current plan and preview again to get a new token".to_owned(),
        );
    }
    if !plan.update_needed {
        return Ok(false);
    }
    ensure_no_git_operation_in_progress(git, &plan.root)?;
    let checkout = git_for_repository(
        git,
        &plan.root,
        ["symbolic-ref", "--quiet", "--short", "HEAD"],
    )?;
    if !checkout.status.success() || String::from_utf8_lossy(&checkout.stdout).trim() != plan.branch
    {
        return Err(format!(
            "the checked-out branch changed after preview; '{branch}' was not updated",
            branch = plan.branch
        ));
    }
    let head = git_for_repository(git, &plan.root, ["rev-parse", "HEAD"])?;
    if !head.status.success() || String::from_utf8_lossy(&head.stdout).trim() != plan.local_commit {
        return Err(
            "the checked-out commit changed after preview; no branch update was applied".to_owned(),
        );
    }
    let merge = git_for_repository(
        git,
        &plan.root,
        [
            "merge",
            "--ff-only",
            "--no-edit",
            plan.remote_commit.as_str(),
        ],
    )?;
    if !merge.status.success() {
        return Err(command_failure(
            "fast-forward failed; Git did not report a successful branch update",
            &merge,
        ));
    }
    Ok(true)
}

fn build_pull_plan(
    git: &GitProvider,
    repository: String,
    root: PathBuf,
    remote: &str,
    branch: &str,
) -> Result<PullPlan, String> {
    if remote.is_empty() || remote.starts_with('-') {
        return Err("remote must be an existing configured remote name".to_owned());
    }
    validate_branch_name(git, branch)?;
    ensure_no_git_operation_in_progress(git, &root)?;
    let checkout = git_for_repository(git, &root, ["symbolic-ref", "--quiet", "--short", "HEAD"])?;
    if !checkout.status.success() {
        return Err(
            "pull requires the selected local branch to be checked out; HEAD is detached"
                .to_owned(),
        );
    }
    let checked_out = String::from_utf8_lossy(&checkout.stdout).trim().to_owned();
    if checked_out != branch {
        return Err(format!(
            "local branch '{branch}' is not checked out (current branch is '{checked_out}'); Vapor only updates the selected checkout"
        ));
    }
    let status = git_for_repository(
        git,
        &root,
        [
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--ignore-submodules=none",
        ],
    )?;
    if !status.status.success() {
        return Err(command_failure("could not inspect local changes", &status));
    }
    if !status.stdout.is_empty() {
        return Err(
            "pull requires a clean index and working tree, including no untracked files".to_owned(),
        );
    }
    let local_commit = branch_tip(git, &root, branch)?;
    let remote_url = fetch_one_remote_url(git, &root, remote)?;
    ensure_standard_fetch_transport(git, &root, remote, &remote_url)?;
    let remote_ref = format!("refs/remotes/{remote}/{branch}");
    let checked_ref = git_for_repository(git, &root, ["check-ref-format", remote_ref.as_str()])?;
    if !checked_ref.status.success() {
        return Err("remote and branch names cannot map safely to one tracking ref".to_owned());
    }
    let refspec = format!("+refs/heads/{branch}:{remote_ref}");
    let fetch = git_for_repository(
        git,
        &root,
        [
            "fetch",
            "--atomic",
            "--no-tags",
            "--no-prune",
            "--no-recurse-submodules",
            "--no-write-fetch-head",
            "--no-auto-maintenance",
            "--quiet",
            remote,
            refspec.as_str(),
        ],
    )?;
    if !fetch.status.success() {
        return Err(remote_command_failure(
            "remote branch fetch failed; no local branch or worktree was changed",
            &fetch,
        ));
    }
    let remote_revision = format!("{remote_ref}^{{commit}}");
    let remote_tip = git_for_repository(
        git,
        &root,
        ["rev-parse", "--verify", remote_revision.as_str()],
    )?;
    if !remote_tip.status.success() {
        return Err(format!(
            "remote branch '{remote}/{branch}' does not point to a commit"
        ));
    }
    let remote_commit = String::from_utf8_lossy(&remote_tip.stdout)
        .trim()
        .to_owned();
    let local_is_ancestor = commit_is_ancestor(git, &root, &local_commit, &remote_commit)?;
    let remote_is_ancestor = commit_is_ancestor(git, &root, &remote_commit, &local_commit)?;
    if !local_is_ancestor && !remote_is_ancestor {
        return Err("local and remote branches have diverged; Vapor will not rebase or create a merge commit during pull".to_owned());
    }
    let update_needed = local_is_ancestor && local_commit != remote_commit;
    let commits_to_receive = if update_needed {
        let range = format!("{local_commit}..{remote_commit}");
        let commits = git_for_repository(
            git,
            &root,
            ["log", "--reverse", "--format=%h %s", range.as_str()],
        )?;
        if !commits.status.success() {
            return Err(command_failure(
                "could not list commits to receive",
                &commits,
            ));
        }
        String::from_utf8_lossy(&commits.stdout)
            .lines()
            .map(str::to_owned)
            .collect()
    } else {
        Vec::new()
    };
    Ok(PullPlan {
        repository,
        root,
        branch: branch.to_owned(),
        local_commit,
        remote: remote.to_owned(),
        remote_url,
        remote_ref,
        remote_commit,
        commits_to_receive,
        update_needed,
    })
}

fn fetch_one_remote_url(git: &GitProvider, root: &Path, remote: &str) -> Result<String, String> {
    let remotes = git_for_repository(git, root, ["remote"])?;
    if !remotes.status.success() {
        return Err(command_failure(
            "could not list configured remotes",
            &remotes,
        ));
    }
    if !String::from_utf8_lossy(&remotes.stdout)
        .lines()
        .any(|name| name == remote)
    {
        return Err(format!(
            "remote '{remote}' is not configured in this repository"
        ));
    }
    let urls = git_for_repository(git, root, ["remote", "get-url", "--all", remote])?;
    if !urls.status.success() {
        return Err(remote_command_failure(
            "could not inspect the selected remote",
            &urls,
        ));
    }
    let urls = String::from_utf8_lossy(&urls.stdout)
        .lines()
        .map(str::trim)
        .filter(|url| !url.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if urls.len() != 1 {
        return Err(format!(
            "remote '{remote}' resolves to {} fetch URLs; Vapor requires exactly one",
            urls.len()
        ));
    }
    Ok(urls[0].clone())
}

fn ensure_standard_fetch_transport(
    git: &GitProvider,
    root: &Path,
    remote: &str,
    url: &str,
) -> Result<(), String> {
    let uploadpack = git_for_repository_args(
        git,
        root,
        [
            OsString::from("config"),
            OsString::from("--get-all"),
            remote_config_key(remote, "uploadpack"),
        ],
    )?;
    match uploadpack.status.code() {
        Some(0) if !uploadpack.stdout.is_empty() => {
            return Err(format!(
                "remote '{remote}' has a custom upload-pack command; Vapor requires the standard transport"
            ));
        }
        Some(0) | Some(1) => {}
        _ => {
            return Err(command_failure(
                "could not inspect Git remote transport settings",
                &uploadpack,
            ));
        }
    }
    let standard_url = ["https://", "http://", "ssh://", "git://", "file://"]
        .iter()
        .any(|prefix| url.starts_with(prefix))
        || Path::new(url).is_absolute()
        || url.split_once(':').is_some_and(|(host, path)| {
            !host.is_empty()
                && host.bytes().all(|byte| {
                    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'@')
                })
                && !host.contains('/')
                && !path.is_empty()
                && !path.starts_with(':')
                && !url.starts_with('-')
                && !url.chars().any(char::is_whitespace)
        });
    if !standard_url {
        return Err(format!(
            "remote '{remote}' uses an unsupported custom transport; Vapor permits standard HTTP, SSH, Git, or local-path fetches"
        ));
    }
    Ok(())
}

fn commit_is_ancestor(
    git: &GitProvider,
    root: &Path,
    ancestor: &str,
    descendant: &str,
) -> Result<bool, String> {
    let result = git_for_repository(
        git,
        root,
        ["merge-base", "--is-ancestor", ancestor, descendant],
    )?;
    match result.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(command_failure(
            "could not compare local and remote branch history",
            &result,
        )),
    }
}

fn pull_plan_token(plan: &PullPlan) -> String {
    let mut hasher = DefaultHasher::new();
    "vapor-branch-pull-preview-v1".hash(&mut hasher);
    plan.repository.hash(&mut hasher);
    plan.root.hash(&mut hasher);
    plan.branch.hash(&mut hasher);
    plan.local_commit.hash(&mut hasher);
    plan.remote.hash(&mut hasher);
    plan.remote_url.hash(&mut hasher);
    plan.remote_ref.hash(&mut hasher);
    plan.remote_commit.hash(&mut hasher);
    plan.update_needed.hash(&mut hasher);
    format!("r1-{:016x}", hasher.finish())
}

fn print_pull_plan(plan: &PullPlan) {
    println!("Vapor Branch Pull Preview");
    println!("  repository: {}", plan.repository);
    println!(
        "  local branch: {} @ {}",
        plan.branch,
        short_commit(&plan.local_commit)
    );
    println!(
        "  selected remote branch: {} @ {}",
        escape_terminal_controls(&plan.remote_ref),
        short_commit(&plan.remote_commit)
    );
    println!("  commits to receive: {}", plan.commits_to_receive.len());
    for commit in &plan.commits_to_receive {
        println!("    {}", escape_terminal_controls(commit));
    }
    println!(
        "  action: {}",
        if plan.update_needed {
            "fast-forward only"
        } else {
            "already up to date"
        }
    );
}

#[derive(Debug)]
struct PushPlan {
    repository: String,
    root: PathBuf,
    source_branch: String,
    source_commit: String,
    remote: String,
    fetch_url: String,
    push_url: String,
    destination_branch: String,
    destination_ref: String,
    remote_commit: Option<String>,
    commits_to_send: Vec<String>,
    has_local_changes: bool,
}

fn preview_branch_push(
    repository_name: &str,
    remote: &str,
    destination_branch: &str,
    state: &ShellState,
) -> Result<(), String> {
    let (repository, git) = selected_repository(repository_name, state)?;
    let plan = build_push_plan(
        &git,
        repository.name,
        repository.root,
        remote,
        destination_branch,
    )?;
    print_push_plan(&plan);
    println!("  confirmation token: {}", push_plan_token(&plan));
    println!();
    println!("No ref was updated. Confirm with the displayed token to push this one branch.");
    Ok(())
}

fn confirm_branch_push(
    repository_name: &str,
    remote: &str,
    destination_branch: &str,
    confirm_plan: &str,
    state: &ShellState,
) -> Result<(), String> {
    let (repository, git) = selected_repository(repository_name, state)?;
    let plan = build_push_plan(
        &git,
        repository.name,
        repository.root,
        remote,
        destination_branch,
    )?;
    print_push_plan(&plan);
    let current_token = push_plan_token(&plan);
    println!("  confirmation token: {current_token}");
    let pushed = confirm_push_plan(&git, &plan, confirm_plan)?;
    if !pushed {
        println!("Nothing to push; the destination already has this commit.");
        return Ok(());
    }
    println!(
        "Push completed for {}:{}.",
        plan.remote, plan.destination_ref
    );
    println!("No other branch, tag, or remote ref was selected.");
    Ok(())
}

fn confirm_push_plan(
    git: &GitProvider,
    plan: &PushPlan,
    confirm_plan: &str,
) -> Result<bool, String> {
    let current_token = push_plan_token(plan);
    if confirm_plan != current_token {
        return Err(
            "push preview changed; nothing was pushed. Review the current plan and preview again to get a new token"
                .to_owned(),
        );
    }
    if plan.remote_commit.as_deref() == Some(&plan.source_commit) {
        return Ok(false);
    }

    let expected = plan.remote_commit.as_deref().unwrap_or("");
    let lease = format!("--force-with-lease={}:{}", plan.destination_ref, expected);
    let refspec = format!("{}:{}", plan.source_commit, plan.destination_ref);
    let output = git_for_repository_args(
        git,
        &plan.root,
        [
            OsString::from("push"),
            OsString::from("--porcelain"),
            OsString::from("--no-follow-tags"),
            OsString::from("--recurse-submodules=no"),
            OsString::from(lease),
            OsString::from("--"),
            OsString::from(&plan.remote),
            OsString::from(refspec),
        ],
    )?;
    if !output.status.success() {
        return Err(remote_command_failure(
            "push failed; no success was reported",
            &output,
        ));
    }
    Ok(true)
}

fn build_push_plan(
    git: &GitProvider,
    repository: String,
    root: PathBuf,
    remote: &str,
    destination_branch: &str,
) -> Result<PushPlan, String> {
    if remote.trim().is_empty() {
        return Err("remote name cannot be empty".to_owned());
    }
    validate_branch_name(git, destination_branch)?;

    let source_branch_output =
        git_for_repository(git, &root, ["symbolic-ref", "--quiet", "--short", "HEAD"])?;
    if !source_branch_output.status.success() {
        return Err("push requires a checked-out local branch; HEAD is detached".to_owned());
    }
    let source_branch = String::from_utf8_lossy(&source_branch_output.stdout)
        .trim()
        .to_owned();
    validate_branch_name(git, &source_branch)?;
    let source_commit = branch_tip(git, &root, &source_branch)?;

    let remotes = git_for_repository(git, &root, ["remote"])?;
    if !remotes.status.success() {
        return Err(command_failure(
            "could not list configured remotes",
            &remotes,
        ));
    }
    if !String::from_utf8_lossy(&remotes.stdout)
        .lines()
        .any(|configured| configured == remote)
    {
        return Err(format!(
            "remote '{remote}' is not configured in {repository}"
        ));
    }

    let push_urls = git_for_repository_args(
        git,
        &root,
        [
            OsString::from("remote"),
            OsString::from("get-url"),
            OsString::from("--push"),
            OsString::from("--all"),
            OsString::from(remote),
        ],
    )?;
    if !push_urls.status.success() {
        return Err(command_failure(
            "could not resolve the remote push URL",
            &push_urls,
        ));
    }
    let push_urls = String::from_utf8_lossy(&push_urls.stdout)
        .lines()
        .map(|url| url.trim().to_owned())
        .filter(|url| !url.is_empty())
        .collect::<Vec<_>>();
    if push_urls.len() != 1 {
        return Err(format!(
            "remote '{remote}' resolves to {} push URLs; Vapor only permits one explicit destination per push",
            push_urls.len()
        ));
    }
    let push_url = push_urls[0].clone();

    let fetch_urls = git_for_repository_args(
        git,
        &root,
        [
            OsString::from("remote"),
            OsString::from("get-url"),
            OsString::from("--all"),
            OsString::from(remote),
        ],
    )?;
    if !fetch_urls.status.success() {
        return Err(command_failure(
            "could not resolve the remote fetch URL",
            &fetch_urls,
        ));
    }
    let fetch_urls = String::from_utf8_lossy(&fetch_urls.stdout)
        .lines()
        .map(|url| url.trim().to_owned())
        .filter(|url| !url.is_empty())
        .collect::<Vec<_>>();
    if fetch_urls.len() != 1 {
        return Err(format!(
            "remote '{remote}' resolves to {} fetch URLs; Vapor only permits one observed destination per push",
            fetch_urls.len()
        ));
    }
    let fetch_url = fetch_urls[0].clone();
    if fetch_url != push_url {
        return Err(format!(
            "remote '{remote}' has different fetch and push URLs; Vapor requires one shared endpoint for preview and confirmation"
        ));
    }

    for (setting, label) in [
        (remote_config_key(remote, "uploadpack"), "upload-pack"),
        (remote_config_key(remote, "receivepack"), "receive-pack"),
    ] {
        let configured = git_for_repository_args(
            git,
            &root,
            [
                OsString::from("config"),
                OsString::from("--get-all"),
                OsString::from(&setting),
            ],
        )?;
        match configured.status.code() {
            Some(0) if !configured.stdout.is_empty() => {
                return Err(format!(
                    "remote '{remote}' has a custom {label} command; Vapor's explicit push flow requires the standard transport"
                ));
            }
            Some(0) | Some(1) => {}
            _ => {
                return Err(command_failure(
                    "could not inspect Git remote transport settings",
                    &configured,
                ));
            }
        }
    }

    let configured_push_options = git_for_repository_args(
        git,
        &root,
        [
            OsString::from("config"),
            OsString::from("--get-all"),
            OsString::from("push.pushOption"),
        ],
    )?;
    match configured_push_options.status.code() {
        Some(0) if !configured_push_options.stdout.is_empty() => {
            return Err(
                "Git has configured push options; remove them before using Vapor's explicit push flow"
                    .to_owned(),
            );
        }
        Some(0) | Some(1) => {}
        _ => {
            return Err(command_failure(
                "could not inspect Git push options",
                &configured_push_options,
            ));
        }
    }

    let mirror_key = remote_config_key(remote, "mirror");
    let mirror = git_for_repository_args(
        git,
        &root,
        [
            OsString::from("config"),
            OsString::from("--bool"),
            OsString::from("--get"),
            OsString::from(mirror_key),
        ],
    )?;
    match mirror.status.code() {
        Some(0) if String::from_utf8_lossy(&mirror.stdout).trim() == "true" => {
            return Err(format!(
                "remote '{remote}' is configured as a mirror; mirror pushes are not supported"
            ));
        }
        Some(0) | Some(1) => {}
        _ => {
            return Err(command_failure(
                "could not inspect remote mirror policy",
                &mirror,
            ));
        }
    }

    let destination_ref = format!("refs/heads/{destination_branch}");
    let remote_refs = git_for_repository_args(
        git,
        &root,
        [
            OsString::from("ls-remote"),
            OsString::from("--heads"),
            OsString::from("--"),
            OsString::from(remote),
            OsString::from(&destination_ref),
        ],
    )?;
    if !remote_refs.status.success() {
        return Err(remote_command_failure(
            "could not read the selected remote branch",
            &remote_refs,
        ));
    }
    let mut remote_commit = None;
    for line in String::from_utf8_lossy(&remote_refs.stdout).lines() {
        let Some((commit, reference)) = line.split_once('\t') else {
            return Err("Git returned an invalid remote branch response".to_owned());
        };
        if reference == destination_ref {
            if remote_commit.replace(commit.to_owned()).is_some() {
                return Err("remote returned the selected branch more than once".to_owned());
            }
        }
    }

    if let Some(remote_commit) = &remote_commit {
        if remote_commit != &source_commit {
            let ancestor = git_for_repository(
                git,
                &root,
                ["merge-base", "--is-ancestor", remote_commit, &source_commit],
            )?;
            match ancestor.status.code() {
                Some(0) => {}
                Some(1) => {
                    return Err(format!(
                        "remote {destination_ref} is not an ancestor of local {source_branch}; non-fast-forward pushes are blocked"
                    ));
                }
                _ => {
                    return Err(command_failure(
                        "could not compare local and remote branch history",
                        &ancestor,
                    ));
                }
            }
        }
    }

    let commit_range = match &remote_commit {
        Some(remote_commit) if remote_commit == &source_commit => None,
        Some(remote_commit) => Some(format!("{remote_commit}..{source_commit}")),
        None => Some(source_commit.clone()),
    };
    let commits_to_send = if let Some(range) = commit_range {
        let commits = git_for_repository_args(
            git,
            &root,
            [
                OsString::from("log"),
                OsString::from("--reverse"),
                OsString::from("--format=%h %s"),
                OsString::from(range),
            ],
        )?;
        if !commits.status.success() {
            return Err(command_failure("could not list commits to send", &commits));
        }
        String::from_utf8_lossy(&commits.stdout)
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };

    let status = git_for_repository(
        git,
        &root,
        ["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )?;
    if !status.status.success() {
        return Err(command_failure("could not inspect local changes", &status));
    }
    let has_local_changes = !status.stdout.is_empty();
    if !commits_to_send.is_empty() {
        let refspec = format!("{source_commit}:{destination_ref}");
        let dry_run = git_for_repository_args(
            git,
            &root,
            [
                OsString::from("push"),
                OsString::from("--dry-run"),
                OsString::from("--porcelain"),
                OsString::from("--no-follow-tags"),
                OsString::from("--recurse-submodules=no"),
                // Preview must not execute a local pre-push hook; confirmation
                // performs one real push with the user's normal hook enabled.
                OsString::from("--no-verify"),
                OsString::from("--"),
                OsString::from(remote),
                OsString::from(refspec),
            ],
        )?;
        if !dry_run.status.success() {
            return Err(remote_command_failure(
                "remote push dry-run failed; no ref was changed",
                &dry_run,
            ));
        }
    }

    Ok(PushPlan {
        repository,
        root,
        source_branch,
        source_commit,
        remote: remote.to_owned(),
        fetch_url,
        push_url,
        destination_branch: destination_branch.to_owned(),
        destination_ref,
        remote_commit,
        commits_to_send,
        has_local_changes,
    })
}

fn remote_config_key(remote: &str, setting: &str) -> OsString {
    config_subsection_key("remote", remote, setting)
}

fn push_plan_token(plan: &PushPlan) -> String {
    let mut hasher = DefaultHasher::new();
    "vapor-branch-push-preview-v1".hash(&mut hasher);
    plan.repository.hash(&mut hasher);
    plan.root.hash(&mut hasher);
    plan.source_branch.hash(&mut hasher);
    plan.source_commit.hash(&mut hasher);
    plan.remote.hash(&mut hasher);
    plan.fetch_url.hash(&mut hasher);
    plan.push_url.hash(&mut hasher);
    plan.destination_branch.hash(&mut hasher);
    plan.destination_ref.hash(&mut hasher);
    plan.remote_commit.hash(&mut hasher);
    format!("p1-{:016x}", hasher.finish())
}

fn print_push_plan(plan: &PushPlan) {
    println!("Vapor Branch Push Preview");
    println!("  repository: {}", plan.repository);
    println!("  source: {} @ {}", plan.source_branch, plan.source_commit);
    println!("  destination: {}:{}", plan.remote, plan.destination_ref);
    println!(
        "  remote tip: {}",
        plan.remote_commit.as_deref().unwrap_or("absent")
    );
    println!("  commits to send: {}", plan.commits_to_send.len());
    for commit in &plan.commits_to_send {
        println!("    {commit}");
    }
    println!(
        "  local uncommitted changes: {}",
        if plan.has_local_changes { "yes" } else { "no" }
    );
    println!("  update policy: one fast-forward ref; no tags or other refs");
}

fn remote_command_failure(context: &str, output: &std::process::Output) -> String {
    // Network diagnostics can echo URLs, including credentials embedded in a
    // fetch URL that differs from the push URL. Keep raw remote stderr private.
    format!("{context} (Git exited with {})", output.status)
}

fn selected_repository(
    repository_name: &str,
    state: &ShellState,
) -> Result<(SuperworkspaceRepository, GitProvider), String> {
    let source_state =
        vapor_core::source::source_state_at_vapor_root(&state.installation().vapor_root())
            .map_err(|error| error.to_string())?;
    let superworkspace_root = source_state.superworkspace.ok_or_else(|| {
        format!(
            "no Vapor Superworkspace is registered in {}\nhint: complete Vapor Developer setup or register a Superworkspace first",
            source_state.state_path.display()
        )
    })?;
    let superworkspace = VaporSuperworkspace::discover_from(&superworkspace_root)
        .map_err(|error| error.to_string())?;
    let repository = superworkspace
        .repositories
        .into_iter()
        .find(|repository| repository.name == repository_name)
        .ok_or_else(|| {
            format!("repository '{repository_name}' is not in the registered Superworkspace")
        })?;
    let git = git_provider::resolve()?;
    Ok((repository, git))
}

fn stage_selected_paths(git: &GitProvider, root: &Path, paths: &[String]) -> Result<(), String> {
    vapor_core::git_workspace::stage_paths(git, root, paths)
}

fn unstage_selected_paths(git: &GitProvider, root: &Path, paths: &[String]) -> Result<(), String> {
    vapor_core::git_workspace::unstage_paths(git, root, paths)
}

fn commit_selected_paths(
    git: &GitProvider,
    root: &Path,
    message: &str,
    paths: &[String],
) -> Result<(), String> {
    vapor_core::git_workspace::commit_paths(git, root, message, paths)
}

fn validate_selected_paths(paths: &[String]) -> Result<(), String> {
    if paths.is_empty() {
        return Err("select at least one repository-relative path".to_owned());
    }
    let mut seen = HashSet::new();
    for path in paths {
        let candidate = Path::new(path);
        if path.is_empty()
            || candidate.is_absolute()
            || candidate
                .components()
                .any(|component| !matches!(component, std::path::Component::Normal(_)))
        {
            return Err(format!(
                "path '{path}' must be a non-empty repository-relative path without '.' or '..' components"
            ));
        }
        if !seen.insert(path) {
            return Err(format!("path '{path}' was selected more than once"));
        }
    }
    Ok(())
}

fn inspect_repository_changes(
    git: &GitProvider,
    repository: &SuperworkspaceRepository,
) -> Result<(BranchChanges, String, String), String> {
    let output = git_for_repository(
        git,
        &repository.root,
        ["status", "--porcelain=v2", "-z", "--untracked-files=all"],
    )?;
    if !output.status.success() {
        return Err(command_failure("could not inspect Git changes", &output));
    }
    let changes = parse_branch_changes(&output.stdout)?;
    let staged_stat = git_shortstat(git, &repository.root, ["diff", "--cached", "--shortstat"])?;
    let unstaged_stat = git_shortstat(git, &repository.root, ["diff", "--shortstat"])?;
    Ok((changes, staged_stat, unstaged_stat))
}

fn git_shortstat<const N: usize>(
    git: &GitProvider,
    root: &Path,
    arguments: [&str; N],
) -> Result<String, String> {
    let output = git_for_repository(git, root, arguments)?;
    if !output.status.success() {
        return Err(command_failure("could not summarize Git changes", &output));
    }
    let summary = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    Ok(if summary.is_empty() {
        "no diffstat".to_owned()
    } else {
        summary
    })
}

fn print_changes(label: &str, paths: &[String], diffstat: &str) {
    if paths.is_empty() {
        return;
    }
    if diffstat.is_empty() {
        println!("  {label}: {} path(s)", paths.len());
    } else {
        println!("  {label}: {} path(s); {diffstat}", paths.len());
    }
    for path in paths {
        println!("    {path}");
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct BranchChanges {
    staged: Vec<String>,
    unstaged: Vec<String>,
    untracked: Vec<String>,
    conflicted: Vec<String>,
}

impl BranchChanges {
    fn is_empty(&self) -> bool {
        self.staged.is_empty()
            && self.unstaged.is_empty()
            && self.untracked.is_empty()
            && self.conflicted.is_empty()
    }
}

fn parse_branch_changes(output: &[u8]) -> Result<BranchChanges, String> {
    let mut changes = BranchChanges::default();
    let mut records = output
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty());

    while let Some(record) = records.next() {
        if record.starts_with(b"# ") {
            continue;
        }
        if record.starts_with(b"? ") {
            changes.untracked.push(display_git_path(&record[2..]));
            continue;
        }

        let (kind, field_count) = if record.starts_with(b"1 ") {
            (b'1', 9)
        } else if record.starts_with(b"2 ") {
            (b'2', 10)
        } else if record.starts_with(b"u ") {
            (b'u', 11)
        } else {
            return Err("Git returned an unrecognized porcelain v2 change record".to_owned());
        };
        let fields = record
            .splitn(field_count, |byte| *byte == b' ')
            .collect::<Vec<_>>();
        if fields.len() != field_count || fields[1].len() != 2 || fields[field_count - 1].is_empty()
        {
            return Err("Git returned a malformed porcelain v2 change record".to_owned());
        }
        let path = if kind == b'2' {
            let original = records.next().ok_or_else(|| {
                "Git returned a rename record without its original path".to_owned()
            })?;
            format!(
                "{} -> {}",
                display_git_path(original),
                display_git_path(fields[field_count - 1])
            )
        } else {
            display_git_path(fields[field_count - 1])
        };

        if kind == b'u' {
            changes.conflicted.push(path);
            continue;
        }
        if fields[1][0] != b'.' {
            changes.staged.push(path.clone());
        }
        if fields[1][1] != b'.' {
            changes.unstaged.push(path);
        }
    }

    Ok(changes)
}

fn display_git_path(path: &[u8]) -> String {
    String::from_utf8_lossy(path)
        .chars()
        .flat_map(char::escape_default)
        .collect()
}

fn inspect_repository(
    git: &GitProvider,
    repository: &SuperworkspaceRepository,
) -> Result<BranchStatus, String> {
    let mut arguments = vec![
        OsString::from("-C"),
        repository.root.as_os_str().to_os_string(),
    ];
    arguments.extend(
        [
            "status",
            "--porcelain=v2",
            "--branch",
            "--untracked-files=normal",
        ]
        .into_iter()
        .map(OsString::from),
    );
    let output = git
        .run_output_for_identity(arguments)
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr)
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        return Err(if detail.is_empty() {
            format!("Git exited with {}", output.status)
        } else {
            detail
        });
    }
    parse_branch_status(&String::from_utf8_lossy(&output.stdout))
}

#[derive(Debug, Default, PartialEq, Eq)]
struct BranchStatus {
    branch: Option<String>,
    commit: Option<String>,
    upstream: Option<String>,
    ahead: Option<usize>,
    behind: Option<usize>,
    dirty: bool,
}

fn parse_branch_status(output: &str) -> Result<BranchStatus, String> {
    let mut status = BranchStatus::default();
    let mut found_branch = false;

    for line in output.lines() {
        if let Some(value) = line.strip_prefix("# branch.oid ") {
            if value != "(initial)" {
                status.commit = Some(value.to_owned());
            }
        } else if let Some(value) = line.strip_prefix("# branch.head ") {
            found_branch = true;
            if value != "(detached)" {
                status.branch = Some(value.to_owned());
            }
        } else if let Some(value) = line.strip_prefix("# branch.upstream ") {
            status.upstream = Some(value.to_owned());
        } else if let Some(value) = line.strip_prefix("# branch.ab ") {
            let mut counts = value.split_ascii_whitespace();
            let ahead = counts
                .next()
                .and_then(|count| count.strip_prefix('+'))
                .and_then(|count| count.parse().ok());
            let behind = counts
                .next()
                .and_then(|count| count.strip_prefix('-'))
                .and_then(|count| count.parse().ok());
            match (ahead, behind, counts.next()) {
                (Some(ahead), Some(behind), None) => {
                    status.ahead = Some(ahead);
                    status.behind = Some(behind);
                }
                _ => {
                    return Err(format!(
                        "Git returned invalid branch divergence data: {line}"
                    ));
                }
            }
        } else if !line.is_empty() && !line.starts_with('#') {
            status.dirty = true;
        }
    }

    if !found_branch {
        return Err("Git status did not include branch identity".to_owned());
    }
    Ok(status)
}

fn print_status(status: &BranchStatus) {
    match &status.branch {
        Some(branch) => println!("  branch: {branch}"),
        None => println!(
            "  branch: detached{}",
            status
                .commit
                .as_deref()
                .map(|commit| format!(" at {}", short_commit(commit)))
                .unwrap_or_default()
        ),
    }
    println!(
        "  worktree: {}",
        if status.dirty { "dirty" } else { "clean" }
    );
    match (&status.upstream, status.ahead, status.behind) {
        (Some(upstream), Some(ahead), Some(behind)) => {
            println!("  upstream: {upstream} (ahead {ahead}, behind {behind})");
        }
        (Some(upstream), _, _) => println!("  upstream: {upstream} (divergence unavailable)"),
        (None, _, _) => println!("  upstream: none"),
    }
}

fn short_commit(commit: &str) -> &str {
    commit.get(..commit.len().min(12)).unwrap_or(commit)
}

const BRANCH_TASKS_FILE: &str = "branch-tasks.toml";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct BranchTaskState {
    schema: u32,
    #[serde(default)]
    tasks: Vec<BranchTaskRecord>,
}

impl BranchTaskState {
    fn new(tasks: Vec<BranchTaskRecord>) -> Self {
        Self { schema: 1, tasks }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct BranchTaskRecord {
    id: String,
    title: Option<String>,
    lifetime: BranchTaskLifetime,
    started_at_unix_seconds: u64,
    repositories: Vec<BranchTaskRepository>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct BranchTaskRepository {
    /// Superworkspace-relative identity, never an absolute machine path.
    name: String,
    branch: String,
    base_branch: Option<String>,
    base_commit: String,
}

#[derive(Debug)]
struct RepositoryBranchPlan {
    name: String,
    root: PathBuf,
    base_branch: Option<String>,
    base_commit: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum IntegrationDisposition {
    AlreadyIntegrated,
    FastForward,
    MergeCommit,
    Conflicts,
}

#[derive(Debug)]
struct IntegrationPlan {
    name: String,
    root: PathBuf,
    branch: String,
    target_branch: String,
    current_branch: Option<String>,
    task_commit: String,
    target_commit: String,
    disposition: IntegrationDisposition,
}

fn execute_task(command: BranchTaskCommand, state: &ShellState) -> Result<(), String> {
    match command {
        BranchTaskCommand::List => list_tasks(state),
        BranchTaskCommand::Show { id } => show_task(&id, state),
        BranchTaskCommand::Preview {
            id,
            repositories,
            strategy,
        } => preview_task_integration(&id, repositories, strategy, state),
        BranchTaskCommand::Integrate {
            id,
            repositories,
            strategy,
            confirm_plan,
        } => integrate_task(&id, repositories, strategy, &confirm_plan, state),
        BranchTaskCommand::Checkout { id, repository } => {
            checkout_task_branch(&id, &repository, state)
        }
        BranchTaskCommand::Continue { id, repository } => {
            continue_task_merge(&id, &repository, state)
        }
        BranchTaskCommand::Abort { id, repository } => abort_task_merge(&id, &repository, state),
        BranchTaskCommand::Start {
            id,
            repositories,
            title,
            branch,
            lifetime,
        } => start_task(id, repositories, title, branch, lifetime, state),
        BranchTaskCommand::Attach {
            id,
            repository,
            branch,
            base,
            title,
            lifetime,
        } => attach_task(id, repository, branch, base, title, lifetime, state),
    }
}

fn checkout_task_branch(id: &str, repository_name: &str, state: &ShellState) -> Result<(), String> {
    let task = load_task(id, state)?;
    let link = select_task_links(
        &task.repositories,
        std::slice::from_ref(&repository_name.to_owned()),
    )?
    .into_iter()
    .next()
    .ok_or_else(|| "the selected task repository was not found".to_owned())?;
    let superworkspace = registered_superworkspace(state)?;
    let repository = superworkspace
        .repositories
        .iter()
        .find(|repository| repository.name == link.name)
        .ok_or_else(|| "repository is not present in the registered Superworkspace".to_owned())?;
    let git = git_provider::resolve()?;
    checkout_linked_task_branch(&git, &repository.root, &link)?;
    println!("Checked out task '{}' in {}.", id, link.name);
    Ok(())
}

fn checkout_linked_task_branch(
    git: &GitProvider,
    root: &Path,
    link: &BranchTaskRepository,
) -> Result<(), String> {
    let repository = SuperworkspaceRepository {
        name: link.name.clone(),
        root: root.to_path_buf(),
        kind: vapor_core::superworkspace::SuperworkspaceRepositoryKind::ContainerRepo,
    };
    if switch_existing_local_branch(git, &repository, &link.branch)? {
        println!("Task branch '{}' is already checked out.", link.branch);
    }
    Ok(())
}

fn switch_existing_local_branch(
    git: &GitProvider,
    repository: &SuperworkspaceRepository,
    branch: &str,
) -> Result<bool, String> {
    vapor_core::git_workspace::checkout_local_branch(git, &repository.root, branch)
}

fn continue_task_merge(id: &str, repository_name: &str, state: &ShellState) -> Result<(), String> {
    let task = load_task(id, state)?;
    let link = select_task_links(
        &task.repositories,
        std::slice::from_ref(&repository_name.to_owned()),
    )?
    .into_iter()
    .next()
    .ok_or_else(|| "the selected task repository was not found".to_owned())?;
    let superworkspace = registered_superworkspace(state)?;
    let repository = superworkspace
        .repositories
        .iter()
        .find(|repository| repository.name == link.name)
        .ok_or_else(|| "repository is not present in the registered Superworkspace".to_owned())?;
    let git = git_provider::resolve()?;
    finish_task_merge(&git, &repository.root, id, &link)?;
    Ok(())
}

fn finish_task_merge(
    git: &GitProvider,
    root: &Path,
    id: &str,
    link: &BranchTaskRepository,
) -> Result<(), String> {
    vapor_core::git_workspace::continue_saved_task_merge(
        git,
        root,
        id,
        &core_task_merge_link(link),
    )?;
    println!("Completed task '{id}' merge in {}.", link.name);
    println!("The task branch was retained; no remote was contacted.");
    Ok(())
}

fn abort_task_merge(id: &str, repository_name: &str, state: &ShellState) -> Result<(), String> {
    let task = load_task(id, state)?;
    let link = select_task_links(
        &task.repositories,
        std::slice::from_ref(&repository_name.to_owned()),
    )?
    .into_iter()
    .next()
    .ok_or_else(|| "the selected task repository was not found".to_owned())?;
    let superworkspace = registered_superworkspace(state)?;
    let repository = superworkspace
        .repositories
        .iter()
        .find(|repository| repository.name == link.name)
        .ok_or_else(|| "repository is not present in the registered Superworkspace".to_owned())?;
    let git = git_provider::resolve()?;
    abort_task_merge_for_repository(&git, &repository.root, id, &link)
}

fn abort_task_merge_for_repository(
    git: &GitProvider,
    root: &Path,
    id: &str,
    link: &BranchTaskRepository,
) -> Result<(), String> {
    vapor_core::git_workspace::abort_saved_task_merge(git, root, id, &core_task_merge_link(link))?;
    println!("Aborted task '{id}' merge in {}.", link.name);
    println!("Git restored the pre-merge checkout; no remote was contacted.");
    Ok(())
}

fn core_task_merge_link(
    link: &BranchTaskRepository,
) -> vapor_core::git_workspace::SavedTaskMergeLink {
    vapor_core::git_workspace::SavedTaskMergeLink {
        branch: link.branch.clone(),
        base_branch: link.base_branch.clone(),
        base_commit: link.base_commit.clone(),
    }
}

fn validate_task_merge_state(
    git: &GitProvider,
    root: &Path,
    link: &BranchTaskRepository,
) -> Result<(String, String), String> {
    ensure_only_merge_in_progress(git, root)?;
    let base_branch = link
        .base_branch
        .as_deref()
        .ok_or_else(|| "saved task has no recorded integration base".to_owned())?;
    let current_branch =
        git_for_repository(git, root, ["symbolic-ref", "--quiet", "--short", "HEAD"])?;
    if !current_branch.status.success()
        || String::from_utf8_lossy(&current_branch.stdout).trim() != base_branch
    {
        return Err(format!(
            "active merge is not on saved task base branch '{}'; no action was taken",
            escape_terminal_controls(base_branch)
        ));
    }
    let base_commit = branch_tip(git, root, base_branch)?;
    let head = git_for_repository(git, root, ["rev-parse", "HEAD"])?;
    if !head.status.success() || String::from_utf8_lossy(&head.stdout).trim() != base_commit {
        return Err(
            "active merge target no longer matches its saved base branch; no action was taken"
                .to_owned(),
        );
    }
    let task_commit = branch_tip(git, root, &link.branch)?;
    let merge_commit = merge_head(git, root)?
        .ok_or_else(|| "no Git merge is in progress in this repository".to_owned())?;
    if merge_commit != task_commit {
        return Err(
            "active merge source does not match the saved task branch; no action was taken"
                .to_owned(),
        );
    }
    Ok((base_commit, task_commit))
}

fn merge_head(git: &GitProvider, root: &Path) -> Result<Option<String>, String> {
    let output = git_for_repository(
        git,
        root,
        ["rev-parse", "--verify", "--quiet", "MERGE_HEAD^{commit}"],
    )?;
    match output.status.code() {
        Some(0) => Ok(Some(
            String::from_utf8_lossy(&output.stdout).trim().to_owned(),
        )),
        Some(1) => Ok(None),
        _ => Err(command_failure(
            "could not inspect Git merge state",
            &output,
        )),
    }
}

fn ensure_only_merge_in_progress(git: &GitProvider, root: &Path) -> Result<(), String> {
    if merge_head(git, root)?.is_none() {
        return Err("no Git merge is in progress in this repository".to_owned());
    }
    for marker in [
        "REBASE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "BISECT_LOG",
        "rebase-apply",
        "rebase-merge",
        "sequencer",
    ] {
        let output = git_for_repository(git, root, ["rev-parse", "--git-path", marker])?;
        if !output.status.success() {
            return Err(command_failure(
                "could not check Git operation state",
                &output,
            ));
        }
        let path = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
        let path = if path.is_absolute() {
            path
        } else {
            root.join(path)
        };
        if path.exists() {
            return Err(format!("Git operation '{}' is also in progress", marker));
        }
    }
    Ok(())
}

fn attach_task(
    id: String,
    repository_name: String,
    branch: String,
    base_branch: String,
    title: Option<String>,
    lifetime: Option<BranchTaskLifetime>,
    state: &ShellState,
) -> Result<(), String> {
    validate_task_id(&id)?;
    if branch == base_branch {
        return Err("task branch and integration base must be different branches".to_owned());
    }
    let superworkspace = registered_superworkspace(state)?;
    let repository_names = superworkspace
        .repositories
        .iter()
        .map(|repository| repository.name.clone())
        .collect::<Vec<_>>();
    select_repositories(&repository_names, std::slice::from_ref(&repository_name))?;
    let repository = superworkspace
        .repositories
        .iter()
        .find(|repository| repository.name == repository_name)
        .expect("selected repository came from the workspace inventory");
    let git = git_provider::resolve()?;
    validate_branch_name(&git, &branch)?;
    validate_branch_name(&git, &base_branch)?;
    ensure_local_branch_exists(&git, &repository.root, &branch)?;
    ensure_local_branch_exists(&git, &repository.root, &base_branch)?;
    let base_commit = branch_tip(&git, &repository.root, &base_branch)?;

    let state_path = task_state_path(state)?;
    let mut task_state = load_task_state(&state_path)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    attach_task_link(
        &mut task_state,
        id.clone(),
        title,
        lifetime,
        BranchTaskRepository {
            name: repository_name.clone(),
            branch: branch.clone(),
            base_branch: Some(base_branch.clone()),
            base_commit,
        },
        now,
    )?;
    save_task_state(&state_path, &task_state)?;

    println!("Vapor Branch Task Attach");
    println!("  task: {id}");
    println!("  repository: {repository_name}");
    println!("  existing branch: {branch}");
    println!("  integration base: {base_branch}");
    println!("  checkout or branch refs changed: no");
    Ok(())
}

fn attach_task_link(
    state: &mut BranchTaskState,
    id: String,
    title: Option<String>,
    lifetime: Option<BranchTaskLifetime>,
    repository: BranchTaskRepository,
    now: u64,
) -> Result<(), String> {
    validate_task_id(&id)?;
    if let Some(task) = state.tasks.iter_mut().find(|task| task.id == id) {
        if title.is_some() || lifetime.is_some() {
            return Err(
                "task title and retention are set when the task is first recorded; omit them when attaching another repository".to_owned(),
            );
        }
        if task
            .repositories
            .iter()
            .any(|existing| existing.name == repository.name)
        {
            return Err(format!(
                "branch task '{}' already has a link for repository '{}'",
                task.id, repository.name
            ));
        }
        task.repositories.push(repository);
        return Ok(());
    }

    state.tasks.push(BranchTaskRecord {
        id,
        title: title.filter(|value| !value.trim().is_empty()),
        lifetime: lifetime.unwrap_or(BranchTaskLifetime::Temporary),
        started_at_unix_seconds: now,
        repositories: vec![repository],
    });
    Ok(())
}

fn preview_task_integration(
    id: &str,
    requested_repositories: Vec<String>,
    strategy: BranchTaskMergeStrategy,
    state: &ShellState,
) -> Result<(), String> {
    let task = load_task(id, state)?;
    let superworkspace = registered_superworkspace(state)?;
    let git = git_provider::resolve()?;
    let selected = select_task_links(&task.repositories, &requested_repositories)?;

    println!("Vapor Branch Task Integration Preview");
    println!("  task: {}", task.id);
    println!("  strategy: {}", strategy_label(strategy));
    println!("  linked repositories selected: {}", selected.len());

    let (plans, failures) =
        preflight_selected_integrations(&git, &superworkspace, &selected, strategy);
    for plan in &plans {
        println!();
        println!("{}", plan.name);
        print_integration_plan(plan);
    }
    for failure in &failures {
        println!();
        println!("  integration: blocked");
        println!("  reason: {failure}");
    }
    if failures.is_empty() {
        println!();
        println!(
            "  confirmation token: {}",
            integration_preview_token(&task.id, strategy, &plans)
        );
    } else {
        println!();
        println!("No repository was changed. Resolve the listed blockers and preview again.");
    }
    Ok(())
}

fn integrate_task(
    id: &str,
    requested_repositories: Vec<String>,
    strategy: BranchTaskMergeStrategy,
    confirm_plan: &str,
    state: &ShellState,
) -> Result<(), String> {
    let task = load_task(id, state)?;
    let superworkspace = registered_superworkspace(state)?;
    let git = git_provider::resolve()?;
    let selected = select_task_links(&task.repositories, &requested_repositories)?;

    // Gather the full plan before changing any checkout. This makes ordinary
    // state conflicts fail before the first repository is integrated.
    let (plans, failures) =
        preflight_selected_integrations(&git, &superworkspace, &selected, strategy);

    println!("Vapor Branch Task Integration");
    println!("  task: {}", task.id);
    println!("  strategy: {}", strategy_label(strategy));
    println!(
        "  preflighted repositories: {}",
        plans.len() + failures.len()
    );
    for plan in &plans {
        println!();
        println!("{}", plan.name);
        print_integration_plan(plan);
    }
    for failure in &failures {
        println!();
        println!("  blocked: {failure}");
    }
    if !failures.is_empty() {
        return Err(format!(
            "integration preflight failed; no repository was changed: {}",
            failures.join("; ")
        ));
    }
    let current_token = integration_preview_token(&task.id, strategy, &plans);
    println!("  confirmation token: {current_token}");
    if !confirm_integration_preview(confirm_plan, &current_token) {
        return Err(format!(
            "preview changed since it was reviewed; no repository was changed. Run `branch task preview {}` again and integrate with `--confirm-plan {current_token}`",
            task.id
        ));
    }

    let has_conflicts = plans
        .iter()
        .any(|plan| plan.disposition == IntegrationDisposition::Conflicts);
    if has_conflicts && plans.len() != 1 {
        return Err(
            "a conflict-bearing integration must select exactly one repository; no repository was changed".to_owned(),
        );
    }

    let mut integrated = Vec::new();
    for plan in &plans {
        if plan.disposition == IntegrationDisposition::AlreadyIntegrated {
            println!("{}: already integrated; skipped", plan.name);
            continue;
        }
        if let Err(error) = apply_integration_plan(&git, plan, strategy) {
            return Err(integration_failure(&plan.name, &integrated, &error));
        }
        integrated.push(plan.name.as_str());
        println!(
            "{}: integrated {} into {}",
            plan.name, plan.branch, plan.target_branch
        );
    }

    println!();
    println!("Local integration finished. Task branches were retained; no remote was contacted.");
    Ok(())
}

fn integration_preview_token(
    task_id: &str,
    strategy: BranchTaskMergeStrategy,
    plans: &[IntegrationPlan],
) -> String {
    let mut hasher = DefaultHasher::new();
    "vapor-branch-integration-preview-v1".hash(&mut hasher);
    task_id.hash(&mut hasher);
    strategy_label(strategy).hash(&mut hasher);
    plans.len().hash(&mut hasher);
    for plan in plans {
        plan.name.hash(&mut hasher);
        plan.branch.hash(&mut hasher);
        plan.target_branch.hash(&mut hasher);
        plan.current_branch.hash(&mut hasher);
        plan.task_commit.hash(&mut hasher);
        plan.target_commit.hash(&mut hasher);
        plan.disposition.hash(&mut hasher);
    }
    format!("v1-{:016x}", hasher.finish())
}

fn confirm_integration_preview(expected: &str, current: &str) -> bool {
    expected == current
}

fn apply_integration_plan(
    git: &GitProvider,
    plan: &IntegrationPlan,
    strategy: BranchTaskMergeStrategy,
) -> Result<(), String> {
    if plan.disposition == IntegrationDisposition::AlreadyIntegrated {
        return Ok(());
    }
    ensure_branch_tip(git, &plan.root, &plan.branch, &plan.task_commit)?;
    ensure_branch_tip(git, &plan.root, &plan.target_branch, &plan.target_commit)?;
    if plan.current_branch.as_deref() != Some(&plan.target_branch) {
        let switch = git_for_repository(
            git,
            &plan.root,
            [
                "switch",
                "--no-overwrite-ignore",
                plan.target_branch.as_str(),
            ],
        )?;
        if !switch.status.success() {
            return Err(command_failure(
                "could not switch to the recorded target branch",
                &switch,
            ));
        }
    }
    ensure_branch_tip(git, &plan.root, &plan.target_branch, &plan.target_commit)?;
    ensure_branch_tip(git, &plan.root, &plan.branch, &plan.task_commit)?;
    let output = match strategy {
        BranchTaskMergeStrategy::Merge => git_for_repository(
            git,
            &plan.root,
            ["merge", "--no-edit", plan.task_commit.as_str()],
        ),
        BranchTaskMergeStrategy::FfOnly => git_for_repository(
            git,
            &plan.root,
            ["merge", "--ff-only", plan.task_commit.as_str()],
        ),
    }?;
    if output.status.success() {
        Ok(())
    } else if plan.disposition == IntegrationDisposition::Conflicts
        && merge_head(git, &plan.root)?.is_some()
    {
        Err(format!(
            "Git opened the expected merge conflict in {}; inspect with `branch conflict show --repository {} --path PATH`, resolve with `branch conflict resolve` or edit and `branch stage`, then run `branch task continue` or `branch task abort`",
            plan.name, plan.name
        ))
    } else {
        Err(command_failure(
            "Git could not integrate the task branch",
            &output,
        ))
    }
}

fn load_task<'a>(id: &str, state: &'a ShellState) -> Result<BranchTaskRecord, String> {
    let path = task_state_path(state)?;
    let task_state = load_task_state(&path)?;
    task_state
        .tasks
        .into_iter()
        .find(|task| task.id == id)
        .ok_or_else(|| format!("branch task '{id}' is not recorded under the selected Vapor root"))
}

fn select_task_links(
    linked_repositories: &[BranchTaskRepository],
    requested: &[String],
) -> Result<Vec<BranchTaskRepository>, String> {
    if requested.is_empty() {
        if linked_repositories.is_empty() {
            return Err("the saved task has no linked repositories".to_owned());
        }
        return Ok(linked_repositories.to_vec());
    }
    let mut selected = HashSet::new();
    let mut result = Vec::with_capacity(requested.len());
    for name in requested {
        if !selected.insert(name) {
            return Err(format!("repository '{name}' was selected more than once"));
        }
        let link = linked_repositories
            .iter()
            .find(|repository| &repository.name == name)
            .ok_or_else(|| format!("'{name}' is not linked to this saved Vapor task"))?;
        result.push(link.clone());
    }
    Ok(result)
}

fn integration_plan(
    git: &GitProvider,
    superworkspace: &VaporSuperworkspace,
    task_repository: &BranchTaskRepository,
    strategy: BranchTaskMergeStrategy,
) -> Result<IntegrationPlan, String> {
    let repository = superworkspace
        .repositories
        .iter()
        .find(|repository| repository.name == task_repository.name)
        .ok_or_else(|| "repository is not present in the registered Superworkspace".to_owned())?;
    preflight_integration(git, task_repository, &repository.root, strategy)
}

fn preflight_selected_integrations(
    git: &GitProvider,
    superworkspace: &VaporSuperworkspace,
    selected: &[BranchTaskRepository],
    strategy: BranchTaskMergeStrategy,
) -> (Vec<IntegrationPlan>, Vec<String>) {
    let mut plans = Vec::with_capacity(selected.len());
    let mut failures = Vec::new();
    for task_repository in selected {
        match integration_plan(git, superworkspace, task_repository, strategy) {
            Ok(plan) => plans.push(plan),
            Err(error) => failures.push(format!("{}: {error}", task_repository.name)),
        }
    }
    (plans, failures)
}

fn preflight_integration(
    git: &GitProvider,
    task_repository: &BranchTaskRepository,
    root: &Path,
    strategy: BranchTaskMergeStrategy,
) -> Result<IntegrationPlan, String> {
    let target_branch = task_repository.base_branch.as_deref().ok_or_else(|| {
        "task was created from detached HEAD and has no recorded integration target".to_owned()
    })?;
    validate_branch_name(git, &task_repository.branch)?;
    validate_branch_name(git, target_branch)?;

    let status = inspect_repository(
        git,
        &SuperworkspaceRepository {
            name: task_repository.name.clone(),
            root: root.to_path_buf(),
            kind: vapor_core::superworkspace::SuperworkspaceRepositoryKind::ContainerRepo,
        },
    )?;
    if status.dirty {
        return Err(
            "worktree has uncommitted changes; commit or stash them before integration".to_owned(),
        );
    }
    ensure_no_git_operation_in_progress(git, root)?;
    ensure_local_branch_exists(git, root, &task_repository.branch)?;
    ensure_local_branch_exists(git, root, target_branch)?;
    let task_commit = branch_tip(git, root, &task_repository.branch)?;
    let target_commit = branch_tip(git, root, target_branch)?;

    let counts = git_for_repository(
        git,
        root,
        [
            "rev-list",
            "--left-right",
            "--count",
            &format!("{target_commit}...{task_commit}"),
        ],
    )?;
    if !counts.status.success() {
        return Err(command_failure(
            "could not compare task and target branches",
            &counts,
        ));
    }
    let (target_ahead, task_ahead) =
        parse_revision_delta(&String::from_utf8_lossy(&counts.stdout))?;
    let disposition = if task_ahead == 0 {
        IntegrationDisposition::AlreadyIntegrated
    } else if target_ahead == 0 {
        IntegrationDisposition::FastForward
    } else {
        if strategy == BranchTaskMergeStrategy::FfOnly {
            return Err(
                "branches diverged; --strategy ff-only will not create a merge commit".to_owned(),
            );
        }
        if !git_supports_two_commit_merge_tree(git.version()) {
            return Err(format!(
                "divergent merge preview requires Git 2.38 or newer; detected Git {}. Fast-forward integration remains available, and Vapor's overall Git minimum remains 2.30",
                git.version()
            ));
        }
        let merge_tree =
            git_for_repository(git, root, ["merge-tree", &target_commit, &task_commit])?;
        let merge_disposition = match merge_tree.status.code() {
            Some(0) => IntegrationDisposition::MergeCommit,
            Some(1) => IntegrationDisposition::Conflicts,
            _ => {
                return Err(command_failure(
                    "could not preflight the merge tree",
                    &merge_tree,
                ));
            }
        };
        ensure_committer_identity(git, root)?;
        merge_disposition
    };

    Ok(IntegrationPlan {
        name: task_repository.name.clone(),
        root: root.to_path_buf(),
        branch: task_repository.branch.clone(),
        target_branch: target_branch.to_owned(),
        current_branch: status.branch,
        task_commit,
        target_commit,
        disposition,
    })
}

fn ensure_local_branch_exists(git: &GitProvider, root: &Path, branch: &str) -> Result<(), String> {
    let reference = format!("refs/heads/{branch}");
    let output = git_for_repository(git, root, ["show-ref", "--verify", "--quiet", &reference])?;
    if output.status.success() {
        Ok(())
    } else if output.status.code() == Some(1) {
        Err(format!("local branch '{branch}' does not exist"))
    } else {
        Err(command_failure(
            "could not inspect a recorded branch",
            &output,
        ))
    }
}

fn branch_tip(git: &GitProvider, root: &Path, branch: &str) -> Result<String, String> {
    let reference = format!("refs/heads/{branch}^{{commit}}");
    let output = git_for_repository(git, root, ["rev-parse", "--verify", &reference])?;
    if !output.status.success() {
        return Err(command_failure(
            "could not resolve a recorded branch tip",
            &output,
        ));
    }
    let commit = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if commit.is_empty() {
        Err(format!(
            "Git returned an empty commit for branch '{branch}'"
        ))
    } else {
        Ok(commit)
    }
}

fn ensure_branch_tip(
    git: &GitProvider,
    root: &Path,
    branch: &str,
    expected: &str,
) -> Result<(), String> {
    let actual = branch_tip(git, root, branch)?;
    if actual == expected {
        Ok(())
    } else {
        Err(format!(
            "branch '{branch}' changed after preview; expected {}, found {}. Preview again before integrating",
            short_commit(expected),
            short_commit(&actual)
        ))
    }
}

fn ensure_no_git_operation_in_progress(git: &GitProvider, root: &Path) -> Result<(), String> {
    for marker in [
        "MERGE_HEAD",
        "REBASE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "BISECT_LOG",
        "rebase-apply",
        "rebase-merge",
        "sequencer",
    ] {
        let output = git_for_repository(git, root, ["rev-parse", "--git-path", marker])?;
        if !output.status.success() {
            return Err(command_failure(
                "could not check Git operation state",
                &output,
            ));
        }
        let path = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
        let path = if path.is_absolute() {
            path
        } else {
            root.join(path)
        };
        if path.exists() {
            return Err(format!("Git operation '{}' is still in progress", marker));
        }
    }
    Ok(())
}

fn git_supports_two_commit_merge_tree(version: &str) -> bool {
    let mut parts = version.split('.');
    let Some(major) = parts.next().and_then(|part| part.parse::<u64>().ok()) else {
        return false;
    };
    let Some(minor) = parts.next().and_then(|part| {
        part.chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse::<u64>()
            .ok()
    }) else {
        return false;
    };
    major > 2 || (major == 2 && minor >= 38)
}

fn ensure_committer_identity(git: &GitProvider, root: &Path) -> Result<(), String> {
    let output = git_for_repository(git, root, ["var", "GIT_COMMITTER_IDENT"])?;
    if output.status.success() {
        Ok(())
    } else {
        Err(command_failure(
            "a merge commit is needed, but Git has no committer identity configured",
            &output,
        ))
    }
}

fn print_integration_plan(plan: &IntegrationPlan) {
    let disposition = match plan.disposition {
        IntegrationDisposition::AlreadyIntegrated => "already integrated; will skip",
        IntegrationDisposition::FastForward => "can fast-forward",
        IntegrationDisposition::MergeCommit => "can create a merge commit",
        IntegrationDisposition::Conflicts => {
            "conflicts expected; confirmed integration opens a single-repository merge"
        }
    };
    println!("  task branch: {}", plan.branch);
    println!("  target: {}", plan.target_branch);
    if plan.current_branch.as_deref() != Some(&plan.target_branch)
        && plan.disposition != IntegrationDisposition::AlreadyIntegrated
    {
        println!(
            "  checkout: integrate will switch from '{}' to the target branch",
            plan.current_branch.as_deref().unwrap_or("detached HEAD")
        );
    }
    println!("  integration: {disposition}");
}

fn strategy_label(strategy: BranchTaskMergeStrategy) -> &'static str {
    match strategy {
        BranchTaskMergeStrategy::Merge => "merge",
        BranchTaskMergeStrategy::FfOnly => "ff-only",
    }
}

fn integration_failure(current: &str, integrated: &[&str], error: &str) -> String {
    let integrated = if integrated.is_empty() {
        "none".to_owned()
    } else {
        integrated.join(", ")
    };
    format!(
        "integration stopped in {current}: {error}. Already integrated in this invocation: {integrated}. No remote was contacted; inspect local status before retrying"
    )
}

fn show_task(id: &str, state: &ShellState) -> Result<(), String> {
    let path = task_state_path(state)?;
    let task_state = load_task_state(&path)?;
    let task = task_state
        .tasks
        .iter()
        .find(|task| task.id == id)
        .ok_or_else(|| {
            format!("branch task '{id}' is not recorded under the selected Vapor root")
        })?;
    let superworkspace = registered_superworkspace(state)?;
    let git = git_provider::resolve()?;

    println!("Vapor Branch Task");
    println!("  id: {}", task.id);
    println!("  title: {}", task.title.as_deref().unwrap_or("(untitled)"));
    println!("  retention: {}", lifetime_label(task.lifetime));

    for task_repository in &task.repositories {
        println!();
        println!("{}", task_repository.name);
        println!("  task branch: {}", task_repository.branch);
        println!(
            "  base: {} at {}",
            task_repository
                .base_branch
                .as_deref()
                .unwrap_or("detached HEAD"),
            short_commit(&task_repository.base_commit)
        );
        let Some(repository) = superworkspace
            .repositories
            .iter()
            .find(|repository| repository.name == task_repository.name)
        else {
            println!("  local workspace repo: missing from the registered Superworkspace");
            continue;
        };
        match inspect_task_branch(
            &git,
            &repository.root,
            &task_repository.branch,
            &task_repository.base_commit,
        ) {
            Ok(observation) => print_task_branch_observation(&observation),
            Err(error) => {
                println!("  local state: unavailable");
                println!("  detail: {error}");
            }
        }
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
struct TaskBranchObservation {
    exists: bool,
    current_branch: Option<String>,
    checked_out: bool,
    dirty: bool,
    upstream: Option<String>,
    upstream_ahead: Option<usize>,
    upstream_behind: Option<usize>,
    base_ahead: Option<usize>,
    base_behind: Option<usize>,
}

fn inspect_task_branch(
    git: &GitProvider,
    repository: &Path,
    branch: &str,
    base_commit: &str,
) -> Result<TaskBranchObservation, String> {
    let current = inspect_repository(
        git,
        &SuperworkspaceRepository {
            name: repository.display().to_string(),
            root: repository.to_path_buf(),
            kind: vapor_core::superworkspace::SuperworkspaceRepositoryKind::ContainerRepo,
        },
    )?;
    let reference = format!("refs/heads/{branch}");
    let ref_output = git_for_repository(
        git,
        repository,
        ["show-ref", "--verify", "--quiet", &reference],
    )?;
    if ref_output.status.code() == Some(1) {
        return Ok(TaskBranchObservation {
            exists: false,
            current_branch: current.branch,
            checked_out: false,
            dirty: current.dirty,
            upstream: None,
            upstream_ahead: None,
            upstream_behind: None,
            base_ahead: None,
            base_behind: None,
        });
    }
    if !ref_output.status.success() {
        return Err(command_failure(
            "could not inspect task branch ref",
            &ref_output,
        ));
    }

    let delta = git_for_repository(
        git,
        repository,
        [
            "rev-list",
            "--left-right",
            "--count",
            &format!("{base_commit}...{reference}"),
        ],
    )?;
    let (base_behind, base_ahead) = if delta.status.success() {
        parse_revision_delta(&String::from_utf8_lossy(&delta.stdout))?
    } else {
        return Err(command_failure(
            "could not compare task branch with its saved base",
            &delta,
        ));
    };
    let checked_out = current.branch.as_deref() == Some(branch);
    let (upstream, upstream_ahead, upstream_behind) =
        inspect_task_branch_upstream(git, repository, branch, &reference)?;
    Ok(TaskBranchObservation {
        exists: true,
        current_branch: current.branch,
        checked_out,
        dirty: current.dirty,
        upstream,
        upstream_ahead,
        upstream_behind,
        base_ahead: Some(base_ahead),
        base_behind: Some(base_behind),
    })
}

fn inspect_task_branch_upstream(
    git: &GitProvider,
    repository: &Path,
    branch: &str,
    branch_ref: &str,
) -> Result<(Option<String>, Option<usize>, Option<usize>), String> {
    let upstream_ref = git_for_repository_args(
        git,
        repository,
        [
            OsString::from("for-each-ref"),
            OsString::from("--format=%(upstream)"),
            OsString::from(branch_ref),
        ],
    )?;
    if !upstream_ref.status.success() {
        return Err(command_failure(
            "could not inspect task branch upstream",
            &upstream_ref,
        ));
    }
    let upstream_ref = String::from_utf8_lossy(&upstream_ref.stdout)
        .trim()
        .to_owned();
    let configured = if upstream_ref.is_empty() {
        let remote = read_branch_config(git, repository, branch, "remote")?;
        let Some(remote) = remote else {
            return Ok((None, None, None));
        };
        let merge = read_branch_config(git, repository, branch, "merge")?.ok_or_else(|| {
            format!(
                "task branch '{branch}' configures upstream remote '{remote}' without a merge ref"
            )
        })?;
        let merge_name = merge.strip_prefix("refs/heads/").unwrap_or(merge.as_str());
        let label = if remote == "." {
            merge_name.to_owned()
        } else {
            format!("{remote}/{merge_name}")
        };
        // A missing tracking ref is still useful state: retain the configured
        // upstream label while leaving its divergence unavailable.
        return Ok((Some(label), None, None));
    } else {
        upstream_ref.clone()
    };

    let upstream_label = configured
        .strip_prefix("refs/remotes/")
        .or_else(|| configured.strip_prefix("refs/heads/"))
        .or_else(|| configured.strip_prefix("refs/"))
        .unwrap_or(&configured)
        .to_owned();
    let tracking_ref = git_for_repository_args(
        git,
        repository,
        [
            OsString::from("show-ref"),
            OsString::from("--verify"),
            OsString::from("--quiet"),
            OsString::from(&upstream_ref),
        ],
    )?;
    match tracking_ref.status.code() {
        Some(0) => {}
        Some(1) => return Ok((Some(upstream_label), None, None)),
        _ => {
            return Err(command_failure(
                "could not check task branch upstream ref",
                &tracking_ref,
            ));
        }
    }

    let delta = git_for_repository_args(
        git,
        repository,
        [
            OsString::from("rev-list"),
            OsString::from("--left-right"),
            OsString::from("--count"),
            OsString::from(format!("{upstream_ref}...{branch_ref}")),
        ],
    )?;
    if !delta.status.success() {
        return Err(command_failure(
            "could not compare task branch with its cached upstream",
            &delta,
        ));
    }
    let (behind, ahead) = parse_revision_delta(&String::from_utf8_lossy(&delta.stdout))?;
    Ok((Some(upstream_label), Some(ahead), Some(behind)))
}

fn read_branch_config(
    git: &GitProvider,
    repository: &Path,
    branch: &str,
    setting: &str,
) -> Result<Option<String>, String> {
    let key = config_subsection_key("branch", branch, setting);
    let output = git_for_repository_args(
        git,
        repository,
        [OsString::from("config"), OsString::from("--get"), key],
    )?;
    match output.status.code() {
        Some(0) => {
            let value = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            if value.is_empty() {
                Err(format!(
                    "task branch '{branch}' has an empty upstream setting"
                ))
            } else {
                Ok(Some(value))
            }
        }
        Some(1) => Ok(None),
        _ => Err(command_failure(
            "could not read task branch upstream configuration",
            &output,
        )),
    }
}

fn config_subsection_key(section: &str, subsection: &str, setting: &str) -> OsString {
    let escaped_subsection = if subsection.contains(['.', '"', '\\']) {
        format!(
            "\"{}\"",
            subsection.replace('\\', "\\\\").replace('"', "\\\"")
        )
    } else {
        subsection.to_owned()
    };
    OsString::from(format!("{section}.{escaped_subsection}.{setting}"))
}

fn parse_revision_delta(output: &str) -> Result<(usize, usize), String> {
    let mut fields = output.split_ascii_whitespace();
    let behind = fields.next().and_then(|value| value.parse::<usize>().ok());
    let ahead = fields.next().and_then(|value| value.parse::<usize>().ok());
    match (behind, ahead, fields.next()) {
        (Some(behind), Some(ahead), None) => Ok((behind, ahead)),
        _ => Err(format!(
            "Git returned invalid task divergence data: {}",
            output.trim()
        )),
    }
}

fn print_task_branch_observation(observation: &TaskBranchObservation) {
    match (observation.exists, observation.checked_out) {
        (false, _) => println!("  local branch: missing"),
        (true, true) => println!(
            "  local branch: checked out ({})",
            if observation.dirty { "dirty" } else { "clean" }
        ),
        (true, false) => println!(
            "  local branch: present, not checked out (current: {}; worktree {})",
            observation
                .current_branch
                .as_deref()
                .unwrap_or("detached HEAD"),
            if observation.dirty { "dirty" } else { "clean" }
        ),
    }
    if let (Some(ahead), Some(behind)) = (observation.base_ahead, observation.base_behind) {
        println!("  since recorded base: ahead {ahead}, behind {behind}");
    } else {
        println!("  since recorded base: unavailable");
    }
    match (
        &observation.upstream,
        observation.upstream_ahead,
        observation.upstream_behind,
    ) {
        (Some(upstream), Some(ahead), Some(behind)) => println!(
            "  cached upstream: {upstream} (ahead {ahead}, behind {behind}; may be stale until explicit refresh)"
        ),
        (Some(upstream), _, _) => println!(
            "  cached upstream: {upstream} (tracking ref unavailable; refresh explicitly if this is a remote upstream)"
        ),
        (None, _, _) => println!("  upstream: none"),
    }
}

fn registered_superworkspace(state: &ShellState) -> Result<VaporSuperworkspace, String> {
    let source_state =
        vapor_core::source::source_state_at_vapor_root(&state.installation().vapor_root())
            .map_err(|error| error.to_string())?;
    let root = source_state.superworkspace.ok_or_else(|| {
        format!(
            "no Vapor Superworkspace is registered in {}\nhint: complete Vapor Developer setup or register a Superworkspace first",
            source_state.state_path.display()
        )
    })?;
    VaporSuperworkspace::discover_from(&root).map_err(|error| error.to_string())
}

fn list_tasks(state: &ShellState) -> Result<(), String> {
    let path = task_state_path(state)?;
    let tasks = load_task_state(&path)?;
    println!("Vapor Branch Tasks");
    println!("  saved tasks: {}", tasks.tasks.len());
    if tasks.tasks.is_empty() {
        println!(
            "hint: start one with `branch task start ID --repository NAME` after checking `branch status`"
        );
        return Ok(());
    }

    for task in tasks.tasks {
        println!();
        println!(
            "{} — {}",
            task.id,
            task.title.as_deref().unwrap_or("(untitled)")
        );
        println!("  retention: {}", lifetime_label(task.lifetime));
        for repository in task.repositories {
            println!("  {}: {}", repository.name, repository.branch);
        }
    }
    Ok(())
}

fn start_task(
    id: String,
    requested_repositories: Vec<String>,
    title: Option<String>,
    requested_branch: Option<String>,
    lifetime: BranchTaskLifetime,
    state: &ShellState,
) -> Result<(), String> {
    validate_task_id(&id)?;
    let branch = requested_branch.unwrap_or_else(|| id.clone());
    let superworkspace = registered_superworkspace(state)?;
    let repository_names = superworkspace
        .repositories
        .iter()
        .map(|repository| repository.name.clone())
        .collect::<Vec<_>>();
    let selected_names = select_repositories(&repository_names, &requested_repositories)?;

    let state_path = task_state_path(state)?;
    let mut task_state = load_task_state(&state_path)?;
    if task_state.tasks.iter().any(|task| task.id == id) {
        return Err(format!(
            "branch task '{id}' already exists under the selected Vapor root"
        ));
    }

    let git = git_provider::resolve()?;
    validate_branch_name(&git, &branch)?;
    let mut plans = Vec::with_capacity(selected_names.len());
    for name in &selected_names {
        let repository = superworkspace
            .repositories
            .iter()
            .find(|repository| &repository.name == name)
            .expect("selected repository came from the workspace inventory");
        plans.push(preflight_repository(&git, name, &repository.root, &branch)?);
    }

    println!("Vapor Branch Task Start");
    println!("  task: {id}");
    println!("  branch: {branch}");
    println!("  retention: {}", lifetime_label(lifetime));
    println!("  repositories: {}", plans.len());
    for plan in &plans {
        println!(
            "    {} from {}",
            plan.name,
            plan.base_branch.as_deref().unwrap_or("detached HEAD")
        );
    }

    let mut created = Vec::new();
    for plan in &plans {
        if let Err(error) = create_branch(&git, &plan.root, &branch) {
            let rollback_errors = rollback_created_branches(&git, &created, &branch);
            let rollback_note = if rollback_errors.is_empty() {
                "Earlier branch creations were rolled back.".to_owned()
            } else {
                format!("Rollback needs attention: {}", rollback_errors.join("; "))
            };
            return Err(format!(
                "could not create task branch in {}: {error}. {rollback_note}",
                plan.name
            ));
        }
        created.push(plan);
    }

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    task_state.tasks.push(BranchTaskRecord {
        id: id.clone(),
        title: title.filter(|value| !value.trim().is_empty()),
        lifetime,
        started_at_unix_seconds: timestamp,
        repositories: plans
            .iter()
            .map(|plan| BranchTaskRepository {
                name: plan.name.clone(),
                branch: branch.clone(),
                base_branch: plan.base_branch.clone(),
                base_commit: plan.base_commit.clone(),
            })
            .collect(),
    });
    if let Err(error) = save_task_state(&state_path, &task_state) {
        let rollback_errors = rollback_created_branches(&git, &created, &branch);
        let rollback_note = if rollback_errors.is_empty() {
            "Created branches were rolled back.".to_owned()
        } else {
            format!("Rollback needs attention: {}", rollback_errors.join("; "))
        };
        return Err(format!(
            "could not save the Vapor task record: {error}. {rollback_note}"
        ));
    }

    println!();
    println!("Task started and recorded in {}", state_path.display());
    println!("hint: run `branch status` to see the new branches and their clean/dirty state");
    Ok(())
}

fn preflight_repository(
    git: &GitProvider,
    name: &str,
    root: &Path,
    branch: &str,
) -> Result<RepositoryBranchPlan, String> {
    let status = inspect_repository(
        git,
        &SuperworkspaceRepository {
            name: name.to_owned(),
            root: root.to_path_buf(),
            kind: vapor_core::superworkspace::SuperworkspaceRepositoryKind::ContainerRepo,
        },
    )?;
    if status.dirty {
        return Err(format!(
            "repository {name} has uncommitted changes; commit or stash them before starting a multi-repository task"
        ));
    }
    let base_commit = status
        .commit
        .ok_or_else(|| format!("repository {name} has no commit to branch from"))?;
    let reference = format!("refs/heads/{branch}");
    let output = git_for_repository(git, root, ["show-ref", "--verify", "--quiet", &reference])?;
    if output.status.success() {
        return Err(format!(
            "branch '{branch}' already exists in repository {name}"
        ));
    }
    if output.status.code() != Some(1) {
        return Err(command_failure(
            "could not check existing branch refs",
            &output,
        ));
    }
    Ok(RepositoryBranchPlan {
        name: name.to_owned(),
        root: root.to_path_buf(),
        base_branch: status.branch,
        base_commit,
    })
}

fn validate_branch_name(git: &GitProvider, branch: &str) -> Result<(), String> {
    if branch.trim().is_empty() {
        return Err("branch name cannot be empty".to_owned());
    }
    let output = git
        .run_for_identity([
            OsString::from("check-ref-format"),
            OsString::from("--branch"),
            OsString::from(branch),
        ])
        .map_err(|error| format!("could not validate branch name: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!("'{branch}' is not a valid Git branch name"))
    }
}

fn create_branch(git: &GitProvider, root: &Path, branch: &str) -> Result<(), String> {
    let output = git_for_repository(git, root, ["switch", "--create", branch])?;
    if output.status.success() {
        Ok(())
    } else {
        Err(command_failure(
            "Git could not switch to the new branch",
            &output,
        ))
    }
}

fn rollback_created_branches(
    git: &GitProvider,
    plans: &[&RepositoryBranchPlan],
    branch: &str,
) -> Vec<String> {
    plans
        .iter()
        .rev()
        .filter_map(|plan| {
            rollback_branch(git, plan, branch)
                .err()
                .map(|error| format!("{}: {error}", plan.name))
        })
        .collect()
}

fn rollback_branch(
    git: &GitProvider,
    plan: &RepositoryBranchPlan,
    branch: &str,
) -> Result<(), String> {
    let current = inspect_repository(
        git,
        &SuperworkspaceRepository {
            name: plan.name.clone(),
            root: plan.root.clone(),
            kind: vapor_core::superworkspace::SuperworkspaceRepositoryKind::ContainerRepo,
        },
    )?;
    if current.dirty
        || current.branch.as_deref() != Some(branch)
        || current.commit.as_deref() != Some(&plan.base_commit)
    {
        return Err(
            "branch changed after creation; left it in place for manual inspection".to_owned(),
        );
    }
    let switch = if let Some(base_branch) = &plan.base_branch {
        git_for_repository(git, &plan.root, ["switch", base_branch.as_str()])?
    } else {
        git_for_repository(
            git,
            &plan.root,
            ["switch", "--detach", plan.base_commit.as_str()],
        )?
    };
    if !switch.status.success() {
        return Err(command_failure(
            "could not restore the original checkout",
            &switch,
        ));
    }
    let delete = git_for_repository(git, &plan.root, ["branch", "--delete", "--force", branch])?;
    if !delete.status.success() {
        return Err(command_failure(
            "could not remove the newly created branch",
            &delete,
        ));
    }
    Ok(())
}

fn git_for_repository<const N: usize>(
    git: &GitProvider,
    root: &Path,
    arguments: [&str; N],
) -> Result<std::process::Output, String> {
    git_for_repository_args(git, root, arguments.into_iter().map(OsString::from))
}

fn git_for_repository_args<I, S>(
    git: &GitProvider,
    root: &Path,
    arguments: I,
) -> Result<std::process::Output, String>
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    let mut command = vec![OsString::from("-C"), root.as_os_str().to_os_string()];
    command.extend(arguments.into_iter().map(Into::into));
    git.run_for_identity(command)
        .map_err(|error| format!("failed to run Git in {}: {error}", root.display()))
}

fn command_failure(context: &str, output: &std::process::Output) -> String {
    let detail = String::from_utf8_lossy(&output.stderr)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if detail.is_empty() {
        format!("{context} (Git exited with {})", output.status)
    } else {
        format!("{context}: {detail}")
    }
}

fn task_state_path(state: &ShellState) -> Result<PathBuf, String> {
    Ok(state.installation().state_dir().join(BRANCH_TASKS_FILE))
}

fn ensure_state_directory(path: &Path) -> Result<(), String> {
    let root = path
        .parent()
        .ok_or_else(|| "Vapor state file has no parent directory".to_owned())?;
    match fs::symlink_metadata(&root) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            return Err(format!(
                "Vapor state path must be a real directory: {}",
                root.display()
            ));
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::create_dir_all(&root)
                .map_err(|error| format!("could not create Vapor state directory: {error}"))?;
            let metadata = fs::symlink_metadata(&root)
                .map_err(|error| format!("could not inspect Vapor state directory: {error}"))?;
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(format!(
                    "Vapor state path must be a real directory: {}",
                    root.display()
                ));
            }
        }
        Err(error) => {
            return Err(format!(
                "could not inspect Vapor state directory {}: {error}",
                root.display()
            ));
        }
    }
    Ok(())
}

fn load_task_state(path: &Path) -> Result<BranchTaskState, String> {
    if !path.is_file() {
        return Ok(BranchTaskState::new(Vec::new()));
    }
    let source = fs::read_to_string(path).map_err(|error| {
        format!(
            "could not read branch task state {}: {error}",
            path.display()
        )
    })?;
    let state: BranchTaskState = toml::from_str(&source)
        .map_err(|error| format!("invalid branch task state {}: {error}", path.display()))?;
    if state.schema != 1 {
        return Err(format!(
            "unsupported branch task state schema {} in {}",
            state.schema,
            path.display()
        ));
    }
    Ok(state)
}

fn save_task_state(path: &Path, state: &BranchTaskState) -> Result<(), String> {
    ensure_state_directory(path)?;
    let encoded = toml::to_string_pretty(state)
        .map_err(|error| format!("could not encode branch task state: {error}"))?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temporary = path.with_file_name(format!(
        ".{BRANCH_TASKS_FILE}.{}.{}.tmp",
        std::process::id(),
        nonce
    ));
    let backup = path.with_file_name(format!(
        ".{BRANCH_TASKS_FILE}.{}.{}.bak",
        std::process::id(),
        nonce
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| {
            format!(
                "could not stage branch task state {}: {error}",
                temporary.display()
            )
        })?;
    if let Err(error) = file
        .write_all(encoded.as_bytes())
        .and_then(|_| file.sync_all())
    {
        drop(file);
        let _ = fs::remove_file(&temporary);
        return Err(format!("could not write branch task state: {error}"));
    }

    let had_previous = path.exists();
    if had_previous {
        fs::rename(path, &backup)
            .map_err(|error| format!("could not preserve previous branch task state: {error}"))?;
    }
    if let Err(error) = fs::rename(&temporary, path) {
        let restore = if had_previous {
            fs::rename(&backup, path)
        } else {
            Ok(())
        };
        let _ = fs::remove_file(&temporary);
        return Err(match restore {
            Ok(()) => format!("could not install branch task state: {error}"),
            Err(restore_error) => format!(
                "could not install branch task state: {error}; restoring the previous state also failed: {restore_error}"
            ),
        });
    }
    if had_previous {
        if let Err(error) = fs::remove_file(&backup) {
            eprintln!(
                "warning: saved branch task state, but could not remove backup {}: {error}",
                backup.display()
            );
        }
    }
    Ok(())
}

fn validate_task_id(id: &str) -> Result<(), String> {
    if id.is_empty()
        || id.len() > 64
        || id == "."
        || id == ".."
        || id.starts_with('-')
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err("task ID must be 1–64 ASCII letters, numbers, hyphens, underscores, or dots; it cannot start with a hyphen or be `.`/`..`".to_owned());
    }
    Ok(())
}

fn select_repositories(known: &[String], requested: &[String]) -> Result<Vec<String>, String> {
    if requested.is_empty() {
        return Err("select at least one repository with `--repository NAME`".to_owned());
    }
    let known = known.iter().collect::<HashSet<_>>();
    let mut selected = HashSet::new();
    for name in requested {
        if !selected.insert(name) {
            return Err(format!("repository '{name}' was selected more than once"));
        }
        if !known.contains(name) {
            return Err(format!(
                "'{name}' is not a repository in the registered Vapor Superworkspace"
            ));
        }
    }
    Ok(requested.to_vec())
}

fn lifetime_label(lifetime: BranchTaskLifetime) -> &'static str {
    match lifetime {
        BranchTaskLifetime::Persistent => "persistent",
        BranchTaskLifetime::Temporary => "temporary",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BranchStatus, branch_history, branch_tip, build_pull_plan, build_push_plan,
        commit_selected_paths, confirm_pull_plan, confirm_push_plan, diff_selected_changes,
        inspect_repository_changes, parse_branch_changes, parse_branch_status,
        preflight_repository, pull_plan_token, push_plan_token, rollback_branch, short_commit,
        stage_selected_paths, unstage_selected_paths, validate_selected_paths,
    };
    use std::{
        fs,
        path::{Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

    fn fixture_path() -> PathBuf {
        std::env::temp_dir().join(format!(
            "vapor-branch-task-{}-{}",
            std::process::id(),
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
        ))
    }

    fn initialized_git_repo() -> (PathBuf, vapor_core::git_provider::GitProvider) {
        let root = fixture_path();
        fs::create_dir_all(&root).expect("create repository fixture");
        let git = vapor_core::git_provider::resolve().expect("resolve managed system Git");
        let init = super::git_for_repository(&git, &root, ["init", "--initial-branch=main"])
            .expect("run git init");
        assert!(
            init.status.success(),
            "{}",
            String::from_utf8_lossy(&init.stderr)
        );
        for (key, value) in [
            ("user.name", "Vapor Test"),
            ("user.email", "vapor-test@example.invalid"),
        ] {
            let config = super::git_for_repository(&git, &root, ["config", key, value])
                .expect("configure test repository identity");
            assert!(config.status.success());
        }
        fs::write(root.join("README.md"), "fixture\n").expect("write initial commit file");
        let add = super::git_for_repository(&git, &root, ["add", "README.md"])
            .expect("add initial commit file");
        assert!(add.status.success());
        let commit = super::git_for_repository(&git, &root, ["commit", "-m", "initial"])
            .expect("create initial commit");
        assert!(
            commit.status.success(),
            "{}",
            String::from_utf8_lossy(&commit.stderr)
        );
        (root, git)
    }

    fn repo_with_bare_remote() -> (PathBuf, PathBuf, vapor_core::git_provider::GitProvider) {
        let (root, git) = initialized_git_repo();
        let remote = root.with_extension("remote.git");
        fs::create_dir_all(&remote).expect("create remote fixture directory");
        let bare = super::git_for_repository(&git, &remote, ["init", "--bare"])
            .expect("initialize bare remote");
        assert!(bare.status.success());
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "remote",
                    "add",
                    "origin",
                    remote.to_str().expect("UTF-8 fixture path")
                ]
            )
            .expect("add bare remote")
            .status
            .success()
        );
        assert!(
            super::git_for_repository(
                &git,
                &root,
                ["push", "origin", "refs/heads/main:refs/heads/main"]
            )
            .expect("publish initial branch")
            .status
            .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["switch", "--create", "feature/push-test"])
                .expect("create feature branch")
                .status
                .success()
        );
        commit_file(
            &git,
            &root,
            "feature.txt",
            "feature change\n",
            "feature change",
        );
        (root, remote, git)
    }

    fn current_branch(git: &vapor_core::git_provider::GitProvider, root: &Path) -> String {
        let output =
            super::git_for_repository(git, root, ["symbolic-ref", "--quiet", "--short", "HEAD"])
                .expect("read current fixture branch");
        assert!(output.status.success());
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    fn switch_branch(git: &vapor_core::git_provider::GitProvider, root: &Path, branch: &str) {
        let output = super::git_for_repository(git, root, ["switch", branch])
            .expect("switch fixture branch");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn tracking_tip(
        git: &vapor_core::git_provider::GitProvider,
        root: &Path,
        remote: &str,
        branch: &str,
    ) -> Option<String> {
        let reference = format!("refs/remotes/{remote}/{branch}");
        let output =
            super::git_for_repository(git, root, ["rev-parse", "--verify", reference.as_str()])
                .expect("read remote-tracking ref");
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    fn advance_remote_main(git: &vapor_core::git_provider::GitProvider, root: &Path) {
        let previous_branch = current_branch(git, root);
        let remote_tip =
            super::git_for_repository(git, root, ["ls-remote", "origin", "refs/heads/main"])
                .expect("read bare remote main");
        assert!(remote_tip.status.success());
        let base = String::from_utf8_lossy(&remote_tip.stdout)
            .split_ascii_whitespace()
            .next()
            .expect("remote main commit")
            .to_owned();
        let switch = super::git_for_repository(
            git,
            root,
            ["switch", "--create", "remote-update", base.as_str()],
        );
        let switch = match switch {
            Ok(result) if result.status.success() => result,
            _ => {
                let reuse = super::git_for_repository(git, root, ["switch", "remote-update"])
                    .expect("switch to existing remote update branch");
                assert!(
                    reuse.status.success(),
                    "{}",
                    String::from_utf8_lossy(&reuse.stderr)
                );
                let reset =
                    super::git_for_repository(git, root, ["reset", "--hard", base.as_str()])
                        .expect("reset remote update branch to current remote base");
                assert!(
                    reset.status.success(),
                    "{}",
                    String::from_utf8_lossy(&reset.stderr)
                );
                reuse
            }
        };
        assert!(
            switch.status.success(),
            "{}",
            String::from_utf8_lossy(&switch.stderr)
        );
        let contents = fs::read_to_string(root.join("remote.txt")).unwrap_or_default();
        commit_file(
            git,
            root,
            "remote.txt",
            &format!("{contents}remote update\n"),
            "remote update",
        );
        let push = super::git_for_repository(git, root, ["push", "origin", "HEAD:refs/heads/main"])
            .expect("advance bare remote main");
        assert!(
            push.status.success(),
            "{}",
            String::from_utf8_lossy(&push.stderr)
        );
        switch_branch(git, root, &previous_branch);
    }

    fn task_repository(branch: &str) -> super::BranchTaskRepository {
        super::BranchTaskRepository {
            name: "fixture".into(),
            branch: branch.into(),
            base_branch: Some("main".into()),
            base_commit: String::new(),
        }
    }

    fn commit_file(
        git: &vapor_core::git_provider::GitProvider,
        root: &std::path::Path,
        path: &str,
        contents: &str,
        message: &str,
    ) {
        fs::write(root.join(path), contents).expect("write commit fixture");
        assert!(
            super::git_for_repository(git, root, ["add", path])
                .expect("stage commit fixture")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(git, root, ["commit", "-m", message])
                .expect("commit fixture")
                .status
                .success()
        );
    }

    #[test]
    fn stage_selected_paths_leaves_other_working_tree_paths_unstaged() {
        let (root, git) = initialized_git_repo();
        fs::write(root.join("README.md"), "selected update\n").expect("edit selected path");
        fs::write(root.join("extra.txt"), "unselected file\n").expect("add unselected file");

        stage_selected_paths(&git, &root, &["README.md".to_owned()]).expect("stage selected path");

        let staged = super::git_for_repository(&git, &root, ["diff", "--cached", "--name-only"])
            .expect("inspect staged paths");
        assert_eq!(String::from_utf8_lossy(&staged.stdout).trim(), "README.md");
        let untracked = super::git_for_repository(&git, &root, ["status", "--porcelain"])
            .expect("inspect unselected path");
        assert!(String::from_utf8_lossy(&untracked.stdout).contains("?? extra.txt"));
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn branch_diff_separates_staged_and_unstaged_patches_without_mutation() {
        let (root, git) = initialized_git_repo();
        fs::write(root.join("README.md"), "staged content\n").expect("write staged change");
        stage_selected_paths(&git, &root, &["README.md".to_owned()]).expect("stage first edit");
        fs::write(root.join("README.md"), "unstaged content\n").expect("write unstaged follow-up");

        let staged = diff_selected_changes(&git, &root, true, &[]).expect("read staged patch");
        let unstaged = diff_selected_changes(&git, &root, false, &[]).expect("read unstaged patch");
        assert!(staged.contains("+staged content"));
        assert!(!staged.contains("+unstaged content"));
        assert!(unstaged.contains("+unstaged content"));
        assert!(!unstaged.contains("+staged content"));

        let before = super::git_for_repository(&git, &root, ["status", "--porcelain"])
            .expect("inspect status before path filter");
        let wildcard = diff_selected_changes(&git, &root, false, &["*.md".to_owned()])
            .expect("treat selected path literally");
        let after = super::git_for_repository(&git, &root, ["status", "--porcelain"])
            .expect("inspect status after diff");
        assert!(
            wildcard.is_empty(),
            "wildcards must not expand as pathspecs"
        );
        assert_eq!(
            before.stdout, after.stdout,
            "diff must not mutate Git state"
        );

        assert!(diff_selected_changes(&git, &root, false, &["../README.md".to_owned()]).is_err());
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn branch_diff_escapes_terminal_controls_from_repository_content() {
        let (root, git) = initialized_git_repo();
        fs::write(root.join("README.md"), "visible\u{1b}[31mred\u{1b}[0m\n")
            .expect("write content with terminal controls");

        let patch = super::diff_selected_changes(&git, &root, false, &[])
            .expect("read patch with escaped controls");

        assert!(patch.contains("visible\\x1b[31mred\\x1b[0m"));
        assert!(!patch.contains('\u{1b}'));
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn branch_history_is_bounded_and_only_reads_existing_local_branches() {
        let (root, git) = initialized_git_repo();
        commit_file(&git, &root, "one.txt", "one\n", "first feature commit");
        commit_file(&git, &root, "two.txt", "two\n", "second feature commit");
        commit_file(&git, &root, "three.txt", "three\n", "ansi \u{1b}[31mcommit");

        let latest = branch_history(&git, &root, Some("main"), 1)
            .expect("read one commit from selected local branch");
        assert!(latest.contains("ansi \\x1b[31mcommit"));
        assert!(!latest.contains('\u{1b}'));
        assert!(!latest.contains("second feature commit"));
        let full = branch_history(&git, &root, None, 20).expect("read current local history");
        assert!(full.contains("ansi \\x1b[31mcommit"));
        assert!(full.contains("second feature commit"));
        assert!(full.contains("first feature commit"));
        assert!(branch_history(&git, &root, Some("missing"), 20).is_err());
        assert!(branch_history(&git, &root, Some("main"), 0).is_err());
        assert!(branch_history(&git, &root, Some("main"), 101).is_err());

        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn unstage_selected_paths_preserves_the_working_tree_file() {
        let (root, git) = initialized_git_repo();
        fs::write(root.join("README.md"), "keep this working-tree edit\n")
            .expect("edit selected path");
        stage_selected_paths(&git, &root, &["README.md".to_owned()]).expect("stage selected path");

        unstage_selected_paths(&git, &root, &["README.md".to_owned()])
            .expect("unstage selected path");

        let staged = super::git_for_repository(&git, &root, ["diff", "--cached", "--quiet"])
            .expect("inspect index");
        assert!(staged.status.success());
        assert_eq!(
            fs::read_to_string(root.join("README.md")).expect("read preserved working tree"),
            "keep this working-tree edit\n"
        );
        let status = super::git_for_repository(&git, &root, ["status", "--porcelain"])
            .expect("inspect unstaged state");
        assert!(String::from_utf8_lossy(&status.stdout).contains(" M README.md"));
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn unstage_new_file_removes_only_its_index_entry() {
        let (root, git) = initialized_git_repo();
        fs::write(root.join("new.txt"), "new file remains\n").expect("create new file");
        stage_selected_paths(&git, &root, &["new.txt".to_owned()]).expect("stage new file");

        unstage_selected_paths(&git, &root, &["new.txt".to_owned()]).expect("unstage new file");

        assert_eq!(
            fs::read_to_string(root.join("new.txt")).expect("read preserved new file"),
            "new file remains\n"
        );
        let status = super::git_for_repository(&git, &root, ["status", "--porcelain"])
            .expect("inspect untracked file");
        assert!(String::from_utf8_lossy(&status.stdout).contains("?? new.txt"));
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn path_scoped_commit_preserves_unrelated_staged_changes() {
        let (root, git) = initialized_git_repo();
        fs::write(root.join("selected.txt"), "selected update\n").expect("create selected path");
        stage_selected_paths(&git, &root, &["selected.txt".to_owned()])
            .expect("stage selected path");
        fs::write(root.join("extra.txt"), "unrelated staged change\n")
            .expect("write unrelated staged file");
        assert!(
            super::git_for_repository(&git, &root, ["add", "extra.txt"])
                .expect("stage unrelated file")
                .status
                .success()
        );

        commit_selected_paths(&git, &root, "selected update", &["selected.txt".to_owned()])
            .expect("commit selected path only");

        let committed =
            super::git_for_repository(&git, &root, ["show", "--format=", "--name-only", "HEAD"])
                .expect("inspect new commit paths");
        assert_eq!(
            String::from_utf8_lossy(&committed.stdout).trim(),
            "selected.txt"
        );
        let staged = super::git_for_repository(&git, &root, ["diff", "--cached", "--name-only"])
            .expect("inspect remaining staged paths");
        assert_eq!(String::from_utf8_lossy(&staged.stdout).trim(), "extra.txt");
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn path_scoped_commit_accepts_staged_gitlink_with_dirty_child_files() {
        let (root, git) = initialized_git_repo();
        let child = root.join("nested-repo");
        fs::create_dir_all(&child).expect("create nested repository");
        assert!(
            super::git_for_repository(&git, &child, ["init", "--initial-branch=main"])
                .expect("initialize nested repository")
                .status
                .success()
        );
        for (key, value) in [
            ("user.name", "Vapor Test"),
            ("user.email", "vapor-test@example.invalid"),
        ] {
            assert!(
                super::git_for_repository(&git, &child, ["config", key, value])
                    .expect("configure nested repository identity")
                    .status
                    .success()
            );
        }
        fs::write(child.join("README.md"), "nested initial\n")
            .expect("write nested repository file");
        assert!(
            super::git_for_repository(&git, &child, ["add", "README.md"])
                .expect("stage nested repository file")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &child, ["commit", "-m", "nested initial"])
                .expect("commit nested repository file")
                .status
                .success()
        );
        let child_head = super::git_for_repository(&git, &child, ["rev-parse", "HEAD"])
            .expect("read nested repository head");
        assert!(child_head.status.success());
        let child_head = String::from_utf8_lossy(&child_head.stdout)
            .trim()
            .to_owned();
        let cache_info = format!("160000,{child_head},nested-repo");
        assert!(
            super::git_for_repository(
                &git,
                &root,
                ["update-index", "--add", "--cacheinfo", &cache_info]
            )
            .expect("stage nested repository gitlink")
            .status
            .success()
        );

        fs::write(child.join("README.md"), "preserve this uncommitted edit\n")
            .expect("make nested repository dirty");

        commit_selected_paths(
            &git,
            &root,
            "update nested repository pointer",
            &["nested-repo".to_owned()],
        )
        .expect("commit the staged gitlink without consuming child edits");

        let committed_gitlink =
            super::git_for_repository(&git, &root, ["ls-tree", "HEAD", "nested-repo"])
                .expect("inspect committed gitlink");
        assert!(committed_gitlink.status.success());
        assert!(
            String::from_utf8_lossy(&committed_gitlink.stdout)
                .contains(&format!("160000 commit {child_head}\tnested-repo"))
        );
        assert_eq!(
            fs::read_to_string(child.join("README.md")).expect("read preserved child edit"),
            "preserve this uncommitted edit\n"
        );
        let child_status = super::git_for_repository(&git, &child, ["status", "--porcelain"])
            .expect("inspect preserved nested edits");
        assert!(String::from_utf8_lossy(&child_status.stdout).contains(" M README.md"));
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn path_scoped_commit_refuses_selected_paths_with_unstaged_edits() {
        let (root, git) = initialized_git_repo();
        fs::write(root.join("README.md"), "staged contents\n").expect("edit selected path");
        stage_selected_paths(&git, &root, &["README.md".to_owned()]).expect("stage selected path");
        fs::write(root.join("README.md"), "newer unstaged contents\n").expect("add unstaged edit");
        let before = super::git_for_repository(&git, &root, ["rev-parse", "HEAD"])
            .expect("capture original commit");

        let error = commit_selected_paths(
            &git,
            &root,
            "must not commit unstaged content",
            &["README.md".to_owned()],
        )
        .expect_err("new unstaged edits require staging first");

        assert!(error.contains("unstaged changes"));
        let after = super::git_for_repository(&git, &root, ["rev-parse", "HEAD"])
            .expect("inspect unchanged commit");
        assert_eq!(before.stdout, after.stdout);
        assert_eq!(
            fs::read_to_string(root.join("README.md")).expect("read preserved edit"),
            "newer unstaged contents\n"
        );
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn path_scoped_commit_refuses_selected_untracked_file() {
        let (root, git) = initialized_git_repo();
        fs::write(root.join("README.md"), "staged contents\n").expect("edit staged path");
        stage_selected_paths(&git, &root, &["README.md".to_owned()]).expect("stage selected path");
        fs::write(root.join("new.txt"), "must remain untracked\n").expect("create untracked path");
        let before = super::git_for_repository(&git, &root, ["rev-parse", "HEAD"])
            .expect("capture original commit");

        let error = commit_selected_paths(
            &git,
            &root,
            "must not include untracked selection",
            &["README.md".to_owned(), "new.txt".to_owned()],
        )
        .expect_err("untracked selected files must be staged first");

        assert!(error.contains("untracked"), "unexpected refusal: {error}");
        let after = super::git_for_repository(&git, &root, ["rev-parse", "HEAD"])
            .expect("inspect unchanged commit");
        assert_eq!(before.stdout, after.stdout);
        assert!(root.join("new.txt").exists());
        let status = super::git_for_repository(&git, &root, ["status", "--porcelain"])
            .expect("inspect preserved untracked file");
        assert!(String::from_utf8_lossy(&status.stdout).contains("?? new.txt"));
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn path_scoped_commit_refuses_a_selected_path_without_staged_changes() {
        let (root, git) = initialized_git_repo();
        commit_file(
            &git,
            &root,
            "already-tracked.txt",
            "baseline\n",
            "add tracked file",
        );
        fs::write(root.join("README.md"), "staged contents\n").expect("edit staged path");
        stage_selected_paths(&git, &root, &["README.md".to_owned()]).expect("stage selected path");

        let error = commit_selected_paths(
            &git,
            &root,
            "must not silently drop selected path",
            &["README.md".to_owned(), "already-tracked.txt".to_owned()],
        )
        .expect_err("every selected path must have staged changes");

        assert!(
            error.contains("already-tracked.txt"),
            "unexpected refusal: {error}"
        );
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn path_scoped_commit_refuses_untracked_files_beneath_selected_directory() {
        let (root, git) = initialized_git_repo();
        fs::create_dir(root.join("nested")).expect("create selected directory");
        fs::write(root.join("nested/staged.txt"), "staged\n").expect("create staged file");
        stage_selected_paths(&git, &root, &["nested".to_owned()]).expect("stage directory");
        fs::write(root.join("nested/untracked.txt"), "untracked\n")
            .expect("create nested untracked file");

        let error = commit_selected_paths(
            &git,
            &root,
            "must not absorb nested untracked file",
            &["nested".to_owned()],
        )
        .expect_err("untracked descendants require explicit staging");

        assert!(error.contains("untracked"), "unexpected refusal: {error}");
        assert_eq!(
            fs::read_to_string(root.join("nested/untracked.txt"))
                .expect("read nested untracked file"),
            "untracked\n"
        );
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn selected_paths_reject_absolute_parent_and_duplicate_entries() {
        assert!(validate_selected_paths(&[]).is_err());
        assert!(validate_selected_paths(&["../outside".to_owned()]).is_err());
        assert!(validate_selected_paths(&["/outside".to_owned()]).is_err());
        assert!(validate_selected_paths(&["same.txt".into(), "same.txt".into()]).is_err());
    }

    #[test]
    fn push_preview_and_confirmation_update_only_the_selected_remote_branch() {
        let (root, remote, git) = repo_with_bare_remote();
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "tag",
                    "--annotate",
                    "release-candidate",
                    "--message",
                    "fixture tag"
                ]
            )
            .expect("create reachable tag")
            .status
            .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["config", "push.followTags", "true"])
                .expect("enable user follow-tags preference")
                .status
                .success()
        );
        let plan = build_push_plan(
            &git,
            "fixture".to_owned(),
            root.clone(),
            "origin",
            "review/feature",
        )
        .expect("build push plan");
        assert_eq!(plan.source_branch, "feature/push-test");
        assert_eq!(plan.destination_ref, "refs/heads/review/feature");
        assert!(plan.remote_commit.is_none());
        assert_eq!(plan.commits_to_send.len(), 2);
        let token = push_plan_token(&plan);

        assert!(confirm_push_plan(&git, &plan, &token).expect("confirm push"));

        let refs = super::git_for_repository(
            &git,
            &root,
            [
                "--git-dir",
                remote.to_str().expect("UTF-8 fixture path"),
                "rev-parse",
                "refs/heads/review/feature",
            ],
        )
        .expect("inspect selected remote branch");
        assert!(refs.status.success());
        assert_eq!(
            String::from_utf8_lossy(&refs.stdout).trim(),
            plan.source_commit
        );
        let other_ref = super::git_for_repository(
            &git,
            &root,
            [
                "--git-dir",
                remote.to_str().expect("UTF-8 fixture path"),
                "show-ref",
                "--verify",
                "refs/heads/feature/push-test",
            ],
        )
        .expect("inspect unselected remote branch");
        assert!(!other_ref.status.success());
        let tag_ref = super::git_for_repository(
            &git,
            &root,
            [
                "--git-dir",
                remote.to_str().expect("UTF-8 fixture path"),
                "show-ref",
                "--verify",
                "refs/tags/release-candidate",
            ],
        )
        .expect("inspect unselected remote tag");
        assert!(!tag_ref.status.success());
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[cfg(unix)]
    #[test]
    fn push_preview_does_not_run_pre_push_hook_but_confirmation_runs_it_once() {
        use std::os::unix::fs::PermissionsExt;

        let (root, remote, git) = repo_with_bare_remote();
        let marker = root.join("hook-runs.txt");
        let hook = root.join(".git/hooks/pre-push");
        fs::write(
            &hook,
            format!("#!/bin/sh\nprintf 'run\\n' >> '{}'\n", marker.display()),
        )
        .expect("write pre-push hook");
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755))
            .expect("make pre-push hook executable");

        let plan = build_push_plan(
            &git,
            "fixture".to_owned(),
            root.clone(),
            "origin",
            "review/feature",
        )
        .expect("preview push without running hook");
        assert!(!marker.exists(), "preview must not execute the hook");

        assert!(
            confirm_push_plan(&git, &plan, &push_plan_token(&plan))
                .expect("confirm push and run hook")
        );
        assert_eq!(
            fs::read_to_string(&marker).expect("read hook marker"),
            "run\n"
        );
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn push_confirmation_refuses_a_stale_plan_token() {
        let (root, remote, git) = repo_with_bare_remote();
        let old_plan = build_push_plan(
            &git,
            "fixture".to_owned(),
            root.clone(),
            "origin",
            "review/feature",
        )
        .expect("build original push plan");
        let token = push_plan_token(&old_plan);
        commit_file(&git, &root, "later.txt", "later change\n", "later change");
        let changed_plan = build_push_plan(
            &git,
            "fixture".to_owned(),
            root.clone(),
            "origin",
            "review/feature",
        )
        .expect("build updated push plan");

        let error = confirm_push_plan(&git, &changed_plan, &token)
            .expect_err("stale token must be rejected");
        assert!(error.contains("preview changed"));
        let remote_ref = super::git_for_repository(
            &git,
            &root,
            [
                "--git-dir",
                remote.to_str().expect("UTF-8 fixture path"),
                "show-ref",
                "--verify",
                "refs/heads/review/feature",
            ],
        )
        .expect("inspect untouched remote");
        assert!(!remote_ref.status.success());
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn pull_fast_forwards_only_the_checked_out_branch_after_confirmation() {
        let (root, remote, git) = repo_with_bare_remote();
        switch_branch(&git, &root, "main");
        advance_remote_main(&git, &root);
        let plan = build_pull_plan(&git, "fixture".to_owned(), root.clone(), "origin", "main")
            .expect("build a fast-forward pull plan");
        assert!(plan.update_needed);
        assert_eq!(plan.commits_to_receive.len(), 1);
        assert!(confirm_pull_plan(&git, &plan, &pull_plan_token(&plan)).expect("confirm pull"));
        assert_eq!(
            branch_tip(&git, &root, "main").expect("read updated main"),
            plan.remote_commit
        );
        assert_eq!(current_branch(&git, &root), "main");
        assert!(
            !super::git_for_repository(
                &git,
                &root,
                [
                    "show-ref",
                    "--verify",
                    "--quiet",
                    "refs/remotes/origin/feature/push-test"
                ]
            )
            .expect("inspect unrelated tracking ref")
            .status
            .success(),
            "pull must fetch only the selected remote branch"
        );
        assert!(
            !root.join(".git/FETCH_HEAD").exists(),
            "pull must not update FETCH_HEAD"
        );
        let status = super::git_for_repository(&git, &root, ["status", "--porcelain"])
            .expect("inspect worktree after fast-forward");
        assert!(status.stdout.is_empty());
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn pull_confirmation_refuses_remote_movement_after_preview() {
        let (root, remote, git) = repo_with_bare_remote();
        switch_branch(&git, &root, "main");
        advance_remote_main(&git, &root);
        let old_plan = build_pull_plan(&git, "fixture".to_owned(), root.clone(), "origin", "main")
            .expect("build original pull plan");
        let token = pull_plan_token(&old_plan);
        advance_remote_main(&git, &root);
        let new_plan = build_pull_plan(&git, "fixture".to_owned(), root.clone(), "origin", "main")
            .expect("recompute moved pull plan");
        let error = confirm_pull_plan(&git, &new_plan, &token)
            .expect_err("remote movement must invalidate the plan");
        assert!(error.contains("preview changed"));
        assert_eq!(
            branch_tip(&git, &root, "main").expect("local main remains unchanged"),
            old_plan.local_commit
        );
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn pull_confirmation_refuses_checkout_movement_to_same_commit() {
        let (root, remote, git) = repo_with_bare_remote();
        switch_branch(&git, &root, "main");
        advance_remote_main(&git, &root);
        let plan = build_pull_plan(&git, "fixture".to_owned(), root.clone(), "origin", "main")
            .expect("build pull plan");
        assert!(plan.update_needed);
        let local_commit = plan.local_commit.clone();
        let create = super::git_for_repository(
            &git,
            &root,
            ["switch", "--create", "same-commit", local_commit.as_str()],
        )
        .expect("create another branch at the same commit");
        assert!(create.status.success());

        let error = confirm_pull_plan(&git, &plan, &pull_plan_token(&plan))
            .expect_err("checkout movement must not redirect the update");
        assert!(error.contains("checked-out branch changed"));
        assert_eq!(current_branch(&git, &root), "same-commit");
        assert_eq!(branch_tip(&git, &root, "main").unwrap(), local_commit);
        assert_eq!(
            branch_tip(&git, &root, "same-commit").unwrap(),
            local_commit
        );
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn pull_refuses_dirty_worktree_before_fetching_or_changing_refs() {
        let (root, remote, git) = repo_with_bare_remote();
        switch_branch(&git, &root, "main");
        advance_remote_main(&git, &root);
        let tracking_before = tracking_tip(&git, &root, "origin", "main");
        fs::write(root.join("untracked.txt"), "keep this\n").expect("create untracked change");
        let error = build_pull_plan(&git, "fixture".to_owned(), root.clone(), "origin", "main")
            .expect_err("dirty worktree must be refused");
        assert!(error.contains("clean index and working tree"));
        assert_eq!(
            tracking_tip(&git, &root, "origin", "main"),
            tracking_before,
            "dirty preflight must happen before changing the remote-tracking ref"
        );
        assert_eq!(
            fs::read_to_string(root.join("untracked.txt")).unwrap(),
            "keep this\n"
        );
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn pull_refuses_dirty_submodule_even_when_git_config_ignores_it() {
        let (root, remote, git) = repo_with_bare_remote();
        switch_branch(&git, &root, "main");
        let child = root.join("nested-repo");
        fs::create_dir_all(&child).expect("create nested repository directory");
        assert!(
            super::git_for_repository(&git, &child, ["init", "--initial-branch=main"])
                .expect("initialize nested repository")
                .status
                .success()
        );
        for (key, value) in [
            ("user.name", "Vapor Test"),
            ("user.email", "vapor-test@example.invalid"),
        ] {
            assert!(
                super::git_for_repository(&git, &child, ["config", key, value])
                    .expect("configure nested repository identity")
                    .status
                    .success()
            );
        }
        fs::write(child.join("README.md"), "nested initial\n")
            .expect("write nested repository file");
        assert!(
            super::git_for_repository(&git, &child, ["add", "README.md"])
                .expect("stage nested repository file")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &child, ["commit", "-m", "nested initial"])
                .expect("commit nested repository file")
                .status
                .success()
        );
        let child_head = super::git_for_repository(&git, &child, ["rev-parse", "HEAD"])
            .expect("read nested repository commit");
        let child_head = String::from_utf8_lossy(&child_head.stdout)
            .trim()
            .to_owned();
        fs::write(
            root.join(".gitmodules"),
            "[submodule \"nested-repo\"]\n\tpath = nested-repo\n\turl = ../nested-repo\n",
        )
        .expect("write submodule declaration");
        assert!(
            super::git_for_repository(&git, &root, ["add", ".gitmodules"])
                .expect("stage submodule declaration")
                .status
                .success()
        );
        let cache_info = format!("160000,{child_head},nested-repo");
        assert!(
            super::git_for_repository(
                &git,
                &root,
                ["update-index", "--add", "--cacheinfo", cache_info.as_str()]
            )
            .expect("stage nested repository gitlink")
            .status
            .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["commit", "-m", "add nested repo"])
                .expect("commit nested repo link")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(
                &git,
                &root,
                ["config", "submodule.nested-repo.ignore", "all"]
            )
            .expect("configure Git to ignore submodule changes")
            .status
            .success()
        );
        fs::write(child.join("README.md"), "preserve this dirty submodule\n")
            .expect("dirty initialized submodule");
        let tracking_before = tracking_tip(&git, &root, "origin", "main");

        let error = build_pull_plan(&git, "fixture".to_owned(), root.clone(), "origin", "main")
            .expect_err("dirty submodule must block pull");
        assert!(error.contains("clean index and working tree"));
        assert_eq!(tracking_tip(&git, &root, "origin", "main"), tracking_before);
        assert_eq!(
            fs::read_to_string(child.join("README.md")).unwrap(),
            "preserve this dirty submodule\n"
        );
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn pull_refuses_divergent_local_and_remote_history() {
        let (root, remote, git) = repo_with_bare_remote();
        switch_branch(&git, &root, "main");
        commit_file(&git, &root, "local.txt", "local\n", "local-only commit");
        advance_remote_main(&git, &root);
        let error = build_pull_plan(&git, "fixture".to_owned(), root.clone(), "origin", "main")
            .expect_err("divergent history must be refused");
        assert!(error.contains("diverged"));
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn pull_refuses_ambiguous_urls_and_custom_upload_pack_before_fetch() {
        let (root, remote, git) = repo_with_bare_remote();
        switch_branch(&git, &root, "main");
        let tracking_before = tracking_tip(&git, &root, "origin", "main");
        let add_url = super::git_for_repository(
            &git,
            &root,
            [
                "remote",
                "set-url",
                "--add",
                "origin",
                remote.to_str().unwrap(),
            ],
        )
        .expect("add second fetch URL");
        assert!(add_url.status.success());
        let error = build_pull_plan(&git, "fixture".to_owned(), root.clone(), "origin", "main")
            .expect_err("ambiguous remote URLs must be refused");
        assert!(error.contains("exactly one"));
        assert_eq!(
            tracking_tip(&git, &root, "origin", "main"),
            tracking_before,
            "ambiguous URLs must be refused before fetching"
        );
        fs::remove_dir_all(root).expect("remove ambiguous-URL repository fixture");
        fs::remove_dir_all(remote).expect("remove ambiguous-URL remote fixture");

        let (root, remote, git) = repo_with_bare_remote();
        switch_branch(&git, &root, "main");
        let tracking_before = tracking_tip(&git, &root, "origin", "main");
        let custom = super::git_for_repository(
            &git,
            &root,
            ["config", "remote.origin.uploadpack", "custom-upload-pack"],
        )
        .expect("configure custom upload-pack");
        assert!(custom.status.success());
        let error = build_pull_plan(&git, "fixture".to_owned(), root.clone(), "origin", "main")
            .expect_err("custom upload-pack must be refused");
        assert!(error.contains("custom upload-pack"));
        assert_eq!(
            tracking_tip(&git, &root, "origin", "main"),
            tracking_before,
            "custom transport must be refused before fetching"
        );
        fs::remove_dir_all(root).expect("remove custom-transport repository fixture");
        fs::remove_dir_all(remote).expect("remove custom-transport remote fixture");
    }

    #[test]
    fn push_preview_refuses_a_remote_ref_created_after_preview() {
        let (root, remote, git) = repo_with_bare_remote();
        let old_plan = build_push_plan(
            &git,
            "fixture".to_owned(),
            root.clone(),
            "origin",
            "review/feature",
        )
        .expect("build original push plan");
        let token = push_plan_token(&old_plan);
        let main = super::git_for_repository(&git, &root, ["rev-parse", "refs/heads/main"])
            .expect("resolve main commit");
        assert!(main.status.success());
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "--git-dir",
                    remote.to_str().expect("UTF-8 fixture path"),
                    "update-ref",
                    "refs/heads/review/feature",
                    String::from_utf8_lossy(&main.stdout).trim(),
                ]
            )
            .expect("create remote ref after preview")
            .status
            .success()
        );
        let new_plan = build_push_plan(
            &git,
            "fixture".to_owned(),
            root.clone(),
            "origin",
            "review/feature",
        )
        .expect("recompute push plan after remote creation");

        let error = confirm_push_plan(&git, &new_plan, &token)
            .expect_err("remote ref creation must invalidate the token");
        assert!(error.contains("preview changed"));
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn push_uses_the_previewed_commit_if_local_branch_moves_after_confirmation_check() {
        let (root, remote, git) = repo_with_bare_remote();
        let plan = build_push_plan(
            &git,
            "fixture".to_owned(),
            root.clone(),
            "origin",
            "review/feature",
        )
        .expect("build push plan");
        let token = push_plan_token(&plan);

        // Model the narrow race after Vapor recomputed the token but before
        // Git resolves the source for `push`: a branch-name refspec would send
        // this later commit even though the user reviewed the old commit.
        commit_file(&git, &root, "later.txt", "later change\n", "later change");
        assert!(confirm_push_plan(&git, &plan, &token).expect("confirm reviewed plan"));

        let remote_tip = super::git_for_repository(
            &git,
            &root,
            [
                "--git-dir",
                remote.to_str().expect("UTF-8 fixture path"),
                "rev-parse",
                "refs/heads/review/feature",
            ],
        )
        .expect("inspect selected remote tip");
        assert!(remote_tip.status.success());
        assert_eq!(
            String::from_utf8_lossy(&remote_tip.stdout).trim(),
            plan.source_commit
        );
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn push_confirmation_reports_noop_when_remote_already_has_the_commit() {
        let (root, remote, git) = repo_with_bare_remote();
        assert!(
            super::git_for_repository(&git, &root, ["switch", "main"])
                .expect("switch to published main")
                .status
                .success()
        );
        let plan = build_push_plan(&git, "fixture".to_owned(), root.clone(), "origin", "main")
            .expect("build no-op push plan");
        assert!(plan.commits_to_send.is_empty());

        assert!(!confirm_push_plan(&git, &plan, &push_plan_token(&plan)).expect("confirm no-op"));

        let remote_tip = super::git_for_repository(
            &git,
            &root,
            [
                "--git-dir",
                remote.to_str().expect("UTF-8 fixture path"),
                "rev-parse",
                "refs/heads/main",
            ],
        )
        .expect("inspect unchanged remote tip");
        assert!(remote_tip.status.success());
        assert_eq!(
            String::from_utf8_lossy(&remote_tip.stdout).trim(),
            plan.source_commit
        );
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn push_preview_blocks_non_fast_forward_remote_history() {
        let (root, remote, git) = repo_with_bare_remote();
        assert!(
            super::git_for_repository(&git, &root, ["switch", "main"])
                .expect("switch to main")
                .status
                .success()
        );
        commit_file(
            &git,
            &root,
            "remote-only.txt",
            "remote only\n",
            "remote-only commit",
        );
        let remote_only = super::git_for_repository(&git, &root, ["rev-parse", "HEAD"])
            .expect("resolve unrelated commit");
        assert!(remote_only.status.success());
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "push",
                    "origin",
                    "refs/heads/main:refs/heads/review/feature",
                ]
            )
            .expect("push unrelated history to the remote")
            .status
            .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["switch", "feature/push-test"])
                .expect("return to local feature")
                .status
                .success()
        );

        let error = build_push_plan(
            &git,
            "fixture".to_owned(),
            root.clone(),
            "origin",
            "review/feature",
        )
        .expect_err("non-fast-forward history must be blocked");
        assert!(error.contains("non-fast-forward"));
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn push_preview_refuses_mirror_remotes_and_multiple_push_urls() {
        let (root, remote, git) = repo_with_bare_remote();
        assert!(
            super::git_for_repository(&git, &root, ["config", "remote.origin.mirror", "true"])
                .expect("configure mirror remote")
                .status
                .success()
        );
        let mirror_error = build_push_plan(
            &git,
            "fixture".to_owned(),
            root.clone(),
            "origin",
            "review/feature",
        )
        .expect_err("mirror remotes must be blocked");
        assert!(mirror_error.contains("mirror"));
        assert!(
            super::git_for_repository(&git, &root, ["config", "--unset", "remote.origin.mirror"])
                .expect("remove mirror config")
                .status
                .success()
        );
        let second_remote = remote.with_extension("second.git");
        fs::create_dir_all(&second_remote).expect("create second remote fixture");
        assert!(
            super::git_for_repository(&git, &second_remote, ["init", "--bare"])
                .expect("initialize second bare remote")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "config",
                    "--add",
                    "remote.origin.pushurl",
                    remote.to_str().expect("UTF-8 fixture path")
                ]
            )
            .expect("add first push URL")
            .status
            .success()
        );
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "config",
                    "--add",
                    "remote.origin.pushurl",
                    second_remote.to_str().expect("UTF-8 fixture path")
                ]
            )
            .expect("add second push URL")
            .status
            .success()
        );
        let urls_error = build_push_plan(
            &git,
            "fixture".to_owned(),
            root.clone(),
            "origin",
            "review/feature",
        )
        .expect_err("multiple push URLs must be blocked");
        assert!(urls_error.contains("2 push URLs"));
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
        fs::remove_dir_all(second_remote).expect("remove second bare remote fixture");
    }

    #[test]
    fn push_preview_refuses_distinct_fetch_and_push_urls() {
        let (root, fetch_remote, git) = repo_with_bare_remote();
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "push",
                    "origin",
                    "refs/heads/main:refs/heads/review/feature",
                ]
            )
            .expect("seed a fetch-only destination ref")
            .status
            .success()
        );

        let push_remote = fetch_remote.with_extension("push.git");
        fs::create_dir_all(&push_remote).expect("create push remote fixture");
        assert!(
            super::git_for_repository(&git, &push_remote, ["init", "--bare"])
                .expect("initialize push remote")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "config",
                    "remote.origin.pushurl",
                    push_remote.to_str().expect("UTF-8 push URL"),
                ]
            )
            .expect("configure separate push URL")
            .status
            .success()
        );

        let error = build_push_plan(
            &git,
            "fixture".to_owned(),
            root.clone(),
            "origin",
            "review/feature",
        )
        .expect_err("distinct URLs must not produce an ambiguous push plan");
        assert!(error.contains("different fetch and push URLs"));
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(fetch_remote).expect("remove fetch remote fixture");
        fs::remove_dir_all(push_remote).expect("remove push remote fixture");
    }

    #[test]
    fn push_preview_refuses_configured_server_push_options() {
        let (root, remote, git) = repo_with_bare_remote();
        assert!(
            super::git_for_repository(&git, &root, ["config", "push.pushOption", "deploy=true"])
                .expect("configure push option")
                .status
                .success()
        );

        let error = build_push_plan(
            &git,
            "fixture".to_owned(),
            root.clone(),
            "origin",
            "review/feature",
        )
        .expect_err("configured server-side options must be blocked");
        assert!(error.contains("configured push options"));
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn push_preview_refuses_custom_remote_upload_and_receive_commands() {
        let (root, remote, git) = repo_with_bare_remote();
        for (setting, value, label) in [
            ("remote.origin.uploadpack", "custom-upload", "upload-pack"),
            (
                "remote.origin.receivepack",
                "custom-receive",
                "receive-pack",
            ),
        ] {
            assert!(
                super::git_for_repository(&git, &root, ["config", setting, value])
                    .expect("configure custom transport command")
                    .status
                    .success()
            );
            let error = build_push_plan(
                &git,
                "fixture".to_owned(),
                root.clone(),
                "origin",
                "review/feature",
            )
            .expect_err("custom transport commands must be blocked");
            assert!(error.contains(label));
            assert!(
                super::git_for_repository(&git, &root, ["config", "--unset", setting])
                    .expect("remove custom transport command")
                    .status
                    .success()
            );
        }
        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn push_preview_checks_transport_settings_for_dotted_remote_names() {
        let (root, remote, git) = repo_with_bare_remote();
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "remote",
                    "add",
                    "review.foo",
                    remote.to_str().expect("UTF-8 fixture path"),
                ]
            )
            .expect("add dotted remote")
            .status
            .success()
        );
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "config",
                    "remote.\"review.foo\".receivepack",
                    "custom-receive",
                ]
            )
            .expect("configure custom receive command for dotted remote")
            .status
            .success()
        );

        let error = build_push_plan(
            &git,
            "fixture".to_owned(),
            root.clone(),
            "review.foo",
            "review/feature",
        )
        .expect_err("dotted remote custom transport must be detected");
        assert!(error.contains("receive-pack"));

        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn push_preview_checks_transport_settings_for_quoted_remote_names() {
        let (root, remote, git) = repo_with_bare_remote();
        let remote_name = "review\"quoted";
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "remote",
                    "add",
                    remote_name,
                    remote.to_str().expect("UTF-8 fixture path"),
                ]
            )
            .expect("add quoted remote")
            .status
            .success()
        );
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "config",
                    "remote.\"review\\\"quoted\".receivepack",
                    "custom-receive",
                ]
            )
            .expect("configure custom receive command for quoted remote")
            .status
            .success()
        );

        let error = build_push_plan(
            &git,
            "fixture".to_owned(),
            root.clone(),
            remote_name,
            "review/feature",
        )
        .expect_err("quoted remote custom transport must be detected");
        assert!(error.contains("receive-pack"));

        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn remote_refresh_updates_only_tracking_refs_for_explicit_branch_fetch() {
        let (root, remote, git) = repo_with_bare_remote();
        let remote_only_commit = super::git_for_repository(&git, &root, ["rev-parse", "HEAD"])
            .expect("resolve feature commit");
        let remote_only_commit = String::from_utf8_lossy(&remote_only_commit.stdout)
            .trim()
            .to_owned();
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "push",
                    "origin",
                    "refs/heads/feature/push-test:refs/heads/review/updated",
                ]
            )
            .expect("publish remote-only branch")
            .status
            .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["tag", "remote-only-tag"])
                .expect("create remote-only tag")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["push", "origin", "refs/tags/remote-only-tag"])
                .expect("publish remote-only tag")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["tag", "--delete", "remote-only-tag"])
                .expect("remove local copy of remote-only tag")
                .status
                .success()
        );

        // A custom configured fetch refspec must not redirect this operation
        // into local branches; the command supplies its own tracking refspec.
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "config",
                    "remote.origin.fetch",
                    "+refs/heads/*:refs/heads/*",
                ]
            )
            .expect("configure broad remote fetch refspec")
            .status
            .success()
        );
        let stale_tracking = super::git_for_repository(
            &git,
            &root,
            [
                "update-ref",
                "refs/remotes/origin/stale",
                &remote_only_commit,
            ],
        )
        .expect("create stale tracking ref");
        assert!(stale_tracking.status.success());

        let head_before = super::git_for_repository(&git, &root, ["rev-parse", "HEAD"])
            .expect("read HEAD before refresh");
        let main_before = super::git_for_repository(&git, &root, ["rev-parse", "refs/heads/main"])
            .expect("read main before refresh");
        let index_before = super::git_for_repository(&git, &root, ["write-tree"])
            .expect("read index tree before refresh");
        let status_before = super::git_for_repository(&git, &root, ["status", "--porcelain"])
            .expect("read status before refresh");
        let fetch_head = root.join(".git/FETCH_HEAD");
        fs::write(&fetch_head, "preserve this FETCH_HEAD\n").expect("seed FETCH_HEAD");

        super::refresh_remote_branches(&git, &root, "origin")
            .expect("refresh one configured remote");

        let updated_tracking = super::git_for_repository(
            &git,
            &root,
            ["rev-parse", "refs/remotes/origin/review/updated"],
        )
        .expect("read refreshed tracking ref");
        assert!(updated_tracking.status.success());
        assert_eq!(
            String::from_utf8_lossy(&updated_tracking.stdout).trim(),
            remote_only_commit
        );
        for (reference, expected) in [("HEAD", head_before), ("refs/heads/main", main_before)] {
            let actual = super::git_for_repository(&git, &root, ["rev-parse", reference])
                .expect("read local branch after refresh");
            assert_eq!(actual.stdout, expected.stdout, "{reference} changed");
        }
        let index_after = super::git_for_repository(&git, &root, ["write-tree"])
            .expect("read index tree after refresh");
        let status_after = super::git_for_repository(&git, &root, ["status", "--porcelain"])
            .expect("read status after refresh");
        assert_eq!(index_after.stdout, index_before.stdout);
        assert_eq!(status_after.stdout, status_before.stdout);
        assert_eq!(
            fs::read_to_string(&fetch_head).expect("read preserved FETCH_HEAD"),
            "preserve this FETCH_HEAD\n"
        );
        let stale_after =
            super::git_for_repository(&git, &root, ["rev-parse", "refs/remotes/origin/stale"])
                .expect("read stale tracking ref after no-prune refresh");
        assert!(stale_after.status.success());
        let tag_after = super::git_for_repository(
            &git,
            &root,
            [
                "show-ref",
                "--verify",
                "--quiet",
                "refs/tags/remote-only-tag",
            ],
        )
        .expect("check that remote-only tag was not fetched");
        assert_eq!(tag_after.status.code(), Some(1));

        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn remote_refresh_rejects_missing_or_ambiguous_remote_configuration() {
        let (root, remote, git) = repo_with_bare_remote();
        let missing = super::refresh_remote_branches(&git, &root, "missing")
            .expect_err("missing remote must be refused");
        assert!(missing.contains("not configured"));
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "config",
                    "--add",
                    "remote.origin.url",
                    remote.to_str().expect("UTF-8 remote path"),
                ]
            )
            .expect("add a second fetch URL")
            .status
            .success()
        );
        let multiple = super::refresh_remote_branches(&git, &root, "origin")
            .expect_err("multiple URLs must be refused");
        assert!(multiple.contains("fetch URL"));

        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn remote_refresh_rejects_custom_upload_pack() {
        let (root, remote, git) = repo_with_bare_remote();
        assert!(
            super::git_for_repository(
                &git,
                &root,
                ["config", "remote.origin.uploadpack", "custom-upload"]
            )
            .expect("configure custom upload-pack")
            .status
            .success()
        );
        let error = super::refresh_remote_branches(&git, &root, "origin")
            .expect_err("custom upload-pack must be refused");
        assert!(error.contains("upload-pack"));

        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    fn make_task_branch(
        git: &vapor_core::git_provider::GitProvider,
        root: &std::path::Path,
        branch: &str,
        path: &str,
        contents: &str,
    ) {
        assert!(
            super::git_for_repository(git, root, ["switch", "--create", branch])
                .expect("create task branch")
                .status
                .success()
        );
        commit_file(git, root, path, contents, "task work");
        assert!(
            super::git_for_repository(git, root, ["switch", "main"])
                .expect("return to integration target")
                .status
                .success()
        );
    }

    #[test]
    fn integration_preflight_classifies_fast_forward_and_already_integrated() {
        let (root, git) = initialized_git_repo();
        let branch = "feature/task";
        make_task_branch(&git, &root, branch, "task.txt", "task work\n");
        let task = task_repository(branch);

        let plan =
            super::preflight_integration(&git, &task, &root, super::BranchTaskMergeStrategy::Merge)
                .expect("task branch can fast-forward its recorded base");
        assert_eq!(plan.disposition, super::IntegrationDisposition::FastForward);

        super::apply_integration_plan(&git, &plan, super::BranchTaskMergeStrategy::Merge)
            .expect("integrate task fixture");
        let plan =
            super::preflight_integration(&git, &task, &root, super::BranchTaskMergeStrategy::Merge)
                .expect("integrated branch is a safe no-op");
        assert_eq!(
            plan.disposition,
            super::IntegrationDisposition::AlreadyIntegrated
        );
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn integration_preflight_accepts_a_conflict_free_divergent_merge() {
        let (root, git) = initialized_git_repo();
        let branch = "feature/task";
        make_task_branch(&git, &root, branch, "task.txt", "task work\n");
        commit_file(&git, &root, "base.txt", "base work\n", "base work");

        let plan = super::preflight_integration(
            &git,
            &task_repository(branch),
            &root,
            super::BranchTaskMergeStrategy::Merge,
        )
        .expect("non-conflicting divergent histories can merge");

        assert_eq!(plan.disposition, super::IntegrationDisposition::MergeCommit);
        super::apply_integration_plan(&git, &plan, super::BranchTaskMergeStrategy::Merge)
            .expect("clean divergent task branch integrates with a merge commit");
        let parents =
            super::git_for_repository(&git, &root, ["rev-list", "--parents", "-n", "1", "HEAD"])
                .expect("inspect merge parents");
        assert!(parents.status.success());
        assert_eq!(
            String::from_utf8_lossy(&parents.stdout)
                .split_ascii_whitespace()
                .count(),
            3
        );
        let task_ref = super::git_for_repository(
            &git,
            &root,
            ["show-ref", "--verify", "--quiet", "refs/heads/feature/task"],
        )
        .expect("task branch remains retained");
        assert!(task_ref.status.success());
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn saved_task_checkout_switches_to_its_linked_branch() {
        let (root, git) = initialized_git_repo();
        let branch = "feature/task";
        make_task_branch(&git, &root, branch, "task.txt", "task work\n");

        super::checkout_linked_task_branch(&git, &root, &task_repository(branch))
            .expect("switch to saved task branch");
        let current =
            super::git_for_repository(&git, &root, ["symbolic-ref", "--quiet", "--short", "HEAD"])
                .expect("inspect current branch");
        assert_eq!(String::from_utf8_lossy(&current.stdout).trim(), branch);
        super::checkout_linked_task_branch(&git, &root, &task_repository(branch))
            .expect("already checked out task branch is a no-op");
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn branch_list_reports_local_and_cached_remote_refs_without_fetching() {
        let (root, git) = initialized_git_repo();
        make_task_branch(&git, &root, "feature/local", "local.txt", "local\n");
        let head = super::branch_tip(&git, &root, "main").expect("read main tip");
        assert!(
            super::git_for_repository(
                &git,
                &root,
                ["update-ref", "refs/remotes/origin/cached", head.as_str()]
            )
            .expect("add cached tracking ref")
            .status
            .success()
        );
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "symbolic-ref",
                    "refs/remotes/origin/HEAD",
                    "refs/remotes/origin/cached"
                ]
            )
            .expect("add remote default-branch pointer")
            .status
            .success()
        );

        let inventory = super::list_branch_refs(&git, &root).expect("list branch refs");
        assert_eq!(inventory.current.as_deref(), Some("main"));
        assert_eq!(inventory.local, ["feature/local", "main"]);
        assert_eq!(inventory.remote_tracking, ["origin/cached"]);
        assert!(!root.join(".git/FETCH_HEAD").exists());
        assert_eq!(current_branch(&git, &root), "main");
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn branch_ref_display_escapes_unicode_format_controls() {
        let inventory = super::BranchRefInventory {
            current: Some("topic/\u{202e}txt".to_owned()),
            local: vec!["feature/\u{202e}reversed".to_owned()],
            remote_tracking: vec!["origin/feature/\u{2066}hidden\u{2069}".to_owned()],
        };

        let rendered = super::format_branch_refs(&inventory);

        assert!(!rendered.contains('\u{202e}'));
        assert!(!rendered.contains('\u{2066}'));
        assert!(!rendered.contains('\u{2069}'));
        assert!(rendered.contains(r"\u{202e}"));
        assert!(rendered.contains(r"\u{2066}"));
        assert!(rendered.contains(r"\u{2069}"));
    }

    #[test]
    fn branch_create_uses_head_or_explicit_commit_without_switching() {
        let (root, git) = initialized_git_repo();
        let main = super::branch_tip(&git, &root, "main").expect("read initial commit");
        super::create_local_branch(&git, &root, "feature/from-head", None)
            .expect("create branch from HEAD");
        assert_eq!(
            super::branch_tip(&git, &root, "feature/from-head").expect("read new branch"),
            main
        );

        commit_file(&git, &root, "next.txt", "next\n", "next commit");
        let explicit = super::branch_tip(&git, &root, "main").expect("read updated main");
        super::create_local_branch(&git, &root, "feature/from-ref", Some("HEAD~0"))
            .expect("create branch from explicit commit-ish");
        assert_eq!(
            super::branch_tip(&git, &root, "feature/from-ref").expect("read explicit branch"),
            explicit
        );
        assert_eq!(current_branch(&git, &root), "main");
        assert!(
            super::create_local_branch(&git, &root, "feature/from-ref", None)
                .expect_err("duplicate branch is refused")
                .contains("already exists")
        );
        assert!(
            super::create_local_branch(&git, &root, "bad..name", None)
                .expect_err("invalid ref is refused")
                .contains("not a valid Git branch name")
        );
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn ordinary_checkout_refuses_dirty_or_active_repositories_and_ignored_collisions() {
        let (root, git) = initialized_git_repo();
        make_task_branch(&git, &root, "feature/switch", "task.txt", "task work\n");
        let repository = super::SuperworkspaceRepository {
            name: "fixture".to_owned(),
            root: root.clone(),
            kind: vapor_core::superworkspace::SuperworkspaceRepositoryKind::ContainerRepo,
        };

        assert!(
            !super::switch_existing_local_branch(&git, &repository, "feature/switch")
                .expect("switch clean checkout")
        );
        assert_eq!(current_branch(&git, &root), "feature/switch");
        assert!(
            super::switch_existing_local_branch(&git, &repository, "feature/switch")
                .expect("already current branch is a no-op")
        );

        switch_branch(&git, &root, "main");
        fs::write(root.join("local.txt"), "keep me\n").expect("write dirty file");
        assert!(
            super::switch_existing_local_branch(&git, &repository, "feature/switch")
                .expect_err("dirty worktree blocks checkout")
                .contains("uncommitted changes")
        );
        fs::remove_file(root.join("local.txt")).expect("restore clean checkout");

        fs::create_dir(root.join(".git/rebase-merge")).expect("mark paused rebase");
        assert!(
            super::switch_existing_local_branch(&git, &repository, "feature/switch")
                .expect_err("active operation blocks checkout")
                .contains("rebase-merge")
        );
        fs::remove_dir_all(root.join(".git/rebase-merge")).expect("clear paused rebase marker");

        fs::write(root.join(".gitignore"), "ignored.txt\n").expect("write ignore rule");
        assert!(
            super::git_for_repository(&git, &root, ["add", ".gitignore"])
                .expect("stage ignore rule")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["commit", "-m", "ignore fixture"])
                .expect("commit ignore rule")
                .status
                .success()
        );
        switch_branch(&git, &root, "feature/switch");
        fs::write(root.join("ignored.txt"), "branch content\n")
            .expect("write tracked branch collision");
        assert!(
            super::git_for_repository(&git, &root, ["add", "ignored.txt"])
                .expect("stage branch collision")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["commit", "-m", "branch collision"])
                .expect("commit branch collision")
                .status
                .success()
        );
        switch_branch(&git, &root, "main");
        fs::write(root.join("ignored.txt"), "keep ignored data\n")
            .expect("write ignored collision");
        assert!(
            super::switch_existing_local_branch(&git, &repository, "feature/switch")
                .expect_err("ignored collision blocks checkout")
                .contains("ignored")
        );
        assert_eq!(
            fs::read_to_string(root.join("ignored.txt")).unwrap(),
            "keep ignored data\n"
        );
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn saved_task_checkout_rejects_dirty_or_in_progress_repositories() {
        let (root, git) = initialized_git_repo();
        let branch = "feature/task";
        make_task_branch(&git, &root, branch, "task.txt", "task work\n");
        fs::write(root.join("keep.txt"), "uncommitted\n").expect("dirty the checkout");
        assert!(
            super::checkout_linked_task_branch(&git, &root, &task_repository(branch))
                .expect_err("dirty worktree blocks branch switching")
                .contains("uncommitted changes")
        );
        fs::remove_file(root.join("keep.txt")).expect("restore clean fixture");

        fs::create_dir(root.join(".git/rebase-merge")).expect("mark paused rebase");
        assert!(
            super::checkout_linked_task_branch(&git, &root, &task_repository(branch))
                .expect_err("in-progress Git operation blocks switching")
                .contains("rebase-merge")
        );
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn saved_task_checkout_never_overwrites_ignored_files() {
        let (root, git) = initialized_git_repo();
        fs::write(root.join(".gitignore"), "ignored.txt\n").expect("write ignore rule");
        assert!(
            super::git_for_repository(&git, &root, ["add", ".gitignore"])
                .expect("stage ignore rule")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["commit", "-m", "ignore fixture"])
                .expect("commit ignore rule")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["switch", "--create", "feature/task"])
                .expect("create task branch")
                .status
                .success()
        );
        fs::write(root.join("ignored.txt"), "tracked task content\n")
            .expect("write tracked task path");
        assert!(
            super::git_for_repository(&git, &root, ["add", "--force", "--", "ignored.txt"])
                .expect("force-stage ignored path on task branch")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["commit", "-m", "track ignored path"])
                .expect("commit tracked task path")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["switch", "main"])
                .expect("return to base")
                .status
                .success()
        );
        fs::write(root.join("ignored.txt"), "preserve this local file\n")
            .expect("create ignored local file");

        let error =
            super::checkout_linked_task_branch(&git, &root, &task_repository("feature/task"))
                .expect_err("ignored-file collision blocks checkout");
        assert!(error.contains("ignored"));
        assert_eq!(
            fs::read_to_string(root.join("ignored.txt")).expect("read preserved ignored file"),
            "preserve this local file\n"
        );
        let current =
            super::git_for_repository(&git, &root, ["symbolic-ref", "--quiet", "--short", "HEAD"])
                .expect("inspect branch after refused switch");
        assert_eq!(String::from_utf8_lossy(&current.stdout).trim(), "main");
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn integration_preflight_classifies_conflicts_without_changing_refs() {
        let (root, git) = initialized_git_repo();
        let branch = "feature/task";
        make_task_branch(&git, &root, branch, "README.md", "task version\n");
        commit_file(&git, &root, "README.md", "base version\n", "base work");

        let plan = super::preflight_integration(
            &git,
            &task_repository(branch),
            &root,
            super::BranchTaskMergeStrategy::Merge,
        )
        .expect("conflicting histories are reviewable before an explicit integration");
        assert_eq!(plan.disposition, super::IntegrationDisposition::Conflicts);
        let status = super::inspect_repository(
            &git,
            &vapor_core::superworkspace::SuperworkspaceRepository {
                name: "fixture".into(),
                root: root.clone(),
                kind: vapor_core::superworkspace::SuperworkspaceRepositoryKind::ContainerRepo,
            },
        )
        .expect("inspect unchanged integration target");
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert_eq!(status.ahead, None);
        assert!(
            super::merge_head(&git, &root)
                .expect("inspect merge state")
                .is_none()
        );
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn reviewed_conflict_can_be_inspected_resolved_and_continued_in_vapor() {
        let (root, git) = initialized_git_repo();
        let branch = "feature/task";
        make_task_branch(&git, &root, branch, "README.md", "task version\n");
        commit_file(&git, &root, "README.md", "base version\n", "base work");
        let link = task_repository(branch);
        let plan =
            super::preflight_integration(&git, &link, &root, super::BranchTaskMergeStrategy::Merge)
                .expect("conflict is included in the reviewable plan");
        let mut link = link;
        link.base_commit = plan.target_commit.clone();
        assert_eq!(plan.disposition, super::IntegrationDisposition::Conflicts);
        let token = super::integration_preview_token(
            "task-conflict",
            super::BranchTaskMergeStrategy::Merge,
            std::slice::from_ref(&plan),
        );
        assert!(super::confirm_integration_preview(&token, &token));

        let start =
            super::apply_integration_plan(&git, &plan, super::BranchTaskMergeStrategy::Merge)
                .expect_err("real merge leaves a resolvable conflict");
        assert!(start.contains("branch conflict show"));
        let merge_head = super::merge_head(&git, &root)
            .expect("read active merge")
            .expect("conflicting merge remains active");
        assert_eq!(merge_head, plan.task_commit);

        let entries = super::unmerged_entries(&git, &root).expect("read conflict stages");
        let mut stages = entries
            .iter()
            .filter(|entry| entry.path == "README.md")
            .map(|entry| entry.stage)
            .collect::<Vec<_>>();
        stages.sort_unstable();
        assert_eq!(stages, [1, 2, 3]);
        super::show_conflict(&git, &root, "README.md").expect("show conflict sides");
        super::resolve_conflict(
            &git,
            &root,
            "README.md",
            super::BranchConflictChoice::Theirs,
        )
        .expect("select task branch content");
        assert_eq!(
            fs::read_to_string(root.join("README.md")).expect("read chosen content"),
            "task version\n"
        );
        assert!(
            super::unmerged_entries(&git, &root)
                .expect("inspect resolved index")
                .is_empty()
        );

        super::finish_task_merge(&git, &root, "task-conflict", &link)
            .expect("continue the matching task merge");
        let parents =
            super::git_for_repository(&git, &root, ["rev-list", "--parents", "-n", "1", "HEAD"])
                .expect("inspect merge parents");
        assert!(parents.status.success());
        let parents = String::from_utf8_lossy(&parents.stdout)
            .split_ascii_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        assert_eq!(parents.len(), 3);
        assert_eq!(parents[1], plan.target_commit);
        assert_eq!(parents[2], plan.task_commit);
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn conflict_resolution_can_select_a_deleted_side() {
        let (root, git) = initialized_git_repo();
        let branch = "feature/task";
        assert!(
            super::git_for_repository(&git, &root, ["switch", "--create", branch])
                .expect("create task branch")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["rm", "--", "README.md"])
                .expect("delete README on task branch")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["commit", "-m", "delete README"])
                .expect("commit task deletion")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["switch", "main"])
                .expect("return to integration target")
                .status
                .success()
        );
        commit_file(&git, &root, "README.md", "target edit\n", "edit README");

        let link = task_repository(branch);
        let plan =
            super::preflight_integration(&git, &link, &root, super::BranchTaskMergeStrategy::Merge)
                .expect("modify/delete conflict is reviewable");
        let mut link = link;
        link.base_commit = plan.target_commit.clone();
        assert_eq!(plan.disposition, super::IntegrationDisposition::Conflicts);
        super::apply_integration_plan(&git, &plan, super::BranchTaskMergeStrategy::Merge)
            .expect_err("start the modify/delete conflict");
        super::resolve_conflict(
            &git,
            &root,
            "README.md",
            super::BranchConflictChoice::Theirs,
        )
        .expect("select the task branch deletion");

        assert!(!root.join("README.md").exists());
        assert!(
            super::unmerged_entries(&git, &root)
                .expect("inspect resolved index")
                .is_empty()
        );
        super::finish_task_merge(&git, &root, "task-delete", &link)
            .expect("complete the deletion resolution");
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn saved_task_merge_continuation_rejects_another_merge_source() {
        let (root, git) = initialized_git_repo();
        let branch = "feature/task";
        make_task_branch(&git, &root, branch, "README.md", "task version\n");
        commit_file(&git, &root, "README.md", "base version\n", "base work");
        let link = task_repository(branch);
        let plan =
            super::preflight_integration(&git, &link, &root, super::BranchTaskMergeStrategy::Merge)
                .expect("classify conflicting merge");
        let mut link = link;
        link.base_commit = plan.target_commit.clone();
        super::apply_integration_plan(&git, &plan, super::BranchTaskMergeStrategy::Merge)
            .expect_err("start the saved task merge");

        let mut unrelated_link = link.clone();
        unrelated_link.branch = "main".to_owned();
        let error = super::validate_task_merge_state(&git, &root, &unrelated_link)
            .expect_err("refuse a merge whose source is not the linked task branch");
        assert!(error.contains("source does not match"));
        assert!(
            super::merge_head(&git, &root)
                .expect("inspect preserved merge")
                .is_some()
        );
        super::abort_task_merge_for_repository(&git, &root, "task-source-check", &link)
            .expect("clean up fixture using its matching task link");
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn manual_conflict_stage_is_limited_to_unresolved_paths() {
        let (root, git) = initialized_git_repo();
        let branch = "feature/task";
        make_task_branch(&git, &root, branch, "README.md", "task version\n");
        commit_file(&git, &root, "README.md", "base version\n", "base work");
        let link = task_repository(branch);
        let plan =
            super::preflight_integration(&git, &link, &root, super::BranchTaskMergeStrategy::Merge)
                .expect("classify conflicting merge");
        let mut link = link;
        link.base_commit = plan.target_commit.clone();
        let _ = super::apply_integration_plan(&git, &plan, super::BranchTaskMergeStrategy::Merge)
            .expect_err("start merge conflict");

        fs::write(root.join("README.md"), "manual resolution\n")
            .expect("write manual conflict resolution");
        super::stage_selected_paths(&git, &root, &["README.md".to_owned()])
            .expect("allow staging only the unresolved path during a merge");
        assert!(
            super::unmerged_entries(&git, &root)
                .expect("check resolution")
                .is_empty()
        );
        assert!(
            super::stage_selected_paths(&git, &root, &["not-conflicted.txt".to_owned()])
                .expect_err("merge-stage must refuse a non-conflicted path")
                .contains("not currently conflicted")
        );
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn saved_task_abort_restores_the_original_base_checkout() {
        let (root, git) = initialized_git_repo();
        let branch = "feature/task";
        make_task_branch(&git, &root, branch, "README.md", "task version\n");
        commit_file(&git, &root, "README.md", "base version\n", "base work");
        let link = task_repository(branch);
        let plan =
            super::preflight_integration(&git, &link, &root, super::BranchTaskMergeStrategy::Merge)
                .expect("classify conflicting merge");
        let mut link = link;
        link.base_commit = plan.target_commit.clone();
        let _ = super::apply_integration_plan(&git, &plan, super::BranchTaskMergeStrategy::Merge)
            .expect_err("start merge conflict");

        super::abort_task_merge_for_repository(&git, &root, "task-conflict", &link)
            .expect("abort matching task conflict");
        assert!(
            super::merge_head(&git, &root)
                .expect("inspect merge state after abort")
                .is_none()
        );
        assert_eq!(
            fs::read_to_string(root.join("README.md")).expect("read restored file"),
            "base version\n"
        );
        assert!(
            super::git_for_repository(
                &git,
                &root,
                ["show-ref", "--verify", "--quiet", "refs/heads/feature/task"]
            )
            .expect("check task branch retained")
            .status
            .success()
        );
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn integration_preflight_rejects_divergence_in_fast_forward_only_mode() {
        let (root, git) = initialized_git_repo();
        let branch = "feature/task";
        make_task_branch(&git, &root, branch, "task.txt", "task work\n");
        commit_file(&git, &root, "base.txt", "base work\n", "base work");

        let error = super::preflight_integration(
            &git,
            &task_repository(branch),
            &root,
            super::BranchTaskMergeStrategy::FfOnly,
        )
        .expect_err("ff-only mode must reject divergent branches");

        assert!(error.contains("ff-only"));
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn integration_preflight_rejects_a_paused_rebase() {
        let (root, git) = initialized_git_repo();
        let marker = root.join(".git/rebase-merge");
        fs::create_dir(&marker).expect("create paused rebase marker");

        let error = super::ensure_no_git_operation_in_progress(&git, &root)
            .expect_err("paused rebase must block integration");

        assert!(error.contains("rebase-merge"));
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn divergent_merge_preflight_requires_git_238_without_raising_the_git_minimum() {
        assert!(!super::git_supports_two_commit_merge_tree("2.30.0"));
        assert!(!super::git_supports_two_commit_merge_tree("2.37.7"));
        assert!(super::git_supports_two_commit_merge_tree("2.38.0"));
        assert!(super::git_supports_two_commit_merge_tree("3.0.0"));
    }

    #[test]
    fn integration_preflight_rejects_dirty_and_plans_a_switch_from_task_branch() {
        let (root, git) = initialized_git_repo();
        let branch = "feature/task";
        make_task_branch(&git, &root, branch, "task.txt", "task work\n");
        fs::write(root.join("keep.txt"), "uncommitted\n").expect("dirty target checkout");
        let error = super::preflight_integration(
            &git,
            &task_repository(branch),
            &root,
            super::BranchTaskMergeStrategy::Merge,
        )
        .expect_err("dirty worktree blocks integration");
        assert!(error.contains("uncommitted changes"));
        fs::remove_file(root.join("keep.txt")).expect("restore clean fixture");

        assert!(
            super::git_for_repository(&git, &root, ["switch", branch])
                .expect("switch to task branch")
                .status
                .success()
        );
        let plan = super::preflight_integration(
            &git,
            &task_repository(branch),
            &root,
            super::BranchTaskMergeStrategy::Merge,
        )
        .expect("clean task checkout can be switched to its recorded base");
        assert_eq!(plan.current_branch.as_deref(), Some(branch));
        assert_eq!(plan.target_branch, "main");
        super::apply_integration_plan(&git, &plan, super::BranchTaskMergeStrategy::Merge)
            .expect("integration switches to the recorded target and merges");
        let status = super::inspect_repository(
            &git,
            &vapor_core::superworkspace::SuperworkspaceRepository {
                name: "fixture".into(),
                root: root.clone(),
                kind: vapor_core::superworkspace::SuperworkspaceRepositoryKind::ContainerRepo,
            },
        )
        .expect("inspect integrated repository");
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert!(!status.dirty);
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn integration_never_overwrites_ignored_files_when_switching_to_the_base() {
        let (root, git) = initialized_git_repo();
        commit_file(&git, &root, "kept.txt", "tracked base data\n", "base data");
        commit_file(&git, &root, ".gitignore", "kept.txt\n", "ignore local data");
        let branch = "feature/task";
        make_task_branch(&git, &root, branch, "task.txt", "task work\n");
        assert!(
            super::git_for_repository(&git, &root, ["switch", branch])
                .expect("switch to task branch")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["rm", "kept.txt"])
                .expect("remove tracked base file from task branch")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["commit", "-m", "remove base file"])
                .expect("commit task branch deletion")
                .status
                .success()
        );
        fs::write(root.join("kept.txt"), "ignored user data\n").expect("write ignored data");

        let plan = super::preflight_integration(
            &git,
            &task_repository(branch),
            &root,
            super::BranchTaskMergeStrategy::Merge,
        )
        .expect("ignored file does not make the tracked worktree dirty");
        let integration =
            super::apply_integration_plan(&git, &plan, super::BranchTaskMergeStrategy::Merge);
        let preserved = fs::read_to_string(root.join("kept.txt")).ok();
        let status = super::inspect_repository(
            &git,
            &vapor_core::superworkspace::SuperworkspaceRepository {
                name: "fixture".into(),
                root: root.clone(),
                kind: vapor_core::superworkspace::SuperworkspaceRepositoryKind::ContainerRepo,
            },
        )
        .expect("inspect repository after refused switch");
        fs::remove_dir_all(root).expect("remove repository fixture");

        assert!(
            integration.is_err(),
            "integration must refuse to overwrite ignored data"
        );
        assert_eq!(preserved.as_deref(), Some("ignored user data\n"));
        assert_eq!(status.branch.as_deref(), Some(branch));
    }

    #[test]
    fn integration_refuses_branch_tips_that_changed_after_preview() {
        let (root, git) = initialized_git_repo();
        let branch = "feature/task";
        make_task_branch(&git, &root, branch, "task.txt", "task work\n");
        let plan = super::preflight_integration(
            &git,
            &task_repository(branch),
            &root,
            super::BranchTaskMergeStrategy::Merge,
        )
        .expect("task is initially ready for integration");
        let preview_token = super::integration_preview_token(
            "task-1",
            super::BranchTaskMergeStrategy::Merge,
            std::slice::from_ref(&plan),
        );
        assert!(
            super::git_for_repository(&git, &root, ["switch", branch])
                .expect("switch to task branch")
                .status
                .success()
        );
        commit_file(
            &git,
            &root,
            "later.txt",
            "later task work\n",
            "later task work",
        );
        assert!(
            super::git_for_repository(&git, &root, ["switch", "main"])
                .expect("switch back to target")
                .status
                .success()
        );

        let refreshed_plan = super::preflight_integration(
            &git,
            &task_repository(branch),
            &root,
            super::BranchTaskMergeStrategy::Merge,
        )
        .expect("updated task branch still has a valid preview");
        let refreshed_token = super::integration_preview_token(
            "task-1",
            super::BranchTaskMergeStrategy::Merge,
            std::slice::from_ref(&refreshed_plan),
        );
        assert_ne!(preview_token, refreshed_token);
        assert!(!super::confirm_integration_preview(
            &preview_token,
            &refreshed_token
        ));

        let error =
            super::apply_integration_plan(&git, &plan, super::BranchTaskMergeStrategy::Merge)
                .expect_err("stale preview cannot integrate a moved task branch");

        assert!(error.contains("changed after preview"));
        let status = super::inspect_repository(
            &git,
            &vapor_core::superworkspace::SuperworkspaceRepository {
                name: "fixture".into(),
                root: root.clone(),
                kind: vapor_core::superworkspace::SuperworkspaceRepositoryKind::ContainerRepo,
            },
        )
        .expect("inspect unchanged integration target");
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert!(!status.dirty);
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn multi_repository_preflight_collects_all_outcomes_without_integrating_early_repos() {
        let (first, git) = initialized_git_repo();
        make_task_branch(&git, &first, "feature/task", "task.txt", "task work\n");
        let second = fixture_path();
        fs::create_dir_all(&second).expect("create second repository fixture");
        let init = super::git_for_repository(&git, &second, ["init", "--initial-branch=main"])
            .expect("initialize second repository");
        assert!(init.status.success());
        for (key, value) in [
            ("user.name", "Vapor Test"),
            ("user.email", "vapor-test@example.invalid"),
        ] {
            assert!(
                super::git_for_repository(&git, &second, ["config", key, value])
                    .expect("configure second repository")
                    .status
                    .success()
            );
        }
        fs::write(second.join("README.md"), "fixture\n").expect("write second base");
        assert!(
            super::git_for_repository(&git, &second, ["add", "README.md"])
                .expect("stage second base")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &second, ["commit", "-m", "initial"])
                .expect("commit second base")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &second, ["switch", "--create", "feature/task"])
                .expect("create second task branch")
                .status
                .success()
        );
        commit_file(&git, &second, "task.txt", "task work\n", "task work");
        assert!(
            super::git_for_repository(&git, &second, ["switch", "main"])
                .expect("switch to second base")
                .status
                .success()
        );
        fs::write(second.join("uncommitted.txt"), "keep\n").expect("dirty second base");
        let first_head_before = super::git_for_repository(&git, &first, ["rev-parse", "HEAD"])
            .expect("capture first base")
            .stdout;
        let workspace = vapor_core::superworkspace::VaporSuperworkspace {
            root: fixture_path(),
            repositories: vec![
                vapor_core::superworkspace::SuperworkspaceRepository {
                    name: "first".into(),
                    root: first.clone(),
                    kind: vapor_core::superworkspace::SuperworkspaceRepositoryKind::ContainerRepo,
                },
                vapor_core::superworkspace::SuperworkspaceRepository {
                    name: "second".into(),
                    root: second.clone(),
                    kind: vapor_core::superworkspace::SuperworkspaceRepositoryKind::ContainerRepo,
                },
            ],
            projects: Vec::new(),
        };
        let links = ["first", "second"]
            .into_iter()
            .map(|name| super::BranchTaskRepository {
                name: name.into(),
                branch: "feature/task".into(),
                base_branch: Some("main".into()),
                base_commit: String::new(),
            })
            .collect::<Vec<_>>();

        let (plans, failures) = super::preflight_selected_integrations(
            &git,
            &workspace,
            &links,
            super::BranchTaskMergeStrategy::Merge,
        );

        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].name, "first");
        assert_eq!(failures.len(), 1);
        assert!(failures[0].contains("second"));
        let first_head_after = super::git_for_repository(&git, &first, ["rev-parse", "HEAD"])
            .expect("recapture first base")
            .stdout;
        assert_eq!(first_head_after, first_head_before);
        let task_ref = super::git_for_repository(
            &git,
            &first,
            ["show-ref", "--verify", "--quiet", "refs/heads/feature/task"],
        )
        .expect("task ref remains available after full-set preflight");
        assert!(task_ref.status.success());
        fs::remove_dir_all(first).expect("remove first repository fixture");
        fs::remove_dir_all(second).expect("remove second repository fixture");
    }

    #[test]
    fn branch_status_parses_tracking_and_worktree_changes() {
        let status = parse_branch_status(
            "# branch.oid deadbeef\n# branch.head dev\n# branch.upstream origin/dev\n# branch.ab +2 -1\n1 .M N... 100644 100644 100644 a b Cargo.toml\n? new-file\n",
        )
        .expect("porcelain status parses");

        assert_eq!(
            status,
            BranchStatus {
                branch: Some("dev".to_owned()),
                commit: Some("deadbeef".to_owned()),
                upstream: Some("origin/dev".to_owned()),
                ahead: Some(2),
                behind: Some(1),
                dirty: true,
            }
        );
    }

    #[test]
    fn branch_status_distinguishes_detached_head_and_missing_upstream() {
        let status =
            parse_branch_status("# branch.oid deadbeefcafefeed\n# branch.head (detached)\n")
                .expect("detached porcelain status parses");

        assert_eq!(status.branch, None);
        assert_eq!(status.upstream, None);
        assert_eq!(status.ahead, None);
        assert_eq!(status.behind, None);
        assert!(!status.dirty);
        assert_eq!(
            short_commit(status.commit.as_deref().unwrap()),
            "deadbeefcafe"
        );
    }

    #[test]
    fn branch_status_keeps_a_local_branch_without_upstream_distinct_from_detached() {
        let status = parse_branch_status("# branch.oid deadbeef\n# branch.head feature/setup\n")
            .expect("local branch without upstream parses");

        assert_eq!(status.branch.as_deref(), Some("feature/setup"));
        assert_eq!(status.upstream, None);
        assert_eq!(status.ahead, None);
        assert_eq!(status.behind, None);
        assert!(!status.dirty);
    }

    #[test]
    fn branch_status_rejects_output_without_branch_identity() {
        assert!(parse_branch_status("# branch.oid deadbeef\n").is_err());
    }

    #[test]
    fn branch_changes_parses_staged_unstaged_untracked_conflict_and_rename_paths() {
        let output = b"# branch.head dev\0\
1 M. N... 100644 100644 100644 a b staged file.txt\0\
1 .M N... 100644 100644 100644 a b unstaged.txt\0\
? untracked\nname.txt\0\
u UU N... 100644 100644 100644 100644 a b c conflict.txt\0\
2 R. N... 100644 100644 100644 a b R100 renamed path.txt\0old path.txt\0";

        let changes = parse_branch_changes(output).expect("porcelain v2 changes parse");

        assert_eq!(
            changes.staged,
            vec!["staged file.txt", "old path.txt -> renamed path.txt"]
        );
        assert_eq!(changes.unstaged, vec!["unstaged.txt"]);
        assert_eq!(changes.untracked, vec!["untracked\\nname.txt"]);
        assert_eq!(changes.conflicted, vec!["conflict.txt"]);
    }

    #[test]
    fn branch_changes_rejects_malformed_porcelain_records() {
        assert!(parse_branch_changes(b"1 M. missing fields\\0").is_err());
    }

    #[test]
    fn branch_changes_inspects_real_repository_without_staging_or_committing() {
        let (root, git) = initialized_git_repo();
        let initial_head = super::git_for_repository(&git, &root, ["rev-parse", "HEAD"])
            .expect("capture fixture commit")
            .stdout;
        fs::write(root.join("README.md"), "staged change\n").expect("write staged version");
        let add = super::git_for_repository(&git, &root, ["add", "README.md"])
            .expect("stage fixture change");
        assert!(add.status.success());
        fs::write(root.join("README.md"), "unstaged change\n").expect("write worktree version");
        fs::write(root.join("odd\nname.txt"), "untracked\n").expect("write odd filename");
        let repository = vapor_core::superworkspace::SuperworkspaceRepository {
            name: "fixture".into(),
            root: root.clone(),
            kind: vapor_core::superworkspace::SuperworkspaceRepositoryKind::ContainerRepo,
        };

        let (changes, staged_stat, unstaged_stat) =
            inspect_repository_changes(&git, &repository).expect("inspect local changes");

        assert_eq!(changes.staged, vec!["README.md"]);
        assert_eq!(changes.unstaged, vec!["README.md"]);
        assert_eq!(changes.untracked, vec!["odd\\nname.txt"]);
        assert!(staged_stat.contains("1 file changed"));
        assert!(unstaged_stat.contains("1 file changed"));
        let head = super::git_for_repository(&git, &root, ["rev-parse", "HEAD"])
            .expect("check that inspection did not commit");
        assert!(head.status.success());
        assert_eq!(head.stdout, initial_head);
        assert!(root.join("odd\nname.txt").is_file());
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn task_identifiers_are_safe_and_portable() {
        assert!(super::validate_task_id("renderer-cleanup").is_ok());
        assert!(super::validate_task_id("feature/renderer").is_err());
        assert!(super::validate_task_id("../outside").is_err());
        assert!(super::validate_task_id("two words").is_err());
    }

    #[test]
    fn repository_selection_rejects_duplicates_and_unknown_names() {
        let repositories = ["Vapor".to_owned(), "Vapor-CLI".to_owned()];
        assert!(super::select_repositories(&repositories, &["Vapor".into()]).is_ok());
        assert!(
            super::select_repositories(&repositories, &["Vapor".into(), "Vapor".into()]).is_err()
        );
        assert!(super::select_repositories(&repositories, &["../outside".into()]).is_err());
    }

    #[test]
    fn branch_task_state_round_trips_relative_workspace_links() {
        let original = super::BranchTaskState::new(vec![super::BranchTaskRecord {
            id: "renderer-cleanup".into(),
            title: Some("Renderer cleanup".into()),
            lifetime: super::BranchTaskLifetime::Persistent,
            started_at_unix_seconds: 123,
            repositories: vec![super::BranchTaskRepository {
                name: "Vapor-CLI".into(),
                branch: "feature/renderer-cleanup".into(),
                base_branch: Some("dev".into()),
                base_commit: "deadbeef".into(),
            }],
        }]);

        let encoded = toml::to_string(&original).expect("state encodes");
        let decoded: super::BranchTaskState = toml::from_str(&encoded).expect("state decodes");
        assert_eq!(decoded, original);
        assert!(encoded.contains("name = \"Vapor-CLI\""));
        assert!(!encoded.contains("/home/"));
    }

    #[test]
    fn task_attach_creates_or_extends_one_task_without_duplicate_repository_links() {
        let mut state = super::BranchTaskState::new(Vec::new());
        let first = super::BranchTaskRepository {
            name: "Vapor-CLI".into(),
            branch: "feature/cli".into(),
            base_branch: Some("dev".into()),
            base_commit: "deadbeef".into(),
        };
        super::attach_task_link(
            &mut state,
            "workspace-git".into(),
            Some("Workspace Git".into()),
            Some(super::BranchTaskLifetime::Persistent),
            first.clone(),
            123,
        )
        .expect("first attachment creates the task record");
        let second = super::BranchTaskRepository {
            name: "Vapor".into(),
            branch: "feature/core".into(),
            base_branch: Some("dev".into()),
            base_commit: "cafefeed".into(),
        };
        super::attach_task_link(&mut state, "workspace-git".into(), None, None, second, 456)
            .expect("later attachment extends the saved task");

        assert_eq!(state.tasks.len(), 1);
        assert_eq!(state.tasks[0].title.as_deref(), Some("Workspace Git"));
        assert_eq!(
            state.tasks[0].lifetime,
            super::BranchTaskLifetime::Persistent
        );
        assert_eq!(state.tasks[0].started_at_unix_seconds, 123);
        assert_eq!(state.tasks[0].repositories.len(), 2);
        assert!(
            super::attach_task_link(&mut state, "workspace-git".into(), None, None, first, 789,)
                .expect_err("a task cannot link two branches from one repo")
                .contains("already has a link")
        );
        assert_eq!(state.tasks[0].repositories.len(), 2);
    }

    #[test]
    fn branch_task_state_replaces_its_file_without_leaving_staging_files() {
        let root = fixture_path();
        let path = root.join("state").join(super::BRANCH_TASKS_FILE);
        let initial = super::BranchTaskState::new(Vec::new());
        super::save_task_state(&path, &initial).expect("write initial task state");
        let replacement = super::BranchTaskState::new(vec![super::BranchTaskRecord {
            id: "local-tooling".into(),
            title: Some("Local tooling".into()),
            lifetime: super::BranchTaskLifetime::Temporary,
            started_at_unix_seconds: 321,
            repositories: vec![super::BranchTaskRepository {
                name: "sources/Vapor-Client/Vapor-CLI".into(),
                branch: "feature/local-tooling".into(),
                base_branch: Some("dev".into()),
                base_commit: "deadbeef".into(),
            }],
        }]);

        super::save_task_state(&path, &replacement).expect("replace task state");

        assert_eq!(
            super::load_task_state(&path).expect("load task state"),
            replacement
        );
        assert_eq!(
            fs::read_dir(path.parent().unwrap())
                .expect("read state directory")
                .count(),
            1
        );
        fs::remove_dir_all(root).expect("remove task state fixture");
    }

    #[test]
    fn branch_task_preflight_and_rollback_restore_the_original_checkout() {
        let (root, git) = initialized_git_repo();
        let plan = preflight_repository(&git, "fixture", &root, "feature/fixture")
            .expect("clean repository is safe to branch");
        super::create_branch(&git, &root, "feature/fixture").expect("create task branch");
        rollback_branch(&git, &plan, "feature/fixture").expect("rollback created branch");

        let status = super::inspect_repository(
            &git,
            &vapor_core::superworkspace::SuperworkspaceRepository {
                name: "fixture".into(),
                root: root.clone(),
                kind: vapor_core::superworkspace::SuperworkspaceRepositoryKind::ContainerRepo,
            },
        )
        .expect("inspect restored test checkout");
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert!(!status.dirty);
        let branch = super::git_for_repository(
            &git,
            &root,
            [
                "show-ref",
                "--verify",
                "--quiet",
                "refs/heads/feature/fixture",
            ],
        )
        .expect("check rolled-back ref");
        assert_eq!(branch.status.code(), Some(1));
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn branch_task_preflight_rejects_dirty_work_before_creating_a_branch() {
        let (root, git) = initialized_git_repo();
        fs::write(root.join("uncommitted.txt"), "keep me\n").expect("dirty test checkout");

        let error = preflight_repository(&git, "fixture", &root, "feature/fixture")
            .expect_err("dirty worktree must block task creation");

        assert!(error.contains("uncommitted changes"));
        let branch = super::git_for_repository(
            &git,
            &root,
            [
                "show-ref",
                "--verify",
                "--quiet",
                "refs/heads/feature/fixture",
            ],
        )
        .expect("check absent ref");
        assert_eq!(branch.status.code(), Some(1));
        assert!(root.join("uncommitted.txt").is_file());
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn task_branch_inspection_reports_checkout_and_changes_since_base() {
        let (root, git) = initialized_git_repo();
        let branch = "feature/inspect-task";
        let plan = preflight_repository(&git, "fixture", &root, branch)
            .expect("clean repository is safe to branch");
        super::create_branch(&git, &root, branch).expect("create task branch");
        fs::write(root.join("task.txt"), "task work\n").expect("write task change");
        let add =
            super::git_for_repository(&git, &root, ["add", "task.txt"]).expect("stage task change");
        assert!(add.status.success());
        let commit = super::git_for_repository(&git, &root, ["commit", "-m", "task work"])
            .expect("commit task change");
        assert!(commit.status.success());

        let checked_out = super::inspect_task_branch(&git, &root, branch, &plan.base_commit)
            .expect("inspect active task branch");
        assert!(checked_out.exists);
        assert!(checked_out.checked_out);
        assert!(!checked_out.dirty);
        assert_eq!(checked_out.base_ahead, Some(1));
        assert_eq!(checked_out.base_behind, Some(0));

        let switch = super::git_for_repository(&git, &root, ["switch", "main"])
            .expect("return to base branch");
        assert!(switch.status.success());
        fs::write(root.join("uncommitted.txt"), "preserve this work\n")
            .expect("dirty the current non-task branch");
        let not_checked_out = super::inspect_task_branch(&git, &root, branch, &plan.base_commit)
            .expect("inspect inactive task branch");
        assert!(not_checked_out.exists);
        assert!(!not_checked_out.checked_out);
        assert!(not_checked_out.dirty);
        assert_eq!(not_checked_out.current_branch.as_deref(), Some("main"));
        assert_eq!(not_checked_out.base_ahead, Some(1));
        assert_eq!(not_checked_out.base_behind, Some(0));
        assert_eq!(not_checked_out.upstream, None);

        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn task_branch_inspection_reports_cached_upstream_even_when_unchecked_out() {
        let (root, remote, git) = repo_with_bare_remote();
        let branch = "feature/push-test";
        let plan = preflight_repository(&git, "fixture", &root, "feature/unused")
            .expect("base branch remains safe to inspect");
        assert!(
            super::git_for_repository(&git, &root, ["push", "--set-upstream", "origin", branch])
                .expect("publish task branch and configure its upstream")
                .status
                .success()
        );

        // Move only the remote branch forward, then explicitly refresh its
        // tracking ref. A later remote-only advance must not be observed by
        // task inspection because inspection is local and offline.
        let tracking = "refs/remotes/origin/feature/push-test";
        let remote_tip = super::git_for_repository(&git, &root, ["rev-parse", tracking])
            .expect("read initial tracking ref");
        assert!(remote_tip.status.success());
        let remote_tip = String::from_utf8_lossy(&remote_tip.stdout)
            .trim()
            .to_owned();
        let tree = super::git_for_repository(&git, &root, ["rev-parse", "HEAD^{tree}"])
            .expect("read remote tree");
        assert!(tree.status.success());
        let tree = String::from_utf8_lossy(&tree.stdout).trim().to_owned();
        let remote_advance = super::git_for_repository(
            &git,
            &root,
            [
                "commit-tree",
                &tree,
                "-p",
                &remote_tip,
                "-m",
                "remote advance",
            ],
        )
        .expect("create remote-only commit object");
        assert!(remote_advance.status.success());
        let remote_advance = String::from_utf8_lossy(&remote_advance.stdout)
            .trim()
            .to_owned();
        assert!(
            super::git_for_repository(
                &git,
                &root,
                [
                    "push",
                    "origin",
                    &format!("{remote_advance}:refs/heads/feature/push-test"),
                ],
            )
            .expect("advance bare remote branch")
            .status
            .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["fetch", "origin"])
                .expect("refresh test tracking ref")
                .status
                .success()
        );

        assert!(
            super::git_for_repository(&git, &root, ["switch", branch])
                .expect("switch to task branch")
                .status
                .success()
        );
        commit_file(&git, &root, "local.txt", "local advance\n", "local advance");
        commit_file(
            &git,
            &root,
            "local-second.txt",
            "second local advance\n",
            "second local advance",
        );
        let task_tip = super::git_for_repository(&git, &root, ["rev-parse", branch])
            .expect("read task branch tip");
        assert!(task_tip.status.success());
        let task_tip = String::from_utf8_lossy(&task_tip.stdout).trim().to_owned();
        assert!(
            super::git_for_repository(&git, &root, ["switch", "main"])
                .expect("leave task branch unchecked out")
                .status
                .success()
        );

        let cached_tip = super::git_for_repository(&git, &root, ["rev-parse", tracking])
            .expect("read cached tracking ref");
        assert!(cached_tip.status.success());
        let cached_tip = String::from_utf8_lossy(&cached_tip.stdout)
            .trim()
            .to_owned();
        let stale_remote_tip = super::git_for_repository(
            &git,
            &remote,
            [
                "commit-tree",
                &tree,
                "-p",
                &remote_advance,
                "-m",
                "later remote advance",
            ],
        )
        .expect("create an unfetched remote-only commit object");
        assert!(stale_remote_tip.status.success());
        let stale_remote_tip = String::from_utf8_lossy(&stale_remote_tip.stdout)
            .trim()
            .to_owned();
        assert!(
            super::git_for_repository(
                &git,
                &remote,
                [
                    "update-ref",
                    "refs/heads/feature/push-test",
                    &stale_remote_tip,
                ],
            )
            .expect("advance remote without refreshing local tracking state")
            .status
            .success()
        );

        let observation = super::inspect_task_branch(&git, &root, branch, &plan.base_commit)
            .expect("inspect task using cached refs only");
        assert!(observation.exists);
        assert!(!observation.checked_out);
        assert_eq!(
            observation.upstream.as_deref(),
            Some("origin/feature/push-test")
        );
        assert_eq!(observation.upstream_ahead, Some(2));
        assert_eq!(
            observation.upstream_behind,
            Some(1),
            "cached tip {cached_tip}, task tip {task_tip}"
        );
        assert_eq!(
            super::git_for_repository(&git, &root, ["rev-parse", tracking])
                .expect("tracking ref remains cached")
                .stdout
                .as_slice(),
            cached_tip
                .as_bytes()
                .iter()
                .chain(b"\n")
                .copied()
                .collect::<Vec<_>>()
        );
        assert_ne!(cached_tip, stale_remote_tip);
        assert_ne!(task_tip, stale_remote_tip);

        fs::remove_dir_all(root).expect("remove local repository fixture");
        fs::remove_dir_all(remote).expect("remove bare remote fixture");
    }

    #[test]
    fn task_branch_inspection_distinguishes_configured_but_missing_tracking_ref() {
        let (root, git) = initialized_git_repo();
        let branch = "feature/missing-tracking";
        assert!(
            super::git_for_repository(&git, &root, ["branch", branch])
                .expect("create task branch")
                .status
                .success()
        );
        for (key, value) in [
            ("branch.feature/missing-tracking.remote", "origin"),
            (
                "branch.feature/missing-tracking.merge",
                "refs/heads/missing-tracking",
            ),
        ] {
            assert!(
                super::git_for_repository(&git, &root, ["config", key, value])
                    .expect("configure missing upstream")
                    .status
                    .success()
            );
        }

        let observation = super::inspect_task_branch(&git, &root, branch, "HEAD")
            .expect("inspect configured but absent tracking ref");
        assert_eq!(
            observation.upstream.as_deref(),
            Some("origin/missing-tracking")
        );
        assert_eq!(observation.upstream_ahead, None);
        assert_eq!(observation.upstream_behind, None);

        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn task_branch_inspection_reports_missing_ref_and_progress_from_saved_base() {
        let (root, git) = initialized_git_repo();
        let missing = super::inspect_task_branch(&git, &root, "feature/missing-task", "HEAD")
            .expect("a missing task ref is an observable state");
        assert!(!missing.exists);
        assert!(!missing.checked_out);
        assert_eq!(missing.base_ahead, None);

        let branch = "feature/diverged-task";
        let plan = preflight_repository(&git, "fixture", &root, branch)
            .expect("clean repository is safe to branch");
        super::create_branch(&git, &root, branch).expect("create task branch");
        fs::write(root.join("task.txt"), "task commit\n").expect("write task change");
        assert!(
            super::git_for_repository(&git, &root, ["add", "task.txt"])
                .expect("stage task change")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["commit", "-m", "task commit"])
                .expect("commit task change")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["switch", "main"])
                .expect("switch to base")
                .status
                .success()
        );
        fs::write(root.join("base.txt"), "base commit\n").expect("write base change");
        assert!(
            super::git_for_repository(&git, &root, ["add", "base.txt"])
                .expect("stage base change")
                .status
                .success()
        );
        assert!(
            super::git_for_repository(&git, &root, ["commit", "-m", "base commit"])
                .expect("commit base change")
                .status
                .success()
        );

        let observation = super::inspect_task_branch(&git, &root, branch, &plan.base_commit)
            .expect("inspect diverged task branch");
        assert!(observation.exists);
        assert!(!observation.checked_out);
        assert_eq!(observation.base_ahead, Some(1));
        assert_eq!(observation.base_behind, Some(0));
        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn revision_delta_reverses_git_left_right_into_ahead_then_behind() {
        assert_eq!(super::parse_revision_delta("2\t3\n"), Ok((2, 3)));
        assert!(super::parse_revision_delta("2\n").is_err());
        assert!(super::parse_revision_delta("2 three\n").is_err());
    }
}
