//! Whose credential a request to the registry carries.
//!
//! The registry takes an account's own token, the GitHub or Google
//! sign-in that `identity.diverge.network` knows it by, and an account
//! is its **username**: the namespace it owns there. So every request
//! that changes a namespace is made as the account whose username the
//! namespace is, and a star is given as the account a caller names by
//! its username.
//!
//! **Not decided yet: where the tool has an account's token from.**
//! [`of`] is the one place a credential comes from, and it answers
//! none. Everything that needs one is written, and is refused here
//! until that is decided. What needs none, every read of what is
//! public, works.

use crate::state::Shared;

/// An account's credential at the registry.
#[derive(Clone)]
pub struct Credential {
    /// The account's issuer, by name: `github` or `google`.
    pub issuer: String,
    /// The token of that issuer's the registry takes.
    pub token: String,
}

impl Credential {
    /// The credential, as a request's `Authorization` carries it.
    pub fn bearer(&self) -> String {
        format!("Bearer {}:{}", self.issuer, self.token)
    }
}

/// The credential of the account whose username is `username`.
///
/// It answers none yet: see the [module](self).
pub async fn of(_state: &Shared, username: &str) -> Result<Credential, String> {
    Err(format!("this tool has no way to the credential of the account {username} yet: what needs one is not available, and what reads the public registry is"))
}
