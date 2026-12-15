//! Assemble independently built platform stages into an unsigned release candidate.

use super::candidate::{VERSION_PREFIX, validate_version};
use std::{fs, path::Path};

const LINUX_TARGET: &str = "x86_64-unknown-linux-gnu";
const WINDOWS_TARGET: &str = "x86_64-pc-windows-gnullvm";

pub(super) fn package_release_candidate(
    source_root: &Path,
    linux_stage_root: &Path,
    windows_stage_root: &Path,
    platform_source_root: &Path,
    openssh_root: &Path,
    bootstrap_versions: &[String],
    output_dir: &Path,
) -> Result<(), String> {
    let version = next_release_version(bootstrap_versions)?;
    require_file(&source_root.join("Product.vapor.toml"))?;
    require_file(&source_root.join("Standalone-Release.vapor.toml"))?;
    require_file(&source_root.join("release/Vapor-Home.toml"))?;
    require_file(&platform_source_root.join("deploy/scripts/prepare-vapor-release-bundle.sh"))?;
    validate_stage(
        linux_stage_root,
        LINUX_TARGET,
        WINDOWS_TARGET,
        "vapor-launch.sh",
    )?;
    validate_stage(
        windows_stage_root,
        WINDOWS_TARGET,
        LINUX_TARGET,
        "vapor-launch.cmd",
    )?;

    let required_assets = [
        ("linux", "openssh.tar.gz"),
        ("linux", "openssh-source.tar.gz"),
        ("linux", "openssh-notices.tar.gz"),
        ("windows", "openssh.tar.gz"),
        ("windows", "openssh-source.tar.gz"),
        ("windows", "openssh-notices.tar.gz"),
    ];
    for (platform, name) in required_assets {
        require_file(&openssh_root.join(platform).join(name))?;
    }
    for helper in [
        "verify_published_windows_setup_install.py",
        "verify_signed_candidate_setup_install.py",
    ] {
        require_file(&source_root.join("release").join(helper))?;
    }

    if fs::symlink_metadata(output_dir).is_ok() {
        return Err(format!(
            "candidate output already exists: {}",
            output_dir.display()
        ));
    }
    let parent = output_dir
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|error| {
        format!(
            "cannot create candidate output parent {}: {error}",
            parent.display()
        )
    })?;
    let temporary = tempfile::Builder::new()
        .prefix(".vapor-release-candidate-")
        .tempdir_in(parent)
        .map_err(|error| format!("cannot prepare candidate output: {error}"))?;
    let candidate = temporary.path();
    for (target, platform, stage_root) in [
        (
            LINUX_TARGET,
            vapor_core::standalone_package::StandalonePlatform::LinuxX86_64,
            linux_stage_root,
        ),
        (
            WINDOWS_TARGET,
            vapor_core::standalone_package::StandalonePlatform::WindowsX86_64,
            windows_stage_root,
        ),
    ] {
        let archive = candidate.join(platform.archive_name());
        let result = vapor_core::standalone_package::package_standalone_archive(
            stage_root, platform, &version, &archive,
        )
        .map_err(|error| format!("failed to package {target} standalone: {error}"))?;
        println!(
            "packaged {}: {} bytes ({})",
            result
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy(),
            result.size,
            result.sha256
        );
    }

    for (platform, input, output) in [
        ("linux", "openssh.tar.gz", "linux-openssh.tar.gz"),
        (
            "linux",
            "openssh-source.tar.gz",
            "linux-openssh-source.tar.gz",
        ),
        (
            "linux",
            "openssh-notices.tar.gz",
            "linux-openssh-notices.tar.gz",
        ),
        ("windows", "openssh.tar.gz", "windows-openssh.tar.gz"),
        (
            "windows",
            "openssh-source.tar.gz",
            "windows-openssh-source.tar.gz",
        ),
        (
            "windows",
            "openssh-notices.tar.gz",
            "windows-openssh-notices.tar.gz",
        ),
    ] {
        copy_file(
            &openssh_root.join(platform).join(input),
            &candidate.join(output),
        )?;
    }
    copy_file(
        &platform_source_root.join("deploy/scripts/prepare-vapor-release-bundle.sh"),
        &candidate.join("prepare-vapor-release-bundle.sh"),
    )?;
    for helper in [
        "verify_published_windows_setup_install.py",
        "verify_signed_candidate_setup_install.py",
    ] {
        copy_file(
            &source_root.join("release").join(helper),
            &candidate.join(helper),
        )?;
    }

    let temporary_path = temporary.path().to_path_buf();
    fs::rename(&temporary_path, output_dir).map_err(|error| {
        format!(
            "cannot promote completed candidate {} to {}: {error}",
            temporary_path.display(),
            output_dir.display()
        )
    })?;
    drop(temporary);
    println!("candidate version: {version}");
    println!("candidate output: {}", output_dir.display());
    Ok(())
}

fn validate_stage(
    root: &Path,
    expected_target: &str,
    other_target: &str,
    launcher: &str,
) -> Result<(), String> {
    require_directory(root)?;
    require_directory(&root.join("bin").join(expected_target))?;
    require_file(&root.join("bin").join(launcher))?;
    let unexpected = root.join("bin").join(other_target);
    match fs::symlink_metadata(&unexpected) {
        Ok(_) => {
            return Err(format!(
                "{expected_target} stage contains the other platform target: {}",
                unexpected.display()
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(format!("cannot inspect {}: {error}", unexpected.display()));
        }
    }
    Ok(())
}

fn require_directory(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        format!(
            "required directory is unavailable {}: {error}",
            path.display()
        )
    })?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(format!(
            "required path is not a real directory: {}",
            path.display()
        ));
    }
    Ok(())
}

fn require_file(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("required file is unavailable {}: {error}", path.display()))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(format!(
            "required path is not a regular file: {}",
            path.display()
        ));
    }
    Ok(())
}

fn copy_file(source: &Path, destination: &Path) -> Result<(), String> {
    require_file(source)?;
    fs::copy(source, destination).map_err(|error| {
        format!(
            "cannot add candidate asset {} from {}: {error}",
            destination.display(),
            source.display()
        )
    })?;
    Ok(())
}

fn next_release_version(versions: &[String]) -> Result<String, String> {
    if versions.len() != 2 {
        return Err("candidate packaging requires exactly two signed bootstrap versions".into());
    }
    let mut newest = (0_u64, 0_u64, 0_u64);
    for version in versions {
        validate_version(version)?;
        let fields = version
            .strip_prefix(VERSION_PREFIX)
            .expect("candidate validation checks the pinned version prefix")
            .split('.')
            .map(parse_version_field)
            .collect::<Result<Vec<_>, _>>()?;
        let [major, minor, patch] = fields.as_slice() else {
            return Err(format!("unsupported signed bootstrap version: {version}"));
        };
        newest = newest.max((*major, *minor, *patch));
    }
    let patch = newest
        .2
        .checked_add(1)
        .ok_or_else(|| "pre-alpha patch version overflowed".to_owned())?;
    Ok(format!(
        "{VERSION_PREFIX}{}.{}.{}",
        newest.0, newest.1, patch
    ))
}

fn parse_version_field(field: &str) -> Result<u64, String> {
    field
        .parse::<u64>()
        .map_err(|_| "signed bootstrap version component is outside the supported range".into())
}

#[cfg(test)]
mod tests {
    use super::{next_release_version, package_release_candidate};
    use std::{fs, path::Path};
    use tempfile::tempdir;
    use vapor_core::standalone_package::StandalonePlatform;

    const PRODUCT: &str =
        "schema = 1\n\n[product]\nname = \"vapor\"\norganization = \"ghf-studios\"\n";
    const RELEASE: &str = "schema = 1\n\n[release]\nproduct = \"ghf-studios/vapor\"\n\n[ecosystem]\nreference = \"ghf-studios/vapor\"\n\n[registry]\nendpoint = \"https://vapor.ghf-studios.site/api/registry\"\n\n[payload]\ntargets = [\"x86_64-unknown-linux-gnu\", \"x86_64-pc-windows-gnullvm\"]\ndirectories = [\"bin\", \"docs\", \"examples\", \"metadata\", \"resources\"]\n";
    const HOME: &str = "schema = 1\n\n[home]\nproduct = \"ghf-studios/vapor\"\n";
    const TOOLCHAIN: &str =
        "schema = 1\nchannel = \"stable\"\nversion = \"1.97.0\"\ndate = \"2026-07-09\"\n";

    fn stage(root: &Path, platform: StandalonePlatform) {
        let target = root.join("bin").join(platform.target());
        fs::create_dir_all(&target).unwrap();
        for file in platform.required_runtime_files() {
            fs::write(target.join(file), format!("runtime:{file}")).unwrap();
        }
        fs::create_dir_all(root.join("resources/vapor/tools/compiler")).unwrap();
        fs::write(root.join("resources/vapor/tools/compiler/tool"), "tool").unwrap();
        fs::create_dir_all(root.join("metadata")).unwrap();
        fs::write(root.join("metadata/toolchain.toml"), TOOLCHAIN).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::create_dir_all(root.join("examples")).unwrap();
        fs::write(root.join("bin").join(platform.launcher()), "launcher\n").unwrap();
        fs::write(root.join("Product.vapor.toml"), PRODUCT).unwrap();
        fs::write(root.join("Standalone-Release.vapor.toml"), RELEASE).unwrap();
        fs::write(root.join("Vapor-Home.toml"), HOME).unwrap();
    }

    #[test]
    fn candidate_version_advances_after_newest_bootstrap() {
        let versions = [
            "0.5.0-pre-alpha-0.1.9".to_owned(),
            "0.5.0-pre-alpha-0.1.10".to_owned(),
        ];
        assert_eq!(
            next_release_version(&versions).unwrap(),
            "0.5.0-pre-alpha-0.1.11"
        );
    }

    #[test]
    fn candidate_version_rejects_noncanonical_or_missing_inputs() {
        assert!(next_release_version(&[]).is_err());
        assert!(
            next_release_version(&[
                "0.5.0-pre-alpha-0.01.4".into(),
                "0.5.0-pre-alpha-0.1.4".into()
            ])
            .is_err()
        );
    }

    #[test]
    fn packages_two_independent_stages_and_all_candidate_assets_atomically() {
        let temp = tempdir().unwrap();
        let source = temp.path().join("client");
        let platform = temp.path().join("platform");
        let linux_stage = temp.path().join("linux-stage");
        let windows_stage = temp.path().join("windows-stage");
        let openssh = temp.path().join("openssh");
        let output = temp.path().join("candidate");
        fs::create_dir_all(source.join("release")).unwrap();
        fs::write(source.join("Product.vapor.toml"), PRODUCT).unwrap();
        fs::write(source.join("Standalone-Release.vapor.toml"), RELEASE).unwrap();
        fs::write(source.join("release/Vapor-Home.toml"), HOME).unwrap();
        for helper in [
            "verify_published_windows_setup_install.py",
            "verify_signed_candidate_setup_install.py",
        ] {
            fs::write(source.join("release").join(helper), "helper").unwrap();
        }
        fs::create_dir_all(platform.join("deploy/scripts")).unwrap();
        fs::write(
            platform.join("deploy/scripts/prepare-vapor-release-bundle.sh"),
            "helper",
        )
        .unwrap();
        fs::create_dir(&linux_stage).unwrap();
        fs::create_dir(&windows_stage).unwrap();
        stage(&linux_stage, StandalonePlatform::LinuxX86_64);
        stage(&windows_stage, StandalonePlatform::WindowsX86_64);
        for os in ["linux", "windows"] {
            fs::create_dir_all(openssh.join(os)).unwrap();
            for name in [
                "openssh.tar.gz",
                "openssh-source.tar.gz",
                "openssh-notices.tar.gz",
            ] {
                fs::write(openssh.join(os).join(name), "asset").unwrap();
            }
        }
        let versions = [
            "0.5.0-pre-alpha-0.1.9".to_owned(),
            "0.5.0-pre-alpha-0.1.10".to_owned(),
        ];

        package_release_candidate(
            &source,
            &linux_stage,
            &windows_stage,
            &platform,
            &openssh,
            &versions,
            &output,
        )
        .unwrap();

        let assets = fs::read_dir(&output)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect::<std::collections::BTreeSet<_>>();
        let expected = [
            "vapor-linux.tar.gz",
            "vapor-windows.tar.gz",
            "linux-openssh.tar.gz",
            "linux-openssh-source.tar.gz",
            "linux-openssh-notices.tar.gz",
            "windows-openssh.tar.gz",
            "windows-openssh-source.tar.gz",
            "windows-openssh-notices.tar.gz",
            "prepare-vapor-release-bundle.sh",
            "verify_published_windows_setup_install.py",
            "verify_signed_candidate_setup_install.py",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(assets, expected);
    }
}
