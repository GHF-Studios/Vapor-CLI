//! Dispatch app, setup, source, and workspace lifecycle operations to the
//! bundled Installer executable beside this Vapor release.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
};

pub(super) fn run(group: &str, arguments: &[OsString]) -> Result<(), String> {
    let current_executable = std::env::current_exe()
        .map_err(|error| format!("could not locate the running Vapor executable: {error}"))?;
    let installer = installer_sibling_path(&current_executable);
    if !installer.is_file() {
        return Err(format!(
            "the bundled setup manager is missing beside '{}'; repair or update the Vapor installation",
            current_executable.display()
        ));
    }

    let status = Command::new(&installer)
        .arg(group)
        .args(arguments)
        .status()
        .map_err(|error| {
            format!(
                "could not launch Vapor's bundled app/setup manager '{}': {error}",
                installer.display()
            )
        })?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("Vapor app/setup manager exited with {status}"))
    }
}

fn installer_sibling_path(vapor_executable: &Path) -> PathBuf {
    vapor_executable
        .parent()
        .expect("a Vapor executable always has a parent directory")
        .join(if cfg!(windows) {
            "vapor-installer.exe"
        } else {
            "vapor-installer"
        })
}

#[cfg(test)]
mod tests {
    use super::installer_sibling_path;
    use std::path::Path;

    #[test]
    fn bundled_installer_is_resolved_as_a_sibling_of_vapor() {
        let vapor = Path::new("/selected-root/apps/vapor/releases/current/bin/vapor");
        let installer = if cfg!(windows) {
            "vapor-installer.exe"
        } else {
            "vapor-installer"
        };
        assert_eq!(
            installer_sibling_path(vapor),
            Path::new("/selected-root/apps/vapor/releases/current/bin").join(installer)
        );
    }
}
