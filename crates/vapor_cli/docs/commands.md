# Interactive commands

Run `help` for the command list or `help <COMMAND>` for argument details.
`vapor` without arguments opens the interactive shell. The shell owns source
context and command authority after the app root has been prepared by
Vapor Installer. Host-level direct facades are limited to explicit automation
entrypoints: `source`, `metadata`, `installation`, `cleanup`, `binaries`,
`libraries`, `launch`, `content`, `root`, `snapshot`, `script run`, `task run`,
`provider`, `branch`, and `diagnostics`.

Repository work should live in versioned `tasks/NAME.vapor` files and run via
`vapor task run NAME --workspace PATH`. Each file starts with `task-version 1`;
following lines use Vapor's supported task-step vocabulary against the selected
repository context. Task files do not invoke a shell or arbitrary host commands.
`--dry-run` prints the validated steps without executing them. Use `vapor --startup-script NAME` to enter
the interactive shell, run an app-root startup script, and keep the shell open.
Real Steam uploads and real IDE repair remain manual interactive-shell actions.

## Developer setup inventory and profile

```text
vapor setup inspect [--json]
vapor setup export --output PATH [--portable]
vapor setup restore --profile PATH [--super-workspace PATH]
```

`inspect` reports the current machine's effective roots, sources, tool readiness,
and integrations. The default `export` format is the same host-specific
inventory and contains local paths. `--portable` writes a host-independent
desired-state profile with committed repository/submodule pins and relative
source identities; it excludes dirty file contents, credentials, and machine
paths. It marks Cargo build outputs as non-transferable. `restore` validates
the profile first, clones only missing top-level repositories through
compatible system Git at the declared commits, and initializes and verifies their
submodules. Existing checkout paths are preserved without reset or overwrite.
It then registers the Superworkspace and sources and reconciles the recorded
Developer role and RustRover project settings. Credentials and uncommitted
source edits are never copied from the profile.
Restore currently accepts Developer profiles only; it checks for compatible
system Git, reconciles Vapor-managed tools, then uses that system Git through
Vapor's provider to retrieve source.
When a portable profile records a Rust toolchain pin, restore requires the
active Vapor installation to declare the exact same channel, version, and
date before it creates source paths, clones repositories, or installs tools.
Install the matching Vapor release first if this preflight fails. Other
managed-tool versions are still reconciled under the running release's current
provider policy and any observed differences are reported after restore.

Host-level launches may add `--send-diagnostics` to capture the run into the
app-local diagnostics directory. This is private-test tooling, not public
telemetry, and it is off unless the flag is present. The current build stores
small text diagnostics locally and has a future server-upload seam; it does not
ship diagnostics through an arbitrary registry path or require Git for normal
players.

Vapor-owned entrypoint examples, launched from the independent Vapor home:

```text
bin/x86_64-unknown-linux-gnu/vapor-entrypoint play --send-diagnostics
bin\x86_64-pc-windows-gnullvm\vapor-entrypoint.exe play --send-diagnostics
```

## Vapor client entrypoint

### `client launch [launcher|chooser|studio|shell|installer|ide|cleanup] [-- ARGUMENTS...]`

Launch the locally deployed `vapor-entrypoint` using Vapor home's host-platform
runtime directory. This opens Vapor-owned interfaces without placing an
entrypoint in the Loo-Cast Steam content mount. The default mode is `launcher`;
arguments after `--` are forwarded to the selected mode:

```text
vapor client launch                         # player Launcher
vapor client launch chooser                 # small product chooser
vapor client launch studio -- --workspace /path/to/workspace
vapor client launch launcher                # player-focused Vapor Launcher
vapor client launch play                    # compatibility alias for launcher
vapor client launch shell
vapor client launch installer
vapor client launch ide -- --workspace /path/to/rust/workspace
```

The product chooser opens Launcher, Studio, IDE, Installer, Cleanup, or Shell. Loo-Cast's
Steam Play action runs its default composition through the separately installed
Vapor runtime; the dedicated tools action opens the chooser. Both provide
install guidance if Vapor is absent. The Steam payload does not bundle or update
Vapor. The manifest's default composition seeds first-run selection.

The IDE is a developer-facing Rust workspace editor. It uses the shared Client
service for workspace access and managed checks; it does not replace the
in-game Rhai Script Workbench.

`client launch cleanup` opens Vapor Cleanup directly. The tool picker also
offers it under Setup & Advanced Tools.

The installed CLI resolves its app instance from its own location. When
running a source-built CLI from the managed build cache, set `VAPOR_HOME` to the
local app-instance root first. If the entrypoint is missing, run `client deploy
local` from the source workspace.

To launch a specific installed composition, use `composition launch ID`; the
`launcher` mode opens the player interface and does not launch a game by itself.

## Launch

### `launch --current-workspace`

From a directory inside a Vapor Workspace, discover that workspace by walking up
from the current directory and run its default source configuration with Vapor's
managed Rust toolchain. This is the PWD-sensitive source-run path; it inherits the
launching process environment, including a running Steam client when the game
needs one.

### `launch default`

Launch the persistently selected playable composition through the shared
Vapor Client service. On a fresh install, the default composition resolves the
depot-owned Packagepack, Engine, and Game without Workshop acquisition. User
selections and their installed Workshop content remain under the selected Vapor root.

### `launch selected`

Launch the composition selected in Studio through the same service, without
changing selection. If no playable composition is selected, open Studio and
choose one first.

### `composition list` and `composition <select|install|verify|repair|update|launch> COMPOSITION_ID`

List playable compositions and their install state, or run a lifecycle operation
on one through the shared Client service. The list marks the active composition.
After the service restarts, installation state is shown as `not checked` until
that composition is verified or used. Run `verify` to refresh it. The service
resolves source and Workshop content, dependencies, installation state, and
launch handoff; the CLI does not implement a second content installer.

```text
vapor composition list
vapor composition select default
vapor composition install composition-1
vapor composition verify composition-1
vapor composition repair composition-1
vapor composition update composition-1
vapor composition launch composition-1
```

`launch --current-workspace` remains the separate developer path for running a
workspace's default source configuration with the managed Rust toolchain.

## Journeys

### `journey status`

Show shared Player and Developer quests, prerequisites, completion evidence,
and points. The Launcher and CLI read and update the same progress under Vapor
Home. Install and launch quests are credited from observed composition state or
successful Client operations; Developer tool readiness is credited only from
the installed Developer role snapshot.

### `journey confirm QUEST_ID`

Confirm a learning step that Vapor cannot observe directly. Only quests marked
for explicit confirmation accept this command; operational quests cannot be
manually awarded.

## Diagnostics

### `diagnostics status`

Show the app-local diagnostics directory, latest run directory, metadata file,
run log, active capture state, and requested upload transport state.

### `diagnostics upload [--dry-run]`

Preview or send the current/latest local diagnostics run through the configured
diagnostics transport. The current transport boundary is reserved for a future
Vapor HTTP server and intentionally reports not-configured rather than falling
back to Git or a user-managed registry checkout.

Captured runs are stored under the Vapor home:

```text
data/diagnostics/
  runs/YYYY-MM-DD/<unix_timestamp>-<platform>-<short-random>/
    metadata.toml
    vapor.log
  latest.toml
```

## Provider

### `provider git status`

Show which compatible system Git Vapor found on `PATH`, or the system-wide
package-manager guidance when Git is missing or too old.

Run Git through Vapor's detected system executable. Vapor passes arguments and
standard streams through to that executable, mapping a successful Git exit to
success and a failing exit to a Vapor command failure. Developer setup requires
Git 2.30.0 or newer; Vapor never downloads, builds, activates, upgrades, or
removes it. Installation and removal remain the host package manager's
responsibility.

## Platform SSH requests

### `platform ssh`

Platform access uses a Vapor-managed OpenSSH version and a dedicated key under
the selected Vapor root. It never uses the host's SSH config, agent, or known-hosts
file. Requesting access starts Identity's browser confirmation; the Platform
operator must separately approve the grant. `status` shows the HTTPS-published
host-key fingerprint for an active request so it can be reviewed before pinning.

```text
platform ssh request [--purpose TEXT] [--duration-hours 1..8] [--capability vapor-deploy|vapor-service-control|host-admin ...]
platform ssh status [REQUEST_ID]
platform ssh trust-host --fingerprint SHA256:...
platform ssh connect REQUEST_ID
platform ssh exec REQUEST_ID -- COMMAND [ARG ...]
platform ssh remove-key
```

The request defaults to eight hours and deployment plus service-control
capabilities. `host-admin` must be requested alone. `status` lists only
requests whose local status proof is present. `trust-host` makes no change
unless the supplied fingerprint exactly matches the current HTTPS-published
Platform key. `connect` and `exec` require a currently active, unexpired grant
and a pinned host key. `remove-key` removes this machine's private key and
request proofs only; the server grant remains until expiry or operator
revocation. Set `VAPOR_PLATFORM_URL` only for a trusted HTTPS deployment or a
loopback development server.

## Installation resources

### `cleanup list [--json]`

Print the canonical Vapor-home breakdown and individually selectable generated
data. `--json` emits the same inventory used by Vapor Cleanup. Source, content,
tools, configuration, and state are retained; unclassified folders are shown
for accounting but are never offered for deletion.

### `cleanup inspect ID`

Show one item's exact location, logical size, and consequences without changing
files. It prints the exact command and typed phrase required to remove it.

### `cleanup remove ID --expected-bytes N --confirm "DELETE ID"`

Delete one listed item only when the current byte count still matches the size
reviewed and `--confirm` exactly matches `DELETE ID`. Vapor rescans immediately
before removal and never accepts an arbitrary filesystem path. Build output
warns that the next build must recompile; Cargo caches warn that they must be
fetched again.

```text
vapor cleanup list
vapor cleanup list --json
vapor cleanup inspect sources/Vapor-Client/target
vapor cleanup remove sources/Vapor-Client/target --expected-bytes 123456 --confirm "DELETE sources/Vapor-Client/target"
```

### `installation`

Print the standalone Vapor home discovered from the running executable or
`VAPOR_HOME` environment.

### `binaries`

Print the Vapor-home binary directory that contains the running executable.
In release-mode entrypoint launches this is usually `bin/<target>/`.

### `libraries`

Print the Vapor-home `lib` directory when it exists.

## Derived context

### `metadata [--format human|json]`

Resolve the active source root, nearest content, app-root registration state,
app-local tools, root/workspace policy, optional `[steam]` policy, and
Cargo metadata into one report. Human-readable output is the default. JSON is
the stable machine interface for scripts and agents.

Metadata reporting is best-effort: missing tools, failed Cargo projection, an
unregistered app root, or absent optional Steam policy are reported as
diagnostics instead of hiding the rest of the environment. Commands use the same
resolved model and reject unmet prerequisites before acting.

## Setup

The standalone Vapor Installer implements two separate lifecycles:
`vapor app ...` manages the Vapor application and selected root, while
`vapor setup ...` configures that installed instance's role and development
tools. See [installation and local setup](setup.md). No setup command installs
Vapor into a Steam game directory, and Steam does not remove Vapor.

## Cargo workflows

### `fmt|check|test|build [--project PROJECT]`

Run the selected Cargo operation through app-local Rust/Cargo.
`PROJECT` is `all` or a Cargo workspace name discovered from the active source
root. `[workspace]` sources expose their root Cargo workspace. The Vapor Client
super-repository exposes direct submodules that declare `[workspace]` and
contain `Cargo.toml`. Steam-Delivery policy does not identify a source.

Artifacts go to `output/debug/<project>/<target>` under the selected Vapor root
instead of source trees. Development tooling is provisioned by the standalone
Vapor Installer.
Workspaces that declare `[workspace].binaries` in `Workspace.vapor.toml` can promote
those outputs into `bin/<target>/` through `root build`.

### `clean`

Ask the shared Vapor Client service to remove the active workspace's managed
development build outputs. This clears its Vapor-home `output/debug/<project>`
and the selected workspace's Cargo target root while preserving release outputs,
documentation, installed content, and source files.

### `validate [--project PROJECT]`

For each selected Cargo workspace, run formatting verification, `cargo check`,
tests, strict Clippy, and strict Rustdoc.

## Branch workflows

### `branch status`

Show the current branch, dirty or clean worktree state, configured upstream,
and ahead/behind counts for every repository in Vapor's registered
Superworkspace. The command uses Vapor's system-Git provider and only inspects
repositories in Vapor's declared workspace graph. It does not change branches,
files, remotes, or Git metadata. A repository that is unavailable is reported
without hiding the other repositories.

This is the read-only starting point for Vapor-managed branch workflows.
Permanent and temporary branches are both supported; this command does not
impose a repository-wide branch naming or retention policy.

### `branch list [--repository NAME ...]`

List local branches and cached remote-tracking refs for every registered
repository, or for the explicitly selected repositories. The current local
branch is marked. Remote-tracking refs are only local observations and may be
stale until an explicit `branch refresh`. This command never contacts a remote.

### `branch create --repository NAME --name BRANCH [--from REF]`

Create one local branch at the current commit, or at the selected commit-ish
when `--from` is supplied. Vapor validates the branch name and start point,
does not configure an upstream, and leaves the current checkout unchanged.

### `branch checkout --repository NAME --branch BRANCH`

Switch to an existing local branch in one registered repository. The worktree
must be clean and no Git operation may be in progress. Vapor uses Git's
no-overwrite guard to preserve ignored files that would collide with the
target branch.

### `branch refresh --repository NAME --remote REMOTE`

Explicitly contact one configured remote in one registered repository and
refresh its remote-tracking branch refs. Vapor uses the configured remote
alias, refuses missing or ambiguous fetch URLs and custom `upload-pack`, and
does not expose the resolved URL in command arguments or errors. The refresh
uses an explicit branch-only refspec: it does not fetch tags or submodules,
prune stale tracking refs, write `FETCH_HEAD`, or run automatic maintenance.
It leaves local branches, the current checkout, index, and worktree unchanged.
Ordinary status and task commands remain offline and never refresh implicitly.

### `branch changes [--repository NAME ...]`

Show staged, unstaged, untracked, and conflicted paths across the registered
Superworkspace. Repeat `--repository` to inspect a selected set; omit it to
inspect every declared repository. Staged and unstaged sections include Git's
short diff summary. Paths are escaped so unusual filenames do not create extra
terminal lines. Unavailable repositories are reported individually. This
command is read-only and does not fetch, stage, commit, or contact a remote.

### `branch diff --repository NAME [--staged | --unstaged] [--path PATH ...]`

Show the actual patch for staged and unstaged tracked changes in one registered
repository. With neither selector, both sections are shown; choose one selector
to show only that patch type. Repeat `--path` to narrow the output to literal
repository-relative paths. Absolute paths, parent traversal, and duplicate
paths are refused. External diff drivers and text conversion are disabled so
the command stays read-only and does not execute configured diff helpers.
Terminal control characters in patch contents are escaped before display.
Untracked file contents are omitted; use `branch changes` to find those paths.
No refs, index entries, or working-tree files change, and no remote is
contacted.

### `branch log --repository NAME [--branch BRANCH] [--limit COUNT]`

Show recent commit subjects for the current commit or one existing local branch.
The default limit is 20 and the allowed range is 1–100. Branch selection is
restricted to an exact local branch ref; remote-tracking refs and arbitrary Git
revision expressions are not accepted. Commit subject control characters are
escaped before display. This is a local read-only command: it does not fetch or
contact a remote.

### `branch conflict show --repository NAME --path PATH`

During a merge, show the base, integration-base (`ours`), and task-branch
(`theirs`) versions of one exact unresolved path. Text sides up to 64 KiB are
shown with terminal controls escaped. Binary, oversized, or non-UTF-8 sides
are summarized rather than dumped. It changes no files or index entries.

### `branch conflict resolve --repository NAME --path PATH --choice ours|theirs`

Explicitly replace one unresolved path with the selected merge side and stage
that choice. If the selected side deleted the path, Vapor stages the deletion.
This discards any manual edits to that path, so use it only after reviewing
`branch conflict show`. For a hand-edited resolution, edit the file and run
`branch stage` for that exact conflict path.

### `branch stage --repository NAME --path PATH [--path PATH ...]`

Stage only the explicitly selected repository-relative paths in one registered
repository. Paths are treated literally, and absolute paths, parent traversal,
and duplicate selections are refused. Other staged and unstaged paths are left
alone. During an active merge, staging is allowed only for exact unresolved
conflict paths, so manual conflict resolution can be staged without permitting
unrelated paths into the merge. Review the result with `branch changes` before
committing.

### `branch unstage --repository NAME --path PATH [--path PATH ...]`

Remove only the selected paths from Git's staging area. Their working-tree
contents remain untouched, including newly added files, which return to an
unstaged state. Other staged paths are not changed.

### `branch commit --repository NAME --message MESSAGE --path PATH [--path PATH ...]`

Commit only explicitly selected paths that are already staged and have no
additional unstaged edits. Every selected path must have staged changes, and
untracked files under selected directories must be staged first. Vapor uses
Git's path-limited commit behavior, so staged changes outside the selected
paths remain staged for a later commit. This changes only local history; it
does not push or contact a remote. The configured Git hooks, signing, and
identity remain in effect.

### `branch push preview --repository NAME --remote REMOTE --branch BRANCH`

Contact one explicitly selected remote and preview one branch ref update from
the checked-out local branch. The preview shows the local commit, destination
ref, observed remote tip, commits to send, and whether the working tree has
uncommitted changes. It uses an explicit refspec and a dry-run, rejects
non-fast-forward updates, mirror remotes, and remotes with multiple push URLs,
and does not print the remote URL. Preview requires the remote's single fetch
and push URLs to resolve to the same endpoint, so it can observe and update
one repository without placing a potentially credential-bearing URL in Git's
process arguments. It also refuses configured push options, which could
trigger server-side actions beyond the reviewed ref update. It never pushes
tags or submodule refs. Preview skips the local pre-push hook; the confirmed
push runs that hook once with the user's normal Git configuration. A
successful preview prints a confirmation token. Custom remote upload-pack or
receive-pack commands are refused so read and write operations use the standard
transport for the same endpoint.

### `branch push confirm --repository NAME --remote REMOTE --branch BRANCH --confirm-plan TOKEN`

Recompute and compare the selected push plan, then push only that branch ref.
If the local branch, remote destination, observed remote tip, or push policy
changed since preview, the token is rejected. A lease tied to the observed
remote tip prevents racing another remote update. The push uses the exact
commit object shown in the preview, so a branch moving in the final instant
cannot silently include a later commit. Non-fast-forward changes are never
forced. Git's normal credentials, pre-push hook, and server policy remain
active during the confirmed push. This does not create a pull request or push
any other ref.

### `branch pull preview --repository NAME --remote REMOTE --branch BRANCH`

Fetch exactly one selected remote branch into its remote-tracking ref and show
the commits that a fast-forward would receive. The requested local branch must
already be checked out, with a clean index and worktree. Vapor refuses detached
HEAD, unfinished Git operations, divergent history, multiple fetch URLs, and
custom upload-pack or custom remote-helper transports. The preview does not
change the local branch, index, or worktree; it does update only the selected
remote-tracking ref, without fetching tags, pruning, recursing into
submodules, or updating `FETCH_HEAD`.

### `branch pull confirm --repository NAME --remote REMOTE --branch BRANCH --confirm-plan TOKEN`

Fetch the same one remote branch again, rebuild the preview, and fast-forward
only if the plan token still matches. If the branch, either commit, or remote
endpoint moved since preview, the operation stops without changing local
history. Vapor never rebases, creates a merge commit, resets local edits, or
updates another local branch.

### `branch task list`

List Vapor task records saved under the selected root. Each task connects a
human-readable work ID to the explicitly selected Superworkspace repositories,
their local branch, and the base branch/commit used to start it. The record is
local to this Vapor installation and uses Superworkspace-relative repository
names, so it contains no machine-specific absolute paths.

### `branch task show ID`

Compare a saved task with the current registered workspace. For each linked
repository, Vapor reports whether the saved local branch and repository still
exist, whether it is checked out, the current worktree's clean or dirty state,
and how far it has moved ahead of or behind the recorded base commit. It also
shows the saved branch's configured upstream and compares it with the local
tracking ref, even when that branch is not checked out. These cached counts
may be stale until you explicitly run `branch refresh`; a missing tracking ref
is shown separately from a branch with no configured upstream. Task inspection
is read-only and does not contact a remote or alter branch, worktree, or task
state.

### `branch task checkout ID --repository NAME`

Return to the existing local branch linked to one saved task. The worktree
must be clean, and no Git operation may be in progress. Vapor never creates a
missing branch, fetches, or pushes. Git's no-overwrite-ignored-files check
protects ignored local files; the command refuses if switching would replace
one. If the task branch is already checked out, the command is a no-op.

### `branch task preview ID [--repository NAME ...] [--strategy merge|ff-only]`

Preview local integration for the branches saved in one Vapor task. With no
`--repository`, Vapor previews every linked repository; repeated
`--repository` values select a subset of those saved links. It reports whether
each task branch is already integrated, can fast-forward, needs a merge
commit, has conflicts, or is blocked. The default `merge` strategy uses a fast-forward when
possible and allows a merge commit for clean divergence. `ff-only` refuses
divergent history. A successful preview prints a confirmation token that
fingerprints the task, selection, strategy, branch tips, and checkout state.
Preview does not change refs, the index, or the working tree, and does not
contact a remote. A divergent merge preview requires Git 2.38 or newer; the
overall system-Git minimum remains 2.30, and fast-forward previews still work
on older supported Git versions. Git may write unreachable tree objects while
preflighting a divergent merge.

### `branch task integrate ID --confirm-plan TOKEN [--repository NAME ...] [--strategy merge|ff-only]`

Integrate only the local branches recorded by the selected Vapor task, into
their recorded base branches. Vapor preflights every selected repository
before it changes any checkout: worktrees must be clean, task and target refs
must exist, no other Git operation may be in progress, and divergent merges
are classified with Git's merge-tree check. On explicit integration, Vapor
switches clean checkouts to their recorded target branches and leaves them
there. Already-integrated branches are skipped. The task branches are kept;
this command does not delete branches, fetch, push, or contact remotes.
Pass the token from the matching preview using `--confirm-plan`. Vapor
recomputes the full preview and refuses without changing any repository if
the token no longer matches. Branch switching also refuses to overwrite
ignored local files.

A conflict-bearing integration can be confirmed only for one selected
repository. Vapor starts the merge and leaves Git's normal merge state active
so you can inspect it with `branch conflict show`, select a side with
`branch conflict resolve`, or edit and stage the path manually. Finish with
`branch task continue ID --repository NAME` or discard the attempt with
`branch task abort ID --repository NAME`. Multi-repository integrations remain
conflict-free-only.

### `branch task continue ID --repository NAME`

Finish a conflict-bearing merge started for this saved task and repository.
Vapor verifies the current merge source and target still match the saved task,
requires all conflict paths to be resolved, and commits with Git's prepared
merge message. Git's normal hooks and signing remain active.

### `branch task abort ID --repository NAME`

Abort a conflict-bearing merge started for this saved task and repository.
Vapor checks that the active merge matches the saved task before asking Git to
restore the pre-merge state. The task branch is retained.

Multi-repository integration is not transactional across repositories. Vapor
preflights the entire selection first, then integrates repositories one by
one. If Git or the filesystem fails unexpectedly during application, Vapor
reports completed repositories and stops; inspect local status before retrying.

### `branch task start ID --repository NAME [--repository NAME ...] [--title TEXT] [--branch NAME] [--lifetime temporary|persistent]`

Start a linked task by creating the same local branch in each explicitly named
repository. Repository names are exactly those printed by `branch status`; no
other checkout is considered. Before changing Git state, Vapor verifies every
selected repository is clean, has a commit, and does not already have the
branch. If a later branch creation or task-record write fails, Vapor attempts
to restore the earlier checkouts and remove only branches it created, and
reports any rollback that needs inspection. Existing dirty work is never
stashed or overwritten.

The task ID is recorded separately from the branch name. The default branch
name is the ID; `--branch` can provide a Git-valid name such as
`feature/renderer-cleanup`. `--lifetime` is Vapor's retention intent only; it
does not prevent normal Git operations or automatically delete a branch.

Starting a task changes Git checkout state in the selected repositories. Run
`branch status` first, select repositories explicitly, and commit or stash
uncommitted work before starting.

### `branch task attach ID --repository NAME --branch BRANCH --base BASE [--title TEXT] [--lifetime temporary|persistent]`

Connect an existing local branch to a Vapor task without creating, deleting,
or switching Git refs. `--base` explicitly records the local integration
target and the commit it currently points to. Run this once per repository;
later attachments extend the same task while preserving its original title
and retention intent. The command records repository-relative task metadata
under the selected root. It does not merge or contact remotes.

## Source session

### `source init basic-content PATH --organization ORG --name NAME [--app-id APPID]`

Create a new source workspace with a basic engine, game, and packagepack. The
target path must be empty or absent. The generated workspace includes the
managed toolchain pin and Cargo-root `[[project]]` entries. Its nested
`[workspace].projects` content registry includes all three roles, while only
the code-bearing Engine and Game are Cargo packages; Packagepack is metadata
only.

If `--app-id` is omitted, Vapor uses the installed app's `[steam].app-id`.
After creation, Vapor opens the new source root.

First local proof:

```text
content validate
content deploy ORG/NAME/NAME-packagepack --select
```

First Workshop publication should create dependencies before the packagepack:

```text
content create ORG/NAME/NAME-engine --account ACCOUNT --yes
source repair --write
content create ORG/NAME/NAME-game --account ACCOUNT --yes
source repair --write
content create ORG/NAME/NAME-packagepack --account ACCOUNT --yes
```

### `source status`

Report whether a source is open, the active source identity and cursor, and the
number of indexed sources.

### `source open SOURCE`

Open a Vapor source root by registered name or path. A path is resolved,
validated, added to the app-local source registry, and persisted as the active
source for later shell launches. If a registered short name or identity maps to
multiple local roots, Vapor reports each matching path and requires an explicit
path instead of silently choosing one.

The active source must be outside the installed app root. Once opened,
source-backed workflows are confined to that source root.

### `source close`

Close the active source and return the shell to its app-only state. Setup,
source-registry, metadata, and installation-inspection commands remain
available; source-backed Cargo/content workflows wait for another
`source open`.

### `source list`

List source roots registered under the current app root.

### `source add [PATH]`

Validate and register a source root. `PATH` defaults to the process directory
used to start Vapor. Registration does not open the source; use
`source open NAME` or `source open PATH` for that.

### `source remove SOURCE`

Remove a registered source by local name or fully qualified identity. If the
removed source is active, run `source close` or `source open` another source
before source workflows.

### `source sync`

Reserved for controlled source-provider synchronization. The current
implementation reports the active source and explains that no synchronization
is applied yet.

### `source repair [--write]`

Inspect source registry state and safe source metadata repairs. Without
`--write`, this is read-only. With `--write`, Vapor updates dependency
`workshop-id` fields it can derive from sibling content artifacts'
`published-file-id` values.

This is meant for the first Workshop publication loop: after creating an engine
or game item, run `source repair --write` so packagepack/game dependency
metadata carries the newly assigned Workshop IDs before dependent items are
created or published.

## Documentation

### `docs build|publish|path|open [TOPIC]`

Build Rustdoc for discovered Cargo workspaces into the installed `docs/` tree,
publish the curated Vapor documentation site to the configured Vapor Docs
server, print a generated document path, or open it asynchronously. Publishing
uses `VAPOR_DOCS_ADMIN_TOKEN` from the Client service environment and the
`VAPOR_DOCS_BASE_URL` setting (default `https://vapor.ghf-studios.site/docs`).
It is an explicit operation and is not part of local deployment.

## IDE setup

### `ide status`

Inspect project-local RustRover/JetBrains settings for the active source root.
This is read-only. It reports the selected source root, `.idea` directory,
app-local Rust/Cargo bin directory, Rust standard-library source
status, and the state of the files Vapor manages.

### `ide repair [--dry-run]`

Reconcile RustRover through Vapor Core's shared Superworkspace plan.
`ide status` inspects it; `ide repair --dry-run` reports changes without
applying them; and `ide repair` applies the same plan. Core updates
`.idea/workspace.xml`, `.idea/vcs.xml`, and Vapor-owned run configurations
while preserving unrelated JetBrains state. It removes the obsolete generated
`.idea/cargoProjects.xml` and `.idea/rust.xml` files after reconciliation.

## Application and depot workflows

### `root build [--project PROJECT] [--release] [--target TARGET]... [--release-targets] [--host-only]`

Build Cargo workspaces into generated outputs under
`output/debug/<project>/<target>/`, or `output/release/<project>/<target>/`
with `--release`.
Without `--project`, the command builds only installable workspaces, meaning
workspaces that declare at least one `[workspace].binaries` entry. When
`[runtime].targets` is declared,
omitting target flags builds that full runtime matrix by default. Repeat
`--target` to build an explicit custom subset, such as only Windows GNU/LLVM.
Use `--project NAME` to build one declared workspace, including a non-installable
workspace; without it, `root build` retains the default of building every
installable workspace. The project name must match a workspace declared in the
Vapor workspace manifest.
`--release` selects Cargo's optimized profile and may be built locally or in a
hosted workflow. Building creates local artifacts; it does not authorize
publication. SteamPipe and Workshop uploads remain restricted to the designated
GitHub Actions Steam publishing job.
For `root publish --dry-run`, staging reuses already built outputs; it does not
compile them.

`root build` does not refresh installed app binaries, docs, Vapor scripts, or
launch scripts. Use `root deploy` to promote already-built app outputs into the
active app root, or `root stage-standalone` to assemble a separate Vapor-only
release root under the selected root without changing the active installation.

## Build snapshots

### `snapshot prepare-local --max-index-bytes N --max-entries N --max-file-bytes N --max-path-bytes N --max-compressed-bytes N`

Build every workspace and profile in the checked-in snapshot recipe for the
native target supported by the installed Vapor toolchain, then write one
deterministic unsigned archive under the canonical Vapor root. The source
recipe, registered Superworkspace, Cargo roots, host, target, and output
directory are inferred by Vapor; callers cannot select an alternate tree.
Every resource ceiling is required because final limits must come from
measured candidate size and restore capacity. The archive is local diagnostic
output: this command does not sign it, publish it, activate it, or change the
currently selected Cargo target tree. A successful run keeps only the newest
completed local candidate for that host/target; it replaces older candidates
only after the new archive is fully written and synced. Ordinary builds remain
available without a candidate.

```text
vapor snapshot prepare-local \
  --max-index-bytes N \
  --max-entries N \
  --max-file-bytes N \
  --max-path-bytes N \
  --max-compressed-bytes N
```

`--release-targets` is an explicit spelling of the manifest target-matrix
default; it does not select Cargo's release profile. Use `--host-only` for a
local smoke pass that builds only Cargo's host target. Do not combine `--target`,
`--release-targets`, and `--host-only`.

### `root deploy [--skip-docs] [--target TARGET]... [--release-targets] [--host-only]`

Promote already-built application binaries and Vapor-owned support assets into
the local Vapor home. This is a local install/deploy operation, not a Steam
upload. It is restricted to the Vapor standalone source root; use
`content deploy` for authored Engine/Game products. Rust toolchain requirements
apply because it promotes Cargo outputs.

### `root candidate --version VERSION [--submit]`

Build both Linux GNU and Windows GNU LLVM release targets through `root build
--release`, then reuse standalone staging and archive packaging to produce an
**unsigned** local candidate. Before building, the selected Client source and
all recursive submodules must be clean, committed, initialized, and at their
recorded gitlinks. Source identity is checked again after compilation and
packaging. The canonical Vapor workspace toolchain pin is recorded as provenance.

Pass the exact release version, for example
`root candidate --version 0.5.0-pre-alpha-0.1.7`. It must follow the existing
`0.5.0-pre-alpha-N.N.N` policy. The generic app version `0.5.0` does not identify
the next release; this operation never queries a server to choose a version.

The candidate directory is inside the selected Vapor root's `output/candidates/`
area. It contains `candidate.json`, `vapor-linux.tar.gz`, and
`vapor-windows.tar.gz`. The command prints its path, version, commit, and archive
SHA-256 digests. The default operation works locally without GitHub credentials.

`--submit` explicitly uploads the candidate and requests protected hosted
verification/signing and native Linux/Windows lifecycle gates. It does not
publish.
It requires authenticated GitHub CLI (`gh`) contents-write and actions-write
access to `GHF-Studios/Vapor-Client`, and the source commit must already be pushed.
It creates or resumes an exact candidate draft tagged `vapor-candidate-CANDIDATE_ID`,
uploads only the three fixed assets, and dispatches `vapor-stable-release.yml`
from `main` with `validation=validate-candidate` and the exact `candidate_tag`.
An existing published release, unrelated draft identity, or unexpected assets
is refused. Successful validation retains one signed candidate artifact for 30
days. Review the completed native gates before publishing.

### `root publish-candidate --candidate-tag TAG --validation-run-id RUN_ID`

Explicitly request stable publication of a signed candidate from a successful
hosted validation run. This dispatches `vapor-stable-release.yml` from protected
`main`; the publish operation verifies that the named run completed successfully
from this workflow on `main`, retrieves the candidate-bound artifact, verifies
both release signatures and archive digests against `candidate.json`, then calls
the protected publisher. It never rebuilds or signs new bytes. The validation
artifact must still be within its 30-day retention period.

### `root candidate --submit-existing DIRECTORY`

Revalidate and submit an existing local candidate without compiling or staging.
Use the same clean selected source revision and canonical toolchain pin that
created it. The command regenerates its manifest using trusted helpers from the
selected source and compares the complete manifest before uploading. The
candidate must remain inside this Vapor root's output area. Authentication,
upload, or dispatch failures preserve it and print this resumable command.

### `root stage-standalone [--target TARGET]... [--release-targets] [--host-only]`

Copy already-built release outputs into a fresh standalone Vapor app root at
the inferred Vapor output root at `standalone/release`. Inside an active Vapor
session, the output and Vapor root come from the selected installation;
from a source checkout without an App Instance, Vapor uses its canonical
per-user product layout. The stage contains selected runtime binaries,
required runtime libraries, Vapor launch scripts, tools, the Vapor-only app
manifest, and the canonical Vapor workspace toolchain pin. It does not write
to the active app root or invoke Cargo. Re-run it to replace the previous
standalone stage. Pass this directory to `root package-standalone` to create a
release archive.

When `[runtime].targets` is declared, omitting target flags stages that
full runtime matrix by default. Use `--target` for a deliberate subset or
`--host-only` for a local staging pass.

### `root package-standalone --source-root SOURCE --stage-root STAGE --platform PLATFORM --version VERSION --output ARCHIVE`

Create a deterministic standalone Vapor release archive from a staged app.
The platform is explicit (`linux-x86_64` or `windows-x86_64`), so the same task
can package either target from Linux or Windows. It validates the required
runtime files, product manifest, and Vapor home marker, rejects unsafe or
incomplete staged inputs, refuses to overwrite an existing output, and prints
the archive size and SHA-256 digest. It does not build, sign, publish, activate,
or deploy the package. Native install and ABI checks remain separate release
gates.

### `root package-release-candidate --source-root SOURCE --linux-stage-root LINUX --windows-stage-root WINDOWS --platform-source-root PLATFORM --openssh-root OPENSSH --output-dir OUTPUT --bootstrap-version VERSION --bootstrap-version VERSION`

Package the already-built Linux and Windows stages into one unsigned candidate.
The two stage roots must be independent and contain only their matching runtime
target. Vapor chooses the next pre-alpha version from the two signed bootstrap
versions, assembles both standalone archives, and adds the prepared OpenSSH
payloads and trusted release helpers to a fresh output directory. It does not
build, sign, publish, install, or deploy. ABI checks, native smoke tests,
hosted signing, and publication remain separate operations.

### `root package [--target TARGET]... [--release-targets] [--host-only]`

Build and refresh the local Steam app root using Cargo's optimized release
profile, assemble the clean allowlisted
split-depot app payload, and smoke-check the staged package without invoking
SteamCMD. The default root payload is runtime-only: the common depot carries
`App.vapor.toml`, `docs/`, app scripts, packaged examples, and the shared
default App manifests/assets; platform depots carry selected `bin/<target>/`
application binaries, the target-matching default Packagepack binary, and
`bin/vapor-launch.*` scripts.

### `root publish [--account ACCOUNT] [--branch BRANCH] [--target TARGET]... [--release-targets] [--host-only] [--dry-run] [--yes]`

Stage the selected application source root's manifest-declared content, produce
a review fingerprint and SteamPipe app/depot VDFs, and optionally upload the
reviewed payload. This operation does not build Vapor binaries. The selected
application must own its Steam app/depot policy; Vapor Client does not.

Use `--dry-run` to review the stage and generated VDFs without uploading. A real
upload requires `--account` and `--yes`; it re-stages the product source and
rejects the upload if the payload differs from the reviewed fingerprint. Use
the full product target matrix for release publication. Vapor runtime and all
Vapor-owned mutable state remain under Vapor home.
## Content workflows

### `content status`

Report the nearest typed content node under the source cursor and print the
Vapor-home content layout used for installed artifact roots, cache, and generated
state. Packagepacks, Enginepacks, Gamepacks, and Modpacks are content
artifacts, not application depot roots.

### `content list`

Refresh the shared Vapor Client catalog and show authored workspace content,
downloaded Library items, and installed content from the same read model. A
child directory is source content only when the active workspace registers it
under `[[workspace.projects]]` and the child role manifest declares a content
identity. Incomplete or failed catalog refreshes are reported as errors instead
of being shown as an empty Library.

### `content validate [ARTIFACT]`

Validate source content metadata, required composition/dependency references,
conflicts, and Workshop publication intent through the shared service. Omit
`ARTIFACT` to validate every registered source artifact.

### `content build [--target TARGET]... [--release-targets] [--host-only]`

Build the active content workspace through app-local Cargo. This uses the same
development tooling preflight as other Cargo workflows and writes build output
under Vapor home. When `[workspace.runtime].targets` is declared, omitting
target flags builds that full matrix by default. Use `--target` to build an
explicit custom subset such as only `x86_64-pc-windows-gnullvm`. Use
`--host-only` for a local host build.

### `content deploy ARTIFACT [--select] [--target TARGET]... [--release-targets] [--host-only]`

Install the selected source artifact into the app-owned installed-content tree
through Vapor Client. The service builds the selected artifact and its required
source dependencies as part of installation. Declared `binaries` and
`libraries` are copied from app-local Cargo output into each deployed artifact root under
`bin/<target>/` and `lib/<target>/`. This is local-only: it does not create,
publish, delete, subscribe to, or upload Workshop items.

Use `--select` when deploying a packagepack that should become the active
playable packagepack. When `[workspace.runtime].targets` is declared, omitting
target flags deploys the full matrix. Use `--host-only` for quick local
iteration on the current machine.

### `content package ARTIFACT [--target TARGET]... [--release-targets] [--host-only] [--dry-run]`

Build the complete source workspace through the managed toolchain, then stage
one deployable artifact root under `output/content/packages/` through the
shared Client service. Vapor writes a resolved deployed role manifest,
fingerprints the staged root, and records a receipt. Declared `binaries` and
`libraries` are copied from app-local Cargo output into `bin/<target>/` and
`lib/<target>/`; the deployed manifest records their staged filenames in
target-specific `runtime` entries. When
`[workspace.runtime].targets` is declared, omitting target flags stages that
full matrix into one package root. Repeat `--target` for an intentional custom
subset, or use `--host-only` for a local host-only package.

Release Workshop packages should be single logical artifact roots that contain
every shipped runtime target, for example Linux and Windows GNU/LLVM side by side.
Do not create separate Workshop items, app roots, or publication branches just
to split operating systems. Runtime selection happens when Vapor installs or
launches content by choosing the matching `bin/<target>/` and `lib/<target>/`
payload.

`--dry-run` still builds the workspace and computes the intended artifact path
and deployed-artifact fingerprint without writing package files.

### `content acquire ARTIFACT_OR_WORKSHOP_ID`

Acquire a local authored artifact into the Library cache, or acquire a numeric
Steam Workshop item through the shared Vapor Client service and Steamworks.

### `content subscribe PUBLISHED_FILE_ID`

Subscribe to the Steam Workshop item and request it for the Library through the
shared service. Steam subscription state remains distinct from local Library
availability and composition membership.

### `content download ARTIFACT_OR_WORKSHOP_ID...`

Download Workshop PublishedFileIds through the shared service. Cache authored
local artifacts through its typed Library operation; keep authored selectors
and Workshop IDs in separate commands.

### `content install ARTIFACT_OR_WORKSHOP_ID [--account ACCOUNT]`

Run installation through the shared Client service. When this shell has a source
workspace open, it is passed as operation context; otherwise install resolves
from Vapor's cache and provider sources. Required dependencies are installed
with the target.

If the selector matches a root content seed or numeric PublishedFileId and no
cache exists, Vapor downloads it through SteamCMD before installing. Use
`--account ACCOUNT` for private/unreleased Workshop access.

### `content update [ARTIFACT_OR_WORKSHOP_ID]`

Update one installed item, or every installed item when omitted, through the
shared Client service, using the current source workspace when available.

### `content verify [ARTIFACT_OR_WORKSHOP_ID]`

Verify installed artifacts through the shared Client service. Omit the target
to verify everything in the installed-content index.

### `content selected`

Print the Packagepack root of the currently selected playable composition.
This reads the same persistent composition state used by Studio and Play.

### `content select ARTIFACT_OR_WORKSHOP_ID`

Set the active composition's Packagepack root to an installed Packagepack.
Studio and `launch selected` use this same persistent composition choice.

### `content deselect`

Clear the active composition's Packagepack root.

### `content repair [ARTIFACT_OR_WORKSHOP_ID]`

Verify installed content, quarantine corrupted artifact roots under
`content/quarantine/`, and reinstall from the current source workspace or
Vapor's cache when available. Omit the target to repair all installed items.

### `content disable ARTIFACT_OR_WORKSHOP_ID`

Move installed content to `content/disabled/` and update the content index
without deleting its artifact root.

### `content enable ARTIFACT_OR_WORKSHOP_ID`

Move disabled content back to `content/installed/` and update the content
index.

### `content uninstall ARTIFACT_OR_WORKSHOP_ID`

Remove installed or disabled artifact roots through the shared Client service.
Direct mutations that would invalidate a composition's resolved graph are
rejected; use that composition's install, update, or repair workflow instead.

### `content create ARTIFACT [--target TARGET]... [--release-targets] [--host-only] [--dry-run] [--account ACCOUNT] [--yes]`

Stage a service-owned Workshop review for a new item, or publish that reviewed
package after explicit confirmation. A dry-run shows the package identity,
target matrix, fingerprint, files, and dependencies without uploading. Real
item creation is a Steam authority-changing action and must be typed manually
in the interactive shell. When `[workspace.runtime].targets` is declared,
creation uses that matrix by default. Real creation rejects `--target` and
`--host-only` and requires the declared matrix to contain Linux and Windows
targets. It validates and builds that matrix before packaging and upload. Real
creation preflight requires root-managed Rust/Cargo, cross-build tooling, and
SteamCMD. Repeat `--target` or use `--host-only` only for dry-run previews.

### `content publish ARTIFACT... [--target TARGET]... [--release-targets] [--host-only] [--dry-run] [--account ACCOUNT] [--change-note TEXT] [--yes]`

Stage a service-owned review for one artifact or preview a multi-artifact
provider batch. A single-artifact dry-run shows the package identity, target
matrix, fingerprint, files, and dependencies without uploading. Multi-artifact
publication remains one provider batch transaction. A real upload requires
`--account ACCOUNT`, `--yes`, existing PublishedFileIds in the artifacts' role
manifests, and must be typed manually in the interactive shell. When
`[workspace.runtime].targets` is declared,
publishing packages that matrix by default. Real publication rejects `--target`
and `--host-only` and requires the declared matrix to contain Linux and Windows
targets. It validates and builds that matrix before packaging and upload.
Real publication preflight requires root-managed Rust/Cargo, cross-build tooling,
and SteamCMD. An artifact ID may omit its version only when it identifies one
source project in the open workspace; use `ID@VERSION` when the ID has multiple
versions. Repeat `--target` or use `--host-only` only for dry-run previews.

The intended release path is plain `content publish ...`: one Workshop item
update per artifact, with all supported platform binaries and libraries inside
that item. Steam Workshop beta-branch versioning is reserved for app-branch
compatibility ranges, not for Linux-vs-Windows payload splitting.

### `content delete WORKSHOP_ID [--dry-run] [--yes]`

Preview or delete one exact PublishedFileId through the authenticated SteamUGC
client. Real deletion requires `--yes` and removes the published item for
subscribers; it does not delete local source manifests.

## Scripts

### `script run NAME [--dry-run]`

Read `resources/vapor/vapor-scripts/NAME.vapor` and execute each non-comment
line through this same command parser. Source scripts are preferred when a
source is open; app-root scripts under the installed app's
`resources/vapor/vapor-scripts/` are used as a fallback.
`--dry-run` prints the commands without executing them.

Scripts stop on error and cannot recursively invoke scripts, exit the host REPL,
perform real publishes, delete Workshop items, send diagnostics, or apply IDE
repairs. Scripts may run status inspection and Workshop download/install
operations, including account-backed SteamCMD acquisition when a private or
unreleased item requires visible Steam authentication.

## Repository tasks

### `task run NAME [--workspace PATH] [--dry-run]`

Read `tasks/NAME.vapor` from the open workspace or the explicitly selected
`--workspace` root, open that workspace for the duration of the operation, and
execute its Vapor commands in order. Tasks stop on their first error and cannot
invoke another task or script. This is the versioned recipe interface for
local developers and hosted Actions entrypoints alike.

## Session control

### `exit`

Exit the shell. `quit` is an alias. Ctrl-D also exits; Ctrl-C cancels the
current input line.
