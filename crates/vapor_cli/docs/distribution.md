# Loo-Cast Steam delivery

Loo-Cast's source identity is declared once in Workspace.vapor.toml. Steam
publication policy is separate in Steam-Delivery.vapor.toml; it does not declare
a repository identity.

The delivery file owns the Steam AppID, required product kind
(packagepack), development branch, depot IDs, explicit file allowlists, and
runtime target matrix. It uses top-level [steam], [steam.depots.*], and
[runtime] sections. The supported targets are Linux x86_64 and Windows x86_64
GNullVM.

## Depot contents

- Common: the Loo-Cast Packagepack manifest.
- Linux: the Linux Packagepack executable.
- Windows: the Windows Packagepack executable and required libunwind.dll.

The payload does not include Steam credentials, source control metadata, Vapor
tools, Cargo targets, logs, or mutable Vapor state. Every staged path must be
explicitly listed in Steam-Delivery.vapor.toml.

## Staging and publication

After building the Loo-Cast workspace for its declared targets, use
root package --release-targets to refresh the staged depots under
output/root/content in the selected Vapor root. Review the common, linux, and
windows directories before publishing. Use root publish --dry-run
--release-targets to validate the payload and generate SteamPipe previews
without uploading.

A real root publish rebuilds/stages the complete declared target matrix and
uploads it through SteamCMD. A target subset is for local package or dry-run
inspection only; it is not a publishable release.

Vapor's source checkout, build tools, Cargo state, installation records,
settings, logs, and generated output remain under the selected Vapor root.
Steam receives only the declared product payload.
