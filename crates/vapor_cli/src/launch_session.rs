//! App-local launch session state written by platform launch wrappers.
//!
//! The Steam-facing launch path crosses native entrypoints, shell/batch
//! scripts, Vapor Installer, and Vapor Shell. Cross-process status that must be
//! visible after bootstrap belongs in Vapor User Data, not ambient environment
//! variables.

use std::{
    fs,
    path::{Path, PathBuf},
};

pub(crate) struct InstallerBootstrapFailure {
    message: String,
    log: Option<PathBuf>,
}

impl InstallerBootstrapFailure {
    pub(crate) fn message(&self) -> &str {
        &self.message
    }

    pub(crate) fn log(&self) -> Option<&Path> {
        self.log.as_deref()
    }
}

pub(crate) fn installer_bootstrap_failure(
    user_data_root: &Path,
) -> Option<InstallerBootstrapFailure> {
    let state_root = vapor_core::product_layout::state_root_for(user_data_root).ok()?;
    let source = fs::read_to_string(state_root.join("installer/bootstrap-failure.txt")).ok()?;
    let mut lines = source.lines();
    let message = lines.next()?.trim();
    if message.is_empty() {
        return None;
    }
    let log = lines
        .next()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(PathBuf::from);

    Some(InstallerBootstrapFailure {
        message: message.to_owned(),
        log,
    })
}

#[cfg(test)]
mod tests {
    use super::installer_bootstrap_failure;
    use std::{fs, path::PathBuf};

    fn temp_root(label: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("vapor-launch-state-{label}-{nonce}"))
    }

    #[test]
    fn bootstrap_failure_reads_the_canonical_root_state_tree() {
        let root = temp_root("canonical");
        let path = root.join("data/state/installer/bootstrap-failure.txt");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "setup failed\nlogs/setup.log\n").unwrap();

        let failure = installer_bootstrap_failure(&root).expect("failure record should load");
        assert_eq!(failure.message(), "setup failed");
        assert_eq!(failure.log(), Some(std::path::Path::new("logs/setup.log")));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn bootstrap_failure_keeps_the_shared_legacy_state_fallback() {
        let root = temp_root("legacy");
        let path = root.join("state/installer/bootstrap-failure.txt");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "legacy failure\n").unwrap();

        let failure =
            installer_bootstrap_failure(&root).expect("legacy failure record should load");
        assert_eq!(failure.message(), "legacy failure");

        fs::remove_dir_all(root).unwrap();
    }
}
