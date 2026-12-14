//! Unsigned, local-first release candidates. Build rules remain in `root build`.
use crate::git_provider;
use serde::Serialize;
use serde_json::Value;
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const REPOSITORY: &str = "GHF-Studios/Vapor-Client";
const ASSETS: [&str; 3] = [
    "candidate.json",
    "vapor-linux.tar.gz",
    "vapor-windows.tar.gz",
];
const CANDIDATE_TAG_PREFIX: &str = "vapor-candidate-";
pub(super) const VERSION_PREFIX: &str = "0.5.0-pre-alpha-";

pub(super) fn targets() -> Vec<String> {
    ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-gnullvm"]
        .into_iter()
        .map(str::to_owned)
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Identity {
    commit: String,
    version: String,
    submodules: String,
    toolchain: String,
}

#[derive(Serialize)]
struct Toolchain<'a> {
    schema: u32,
    channel: &'a str,
    version: &'a str,
    date: &'a str,
}

pub(super) fn validate_version(version: &str) -> Result<(), String> {
    let valid = version.strip_prefix(VERSION_PREFIX).is_some_and(|tail| {
        let fields = tail.split('.').collect::<Vec<_>>();
        fields.len() == 3
            && fields.iter().all(|field| {
                !field.is_empty()
                    && field.bytes().all(|c| c.is_ascii_digit())
                    && (field.len() == 1 || !field.starts_with('0'))
            })
    });
    if valid {
        Ok(())
    } else {
        Err(format!(
            "--version must follow the pinned {VERSION_PREFIX}N.N.N release policy"
        ))
    }
}

fn git(source: &Path, args: &[&str]) -> Result<String, String> {
    let provider = git_provider::resolve()?;
    let mut arguments = vec![OsString::from("-C"), source.as_os_str().to_owned()];
    arguments.extend(args.iter().map(OsString::from));
    let output = provider
        .run_for_identity(arguments)
        .map_err(|error| error.to_string())?;
    let bytes = checked("candidate source inspection", output)?;
    String::from_utf8(bytes).map_err(|error| format!("invalid Git output: {error}"))
}

pub(super) fn preflight(source: &Path, version: &str) -> Result<Identity, String> {
    // Do not ignore untracked files or dirty nested submodules (including user Git config).
    let dirt = git(
        source,
        &[
            "status",
            "--porcelain=v1",
            "--untracked-files=all",
            "--ignore-submodules=none",
        ],
    )?;
    if !dirt.is_empty() {
        return Err(format!(
            "candidate creation requires a clean committed source and recursive submodules; commit or preserve these changes before building:\n{dirt}"
        ));
    }
    let submodules = git(source, &["submodule", "status", "--recursive"])?;
    if submodules.lines().any(|line| !line.starts_with(' ')) {
        return Err("candidate creation requires initialized recursive submodules at their committed gitlinks".into());
    }
    // A submodule's untracked dirt can be hidden by its local ignore configuration.
    let nested_dirt = git(
        source,
        &[
            "submodule",
            "foreach",
            "--quiet",
            "--recursive",
            "git -c status.showUntrackedFiles=all status --porcelain=v1 --untracked-files=all --ignore-submodules=none",
        ],
    )?;
    if !nested_dirt.is_empty() {
        return Err(format!(
            "candidate creation requires clean recursive submodules:\n{nested_dirt}"
        ));
    }
    validate_version(version)?;
    let actual_root = git(source, &["rev-parse", "--show-toplevel"])?;
    if fs::canonicalize(actual_root.trim()).map_err(|error| error.to_string())?
        != fs::canonicalize(source).map_err(|error| error.to_string())?
    {
        return Err("candidate source must be the Vapor Client repository root".into());
    }
    let origin = git(source, &["remote", "get-url", "origin"])?;
    let origin = origin.trim().trim_end_matches(".git").to_ascii_lowercase();
    if ![
        "https://github.com/ghf-studios/vapor-client",
        "git@github.com:ghf-studios/vapor-client",
        "ssh://git@github.com/ghf-studios/vapor-client",
    ]
    .contains(&origin.as_str())
    {
        return Err("candidate source origin must identify GHF-Studios/Vapor-Client".into());
    }
    for helper in [
        "release/create-vapor-candidate-manifest.py",
        "release/Vapor-Home.toml",
        "Standalone-App.vapor.toml",
    ] {
        if !source.join(helper).is_file() {
            return Err(format!(
                "candidate source is missing required input: {helper}"
            ));
        }
    }
    let commit = git(source, &["rev-parse", "--verify", "HEAD^{commit}"])?
        .trim()
        .to_owned();
    let workspace =
        vapor_core::VaporWorkspace::discover_from(&source.join("Vapor")).map_err(|error| {
            format!("failed to resolve the canonical Vapor toolchain identity: {error}")
        })?;
    let pin = &workspace.manifest.toolchain;
    if pin.channel != "stable" || pin.version.is_empty() || pin.date.is_empty() {
        return Err("candidate requires a complete canonical Vapor toolchain pin".into());
    }
    let toolchain = toml::to_string_pretty(&Toolchain {
        schema: 1,
        channel: &pin.channel,
        version: &pin.version,
        date: &pin.date,
    })
    .map_err(|error| error.to_string())?;
    Ok(Identity {
        commit,
        version: version.into(),
        submodules,
        toolchain,
    })
}

pub(super) fn ensure_identity(source: &Path, identity: &Identity) -> Result<(), String> {
    if preflight(source, &identity.version)? != *identity {
        return Err(
            "candidate source or toolchain identity changed during the build; candidate rejected"
                .into(),
        );
    }
    Ok(())
}

pub(super) fn output_root(selected_root: &Path) -> Result<PathBuf, String> {
    let selected_root = fs::canonicalize(selected_root).map_err(|error| error.to_string())?;
    let output = vapor_core::VaporRootLayout::from_root(selected_root.to_path_buf()).output();
    fs::create_dir_all(&output).map_err(|error| error.to_string())?;
    let output = fs::canonicalize(output).map_err(|error| error.to_string())?;
    if !output.starts_with(&selected_root) || output == selected_root {
        return Err("candidate output escapes the selected Vapor root".into());
    }
    Ok(output)
}

fn confined_directory(output: &Path, directory: &Path) -> Result<PathBuf, String> {
    let output = fs::canonicalize(output)
        .map_err(|error| format!("cannot resolve Vapor output: {error}"))?;
    let directory = fs::canonicalize(directory)
        .map_err(|error| format!("cannot resolve candidate directory: {error}"))?;
    if !directory.starts_with(&output) || directory == output {
        return Err(
            "candidate directory must remain inside the selected Vapor root's output area".into(),
        );
    }
    Ok(directory)
}

pub(super) fn finish(
    source: &Path,
    output: &Path,
    stage: &Path,
    identity: &Identity,
    submit: bool,
) -> Result<(), String> {
    // The provider stages under this same selected-root output policy.
    confined_directory(output, stage)?;
    let parent = output.join("candidates");
    fs::create_dir_all(&parent).map_err(|error| error.to_string())?;
    confined_directory(output, &parent)?;
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let directory = parent.join(format!(
        "{}-{}-{suffix}",
        identity.version,
        &identity.commit[..12]
    ));
    fs::create_dir(&directory).map_err(|error| error.to_string())?;
    let directory = confined_directory(output, &directory)?;
    let packaged_pin = fs::read_to_string(stage.join("metadata/toolchain.toml"))
        .map_err(|error| error.to_string())?;
    if packaged_pin != identity.toolchain {
        return Err("staged toolchain metadata does not match the preflight identity".into());
    }
    for (platform, asset) in [
        (
            vapor_core::standalone_package::StandalonePlatform::LinuxX86_64,
            ASSETS[1],
        ),
        (
            vapor_core::standalone_package::StandalonePlatform::WindowsX86_64,
            ASSETS[2],
        ),
    ] {
        let archive = vapor_core::standalone_package::package_standalone_archive(
            stage,
            &source.join("Standalone-App.vapor.toml"),
            &source.join("release/Vapor-Home.toml"),
            platform,
            &identity.version,
            &directory.join(asset),
        )
        .map_err(|error| format!("standalone candidate packaging failed: {error}"))?;
        println!(
            "packaged {asset}: {} bytes ({})",
            archive.size, archive.sha256
        );
    }
    ensure_identity(source, identity)?;
    generate_manifest(
        source,
        &directory,
        &stage.join("metadata/toolchain.toml"),
        &identity.version,
        &directory.join(ASSETS[0]),
    )?;
    let manifest = read_manifest(&directory)?;
    print_summary(&directory, &manifest)?;
    if submit {
        submit_retaining(&directory, &manifest, |args| run_gh(args))?;
    }
    Ok(())
}

fn generate_manifest(
    source: &Path,
    directory: &Path,
    toolchain: &Path,
    version: &str,
    output: &Path,
) -> Result<(), String> {
    checked(
        "candidate manifest generation",
        Command::new("python3")
            .arg(source.join("release/create-vapor-candidate-manifest.py"))
            .arg("--source-root")
            .arg(source)
            .arg("--linux-archive")
            .arg(directory.join(ASSETS[1]))
            .arg("--windows-archive")
            .arg(directory.join(ASSETS[2]))
            .arg("--toolchain-manifest")
            .arg(toolchain)
            .arg("--version")
            .arg(version)
            .arg("--output")
            .arg(output)
            .current_dir(source)
            .output()
            .map_err(|error| error.to_string())?,
    )?;
    Ok(())
}

fn read_manifest(directory: &Path) -> Result<Value, String> {
    let bytes = fs::read(directory.join(ASSETS[0]))
        .map_err(|error| format!("cannot read candidate.json: {error}"))?;
    serde_json::from_slice(&bytes).map_err(|error| format!("cannot parse candidate.json: {error}"))
}

pub(super) fn resume(source: &Path, output: &Path, directory: &Path) -> Result<(), String> {
    let directory = confined_directory(output, directory)?;
    let manifest = read_manifest(&directory)?;
    let identity = preflight(source, field(&manifest, "version")?)?;
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let scratch = directory.join(format!(".validation-{}-{suffix}", std::process::id()));
    fs::create_dir(&scratch).map_err(|error| error.to_string())?;
    let pin = scratch.join("toolchain.toml");
    let regenerated = scratch.join("candidate.json");
    // Never trust a saved candidate's scripts or paths. Regenerate with selected source helpers.
    let result = (|| {
        fs::write(&pin, &identity.toolchain).map_err(|error| error.to_string())?;
        generate_manifest(source, &directory, &pin, &identity.version, &regenerated)?;
        if fs::read(&regenerated).map_err(|error| error.to_string())?
            != fs::read(directory.join(ASSETS[0])).map_err(|error| error.to_string())?
        {
            return Err("saved candidate no longer matches its archives, source revision, or toolchain identity".into());
        }
        ensure_identity(source, &identity)?;
        print_summary(&directory, &manifest)?;
        submit_retaining(&directory, &manifest, run_gh)
    })();
    let _ = fs::remove_dir_all(&scratch);
    result
}

fn field<'a>(manifest: &'a Value, key: &str) -> Result<&'a str, String> {
    manifest
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("candidate.json is missing {key}"))
}

fn print_summary(directory: &Path, manifest: &Value) -> Result<(), String> {
    println!("Unsigned candidate: {}", directory.display());
    println!("version: {}", field(manifest, "version")?);
    println!("candidate: {}", field(manifest, "candidate_id")?);
    println!(
        "provenance and archive SHA-256 digests: {}",
        directory.join(ASSETS[0]).display()
    );
    println!(
        "{}",
        serde_json::to_string_pretty(manifest).map_err(|error| error.to_string())?
    );
    Ok(())
}

pub(super) fn run_gh(args: &[OsString]) -> Result<Vec<u8>, String> {
    checked(
        "GitHub candidate submission",
        Command::new("gh")
            .args(args)
            .output()
            .map_err(|error| format!("GitHub CLI (gh) is required for submission: {error}"))?,
    )
}

fn checked(context: &str, output: Output) -> Result<Vec<u8>, String> {
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(format!(
            "{context} failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

fn submit_retaining<F>(directory: &Path, manifest: &Value, mut gh: F) -> Result<(), String>
where
    F: FnMut(&[OsString]) -> Result<Vec<u8>, String>,
{
    submit(directory, manifest, &mut gh).map_err(|error| format!(
        "{error}\nLocal unsigned candidate retained at {}.\nResume without rebuilding: vapor root candidate --submit-existing {}",
        directory.display(), shlex::try_quote(&directory.to_string_lossy()).unwrap_or_default()
    ))
}

fn find_candidate_release<F>(tag: &str, gh: &mut F) -> Result<Option<Value>, String>
where
    F: FnMut(&[OsString]) -> Result<Vec<u8>, String>,
{
    // Pending draft tags are absent from GET releases/tags/TAG. The authenticated
    // inventory includes drafts; --paginate emits one JSON array per API page.
    let bytes = gh(&[
        OsString::from("api"),
        OsString::from("--paginate"),
        OsString::from(format!("repos/{REPOSITORY}/releases?per_page=100")),
    ])?;
    let mut matched = None;
    let mut saw_page = false;
    for page in serde_json::Deserializer::from_slice(&bytes).into_iter::<Vec<Value>>() {
        let page = page.map_err(|error| format!("invalid GitHub release inventory: {error}"))?;
        saw_page = true;
        for release in page {
            if release["tag_name"].as_str() == Some(tag) {
                if matched.is_some() {
                    return Err(
                        "multiple releases match the exact candidate tag; submission refused"
                            .into(),
                    );
                }
                matched = Some(release);
            }
        }
    }
    if !saw_page {
        return Err("GitHub release inventory returned no JSON pages".into());
    }
    Ok(matched)
}

fn find_created_candidate_release<F>(tag: &str, gh: &mut F) -> Result<Value, String>
where
    F: FnMut(&[OsString]) -> Result<Vec<u8>, String>,
{
    const RETRY_DELAYS: [std::time::Duration; 5] = [
        std::time::Duration::from_millis(200),
        std::time::Duration::from_millis(400),
        std::time::Duration::from_millis(800),
        std::time::Duration::from_millis(1_600),
        std::time::Duration::from_millis(3_200),
    ];

    if let Some(release) = find_candidate_release(tag, gh)? {
        return Ok(release);
    }
    for delay in RETRY_DELAYS {
        std::thread::sleep(delay);
        if let Some(release) = find_candidate_release(tag, gh)? {
            return Ok(release);
        }
    }

    Err(format!(
        "created candidate draft `{tag}` is still absent from the authenticated release inventory after bounded retries"
    ))
}

fn submit<F>(directory: &Path, manifest: &Value, gh: &mut F) -> Result<(), String>
where
    F: FnMut(&[OsString]) -> Result<Vec<u8>, String>,
{
    if manifest
        .pointer("/source/repository")
        .and_then(Value::as_str)
        != Some(REPOSITORY)
    {
        return Err("candidate source repository must be GHF-Studios/Vapor-Client".into());
    }
    let id = field(manifest, "candidate_id")?;
    if id.is_empty() || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
        return Err("candidate id cannot form a safe draft tag".into());
    }
    let tag = format!("vapor-candidate-{id}");
    let commit = manifest
        .pointer("/source/commit")
        .and_then(Value::as_str)
        .ok_or("candidate.json is missing source.commit")?;
    let call = |args: &[&str]| args.iter().map(OsString::from).collect::<Vec<_>>();
    gh(&call(&["auth", "status", "--hostname", "github.com"]))?;
    let reachable = gh(&call(&[
        "api",
        &format!("repos/{REPOSITORY}/commits/{commit}"),
        "--jq",
        ".sha",
    ]))?;
    if String::from_utf8_lossy(&reachable).trim() != commit {
        return Err(
            "candidate source commit must be pushed and available in the Client GitHub repository"
                .into(),
        );
    }
    let release = match find_candidate_release(&tag, gh)? {
        Some(release) => release,
        None => {
            gh(&call(&[
                "release",
                "create",
                &tag,
                "--repo",
                REPOSITORY,
                "--draft",
                "--target",
                commit,
                "--title",
                &format!("Unsigned Vapor {} ({id})", field(manifest, "version")?),
                "--notes",
                &format!(
                    "Unsigned local Vapor candidate {id}; source {commit}. Protected hosted gates are required before publication."
                ),
            ]))?;
            find_created_candidate_release(&tag, gh)?
        }
    };
    if release["draft"] != true
        || release["tag_name"] != tag
        || release["target_commitish"] != commit
    {
        return Err(
            "refusing to alter a release that is not the exact candidate draft/source commit"
                .into(),
        );
    }
    let assets = release["assets"]
        .as_array()
        .ok_or("candidate draft has no asset inventory")?;
    if assets
        .iter()
        .any(|asset| !ASSETS.contains(&asset["name"].as_str().unwrap_or("")))
    {
        return Err("candidate draft contains unrelated assets; submission refused".into());
    }
    let mut upload = call(&["release", "upload", &tag, "--repo", REPOSITORY, "--clobber"]);
    upload.extend(
        ASSETS
            .iter()
            .map(|name| directory.join(name).into_os_string()),
    );
    gh(&upload)?;
    gh(&call(&[
        "workflow",
        "run",
        "vapor-stable-release.yml",
        "--repo",
        REPOSITORY,
        "--ref",
        "main",
        "--field",
        "validation=validate-candidate",
        "--field",
        &format!("candidate_tag={tag}"),
    ]))?;
    println!(
        "Submitted draft {tag}; hosted signing and native validation requested on main. Publication remains a separate operation."
    );
    Ok(())
}

pub(super) fn publish_validated_candidate<F>(
    candidate_tag: &str,
    validation_run_id: u64,
    mut gh: F,
) -> Result<(), String>
where
    F: FnMut(&[OsString]) -> Result<Vec<u8>, String>,
{
    let candidate_id = candidate_tag
        .strip_prefix(CANDIDATE_TAG_PREFIX)
        .ok_or("candidate tag must start with vapor-candidate-")?;
    if candidate_id.len() != 64
        || !candidate_id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err("candidate tag must contain the 64-character candidate digest".into());
    }
    if validation_run_id == 0 {
        return Err("validation run ID must be positive".into());
    }
    gh(&[
        "auth".into(),
        "status".into(),
        "--hostname".into(),
        "github.com".into(),
    ])?;
    gh(&[
        "workflow".into(),
        "run".into(),
        "vapor-stable-release.yml".into(),
        "--repo".into(),
        REPOSITORY.into(),
        "--ref".into(),
        "main".into(),
        "--field".into(),
        "validation=publish-candidate".into(),
        "--field".into(),
        format!("candidate_tag={candidate_tag}").into(),
        "--field".into(),
        format!("validation_run_id={validation_run_id}").into(),
    ])?;
    println!(
        "Requested publication for {candidate_tag} from successful validation run {validation_run_id}."
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const VERSION: &str = "0.5.0-pre-alpha-0.1.7";
    const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

    fn manifest() -> Value {
        json!({"candidate_id":"abc123", "version":VERSION, "source":{"commit":COMMIT,"repository":REPOSITORY}})
    }

    fn draft() -> Value {
        json!({"draft":true, "tag_name":"vapor-candidate-abc123", "target_commitish":COMMIT,"assets":[]})
    }

    #[test]
    fn candidate_version_obeys_existing_pre_alpha_policy() {
        assert!(validate_version(VERSION).is_ok());
        for invalid in [
            "0.5.0",
            "v0.5.0-pre-alpha-0.1.7",
            "0.5.0-pre-alpha-0.01.7",
            "0.5.0-pre-alpha-0.1",
            "0.5.0-pre-alpha-0.1.7+extra",
        ] {
            assert!(validate_version(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn candidate_auth_failure_preserves_assets_and_prints_resume_command() {
        let root = tempfile::tempdir().unwrap();
        for name in ASSETS {
            fs::write(root.path().join(name), name).unwrap();
        }
        let error = submit_retaining(root.path(), &manifest(), |_| {
            Err("authentication expired".into())
        })
        .unwrap_err();
        assert!(error.contains("authentication expired"));
        assert!(error.contains("vapor root candidate --submit-existing"));
        for name in ASSETS {
            assert_eq!(fs::read_to_string(root.path().join(name)).unwrap(), name);
        }
    }

    #[test]
    fn candidate_submission_uploads_exact_assets_and_dispatches_main_explicitly() {
        let mut calls = Vec::new();
        submit(
            Path::new("/selected/output/candidates/test"),
            &manifest(),
            &mut |args| {
                let args = args
                    .iter()
                    .map(|arg| arg.to_string_lossy().into_owned())
                    .collect::<Vec<_>>();
                let response = match args.first().map(String::as_str) {
                    Some("api") if args[1].contains("/commits/") => COMMIT.as_bytes().to_vec(),
                    Some("api") => serde_json::to_vec(&json!([draft()])).unwrap(),
                    _ => Vec::new(),
                };
                calls.push(args);
                Ok(response)
            },
        )
        .unwrap();
        let upload = calls
            .iter()
            .find(|call| call.starts_with(&["release".into(), "upload".into()]))
            .unwrap();
        assert_eq!(
            &upload[upload.len() - 3..],
            ASSETS.map(|name| format!("/selected/output/candidates/test/{name}"))
        );
        let dispatch = calls.last().unwrap();
        assert_eq!(
            dispatch,
            &[
                "workflow",
                "run",
                "vapor-stable-release.yml",
                "--repo",
                REPOSITORY,
                "--ref",
                "main",
                "--field",
                "validation=validate-candidate",
                "--field",
                "candidate_tag=vapor-candidate-abc123"
            ]
        );
        assert_eq!(
            calls
                .iter()
                .filter(|call| call.get(1).map(String::as_str) == Some("create"))
                .count(),
            0
        );
    }

    #[test]
    fn publish_requires_candidate_digest_and_dispatches_the_exact_validation_run() {
        let candidate_tag = format!("vapor-candidate-{}", "a".repeat(64));
        let mut calls = Vec::new();
        publish_validated_candidate(&candidate_tag, 12345, |args| {
            calls.push(
                args.iter()
                    .map(|arg| arg.to_string_lossy().into_owned())
                    .collect::<Vec<_>>(),
            );
            Ok(Vec::new())
        })
        .unwrap();
        assert_eq!(calls[0], ["auth", "status", "--hostname", "github.com"]);
        assert_eq!(
            calls[1],
            [
                "workflow",
                "run",
                "vapor-stable-release.yml",
                "--repo",
                REPOSITORY,
                "--ref",
                "main",
                "--field",
                "validation=publish-candidate",
                "--field",
                &format!("candidate_tag={candidate_tag}"),
                "--field",
                "validation_run_id=12345"
            ]
        );
        assert!(
            publish_validated_candidate("vapor-candidate-short", 1, |_| Ok(Vec::new())).is_err()
        );
        assert!(publish_validated_candidate(&candidate_tag, 0, |_| Ok(Vec::new())).is_err());
    }

    #[test]
    fn candidate_submission_discovers_created_draft_and_reuses_it_on_resume() {
        let mut created = false;
        let mut post_create_inventory_reads = 0;
        let mut calls = Vec::new();
        let mut gh = |args: &[OsString]| {
            let args = args
                .iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect::<Vec<_>>();
            let response = if args[0] == "api" && args[1].contains("/commits/") {
                COMMIT.as_bytes().to_vec()
            } else if args[0] == "api" {
                assert_eq!(
                    &args[1..],
                    &[
                        "--paginate",
                        &format!("repos/{REPOSITORY}/releases?per_page=100")
                    ]
                );
                // Draft creation can become visible in the authenticated inventory only
                // after a later poll; once visible it can also be on a later page.
                if created {
                    post_create_inventory_reads += 1;
                }
                let mut pages = serde_json::to_vec(&json!([{"tag_name":"unrelated"}])).unwrap();
                let candidate_page = if !created {
                    json!([])
                } else if post_create_inventory_reads == 1 {
                    json!([])
                } else {
                    json!([draft()])
                };
                pages.extend(serde_json::to_vec(&candidate_page).unwrap());
                pages
            } else {
                if args.starts_with(&["release".into(), "create".into()]) {
                    assert!(!created, "resume must reuse the existing exact draft");
                    created = true;
                }
                Vec::new()
            };
            calls.push(args);
            Ok(response)
        };
        submit(
            Path::new("/selected/output/candidates/test"),
            &manifest(),
            &mut gh,
        )
        .unwrap();
        submit(
            Path::new("/selected/output/candidates/test"),
            &manifest(),
            &mut gh,
        )
        .unwrap();
        assert_eq!(
            calls
                .iter()
                .filter(|args| args.starts_with(&["release".into(), "create".into()]))
                .count(),
            1
        );
        assert_eq!(
            calls
                .iter()
                .filter(|args| args.starts_with(&["release".into(), "upload".into()]))
                .count(),
            2
        );
        assert_eq!(
            calls
                .iter()
                .filter(|args| args.starts_with(&["workflow".into(), "run".into()]))
                .count(),
            2
        );
        let create = calls
            .iter()
            .find(|args| args.starts_with(&["release".into(), "create".into()]))
            .unwrap();
        assert!(create.iter().any(|arg| arg == "--draft"));
        assert!(create.windows(2).any(|args| args == ["--target", COMMIT]));
        let discovery_positions = calls
            .iter()
            .enumerate()
            .filter_map(|(index, args)| {
                args.starts_with(&["api".into(), "--paginate".into()])
                    .then_some(index)
            })
            .collect::<Vec<_>>();
        let created_at = calls
            .iter()
            .position(|args| args.starts_with(&["release".into(), "create".into()]))
            .unwrap();
        let uploaded_at = calls
            .iter()
            .position(|args| args.starts_with(&["release".into(), "upload".into()]))
            .unwrap();
        assert_eq!(discovery_positions.len(), 4);
        assert!(discovery_positions[0] < created_at);
        assert!(created_at < discovery_positions[1]);
        assert!(discovery_positions[1] < discovery_positions[2]);
        assert!(discovery_positions[2] < uploaded_at);
        assert!(
            calls
                .iter()
                .position(|args| args.starts_with(&["workflow".into(), "run".into()]))
                .unwrap()
                < discovery_positions[3]
        );
    }

    #[test]
    fn candidate_submission_refuses_ambiguous_or_malformed_inventory() {
        for inventory in [
            Vec::new(),
            b"not json".to_vec(),
            serde_json::to_vec(&json!([draft(), draft()])).unwrap(),
        ] {
            let mut mutated = false;
            let result = submit(Path::new("unused"), &manifest(), &mut |args| {
                let args = args
                    .iter()
                    .map(|arg| arg.to_string_lossy())
                    .collect::<Vec<_>>();
                if args[0] == "api" && args[1].contains("/commits/") {
                    return Ok(COMMIT.as_bytes().to_vec());
                }
                if args[0] == "api" {
                    return Ok(inventory.clone());
                }
                if args[0] != "auth" {
                    mutated = true;
                }
                Ok(Vec::new())
            });
            assert!(result.is_err());
            assert!(!mutated);
        }
    }

    #[test]
    fn candidate_submission_preserves_release_listing_errors_without_creation() {
        for failure in [
            "HTTP 403: repository access denied",
            "HTTP 404: repository unavailable",
            "network timeout",
        ] {
            let mut mutated = false;
            let error = submit(Path::new("unused"), &manifest(), &mut |args| {
                let args = args
                    .iter()
                    .map(|arg| arg.to_string_lossy())
                    .collect::<Vec<_>>();
                if args[0] == "api" && args[1].contains("/commits/") {
                    return Ok(COMMIT.as_bytes().to_vec());
                }
                if args[0] == "api" {
                    return Err(failure.into());
                }
                if args[0] != "auth" {
                    mutated = true;
                }
                Ok(Vec::new())
            })
            .unwrap_err();
            assert_eq!(error, failure);
            assert!(!mutated);
        }
    }

    #[test]
    fn candidate_submission_refuses_published_or_unrelated_releases() {
        for bad_draft in [
            json!({"draft":false,"tag_name":"vapor-candidate-abc123","target_commitish":COMMIT}),
            json!({"draft":true,"tag_name":"vapor-candidate-abc123","target_commitish":"another-source"}),
            json!({"draft":true,"tag_name":"vapor-candidate-abc123","target_commitish":COMMIT,"assets":[{"name":"unrelated.zip"}]}),
        ] {
            let mut mutated = false;
            let result = submit(Path::new("unused"), &manifest(), &mut |args| {
                let args = args
                    .iter()
                    .map(|arg| arg.to_string_lossy())
                    .collect::<Vec<_>>();
                if args[0] == "api" {
                    return Ok(if args[1].contains("/commits/") {
                        COMMIT.as_bytes().to_vec()
                    } else {
                        serde_json::to_vec(&json!([bad_draft])).unwrap()
                    });
                }
                if args[0] != "auth" {
                    mutated = true;
                }
                Ok(Vec::new())
            });
            assert!(result.is_err());
            assert!(!mutated);
        }
    }

    #[test]
    fn candidate_output_stays_under_selected_root() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let output = output_root(root.path()).unwrap();
        fs::create_dir(output.join("candidates")).unwrap();
        assert!(confined_directory(&output, &output.join("candidates")).is_ok());
        assert!(confined_directory(&output, outside.path()).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn candidate_rejects_output_symlinks_outside_selected_root() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("output")).unwrap();
        assert!(output_root(root.path()).unwrap_err().contains("escapes"));
    }

    fn git_fixture() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for args in [
            vec!["init", "--quiet"],
            vec!["config", "user.name", "Candidate test"],
            vec!["config", "user.email", "candidate@example.invalid"],
        ] {
            assert!(
                Command::new("git")
                    .args(args)
                    .current_dir(root.path())
                    .status()
                    .unwrap()
                    .success()
            );
        }
        fs::write(root.path().join("tracked"), "source").unwrap();
        assert!(
            Command::new("git")
                .args(["add", "."])
                .current_dir(root.path())
                .status()
                .unwrap()
                .success()
        );
        assert!(
            Command::new("git")
                .args(["commit", "--quiet", "-m", "test source"])
                .current_dir(root.path())
                .status()
                .unwrap()
                .success()
        );
        root
    }

    #[test]
    fn candidate_preflight_accepts_clean_committed_source_and_canonical_pin() {
        let root = git_fixture();
        fs::create_dir(root.path().join("Vapor")).unwrap();
        fs::create_dir(root.path().join("release")).unwrap();
        fs::write(
            root.path().join("Vapor/Cargo.toml"),
            "[workspace]\nmembers = []\n",
        )
        .unwrap();
        fs::write(
            root.path().join("Vapor/Workspace.vapor.toml"),
            r#"
schema = 1
[workspace]
name = "vapor"
organization = "ghf-studios"
version = "0.5.0"
repository = "https://github.com/GHF-Studios/Vapor"
[toolchain]
channel = "stable"
version = "1.97.0"
date = "2026-07-09"
[[project]]
name = "vapor"
path = "."
"#,
        )
        .unwrap();
        for helper in [
            "release/create-vapor-candidate-manifest.py",
            "release/Vapor-Home.toml",
            "Standalone-App.vapor.toml",
        ] {
            fs::write(root.path().join(helper), "test fixture input").unwrap();
        }
        assert!(
            Command::new("git")
                .args([
                    "remote",
                    "add",
                    "origin",
                    "https://github.com/GHF-Studios/Vapor-Client.git"
                ])
                .current_dir(root.path())
                .status()
                .unwrap()
                .success()
        );
        assert!(
            Command::new("git")
                .args(["add", "."])
                .current_dir(root.path())
                .status()
                .unwrap()
                .success()
        );
        assert!(
            Command::new("git")
                .args(["commit", "--quiet", "-m", "candidate inputs"])
                .current_dir(root.path())
                .status()
                .unwrap()
                .success()
        );
        let identity = preflight(root.path(), VERSION).unwrap();
        assert_eq!(identity.version, VERSION);
        assert_eq!(identity.commit.len(), 40);
        assert!(identity.submodules.is_empty());
        assert!(identity.toolchain.contains("1.97.0"));
        fs::write(root.path().join("tracked"), "late source change").unwrap();
        assert!(ensure_identity(root.path(), &identity).is_err());
    }

    #[test]
    fn candidate_preflight_rejects_dirty_source_before_toolchain_or_build() {
        let root = git_fixture();
        fs::write(root.path().join("tracked"), "changed").unwrap();
        let error = preflight(root.path(), VERSION).unwrap_err();
        assert!(error.contains("clean committed source"), "{error}");
        assert!(error.contains("tracked"));
    }

    #[test]
    fn candidate_preflight_rejects_missing_submodule_before_build() {
        let root = git_fixture();
        assert!(
            Command::new("git")
                .args([
                    "update-index",
                    "--add",
                    "--cacheinfo",
                    &format!("160000,{COMMIT},missing")
                ])
                .current_dir(root.path())
                .status()
                .unwrap()
                .success()
        );
        fs::write(
            root.path().join(".gitmodules"),
            "[submodule \"missing\"]\npath = missing\nurl = https://example.invalid/missing\n",
        )
        .unwrap();
        assert!(
            Command::new("git")
                .args(["add", ".gitmodules"])
                .current_dir(root.path())
                .status()
                .unwrap()
                .success()
        );
        assert!(
            Command::new("git")
                .args(["commit", "--quiet", "-m", "missing nested source"])
                .current_dir(root.path())
                .status()
                .unwrap()
                .success()
        );
        fs::create_dir(root.path().join("missing")).unwrap();
        let error = preflight(root.path(), VERSION).unwrap_err();
        assert!(
            error.contains("initialized recursive submodules"),
            "{error}"
        );
    }
}
