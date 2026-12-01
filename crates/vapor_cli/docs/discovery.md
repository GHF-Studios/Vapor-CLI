# Vapor home, user data, and source discovery

Vapor uses separate roots for its installed application, mutable data, authored
source, and managed products. They have different owners and lifecycles.

1. **Vapor App Instance** is the immutable, versioned installed Vapor release.
   The standalone layout stores releases under the OS-specific Vapor User Data
   root at `apps/vapor/releases/<version>` and selects the active release with
   `active.version`.
2. **Vapor User Data** owns mutable toolchains, Cargo home and build outputs,
   configuration, state, logs, caches, downloads, and generated output. Linux
   uses `~/Vapor/user-data`; Windows uses `%USERPROFILE%\Vapor\user-data`.
   `~/Vapor` is also the canonical Superworkspace and contains `sources/`;
   mutable Vapor state is isolated under `user-data/`.
3. **Vapor Superworkspace** owns source checkouts. The canonical development
   root is `~/Vapor` on Linux and `%USERPROFILE%\Vapor` on Windows, with
   repositories under `sources/`. A `Superworkspace.vapor.toml` marker
   identifies the root. It remains independent from the versioned App Instance
   and User Data even when its conventional name includes “Vapor.”
4. **Product root** is an external game or application installation explicitly
   managed by Vapor. Loo-Cast's Steam install is a Packagepack mount; it is not
   Vapor home and does not own Vapor tools, source, logs, or caches.

`VAPOR_HOME` explicitly selects an installed App Instance for commands that
need app context. Product adapters may receive `VAPOR_PRODUCT_ROOT`. Source
selection is independent:

1. explicit source/root supplied to the command;
2. the most-specific registered source containing the current directory;
3. the remembered active source registered by `source open`;
4. no source, leaving source-bound commands to request an explicit
   `source open PATH`.

`VAPOR_WORKSPACE`, when set, supplies explicit workspace context to workflows
that support it; it does not relocate the canonical Superworkspace.

`source open PATH` and `source add PATH` canonicalize the path and locate the
highest applicable root marker. `App-Source.vapor.toml` identifies a
source/depot root; ordinary workspaces use `Workspace.vapor.toml`. A standalone
content manifest is not a source root.

## Ownership boundary and migration status

The installation marker identifies the App Instance; `App.vapor.toml` in a
Steam product root cannot identify Vapor. User Data state stores source
registration so switching App Instance versions does not lose the selected
Superworkspace. Ordinary Vapor uninstall preserves User Data and authored
source; explicit erase-all is a separate operation that removes registered
Vapor-owned roots while preserving neighboring files.

The current Core still exposes a legacy `sources_root()` inside the App
Instance and uses it as a special allowed source location. That compatibility
path does not define the canonical Superworkspace. Default Developer bootstrap,
source migration, and erase-all must converge on the registered
`~/Vapor/sources` or `%USERPROFILE%\Vapor\sources` root without putting
checkouts inside an immutable App Instance or silently orphaning existing
source registrations. This boundary remains an integration item until the
Core and Installer paths prove it.

## Steam content mount

The Loo-Cast Steam app is a local Packagepack source, not Vapor's installation.
Its common depot contains `Packagepack.vapor.toml`; each OS depot contains one
matching Packagepack executable and only its declared required runtime
libraries. Steam starts the product binary directly. No Vapor locator or
runtime is bundled. Removing Loo Cast through Steam leaves Vapor App Instance,
User Data, and Superworkspace intact.

Run source-bound commands after selecting a source with `source open PATH`.
Vapor itself may start from any working directory; installed app context,
mutable User Data, source selection, and product context are resolved through
their respective roots rather than inferred from one shared “Vapor home.”
