# Vapor installation and local setup

Install Vapor by selecting an absolute root. Vapor keeps releases, tools,
sources, Cargo state, configuration, logs, output, and mutable state inside
that root; it does not silently choose a home or system-drive location.

## Ownership boundaries

- Vapor home owns Vapor executables, tools, source checkouts, caches, logs,
  configuration, generated output, and writable state.
- The Loo-Cast Steam app owns only `Packagepack.vapor.toml` in its common
  depot and one Packagepack executable with only declared required runtime
  libraries in the matching Linux or Windows depot. It does not install Vapor
  or a launcher shim.
- Mad Max remains a player-owned Steam installation. Vapor manages modding
  tools and packages around that local game; it does not distribute the base
  game.

Installing or removing either Steam game must not move, update, or uninstall
Vapor home. Installing or removing Vapor must not modify either game's owned
content.

## Setup roles

Setup assigns a role to an already installed Vapor instance; it does not install,
update, relocate, or uninstall the Vapor application. The root-local launcher
and app lifecycle remain available independently of the selected setup role.

Vapor supports two local setup roles:

- **Player setup** prepares the runtime state needed to discover and launch
  available content.
- **Developer setup** prepares Player runtime state plus the required authoring tools,
  cross-target Rust toolchains, cross-linkers, and diagnostics tooling.

Developer setup is complete by definition; the user cannot choose a partial
Developer toolset. Ecosystem-level developer permissions are separate server
authorization and do not change the local setup role.

## Product mounting

Vapor treats Steam-installed products as external content mounts. Loo Cast's
mount has `Packagepack.vapor.toml` beside its executable. Vapor binaries,
tools, source checkouts, caches, docs, and mutable state never live in Steam.

Vapor-managed first-party checkouts live under `<selected root>/sources/`.

## Installer shim

`vapor-installer` remains an app binary wrapper for launch scripts and old
command habits. It does not make the SuperWorkspace own tools.

Versioned app releases live at `<selected root>/apps/vapor/releases/`; the
active release pointer, root-local launcher, tools, caches, logs, receipts,
content state, and build output stay under that same root. An update adds or
activates an immutable release without creating a second Vapor data root.
