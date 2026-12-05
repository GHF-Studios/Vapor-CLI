# Interactive commands

Run `help` for the command list or `help <COMMAND>` for argument details.
`vapor` without arguments opens the interactive shell. The shell owns source
context and command authority after the app root has been prepared by
Vapor Installer. Host-level direct facades are limited to explicit automation
entrypoints: `source`, `metadata`, `installation`, `cleanup`, `binaries`,
`libraries`, `launch`, `content`, `root`, `snapshot`, `script run`, `provider`,
`actions`, and `diagnostics`.

Repeatable automation should live in
`resources/vapor/vapor-scripts/NAME.vapor` and run through `vapor script run
NAME`, which executes the same command grammar against a Vapor shell session
state. Use `vapor --startup-script NAME` to enter the interactive shell, run a
source or app-root script, and keep the shell open.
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
It then registers the Superworkspace and sources, reconciles the recorded
Developer role and RustRover project settings, and reports host-specific runner
reauthorization separately. GitHub credentials, runner credentials, and
uncommitted source edits are never copied from the profile.
Restore currently accepts Developer profiles only; it checks for compatible
system Git, reconciles Vapor-managed tools, then uses that system Git through
Vapor's provider to retrieve source.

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
selections and their installed Workshop content remain in Vapor User Data.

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

## GitHub Actions runner bridge

### `actions authorize`

Start GitHub Device Flow for the private Vapor Actions Bridge App. Enter the
one-time code at the displayed GitHub URL. The rotating refresh token is stored
under Vapor User Data (`integrations/github-actions/authorization.json`); on
Windows it is protected with the current user's DPAPI key, and on Linux the
directory and file are owner-only. No token is printed.

### `actions status`

Report local authorization state, this device's runner lifecycle, and (when
authorized) registered runners for `GHF-Studios/Vapor-Client`.

### `actions forget`

Remove the local refresh token only. It does not revoke the GitHub App
installation or remove any runner registered with GitHub. Remove the local
runner before forgetting authorization if the runner has been registered.

### `actions install-runner`

Download the pinned GitHub Actions runner v2.338.2 for this Linux x64 or
Windows x64 host, verify its published SHA-256, safely extract it, and stage it
under `integrations/github-actions/tools/runner`. This does not register or
start the runner.

### `actions enable-runner`

Register this device with the repository-scoped Vapor Actions Bridge and start
the runner as a per-user background service/task. Linux uses systemd's user
manager; Windows uses a current-user logon task. No administrator service is
installed. The listener remains available while that user session is active.

### `actions disable-runner`

Stop and disable the per-user listener while retaining its repository
registration, configuration, and runner files for a later enable.

### `actions remove-runner`

Stop the listener, unregister this exact device from the repository, and remove
the isolated runner directory and Vapor runner-state file. Developer tools,
source checkouts, Cargo targets, and GitHub authorization are retained.

## Platform SSH requests

### `platform ssh`

Platform access uses a Vapor-managed OpenSSH version and a dedicated key under
Vapor User Data. It never uses the host's SSH config, agent, or known-hosts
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
app-local tools, root/workspace policy, optional `[root.steam]` policy, and
Cargo metadata into one report. Human-readable output is the default. JSON is
the stable machine interface for scripts and agents.

Metadata reporting is best-effort: missing tools, failed Cargo projection, an
unregistered app root, or absent optional Steam policy are reported as
diagnostics instead of hiding the rest of the environment. Commands use the same
resolved model and reject unmet prerequisites before acting.

## Setup

Vapor installation and role changes are owned by the standalone Vapor
Installer. See [installation and local setup](setup.md). No setup command
installs Vapor into a Steam game directory, and Steam does not remove Vapor.

## Cargo workflows

### `fmt|check|test|build [--project PROJECT]`

Run the selected Cargo operation through app-local Rust/Cargo.
`PROJECT` is `all` or a Cargo workspace name discovered from the active source
root. `[workspace]` sources expose their root Cargo workspace. `[root]` sources
expose direct submodules that declare `[workspace]` and contain `Cargo.toml`.

Artifacts go to `output/dev/<project>` inside Vapor home instead of source
trees. Development tooling is provisioned by the standalone Vapor Installer.
Workspaces that declare `[workspace].binaries` in `Workspace.vapor.toml` can promote
those outputs into `bin/<target>/` through `root build`.

### `clean`

Ask the shared Vapor Client service to remove the active workspace's managed
development build outputs. This clears its Vapor-home `output/dev/<project>`
and user-data development target roots while preserving release outputs,
documentation, installed content, and source files.

### `validate [--project PROJECT]`

For each selected Cargo workspace, run formatting verification, `cargo check`,
tests, strict Clippy, and strict Rustdoc.

## Source session

### `source init basic-content PATH --organization ORG --name NAME [--app-id APPID]`

Create a new source workspace with a basic engine, game, and packagepack. The
target path must be empty or absent. The generated workspace includes the
managed toolchain pin and Cargo-root `[[project]]` entries. Its nested
`[workspace].projects` content registry includes all three roles, while only
the code-bearing Engine and Game are Cargo packages; Packagepack is metadata
only.

If `--app-id` is omitted, Vapor uses the installed app's `[root.steam].app-id`.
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

Build Cargo workspaces into app-root build outputs under
`output/dev/<project>/`, or `output/release/<project>/` with `--release`.
Without `--project`, the command builds only installable workspaces, meaning
workspaces that declare at least one `[workspace].binaries` entry. When
`[root.runtime].targets` is declared,
omitting target flags builds that full runtime matrix by default. Repeat
`--target` to build an explicit custom subset, such as only Windows GNU/LLVM.
Use `--project NAME` to build one declared workspace, including a non-installable
workspace; without it, `root build` retains the default of building every
installable workspace. The project name must match a workspace declared in the
Vapor workspace manifest.
`--release` selects Cargo's optimized profile and is accepted only in Vapor's
designated GitHub Actions distribution job. Local work uses the single `dev`
profile. The distribution job sets `VAPOR_DISTRIBUTION_JOB=steam-release-v1`.
For `root publish --dry-run`, staging reuses already built outputs; it does not
create release binaries locally.

`root build` does not refresh installed app binaries, docs, Vapor scripts, or
launch scripts. Use `root deploy` to promote already-built app outputs into the
active app root, or `root stage-standalone` to assemble a separate Vapor-only
release root under Vapor User Data without changing the active installation.

## Build snapshots

### `snapshot prepare-local --max-index-bytes N --max-entries N --max-file-bytes N --max-path-bytes N --max-compressed-bytes N`

Build every workspace and profile in the checked-in snapshot recipe for the
native target supported by the installed Vapor toolchain, then write one
deterministic unsigned archive under canonical Vapor User Data. The source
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

### `root stage-standalone [--target TARGET]... [--release-targets] [--host-only]`

Copy already-built release outputs into a fresh standalone Vapor app root at
the inferred Vapor output root at `standalone/release`. Inside an active Vapor
session, the output and User Data roots come from the selected installation;
from a source checkout without an App Instance, Vapor uses its canonical
per-user product layout. The stage contains selected runtime binaries,
required runtime libraries, Vapor launch scripts, tools, the Vapor-only app
manifest, and the canonical Vapor workspace toolchain pin. It does not write
to the active app root or invoke Cargo. Re-run it to replace the previous
standalone stage. Pass this directory to
`release/package-vapor-standalone-archive.sh` to create a release archive.

When `[root.runtime].targets` is declared, omitting target flags stages that
full runtime matrix by default. Use `--target` for a deliberate subset or
`--host-only` for a local staging pass.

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
creation preflight requires Vapor User Data Rust/Cargo, cross-build tooling, and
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
Real publication preflight requires Vapor User Data Rust/Cargo, cross-build tooling,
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

## Session control

### `exit`

Exit the shell. `quit` is an alias. Ctrl-D also exits; Ctrl-C cancels the
current input line.
