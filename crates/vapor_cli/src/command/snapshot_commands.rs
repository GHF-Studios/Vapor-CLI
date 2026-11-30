//! Local diagnostic snapshot candidate operations.

use super::SnapshotCommand;
use vapor_core::build_snapshot::{SnapshotIndexLimits, capture_registered_snapshot_archive};

pub(super) fn execute_snapshot(command: SnapshotCommand) -> Result<(), String> {
    match command {
        SnapshotCommand::PrepareLocal {
            max_index_bytes,
            max_entries,
            max_file_bytes,
            max_path_bytes,
            max_compressed_bytes,
        } => {
            let installation = vapor_core::VaporInstallation::discover().map_err(|error| {
                format!("could not discover the active Vapor installation: {error}")
            })?;
            let report = capture_registered_snapshot_archive(
                &installation,
                &SnapshotIndexLimits {
                    max_index_bytes,
                    max_entry_count: max_entries,
                    max_total_file_bytes: max_file_bytes,
                    max_path_bytes,
                },
                max_compressed_bytes,
            )
            .map_err(|error| format!("local snapshot preparation failed: {error}"))?;

            println!("Prepared unsigned local snapshot archive for measurement.");
            println!("Build host: {}", report.build.build_host_triple);
            println!("Runtime target: {}", report.build.runtime_target_triple);
            println!("Recipe SHA-256: {}", report.build.build_recipe_sha256);
            println!(
                "Builder environment SHA-256: {}",
                report.build.builder_environment_digest
            );
            println!("Vapor.lock SHA-256: {}", report.build.vapor_lock_sha256);
            println!(
                "Toolchain lock SHA-256: {}",
                report.build.toolchain_lock_sha256
            );
            println!(
                "Source manifest SHA-256: {}",
                report.build.source_manifest_sha256
            );
            println!(
                "Source tree: {}",
                if report.build.source_clean {
                    "clean (eligible for later candidate review)"
                } else {
                    "dirty or contains ignored files (local diagnostics only)"
                }
            );
            println!(
                "Built {} workspaces × {} profiles ({} completed builds).",
                report.build.workspace_count,
                report.build.profile_count,
                report.build.completed_workspace_builds
            );
            println!(
                "Archive: {} ({} roots, {} entries, {} file bytes, {} index bytes, {} expanded bytes, {} compressed bytes, SHA-256 {}).",
                report.archive_path.display(),
                report.roots.len(),
                report.entry_count,
                report.total_file_bytes,
                report.index_bytes,
                report.archive.expanded_tar_size,
                report.archive.compressed_size,
                report.archive.archive_sha256,
            );
            println!("Source manifest: {}", report.source_manifest_path.display());
            println!("This archive is not signed and was not uploaded or activated.");
        }
    }
    Ok(())
}
