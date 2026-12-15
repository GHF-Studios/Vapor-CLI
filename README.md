# Vapor-CLI

Vapor-CLI is the terminal facade for Vapor. It owns the interactive shell,
command grammar, and terminal output. Reusable operations live in Vapor; SDK
authoring commands are available through `vapor sdk` in the same process.

The shipped terminal binary remains `vapor`.

## Temporary Platform SSH access

The client can request, inspect, and use temporary Platform SSH access. The
shared Vapor application service owns Identity authorization, the local SSH
identity and status proofs, status reads, host-key pinning, and managed
OpenSSH invocation. The browser confirms the exact request; a Platform
operator must separately approve the actual grant.

Run:

   ```text
   vapor platform ssh request
   ```

Use `vapor platform ssh status` to see local requests, `trust-host` to confirm
the HTTPS-published server fingerprint, `connect` for an interactive session,
and `exec` for a single command. OpenSSH is acquired and verified from the
signed Vapor release and installed under the selected Vapor root; system SSH and
ambient SSH configuration are not used. Removing the local key does not revoke
an already approved server grant.

Set `VAPOR_PLATFORM_URL` only for a trusted HTTPS deployment or a loopback
development server.
