# Vapor Shell

Vapor Shell is the terminal interface to Vapor's selected root and local
workbench. The CLI, GUI, setup tools, managed dependencies, and generated state
use the same root contract.

Vapor-owned files live below one explicitly selected root:

```text
<selected Vapor root>
├── apps/vapor/releases/<version>/   immutable Vapor app releases
├── bin/                             root-local launchers
├── sources/                         Vapor-managed first-party checkouts
├── tools/                           managed tools and toolchains
├── cache/                           downloads and disposable caches
├── targets/                         Cargo target directories
├── config/, data/state/, logs/      persistent Vapor state
├── content/                         mutable Vapor-managed content
├── output/                          generated packages and staging
└── tmp/                             temporary work
```

Steam product files remain owned by Steam. An authored source workspace may
also be opened from outside `<selected Vapor root>`; that workspace remains
user-owned and is not covered by Vapor-root relocation.

## Repository tasks

Repository-owned build, validation, and packaging recipes live in `tasks/` at
the source root. Run one through the same Vapor command engine from the CLI or
a hosted entrypoint with `vapor task run NAME --workspace PATH`.

The selected Vapor root, optional source workspace, and Steam product root are
distinct contexts. Vapor discovers its root from `VAPOR_ROOT` or the root
marker above the running executable. Source roots are opened explicitly by
path or app-local registered name; the last active source is remembered under
the selected root. Interactive filesystem navigation is confined to the
opened source root.

The product model also distinguishes Vapor application source such as this
repository. It is not the installed Vapor home or the installed product root.

## Documentation

- [Architecture](docs/architecture.md): authority, state ownership, module map,
  and failure behavior.
- [Discovery and boundaries](docs/discovery.md): both discovery algorithms,
  expected installation layout, canonicalization, and overlap rejection.
- [Vapor manifests](docs/manifests.md): root, workspace, project, content,
  composition, trait, and slot syntax.
- [Content lifecycle](docs/content.md): Workshop-backed package, cache,
  install, verify, repair, uninstall, and publication-preview workflows.
- [Commands](docs/commands.md): command behavior, arguments, and which root each
  command can affect.
- [Cargo integration](docs/cargo-metadata.md): required Rust workspaces,
  authority boundaries, nested-workspace consequences, and derived metadata.
- [Setup](docs/setup.md): explicit-root installation of
  SteamCMD and developer-mode Rust/Cargo tooling, with host Git as a system
  prerequisite.
- [Distribution](docs/distribution.md): allowlisted staging, exclusions, docs,
  launch entrypoints/scripts, SteamPipe templates, and smoke validation.
- [Steam development](docs/steam-development.md): root publish previews, manual
  upload confirmation, beta publishing, and persistent cache state.
- [Command scripts](docs/scripts.md): reusable REPL command sequences exposed
  through the script CLI facade.
- [Development](docs/development.md): source layout, extension checklists, tests,
  and documentation policy.
- [Design checkpoints](docs/design/README.md): owner-reviewed direction that is
  authoritative only where it matches implemented and verified behavior.

## Core guarantees

- Authored source never needs to live in the Steam application directory.
- Every source workspace has a Vapor manifest and Cargo manifest at
  the same root; every Vapor project is represented by a Cargo package.
- Vapor application source roots are source super-repositories; they are not
  the same thing as the Steam installation/app root.
- Deleting or rebuilding `cargo metadata` output does not lose authored source;
  deleting either source manifest invalidates the workspace or project.
- Missing root-managed Cargo remains diagnosable and explicitly repairable, but
  Cargo-backed workflows cannot proceed or fall back to host Cargo.
- `vapor metadata` reports partial state in human-readable or JSON form.
- Commands validate only their own prerequisites and never repair them implicitly.
- User paths are canonicalized before source-boundary checks, including symlinks.
- Nested content markers update context; nested workspace markers are rejected.
- Vapor Shell can start closed with only an app root. Source work begins only
  after `source open SOURCE`, and opening a nested shell checkout selects the
  highest containing Vapor source root.

## Bootstrap and validate

Install or repair Vapor with the standalone Installer. Open the Shell from
Vapor home, then select a source workspace:

```text
vapor source open /path/to/source
fmt
validate
content validate
content install ghf-studios/loo-cast/loo-cast-packagepack
content verify
```

Vapor executables, managed toolchains, caches, managed sources, and mutable
state stay under the selected root. A selected Steam product root is external
content context and is never a Vapor installation target.
