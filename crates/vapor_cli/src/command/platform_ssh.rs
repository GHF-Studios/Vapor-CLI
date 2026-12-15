//! Presentation adapter for shared requester-side Platform SSH operations.

use super::{PlatformCommand, PlatformSshCapability, PlatformSshCommand};
use std::{
    process::Command,
    thread,
    time::{Duration, SystemTime},
};
use vapor_client_application::{AuthorizationProgress, PlatformAccess, SshAccessRequest};

/// Execute a Platform SSH operation through the shared application service.
pub(crate) fn execute(command: PlatformCommand) -> Result<(), String> {
    let PlatformCommand::Ssh { command } = command;
    let access = PlatformAccess::discover().map_err(|error| error.to_string())?;
    match command {
        PlatformSshCommand::Request {
            purpose,
            duration_hours,
            capability,
        } => {
            let request = SshAccessRequest {
                purpose,
                duration_hours,
                capabilities: capability
                    .into_iter()
                    .map(PlatformSshCapability::as_api_value)
                    .map(str::to_owned)
                    .collect(),
            };
            let mut flow = access
                .begin_request(request.clone())
                .map_err(|error| error.to_string())?;
            println!("Authorize this exact SSH request in your browser:");
            println!("  Purpose: {}", request.purpose.trim());
            println!("  Duration: {} hour(s)", request.duration_hours);
            println!("  Approve request: {}", flow.verification_uri);
            println!("  Authorization code: {}", flow.user_code);
            if let Err(error) = open_browser(&flow.verification_uri) {
                eprintln!("Could not open a browser automatically: {error}");
            }
            loop {
                match access
                    .advance_request(&mut flow)
                    .map_err(|error| error.to_string())?
                {
                    AuthorizationProgress::Waiting { poll_after } => {
                        if SystemTime::now() >= flow.expires_at {
                            return Err("browser authorization expired; run the SSH request again"
                                .to_owned());
                        }
                        thread::sleep(poll_after.max(Duration::from_secs(1)));
                    }
                    AuthorizationProgress::Submitted(receipt) => {
                        println!("Platform SSH request submitted: {}", receipt.id);
                        println!("  Status: {}", receipt.status);
                        println!("  Key fingerprint: {}", receipt.fingerprint);
                        println!(
                            "  Operator review: https://vapor.ghf-studios.site/admin/operations#ssh-access"
                        );
                        println!(
                            "  Use `vapor platform ssh status {}` to check approval.",
                            receipt.id
                        );
                        return Ok(());
                    }
                    AuthorizationProgress::Denied => {
                        return Err("SSH request authorization was denied".to_owned());
                    }
                    AuthorizationProgress::Expired => {
                        return Err(
                            "browser authorization expired; run the SSH request again".to_owned()
                        );
                    }
                }
            }
        }
        PlatformSshCommand::Status { request_id } => {
            let statuses = if let Some(id) = request_id {
                vec![access.status(&id).map_err(|error| error.to_string())?]
            } else {
                access.list_status().map_err(|error| error.to_string())?
            };
            if statuses.is_empty() {
                println!("No locally tracked Platform SSH requests.");
                return Ok(());
            }
            let active = statuses.iter().any(|status| status.status == "active");
            let host_fingerprint = if active {
                Some(
                    access
                        .host_fingerprint()
                        .map_err(|error| error.to_string())?,
                )
            } else {
                None
            };
            for status in statuses {
                println!(
                    "{}  {}  expires: {}",
                    status.id,
                    status.status,
                    status.expires_at_unix.map_or_else(
                        || "not active".to_owned(),
                        |timestamp| timestamp.to_string()
                    )
                );
                println!(
                    "  Host: {}:{}  user: {}",
                    status.host,
                    status.port,
                    status.username.as_deref().unwrap_or("pending approval")
                );
                println!("  Fingerprint: {}", status.fingerprint);
                if let Some(detail) = status.detail {
                    println!("  Detail: {detail}");
                }
                if status.status == "active" {
                    if let Some(fingerprint) = &host_fingerprint {
                        println!("  Platform host-key fingerprint (HTTPS): {fingerprint}");
                    }
                    println!(
                        "  After reviewing it, pin with `vapor platform ssh trust-host --fingerprint SHA256:…`."
                    );
                }
            }
            Ok(())
        }
        PlatformSshCommand::TrustHost { fingerprint } => {
            let trusted = access
                .trust_host(&fingerprint)
                .map_err(|error| error.to_string())?;
            println!("Pinned Platform SSH host key {trusted} under the selected Vapor root.");
            Ok(())
        }
        PlatformSshCommand::Connect { request_id } => {
            let mut child = access
                .connect(&request_id)
                .map_err(|error| error.to_string())?;
            let status = child
                .wait()
                .map_err(|error| format!("could not wait for managed SSH: {error}"))?;
            if !status.success() {
                return Err(format!(
                    "SSH connection exited with status {}",
                    status
                        .code()
                        .map_or_else(|| "signal".to_owned(), |code| code.to_string())
                ));
            }
            Ok(())
        }
        PlatformSshCommand::Exec {
            request_id,
            command,
        } => {
            let result = access
                .execute(&request_id, &command)
                .map_err(|error| error.to_string())?;
            use std::io::Write;
            std::io::stdout()
                .write_all(&result.stdout)
                .map_err(|error| format!("could not write remote stdout: {error}"))?;
            std::io::stderr()
                .write_all(&result.stderr)
                .map_err(|error| format!("could not write remote stderr: {error}"))?;
            match result.exit_code.unwrap_or(255) {
                0 => Ok(()),
                code => Err(format!("remote command exited with status {code}")),
            }
        }
        PlatformSshCommand::RemoveKey => {
            access.remove_key().map_err(|error| error.to_string())?;
            println!(
                "Local SSH key and local request proofs removed. Approved server grants remain until expiry or operator revocation."
            );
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
