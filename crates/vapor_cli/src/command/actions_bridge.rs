//! Presentation adapter for GitHub Actions runner bridge management.

use super::ActionsBridgeCommand;
use std::{path::Path, process::Command, thread, time::Duration};
use vapor_client_application::{
    ActionsRunner, GitHubActionsBridge, GitHubAuthorizationProgress, GitHubAuthorizationStatus,
};

/// Execute a user-facing bridge operation through the shared application API.
pub(crate) fn execute(command: ActionsBridgeCommand, user_data_root: &Path) -> Result<(), String> {
    let bridge = GitHubActionsBridge::new(user_data_root);
    match command {
        ActionsBridgeCommand::Authorize => {
            let mut flow = bridge
                .begin_authorization()
                .map_err(|error| error.to_string())?;
            println!("Authorize Vapor Actions Bridge in your GitHub account:");
            println!("  Open: {}", flow.verification_uri);
            println!("  Code: {}", flow.user_code);
            println!("  This only authorizes the installed Vapor Actions Bridge app.");
            if let Err(error) = open_browser(&flow.verification_uri) {
                eprintln!("Could not open a browser automatically: {error}");
            }
            loop {
                match bridge
                    .advance_authorization(&mut flow)
                    .map_err(|error| error.to_string())?
                {
                    GitHubAuthorizationProgress::Waiting { poll_after } => {
                        thread::sleep(poll_after.max(Duration::from_secs(1)));
                    }
                    GitHubAuthorizationProgress::Authorized => {
                        println!("GitHub authorization saved in Vapor User Data.");
                        println!("Next: `vapor actions status`.");
                        return Ok(());
                    }
                    GitHubAuthorizationProgress::Denied => {
                        return Err("GitHub authorization was denied".to_owned());
                    }
                    GitHubAuthorizationProgress::Expired => {
                        return Err("GitHub device code expired; run authorize again".to_owned());
                    }
                }
            }
        }
        ActionsBridgeCommand::Status => {
            let runner = ActionsRunner::new(user_data_root)?;
            let local = runner.local_status()?;
            println!("Local runner: {:?}", local.lifecycle);
            if let Some(name) = &local.name {
                println!("Runner name: {name}");
            }
            println!("Runner payload: {}", local.installation_root.display());
            for diagnostic in &local.diagnostics {
                println!("Local status detail: {diagnostic}");
            }

            match bridge.authorization_status() {
                Err(error) => {
                    println!("GitHub status: unavailable ({error})");
                }
                Ok(GitHubAuthorizationStatus::NotAuthorized) => {
                    println!("GitHub Actions bridge: not authorized");
                    println!("Authorize with `vapor actions authorize`.");
                }
                Ok(GitHubAuthorizationStatus::Expired) => {
                    println!("GitHub Actions bridge: authorization expired");
                    println!("Authorize again with `vapor actions authorize`.");
                }
                Ok(GitHubAuthorizationStatus::Authorized) => {
                    println!("GitHub Actions bridge: authorized");
                    match bridge.runners() {
                        Err(error) => println!("Repository runner status: unavailable ({error})"),
                        Ok(runners) if runners.is_empty() => println!("Registered runners: none"),
                        Ok(runners) => {
                            println!("Registered runners:");
                            for remote in runners {
                                println!(
                                    "  {}  {}  {}{}",
                                    remote.id,
                                    remote.name,
                                    remote.status,
                                    if remote.busy { " (busy)" } else { "" }
                                );
                                if local.runner_id == Some(remote.id) {
                                    println!(
                                        "Local runner GitHub state: {}{}",
                                        remote.status,
                                        if remote.busy { " (busy)" } else { "" }
                                    );
                                }
                            }
                        }
                    }
                }
            }
            Ok(())
        }
        ActionsBridgeCommand::ForgetAuthorization => {
            bridge
                .clear_local_authorization()
                .map_err(|error| error.to_string())?;
            println!("Local GitHub authorization removed from Vapor User Data.");
            println!("This does not revoke the GitHub App installation or registered runners.");
            Ok(())
        }
        ActionsBridgeCommand::InstallRunner => {
            let runner = ActionsRunner::new(user_data_root)?;
            let path = runner.install()?;
            println!(
                "Verified GitHub Actions runner {} installed at {}.",
                "2.338.2",
                path.display()
            );
            println!(
                "It is not registered or running yet. Use `vapor actions enable-runner` when GitHub authorization is ready."
            );
            Ok(())
        }
        ActionsBridgeCommand::EnableRunner => {
            let runner = ActionsRunner::new(user_data_root)?;
            let status = runner.enable(&bridge)?;
            println!(
                "Vapor Actions runner {} is {} at {}.",
                status.name.as_deref().unwrap_or("(unnamed)"),
                status.github_status.as_deref().unwrap_or("starting"),
                status.installation_root.display()
            );
            Ok(())
        }
        ActionsBridgeCommand::DisableRunner => {
            let runner = ActionsRunner::new(user_data_root)?;
            let status = runner.disable()?;
            println!(
                "Vapor Actions runner {} is stopped; remote registration and files are retained.",
                status.name.as_deref().unwrap_or("not configured")
            );
            Ok(())
        }
        ActionsBridgeCommand::RemoveRunner => {
            let runner = ActionsRunner::new(user_data_root)?;
            runner.remove(&bridge)?;
            println!("Vapor Actions runner unregistered and its isolated runner files removed.");
            Ok(())
        }
    }
}

fn open_browser(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    let result = Command::new("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let result = Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = Command::new("xdg-open").arg(url).spawn();
    result.map(|_| ()).map_err(|error| error.to_string())
}
