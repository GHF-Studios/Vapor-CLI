//! Shell adapter for Vapor Core's host-installed system-Git provider.

pub(crate) use vapor_core::git_provider::GitProvider;

pub(crate) fn resolve() -> Result<GitProvider, String> {
    vapor_core::git_provider::resolve()
}
