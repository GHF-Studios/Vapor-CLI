# Loo-Cast Steam delivery

Vapor is installed and updated independently through Vapor's release service.
The Loo-Cast Steam app contains only its Packagepack product payload: the common
depot contains Packagepack.vapor.toml, Linux contains the Linux Packagepack
executable, and Windows contains the Windows executable plus required
libunwind.dll. Steam does not carry Vapor tools, source checkouts, Cargo targets,
or mutable Vapor state.

Loo-Cast is a normal Vapor workspace identified by Workspace.vapor.toml.
Steam-Delivery.vapor.toml is separate, policy-only configuration for the Steam
AppID, required product kind, development branch, depot IDs, explicit file
allowlists, and supported runtime targets. It does not declare the repository
identity. The target matrix is Linux x86_64 and Windows x86_64 GNullVM.

After packaging, select the Loo-Cast checkout and use the root package/publish
commands to stage its allowlisted Steam depots. Review the generated
output/root/content/{common,linux,windows} trees before any upload. Product
source and build output remain under their Vapor-owned paths; Steam receives
only files named by the delivery policy.

## Review and publish

[[steam.depots.common.include]]
root = "source"
from = "App.vapor.toml"
to = "App.vapor.toml"
required = true

[steam.depots.linux]
id = 2122622

[[steam.depots.linux.include]]
root = "source"
from = "resources/vapor/shell-scripts/linux/vapor-launch.sh"
to = "bin/vapor-launch.sh"
required = true

[[steam.depots.linux.include]]
root = "installation"
from = "bin/x86_64-unknown-linux-gnu"
to = "bin/x86_64-unknown-linux-gnu"
target = "x86_64-unknown-linux-gnu"
required = true

[steam.depots.windows]
id = 2122623

[[steam.depots.windows.include]]
root = "source"
from = "resources/vapor/shell-scripts/windows/vapor-launch.cmd"
to = "bin/vapor-launch.cmd"
required = true

[[steam.depots.windows.include]]
root = "installation"
from = "bin/x86_64-pc-windows-gnullvm"
to = "bin/x86_64-pc-windows-gnullvm"
target = "x86_64-pc-windows-gnullvm"
required = true

[[steam.depots.windows.include]]
root = "installation"
from = "bin/x86_64-pc-windows-gnullvm/libunwind.dll"
to = "bin/x86_64-pc-windows-gnullvm/libunwind.dll"
target = "x86_64-pc-windows-gnullvm"
required = true
```

The project root has the full include list, including docs, launch scripts, and
examples. `vapor-entrypoint[.exe]` is a promoted Vapor-Steam-Entrypoint binary and
belongs in the promoted/imported `bin/<target>/` directory before depot
staging. Windows runtime DLLs belong in the promoted/imported
`bin/<windows-target>/` directory before depot staging.

Use packages as access/license containers, not as source branches:

- **developer package**: private/internal access to the app and every app depot;
- **closed-alpha/key package**: tester access to the same runtime depots;
- **future public/release package**: customer access once the app is ready.

Branches remain build channels. Use `dev` as the development beta branch
for uploaded test builds. Add more branches only when there is a concrete build
promotion need, such as a stable alpha branch distinct from internal dev.

The depot keeps the small player runtime: `vapor-entrypoint[.exe]`,
`vapor[.exe]` for launching the bundled default composition, and
`vapor-client-service[.exe]` for the shared client bootstrap, plus the runtime
libraries those binaries need. Creator GUIs, CLI installer, and Shell are
provided by the separate Vapor installation and are excluded from Steam depots.
The target Steam configuration has two user-facing options:

- **Play Loo-Cast (default)**: native entrypoint executable with no arguments.
  This launches the default composition through Vapor Client.
- **Create with Vapor**: the same executable with `creator` as its argument.
  This starts the active standalone Vapor release under the selected root, or
  opens the Homepage Downloads page when no release is installed. The bundled
  `chooser` remains a local development and recovery route.

The standalone release's entrypoint dispatches its chooser to separate
Launcher, Studio, IDE, and Installer GUI executables, all built from the shared
Vapor-GUI host. Steam's depot does not carry those creator tools. These are the
two supported Steam launch settings for both target depots.

| Option | Linux | Windows |
| --- | --- | --- |
| Play Loo-Cast (default) | `bin/x86_64-unknown-linux-gnu/vapor-entrypoint` (no arguments) | `bin\x86_64-pc-windows-gnullvm\vapor-entrypoint.exe` (no arguments) |
| Create with Vapor | `bin/x86_64-unknown-linux-gnu/vapor-entrypoint creator` | `bin\x86_64-pc-windows-gnullvm\vapor-entrypoint.exe creator` |
Running `vapor-installer` without arguments prints shim help/status for
human-driven lifecycle work; scripts are the direct source-checkout command
surface. The `installer` launch target opens the Installer GUI and falls back
to the command-line recovery workflow if that GUI is unavailable.

Player setup prepares selected-root state, logs, diagnostics, and mutable
content directories. SteamCMD is a required Developer tool under the selected root.

It does not install Rust/Cargo or cross-build toolchains. Development tooling is
explicit:

```text
root package --release-targets
root publish --dry-run --release-targets
```

The preview stages only paths allowed by `Steam-Delivery.vapor.toml`, validates
required files for the selected ABI targets, and writes SteamPipe preview
files. It does not compile Vapor, package Vapor-home content, or upload.
Product builds must already have produced the target-specific files under
`VAPOR_PRODUCT_ROOT`. Steam publication never invokes Cargo or builds Vapor; it
packages only the already-installed product files selected by the manifest.

The default Steam **Play Loo-Cast** launch target starts the default playable
composition. **Create with Vapor** hands off to the standalone Vapor chooser,
which opens Launcher, Studio, IDE, Installer, or Shell. An empty composition
starts at Workshop discovery instead of trying to launch a missing root.

From Vapor Shell, `launch default` remains available as a CLI operation. It
verifies and launches the depot-owned Packagepack, Engine, and Game closure
without a Workshop download. A user-selected Workshop composition remains
mutable Library content under the selected root.

Workshop downloads use anonymous SteamCMD by default. `--account ACCOUNT` exists
for deliberately private app/content testing, not normal Play.

## Local development deploy bridge

The local bootstrap script is still only a developer bridge for placing the
first runnable binaries into a Steam app directory. It is not a product
installer and does not copy source repos, Cargo workspaces, staged package
trees, generated outputs, or user state.

A development loop now has two explicit phases:

1. Use the source-controlled bootstrap path to place current Vapor
   binaries and launch scripts into the Steam app directory.
2. Run `<app-root>/resources/vapor/tools/production/app_setup/setup_development.rs`
   only when that app root needs to build, validate, package, or publish Vapor
   projects.

Release-mode depot builds should target every shipped app platform:

```text
root publish --account NAME --release-targets --yes
```

The Windows GNU/LLVM target can be built from Linux with Vapor-owned llvm-mingw,
and the Linux GNU target can be built from Windows with the Vapor-owned Zig
cross-link wrapper model. If a target is built on another machine, preserve the same
`bin/<target>/` and `output/debug/<workspace>/<target>/` relative paths
when copying artifacts back to the publishing app root.

Workshop publication remains a separate workflow for community content. These
three first-party Loo-Cast products are delivered in the official Steam app and
are not published as Workshop dependencies.
