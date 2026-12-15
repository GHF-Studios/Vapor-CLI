# Vapor root and source discovery

## One selected Vapor root

First install requires an absolute folder selected by the owner. Vapor does not
derive a fresh install location from `HOME`, XDG, `USERPROFILE`, or
`LOCALAPPDATA`. The installer records the selected root with `Vapor-Root.toml`.
An explicit `VAPOR_ROOT` process variable may pass that root to a bootstrap or
child process; a root-local launcher discovers the marker above its own path.
Steam/depot launch is a separate product integration: current depot scripts
still recognize the old home locator, but new Vapor setup no longer creates
one. Until that integration is replaced, a fresh Steam launch must use its
bundled chooser rather than assuming it can find a root. `VAPOR_ROOT` is the
only explicit root environment variable.

All Vapor-owned files use the same relative tree on Linux and Windows:

```text
<root>/
  apps/vapor/releases/<version>/
  bin/                    tools/                    sources/
  cache/                  targets/                  output/
  config/                 content/                  data/state/
  logs/                   tmp/
```

Cargo/Rustup homes, managed tools, downloads, extraction/staging, and temporary
production work also belong under `<root>`. They must not fall back to XDG,
LocalAppData, or OS temp/cache directories. The setup executable itself is a
website bootstrap outside the root; it installs the signed app under
`<root>/apps/vapor`.

The canonical Superworkspace and Vapor-cloned first-party repositories live
under `<root>/sources`. A user may explicitly open an authored project outside
that tree. That project is a user-owned external workspace and is not included
in the root's relocation/restore guarantee. Host OS registrations and host-owned
dependencies, Steam product payloads, and OS desktop/PATH/registry links remain
outside the root by ownership; they must not become alternate Vapor data roots.
An external Steam/depot launcher reads the `.vapor-root` pointer when it
cannot discover the selected root from its own path. After manually moving the
whole root, its root-local launcher moves with it. If that launcher is missing,
run `vapor-installer app ensure-launcher --root <absolute-path>` (or use the
Installer GUI's **Ensure this root has a Vapor launcher** action). Vapor checks
the root marker and active release before writing the launcher inside that
root; no machine-wide root selection is changed.

## App and source context

`VAPOR_HOME` selects the immutable installed App Instance for commands that need
app context. It is not the selected outer root. The root marker or `VAPOR_ROOT`
selects the persistent tree that contains versioned app releases, tools,
sources, state, caches, and output.

Source selection is independent of the installed app:

1. explicit source/root supplied to the command;
2. the most-specific registered source containing the current directory;
3. the remembered active source registered by `source open`;
4. no source, leaving source-bound commands to request `source open PATH`.

`VAPOR_WORKSPACE`, when set, supplies workspace context to workflows that
support it; it does not select or relocate the outer Vapor root.

`source open PATH` and `source add PATH` canonicalize the path and locate the
highest applicable source marker. Standalone-App.vapor.toml identifies the
Vapor Client source; ordinary repositories use Workspace.vapor.toml.
Steam-Delivery.vapor.toml contains optional Steam publication policy and is
never used as source identity. A standalone content manifest is not a source
root.

## Ownership and implementation checkpoint

The selected root is intended to be the single home for every Vapor-owned
runtime, toolchain, setup state, managed source checkout, and generated file.
Explicit erase-all can remove Vapor-owned data and registered Vapor-managed
source trees after a reviewable preview. Ordinary uninstall preserves the root's
mutable data and authored source. It never removes Steam-owned product files.

The explicit-root implementation is being exercised in the existing Linux
checkout. Core source-state paths now use `<root>/data/state`; the stale tests
that assumed `<root>/state` were corrected. SteamCMD subprocesses use the
managed SteamCMD directory as their working directory, and Vapor child
processes route `TMPDIR`, `TEMP`, and `TMP` to `<root>/tmp`.

The selected root is `/mnt/storage_alpha/Vapor`, on the Btrfs volume mounted at
`/mnt/storage_alpha`. The canonical source home is now
`<root>/sources/Vapor-Client`; its contents were copied and verified from the
former source home, and the registry points to it with a root-relative path.
The former `/home/leslieghf/Vapor/sources` duplicate was removed after a full
comparison found no unique commits or local source changes.

Platform SSH state now lives at `<root>/platform/ssh-access`. The prior key pair
was copied byte-for-byte, checked against its public fingerprint, and detected
by `setup inspect`. The old `~/Vapor/user-data` tree was removed after verifying
its Studio state already matched `<root>/data/state/studio` and no active Vapor
process used the old files.

Build selection has two user-facing axes: Cargo profile (`debug` or `release`)
and runtime target (Linux or Windows). Cargo target roots are storage locations
beneath `<root>/targets/<host>/<workspace-id>`; Cargo adds profile and
runtime-target directories below them. Directory names are not extra build
profiles or targets.

`<root>/targets/path-reform` is a legacy manual `CARGO_TARGET_DIR` cache, not a
supported profile, runtime target, or canonical managed target root. Current
tasks must not select it or create a new build dimension for it. Keep its files
intact until cache ownership/migration is decided; do not copy it or seed
another target from it. Its size and contents are historical inventory, not a
reason to use it for new builds.

The Steam depot launch scripts currently read a legacy external `.vapor-root`
pointer, while the native Vapor Steam entrypoint resolves the active standalone
release below a supplied root. New Vapor setup does not create that pointer;
when it is absent or invalid, the depot's bundled chooser launches instead of
guessing a platform default. Replacing this with a product-owned root handoff
is open work. Native Windows root selection, install/repair behavior, and
runtime validation remain open. See the parent repository's explicit-root plan
and the active `standalone-vapor-runtime` workstream for the current
checkpoint.
